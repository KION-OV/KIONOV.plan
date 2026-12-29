//! LUE-08 · Ansicht „Schall“: Schallleistung je Strecke, Pegel je Auslass und
//! Raum, Schallwege zwischen Räumen und die Eingabe dazu.
use super::auswertung::Schallwerte;
use super::raum::eingehalten;
use super::*;
use crate::app::{bold, txt, GUT, RED, WARNUNG};
use crate::lueftung::kanaele::aufbau::{pname, sname};
use crate::lueftung::kanaele::auftrag::Kanalauftrag;
use crate::lueftung::kanaele::auswertung::Auswertung;
use crate::lueftung::kanaele::eingabe::{
    feld, laeufe, laeufe_aus, oder_leer, pflicht, zahl_lesen, Felder,
};
use crate::lueftung::kanaele::fenster::{
    befunde, status, zelle, Kanalbild, Kanalfenster, Tat, Wahl,
};
use eframe::egui::*;

const FORMAT: &str = "Schallwerte als acht Zahlen für 63, 125, 250, 500, 1000, 2000, 4000 und 8000 Hz eingeben, getrennt durch Strichpunkt. Ein Strich lässt das Band offen. Quelle und Stand stehen oben.";

#[derive(Default)]
pub(in crate::lueftung::kanaele) struct Schallfelder {
    strang: Option<String>,
    geladen: Option<Wahl>,
    zuletzt: Option<Wahl>,
    /// Schallleistung und Luftmenge
    geraet: [String; 2],
    kanal: String,
    nummer: Option<u32>,
    teilart: Teilart,
    /// Bezeichnung, Dämpfung, Strömungsgeräusch, Luftmenge
    teil: [String; 4],
    punkt: Option<u32>,
    /// Bauteil, Dämpfung, Strömungsgeräusch, Luftmenge, Abstand, Richtfaktor,
    /// Öffnungsfläche
    auslass: [String; 7],
    absorption: String,
    grenze: String,
    nach: Option<String>,
    mindest: String,
}

/// Acht Werte, getrennt durch Strichpunkt oder Tabulator. Ohne Text nichts.
pub(in crate::lueftung::kanaele) fn oktaven_lesen(t: &str, was: &str) -> R<Option<Oktaven>> {
    if t.trim().is_empty() {
        return Ok(None);
    }
    let teile: Vec<&str> = if t.contains([';', '\t']) {
        t.split([';', '\t']).map(str::trim).collect()
    } else {
        t.split_whitespace().collect()
    };
    if teile.len() != 8 {
        return Err(format!(
            "{was}: acht Werte erwartet, {} erhalten. Ein Strich lässt ein Band offen.",
            teile.len()
        ));
    }
    let mut out = [None; 8];
    for (o, t) in out.iter_mut().zip(teile) {
        if !matches!(t, "-" | "–" | "offen") {
            *o = zahl_lesen(t, was)?;
        }
    }
    Ok(Some(out))
}
fn oktaven(t: &str, was: &str) -> R<Oktaven> {
    oktaven_lesen(t, was)?.ok_or_else(|| format!("{was} fehlt."))
}
fn oktaventext(o: &Oktaven) -> String {
    let teile = o.map(|v| v.map_or_else(|| "–".into(), glatt));
    teile.join("; ")
}
/// Strömungsgeräusch mit der Luftmenge, für die es gilt.
fn geraeusch(werte: &str, menge: &str) -> R<Option<Geraeusch>> {
    let Some(werte) = oktaven_lesen(werte, "Strömungsgeräusch")? else {
        return if menge.trim().is_empty() {
            Ok(None)
        } else {
            Err("Zur Luftmenge fehlt das Strömungsgeräusch.".into())
        };
    };
    Ok(Some(Geraeusch {
        werte,
        menge: pflicht(menge, "Luftmenge zum Strömungsgeräusch")?,
    }))
}
fn geraeuschtexte(g: Option<&Geraeusch>) -> [String; 2] {
    g.map_or_else(Default::default, |g| {
        [oktaventext(&g.werte), glatt(g.menge)]
    })
}

