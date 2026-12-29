//! Auswertung der Gebäudehülle zum heutigen Modell. Fenster, KI-Agent und
//! Übergabe lesen denselben Stand.
use super::anschluesse::{erkennen, typen, Anschluss, Typ};
use super::bilanz::{Ansatz, Kennwert};
use super::flaechen::{self, Flaeche};
use super::rechnen::{bereich, rechnen};
use super::{Psi, R};
use crate::analyse::raumhuelle::{Raumhuelle, Unklar, Zonenbasis};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::rechnung::Rechenstand;
use crate::text::anzahl;
use crate::zonen::stand::{auswerten_mit, Befund, Grenzart, Stufe, Ziel};
use crate::zonen::zahl;

/// Was PLAN nicht erkennt. Steht im Fenster und in der Übergabe.
pub(crate) const NICHT_ERFASST: &str = "Nicht erfasst sind Durchdringungen, Dachfenster, Gauben und Sheds, Innenwände auf der Kellerdecke, Anschlüsse an der Wand zwischen beheizten und unbeheizten Räumen, Innenwände unter der Dachschräge und Anschlüsse an ein Nachbarhaus. Gebogene und geneigte Wände zählen gerade und senkrecht.";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raum {
    pub key: String,
    pub ix: usize,
    pub name: String,
    pub beheizt: bool,
    pub mitte: Pt,
}

/// Summe eines Bereichs der beheizten Hülle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bereichswert {
    pub art: Grenzart,
    pub flaeche: f64,
    /// Leitwert der Flächen mit bekanntem U-Wert in W/K.
    pub leitwert: f64,
    /// Fläche ohne U-Wert.
    pub ohne_u: f64,
}

pub(crate) struct Huellstand {
    pub projekt: String,
    pub index: String,
    /// Die Zonen sind nur vorgeschlagen.
    pub vorschlag: bool,
    pub raeume: Vec<Raum>,
    /// Jede Fläche einmal, die beheizte Hülle zuerst.
    pub flaechen: Vec<Flaeche>,
    pub bereiche: Vec<Bereichswert>,
    /// Beheizte Hülle in m².
    pub huelle: f64,
    pub anschluesse: Vec<Anschluss>,
    pub typen: Vec<Typ>,
    pub ansatz: Ansatz,
    /// Summe ψ · L der nutzbaren Kennwerte in W/K.
    pub belegt: f64,
    /// Zuschlag mal Hüllfläche in W/K.
    pub pauschal: f64,
    /// Kennwerte, zu denen es heute keinen Anschluss gibt.
    pub ungenutzt: Vec<(String, Psi)>,
    pub nord: Option<f64>,
    pub befunde: Vec<Befund>,
    pub rechnung: Rechenstand,
}
impl Huellstand {
    /// Leitwert der Wärmebrücken, der im Gebäude gilt, in W/K.
    pub fn waermebruecken(&self) -> f64 {
        if self.ansatz.einzeln { self.belegt } else { self.pauschal }
    }
    pub fn laenge(&self, t: &Typ) -> f64 {
        self.rechnung.wert(&format!("laenge_{}.summe", t.kennung)).unwrap_or(t.laenge)
    }
    pub fn offen(&self) -> usize {
        self.befunde.iter().filter(|b| b.stufe == Stufe::Offen).count()
    }
    /// Stelle im Grundriss. Dach und Boden führen zum Raum.
    pub fn ziel(&self, f: &Flaeche) -> Ziel {
        let r = &self.raeume[f.raum];
        let bauteil = f.bauteil.split_once('-').filter(|(art, _)| matches!(*art, "W" | "I" | "F" | "T"));
        match bauteil.and_then(|(_, n)| n.parse().ok()) {
            Some(id) => Ziel::Bauteil { ix: r.ix, id },
            None => Ziel::Ort { ix: r.ix, punkt: r.mitte },
        }
    }
    pub fn stelle(&self, a: &Anschluss) -> Ziel {
        match a.bauteil() {
            Some((ix, id)) => Ziel::Bauteil { ix, id },
            None => Ziel::Ort { ix: a.ix, punkt: a.mitte() },
        }
    }
}

