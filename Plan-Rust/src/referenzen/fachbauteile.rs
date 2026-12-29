//! IFC-10 · Reiter „Bauteile“. Auswahl aus der geöffneten Datei, Zuordnung
//! offener Bauteile und die Übersicht je Eigenschaft. Geändert wird erst mit
//! „Übernehmen“, zusammen mit dem Verweis auf die Datei als ein Schritt.
use super::*;
use crate::ifc_fach::auftrag::{Anlagenwahl, Auftrag, Folge, Profilwahl, Stoffwahl, Zuordnung};
use crate::ifc_fach::einsetzen::Ergebnis;
use crate::ifc_fach::uebersicht::{self, Stand, Teil};
use crate::ifc_fach::{klassentitel, Ausrichtung, Quelle, HOECHSTENS};
use crate::netze::fremd::Dienst;
use crate::stuetze::{Profilreihe, Querschnitt, PROFILGROESSEN};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Seite {
    #[default]
    Datei,
    Offen,
    Uebersicht,
}
/// Woran die Vorprüfung hängt. Gleicher Schlüssel, gleiches Ergebnis.
#[derive(Clone, PartialEq)]
struct Schluessel {
    auftrag: Auftrag,
    sha: String,
    lage: Ausrichtung,
}
#[derive(Default)]
pub(super) struct Auswahl {
    pub seite: Seite,
    pub wahl: BTreeSet<String>,
    pub zuordnung: Zuordnung,
    /// Quelle, aus der die Auswahl stammt.
    pub slot: usize,
    suche: String,
    klasse: String,
    entfernen: bool,
    geprueft: Option<(Schluessel, Result<Folge, String>)>,
    /// Übersicht des Projektstands, einmal je Öffnen gerechnet.
    teile: Option<Vec<Teil>>,
    gezeigt: String,
}
impl Auswahl {
    pub fn auftrag(&self) -> Option<Auftrag> {
        if self.wahl.is_empty() {
            return None;
        }
        let bauteile: Vec<String> = self.wahl.iter().cloned().collect();
        let zuordnung = self.zuordnung.clone();
        match self.seite {
            Seite::Datei => Some(Auftrag::Uebernehmen { bauteile, zuordnung }),
            Seite::Offen if self.entfernen => Some(Auftrag::Entfernen { bauteile }),
            Seite::Offen => Some(Auftrag::Zuordnen { bauteile, zuordnung }),
            Seite::Uebersicht => None,
        }
    }
    /// Nach einer Änderung an Datei oder Lage neu wählen, die Seite bleibt.
    pub fn leeren(&mut self) {
        *self = Self { seite: self.seite, ..Default::default() };
    }
}
/// Verortung im Projekt, wie sie der Verweis auf die Datei nennt.
fn ausrichtung(a: &Alignment) -> Ausrichtung {
    Ausrichtung { o: a.origin, grad: a.north_deg }
}

impl References {
    /// Ist das Bauteil schon über den Reiter „Wand“ verknüpft?
    pub(crate) fn kennt(&self, guid: &str) -> bool {
        self.links.iter().flat_map(|l| &l.members).any(|m| m.guid == guid || m.opening.as_deref() == Some(guid))
    }
}
impl Plan {
    /// Zuletzt geöffnete IFC-Datei, solange das Projekt auf sie verweist.
    pub(crate) fn fachquelle(&self) -> Option<(Arc<Quelle>, Ausrichtung)> {
        let geladen = self.references.fachquellen.iter().flatten();
        geladen.into_iter().rev().find_map(|q| {
            let verweis = self.book.references.sources.iter().flatten().find(|s| s.fingerprint == q.sha)?;
            Some((q.clone(), ausrichtung(&verweis.alignment)))
        })
    }
}

