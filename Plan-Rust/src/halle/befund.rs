//! Prüfung gegen das aktuelle Modell. Nichts davon ändert das Projekt. Die
//! Befunde sind Hinweise zur Geometrie, kein Nachweis. Ohne Quelle gibt es kein
//! Grenzmaß, dann zählt das geplante Maß und die Vorgabe steht als offen da.
use super::garage::{plan, Umfeld, EPS_FLAECHE};
use super::tragwerk::{binder_zu, stuetze_zu, Soll};
use super::*;
use crate::kern::{Doc, Kind};
use crate::stellplatz::{Engstelle, Feld, BERUEHRT};
use crate::teilgeschoss::schnittflaeche;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Thema {
    /// Geführte Stützen oder Binder weichen von den Angaben ab.
    Tragwerk,
    Decke,
    Stellplatz,
    Fahrgasse,
    Hoehe,
    Ueberschneidung,
    Rand,
    Rampe,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub bauteil: Bauteil,
    pub thema: Thema,
    pub text: String,
    /// „Nachführen“ behebt den Befund.
    pub nachfuehrbar: bool,
}

pub(crate) fn geschoss(b: &Book, i: usize) -> String {
    b.level_label(i, 0, false)
}

fn m(v: f64) -> String {
    format!("{} m", zahl(v, 2))
}
/// „S-01“, „S-01 und S-02“ oder „S-01, S-02 und 3 weitere“.
fn aufzaehlen(namen: &[String]) -> String {
    match namen {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} und {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} und {} weitere", rest.len()),
    }
}

struct Liste {
    bauteil: Bauteil,
    out: Vec<Befund>,
}
impl Liste {
    fn neu(&mut self, thema: Thema, nachfuehrbar: bool, text: String) {
        self.out.push(Befund { bauteil: self.bauteil, thema, text, nachfuehrbar });
    }

    /// Vergleicht die geführten Teile mit den Angaben.
    fn tragwerk(&mut self, book: &Book, teile: &BTreeMap<String, u32>, soll: &Soll) {
        let t = &book.tragwerk;
        let (mut fehlt, mut anders) = (0, Vec::new());
        for (stelle, s) in &soll.stuetzen {
            match stuetze_zu(t, teile, stelle, s) {
                None => fehlt += 1,
                Some(da) => {
                    if !gleich(da.fuss, s.fuss) || (&da.querschnitt, &da.stoff, da.ebene) != (&s.querschnitt, &s.stoff, s.ebene) {
                        anders.push(da.kennung());
                    } else {
                        let h = Hoehen::aus(book);
                        let ((u, o), (v, p)) = (da.z(&h), s.z(&h));
                        if (u - v).abs() > BERUEHRT || (o - p).abs() > BERUEHRT || (da.drehung - s.drehung).abs() > 0.01 {
                            anders.push(da.kennung());
                        }
                    }
                }
            }
        }
        for (stelle, b, _) in &soll.binder {
            match binder_zu(t, teile, stelle, b) {
                None => fehlt += 1,
                Some(da) => {
                    let lage = gleich(da.a, b.a) && gleich(da.b, b.b);
                    let hoehe = (da.unter_decke - b.unter_decke).abs() <= BERUEHRT;
                    let stab = (&da.querschnitt, &da.stoff, da.ebene) == (&b.querschnitt, &b.stoff, b.ebene);
                    if !(lage && hoehe && stab) {
                        anders.push(da.kennung());
                    }
                }
            }
        }
        match fehlt {
            0 => {}
            1 => self.neu(Thema::Tragwerk, true, "Eine Stütze oder ein Binder fehlt im Tragwerk".into()),
            n => self.neu(Thema::Tragwerk, true, format!("{n} Stützen oder Binder fehlen im Tragwerk")),
        }
        if !anders.is_empty() {
            let wort = if anders.len() == 1 { "weicht" } else { "weichen" };
            let text = format!("{} {wort} von den Angaben ab. Nachführen stellt den Stand der Angaben her", aufzaehlen(&anders));
            self.neu(Thema::Tragwerk, true, text);
        }
    }

