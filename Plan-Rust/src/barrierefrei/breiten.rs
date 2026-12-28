//! BAA-02 · Lichte Breiten und Höhen an Türen, in Fluren und an Engstellen.
//!
//! Eine Tür hat drei Maße, die leicht verwechselt werden: das Rohbaumaß der
//! Wandöffnung, die lichte Öffnung zwischen den Rahmen und die Breite eines
//! Blatts. Verglichen wird nur die lichte Öffnung. Ohne Ausstattung ist sie
//! unbekannt und bleibt offen.
//!
//! Räume mit mindestens zwei Türen werden von Tür zu Tür durchquert. Die
//! engste Stelle kommt aus der gemeinsamen Wegsuche. Kein Maß hier ist eine
//! Anforderung, Grenzwerte kommen aus [`super::wege`].
use super::wege::Groesse;
use super::{komma, R};
use crate::ausbau::geometrie::{self as bau, ebenen_doc, Raumhoehe};
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::oeffnung::{wandform, Fluegelart};
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
};
use crate::wegsuche::grenzwert::{Grenzwert, Urteil, RUNDUNG};
use crate::wegsuche::{Engstelle, Netz, Ohne, Raum, Vorgaben, Ziel};

/// Maße einer Tür, jeweils Breite und Höhe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tuerbefund {
    pub id: u32,
    pub ebene: usize,
    /// Wandöffnung im Grundriss.
    pub von: Pt,
    pub bis: Pt,
    pub rohbau: [f64; 2],
    /// Lichte Öffnung zwischen den Rahmen. `None` ohne Ausstattung.
    pub licht: Option<[f64; 2]>,
    /// Breite jedes Flügels.
    pub blaetter: Vec<f64>,
    /// Breitester Flügel, der sich öffnen lässt.
    pub groesstes: Option<f64>,
    pub breite: Urteil,
    pub hoehe: Urteil,
}
impl Tuerbefund {
    pub fn masse(&self) -> String {
        let z = |v: f64| komma(v, 3);
        let roh = format!("Rohbau {} × {} m", z(self.rohbau[0]), z(self.rohbau[1]));
        let Some([b, h]) = self.licht else {
            return format!("{roh} · lichte Öffnung offen, Ausstattung fehlt");
        };
        let blatt: Vec<String> = self.blaetter.iter().map(|b| z(*b)).collect();
        format!(
            "{roh} · licht {} × {} m · Flügel {} m",
            z(b),
            z(h),
            blatt.join(" + ")
        )
    }
    pub fn schwerstes(&self) -> &Urteil {
        schwerer(&self.breite, &self.hoehe)
    }
}

/// Lichte Höhe eines Raums und die engste Stelle zwischen seinen Türen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumbefund {
    pub key: String,
    pub label: String,
    pub ebene: usize,
    /// `None` bei Räumen mit weniger als zwei Türen.
    pub breite: Option<Urteil>,
    pub engste: Option<Engstelle>,
    /// Türen, zwischen denen die engste Stelle liegt.
    pub zwischen: Option<(u32, u32)>,
    pub hoehe: Raumhoehe,
    /// Niedrigste Stelle.
    pub niedrig: Pt,
    pub raumhoehe: Urteil,
}
impl Raumbefund {
    pub fn schwerstes(&self) -> &Urteil {
        match &self.breite {
            Some(b) => schwerer(b, &self.raumhoehe),
            None => &self.raumhoehe,
        }
    }
}
fn schwerer<'a>(a: &'a Urteil, b: &'a Urteil) -> &'a Urteil {
    if a.rang() >= b.rang() {
        a
    } else {
        b
    }
}

/// Alle Maße zu einem Modellstand.
#[derive(Clone, Debug)]
pub(crate) struct Breitenstand {
    pub tueren: Vec<Tuerbefund>,
    pub raeume: Vec<Raumbefund>,
    pub hinweise: Vec<String>,
    pub rechnung: Rechenstand,
}