/// Anschlusstypen, denen sich heute ein Kennwert zuordnen lässt.
pub(super) fn heutige_typen(doc: &Doc, book: &Book) -> R<Vec<Typ>> {
    Ok(auswerten(doc, book)?.typen)
}

pub(crate) fn auswerten(doc: &Doc, book: &Book) -> R<Huellstand> {
    let basis = Raumhuelle::fuer_zonen(doc, book);
    let zonen = auswerten_mit(&basis, doc, book)?;
    let raeume: Vec<Raum> = (zonen.raeume.iter().enumerate())
        .map(|(i, r)| Raum {
            key: r.key.clone(),
            ix: r.ix,
            name: r.name.clone(),
            beheizt: zonen.raumzone(i).is_some_and(|z| z.konditionierung.beheizt()),
            mitte: r.mitte,
        })
        .collect();
    let nord = book.analysis.nordwinkel();
    let flaechen = flaechen::lesen(&basis, &zonen, &raeume, &book.heizung, nord);
    let keys: Vec<&str> = raeume.iter().map(|r| r.key.as_str()).collect();
    let warm: Vec<bool> = raeume.iter().map(|r| r.beheizt).collect();
    let anschluesse = erkennen(&basis.lage, &keys, &warm);
    let typen = typen(&anschluesse);
    let w = &book.waermebruecken;
    let ansatz = Ansatz::neu(&typen, w, !basis.lage.unklar.is_empty());
    let rechnung = rechnen((&zonen.projekt, &zonen.index), &flaechen, &anschluesse, &typen, w)?;
    let wert = |bezug: &str| rechnung.wert(bezug).unwrap_or(0.);
    let bereiche = [Grenzart::Aussenluft, Grenzart::Erdreich, Grenzart::Unbeheizt]
        .into_iter()
        .filter_map(|art| {
            let flaeche = rechnung.wert(&format!("flaeche_{}.summe", bereich(art)))?;
            let ohne = flaechen.iter().filter(|f| f.huelle && f.bereich == art && f.u.is_err());
            Some(Bereichswert {
                art,
                flaeche,
                leitwert: wert(&format!("leitwert_{}.summe", bereich(art))),
                ohne_u: ohne.map(|f| f.flaeche).sum(),
            })
        })
        .collect();
    let (huelle, belegt, pauschal) = (wert("flaeche_huelle.summe"), wert("belegt.summe"), wert("pauschal.summe"));
    let ungenutzt = (w.kennwerte.iter())
        .filter(|(k, _)| !typen.iter().any(|t| t.kennung == **k))
        .map(|(k, p)| (k.clone(), p.clone()))
        .collect();
    let mut s = Huellstand {
        projekt: zonen.projekt.clone(),
        index: zonen.index.clone(),
        vorschlag: zonen.vorschlag,
        raeume,
        flaechen,
        bereiche,
        huelle,
        anschluesse,
        typen,
        ansatz,
        belegt,
        pauschal,
        ungenutzt,
        nord,
        // Lasten, Luft und Sollwerte stehen im Fenster der Zonen. Sie haben
        // dort keinen Ort im Plan.
        befunde: zonen.befunde.iter().filter(|b| b.ziel.is_some() && !b.text.contains("ohne passenden Aufbau")).cloned().collect(),
        rechnung,
    };
    befunde(&mut s, &basis, book);
    s.befunde.sort_by_key(|b| b.stufe);
    Ok(s)
}