    fn halle(&mut self, doc: &Doc, book: &Book, x: &Halle) {
        let h = Hoehen::aus(book);
        self.tragwerk(book, &x.teile, &x.soll(&h));
        let a = &x.angabe;
        let hoch = a.oberkante() + a.dach.as_ref().map_or(0., |d| d.aufbau.dicke());
        if let Some(haus) = &book.house {
            // Eine Halle neben dem Gebäude darf höher sein als das Geschoss.
            let Some(umriss) = grundflaeche(a) else { return };
            let oben = haus.levels.get(a.ebene + 1).map(|l| &l.plate).unwrap_or(&haus.roof);
            let licht = h.decke_unten(a.ebene) - h.z(a.ebene);
            let unter_decke = oben.outline.len() >= 3 && schnittflaeche(&umriss, &oben.outline) > EPS_FLAECHE;
            if unter_decke && hoch > licht + BERUEHRT {
                let text = format!(
                    "Die Halle ist {} hoch und stößt durch die Decke in {}. Das Geschoss höher machen oder die Halle daneben stellen",
                    m(hoch),
                    m(licht)
                );
                self.neu(Thema::Decke, false, text);
            }
        }
        let waende = plan(doc, book, a.ebene).items.iter().filter(|i| i.kind == Kind::Wall);
        let soll = x.soll(&h);
        let getroffen = waende.clone().any(|w| {
            let l = w.a.dist(w.b).max(EPS);
            let n = Pt::new(-(w.b.y - w.a.y) / l, (w.b.x - w.a.x) / l) * (w.thick / 2.);
            let k = [w.a + n, w.b + n, w.b - n, w.a - n];
            soll.stuetzen.iter().any(|(_, s)| schnittflaeche(&k, &s.kontur()) > EPS_FLAECHE)
        });
        if getroffen {
            self.neu(Thema::Ueberschneidung, false, "Eine Wand steht in einer Hallenstütze. Wand oder Halle verschieben".into());
        }
    }

    /// Nennt eine Engstelle, wenn sie das geforderte oder geplante Maß
    /// unterschreitet.
    fn eng(&mut self, thema: Thema, titel: &str, f: &Feld, e: &Engstelle, v: Option<&Vorgabe>) {
        let frei = e.breite();
        let (soll, woher) = match v {
            Some(v) => (v.wert, format!("Gefordert sind {} ({})", m(v.wert), v.herkunft())),
            None => (f.breite, format!("Geplant sind {}, die Mindestbreite ist noch offen", m(f.breite))),
        };
        if frei + BERUEHRT >= soll {
            return;
        }
        let rat = if thema == Thema::Stellplatz { "den Stellplatz verschieben" } else { "die Fahrgasse verlegen" };
        let namen = aufzaehlen(&e.namen);
        let text = if frei <= BERUEHRT {
            format!("{titel} ist durch {namen} versperrt. {woher}. Hindernis versetzen oder {rat}")
        } else {
            format!(
                "{titel} wird durch {namen} zu schmal, es bleiben {}. {woher}. Hindernis um {} versetzen oder {rat}",
                m(frei),
                m(soll - frei)
            )
        };
        self.neu(thema, false, text);
    }