pub(super) fn mindestens(ist: f64, grenze: &R<&Grenzwert>) -> Urteil {
    match grenze {
        Err(e) => Urteil::Offen(e.clone()),
        Ok(g) if ist < g.wert - RUNDUNG => Urteil::Abweichung(format!(
            "{} m, mindestens {} m",
            komma(ist, 3),
            komma(g.wert, 3)
        )),
        Ok(_) => Urteil::Eingehalten,
    }
}
/// Ohne lichtes Maß lässt sich nur sagen, wenn schon der Rohbau zu klein ist.
fn nur_rohbau(roh: f64, grenze: &R<&Grenzwert>) -> Urteil {
    match mindestens(roh, grenze) {
        Urteil::Abweichung(t) => Urteil::Abweichung(format!("schon das Rohbaumaß {t}")),
        Urteil::Eingehalten => Urteil::Offen(format!(
            "lichtes Maß fehlt, Rohbaumaß {} m zählt nicht",
            komma(roh, 3)
        )),
        offen => offen,
    }
}
/// Bei mehreren Flügeln steht die ganze Breite nur frei, wenn alle offen sind.
fn tuerbreite(licht: f64, blaetter: usize, groesstes: Option<f64>, g: &R<&Grenzwert>) -> Urteil {
    let ganz = mindestens(licht, g);
    if blaetter < 2 || ganz != Urteil::Eingehalten {
        return ganz;
    }
    let eins = groesstes.unwrap_or(0.);
    match mindestens(eins, g) {
        Urteil::Eingehalten => ganz,
        _ => Urteil::Offen(format!(
            "nur mit mehreren Flügeln breit genug, ein Flügel hat {} m",
            komma(eins, 3)
        )),
    }
}

pub(crate) fn breitenstand(doc: &Doc, book: &Book) -> R<Breitenstand> {
    let w = &book.barrierefrei.wege;
    let grenze = |g| w.grenze(book, g);
    let mut hinweise = Vec::new();
    let tueren = tueren(doc, book, &grenze);
    // Jeder Raum für sich: Alle Türen sind zu, gemessen wird davor.
    let vorgaben = |breite| Vorgaben {
        gesperrt: tueren.iter().map(|t| t.id).collect(),
        breite,
        ..Default::default()
    };
    let netz = Netz::neu(doc, book, &vorgaben(None))?;
    hinweise.extend(netz.hinweise.iter().cloned());
    let g = grenze(Groesse::Durchgangsbreite);
    let breit = match &g {
        Ok(g) => Some(Netz::neu(doc, book, &vorgaben(Some(g.wert)))?),
        Err(_) => None,
    };
    let hoch = grenze(Groesse::Raumhoehe);
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let lagen: Vec<_> = (0..ebenen).map(|ix| bau::ebene(doc, book, ix)).collect();
    let hoehen: Vec<_> = (0..ebenen).map(|ix| bau::hoehen(doc, book, ix)).collect();
    let mut raeume = Vec::new();
    for (i, r) in netz.raeume.iter().enumerate().filter(|(_, r)| r.boden) {
        let (niedrig, hoehe) = niedrigste(r, &lagen[r.ebene], hoehen[r.ebene]);
        let mut b = Raumbefund {
            key: r.key.clone(),
            label: r.label.clone(),
            ebene: r.ebene,
            breite: None,
            engste: None,
            zwischen: None,
            hoehe,
            niedrig,
            raumhoehe: mindestens(hoehe.frei(), &hoch),
        };
        durchqueren(&netz, breit.as_ref(), i, &g, &mut b);
        raeume.push(b);
    }
    let rechnung = rechnen(&tueren, &raeume, book)?;
    Ok(Breitenstand {
        tueren,
        raeume,
        hinweise,
        rechnung,
    })
}

