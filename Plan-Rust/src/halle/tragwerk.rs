//! Stützen und Binder, die Halle und Tiefgarage im Tragwerk führen. Jede
//! Stelle hat einen festen Namen, etwa „S3-1“. Ihre Nummer im Tragwerk bleibt,
//! solange es die Stelle gibt. Verweise von Statik, Mengen und Preisen bleiben
//! damit gültig, wenn sich der Achsabstand ändert.
use super::*;
use crate::stellplatz::{quer, richtung};
use crate::stuetze::{Kante, Stuetze, Traeger, Tragwerk};

/// Was laut Angaben im Tragwerk stehen soll. Nummern vergibt das Ableiten.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Soll {
    pub stuetzen: Vec<(String, Stuetze)>,
    /// Stelle, Binder und die Stellen der beiden Stützen darunter.
    pub binder: Vec<(String, Traeger, [String; 2])>,
}

fn stuetze(ebene: usize, fuss: Pt, drehung: f64, stab: &Stab, oben: Kante, typ: String) -> Stuetze {
    Stuetze {
        id: 0,
        ebene,
        fuss,
        querschnitt: stab.querschnitt.clone(),
        drehung,
        unten: Kante::GESCHOSS,
        oben,
        stoff: stab.stoff.clone(),
        typ,
    }
}

impl Halle {
    pub(super) fn soll(&self, h: &Hoehen) -> Soll {
        let a = &self.angabe;
        let k = self.bauteil().kennung();
        let (x, y) = (richtung(a.drehung), quer(richtung(a.drehung)));
        let ort = |px: f64, py: f64| a.ursprung + x * px + y * py;
        let oben = Kante { versatz: a.hoehe, ..Kante::GESCHOSS };
        let mut out = Soll::default();
        let achsen = a.achsen.lagen();
        for (i, s) in achsen.iter().enumerate() {
            let stelle = |j: usize| format!("S{}-{j}", i + 1);
            for (j, q) in [(1, 0.), (2, a.breite)] {
                let typ = format!("{k} Stütze");
                out.stuetzen.push((stelle(j), stuetze(a.ebene, ort(*s, q), a.drehung, &a.stuetze, oben, typ)));
            }
            let binder = Traeger {
                id: 0,
                ebene: a.ebene,
                a: ort(*s, 0.),
                b: ort(*s, a.breite),
                querschnitt: a.binder.querschnitt.clone(),
                unter_decke: h.decke_unten(a.ebene) - h.z(a.ebene) - a.oberkante(),
                stoff: a.binder.stoff.clone(),
                typ: format!("{k} Binder"),
                von: None,
                bis: None,
            };
            out.binder.push((format!("B{}", i + 1), binder, [stelle(1), stelle(2)]));
        }
        for (g, s) in [(1, 0.), (2, a.laenge())] {
            for i in 1..a.giebelfelder {
                let q = a.breite * i as f64 / a.giebelfelder as f64;
                let typ = format!("{k} Giebelstütze");
                out.stuetzen
                    .push((format!("G{g}-{i}"), stuetze(a.ebene, ort(s, q), a.drehung, &a.stuetze, oben, typ)));
            }
        }
        out
    }
}
impl Garage {
    pub(super) fn soll(&self) -> Soll {
        let a = &self.angabe;
        let typ = format!("{} Stütze", self.bauteil().kennung());
        let mut out = Soll::default();
        for (i, r) in a.stuetzen.iter().enumerate() {
            let u = richtung(r.richtung);
            for j in 0..r.anzahl {
                let fuss = r.anfang + u * (j as f64 * r.abstand);
                let s = stuetze(a.ebene, fuss, r.richtung, &r.stab, Kante::DECKE, typ.clone());
                out.stuetzen.push((format!("S{}-{}", i + 1, j + 1), s));
            }
        }
        out
    }
}

/// Gehört die Stütze oder der Binder noch zu dieser Stelle? Nach dem Löschen
/// kann eine Nummer an ein fremdes Bauteil gehen, der Typname zeigt das.
fn eigen(typ: &str, soll: &str) -> bool {
    typ == soll
}