    fn garage(&mut self, doc: &Doc, book: &Book, x: &Garage) {
        self.tragwerk(book, &x.teile, &x.soll());
        let a = &x.angabe;
        let v = &a.vorgaben;
        let umfeld = Umfeld::aus(doc, book, a.ebene);
        // Zu klein geplant, unabhängig von Hindernissen.
        let klein = |ist: f64, v: &Option<Vorgabe>| v.clone().filter(|v| ist + BERUEHRT < v.wert);
        let mut ab = 1;
        for r in &a.reihen {
            let bis = ab + r.anzahl - 1;
            let titel = if ab == bis { format!("Stellplatz {ab} ist") } else { format!("Stellplätze {ab} bis {bis} sind") };
            for (ist, wort, v) in [(r.breite, "breit", &v.platzbreite), (r.laenge, "lang", &v.platzlaenge)] {
                if let Some(v) = klein(ist, v) {
                    let text = format!("{titel} mit {} {wort} geplant. Gefordert sind {} ({})", m(ist), m(v.wert), v.herkunft());
                    self.neu(Thema::Stellplatz, false, text);
                }
            }
            ab = bis + 1;
        }
        let plaetze = a.plaetze();
        for p in &plaetze {
            if let Some(e) = umfeld.platz(&p.feld) {
                self.eng(Thema::Stellplatz, &format!("Stellplatz {}", p.nummer), &p.feld, &e, v.platzbreite.as_ref());
            }
        }
        let gassen: Vec<Feld> = a.gassen.iter().map(Fahrgasse::feld).collect();
        for (i, f) in gassen.iter().enumerate() {
            let titel = format!("Fahrgasse {}", i + 1);
            if let Some(v) = klein(f.breite, &v.gassenbreite) {
                let text = format!("{titel} ist mit {} breit geplant. Gefordert sind {} ({})", m(f.breite), m(v.wert), v.herkunft());
                self.neu(Thema::Fahrgasse, false, text);
            }
            if let Some(e) = umfeld.gasse(f) {
                self.eng(Thema::Fahrgasse, &titel, f, &e, v.gassenbreite.as_ref());
            }
        }

        let konturen: Vec<(String, [Pt; 4])> = plaetze
            .iter()
            .map(|p| (format!("Stellplatz {}", p.nummer), p.feld.kontur()))
            .chain(gassen.iter().enumerate().map(|(i, f)| (format!("Fahrgasse {}", i + 1), f.kontur())))
            .collect();
        for (i, (name, k)) in konturen.iter().enumerate().take(plaetze.len()) {
            // Fahrgassen dürfen sich kreuzen, Stellplätze nicht.
            let andere = konturen[i + 1..].iter().find(|(_, q)| nah(k, q) && schnittflaeche(k, q) > EPS_FLAECHE);
            if let Some((n, _)) = andere {
                self.neu(Thema::Ueberschneidung, false, format!("{name} überschneidet {n}. Eine der beiden Flächen verschieben"));
            }
        }
        if let Some(u) = umriss(book, a.ebene) {
            let draussen: Vec<String> = konturen
                .iter()
                .filter(|(_, k)| crate::platte::flaeche(k).abs() - schnittflaeche(k, u) > EPS_FLAECHE)
                .map(|x| x.0.clone())
                .collect();
            if !draussen.is_empty() {
                let wort = if draussen.len() == 1 { "ragt" } else { "ragen" };
                self.neu(Thema::Rand, false, format!("{} {wort} über den Rand der Bodenplatte", aufzaehlen(&draussen)));
            }
        }
        let hoehe = lichte_hoehe(book, a);
        if let Some(v) = v.lichte_hoehe.as_ref().filter(|v| hoehe.licht + BERUEHRT < v.wert) {
            let text = format!(
                "Die lichte Höhe {} beträgt {}. Gefordert sind {} ({}). Unterzug, Leitungen oder Geschosshöhe ändern",
                hoehe.ort,
                m(hoehe.licht),
                m(v.wert),
                v.herkunft()
            );
            self.neu(Thema::Hoehe, false, text);
        }
        if let Some(crate::erschliessung::Bauteil::Rampe(id)) = a.rampe {
            match book.erschliessung.rampen.get(&id) {
                None => self.neu(Thema::Rampe, false, format!("Die Rampe RA-{id:02} gibt es nicht mehr. Eine andere Rampe wählen")),
                Some(r) if r.angabe.von != a.ebene && r.angabe.nach() != a.ebene => {
                    let text = format!("Die Rampe RA-{id:02} erreicht {} nicht", geschoss(book, a.ebene));
                    self.neu(Thema::Rampe, false, text);
                }
                _ => {}
            }
        }
    }
}