fn tueren<'g>(
    doc: &Doc,
    book: &Book,
    grenze: &impl Fn(Groesse) -> R<&'g Grenzwert>,
) -> Vec<Tuerbefund> {
    let (b, h) = (grenze(Groesse::Tuerbreite), grenze(Groesse::Tuerhoehe));
    let mut out = Vec::new();
    for ebene in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
        let Some(plan) = ebenen_doc(doc, book, ebene) else {
            continue;
        };
        // BIM-41: Ein hoher Fußbodenaufbau verkleinert die Durchgangshöhe.
        let lagen = bau::ebene(doc, book, ebene);
        let hoehen = bau::hoehen(doc, book, ebene);
        for t in plan.items.iter().filter(|t| t.kind == Kind::Door) {
            let wand = plan
                .items
                .iter()
                .find(|w| w.id == t.host && w.kind == Kind::Wall);
            let rohbau = [t.a.dist(t.b), t.height];
            let mut x = Tuerbefund {
                id: t.id,
                ebene,
                von: t.a,
                bis: t.b,
                rohbau,
                licht: None,
                blaetter: Vec::new(),
                groesstes: None,
                breite: nur_rohbau(rohbau[0], &b),
                hoehe: nur_rohbau(rohbau[1], &h),
            };
            if let (Some(a), Some(wand)) = (book.oeffnungen.zu(t.id), wand) {
                let mut m = wandform::masse_an(book, t, wand, a);
                m.licht[1] -= bau::boden_an(t, wand, &lagen, hoehen).max(0.);
                x.licht = Some(m.licht);
                x.blaetter = m.fluegel.iter().map(|f| f.1).collect();
                x.groesstes = a
                    .fluegel
                    .iter()
                    .zip(&x.blaetter)
                    .filter(|(f, _)| f.art != Fluegelart::Fest)
                    .map(|(_, b)| *b)
                    .max_by(f64::total_cmp);
                x.breite = tuerbreite(m.licht[0], x.blaetter.len(), x.groesstes, &b);
                x.hoehe = mindestens(m.licht[1], &h);
            }
            out.push(x);
        }
    }
    out
}

/// Niedrigste lichte Höhe des Raums. Fußböden und Decken gelten je Fläche,
/// deshalb genügt ein Punkt in jedem Teil ihrer Überlagerung.
fn niedrigste(r: &Raum, lagen: &[(u32, R<bau::Lage>)], h: bau::Hoehen) -> (Pt, Raumhoehe) {
    let mut punkte: Vec<Pt> = Vec::new();
    let mut dazu = |f: &bau::Flaeche| {
        for t in bau::dreiecke(f) {
            punkte.push((t[0] + t[1] + t[2]) * (1. / 3.));
        }
    };
    let raum = bau::aus_kontur(&r.form.punkte);
    dazu(&raum);
    let teile = |art: crate::ausbau::Art| -> Vec<bau::Flaeche> {
        let alle = lagen.iter().filter_map(|(_, l)| l.as_ref().ok());
        alle.filter(|l| l.art == art)
            .map(|l| bau::schneiden(&raum, &l.umriss))
            .filter(|f| !f.is_empty())
            .collect()
    };
    let decken = teile(crate::ausbau::Art::Decke);
    decken.iter().for_each(&mut dazu);
    for boden in teile(crate::ausbau::Art::Boden) {
        dazu(&boden);
        // Hoher Boden unter abgehängter Decke, auch wenn sich beide nur
        // teilweise überdecken.
        for decke in &decken {
            dazu(&bau::schneiden(&boden, decke));
        }
    }
    let hoehe = |p: Pt| bau::raumhoehe(lagen, h, p);
    punkte
        .into_iter()
        .map(|p| (p, hoehe(p)))
        .min_by(|a, b| a.1.frei().total_cmp(&b.1.frei()))
        .unwrap_or_else(|| (r.mitte, hoehe(r.mitte)))
}

