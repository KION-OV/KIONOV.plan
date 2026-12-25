//! STR-18: Änderungsauftrag aus der Bemessung. PLAN zeigt, was sich im Modell
//! ändert, prüft es wie jede andere Bearbeitung und übernimmt es als einen
//! Schritt. Ohne Klick ändert sich nichts. Der Auftrag ist keine Freigabe.
//!
//! Ob ein Fundament angelegt ist, liest PLAN jedes Mal aus dem Modell. Nach
//! einer Rücknahme steht es deshalb wieder als offen da.
use super::*;
use crate::baukoerper::gruendung::{
    tragwerk::{self as gruendung, Vorgabe},
    Base, Form,
};
use crate::baukoerper::Kind as Koerperart;
use crate::detail_ui::button;
use crate::ebenen;
use crate::stuetze::{Auftrag as Stabauftrag, Hoehen, Profilreihe, Querschnitt, Teil};
use crate::tragangaben::{bauteile, Ziel};
use std::collections::{BTreeMap, BTreeSet};
use tragwerk::{Modellauftrag, Modellfundament, Modellmass, Modellwert};

/// Kleinste Abweichung in Metern, ab der ein Maß als anders gilt. Derselbe
/// Wert wie im Tragwerk.
const GLEICH: f64 = 0.0005;