fn gleich(a: Pt, b: Pt) -> bool {
    a.dist(b) <= BERUEHRT
}
/// Schneller Vergleich der umschließenden Kreise vor der genauen Rechnung.
fn nah(a: &[Pt; 4], b: &[Pt; 4]) -> bool {
    let mitte = |k: &[Pt; 4]| (k[0] + k[2]) * 0.5;
    mitte(a).dist(mitte(b)) < (a[0].dist(a[2]) + b[0].dist(b[2])) / 2.
}
fn umriss(book: &Book, ebene: usize) -> Option<&Vec<Pt>> {
    let u = &book.house.as_ref()?.levels.get(ebene)?.plate.outline;
    (u.len() >= 3).then_some(u)
}

/// Außenkante der Halle im Grundriss.
pub(super) fn grundflaeche(a: &Hallenangabe) -> Option<Vec<Pt>> {
    let (ax, ay) = (a.stuetze.querschnitt.breite() / 2., a.stuetze.querschnitt.tiefe() / 2.);
    let d = a.wand.as_ref().map_or(0., |w| w.aufbau.dicke());
    let x = crate::stellplatz::richtung(a.drehung);
    let y = crate::stellplatz::quer(x);
    let ort = |px: f64, py: f64| a.ursprung + x * px + y * py;
    let (l, b) = (a.laenge() + ax + d, a.breite + ay + d);
    (l > 0.).then(|| vec![ort(-ax - d, -ay - d), ort(l, -ay - d), ort(l, b), ort(-ax - d, b)])
}

/// Alle Befunde in der Reihenfolge der Bauteile.
pub(crate) fn befunde(doc: &Doc, book: &Book) -> Vec<Befund> {
    let b = &book.hallenbau;
    let mut out = Vec::new();
    for h in b.hallen.values() {
        let mut l = Liste { bauteil: h.bauteil(), out: Vec::new() };
        l.halle(doc, book, h);
        out.extend(l.out);
    }
    for g in b.garagen.values() {
        let mut l = Liste { bauteil: g.bauteil(), out: Vec::new() };
        l.garage(doc, book, g);
        out.extend(l.out);
    }
    out
}

/// Angaben, die das Projekt noch festlegen muss. Ohne sie bleiben Prüfung oder
/// Menge unvollständig.
pub(crate) fn offene_vorgaben(book: &Book, b: Bauteil) -> Vec<String> {
    let mut out = Vec::new();
    match b {
        Bauteil::Halle(id) => {
            let Some(a) = book.hallenbau.hallen.get(&id).map(|h| &h.angabe) else { return out };
            if a.wand.is_none() {
                out.push("Wandaufbau".into());
            }
            if a.dach.is_none() {
                out.push("Dachaufbau".into());
            }
            for (wo, h) in [("Wand", &a.wand), ("Dach", &a.dach)] {
                match h.as_ref().map(|h| &h.aufbau) {
                    Some(Aufbau::Trapezblech { gewicht: None, .. }) => {
                        out.push(format!("{wo}: Flächengewicht des Trapezblechs nach Hersteller, die Masse fehlt"));
                    }
                    Some(Aufbau::Hohldiele { hohlanteil: None, .. }) => {
                        out.push(format!("{wo}: Hohlraumanteil der Hohldielen nach Hersteller, die Betonmenge fehlt"));
                    }
                    _ => {}
                }
            }
        }
        Bauteil::Garage(id) => {
            let Some(a) = book.hallenbau.garagen.get(&id).map(|g| &g.angabe) else { return out };
            out.extend(a.vorgaben.liste().iter().filter(|x| x.1.is_none()).map(|x| x.0.to_owned()));
            if a.gassen.is_empty() {
                out.push("Fahrgasse".into());
            }
            if a.rampe.is_none() {
                out.push("Rampe oder andere Zufahrt".into());
            }
        }
    }
    out
}