/// Durchquert den Raum zwischen je zwei Türen und merkt sich die engste
/// Stelle. Mit Grenzwert zählt zuerst ein Weg, der überall breit genug ist.
fn durchqueren(
    netz: &Netz,
    breit: Option<&Netz>,
    raum: usize,
    grenze: &R<&Grenzwert>,
    b: &mut Raumbefund,
) {
    let r = &netz.raeume[raum];
    let tueren: Vec<(u32, Pt)> = netz
        .raumtueren(raum)
        .filter_map(|t| Some((t.id, t.vor(r)?)))
        .collect();
    let mut urteil: Option<Urteil> = None;
    for (n, (ziel, ort)) in tueren.iter().enumerate().skip(1) {
        let ziele = [Ziel {
            nummer: 0,
            ebene: r.ebene,
            ort: *ort,
        }];
        let ohne = Ohne::default();
        let feld = netz.feld(&ziele, &ohne);
        let breitfeld = breit.map(|b| (b, b.feld(&ziele, &ohne)));
        for (start, von) in &tueren[..n] {
            let weg = breitfeld
                .as_ref()
                .and_then(|(b, f)| b.weg(f, r.ebene, *von))
                .or_else(|| netz.weg(&feld, r.ebene, *von));
            let zu_schmal = match (&weg, grenze) {
                (Some(w), Ok(g)) => netz.engstellen(w, g.wert - RUNDUNG).into_iter().next(),
                _ => None,
            };
            let (stelle, u) = match (weg, zu_schmal) {
                (None, _) => (
                    None,
                    Urteil::Abweichung(format!(
                        "zwischen Tür #{start} und Tür #{ziel} ist kein freier Weg"
                    )),
                ),
                (_, Some(e)) => {
                    let u = mindestens(e.breite, grenze);
                    (Some(e), u)
                }
                (Some(w), None) => {
                    let u = grenze
                        .as_ref()
                        .map_or_else(|e| Urteil::Offen(e.clone()), |_| Urteil::Eingehalten);
                    (w.engste, u)
                }
            };
            let enger = stelle
                .as_ref()
                .is_some_and(|e| b.engste.as_ref().is_none_or(|x| e.breite < x.breite));
            if enger {
                b.engste = stelle;
                b.zwischen = Some((*start, *ziel));
            }
            if urteil.as_ref().is_none_or(|x| u.rang() > x.rang()) {
                urteil = Some(u);
            }
        }
    }
    b.breite = urteil;
}

const REGEL: (&str, &str) = (
    "KIONOV.plan Maße aus der Geometrie ohne Aussage zur Zulässigkeit",
    "BAA-02/1",
);
const TUER: (&str, u32) = ("Lichte Türöffnung", 1);
const RAUM: (&str, u32) = ("Durchgang und Raumhöhe", 1);
pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: TUER.0,
        version: TUER.1,
        rechne: rechne_tuer,
    },
    Verfahren {
        name: RAUM.0,
        version: RAUM.1,
        rechne: rechne_raum,
    },
];

pub(crate) fn tuerschritt(id: u32) -> String {
    format!("tuer_{id}")
}
pub(crate) fn raumschritt(key: &str) -> String {
    format!("raum_{}", &pruefsumme(&key)[..16])
}

fn rechnen(tueren: &[Tuerbefund], raeume: &[Raumbefund], book: &Book) -> R<Rechenstand> {
    let w = &book.barrierefrei.wege;
    let mut m = Rechenmodell::default();
    for t in tueren {
        let name = tuerschritt(t.id);
        let objekt = book.identity.key(&format!("item/{}", t.id));
        let mut e = Vec::new();
        let mut werte = vec![
            ("rohbau_breite", t.rohbau[0]),
            ("rohbau_hoehe", t.rohbau[1]),
        ];
        let mut ergebnisse = vec![("rohbauflaeche", "m²")];
        if let Some([b, h]) = t.licht {
            werte.extend([("licht_breite", b), ("licht_hoehe", h)]);
            ergebnisse.extend([("abzug_breite", "m"), ("abzug_hoehe", "m")]);
        }
        let stand = pruefsumme(&werte)[..16].to_string();
        for (n, v) in werte {
            let key = format!("{name}/{n}");
            m.eingabe(
                key.clone(),
                Eingabe::neu(Art::Geometrie, v, "m", &objekt, &stand),
            );
            e.push(key);
        }
        if t.licht.is_some() {
            for (g, soll, reserve) in [
                (Groesse::Tuerbreite, "soll_breite", "reserve_breite"),
                (Groesse::Tuerhoehe, "soll_hoehe", "reserve_hoehe"),
            ] {
                let key = format!("{name}/{soll}");
                if sollwert(&mut m, &mut e, key, w.grenze(book, g)) {
                    ergebnisse.push((reserve, "m"));
                }
            }
        }
        m.schritt(&name, TUER, REGEL, e, &ergebnisse);
    }
    for r in raeume {
        let name = raumschritt(&r.key);
        let mut werte = vec![("okff", r.hoehe.okff), ("ukfd", r.hoehe.ukfd)];
        let mut ergebnisse = vec![("raumhoehe", "m")];
        if let Some(x) = &r.engste {
            werte.extend([
                ("x1", x.von.x),
                ("y1", x.von.y),
                ("x2", x.bis.x),
                ("y2", x.bis.y),
            ]);
            ergebnisse.push(("breite", "m"));
        }
        let stand = pruefsumme(&werte)[..16].to_string();
        let mut e = Vec::new();
        for (n, v) in werte {
            let key = format!("{name}/{n}");
            m.eingabe(
                key.clone(),
                Eingabe::neu(Art::Geometrie, v, "m", &name, &stand),
            );
            e.push(key);
        }
        let mut soll = vec![(Groesse::Raumhoehe, "soll_hoehe", "reserve_hoehe")];
        if r.engste.is_some() {
            soll.push((Groesse::Durchgangsbreite, "soll_breite", "reserve_breite"));
        }
        for (g, soll, reserve) in soll {
            let key = format!("{name}/{soll}");
            if sollwert(&mut m, &mut e, key, w.grenze(book, g)) {
                ergebnisse.push((reserve, "m"));
            }
        }
        m.schritt(&name, RAUM, REGEL, e, &ergebnisse);
    }
    abschliessen(m, "Breiten und Höhen", book, VERFAHREN)
}

