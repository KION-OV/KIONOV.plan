//! Prüfung einer Rückgabe. Sie ändert nichts am Projekt, sondern nennt je
//! Teil den Unterschied zum abgegebenen Stand und alles, was eine
//! Übernahme verhindert.
use super::abgabe::{angebote, herkunft, Herkunft};
use super::netz::Zustand;
use super::obj::{Kennung, Marke, Objekt};
use super::vergleich::{einrasten, vergleichen, Vergleich};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    Unveraendert,
    Geaendert,
    Fehlt,
    Gesperrt,
}
impl Stand {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Unveraendert => "Unverändert",
            Self::Geaendert => "Geändert",
            Self::Fehlt => "Fehlt",
            Self::Gesperrt => "Gesperrt",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Zeile {
    pub nr: u32,
    pub name: String,
    pub stand: Stand,
    pub fehler: Vec<String>,
    pub hinweise: Vec<String>,
    pub vorher: Zustand,
    pub nachher: Option<Zustand>,
    pub vergleich: Option<Vergleich>,
    /// Rückgabe in Projektkoordinaten, unveränderte Punkte exakt.
    pub netz: Option<Netz>,
}

#[derive(Clone, Debug)]
pub(super) struct Pruefung {
    pub projekt: String,
    pub stand: u64,
    pub abgabe: String,
    pub datei: String,
    /// Gründe, aus denen nichts aus der Datei übernommen wird.
    pub sperren: Vec<String>,
    pub hinweise: Vec<String>,
    pub zeilen: Vec<Zeile>,
}
impl Pruefung {
    pub fn zeile(&self, nr: u32) -> Option<&Zeile> {
        self.zeilen.iter().find(|z| z.nr == nr)
    }
    pub fn uebernehmbar(&self, nr: u32) -> bool {
        self.sperren.is_empty() && self.zeile(nr).is_some_and(|z| z.stand == Stand::Geaendert)
    }
    pub fn anzahl(&self, s: Stand) -> usize {
        self.zeilen.iter().filter(|z| z.stand == s).count()
    }
}

struct Datei {
    objekte: Vec<Objekt>,
    namen: Vec<Option<Kennung>>,
}
impl Datei {
    /// Objekte zu einer Kennung, dazu ob sie nur am Material hängt.
    fn suchen(&self, abgabe: &str, marke: Marke) -> (Vec<usize>, bool) {
        let namentlich = (0..self.objekte.len())
            .filter(|&i| self.namen[i].as_ref().is_some_and(|k| k.marke == marke))
            .collect::<Vec<usize>>();
        if !namentlich.is_empty() {
            return (namentlich, false);
        }
        let soll = (abgabe.to_owned(), marke);
        let material = (0..self.objekte.len())
            .filter(|&i| {
                let m = &self.objekte[i].materialien;
                self.namen[i].is_none() && m.len() == 1 && m.contains(&soll)
            })
            .collect::<Vec<usize>>();
        let ueber = !material.is_empty();
        (material, ueber)
    }
    fn titel(&self, i: usize) -> String {
        let t = self.objekte[i].name.trim();
        if t.is_empty() {
            "ohne Namen".into()
        } else {
            format!("„{t}“")
        }
    }
    /// Genau eine Abgabe darf in den Objekt- und Materialnamen vorkommen.
    fn abgabe(&self) -> R<String> {
        let ids = self
            .namen
            .iter()
            .flatten()
            .map(|k| k.abgabe.as_str())
            .chain(
                self.objekte
                    .iter()
                    .flat_map(|o| o.materialien.iter().map(|(id, _)| id.as_str())),
            )
            .collect::<BTreeSet<&str>>()
            .into_iter()
            .collect::<Vec<&str>>();
        match ids.as_slice() {
            [] => Err("Die Datei enthält keine KIONOV-Kennung. Objektnamen oder Materialien gingen in Blender verloren.".into()),
            [id] => Ok((*id).to_owned()),
            mehrere => Err(format!(
                "Die Datei mischt mehrere Abgaben: {}. Jede Abgabe einzeln zurückgeben.",
                mehrere.join(", ")
            )),
        }
    }
}

fn aufzaehlen(namen: &[String]) -> String {
    let erste = namen
        .iter()
        .take(4)
        .map(String::as_str)
        .collect::<Vec<&str>>()
        .join(", ");
    if namen.len() > 4 {
        format!("{erste} und {} weitere", namen.len() - 4)
    } else {
        erste
    }
}

/// `Ok(false)` heißt: Der Bezugskörper fehlt. Dann entscheidet der
/// Ersatznachweis über unveränderte Punkte.
fn bezug_pruefen(d: &Datei, a: &Abgabe, tol: f64) -> R<bool> {
    let (treffer, _) = d.suchen(&a.id, Marke::Bezug);
    match treffer.as_slice() {
        [] => Ok(false),
        [i] => {
            let fehler = lage::abweichungen(&lage::bezug(a), &d.objekte[*i].punkte, tol);
            if fehler.is_empty() {
                Ok(true)
            } else {
                Err(fehler.join(" "))
            }
        }
        _ => Err(format!(
            "Der Bezugskörper {} kommt {}-mal vor. In Blender die Kopien löschen.",
            obj::bezugsname(&a.id),
            treffer.len()
        )),
    }
}

fn netzfehler(z: &mut Zeile, n: &Netz, v: &Vergleich, nachher: &Zustand) {
    let vorher = z.vorher;
    let leer = n.entartet(&v.geaendert);
    if leer > 0 {
        z.fehler.push(format!(
            "{leer} geänderte Dreiecke haben keine Fläche. In Blender zusammenfallende Punkte verschmelzen."
        ));
    }
    if nachher.doppelt > vorher.doppelt {
        z.fehler.push(format!(
            "{} Dreiecke liegen doppelt.",
            nachher.doppelt - vorher.doppelt
        ));
    }
    if nachher.mehrfach > vorher.mehrfach {
        z.fehler.push(format!(
            "An {} Kanten treffen mehr als zwei Dreiecke zusammen.",
            nachher.mehrfach - vorher.mehrfach
        ));
    }
    if nachher.gegenlaeufig > vorher.gegenlaeufig {
        z.fehler.push(format!(
            "An {} Kanten wechselt die Flächenrichtung. In Blender die Normalen neu ausrichten.",
            nachher.gegenlaeufig - vorher.gegenlaeufig
        ));
    }
    if vorher.geschlossen() {
        if nachher.randkanten > 0 {
            z.fehler.push(format!(
                "Der Körper ist offen, {} Randkanten. In Blender schließen.",
                nachher.randkanten
            ));
        } else if nachher.geschlossen() && nachher.volumen <= 0. {
            z.fehler
                .push("Alle Flächen zeigen nach innen. In Blender die Normalen umkehren.".into());
        }
    } else if nachher.randkanten != vorher.randkanten {
        z.hinweise.push(format!(
            "Randkanten der offenen Fläche {} → {}.",
            vorher.randkanten, nachher.randkanten
        ));
    }
}

fn teil_pruefen(d: &Datei, a: &Abgabe, t: &Teil, tol: f64) -> Zeile {
    let mut z = Zeile {
        nr: t.nr,
        name: t.name.clone(),
        stand: Stand::Gesperrt,
        fehler: Vec::new(),
        hinweise: Vec::new(),
        vorher: t.netz.zustand(),
        nachher: None,
        vergleich: None,
        netz: None,
    };
    let kennung = obj::material(&a.id, t.nr);
    let (treffer, ueber_material) = d.suchen(&a.id, Marke::Teil(t.nr));
    let i = match treffer.as_slice() {
        [] => {
            z.stand = Stand::Fehlt;
            z.hinweise.push(format!(
                "Kennung {kennung} fehlt in der Rückgabe. Das Original bleibt."
            ));
            return z;
        }
        [i] => *i,
        _ => {
            let namen = treffer.iter().map(|&i| d.titel(i)).collect::<Vec<String>>();
            z.fehler.push(format!(
                "Kennung {kennung} kommt {}-mal vor: {}. In Blender zu einem Objekt vereinen oder die Kopien löschen.",
                treffer.len(),
                aufzaehlen(&namen)
            ));
            return z;
        }
    };
    let o = &d.objekte[i];
    if ueber_material {
        z.hinweise.push(format!(
            "Der Objektname {} trägt keine Kennung mehr. Zugeordnet über das Material {kennung}.",
            d.titel(i)
        ));
    } else if d.namen[i].as_ref().is_some_and(|k| k.kopie) {
        z.hinweise.push(format!(
            "Blender hat das Objekt in {} umbenannt. Die Kennung ist eindeutig.",
            d.titel(i)
        ));
    }
    let fremde = o
        .materialien
        .iter()
        .filter(|(_, m)| *m != Marke::Teil(t.nr))
        .map(|(id, m)| match m {
            Marke::Teil(nr) => obj::material(id, *nr),
            Marke::Bezug => obj::bezugsname(id),
        })
        .collect::<Vec<String>>();
    if !fremde.is_empty() {
        z.fehler.push(format!(
            "Das Objekt enthält auch Flächen von {}. In Blender wieder trennen.",
            aufzaehlen(&fremde)
        ));
    }
    if o.fremd > 0 {
        z.fehler.push(format!(
            "{} Flächen verwenden Punkte eines anderen Objekts.",
            o.fremd
        ));
    }
    if o.unzerlegbar > 0 {
        z.fehler.push(format!(
            "{} Flächen lassen sich nicht in Dreiecke zerlegen. In Blender triangulieren.",
            o.unzerlegbar
        ));
    }
    if o.linien > 0 {
        z.hinweise.push(format!(
            "{} Kurven oder lose Kanten werden nicht übernommen.",
            o.linien
        ));
    }
    let mut n = Netz {
        punkte: o
            .punkte
            .iter()
            .map(|&p| lage::ins_projekt(a.ursprung, p))
            .collect(),
        // Die gespiegelte Y-Achse kehrt den Umlaufsinn wieder um.
        flaechen: o.flaechen.iter().map(|&[a, b, c]| [a, c, b]).collect(),
    };
    if let Err(e) = n.pruefe() {
        z.fehler.push(e);
        return z;
    }
    let lose = n.zustand().lose;
    if lose > 0 {
        n.ohne_lose();
        z.hinweise
            .push(format!("{lose} lose Punkte werden nicht übernommen."));
    }
    let v = vergleichen(&t.netz, &n, tol);
    einrasten(&t.netz, &mut n, &v);
    let nachher = n.zustand();
    if v.gleich() {
        if v.umgeordnet {
            z.hinweise
                .push("Die Punktreihenfolge hat sich geändert, die Form nicht.".into());
        }
    } else {
        netzfehler(&mut z, &n, &v, &nachher);
    }
    z.stand = if !z.fehler.is_empty() {
        Stand::Gesperrt
    } else if v.gleich() {
        Stand::Unveraendert
    } else {
        Stand::Geaendert
    };
    z.nachher = Some(nachher);
    z.vergleich = Some(v);
    z.netz = Some(n);
    z
}

/// `stand` ist der Änderungsstand der Sitzung, `datei` nur der Dateiname.
pub(super) fn pruefen(b: &Book, stand: u64, datei: &str, text: &str) -> R<Pruefung> {
    let objekte = obj::lesen(text)?;
    let namen = objekte
        .iter()
        .map(|o| Kennung::lesen(&o.name))
        .collect::<Vec<Option<Kennung>>>();
    let d = Datei { objekte, namen };
    let id = d.abgabe()?;
    let a = b.blender.abgabe(&id).ok_or_else(|| {
        format!("Die Abgabe {id} gehört nicht zu diesem Projekt oder wurde zurückgenommen.")
    })?;
    let tol = lage::toleranz(a);
    let mut p = Pruefung {
        projekt: b.meta.uid.clone(),
        stand,
        abgabe: id,
        datei: datei.to_owned(),
        sperren: Vec::new(),
        hinweise: Vec::new(),
        zeilen: a
            .teile
            .iter()
            .map(|t| teil_pruefen(&d, a, t, tol))
            .collect(),
    };
    match bezug_pruefen(&d, a, tol) {
        Ok(true) => {}
        Ok(false) => {
            let belegt = p.zeilen.iter().any(|z| {
                z.netz
                    .as_ref()
                    .zip(z.vergleich.as_ref())
                    .is_some_and(|(n, v)| lage::belegt(&n.punkte, &v.zu))
            });
            if belegt {
                p.hinweise.push(
                    "Der Bezugskörper fehlt. Unveränderte Punkte belegen Einheit, Achsen und Lage."
                        .into(),
                );
            } else {
                p.sperren.push(format!(
                    "Der Bezugskörper {} fehlt, und zu wenige Punkte sind unverändert. Einheit und Achsen sind nicht belegt.",
                    obj::bezugsname(&a.id)
                ));
            }
        }
        Err(e) => p.sperren.push(e),
    }
    if !p.sperren.is_empty() {
        // Ohne gesicherte Einheit und Achsen wäre jeder Formvergleich falsch.
        for z in p.zeilen.iter_mut().filter(|z| z.stand != Stand::Fehlt) {
            z.stand = Stand::Gesperrt;
            z.nachher = None;
            z.vergleich = None;
            z.netz = None;
        }
    }

    let zugeordnet = a
        .teile
        .iter()
        .map(|t| Marke::Teil(t.nr))
        .chain([Marke::Bezug])
        .flat_map(|m| d.suchen(&a.id, m).0)
        .collect::<BTreeSet<usize>>();
    let uebrig = (0..d.objekte.len())
        .filter(|i| !zugeordnet.contains(i) && !d.objekte[*i].flaechen.is_empty())
        .map(|i| d.titel(i))
        .collect::<Vec<String>>();
    if !uebrig.is_empty() {
        p.hinweise.push(format!(
            "Ohne gültige Kennung und nicht übernommen: {}.",
            aufzaehlen(&uebrig)
        ));
    }
    let heute = angebote(b);
    for (z, t) in p.zeilen.iter_mut().zip(&a.teile) {
        if z.stand == Stand::Fehlt {
            continue;
        }
        match herkunft(&heute, t) {
            Herkunft::Gleich => {}
            Herkunft::Geaendert => z.hinweise.push(format!(
                "Das Original wurde seit der Abgabe vom {} geändert. Der Vergleich gilt für den abgegebenen Stand.",
                a.datum
            )),
            Herkunft::Entfernt => z.hinweise.push(
                "Das Original gibt es im Projekt nicht mehr. Der Vergleich gilt für den abgegebenen Stand."
                    .into(),
            ),
        }
    }
    Ok(p)
}