impl Editor {
    /// Dateien, die nach dem Schließen für den KI-Agenten bereitstehen.
    pub(super) fn fachquellen_behalten(&self) -> [Option<Arc<Quelle>>; 2] {
        if self.demo {
            return self.fachquellen.clone();
        }
        std::array::from_fn(|i| {
            let neu = self.settings.sources[i].as_ref().and(self.models[i].as_ref()).and_then(|m| m.fach.as_ref().ok());
            neu.cloned().or_else(|| self.fachquellen[i].clone())
        })
    }
    fn fachdatei(&self, slot: usize) -> Result<(Arc<Quelle>, Ausrichtung), String> {
        let src = self.settings.sources[slot].as_ref().ok_or("Das eigene Modell ist keine externe Quelle.")?;
        let model = self.models[slot].as_ref().ok_or("Unter „Verorten“ eine lokale IFC-Datei laden.")?;
        if model.fingerprint != src.fingerprint || model.warnings.iter().any(|s| s.contains("Maßstab prüfen")) {
            return Err("Maßstab oder Dateistand prüfen. Die Übernahme ist gesperrt.".into());
        }
        Ok((model.fach.clone()?, ausrichtung(&src.alignment)))
    }
    /// Wendet den Auftrag auf den Projektstand mit dem neuen Verweis an.
    pub(super) fn fachanwenden(&self, a: &Auftrag, d: &Doc, b: &Book) -> Result<Folge, String> {
        match a {
            Auftrag::Uebernehmen { .. } => {
                let (q, lage) = self.fachdatei(self.fachwahl.slot)?;
                a.anwenden(d, b, Some((&q, &lage)))
            }
            _ => a.anwenden(d, b, None),
        }
    }
    /// Prüft die Auswahl gegen das Projekt. Das Ergebnis gilt bis zur
    /// nächsten Änderung an Auswahl, Zuordnung oder Lage.
    pub(super) fn fachfolge(&mut self) -> Option<&Result<Folge, String>> {
        let auftrag = self.fachwahl.auftrag()?;
        let (sha, lage) = match self.fachdatei(self.fachwahl.slot) {
            Ok((q, a)) => (q.sha.clone(), a),
            Err(_) => (String::new(), Ausrichtung::default()),
        };
        let schluessel = Schluessel { auftrag, sha, lage };
        if self.fachwahl.geprueft.as_ref().is_none_or(|(k, _)| *k != schluessel) {
            let folge = match &self.base {
                None => Err("Das eigene Modell fehlt.".into()),
                Some((d, b)) => self.fachanwenden(&schluessel.auftrag, d, b),
            };
            self.fachwahl.geprueft = Some((schluessel, folge));
        }
        self.fachwahl.geprueft.as_ref().map(|g| &g.1)
    }