/// Grenzwert als Eingabe des Rechenstands. `false`, wenn er fehlt.
pub(super) fn sollwert(
    m: &mut Rechenmodell,
    e: &mut Vec<String>,
    key: String,
    grenze: R<&Grenzwert>,
) -> bool {
    let Ok(x) = grenze else { return false };
    let objekt = format!("{} · {}", x.profilname(), x.fundstelle);
    let objekt: String = objekt.chars().take(192).collect();
    m.eingabe(
        key.clone(),
        Eingabe::neu(Art::Randbedingung, x.wert, "m", &objekt, &x.stand),
    );
    e.push(key);
    true
}

/// Belegt das Rechenmodell mit seinem Inhalt und rechnet es.
pub(super) fn abschliessen(
    mut m: Rechenmodell,
    was: &str,
    book: &Book,
    verfahren: &[Verfahren],
) -> R<Rechenstand> {
    let index = book.meta.revision.trim();
    m.fachmodell = Some(Herkunft {
        objekt: format!("{was} {}", &pruefsumme(&m.eingaben)[..16]),
        stand: if index.is_empty() {
            "ohne Planindex".into()
        } else {
            index.chars().take(192).collect()
        },
    });
    let mut s = Rechenstand::default();
    s.uebernehme(m)?;
    s.rechne(verfahren)?;
    Ok(s)
}

/// Wert zu einem Namen unabhängig vom Schritt, zu dem die Eingabe gehört.
pub(super) fn wert(w: &Werte, name: &str) -> R<Option<f64>> {
    let ende = format!("/{name}");
    match w.schluessel().find(|k| k.ends_with(&ende)) {
        Some(k) => w.get(k, "m").map(Some),
        None => Ok(None),
    }
}
pub(super) fn pflicht(w: &Werte, name: &str) -> R<f64> {
    wert(w, name)?.ok_or_else(|| format!("Eingabe {name} fehlt."))
}

fn rechne_tuer(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let (b, h) = (pflicht(w, "rohbau_breite")?, pflicht(w, "rohbau_hoehe")?);
    a.wert("rohbauflaeche", b * h);
    for (was, roh, abzug, reserve) in [
        ("breite", b, "abzug_breite", "reserve_breite"),
        ("hoehe", h, "abzug_hoehe", "reserve_hoehe"),
    ] {
        let Some(licht) = wert(w, &format!("licht_{was}"))? else {
            continue;
        };
        a.wert(abzug, roh - licht);
        if let Some(soll) = wert(w, &format!("soll_{was}"))? {
            a.wert(reserve, licht - soll);
        }
    }
    Ok(a)
}

fn rechne_raum(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let hoehe = pflicht(w, "ukfd")? - pflicht(w, "okff")?;
    a.wert("raumhoehe", hoehe);
    if let Some(soll) = wert(w, "soll_hoehe")? {
        a.wert("reserve_hoehe", hoehe - soll);
    }
    if let Some(x1) = wert(w, "x1")? {
        let breite = (pflicht(w, "x2")? - x1).hypot(pflicht(w, "y2")? - pflicht(w, "y1")?);
        a.wert("breite", breite);
        if let Some(soll) = wert(w, "soll_breite")? {
            a.wert("reserve_breite", breite - soll);
        }
    }
    Ok(a)
}