/// Geführte Nummer einer Stelle, falls das Bauteil noch dazugehört.
pub(super) fn stuetze_zu<'a>(t: &'a Tragwerk, teile: &BTreeMap<String, u32>, stelle: &str, soll: &Stuetze) -> Option<&'a Stuetze> {
    t.stuetzen.get(teile.get(stelle)?).filter(|s| eigen(&s.typ, &soll.typ))
}
pub(super) fn binder_zu<'a>(t: &'a Tragwerk, teile: &BTreeMap<String, u32>, stelle: &str, soll: &Traeger) -> Option<&'a Traeger> {
    t.traeger.get(teile.get(stelle)?).filter(|s| eigen(&s.typ, &soll.typ))
}

/// Bringt das Tragwerk auf den Stand der Angaben. `teile` nennt danach genau
/// die Stellen aus `soll`.
fn setzen(t: &mut Tragwerk, teile: &mut BTreeMap<String, u32>, soll: Soll, kennung: &str) {
    raeumen(t, teile, kennung, |stelle| {
        soll.stuetzen.iter().any(|s| s.0 == stelle) || soll.binder.iter().any(|b| b.0 == stelle)
    });
    let mut neu = BTreeMap::new();
    for (stelle, mut s) in soll.stuetzen {
        s.id = match stuetze_zu(t, teile, &stelle, &s) {
            Some(da) => da.id,
            None => t.naechste_stuetze(),
        };
        neu.insert(stelle, s.id);
        t.stuetzen.insert(s.id, s);
    }
    for (stelle, mut b, enden) in soll.binder {
        b.id = match binder_zu(t, teile, &stelle, &b) {
            Some(da) => da.id,
            None => t.naechster_traeger(),
        };
        b.von = neu.get(&enden[0]).copied();
        b.bis = neu.get(&enden[1]).copied();
        neu.insert(stelle, b.id);
        t.traeger.insert(b.id, b);
    }
    *teile = neu;
}

/// Entfernt geführte Teile, deren Stelle nicht bleibt. Fremde Träger verlieren
/// nur die Verbindung zur Stütze.
fn raeumen(t: &mut Tragwerk, teile: &BTreeMap<String, u32>, kennung: &str, bleibt: impl Fn(&str) -> bool) {
    let gehoert = |typ: &str| typ.strip_prefix(kennung).is_some_and(|r| r.starts_with(' '));
    for (stelle, id) in teile.iter().filter(|(s, _)| !bleibt(s)) {
        if stelle.starts_with('B') {
            if t.traeger.get(id).is_some_and(|b| gehoert(&b.typ)) {
                t.traeger.remove(id);
            }
        } else if t.stuetzen.get(id).is_some_and(|s| gehoert(&s.typ)) {
            t.stuetzen.remove(id);
            for b in t.traeger.values_mut() {
                for ende in [&mut b.von, &mut b.bis] {
                    if *ende == Some(*id) {
                        *ende = None;
                    }
                }
            }
        }
    }
}

impl Hallenbau {
    /// Leitet Stützen und Binder eines Bauteils neu ab.
    pub(super) fn ableiten(&mut self, b: Bauteil, t: &mut Tragwerk, h: &Hoehen) {
        let kennung = b.kennung();
        match b {
            Bauteil::Halle(id) => {
                if let Some(x) = self.hallen.get_mut(&id) {
                    let soll = x.soll(h);
                    setzen(t, &mut x.teile, soll, &kennung);
                }
            }
            Bauteil::Garage(id) => {
                if let Some(x) = self.garagen.get_mut(&id) {
                    let soll = x.soll();
                    setzen(t, &mut x.teile, soll, &kennung);
                }
            }
        }
    }
    /// Entfernt das Bauteil mit seinen geführten Teilen und nennt den Titel.
    pub(super) fn entfernen(&mut self, b: Bauteil, t: &mut Tragwerk) -> Option<String> {
        let (titel, teile) = match b {
            Bauteil::Halle(id) => self.hallen.remove(&id).map(|h| (h.titel(), h.teile))?,
            Bauteil::Garage(id) => self.garagen.remove(&id).map(|g| (g.titel(), g.teile))?,
        };
        raeumen(t, &teile, &b.kennung(), |_| false);
        Some(titel)
    }
}