impl Schallfelder {
    /// Beim nächsten Bild aus dem aktuellen Stand füllen.
    pub fn neu_laden(&mut self) {
        self.strang = None;
        self.geladen = None;
    }
    fn strang_laden(&mut self, strang: &str, s: &Schall) {
        if self.strang.as_deref() == Some(strang) {
            return;
        }
        self.strang = Some(strang.into());
        self.geraet = geraeuschtexte(s.geraete.get(strang).map(|g| &g.geraeusch));
    }
    fn teil_leeren(&mut self) {
        self.nummer = None;
        self.teil = Default::default();
        self.punkt = None;
    }
    fn teil_laden(&mut self, nr: u32, t: &Schallteil) {
        let [g, m] = geraeuschtexte(t.geraeusch.as_ref());
        self.nummer = Some(nr);
        self.teilart = t.teilart;
        self.teil = [t.name.clone(), oktaventext(&t.daempfung), g, m];
        self.punkt = t.punkt;
    }
    /// Liefert den Beleg der Angaben, wenn die Auswahl gewechselt hat.
    fn wahl_laden<'a>(&mut self, w: Wahl, raum: Option<&str>, s: &'a Schall) -> Option<&'a Beleg> {
        if self.geladen == Some(w) {
            return None;
        }
        self.geladen = Some(w);
        let beleg = match w {
            Wahl::Strecke(id) => {
                let e = s.strecken.get(&id);
                let kanal = e.and_then(|e| e.kanal.as_ref());
                self.kanal = kanal.map(|k| oktaventext(&k.werte)).unwrap_or_default();
                self.teil_leeren();
                kanal.map(|k| &k.beleg)
            }
            Wahl::Auslass(id) => {
                let a = s.auslaesse.get(&id);
                self.auslass = a.map_or_else(Default::default, |a| {
                    let [g, m] = geraeuschtexte(a.geraeusch.as_ref());
                    [
                        a.name.clone(),
                        oktaventext(&a.daempfung),
                        g,
                        m,
                        oder_leer(a.abstand),
                        oder_leer(a.richtfaktor),
                        oder_leer(a.oeffnung),
                    ]
                });
                let r = raum.and_then(|r| s.raeume.get(r));
                let flaeche = r.and_then(|r| r.absorption.as_ref());
                self.absorption = flaeche.map(|a| oktaventext(&a.werte)).unwrap_or_default();
                self.grenze = oder_leer(r.and_then(|r| r.grenze.as_ref()).map(|g| g.wert));
                a.map(|a| &a.beleg).or(flaeche.map(|a| &a.beleg))
            }
        };
        if self.zuletzt == Some(w) {
            return None;
        }
        self.zuletzt = Some(w);
        beleg
    }
}
impl Felder {
    fn schallgeraet(&self, strang: &str) -> R<Schallauftrag> {
        Ok(Schallauftrag::Geraet {
            strang: strang.into(),
            leistung: oktaven(&self.schall.geraet[0], "Schallleistung des Geräts")?,
            menge: pflicht(&self.schall.geraet[1], "Luftmenge zur Schallleistung")?,
            quelle: self.quelle()?,
        })
    }
    fn schallteil(&self, strecke: u32) -> R<Schallauftrag> {
        let f = &self.schall;
        Ok(Schallauftrag::Teil {
            strecke,
            nummer: f.nummer,
            name: f.teil[0].trim().into(),
            teilart: f.teilart,
            punkt: f.punkt,
            daempfung: oktaven(&f.teil[1], "Einfügungsdämpfung")?,
            geraeusch: geraeusch(&f.teil[2], &f.teil[3])?,
            quelle: self.quelle()?,
        })
    }
    fn schallauslass(&self, punkt: u32) -> R<Schallauftrag> {
        let [name, d, g, m, abstand, q, flaeche] = &self.schall.auslass;
        Ok(Schallauftrag::Auslass {
            punkt,
            name: name.trim().into(),
            daempfung: oktaven(d, "Dämpfung des Auslasses")?,
            geraeusch: geraeusch(g, m)?,
            abstand: zahl_lesen(abstand, "Abstand")?,
            richtfaktor: zahl_lesen(q, "Richtfaktor")?,
            oeffnung: zahl_lesen(flaeche, "Öffnungsfläche")?,
            quelle: self.quelle()?,
        })
    }
    fn schallpaar(&self, von: &str) -> R<Schallauftrag> {
        let mindest = oktaven_lesen(&self.schall.mindest, "Geforderte Pegeldifferenz")?;
        Ok(Schallauftrag::Raumpaar {
            nummer: None,
            von: von.into(),
            nach: (self.schall.nach.clone()).ok_or("Zuerst den zweiten Raum wählen.")?,
            quelle: if mindest.is_some() {
                self.quelle()?
            } else {
                None
            },
            mindest,
        })
    }
    fn schall_senden(&mut self, a: R<Schallauftrag>, taten: &mut Vec<Tat>) {
        self.senden(a.map(|angabe| Kanalauftrag::Schall { angabe }), taten);
    }
}

