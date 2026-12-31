//! Auswertung der thermischen Zonen zum heutigen Modell.
//!
//! Jede Fläche einer Zone liegt an genau einer Grenzart. Flächen, Schlüssel
//! und Aufbauten kommen unverändert aus der Raumhülle, die auch Heizlast und
//! Überschlag lesen. Eine Fläche zwischen zwei Räumen derselben Zone ist keine
//! Grenze. Zwischen zwei Zonen steht sie an beiden mit derselben Kennung und
//! zählt im Gebäude einmal.
use super::rechnen::{kurz, Bau, Mass};
use super::vorschlag::{grad, raumangaben, vorschlagen, Raumangabe, Sollwert};
use super::{kennung, zahl, Innenlast, Konditionierung, R};
use crate::analyse::raumhuelle::{Art, Aufbau, Glas, Nach, Raumhuelle, Teil, Zonenbasis};
use crate::detail::Book;
use crate::heizlast::{Kennwert, Luft};
use crate::kern::{Doc, Pt};
use crate::lueftung;
use crate::rechnung::{pruefsumme, Art as Eingabeart, Rechenstand};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const KLEIN: f64 = 1e-6;

/// Was hinter einer Grenzfläche liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Grenzart {
    Aussenluft,
    Erdreich,
    /// Raum einer unbeheizten Zone oder ein Dachraum ohne eigenen Raum.
    Unbeheizt,
    Nachbarzone,
    /// Der Raum dahinter gehört zu keiner Zone. Kein zulässiger Endzustand.
    Offen,
}
impl Grenzart {
    pub const ALLE: [Self; 5] = [Self::Aussenluft, Self::Erdreich, Self::Unbeheizt, Self::Nachbarzone, Self::Offen];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aussenluft => "Außenluft",
            Self::Erdreich => "Erdreich",
            Self::Unbeheizt => "Unbeheizter Raum",
            Self::Nachbarzone => "Nachbarzone",
            Self::Offen => "Raum ohne Zone",
        }
    }
    fn schritt(self) -> &'static str {
        match self {
            Self::Aussenluft => "aussenluft",
            Self::Erdreich => "erdreich",
            Self::Unbeheizt => "unbeheizt",
            Self::Nachbarzone => "nachbarzone",
            Self::Offen => "offen",
        }
    }
}

/// Grenzfläche einer Zone, aus Sicht eines ihrer Räume.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grenze {
    /// Beide Seiten einer gemeinsamen Fläche tragen dieselbe Kennung.
    pub kennung: String,
    /// Position in [`Zonenstand::zonen`].
    pub zone: usize,
    /// Position in [`Zonenstand::raeume`].
    pub raum: usize,
    /// Raum dahinter, wenn es einen gibt.
    pub gegenraum: Option<usize>,
    pub art: Grenzart,
    /// Schlüssel der Bauteilbibliothek, etwa `W-3`.
    pub bauteil: String,
    pub name: String,
    /// Dauerhafte Kennung des Bauteils und Prüfsumme seiner Geometrie.
    pub objekt: String,
    pub geometrie: String,
    pub flaeche: f64,
    pub aufbau: Option<Aufbau>,
    /// Woher die Zuordnung zur Grenzart stammt.
    pub herkunft: String,
    /// Die Zuordnung ist angenommen und noch zu bestätigen.
    pub annahme: bool,
    // ENE-02
    /// Art des Bauteils aus Sicht dieses Raums.
    pub teil: Art,
    pub glas: Option<Glas>,
}

/// Luftmenge eines Raums mit Herkunft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    pub wert: f64,
    pub herkunft: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumwert {
    pub key: String,
    pub ix: usize,
    /// Bezeichnung ohne Geschoss.
    pub name: String,
    pub nutzung: &'static str,
    /// Position in [`Zonenstand::zonen`]. `None` heißt ohne Zone.
    pub zone: Option<usize>,
    pub unbeheizt: bool,
    pub soll: Sollwert,
    /// Bodenfläche wie im Raumbuch und Luftvolumen.
    pub flaeche: f64,
    pub hoehe: f64,
    pub volumen: f64,
    pub fussboden: f64,
    pub mitte: Pt,
    pub kontur: Vec<Pt>,
    /// `None` heißt offen, nicht null.
    pub last: Option<Innenlast>,
    pub zuluft: Option<Menge>,
    pub abluft: Option<Menge>,
    /// Außenluft aus dem Luftwechsel der Heizlast.
    pub aussenluft: Option<Menge>,
}
impl Raumwert {
    pub fn luft_offen(&self) -> bool {
        self.zuluft.is_none() && self.abluft.is_none() && self.aussenluft.is_none()
    }
}