fn befunde(s: &mut Huellstand, basis: &Zonenbasis, book: &Book) {
    let mut neu: Vec<Befund> = Vec::new();
    let mut dazu = |stufe, text: String, ziel| neu.push(Befund { stufe, text, ziel });
    if s.nord.is_none() && !s.flaechen.is_empty() {
        let text = "Die Nordrichtung fehlt. Richtungen gelten deshalb nur gegenüber Planoben. Den Nordwinkel in der Analyse eintragen.";
        dazu(Stufe::Hinweis, text.into(), None);
    }
    let ohne: Vec<&Flaeche> = s.flaechen.iter().filter(|f| f.huelle && f.u.is_err()).collect();
    if let Some(f) = ohne.first() {
        let summe: f64 = ohne.iter().map(|f| f.flaeche).sum();
        let text = format!(
            "{} mit {} m² ohne U-Wert. Einen Aufbau zuordnen oder den U-Wert in der Heizlast eintragen.",
            anzahl(ohne.len(), "Hüllfläche", "Hüllflächen"),
            zahl(summe, 2)
        );
        dazu(Stufe::Offen, text, Some(s.ziel(f)));
    }
    if let Some(f) = s.flaechen.iter().find(|f| f.neigung.is_none()) {
        dazu(Stufe::Offen, format!("Die Neigung von {} ist nicht bekannt.", f.name), Some(s.ziel(f)));
    }
    for u in &basis.lage.unklar {
        let (text, ziel) = match u {
            Unklar::Ecke { ix, punkt } => (
                format!(
                    "{} · An dieser Ecke treffen sich nicht genau zwei Außenwände. Ihre Länge fehlt, der pauschale Ansatz bleibt. Die Wandachsen dort schließen.",
                    book.level_name(*ix)
                ),
                Some(Ziel::Ort { ix: *ix, punkt: *punkt }),
            ),
            Unklar::Bauteil(k) => {
                (format!("Die Anschlüsse von {k} lassen sich nicht zuordnen. Der pauschale Ansatz bleibt."), None)
            }
            Unklar::Umfang => {
                ("Das Modell ist für die Erkennung der Anschlüsse zu groß. Längen fehlen, der pauschale Ansatz bleibt.".into(), None)
            }
        };
        dazu(Stufe::Offen, text, ziel);
    }
    for t in &basis.lage.lagerung_offen {
        let text = format!("{t} · Die Lagerung fehlt. Ob die Platte auskragt und eine Wärmebrücke bildet, ist offen.");
        dazu(Stufe::Offen, text, None);
    }
    for t in &s.typen {
        if let Kennwert::AndererBezug(k) = Kennwert::von(t, &book.waermebruecken) {
            let text = format!(
                "{} · Der Kennwert gilt für {}. PLAN rechnet mit Achsmaßen, deshalb zählt er nicht. Einen Wert für die Flächenmaße von PLAN eintragen.",
                t.titel(),
                k.bezug.titel()
            );
            let ziel = t.stellen.first().map(|i| s.stelle(&s.anschluesse[*i]));
            dazu(Stufe::Offen, text, ziel);
        }
    }
    if s.ansatz.offen > 0 {
        let laenge: f64 = (s.typen.iter())
            .filter(|t| Kennwert::von(t, &book.waermebruecken).psi().is_none())
            .map(|t| t.laenge)
            .sum();
        let text = format!(
            "{} von {} haben keinen nutzbaren Kennwert, zusammen {} m. Bis dahin gilt der pauschale Ansatz.",
            s.ansatz.offen,
            anzahl(s.ansatz.typen, "Anschlusstyp", "Anschlusstypen"),
            zahl(laenge, 2)
        );
        dazu(Stufe::Hinweis, text, None);
    }
    let kaltdach = basis.lage.daecher.iter().any(|d| d.pitch > 5.) && basis.lage.huelldach.is_none();
    if kaltdach {
        let text = "Der First liegt außerhalb der gedämmten Hülle und zählt nicht. Ist das Dach selbst gedämmt, es in der Analyse als Hülle wählen.";
        dazu(Stufe::Hinweis, text.into(), None);
    }
    s.befunde.extend(neu);
}