    pub(super) fn fach_ui(&mut self, ui: &mut Ui) {
        let (offen, eigen) = self.base.as_ref().map_or((0, 0), |(_, b)| (b.fachbauteile.offen.len(), b.fachbauteile.herkunft.len()));
        let vorher = self.fachwahl.seite;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.fachwahl.seite, Seite::Datei, "Aus der Datei");
            ui.selectable_value(&mut self.fachwahl.seite, Seite::Offen, format!("Offen im Projekt {offen}"));
            ui.selectable_value(&mut self.fachwahl.seite, Seite::Uebersicht, format!("Übersicht {}", offen + eigen));
        });
        if vorher != self.fachwahl.seite {
            self.fachwahl.leeren();
        }
        if self.demo {
            ui.label(txt("Das Beispiel lässt sich ansehen, aber nicht übernehmen. Mit „Zum Projekt“ zurück."));
            return;
        }
        match self.fachwahl.seite {
            Seite::Datei => self.fach_datei(ui),
            Seite::Offen => self.fach_offen(ui),
            Seite::Uebersicht => self.fach_uebersicht(ui),
        }
    }

    fn fach_datei(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.slot, 0, "Quelle A");
            ui.selectable_value(&mut self.slot, 1, "Quelle B");
        });
        if self.fachwahl.slot != self.slot {
            self.fachwahl.leeren();
            self.fachwahl.slot = self.slot;
        }
        let quelle = match self.fachdatei(self.slot) {
            Ok((q, _)) => q,
            Err(e) => {
                ui.label(txt(e).color(ansicht::AMBER));
                return;
            }
        };
        let belegt: BTreeSet<String> = match &self.base {
            Some((_, b)) => b.fachbauteile.kennungen().cloned().collect(),
            None => return,
        };
        let klassen: BTreeSet<&str> = quelle.kandidaten.iter().map(|k| k.klasse.as_str()).collect();
        let w = &mut self.fachwahl;
        ui.horizontal(|ui| {
            let titel = if w.klasse.is_empty() { "Alle Arten".into() } else { klassentitel(&w.klasse) };
            ComboBox::from_id_salt("fachklasse").width(118.).selected_text(titel).show_ui(ui, |ui| {
                ui.selectable_value(&mut w.klasse, String::new(), "Alle Arten");
                for k in klassen {
                    ui.selectable_value(&mut w.klasse, k.to_owned(), klassentitel(k));
                }
            });
            ui.add(TextEdit::singleline(&mut w.suche).hint_text("Name oder Geschoss").desired_width(f32::INFINITY));
        });
        let suche = w.suche.to_lowercase();
        let zeilen: Vec<_> = quelle
            .kandidaten
            .iter()
            .filter(|k| w.klasse.is_empty() || k.klasse == w.klasse)
            .filter(|k| suche.is_empty() || k.name.to_lowercase().contains(&suche) || k.geschoss.to_lowercase().contains(&suche))
            .collect();
        ui.horizontal(|ui| {
            ui.label(txt(format!("{} Bauteile, {} gewählt", zeilen.len(), w.wahl.len())));
            if ui.small_button("Alle wählen").clicked() {
                let frei = zeilen.iter().filter(|k| !belegt.contains(&k.guid)).map(|k| k.guid.clone());
                w.wahl = frei.take(HOECHSTENS).collect();
            }
            if !w.wahl.is_empty() && ui.small_button("Keine").clicked() {
                w.wahl.clear();
            }
        });
        ScrollArea::vertical().id_salt("fachliste").max_height(170.).show_rows(ui, 20., zeilen.len(), |ui, r| {
            for k in &zeilen[r] {
                let da = belegt.contains(&k.guid);
                let mut an = w.wahl.contains(&k.guid);
                let name = if k.name.is_empty() { "ohne Namen" } else { &k.name };
                let text = format!("{} · {name}{}", klassentitel(&k.klasse), if da { " · im Projekt" } else { "" });
                let ort = if k.geschoss.is_empty() { "ohne Geschoss" } else { &k.geschoss };
                ui.add_enabled_ui(!da && (an || w.wahl.len() < HOECHSTENS), |ui| {
                    if ui.checkbox(&mut an, text).on_hover_text(format!("{ort} · {}", k.guid)).changed() {
                        if an {
                            w.wahl.insert(k.guid.clone());
                        } else {
                            w.wahl.remove(&k.guid);
                        }
                    }
                });
            }
        });
        self.fach_ergebnis(ui);
    }

    fn fach_offen(&mut self, ui: &mut Ui) {
        let Some((_, b)) = &self.base else { return };
        if b.fachbauteile.offen.is_empty() {
            ui.label(txt("Es gibt keine offenen Bauteile."));
            return;
        }
        ui.label(txt("Offene Bauteile gehen beim Export unverändert hinaus. Im Grundriss erscheinen sie erst nach der Zuordnung."));
        let w = &mut self.fachwahl;
        for (guid, o) in &b.fachbauteile.offen {
            let mut an = w.wahl.contains(guid);
            if ui.checkbox(&mut an, o.teil.titel()).on_hover_text(guid).changed() {
                if an && w.wahl.len() < HOECHSTENS {
                    w.wahl.insert(guid.clone());
                } else {
                    w.wahl.remove(guid);
                }
            }
            for g in &o.gruende {
                ui.label(txt(g).color(ansicht::AMBER));
            }
        }
        if !w.wahl.is_empty() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut w.entfernen, false, "Zuordnen");
                ui.selectable_value(&mut w.entfernen, true, "Aus dem Projekt nehmen");
            });
        }
        self.fach_ergebnis(ui);
    }

    /// Zuordnungsfelder und das Ergebnis je Bauteil.
    fn fach_ergebnis(&mut self, ui: &mut Ui) {
        let ergebnis = match self.fachfolge() {
            None => return,
            Some(Err(e)) => Err(e.clone()),
            Some(Ok(f)) => {
                let zeilen: Vec<(String, String, u8)> = f
                    .zeilen
                    .iter()
                    .map(|z| {
                        let art = match z.ergebnis {
                            Some(Ergebnis::Offen(_)) => 1,
                            Some(Ergebnis::Referenz(_)) => 2,
                            _ => 0,
                        };
                        (z.titel.clone(), z.text(&f.book), art)
                    })
                    .collect();
                Ok((f.text.clone(), zeilen))
            }
        };
        ui.separator();
        if !self.fachwahl.entfernen {
            self.zuordnen_ui(ui);
        }
        match ergebnis {
            Err(e) => {
                ui.label(txt(e).color(RED));
            }
            Ok((text, zeilen)) => {
                ui.label(bold(format!("Vorschau: {text}"), 13.).color(TEAL));
                for (titel, text, art) in zeilen {
                    let farbe = [INK, ansicht::AMBER, RED][art as usize];
                    ui.label(txt(format!("{titel}: {text}")).color(farbe));
                }
            }
        }
    }
    /// Fragt nur nach Namen, die in der Auswahl vorkommen und offen sind.
    fn zuordnen_ui(&mut self, ui: &mut Ui) {
        let Some((_, b)) = &self.base else { return };
        let mut namen: [BTreeSet<String>; 3] = Default::default();
        let folge = self.fachwahl.geprueft.as_ref().and_then(|g| g.1.as_ref().ok());
        let offen = folge.map_or(&b.fachbauteile.offen, |f| &f.book.fachbauteile.offen);
        for t in offen.values().map(|o| &o.teil).filter(|t| self.fachwahl.wahl.contains(&t.guid)) {
            if t.klasse.starts_with("IFCCOLUMN") || t.klasse.starts_with("IFCBEAM") {
                if t.stoffe.len() == 1 {
                    namen[0].insert(t.stoffe[0].name.clone());
                }
                namen[1].extend(t.form.as_ref().map(|f| f.name.clone()));
            } else if t.anlagen.len() == 1 {
                namen[2].insert(t.anlagen[0].name.clone());
            }
        }
        let z = &mut self.fachwahl.zuordnung;
        namen[0].extend(z.stoffe.iter().map(|s| s.name.clone()));
        namen[1].extend(z.profile.iter().map(|s| s.name.clone()));
        namen[2].extend(z.anlagen.iter().map(|s| s.name.clone()));
        for n in &mut namen {
            n.remove("");
        }
        if namen.iter().all(BTreeSet::is_empty) {
            return;
        }
        ui.label(bold("Zuordnung", 13.));
        for name in &namen[1] {
            let alt = z.profile.iter().position(|p| p.name == *name);
            let mut q = alt.map(|i| z.profile[i].querschnitt.clone());
            let profile = [Profilreihe::Hea, Profilreihe::Heb]
                .into_iter()
                .flat_map(|reihe| PROFILGROESSEN.into_iter().map(move |nenn| Querschnitt::Profil { reihe, nenn }));
            let wahl = profile.map(|q| (q.text(), q)).collect::<Vec<_>>();
            if auswahl(ui, "Profil", name, &mut q, &wahl) {
                z.profile.retain(|p| p.name != *name);
                z.profile.extend(q.map(|querschnitt| Profilwahl { name: name.clone(), querschnitt }));
            }
        }
        let stoffe: Vec<(String, String)> = crate::stuetze::tragstoffe().into_iter().map(|s| (s.name, s.schluessel)).collect();
        for name in &namen[0] {
            let mut s = z.stoffe.iter().find(|s| s.name == *name).map(|s| s.schluessel.clone());
            if auswahl(ui, "Baustoff", name, &mut s, &stoffe) {
                z.stoffe.retain(|s| s.name != *name);
                z.stoffe.extend(s.map(|schluessel| Stoffwahl { name: name.clone(), schluessel }));
            }
        }
        let arten: Vec<(String, String)> = Dienst::alle().map(|d| (d.titel().into(), d.schluessel().into())).collect();
        for name in &namen[2] {
            let mut a = z.anlagen.iter().find(|a| a.name == *name).map(|a| a.art.clone());
            if auswahl(ui, "Anlage", name, &mut a, &arten) {
                z.anlagen.retain(|a| a.name != *name);
                z.anlagen.extend(a.map(|art| Anlagenwahl { name: name.clone(), art }));
            }
        }
        ui.separator();
    }

    fn fach_uebersicht(&mut self, ui: &mut Ui) {
        let Some((d, b)) = &self.base else { return };
        let teile = self.fachwahl.teile.get_or_insert_with(|| uebersicht::alle(d, b));
        if teile.is_empty() {
            ui.label(txt("Noch keine Bauteile aus IFC im Projekt. Unter „Aus der Datei“ auswählen und übernehmen."));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for s in Stand::ALLE {
                let n: usize = teile.iter().map(|t| t.anzahl(s)).sum();
                ui.label(txt(format!("{n} {}", s.titel())).color(farbe(s)));
            }
        });
        if ui.button("Als Tabelle sichern …").clicked() {
            if let Some(ziel) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name("IFC-Uebersicht.csv").save_file() {
                match std::fs::write(&ziel, uebersicht::csv(teile)) {
                    Ok(()) => self.hint = "Übersicht gesichert.".into(),
                    Err(e) => self.error = format!("Die Übersicht ließ sich nicht sichern: {e}"),
                }
            }
        }
        for t in teile.iter() {
            let auf = self.fachwahl.gezeigt == t.guid;
            let weg = t.anzahl(Stand::Verloren);
            let titel = if weg > 0 { format!("{} · {weg} verloren", t.titel) } else { t.titel.clone() };
            if ui.selectable_label(auf, titel).on_hover_text(&t.guid).clicked() {
                self.fachwahl.gezeigt = if auf { String::new() } else { t.guid.clone() };
            }
            if !auf {
                continue;
            }
            for a in &t.angaben {
                let wert = if a.wert.is_empty() { String::new() } else { format!(": {}", a.wert) };
                ui.label(txt(format!("{}{wert}", a.eigenschaft)));
                let grund = if a.grund.is_empty() { String::new() } else { format!(" · {}", a.grund) };
                ui.label(txt(format!("   {}{grund}", a.stand.titel())).color(farbe(a.stand)));
            }
        }
    }
}
fn farbe(s: Stand) -> Color32 {
    match s {
        Stand::Uebernommen => TEAL,
        Stand::Extern => INK,
        Stand::Offen => ansicht::AMBER,
        Stand::Verloren => RED,
    }
}
/// Auswahlfeld mit „offen lassen“. Liefert, ob sich etwas geändert hat.
fn auswahl<T: Clone + PartialEq>(ui: &mut Ui, art: &str, name: &str, wert: &mut Option<T>, wahl: &[(String, T)]) -> bool {
    let vorher = wert.clone();
    ui.label(txt(format!("{art} „{name}“")));
    let titel = wahl.iter().find(|(_, w)| Some(w) == wert.as_ref()).map_or("offen lassen", |(t, _)| t.as_str());
    ComboBox::from_id_salt(("fachzuordnung", art, name)).width(200.).selected_text(titel).show_ui(ui, |ui| {
        ui.selectable_value(wert, None, "offen lassen");
        for (t, w) in wahl {
            ui.selectable_value(wert, Some(w.clone()), t);
        }
    });
    *wert != vorher
}