/// Belegter Überströmweg zwischen zwei Räumen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Weg {
    pub titel: String,
    pub von: usize,
    pub nach: usize,
    /// Positiv von `von` nach `nach`. `None` heißt offen.
    pub menge: Option<f64>,
}

/// Heizsollwert einer Zone, abgeleitet aus ihren Räumen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Zonensoll {
    /// Unbeheizt oder ohne Raum.
    Keiner,
    Einheitlich { wert: f64, annahme: bool },
    Gemischt { von: f64, bis: f64 },
}
impl Zonensoll {
    pub fn text(&self) -> String {
        match self {
            Self::Keiner => "kein Heizsollwert".into(),
            Self::Einheitlich { wert, annahme } => {
                format!("{} °C{}", grad(*wert), if *annahme { " (Annahme)" } else { "" })
            }
            Self::Gemischt { von, bis } => format!("{} bis {} °C", grad(*von), grad(*bis)),
        }
    }
}

/// Summen einer Zone oder des Gebäudes. `None` heißt ohne Angabe.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Summen {
    pub je_art: BTreeMap<Grenzart, f64>,
    pub flaeche: f64,
    pub volumen: f64,
    pub last: Option<f64>,
    pub zuluft: Option<f64>,
    pub abluft: Option<f64>,
    pub aussenluft: Option<f64>,
    /// Überströmung über die Zonengrenze. Innerhalb der Zone zählt sie nicht.
    pub ein: Option<f64>,
    pub aus: Option<f64>,
}
impl Summen {
    pub fn art(&self, a: Grenzart) -> f64 {
        self.je_art.get(&a).copied().unwrap_or(0.)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zonenwert {
    pub id: u32,
    pub name: String,
    pub konditionierung: Konditionierung,
    pub soll: Zonensoll,
    pub kuehlsoll: Option<Kennwert>,
    /// Positionen in [`Zonenstand::raeume`].
    pub raeume: Vec<usize>,
    pub summen: Summen,
    /// Räume ohne Angabe zur inneren Last oder zur Luft.
    pub lasten_offen: usize,
    pub luft_offen: usize,
}
impl Zonenwert {
    pub fn kennung(&self) -> String {
        kennung(self.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stufe {
    /// Verhindert ein vollständiges Zonenmodell.
    Offen,
    /// Bleibt nutzbar, beruht aber auf einer Annahme oder lässt etwas weg.
    Hinweis,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ziel {
    Bauteil { ix: usize, id: u32 },
    Ort { ix: usize, punkt: Pt },
}
impl Ziel {
    pub fn geschoss(self) -> usize {
        match self {
            Self::Bauteil { ix, .. } | Self::Ort { ix, .. } => ix,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub stufe: Stufe,
    pub text: String,
    /// Stelle im Grundriss, wenn es eine gibt.
    pub ziel: Option<Ziel>,
}

pub(crate) struct Zonenstand {
    pub projekt: String,
    pub index: String,
    /// Noch nichts gespeichert, die Zonen sind ein Vorschlag.
    pub vorschlag: bool,
    pub zonen: Vec<Zonenwert>,
    pub raeume: Vec<Raumwert>,
    pub grenzen: Vec<Grenze>,
    pub wege: Vec<Weg>,
    pub gebaeude: Summen,
    pub befunde: Vec<Befund>,
    /// Woher die Geländehöhe stammt. `None`, wenn sie fehlt.
    pub gelaende: Option<String>,
    /// Alle Summen mit Eingaben, Quellen und Zwischenwerten.
    pub rechnung: Rechenstand,
}

pub(crate) fn wandnummer(key: &str) -> Option<u32> {
    key.split_once('-').and_then(|(_, n)| n.parse().ok())
}

/// Vorläufige Zone während der Auswertung.
struct Rohzone {
    id: u32,
    name: String,
    konditionierung: Konditionierung,
    kuehlsoll: Option<Kennwert>,
}

pub(crate) fn auswerten(doc: &Doc, book: &Book) -> R<Zonenstand> {
    auswerten_mit(&Raumhuelle::fuer_zonen(doc, book), doc, book)
}
/// Wie [`auswerten`] mit einer schon gelesenen Raumhülle (ENE-02).
pub(crate) fn auswerten_mit(basis: &Zonenbasis, doc: &Doc, book: &Book) -> R<Zonenstand> {
    let angaben = raumangaben(basis, book);
    let mut befunde = Vec::new();
    let vorschlag = book.zonen.liste.is_empty();
    let (rohzonen, zone_von) = zuordnen(book, basis, &angaben, vorschlag, &mut befunde);
    let raeume = raumwerte(basis, book, &angaben, &zone_von);
    let grenzen = grenzflaechen(basis, &raeume, &rohzonen, &mut befunde);
    let wege = ueberstroemung(doc, book, &raeume)?;
    let rechnung = rechenmodell(basis, &rohzonen, &raeume, &grenzen, &wege).rechne()?;
    let raeume = mit_aussenluft(raeume, &rechnung);

    let zonen: Vec<Zonenwert> = (rohzonen.into_iter().enumerate())
        .map(|(i, z)| {
            let drin: Vec<usize> = (0..raeume.len()).filter(|r| raeume[*r].zone == Some(i)).collect();
            let beheizt = z.konditionierung.beheizt();
            Zonenwert {
                soll: if beheizt { zonensoll(drin.iter().map(|r| &raeume[*r].soll)) } else { Zonensoll::Keiner },
                summen: summen(&rechnung, &marke(z.id)),
                lasten_offen: drin.iter().filter(|r| raeume[**r].last.is_none()).count(),
                luft_offen: drin.iter().filter(|r| raeume[**r].luft_offen()).count(),
                id: z.id,
                name: z.name,
                konditionierung: z.konditionierung,
                kuehlsoll: z.kuehlsoll,
                raeume: drin,
            }
        })
        .collect();
    let gebaeude = summen(&rechnung, GEBAEUDE);
    modellbefunde(book, basis, &raeume, &mut befunde);
    zonenbefunde(&zonen, &raeume, &grenzen, &mut befunde);
    // Offene Stellen zuerst, sonst in der Reihenfolge der Prüfung.
    befunde.sort_by_key(|b| b.stufe);
    Ok(Zonenstand {
        projekt: book.meta.uid.clone(),
        index: book.meta.revision.clone(),
        vorschlag,
        zonen,
        raeume,
        grenzen,
        wege,
        gebaeude,
        befunde,
        gelaende: basis.gelaende.clone(),
        rechnung,
    })
}

const GEBAEUDE: &str = "gebaeude";
fn marke(id: u32) -> String {
    format!("z{id:05}")
}

/// Gespeicherte Zonen, sonst der Vorschlag. Liefert je Raum die Zone.
fn zuordnen(
    book: &Book,
    basis: &Zonenbasis,
    angaben: &[Raumangabe],
    vorschlag: bool,
    befunde: &mut Vec<Befund>,
) -> (Vec<Rohzone>, Vec<Option<usize>>) {
    let mut zone_von = vec![None; angaben.len()];
    let mut zonen = Vec::new();
    if vorschlag {
        for (i, v) in vorschlagen(book, angaben, |_| true).into_iter().enumerate() {
            for r in &v.raeume {
                zone_von[*r] = Some(i);
            }
            zonen.push(Rohzone {
                id: i as u32 + 1,
                name: v.name,
                konditionierung: v.konditionierung,
                kuehlsoll: None,
            });
        }
        return (zonen, zone_von);
    }
    let stelle: BTreeMap<&str, usize> = angaben.iter().enumerate().map(|(i, r)| (r.key.as_str(), i)).collect();
    for (i, z) in book.zonen.liste.values().enumerate() {
        for (key, name) in &z.raeume {
            match stelle.get(key.as_str()) {
                Some(r) => zone_von[*r] = Some(i),
                None => befunde.push(Befund {
                    stufe: Stufe::Offen,
                    text: format!("{} · Der Raum {name} fehlt im Modell. Neu zuordnen oder aus der Zone lösen.", z.name),
                    ziel: None,
                }),
            }
        }
        zonen.push(Rohzone {
            id: z.id,
            name: z.name.clone(),
            konditionierung: z.konditionierung,
            kuehlsoll: z.kuehlsoll.clone(),
        });
    }
    for (i, r) in angaben.iter().enumerate() {
        let ort = Some(Ziel::Ort { ix: r.ix, punkt: basis.huelle.zonen[i].mitte });
        let wo = format!("{} · {}", book.level_name(r.ix), r.name);
        match zone_von[i].map(|z: usize| &zonen[z]) {
            None => befunde.push(Befund {
                stufe: Stufe::Offen,
                text: format!("{wo} gehört zu keiner thermischen Zone."),
                ziel: ort,
            }),
            // Kommt nur in Dateien vor, die außerhalb von PLAN geändert wurden.
            Some(z) => {
                let kalt = book.heizung.unbeheizt(&r.key) || basis.unbeheizt.contains(&r.key);
                if kalt == z.konditionierung.beheizt() {
                    let sagt = if kalt { "unbeheizt" } else { "beheizt" };
                    befunde.push(Befund {
                        stufe: Stufe::Offen,
                        text: format!("{wo} gilt in Heizlast oder Analyse als {sagt}, die Zone „{}“ nicht.", z.name),
                        ziel: ort,
                    });
                }
            }
        }
    }
    (zonen, zone_von)
}

fn raumwerte(basis: &Zonenbasis, book: &Book, angaben: &[Raumangabe], zone_von: &[Option<usize>]) -> Vec<Raumwert> {
    let menge = |s: &Option<lueftung::Sollwert>| {
        s.as_ref().map(|s| Menge { wert: s.wert, herkunft: format!("Luftmengen · {}", s.quelle.text()) })
    };
    (basis.huelle.zonen.iter().zip(angaben).enumerate())
        .map(|(i, (z, a))| {
            let luft = book.lueftung.raeume.get(&z.key);
            Raumwert {
                key: z.key.clone(),
                ix: z.ix,
                name: a.name.clone(),
                nutzung: a.nutzung.name(),
                zone: zone_von[i],
                unbeheizt: a.unbeheizt,
                soll: a.soll.clone(),
                flaeche: z.flaeche,
                hoehe: z.hoehe,
                volumen: z.volumen,
                fussboden: basis.fussboden.get(i).copied().unwrap_or(0.),
                mitte: z.mitte,
                kontur: z.kontur.clone(),
                last: book.zonen.lasten.get(&z.key).cloned(),
                zuluft: luft.and_then(|l| menge(&l.zuluft)),
                abluft: luft.and_then(|l| menge(&l.abluft)),
                // Bis zur Rechnung steht hier der Luftwechsel in 1/h.
                aussenluft: (book.heizung.raeume.get(&z.key)).and_then(|r| r.luft.as_ref()).and_then(|l| {
                    let k = match l {
                        Luft::Luftwechsel { wert } => Some(wert),
                        Luft::Luftmengen { aussenluft, .. } => aussenluft.as_ref(),
                    }?;
                    Some(Menge { wert: k.wert, herkunft: format!("Heizlast · {}", k.stand()) })
                }),
            }
        })
        .collect()
}
/// Ersetzt den Luftwechsel durch die gerechnete Luftmenge in m³/h.
fn mit_aussenluft(mut raeume: Vec<Raumwert>, rechnung: &Rechenstand) -> Vec<Raumwert> {
    for r in &mut raeume {
        let wert = rechnung.wert(&format!("wechsel_{}.summe", kurz(&r.key)));
        r.aussenluft = r.aussenluft.take().and_then(|m| Some(Menge { wert: wert?, ..m }));
    }
    raeume
}

/// Zuordnung eines Flächenteils zu einer Grenzart.
struct Zuordnung {
    art: Grenzart,
    flaeche: f64,
    gegenraum: Option<usize>,
    herkunft: String,
    annahme: bool,
}

fn grenzflaechen(
    basis: &Zonenbasis,
    raeume: &[Raumwert],
    zonen: &[Rohzone],
    befunde: &mut Vec<Befund>,
) -> Vec<Grenze> {
    let mut out = Vec::new();
    let mut groesse: BTreeMap<String, f64> = BTreeMap::new();
    for (raum, z) in basis.huelle.zonen.iter().enumerate() {
        let Some(zone) = raeume[raum].zone else { continue };
        for t in &z.teile {
            for g in teilen(basis, raeume, zonen, (raum, zone), t) {
                if g.flaeche <= KLEIN {
                    continue;
                }
                let kennung = grenzkennung(raeume, raum, t, &g);
                let andere = *groesse.entry(kennung.clone()).or_insert(g.flaeche);
                if (andere - g.flaeche).abs() > KLEIN {
                    befunde.push(Befund {
                        stufe: Stufe::Offen,
                        text: format!(
                            "{} hat auf beiden Seiten verschiedene Flächen, {} und {} m².",
                            t.name(),
                            zahl(andere, 2),
                            zahl(g.flaeche, 2)
                        ),
                        ziel: wandnummer(&t.key).map(|id| Ziel::Bauteil { ix: z.ix, id }),
                    });
                }
                out.push(Grenze {
                    kennung,
                    zone,
                    raum,
                    gegenraum: g.gegenraum,
                    art: g.art,
                    bauteil: t.key.clone(),
                    name: t.name(),
                    objekt: t.objekt.clone(),
                    geometrie: t.geometrie.clone(),
                    flaeche: g.flaeche,
                    aufbau: t.aufbau.clone(),
                    herkunft: g.herkunft,
                    annahme: g.annahme,
                    teil: t.art,
                    glas: t.glas.clone(),
                });
            }
        }
    }
    out
}
fn grenzkennung(raeume: &[Raumwert], raum: usize, t: &Teil, g: &Zuordnung) -> String {
    let summe = match g.gegenraum {
        // Unabhängig von der Seite, von der man die Fläche ansieht.
        Some(j) => {
            let (a, b) = (&raeume[raum].key, &raeume[j].key);
            pruefsumme(&(&t.key, a.min(b), a.max(b)))
        }
        None => pruefsumme(&(&t.key, &raeume[raum].key, t.art.name(), g.art)),
    };
    format!("g{}", &summe[..16])
}

/// Legt fest, was hinter einer Fläche liegt. Eine Außenwand kann im Gelände
/// stecken und besteht dann aus zwei Teilen.
fn teilen(
    basis: &Zonenbasis,
    raeume: &[Raumwert],
    zonen: &[Rohzone],
    (raum, zone): (usize, usize),
    t: &Teil,
) -> Vec<Zuordnung> {
    let ganz = |art: Grenzart, herkunft: &str| {
        vec![Zuordnung { art, flaeche: t.flaeche, gegenraum: None, herkunft: herkunft.into(), annahme: false }]
    };
    match t.nach {
        Nach::Aussen | Nach::Untergeschoss if t.art == Art::Aussenwand => {
            if basis.erdwaende.contains(&t.key) {
                return ganz(Grenzart::Erdreich, "In der Analyse als erdberührt gewählt");
            }
            if let Some(gelaende) = &basis.gelaende {
                let erde = basis.erde.get(&(raum, t.key.clone())).copied().unwrap_or(0.).min(t.flaeche);
                return [(Grenzart::Erdreich, erde), (Grenzart::Aussenluft, t.flaeche - erde)]
                    .into_iter()
                    .map(|(art, flaeche)| Zuordnung {
                        art,
                        flaeche,
                        gegenraum: None,
                        herkunft: format!("{gelaende} an der Außenseite der Wand"),
                        annahme: false,
                    })
                    .collect();
            }
            if t.nach == Nach::Untergeschoss {
                let mut v = ganz(Grenzart::Erdreich, "Annahme · Geschoss unter dem Erdgeschoss, Gelände fehlt");
                v[0].annahme = true;
                return v;
            }
            ganz(Grenzart::Aussenluft, "Außenwand ohne Raum dahinter")
        }
        Nach::Aussen | Nach::Untergeschoss => ganz(Grenzart::Aussenluft, "Kein Raum und kein Erdreich dahinter"),
        Nach::Erdreich => ganz(Grenzart::Erdreich, "Boden im Erdgeschoss oder tiefer ohne Raum darunter"),
        Nach::Dachraum => ganz(Grenzart::Unbeheizt, "Dachraum unter dem geneigten Dach, ohne eigenen Raum im Modell"),
        Nach::Nachbarhaus => ganz(Grenzart::Nachbarzone, "Beheizter Bereich eines Nachbarhauses"),
        Nach::Zone(j) => {
            let (art, herkunft) = match raeume[j].zone {
                Some(z) if z == zone => return Vec::new(),
                Some(z) if zonen[z].konditionierung.beheizt() || zonen[z].konditionierung.gekuehlt() => (Grenzart::Nachbarzone, format!("Zone „{}“", zonen[z].name)),
                Some(z) => (Grenzart::Unbeheizt, format!("Unbeheizte Zone „{}“", zonen[z].name)),
                None => (Grenzart::Offen, format!("Der Raum {} hat keine Zone", raeume[j].name)),
            };
            vec![Zuordnung { art, flaeche: t.flaeche, gegenraum: Some(j), herkunft, annahme: false }]
        }
    }
}

/// Überströmwege aus den Luftmengen. Fehlende Mengen ergänzt deren Bilanz.
fn ueberstroemung(doc: &Doc, book: &Book, raeume: &[Raumwert]) -> R<Vec<Weg>> {
    if book.lueftung.wege.is_empty() {
        return Ok(Vec::new());
    }
    let modell = lueftung::Modell::lesen(doc, book);
    let bilanz = lueftung::Bilanz::neu(&modell, &book.lueftung, &mut Rechenstand::default())?;
    let finde = |key: &str| raeume.iter().position(|r| r.key == key);
    Ok((bilanz.wege.iter())
        .filter_map(|w| {
            Some(Weg { titel: w.titel.clone(), von: finde(&w.enden[0])?, nach: finde(&w.enden[1])?, menge: w.menge })
        })
        .collect())
}

fn rechenmodell(basis: &Zonenbasis, zonen: &[Rohzone], raeume: &[Raumwert], grenzen: &[Grenze], wege: &[Weg]) -> Bau {
    let mut b = Bau::neu(&basis.huelle.kennung, &basis.huelle.index);
    // Flächen: eine Eingabe je Kennung, auch wenn zwei Zonen sie lesen.
    let mut gebaeude: BTreeMap<&str, Grenzart> = BTreeMap::new();
    for g in grenzen {
        b.eingabe(
            &format!("flaeche/{}", g.kennung),
            Eingabeart::Geometrie,
            g.flaeche,
            "m²",
            &g.objekt,
            &format!("Geometrie {}", g.geometrie),
        );
        // Zwischen beheizt und unbeheizt zählt die Fläche als Grenze zum
        // unbeheizten Raum. Die Reihenfolge der Seiten spielt keine Rolle.
        let art = gebaeude.entry(&g.kennung).or_insert(g.art);
        *art = vorrang(*art, g.art);
    }
    let je_haus = eingaben_je_art(gebaeude.iter().map(|(k, a)| (*k, *a)));
    for (art, keys) in je_haus {
        b.summe(&format!("{}_{GEBAEUDE}", art.schritt()), Mass::Flaeche, keys.into_iter().collect());
    }
    for (i, z) in zonen.iter().enumerate() {
        let je = eingaben_je_art(grenzen.iter().filter(|g| g.zone == i).map(|g| (g.kennung.as_str(), g.art)));
        for (art, keys) in je {
            b.summe(&format!("{}_{}", art.schritt(), marke(z.id)), Mass::Flaeche, keys.into_iter().collect());
        }
    }
    // Räume: jede Angabe hängt an genau einem Raum.
    let mut wechsel: BTreeMap<usize, String> = BTreeMap::new();
    for (i, r) in raeume.iter().enumerate() {
        let k = kurz(&r.key);
        let geometrie = format!("Raumhülle {}", &pruefsumme(&(&r.kontur, r.hoehe))[..16]);
        b.eingabe(&format!("boden/{k}"), Eingabeart::Geometrie, r.flaeche, "m²", &r.name, &geometrie);
        b.eingabe(&format!("volumen/{k}"), Eingabeart::Geometrie, r.volumen, "m³", &r.name, &geometrie);
        if let Some(l) = &r.last {
            b.eingabe(&format!("last/{k}"), Eingabeart::Randbedingung, l.last.wert, "W", &r.name, &l.last.stand());
        }
        for (name, m, einheit) in
            [("zuluft", &r.zuluft, "m³/h"), ("abluft", &r.abluft, "m³/h"), ("luftwechsel", &r.aussenluft, "1/h")]
        {
            if let Some(m) = m {
                b.eingabe(&format!("{name}/{k}"), Eingabeart::Randbedingung, m.wert, einheit, &r.name, &m.herkunft);
            }
        }
        if r.aussenluft.is_some() {
            wechsel.insert(i, b.wechsel(&k));
        }
    }
    for (i, w) in wege.iter().enumerate() {
        if let Some(m) = w.menge {
            // Eine negative Menge fließt gegen die eingetragene Richtung.
            b.eingabe(&format!("weg/{i:05}"), Eingabeart::Randbedingung, m.abs(), "m³/h", &w.titel, "Luftmengen, Raumbilanz");
        }
    }
    let ziele = (zonen.iter().enumerate()).map(|(i, z)| (Some(i), marke(z.id))).chain([(None, GEBAEUDE.to_owned())]);
    for (zone, marke) in ziele {
        let drin: Vec<usize> =
            (0..raeume.len()).filter(|r| zone.map_or(raeume[*r].zone.is_some(), |z| raeume[*r].zone == Some(z))).collect();
        let keys = |vorsatz: &str, gibt: &dyn Fn(&Raumwert) -> bool| -> Vec<String> {
            let da = drin.iter().filter(|r| gibt(&raeume[**r]));
            da.map(|r| format!("{vorsatz}/{}", kurz(&raeume[*r].key))).collect()
        };
        b.summe(&format!("boden_{marke}"), Mass::Flaeche, keys("boden", &|_| true));
        b.summe(&format!("volumen_{marke}"), Mass::Volumen, keys("volumen", &|_| true));
        b.summe(&format!("last_{marke}"), Mass::Last, keys("last", &|r| r.last.is_some()));
        b.summe(&format!("zuluft_{marke}"), Mass::Luft, keys("zuluft", &|r| r.zuluft.is_some()));
        b.summe(&format!("abluft_{marke}"), Mass::Luft, keys("abluft", &|r| r.abluft.is_some()));
        let luft = drin.iter().filter_map(|r| wechsel.get(r).cloned()).collect();
        b.summe(&format!("luft_{marke}"), Mass::Luft, luft);
        let Some(z) = zone else { continue };
        let (mut ein, mut aus) = (Vec::new(), Vec::new());
        for (i, w) in wege.iter().enumerate() {
            let (Some(m), innen) = (w.menge, [w.von, w.nach].map(|r| raeume[r].zone == Some(z))) else { continue };
            match (innen, m >= 0.) {
                ([true, false], true) | ([false, true], false) => aus.push(format!("weg/{i:05}")),
                ([false, true], true) | ([true, false], false) => ein.push(format!("weg/{i:05}")),
                _ => {}
            }
        }
        b.summe(&format!("ein_{marke}"), Mass::Luft, ein);
        b.summe(&format!("aus_{marke}"), Mass::Luft, aus);
    }
    b
}
fn eingaben_je_art<'a>(arten: impl Iterator<Item = (&'a str, Grenzart)>) -> BTreeMap<Grenzart, BTreeSet<String>> {
    let mut je: BTreeMap<Grenzart, BTreeSet<String>> = BTreeMap::new();
    for (k, art) in arten {
        je.entry(art).or_default().insert(format!("flaeche/{k}"));
    }
    je
}
fn vorrang(a: Grenzart, b: Grenzart) -> Grenzart {
    if a == Grenzart::Unbeheizt || b == Grenzart::Unbeheizt {
        Grenzart::Unbeheizt
    } else {
        a
    }
}
fn summen(rechnung: &Rechenstand, marke: &str) -> Summen {
    let wert = |s: &str| rechnung.wert(&format!("{s}_{marke}.summe"));
    Summen {
        je_art: Grenzart::ALLE.into_iter().filter_map(|a| Some((a, wert(a.schritt())?))).collect(),
        // Ohne Raum sind Fläche und Volumen wirklich null.
        flaeche: wert("boden").unwrap_or(0.),
        volumen: wert("volumen").unwrap_or(0.),
        last: wert("last"),
        zuluft: wert("zuluft"),
        abluft: wert("abluft"),
        aussenluft: wert("luft"),
        ein: wert("ein"),
        aus: wert("aus"),
    }
}
fn zonensoll<'a>(soll: impl Iterator<Item = &'a Sollwert>) -> Zonensoll {
    let alle: Vec<&Sollwert> = soll.collect();
    let von = alle.iter().map(|s| s.wert).fold(f64::INFINITY, f64::min);
    let bis = alle.iter().map(|s| s.wert).fold(f64::NEG_INFINITY, f64::max);
    if alle.is_empty() {
        Zonensoll::Keiner
    } else if bis - von < 1e-9 {
        Zonensoll::Einheitlich { wert: von, annahme: alle.iter().any(|s| s.annahme) }
    } else {
        Zonensoll::Gemischt { von, bis }
    }
}

/// Lücken, Gelände und offene Treppen.
fn modellbefunde(book: &Book, basis: &Zonenbasis, raeume: &[Raumwert], befunde: &mut Vec<Befund>) {
    for l in &basis.luecken {
        let wand = l.wand.map_or_else(String::new, |w| format!(" · Wand {w}"));
        let ziel = match (l.wand, l.ort) {
            (Some(id), _) => Some(Ziel::Bauteil { ix: l.ix, id }),
            (None, Some(punkt)) => Some(Ziel::Ort { ix: l.ix, punkt }),
            _ => None,
        };
        let text = format!("Lücke in der Hülle · {}{wand} · {}", book.level_name(l.ix), l.grund);
        // Dieselbe Stelle kann mehrfach auffallen, etwa beide Enden einer Wand.
        if !befunde.iter().any(|b| b.text == text && b.ziel == ziel) {
            befunde.push(Befund { stufe: Stufe::Offen, text, ziel });
        }
    }
    for &(raum, id) in &basis.teilwaende {
        let r = &raeume[raum];
        befunde.push(Befund {
            stufe: Stufe::Hinweis,
            text: format!("{} · Wand {id} · Innenwand in {}. Beide Seiten liegen im selben Raum.",
                          book.level_name(r.ix), r.name),
            ziel: Some(Ziel::Bauteil { ix: r.ix, id }),
        });
    }
    if let Some(f) = &basis.gelaende_fehler {
        befunde.push(Befund { stufe: Stufe::Hinweis, text: format!("Gelände · {f}."), ziel: None });
    }
    for s in &basis.schaechte {
        let Some(u) = s.unten else { continue };
        let (unten, oben) = (&raeume[u], &raeume[s.raum]);
        if unten.zone.is_some() || oben.zone.is_some() {
            befunde.push(Befund {
                stufe: Stufe::Hinweis,
                text: format!(
                    "Schacht SC-{:02} zwischen {} und {}. {} m² Öffnung von beiden Deckenseiten abgezogen. Kein automatischer Luftstrom. Die Raumprofile verwenden die Bezugsfläche des Raumbuchs.",
                    s.schacht, unten.name, oben.name, zahl(s.flaeche, 4)
                ),
                ziel: Some(Ziel::Ort { ix: oben.ix, punkt: oben.mitte }),
            });
        }
    }
    for t in &basis.treppen {
        let (u, o) = (&raeume[t.unten], &raeume[t.oben]);
        if u.zone != o.zone && u.zone.is_some() && o.zone.is_some() {
            befunde.push(Befund {
                stufe: Stufe::Hinweis,
                text: format!(
                    "Offene Treppe zwischen {} und {}, {} m². Dort trennt kein Bauteil die Zonen. Den Luftaustausch darüber setzt PLAN nicht an.",
                    u.name,
                    o.name,
                    zahl(t.flaeche, 2)
                ),
                ziel: Some(Ziel::Ort { ix: o.ix, punkt: o.mitte }),
            });
        }
    }
    for (z, r) in basis.huelle.zonen.iter().zip(raeume).filter(|(_, r)| r.zone.is_some()) {
        let ziel = Some(Ziel::Ort { ix: r.ix, punkt: r.mitte });
        // Lücken stehen oben schon einzeln mit ihrem Ort.
        for u in z.unklar.iter().filter(|u| !basis.luecken.iter().any(|l| u.contains(&l.grund))) {
            befunde.push(Befund { stufe: Stufe::Offen, text: format!("{} · {u}", z.name), ziel });
        }
        for h in z.hinweise.iter().filter(|h| h.contains("fehlen in der Hülle") || h.contains("Baukörper ohne Räume")) {
            befunde.push(Befund { stufe: Stufe::Hinweis, text: format!("{} · {h}", z.name), ziel });
        }
    }
}

/// Annahmen, fehlende Aufbauten und offene Angaben je Zone.
fn zonenbefunde(zonen: &[Zonenwert], raeume: &[Raumwert], grenzen: &[Grenze], befunde: &mut Vec<Befund>) {
    let bauteil = |g: &Grenze| match wandnummer(&g.bauteil) {
        Some(id) => Ziel::Bauteil { ix: raeume[g.raum].ix, id },
        None => Ziel::Ort { ix: raeume[g.raum].ix, punkt: raeume[g.raum].mitte },
    };
    let angenommen: Vec<&Grenze> = grenzen.iter().filter(|g| g.annahme).collect();
    if let Some(g) = angenommen.first() {
        let summe: f64 = angenommen.iter().map(|g| g.flaeche).sum();
        befunde.push(Befund {
            stufe: Stufe::Hinweis,
            text: format!(
                "{} m² Kellerwand gelten als erdberührt, weil Geländehöhen fehlen. Gelände eingeben oder die Wände in der Analyse festlegen.",
                zahl(summe, 2)
            ),
            ziel: Some(bauteil(g)),
        });
    }
    let mut ohne: BTreeMap<&str, &Grenze> = BTreeMap::new();
    for g in grenzen.iter().filter(|g| !matches!(g.aufbau, Some(Aufbau::U { .. } | Aufbau::Schichten { .. }))) {
        ohne.entry(&g.kennung).or_insert(g);
    }
    if let Some(g) = ohne.values().next() {
        befunde.push(Befund {
            stufe: Stufe::Hinweis,
            text: format!(
                "{} ohne passenden Aufbau. Die Übergabe nennt dort keinen U-Wert.",
                crate::text::anzahl(ohne.len(), "Grenzfläche", "Grenzflächen")
            ),
            ziel: Some(bauteil(g)),
        });
    }
    for z in zonen {
        let mut dazu = |stufe: Stufe, text: String| befunde.push(Befund { stufe, text: format!("{} · {text}", z.name), ziel: None });
        if z.raeume.is_empty() {
            dazu(Stufe::Offen, "Die Zone hat keinen Raum im Modell.".into());
            continue;
        }
        if let Zonensoll::Gemischt { .. } = z.soll {
            dazu(Stufe::Hinweis, format!("Verschiedene Heizsollwerte, {}.", z.soll.text()));
        }
        if z.konditionierung.gekuehlt() && z.kuehlsoll.is_none() {
            dazu(Stufe::Offen, "Der Kühlsollwert fehlt.".into());
        }
        let von = z.raeume.len();
        for (offen, was) in [(z.lasten_offen, "Innere Lasten"), (z.luft_offen, "Luftmengen oder Luftwechsel")] {
            if z.konditionierung.beheizt() && offen > 0 {
                dazu(Stufe::Hinweis, format!("{was} fehlen in {offen} von {}.", crate::text::anzahl(von, "Raum", "Räumen")));
            }
        }
    }
}

impl Zonenstand {
    pub fn raumzone(&self, raum: usize) -> Option<&Zonenwert> {
        // Die Positionen stammen aus der Reihenfolge der Kennungen.
        self.zonen.get(self.raeume.get(raum)?.zone?)
    }
    pub fn grenzen_von(&self, zone: usize) -> impl Iterator<Item = &Grenze> {
        self.grenzen.iter().filter(move |g| g.zone == zone)
    }
    pub fn offen(&self) -> usize {
        self.befunde.iter().filter(|b| b.stufe == Stufe::Offen).count()
    }
}