pub(in crate::lueftung::kanaele) fn ansicht(
    ui: &mut Ui,
    f: &mut Kanalfenster,
    b: &Kanalbild,
    w: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    ui.label(txt(FORMAT));
    let s = &b.luft.kanaele.schall;
    f.felder.schall.strang_laden(&w.strang, s);
    geraet(ui, &mut f.felder, s, &w.strang, taten);
    ui.add_space(6.);
    ui.label(bold("Schallleistung am Ende der Strecke in dB", 13.5));
    strecken(ui, f.wahl, b, w, taten);
    ui.add_space(6.);
    ui.label(bold("Schallpegel am Hörort in dB, je Auslass", 13.5));
    auslaesse(ui, f.wahl, b, w, taten);
    raeume(ui, b);
    paare(ui, &mut f.felder, b, taten);
    if let Some(s) = &w.schall {
        let vorher = taten.len();
        let ohne = "Alle Schallangaben dieses Strangs sind vorhanden und belegt.";
        befunde(ui, &s.befunde, ohne, taten);
        // Hier stehen auch die Schallangaben zur Strecke.
        let neu = taten.split_off(vorher);
        taten.extend(neu.into_iter().filter(|t| !matches!(t, Tat::Reiter(_))));
    } else {
        ui.add_space(6.);
        ui.label(txt(
            "Zu diesem Strang gibt es noch keine Schallangaben. Mit der Schallleistung des Geräts beginnen oder eine Strecke wählen.",
        ));
    }
    ui.separator();
    let mut schritte = vec!["schallgeraet".to_string()];
    match f.wahl {
        Some(Wahl::Strecke(id)) => {
            streckeneditor(ui, &mut f.felder, b, id, taten);
            for art in ["schalldaempfung", "schall"] {
                schritte.push(format!("{art}_{}", sname(id)));
            }
        }
        Some(Wahl::Auslass(id)) => {
            auslasseditor(ui, &mut f.felder, b, id, taten);
            for art in ["schallauslass", "schallpegel"] {
                schritte.push(format!("{art}_{}", pname(id)));
            }
        }
        None => {
            ui.label(txt(
                "Eine Strecke wählen, um Kanaldämpfung und Schalldämpfer einzugeben, oder einen Auslass für Auslass, Raum und Schallwege.",
            ));
        }
    }
    if let Some(e) = &f.felder.fehler {
        ui.label(txt(e).color(RED));
    }
    ohne_bezug(ui, &mut f.felder, b, taten);
    laeufe(ui, b, "Zwischenwerte zum Schall", &schritte);
    let raum = match f.wahl {
        Some(Wahl::Auslass(id)) => b.lage.auslass(id).and_then(|p| b.lage.raum(p)),
        _ => None,
    };
    let mut schritte = Vec::new();
    if let Some(r) = raum {
        for art in ["schallraum", "schallbewertung"] {
            schritte.push(format!("{art}_{}", r.kurz));
        }
    }
    schritte.extend(s.paare.keys().map(|nr| format!("schallpaar_{nr}")));
    laeufe_aus(ui, &b.raumstand, "Zwischenwerte zu Räumen", &schritte);
}