fn mm(m: f64) -> String {
    format!("{:.1}", m * 1000.)
        .replace(".0", "")
        .replace('.', ",")
}
/// Der Auftrag gilt nur, solange das Modell noch das alte Maß hat.
fn setzen(ist: &mut f64, [alt, neu]: [f64; 2]) -> R<()> {
    if (*ist - alt).abs() >= GLEICH {
        return Err(format!(
            "Im Modell stehen {} mm, der Auftrag geht von {} mm aus.",
            mm(*ist),
            mm(alt)
        ));
    }
    *ist = neu;
    Ok(())
}
/// „HEB 200“ und „HE 200 B“ meinen dasselbe Profil.
fn profil(name: &str) -> R<Querschnitt> {
    let kurz: String = name
        .to_uppercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let (reihe, zahl) = if let Some(n) = kurz.strip_prefix("HEA") {
        (Some(Profilreihe::Hea), n)
    } else if let Some(n) = kurz.strip_prefix("HEB") {
        (Some(Profilreihe::Heb), n)
    } else if let Some(n) = kurz.strip_prefix("HE").and_then(|n| n.strip_suffix('A')) {
        (Some(Profilreihe::Hea), n)
    } else if let Some(n) = kurz.strip_prefix("HE").and_then(|n| n.strip_suffix('B')) {
        (Some(Profilreihe::Heb), n)
    } else {
        (None, "")
    };
    let q = reihe
        .zip(zahl.parse().ok())
        .map(|(reihe, nenn)| Querschnitt::Profil { reihe, nenn })
        .ok_or_else(|| format!("Das Profil {name} gibt es im Plan nicht."))?;
    q.pruefe()?;
    Ok(q)
}
fn stab_setzen(book: &mut Book, teil: Teil, wert: &Modellwert) -> R<()> {
    // Bei Stützen folgt die Zuordnung wie im Tragwerk aus der Drehung.
    let (mut q, breite_zuerst) = match teil {
        Teil::Stuetze(id) => {
            let s = book.tragwerk.stuetzen.get(&id).ok_or("Die Stütze fehlt.")?;
            let viertel = (s.drehung / 90.).round();
            (s.querschnitt.clone(), viertel.rem_euclid(2.) == 1.)
        }
        Teil::Traeger(id) => {
            let t = book.tragwerk.traeger.get(&id).ok_or("Der Träger fehlt.")?;
            (t.querschnitt.clone(), true)
        }
    };
    match (&mut q, wert) {
        (Querschnitt::Rechteck { breite, tiefe }, Modellwert::Breite(w)) => {
            setzen(if breite_zuerst { breite } else { tiefe }, *w)?
        }
        (Querschnitt::Rechteck { breite, tiefe }, Modellwert::Hoehe(w)) => {
            setzen(if breite_zuerst { tiefe } else { breite }, *w)?
        }
        (Querschnitt::Profil { .. }, Modellwert::Profil([alt, neu])) => {
            if profil(alt)? != q {
                return Err(format!(
                    "Im Modell steht {}, der Auftrag geht von {alt} aus.",
                    q.text()
                ));
            }
            q = profil(neu)?;
        }
        _ => return Err("Diesen Querschnitt in den Eigenschaften des Stabs ändern.".into()),
    }
    let auftrag = Stabauftrag::Querschnitt {
        teil,
        querschnitt: q,
    };
    let hoehen = Hoehen::aus(book);
    book.tragwerk = auftrag.anwenden(&book.tragwerk, &hoehen)?.0;
    Ok(())
}
fn wand_setzen(doc: &mut Doc, book: &mut Book, ebene: usize, id: u32, w: [f64; 2]) -> R<()> {
    if book.walls.contains_key(&id) {
        return Err("Die Dicke folgt aus dem Wandaufbau. Den Aufbau im Plan ändern.".into());
    }
    let plan: &mut Doc = match &mut book.house {
        Some(h) if h.active != ebene => &mut h.levels[ebene].plan,
        _ => &mut *doc,
    };
    let wand = plan
        .items
        .iter_mut()
        .find(|i| i.id == id && i.kind == Kind::Wall)
        .ok_or("Die Wand fehlt.")?;
    setzen(&mut wand.thick, w)?;
    crate::kern::validate(plan)?;
    book.sync(doc);
    Ok(())
}
/// Geschossplatte, Dachplatte oder freie Platte. Bei Geschossplatten bleibt
/// wie im Geschossdialog die lichte Höhe gleich. Die Geschosse darüber folgen.
fn platte_setzen(doc: &mut Doc, book: &mut Book, key: &str, w: [f64; 2]) -> R<Vec<String>> {
    let geschosse = book.house.as_ref().map_or(0, |h| h.levels.len());
    let ix = (0..geschosse).find(|i| book.identity.key(&format!("slab/{i}")) == key);
    let dach = geschosse > 0 && book.identity.key("roof-slab") == key;
    if ix.is_some() || dach {
        let (mut d, mut b) = (doc.clone(), book.clone());
        let h = b.house.as_mut().ok_or("Das Gebäudemodell fehlt.")?;
        let aktiv = h.active;
        h.switch(&mut d, ix.unwrap_or(aktiv));
        let mut e = ebenen::Edit::from(h);
        if dach {
            setzen(&mut e.roof, w)?;
        } else if e.holz.is_some() {
            return Err("Die Dicke folgt aus der Balkenlage. Diese im Plan ändern.".into());
        } else {
            setzen(&mut e.thick, w)?;
        }
        let mut r = ebenen::revise(&d, &b, &e)?;
        if let Some(h) = &mut r.book.house {
            h.switch(&mut r.doc, aktiv);
        }
        (*doc, *book) = (r.doc, r.book);
        return Ok(r.follows);
    }
    let platte = book
        .volumes
        .bodies
        .iter_mut()
        .find(|k| k.kind == Koerperart::Slab && format!("koerper/{}", k.id) == key)
        .ok_or("Dieses Maß im Plan von Hand ändern.")?;
    setzen(&mut platte.depth, w)?;
    platte.check()?;
    Ok(vec![])
}
/// Setzt ein Maß in einen Entwurf ein. Liefert die Folgen für andere Bauteile.
fn mass_setzen(doc: &mut Doc, book: &mut Book, m: &Modellmass) -> R<Vec<String>> {
    let wert = m
        .wert
        .as_ref()
        .ok_or("Der Wert ist nicht eindeutig. Im Plan von Hand ändern.")?;
    let teil = bauteile(doc, book)
        .into_iter()
        .find(|t| t.key == m.bauteil)
        .ok_or("Dafür gibt es im Plan kein eigenes Bauteil. Von Hand ändern.")?;
    match (teil.ziel, wert) {
        (Ziel::Stab(stab), wert) => stab_setzen(book, stab, wert).map(|()| vec![]),
        (Ziel::Wand(id), Modellwert::Dicke(w)) => {
            wand_setzen(doc, book, teil.ebene, id, *w).map(|()| vec![])
        }
        (Ziel::Ort, Modellwert::Dicke(w)) => platte_setzen(doc, book, &m.bauteil, *w),
        (Ziel::Decke(_), _) => {
            Err("Die Dicke folgt aus dem Schichtaufbau. Den Deckentyp im Plan ändern.".into())
        }
        _ => Err("Dieses Maß im Plan von Hand ändern.".into()),
    }
}
fn vorgabe(f: &Modellfundament) -> R<Vorgabe> {
    let form = [Form::Pad, Form::Strip]
        .into_iter()
        .find(|x| x.name() == f.art)
        .ok_or_else(|| format!("„{}“ gibt es im Gründungsplan nicht.", f.art))?;
    Ok(Vorgabe {
        form,
        masse: f.masse_m,
        sohle: f.sohlenmitte_m,
        grad: f.winkel_grad,
        bisher: f.bisher_m,
    })
}
/// Kennungen der Fundamente, die so schon im Modell stehen.
pub(super) fn vorhandene(book: &Book, a: &Modellauftrag) -> BTreeSet<String> {
    a.fundamente
        .iter()
        .filter(|f| vorgabe(f).is_ok_and(|v| v.vorhanden(book)))
        .map(|f| f.kennung.clone())
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Auswahl {
    /// Stellen der abgewählten Maße.
    ohne: BTreeSet<usize>,
    /// Gewählter Höhenbezug je Fundament. Ohne Bezug bleibt es offen.
    bezug: BTreeMap<String, Base>,
}
struct Entwurf {
    doc: Doc,
    book: Book,
    zeilen: Vec<String>,
    folgen: Vec<String>,
}
/// Nur das Gewählte, ohne das Projekt zu ändern. Alles oder nichts.
fn entwerfen(doc: &Doc, book: &Book, a: &Modellauftrag, w: &Auswahl) -> R<Entwurf> {
    let mut e = Entwurf {
        doc: doc.clone(),
        book: book.clone(),
        zeilen: vec![],
        folgen: vec![],
    };
    for (_, m) in a
        .masse
        .iter()
        .enumerate()
        .filter(|(i, _)| !w.ohne.contains(i))
    {
        let folgen =
            mass_setzen(&mut e.doc, &mut e.book, m).map_err(|x| format!("{} · {x}", m.bauteil))?;
        e.zeilen.push(m.text.clone());
        for f in folgen {
            if !e.folgen.contains(&f) {
                e.folgen.push(f);
            }
        }
    }
    for f in &a.fundamente {
        let Some(base) = w.bezug.get(&f.kennung) else {
            continue;
        };
        let name = vorgabe(f)
            .and_then(|v| v.einsetzen(&mut e.book, base))
            .map_err(|x| format!("{} · {x}", f.bauteil))?;
        e.zeilen.push(format!("{name} · {}", f.text));
    }
    if e.zeilen.is_empty() {
        return Err("Mindestens ein Maß oder einen Höhenbezug wählen.".into());
    }
    gruendung::pruefen(&e.doc, &e.book)?;
    // Dieselbe Prüfung wie bei der Übernahme, hier nur an einer Kopie.
    let (mut d, mut b) = (e.doc.clone(), e.book.clone());
    crate::bindungen::follow(doc, book, &mut d, &mut b)?;
    crate::identitaet::reconcile(doc, book, &d, &mut b);
    Plan::checked_identified(doc, book, &d, b)?;
    Ok(e)
}
/// Alles, was der Dialog zeigt. Neu gerechnet wird nur nach einer Änderung.
struct Vorschau {
    revision: u64,
    auftrag: Modellauftrag,
    auswahl: Auswahl,
    /// Grund je Maß, warum es sich nicht setzen lässt.
    sperren: Vec<Option<String>>,
    bezuege: Vec<(Base, String, f64)>,
    entwurf: R<Entwurf>,
}
impl Vorschau {
    fn neu(doc: &Doc, book: &Book, revision: u64, a: Modellauftrag, mut w: Auswahl) -> Self {
        let sperren: Vec<_> = a
            .masse
            .iter()
            .map(|m| mass_setzen(&mut doc.clone(), &mut book.clone(), m).err())
            .collect();
        w.ohne
            .extend((0..sperren.len()).filter(|i| sperren[*i].is_some()));
        // Andere Maße verschieben auch die Höhenbezüge.
        let nur_masse = Auswahl {
            bezug: BTreeMap::new(),
            ..w.clone()
        };
        let bezuege = match entwerfen(doc, book, &a, &nur_masse) {
            Ok(e) => gruendung::bezuege(&e.book),
            Err(_) => gruendung::bezuege(book),
        };
        let entwurf = entwerfen(doc, book, &a, &w);
        Self {
            revision,
            auftrag: a,
            auswahl: w,
            sperren,
            bezuege,
            entwurf,
        }
    }
    /// Bezüge auf oder über der Oberkante des Fundaments.
    fn moeglich(&self, f: &Modellfundament) -> Vec<(&Base, String)> {
        let Ok(v) = vorgabe(f) else { return vec![] };
        self.bezuege
            .iter()
            .filter(|(_, _, z)| z - v.oben() > -0.001)
            .map(|(b, titel, z)| {
                let unter = format!("{:.2}", (z - v.oben()).max(0.)).replace('.', ",");
                (b, format!("{titel} · Oberkante {unter} m darunter"))
            })
            .collect()
    }
}
#[derive(Default)]
pub(super) struct Fenster {
    offen: bool,
    auswahl: Auswahl,
    vorschau: Option<Vorschau>,
    fehler: Option<String>,
}
fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    match n {
        1 => format!("1 {eins}"),
        n => format!("{n} {viele}"),
    }
}