/// Synthetische Prüfdatei für Tests und Prüfbilder.
const DATEI: &str = include_str!("../../Test/IFC-10/Fachbauteile-mm.ifc");
fn g(n: u32) -> String {
    format!("{n:022}")
}
/// Dialog mit geöffneter Prüfdatei, ohne Verschiebung und Drehung.
fn beispiel(p: &Plan) -> Editor {
    let model = modell::read(DATEI.as_bytes().to_vec(), &AtomicBool::new(false)).expect("Prüfdatei");
    let mut e = Editor { open: true, base: Some((p.doc.clone(), p.book.clone())), slot: 1, tab: 6, ..Default::default() };
    e.settings = p.book.references.clone();
    e.settings.sources[1] = Some(Source {
        path: "C:/Pruefung/Fachbauteile.ifc".into(),
        fingerprint: model.fingerprint.clone(),
        unit: model.unit.clone(),
        alignment: Alignment::default(),
    });
    e.models[1] = Some(model);
    e.fachwahl.slot = 1;
    e
}
impl Plan {
    /// Prüfbilder: Auswahl, offene Bauteile, Übersicht und Grundriss.
    pub(crate) fn fachbauteile_zeigen(&mut self, ix: usize) {
        let mut leer = Box::new(Plan::new(&Context::default()));
        self.load_project(std::mem::take(&mut leer.doc), std::mem::take(&mut leer.book), "Bauteile aus IFC");
        self.entry.open = false;
        let mut e = beispiel(self);
        let (q, _) = e.fachdatei(1).expect("Prüfdatei");
        e.fachwahl.wahl = q.kandidaten.iter().map(|k| k.guid.clone()).collect();
        if ix > 0 {
            self.finish_references(&e).expect("Prüfdatei");
            e = beispiel(self);
            e.fachwahl.seite = if ix == 1 { Seite::Offen } else { Seite::Uebersicht };
            if ix == 1 {
                e.fachwahl.wahl = [g(280), g(430)].into();
            }
            e.fachwahl.gezeigt = g(210);
            e.open = ix < 3;
        }
        *self.references = e;
        self.notice = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verweis und Bauteile kommen in einem Schritt und gehen in einem zurück.
    #[test]
    fn auswahl_im_dialog_ist_ein_schritt() {
        let mut p = Box::new(Plan::new(&Default::default()));
        let mut e = beispiel(&p);
        assert!(e.fachfolge().is_none());
        e.fachwahl.wahl = [g(110), g(210), g(330)].into();
        assert!(e.pending());
        assert_eq!(e.fachfolge().unwrap().as_ref().unwrap().zahlen(), [3, 0, 0]);
        let schritte = p.back.len();
        p.finish_references(&e).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        assert_eq!(p.book.tragwerk.stuetzen.len(), 1);
        assert!(p.book.references.sources[1].is_some());

        // Nach dem Schließen steht die Datei dem KI-Agenten zur Verfügung.
        p.close_references(Box::new(e));
        assert!(p.fachquelle().is_some());
        p.history(false);
        assert!(p.book.fachbauteile.is_empty() && p.book.tragwerk.stuetzen.is_empty());
        assert!(p.fachquelle().is_none(), "Ohne Verweis im Projekt keine Quelle");
    }
    #[test]
    fn verschobene_lage_prueft_neu_und_wand_bleibt_einmalig() {
        let p = Box::new(Plan::new(&Default::default()));
        let mut e = beispiel(&p);
        e.fachwahl.wahl = [g(210)].into();
        assert_eq!(e.fachfolge().unwrap().as_ref().unwrap().zahlen(), [1, 0, 0]);
        // 1 m höher gibt es kein Geschoss.
        e.settings.sources[1].as_mut().unwrap().alignment.origin[2] = 1.;
        let grund = e.fachfolge().unwrap().as_ref().unwrap_err().clone();
        assert!(grund.contains("Kein Geschoss"), "{grund}");
        e.refresh();
        assert!(!e.pending() || e.fachwahl.wahl.is_empty());
    }
}