fn geraet(ui: &mut Ui, f: &mut Felder, s: &Schall, strang: &str, taten: &mut Vec<Tat>) {
    let da = s.geraete.get(strang);
    ui.horizontal_wrapped(|ui| {
        ui.label("Schallleistung am Gerät dB");
        feld(ui, &mut f.schall.geraet[0], "Gerät 63 bis 8000 Hz", 270.);
        ui.label("bei");
        feld(ui, &mut f.schall.geraet[1], "Gerät m³/h", 90.);
        if ui.button("Schallleistung vormerken").clicked() {
            let a = f.schallgeraet(strang);
            f.schall_senden(a, taten);
        }
        if ui
            .add_enabled(da.is_some(), Button::new("Schallleistung entfernen"))
            .clicked()
        {
            let a = Schallauftrag::GeraetEntfernen {
                strang: strang.into(),
            };
            f.schall_senden(Ok(a), taten);
        }
        ui.label(txt(
            da.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
}

/// Tabelle mit einer Spalte je Oktavband.
fn tabelle(ui: &mut Ui, id: &str, erste: &str, weitere: &[&str], zeilen: impl FnOnce(&mut Ui)) {
    ScrollArea::horizontal()
        .id_salt((id, "rolle"))
        .show(ui, |ui| {
            Grid::new(id)
                .striped(true)
                .num_columns(9 + weitere.len())
                .spacing([14., 5.])
                .show(ui, |ui| {
                    ui.label(txt(erste).strong());
                    for b in BAENDER {
                        ui.label(txt(format!("{b} Hz")).strong());
                    }
                    for t in weitere {
                        ui.label(txt(*t).strong());
                    }
                    ui.end_row();
                    zeilen(ui);
                });
        });
}
fn baender(ui: &mut Ui, werte: &Oktaven, bisher: Option<&Oktaven>) {
    for (i, v) in werte.iter().enumerate() {
        zelle(ui, *v, bisher.map(|b| b[i]), 1);
    }
}

fn strecken(ui: &mut Ui, wahl: Option<Wahl>, b: &Kanalbild, w: &Auswertung, taten: &mut Vec<Tat>) {
    if w.strecken.is_empty() {
        ui.label(txt("Dieser Strang hat noch keine Strecke."));
        return;
    }
    let bisher = b.bisher.as_ref().and_then(|b| b.schall.as_ref());
    tabelle(ui, "schall-strecken", "Strecke", &["Status"], |ui| {
        for z in &w.strecken {
            let titel = format!("Strecke {} · {} → {}", z.id, z.enden[0], z.enden[1]);
            if ui
                .selectable_label(wahl == Some(Wahl::Strecke(z.id)), titel)
                .on_hover_text(format!("{} nach {}", z.namen[0], z.namen[1]))
                .clicked()
            {
                taten.push(Tat::Waehlen(Wahl::Strecke(z.id)));
            }
            let s = w.schall.as_ref().and_then(|s| s.strecke(z.id));
            let alt = bisher.and_then(|s| s.strecke(z.id));
            let werte = s.map_or([None; 8], |s| s.leistung);
            baender(
                ui,
                &werte,
                b.bisher
                    .as_ref()
                    .map(|_| alt.map_or(&[None; 8], |a| &a.leistung)),
            );
            status(ui, s.map_or(Some("keine Angaben"), |s| s.offen.as_deref()));
            ui.end_row();
        }
    });
}

fn auslaesse(ui: &mut Ui, wahl: Option<Wahl>, b: &Kanalbild, w: &Auswertung, taten: &mut Vec<Tat>) {
    if w.auslaesse.is_empty() {
        ui.label(txt("Dieser Strang hat noch keinen Auslass."));
        return;
    }
    let bisher = b.bisher.as_ref().and_then(|b| b.schall.as_ref());
    tabelle(ui, "schall-auslaesse", "Auslass", &["Status"], |ui| {
        for z in &w.auslaesse {
            let titel = format!("Auslass {} · {}", z.id, z.name);
            if ui
                .selectable_label(wahl == Some(Wahl::Auslass(z.id)), titel)
                .on_hover_text(z.raum.as_deref().unwrap_or("kein Raum"))
                .clicked()
            {
                taten.push(Tat::Waehlen(Wahl::Auslass(z.id)));
            }
            let s = w.schall.as_ref().and_then(|s| s.auslass(z.id));
            let alt = bisher.and_then(|s| s.auslass(z.id));
            let werte = s.map_or([None; 8], |s| s.pegel);
            baender(
                ui,
                &werte,
                b.bisher
                    .as_ref()
                    .map(|_| alt.map_or(&[None; 8], |a| &a.pegel)),
            );
            status(ui, s.map_or(Some("keine Angaben"), |s| s.offen.as_deref()));
            ui.end_row();
        }
    });
}

/// Abstand zum Grenzwert. Ohne Grenzwert gibt es keine Bewertung.
fn bewertung(ui: &mut Ui, reserve: Option<f64>) {
    let Some(r) = reserve else {
        ui.label("–");
        return;
    };
    let (text, farbe) = if eingehalten(r) {
        (format!("eingehalten, {} dB Reserve", fest(r, 1)), GUT)
    } else {
        (format!("{} dB verfehlt", fest(-r, 1)), WARNUNG)
    };
    ui.label(txt(text).color(farbe));
}

fn raeume(ui: &mut Ui, b: &Kanalbild) {
    if b.schall.raeume.is_empty() {
        return;
    }
    ui.add_space(6.);
    ui.label(bold("Schallpegel im Raum über alle Stränge in dB", 13.5));
    let weitere = ["dB(A)", "höchstens dB(A)", "Bewertung", "Status"];
    tabelle(ui, "schall-raeume", "Raum", &weitere, |ui| {
        for r in &b.schall.raeume {
            ui.label(&r.name);
            baender(ui, &r.pegel, None);
            zelle(ui, r.bewertet, None, 1);
            zelle(ui, r.grenze, None, 1);
            bewertung(ui, r.reserve);
            let offen = r.offen.join("; ");
            status(ui, (!offen.is_empty()).then_some(offen.as_str()));
            ui.end_row();
        }
    });
}

fn paare(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, taten: &mut Vec<Tat>) {
    if b.schall.paare.is_empty() {
        return;
    }
    ui.add_space(6.);
    ui.label(bold(
        "Pegeldifferenz zwischen Räumen über das Luftnetz in dB",
        13.5,
    ));
    let mut weg = None;
    tabelle(
        ui,
        "schall-paare",
        "Schallweg",
        &["Bewertung", "Status", ""],
        |ui| {
            for p in &b.schall.paare {
                ui.label(&p.titel);
                baender(ui, &p.differenz, None);
                bewertung(ui, p.reserve);
                let offen = p.offen.join("; ");
                status(ui, (!offen.is_empty()).then_some(offen.as_str()));
                if ui.button("Schallweg entfernen").clicked() {
                    weg = Some(p.nr);
                }
                ui.end_row();
                if let Some(m) = &p.mindest {
                    ui.label(txt("mindestens"));
                    baender(ui, m, None);
                    ui.end_row();
                }
            }
        },
    );
    if let Some(nummer) = weg {
        f.schall_senden(Ok(Schallauftrag::RaumpaarEntfernen { nummer }), taten);
    }
}

fn streckeneditor(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, id: u32, taten: &mut Vec<Tat>) {
    let s = &b.luft.kanaele.schall;
    f.strecke_laden(id, &b.luft.kanaele);
    let beleg = f.schall.wahl_laden(Wahl::Strecke(id), None, s);
    f.quelle_laden(beleg);
    let eigen = s.strecken.get(&id);
    let netz = b.lage.strecke(id);
    ui.label(bold(
        netz.map_or_else(
            || format!("Strecke {id} fehlt"),
            |_| format!("Strecke {id}"),
        ),
        14.,
    ));
    ui.horizontal_wrapped(|ui| {
        ui.label("Dämpfung des Kanals dB/m");
        feld(ui, &mut f.schall.kanal, "Kanal 63 bis 8000 Hz", 270.);
        if ui
            .add_enabled(netz.is_some(), Button::new("Kanaldämpfung vormerken"))
            .clicked()
        {
            let a = oktaven(&f.schall.kanal, "Dämpfung des Kanals").and_then(|daempfung| {
                Ok(Schallauftrag::Kanal {
                    strecke: id,
                    daempfung,
                    quelle: f.quelle()?,
                })
            });
            f.schall_senden(a, taten);
        }
        let kanal = eigen.and_then(|e| e.kanal.as_ref());
        ui.label(txt(
            kanal.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    ui.label(bold("Schalldämpfer und Formteile vom Gerät aus", 12.5));
    let ort =
        |p: Option<u32>| p.map_or_else(|| "auf der Strecke".to_string(), |p| format!("Punkt {p}"));
    for (nr, t) in eigen.into_iter().flat_map(|e| &e.teile) {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{nr} · {} {} · {}",
                t.teilart.name(),
                t.name,
                ort(t.punkt)
            ));
            ui.label(txt(format!("dämpft {} dB", oktaventext(&t.daempfung))));
            ui.label(txt(t.beleg.stand()));
            if ui.button("Teil ändern").clicked() {
                f.schall.teil_laden(*nr, t);
                f.quelle_laden(Some(&t.beleg));
            }
            if ui.button("Teil entfernen").clicked() {
                let a = Schallauftrag::TeilEntfernen {
                    strecke: id,
                    nummer: *nr,
                };
                f.schall_senden(Ok(a), taten);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for a in [Teilart::Schalldaempfer, Teilart::Formteil] {
            ui.selectable_value(&mut f.schall.teilart, a, a.name());
        }
        feld(ui, &mut f.schall.teil[0], "Name des Teils", 150.);
        feld(ui, &mut f.schall.teil[1], "dämpft dB, acht Werte", 230.);
        if let Some(n) = netz {
            ComboBox::from_id_salt("schall-punkt")
                .width(130.)
                .selected_text(ort(f.schall.punkt))
                .show_ui(ui, |ui| {
                    for p in [None, Some(n.von), Some(n.nach)] {
                        ui.selectable_value(&mut f.schall.punkt, p, ort(p));
                    }
                });
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Strömungsgeräusch dB");
        feld(ui, &mut f.schall.teil[2], "Teil 63 bis 8000 Hz", 230.);
        ui.label("bei");
        feld(ui, &mut f.schall.teil[3], "Teil m³/h", 80.);
        let titel = if f.schall.nummer.is_some() {
            "Änderung am Teil vormerken"
        } else {
            "Schallteil vormerken"
        };
        if ui.add_enabled(netz.is_some(), Button::new(titel)).clicked() {
            let a = f.schallteil(id);
            f.schall_senden(a, taten);
        }
        if f.schall.nummer.is_some() && ui.button("Neues Teil").clicked() {
            f.schall.teil_leeren();
        }
        if ui
            .add_enabled(eigen.is_some(), Button::new("Schallangaben entfernen"))
            .clicked()
        {
            f.schall_senden(Ok(Schallauftrag::StreckeLeeren { strecke: id }), taten);
        }
    });
}

fn auslasseditor(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, id: u32, taten: &mut Vec<Tat>) {
    let s = &b.luft.kanaele.schall;
    let punkt = b.lage.auslass(id);
    let raum = punkt.and_then(|p| b.lage.raum(p));
    f.auslass_laden(id, &b.luft.kanaele);
    let beleg = (f.schall).wahl_laden(Wahl::Auslass(id), raum.map(|r| r.key.as_str()), s);
    f.quelle_laden(beleg);
    let eigen = s.auslaesse.get(&id);
    ui.label(bold(
        punkt.map_or_else(|| format!("Auslass {id} fehlt"), |p| p.name.clone()),
        14.,
    ));
    ui.label(txt(
        "Die Dämpfung umfasst Anschlusskasten und Mündungsreflexion nach Herstellerangabe. Die Öffnungsfläche wird nur für den Schallweg aus dem Raum in das Netz gebraucht.",
    ));
    ui.horizontal_wrapped(|ui| {
        ui.label("Auslass");
        feld(ui, &mut f.schall.auslass[0], "Typ des Auslasses", 150.);
        feld(
            ui,
            &mut f.schall.auslass[1],
            "Dämpfung dB, acht Werte",
            230.,
        );
        ui.label("Strömungsgeräusch dB");
        feld(ui, &mut f.schall.auslass[2], "Auslass 63 bis 8000 Hz", 230.);
        ui.label("bei");
        feld(ui, &mut f.schall.auslass[3], "Auslass m³/h", 100.);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Hörort");
        feld(ui, &mut f.schall.auslass[4], "Abstand m", 80.);
        feld(ui, &mut f.schall.auslass[5], "Richtfaktor", 80.);
        feld(ui, &mut f.schall.auslass[6], "Öffnung m²", 90.);
        if ui
            .add_enabled(
                punkt.is_some(),
                Button::new("Schall des Auslasses vormerken"),
            )
            .clicked()
        {
            let a = f.schallauslass(id);
            f.schall_senden(a, taten);
        }
        if ui
            .add_enabled(
                eigen.is_some(),
                Button::new("Schall des Auslasses entfernen"),
            )
            .clicked()
        {
            f.schall_senden(Ok(Schallauftrag::AuslassEntfernen { punkt: id }), taten);
        }
        ui.label(txt(
            eigen.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    let Some(raum) = raum else {
        ui.label(
            txt("Der Auslass liegt in keinem Raum. Ohne Raum gibt es keinen Pegel.").color(WARNUNG),
        );
        return;
    };
    ui.add_space(4.);
    ui.label(bold(format!("Raum {}", raum.name), 12.5));
    let e = s.raeume.get(&raum.key);
    ui.horizontal_wrapped(|ui| {
        ui.label("Absorptionsfläche m²");
        feld(ui, &mut f.schall.absorption, "Raum 63 bis 8000 Hz", 230.);
        if ui.button("Absorption vormerken").clicked() {
            let a = oktaven(&f.schall.absorption, "Absorptionsfläche").and_then(|flaeche| {
                Ok(Schallauftrag::Absorption {
                    raum: raum.key.clone(),
                    flaeche,
                    quelle: f.quelle()?,
                })
            });
            f.schall_senden(a, taten);
        }
        let a = e.and_then(|e| e.absorption.as_ref());
        ui.label(txt(
            a.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Zulässiger Pegel dB(A)");
        feld(ui, &mut f.schall.grenze, "aus dem Projekt", 120.);
        if ui.button("Grenzwert vormerken").clicked() {
            let a = zahl_lesen(&f.schall.grenze, "Grenzwert").and_then(|wert| {
                Ok(Schallauftrag::Grenze {
                    raum: raum.key.clone(),
                    wert,
                    quelle: if wert.is_some() { f.quelle()? } else { None },
                })
            });
            f.schall_senden(a, taten);
        }
        let g = e.and_then(|e| e.grenze.as_ref());
        ui.label(txt(
            g.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
        if ui
            .add_enabled(e.is_some(), Button::new("Raumangaben entfernen"))
            .clicked()
        {
            let a = Schallauftrag::RaumLeeren {
                raum: raum.key.clone(),
            };
            f.schall_senden(Ok(a), taten);
        }
    });
    raumpaar(ui, f, b, &raum.key, taten);
}

/// Schallweg aus diesem Raum in einen anderen Raum mit Auslass.
fn raumpaar(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, von: &str, taten: &mut Vec<Tat>) {
    let mut ziele: BTreeMap<&str, &str> = BTreeMap::new();
    for p in b.lage.netze.iter().flat_map(|n| n.punkte.values()) {
        if p.art == Punktart::Auslass {
            if let Some(r) = b.lage.raum(p).filter(|r| r.key != von) {
                ziele.insert(&r.key, &r.name);
            }
        }
    }
    if f.schall
        .nach
        .as_ref()
        .is_some_and(|n| !ziele.contains_key(n.as_str()))
    {
        f.schall.nach = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Schallweg nach");
        let name = f.schall.nach.as_deref().and_then(|n| ziele.get(n));
        ComboBox::from_id_salt("schall-nach")
            .width(170.)
            .selected_text(name.map_or("Raum wählen", |n| n))
            .show_ui(ui, |ui| {
                for (key, name) in &ziele {
                    ui.selectable_value(&mut f.schall.nach, Some(key.to_string()), *name);
                }
            });
        feld(ui, &mut f.schall.mindest, "gefordert dB, falls nötig", 230.);
        if ui.button("Schallweg vormerken").clicked() {
            let a = f.schallpaar(von);
            f.schall_senden(a, taten);
        }
    });
}

/// Angaben, deren Bezug im Leitungsnetz oder Raumbuch fehlt. Sie bleiben, bis
/// sie hier entfernt werden.
fn ohne_bezug(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, taten: &mut Vec<Tat>) {
    let s = &b.luft.kanaele.schall;
    let mut liste: Vec<(String, Schallauftrag)> = Vec::new();
    for strang in s.geraete.keys().filter(|k| b.lage.netz(k).is_none()) {
        let a = Schallauftrag::GeraetEntfernen {
            strang: strang.clone(),
        };
        liste.push((format!("Schallleistung des Geräts {strang}"), a));
    }
    for id in s
        .strecken
        .keys()
        .filter(|id| b.lage.strecke(**id).is_none())
    {
        let a = Schallauftrag::StreckeLeeren { strecke: *id };
        liste.push((format!("Strecke {id}"), a));
    }
    for id in s
        .auslaesse
        .keys()
        .filter(|id| b.lage.auslass(**id).is_none())
    {
        let a = Schallauftrag::AuslassEntfernen { punkt: *id };
        liste.push((format!("Auslass {id}"), a));
    }
    for (key, name) in &b.schall.verwaist {
        let a = Schallauftrag::RaumLeeren { raum: key.clone() };
        liste.push((format!("Raum {name}"), a));
    }
    if liste.is_empty() {
        return;
    }
    ui.add_space(6.);
    ui.label(bold("Schallangaben ohne Bezug zum Plan", 12.5));
    for (text, a) in liste {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                txt(format!(
                    "{text} fehlt im Plan. Die Angaben bleiben erhalten."
                ))
                .color(WARNUNG),
            );
            if ui.button("Angaben löschen").clicked() {
                f.schall_senden(Ok(a), taten);
            }
        });
    }
}

fn zeile(o: &Oktaven) -> String {
    o.map(|v| v.map_or_else(|| "offen".into(), |v| fest(v, 1)))
        .join("\t")
}
fn kopf(titel: &str, ende: &str) -> String {
    let b = BAENDER.map(|b| format!("{b} Hz")).join("\t");
    format!("\n{titel}\t{b}\t{ende}\n")
}
fn sauber(t: &str) -> String {
    t.replace(['\t', '\n', '\r'], " ")
}
impl Schallwerte {
    /// Tabelle mit Tabulatoren für Tabellenkalkulationen.
    pub fn text(&self) -> String {
        let status = |o: &Option<String>| sauber(o.as_deref().unwrap_or("gerechnet"));
        let mut out = kopf("Schallleistung am Ende der Strecke dB", "Status");
        for z in &self.strecken {
            let (w, s) = (zeile(&z.leistung), status(&z.offen));
            out += &format!("Strecke {}\t{w}\t{s}\n", z.id);
        }
        out += &kopf("Schallpegel am Hörort dB", "Status\tRaum");
        for z in &self.auslaesse {
            let raum = z.raum.as_ref().map_or("kein Raum", |r| r.1.as_str());
            out += &format!(
                "{}\t{}\t{}\t{}\n",
                sauber(&z.name),
                zeile(&z.pegel),
                status(&z.offen),
                sauber(raum)
            );
        }
        out
    }
}
impl Raumschall {
    /// Räume und Schallwege über alle Stränge. Ohne Angaben leer.
    pub fn text(&self) -> String {
        let wert = |v: Option<f64>| v.map_or_else(|| "offen".into(), |v| fest(v, 1));
        let mut out = String::new();
        let status = |o: &[String]| {
            if o.is_empty() {
                "gerechnet".into()
            } else {
                sauber(&o.join("; "))
            }
        };
        if !self.raeume.is_empty() {
            out += &kopf(
                "Schallpegel im Raum über alle Stränge dB",
                "dB(A)\thöchstens dB(A)\tReserve dB\tStatus",
            );
            for r in &self.raeume {
                let grenze = r
                    .grenze
                    .map_or_else(|| "kein Grenzwert".into(), |g| fest(g, 1));
                let reserve = r.reserve.map_or_else(|| "–".into(), |g| fest(g, 1));
                out += &format!(
                    "{}\t{}\t{}\t{grenze}\t{reserve}\t{}\n",
                    sauber(&r.name),
                    zeile(&r.pegel),
                    wert(r.bewertet),
                    status(&r.offen)
                );
            }
        }
        if !self.paare.is_empty() {
            out += &kopf(
                "Pegeldifferenz zwischen Räumen über das Luftnetz dB",
                "Reserve dB\tStatus",
            );
            for p in &self.paare {
                let reserve = p.reserve.map_or_else(|| "–".into(), |g| fest(g, 1));
                out += &format!(
                    "{}\t{}\t{reserve}\t{}\n",
                    sauber(&p.titel),
                    zeile(&p.differenz),
                    status(&p.offen)
                );
            }
        }
        out
    }
}