impl Plan {
    /// Offener Auftrag ohne die Fundamente, die schon im Modell stehen. Die
    /// Fläche erfährt dabei, welche das sind.
    fn tragwerk_auftrag_offen(&mut self) -> Option<Modellauftrag> {
        let platz = self.tragwerk.platz.as_mut()?;
        let mut a = platz.modellauftrag()?;
        let da = vorhandene(&self.book, &a);
        a.fundamente.retain(|f| !da.contains(&f.kennung));
        platz.fundamente_melden(da);
        (!a.masse.is_empty() || !a.fundamente.is_empty()).then_some(a)
    }
    /// Öffnet den Dialog wie „Prüfen und ausführen“. Ohne offenen Auftrag
    /// schließt ihn das nächste Bild wieder.
    pub(crate) fn tragwerk_auftrag_zeigen(&mut self) {
        self.tragwerk.auftrag.offen = true;
    }
    /// Leiste über der Fläche und der Dialog dazu. Nur für den Modellstand,
    /// zu dem der Auftrag gehört.
    pub(super) fn tragwerk_auftrag_ui(&mut self, c: &Context, veraltet: bool) {
        let auftrag = self.tragwerk_auftrag_offen();
        let ruhig = !veraltet && self.tragwerk.lauf.is_none() && !self.tragwerk.projektstand;
        let Some(a) = auftrag.filter(|_| ruhig) else {
            self.tragwerk.auftrag = Fenster::default();
            return;
        };
        let mut teile = vec![];
        if !a.masse.is_empty() {
            teile.push(anzahl(a.masse.len(), "Maß", "Maße"));
        }
        if !a.fundamente.is_empty() {
            teile.push(anzahl(a.fundamente.len(), "Fundament", "Fundamente"));
        }
        TopBottomPanel::top("tragwerk-auftrag")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(c, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold("Änderungen aus der Bemessung", 13.));
                    ui.label(txt(format!("{} im Modell offen", teile.join(" und "))));
                    if ui.button("Prüfen und ausführen").clicked() {
                        self.tragwerk.auftrag.offen = true;
                    }
                });
            });
        if self.tragwerk.auftrag.offen {
            self.tragwerk_auftrag_fenster(c, a);
        }
    }
    fn tragwerk_auftrag_fenster(&mut self, c: &Context, a: Modellauftrag) {
        let mut f = std::mem::take(&mut self.tragwerk.auftrag);
        let revision = self.revision.current();
        let passt = f
            .vorschau
            .as_ref()
            .is_some_and(|v| v.revision == revision && v.auftrag == a && v.auswahl == f.auswahl);
        if !passt {
            // Stellen und Bezüge gelten nur für genau diesen Auftrag.
            if f.vorschau.as_ref().is_some_and(|v| v.auftrag != a) {
                f.auswahl = Auswahl::default();
            }
            let v = Vorschau::neu(&self.doc, &self.book, revision, a, f.auswahl);
            f.auswahl = v.auswahl.clone();
            f.vorschau = Some(v);
        }
        let Some(v) = &f.vorschau else { return };
        let platz = c.screen_rect().size() - vec2(72., 220.);
        let (mut zu, mut los) = (false, false);
        let auswahl = &mut f.auswahl;
        let modal = Modal::new(Id::new("tragwerk-auftrag-fenster"))
            .frame(Frame::window(&c.style()).inner_margin(22))
            .show(c, |ui| {
                ui.set_width(platz.x.min(680.));
                ui.label(bold("Änderungen aus der Bemessung", 16.));
                ui.label(txt(
                    "PLAN ändert nur, was hier gewählt ist, in einem Schritt. Danach neu rechnen. Das ist keine Freigabe.",
                ));
                ui.add_space(6.);
                ScrollArea::vertical()
                    .id_salt("tragwerk-auftrag-inhalt")
                    .max_height(platz.y.max(160.))
                    .show(ui, |ui| {
                        masse_ui(ui, v, auswahl);
                        fundamente_ui(ui, v, auswahl);
                        folgen_ui(ui, v);
                    });
                if let Some(x) = &f.fehler {
                    ui.label(txt(x).color(RED));
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(v.entwurf.is_ok(), |ui| {
                        los = button(ui, 172., "Im Modell ändern", true).clicked();
                    });
                    zu = button(ui, 112., "Abbrechen", false).clicked();
                });
            });
        if zu || modal.should_close() {
            return;
        }
        if f.auswahl != v.auswahl {
            // Die Vorschau folgt der Auswahl im nächsten Bild.
            f.fehler = None;
            c.request_repaint();
        }
        if los && f.auswahl == v.auswahl {
            match self.tragwerk_auftrag_ausfuehren(v) {
                Ok(n) => {
                    self.note(
                        format!(
                            "{} übernommen. Strg+Z im Plan nimmt es zurück.",
                            anzahl(n, "Änderung", "Änderungen")
                        ),
                        false,
                    );
                    self.tragwerk_einlesen(Some(c.clone()));
                    return;
                }
                Err(x) => f.fehler = Some(x),
            }
        }
        self.tragwerk.auftrag = f;
    }
    fn tragwerk_auftrag_ausfuehren(&mut self, v: &Vorschau) -> R<usize> {
        gruendung::bereit(self)?;
        if v.revision != self.revision.current() {
            return Err("Der Plan hat sich geändert. Die Vorschau erneut prüfen.".into());
        }
        let e = v.entwurf.as_ref().map_err(Clone::clone)?;
        self.try_commit_all(e.doc.clone(), e.book.clone(), true)?;
        Ok(e.zeilen.len())
    }
}
fn masse_ui(ui: &mut Ui, v: &Vorschau, auswahl: &mut Auswahl) {
    if v.auftrag.masse.is_empty() {
        return;
    }
    ui.label(bold("Maße", 13.));
    for (i, (m, sperre)) in v.auftrag.masse.iter().zip(&v.sperren).enumerate() {
        let mut an = !auswahl.ohne.contains(&i);
        ui.add_enabled_ui(sperre.is_none(), |ui| {
            if ui.checkbox(&mut an, &m.text).changed() {
                if an {
                    auswahl.ohne.remove(&i);
                } else {
                    auswahl.ohne.insert(i);
                }
            }
        });
        if let Some(x) = sperre {
            ui.label(txt(x).color(WARNUNG));
        }
    }
    ui.add_space(8.);
}
fn fundamente_ui(ui: &mut Ui, v: &Vorschau, auswahl: &mut Auswahl) {
    if v.auftrag.fundamente.is_empty() {
        return;
    }
    ui.label(bold("Fundamente", 13.));
    ui.label(txt(
        "Zu jedem Fundament den Höhenbezug wählen. Ohne Bezug bleibt es offen. Eine gewählte Platte gilt danach als Bodenplatte der Gründung. An Wandachsen wird nichts gebunden. Die Grundstücksgrenze ist nicht geprüft.",
    ));
    for f in &v.auftrag.fundamente {
        ui.add_space(4.);
        ui.label(&f.text);
        let moeglich = v.moeglich(f);
        if moeglich.is_empty() {
            ui.label(
                txt("Kein Höhenbezug liegt über der Oberkante. Sohle oder Dicke prüfen.")
                    .color(WARNUNG),
            );
            continue;
        }
        let vorher = auswahl.bezug.get(&f.kennung).cloned();
        let mut wahl = vorher.clone();
        let titel = moeglich
            .iter()
            .find(|(b, _)| Some(*b) == wahl.as_ref())
            .map_or("Höhenbezug wählen", |(_, t)| t.as_str());
        ComboBox::from_id_salt(("tragwerk-bezug", &f.kennung))
            .width(ui.available_width().min(420.))
            .wrap()
            .selected_text(titel)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut wahl, None, "Noch nicht anlegen");
                for (b, t) in &moeglich {
                    ui.selectable_value(&mut wahl, Some((*b).clone()), t);
                }
            });
        if wahl != vorher {
            match wahl {
                Some(b) => auswahl.bezug.insert(f.kennung.clone(), b),
                None => auswahl.bezug.remove(&f.kennung),
            };
        }
    }
    // Meist stehen alle Fundamente unter derselben Platte.
    let gewaehlt: BTreeSet<_> = auswahl.bezug.values().cloned().collect();
    let offen = v.auftrag.fundamente.len() > auswahl.bezug.len();
    if let Some(b) = gewaehlt.first().filter(|_| gewaehlt.len() == 1 && offen) {
        ui.add_space(4.);
        if ui.button("Diesen Bezug für alle übernehmen").clicked() {
            for f in &v.auftrag.fundamente {
                if v.moeglich(f).iter().any(|(x, _)| *x == b) {
                    auswahl.bezug.insert(f.kennung.clone(), b.clone());
                }
            }
        }
    }
    ui.add_space(8.);
}
fn folgen_ui(ui: &mut Ui, v: &Vorschau) {
    match &v.entwurf {
        Ok(e) => {
            if !e.folgen.is_empty() {
                ui.label(bold("Folgen im Modell", 13.));
                for x in &e.folgen {
                    ui.label(x);
                }
            }
            if e.zeilen.len() < v.auftrag.masse.len() + v.auftrag.fundamente.len() {
                ui.label(txt("Was nicht gewählt ist, bleibt im Auftrag."));
            }
        }
        Err(x) => {
            ui.label(txt(x).color(WARNUNG));
        }
    }
}

#[cfg(test)]
mod tests;
