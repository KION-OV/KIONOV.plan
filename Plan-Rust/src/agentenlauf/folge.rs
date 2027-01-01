//! Gemeinsame Vorschau für Fachkarten und den Fensterdialog.
//! Ein Arbeitsstand, ein geprüfter Satz, ein Schritt im Verlauf.
use super::{
    bilder::{self, Bilder, Paar},
    lauf::Arbeiter,
    wirkung, wirkung_kosten, Arc, Doc, Halt, Modellstand, OnceLock, Plan, R,
};
use crate::{
    agent::fachauftraege::{Fachauftrag, Ruecknahme, Vorschau},
    detail::Book,
    planbuch::{folgen, Sheets},
};
use eframe::egui::{ColorImage, Context, TextureHandle, Ui};

pub(crate) struct Auftrag {
    pub fach: &'static Fachauftrag,
    pub json: String,
    pub erwartet: Vorschau,
}

// Nur ausdrücklich projektinterne, synchrone Operationen. Die übrigen
// behalten ihre Fachkarte mit eigener Prüfung und ggf. Einzelfreigabe.
pub(crate) fn gemeinsam(f: &Fachauftrag) -> bool {
    use crate::*;
    matches!(f.ruecknahme, Ruecknahme::Verlauf)
        && f.stand.is_none()
        && [
            &crate::planbuch::FACHAUFTRAG,
            &ausbau::FACHAUFTRAG,
            &raumdaten::FACHAUFTRAG,
            &raumtypen::FACHAUFTRAG,
            &super::fenster::AUFTRAG,
            &oeffnung::REIHENAUFTRAG,
            &tuer::FACHAUFTRAG,
            &glaswand::FACHAUFTRAG,
            &balkon::FACHAUFTRAG,
            &baukoerper::dach::FACHAUFTRAG,
            &dacheinbau::FACHAUFTRAG,
            &vorbau::FACHAUFTRAG,
            &erschliessung::FACHAUFTRAG,
            &trinkwasser::FACHAUFTRAG,
            &abwasser::FACHAUFTRAG,
            &fussbodenheizung::FACHAUFTRAG,
            &elektro::FACHAUFTRAG,
            &anschlussdetail::FACHAUFTRAG,
            &durchbruch::FACHAUFTRAG,
            &zonen::FACHAUFTRAG,
            &achsen::FACHAUFTRAG,
            &einheiten::FACHAUFTRAG,
        ]
        .iter()
        .any(|a| std::ptr::eq(*a, f))
}

fn ausfuehren(p: &mut Plan, gruppe: &[Auftrag], h: &Halt) -> R<()> {
    for o in gruppe {
        h.atempause()?;
        if !gemeinsam(o.fach) || o.erwartet.auskunft || (o.fach.vorschau)(p, &o.json)? != o.erwartet {
            return Err(format!(
                "{} hat andere Voraussetzungen oder Folgen. Bitte einzeln neu prüfen.",
                o.fach.titel
            ));
        }
        let vor = p.revision.current();
        (o.fach.ausfuehren)(p, &o.json)?;
        if p.revision.current() == vor {
            return Err(format!("{} ist bereits enthalten.", o.fach.titel));
        }
    }
    Ok(())
}

pub(crate) struct Lauf(Arbeiter<Ergebnis>);
impl Lauf {
    pub(crate) fn starten(p: &Plan, c: Context, mut gruppe: Vec<Auftrag>, plaene: bool) -> R<Self> {
        if gruppe.iter().any(|o| o.fach.name == "planbuch") && (gruppe.len() > 1 || plaene) {
            return Err("Für den neuen Modellstand die Fachkarten wählen und „Betroffene Pläne vorbereiten“ einschalten. Ein eigener Planbuchauftrag braucht einen getrennten Vergleich.".into());
        }
        let (doc, book, linked, revision, sel) = (p.doc.clone(), p.book.clone(), p.linked, p.revision.clone(), p.sel);
        Arbeiter::starten("Fachfolge", &p.agentenlauf.plaetze, Some(c), move |h| {
            let mut p = Box::new(Plan::new(&Context::default()));
            (p.doc, p.book, p.linked, p.revision, p.sel, p.ng.auto) =
                (doc.clone(), book.clone(), linked, revision, sel, false);
            p.gemeinsam("Agent · Fachfolge", |p| {
                for o in &mut gruppe {
                    let v = (o.fach.vorschau)(p, &o.json)?;
                    if v != o.erwartet {
                        // Neu vergebene Kennungen und Folgearbeiten nur im
                        // gemeinsamen Vergleich zeigen. Nie einen Zwischenstand überschreiben.
                        if o.erwartet
                            .aenderungen
                            .iter()
                            .chain(&v.aenderungen)
                            .any(|z| z.vorher.is_some())
                        {
                            return Err(format!(
                                "{} hängt von der vorigen Änderung ab. Bitte einzeln neu prüfen.",
                                o.fach.titel
                            ));
                        }
                        o.erwartet = v;
                    }
                    ausfuehren(p, std::slice::from_ref(o), h)?;
                }
                Ok(())
            })?;
            let kosten = wirkung_kosten::folge(&doc, &book, &p, h)?;
            let wirkung = wirkung::vergleichen(&doc, &book, &p, h)?;
            let folge = Folge::neu(&doc, &book, &p, h, plaene, true)?;
            if !p.apply_step(false)? || p.doc != doc || p.book != book {
                return Err("Diese Folge lässt sich nicht vollständig zurücknehmen.".into());
            }
            let technik = bodenheizung(&book, &folge.stand.book, &folge.stand.doc);
            Ok(Ergebnis {
                technik,
                gruppe,
                folge,
                kosten,
                wirkung,
            })
        })
        .map(Self)
    }
    pub(crate) fn holen(&self) -> Option<R<Ergebnis>> {
        self.0.holen()
    }
}

// Den geänderten Boden über die Geometrie im Vorschlag zuordnen.
// Ein Raumname allein beweist weder eine Heizfläche noch ihre Leistung.
fn bodenheizung(alt: &Book, neu: &Book, d: &Doc) -> Vec<(String, Option<String>)> {
    use crate::ausbau::{dialog::im_raum, Art};
    let ix = neu.index();
    let mut aus = Vec::new();
    for a in neu.ausbau.auf_ebene(ix).filter(|a| a.art() == Art::Boden) {
        if alt.ausbau.auf_ebene(ix).any(|b| a == b) {
            continue;
        }
        let mut zugeordnet = false;
        for (&id, raum) in &neu.fussbodenheizung.raeume {
            if raum.ebene == ix && im_raum(d, &neu.ausbau, ix, Art::Boden, raum.punkt) == Some(a) {
                let nr = crate::fussbodenheizung::raumkennung(id);
                aus.push((
                    format!("{} · {nr} · Heizleistung mit dem neuen Bodenaufbau prüfen", a.name()),
                    Some(nr),
                ));
                zugeordnet = true;
            }
        }
        if !zugeordnet {
            aus.push((format!("{} · Keine Fußbodenheizung zugeordnet. Die Heizleistung lässt sich für diesen Boden nicht vergleichen.", a.name()), None));
        }
    }
    aus
}

pub(crate) struct Ergebnis {
    pub technik: Vec<(String, Option<String>)>,
    gruppe: Vec<Auftrag>,
    pub folge: Folge,
    pub kosten: String,
    pub wirkung: Vec<wirkung::Wirkung>,
}
impl Ergebnis {
    pub(crate) fn heizflaeche(&self) -> Option<String> {
        let o = self.gruppe.iter().find(|o| o.fach.name == "fussbodenheizung")?;
        let a = serde_json::from_str::<serde_json::Value>(&o.json).ok()?;
        a["bauteil"]
            .as_str()
            .filter(|s| s.starts_with("BH-"))
            .map(str::to_owned)
    }
    pub(crate) fn werte(&self, ui: &mut Ui) {
        for o in &self.gruppe {
            ui.strong(o.fach.titel);
            ui.label(o.erwartet.betroffen.join(", "));
            for z in &o.erwartet.aenderungen {
                ui.label(format!(
                    "{} · {} → {}",
                    z.titel,
                    z.vorher.as_deref().unwrap_or("–"),
                    z.nachher.as_deref().unwrap_or("–")
                ));
            }
            for t in &o.erwartet.unsicher {
                ui.small(t);
            }
        }
    }
    pub(crate) fn annehmen(&self, p: &mut Plan) -> R<()> {
        if p.agentenlauf_gesperrt() || p.bau.inputs.is_some() || p.sheets.pending() || p.fussbodenheizung.pending() {
            return Err("Bitte zuerst die laufende Bearbeitung abschließen.".into());
        }
        p.gemeinsam("Agent · Fachfolge", |p| {
            ausfuehren(p, &self.gruppe, &Halt::default())?;
            self.folge.uebernehmen(p)
        })?;
        folgen::aktualisieren(p);
        Ok(())
    }
}

struct Ansicht {
    bilder: [ColorImage; 2],
    texturen: OnceLock<[TextureHandle; 2]>,
}
impl Ansicht {
    fn zeigen(&self, ui: &mut Ui) {
        let t = self.texturen.get_or_init(|| {
            self.bilder
                .each_ref()
                .map(|b| ui.ctx().load_texture("Fachfolge", b.clone(), Default::default()))
        });
        let id = ui.id().with("ansicht");
        let mut i = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(1);
        ui.horizontal(|ui| {
            ui.strong("3D");
            ui.selectable_value(&mut i, 0, "Vorher");
            ui.selectable_value(&mut i, 1, "Nachher");
        });
        ui.data_mut(|d| d.insert_temp(id, i));
        ui.image((
            t[i].id(),
            t[i].size_vec2() * (ui.available_width() / t[i].size_vec2().x).min(1.),
        ));
    }
}

pub(crate) struct Folge {
    stand: Modellstand,
    satz: Option<R<Sheets>>,
    bilder: Bilder,
    raum: Option<Ansicht>,
    pub befund: String,
}
impl Folge {
    pub(super) fn neu(d: &Doc, b: &Book, p: &Plan, h: &Halt, plaene: bool, raum: bool) -> R<Self> {
        let mut v = folgen::vergleichen(d, b, p, h)?;
        let mut bilder = bilder::zeichnungen(&mut v);
        if b.sheets != p.book.sheets {
            let alt = Modellstand {
                doc: d.clone(),
                book: b.clone(),
                revision: [0; 2],
            };
            for (titel, vor, nach) in crate::planbuch::offenliste::blattpaare(&alt, p) {
                h.atempause()?;
                bilder.push(Arc::new(Paar { titel, vor, nach }));
            }
        }
        let stand = Modellstand {
            doc: p.doc.clone(),
            book: p.book.clone(),
            revision: p.modellrevision(),
        };
        let mut befund = if bilder.is_empty() {
            "Keine geänderte Planzeichnung. Maßgeblich sind die Werte der Fachkarte.".into()
        } else {
            format!("{} geänderte Zeichnungen", bilder.len())
        };
        for e in &v.offen {
            befund.push_str(&format!(" · {e}"));
        }
        let satz = if plaene {
            let r = v.vorbereiten(p, h).and_then(|s| {
                let mut probe = Box::new(Plan::new(&Context::default()));
                (probe.doc, probe.book, probe.linked, probe.ng.auto) = (p.doc.clone(), p.book.clone(), p.linked, false);
                probe.revision = p.revision.clone();
                let mut neu = p.book.clone();
                neu.sheets = s.clone();
                probe.try_commit_all(p.doc.clone(), neu, false)?;
                if probe.book.sheets != s {
                    return Err("Die Blätter weichen vom Vorschlag ab.".into());
                }
                let mut nummern = Vec::new();
                for (titel, vor, nach) in crate::planbuch::offenliste::blattpaare(&stand, &probe) {
                    h.atempause()?;
                    nummern.push(titel.clone());
                    bilder.push(Arc::new(Paar { titel, vor, nach }));
                }
                if nummern.is_empty() {
                    return Err("Kein geändertes Blatt im Satz.".into());
                }
                let m = Arc::new(Modellstand {
                    doc: probe.doc.clone(),
                    book: probe.book.clone(),
                    revision: [0; 2],
                });
                let liste = crate::offenliste::rechnen::Speicher::default()
                    .liste(&m, h.abbruch())
                    .ok_or("Blattprüfung unterbrochen.")?;
                let frei = liste
                    .blaetter
                    .iter()
                    .filter(|b| b.angelegt && !liste.eintraege.iter().any(|e| e.sperrt_blatt.contains(&b.nr)))
                    .count();
                befund = format!(
                    "{} Blätter vorbereitet · {}. PLN-18 · {frei} von {} ohne offene Angaben. Freigabe offen.",
                    nummern.len(),
                    nummern.join(", "),
                    liste.blaetter.len()
                );
                for e in liste.eintraege.iter().filter(|e| !e.sperrt_blatt.is_empty()).take(3) {
                    befund.push_str(&format!("\n• {}", e.was));
                }
                if !probe.apply_step(false)? || probe.doc != p.doc || probe.book != p.book {
                    return Err("Die Planfolge lässt sich nicht vollständig zurücknehmen.".into());
                }
                Ok(s)
            });
            if let Err(e) = &r {
                befund = format!("Planfolge offen · {e}");
            }
            Some(r)
        } else {
            None
        };
        h.atempause()?;
        let raum = if raum {
            let bild = |d, b| crate::raum::gebaeude(d, b, None, 0.55, 0.85, 720, 420, 1.8, false);
            let a = bild(d, b);
            h.atempause()?;
            let z = bild(&p.doc, &p.book);
            (a != z).then(|| Ansicht {
                bilder: [a, z],
                texturen: OnceLock::new(),
            })
        } else {
            None
        };
        Ok(Self {
            stand,
            satz,
            bilder,
            raum,
            befund,
        })
    }
    pub(crate) fn zeigen(&self, ui: &mut Ui) {
        ui.label(&self.befund);
        bilder::zeigen(ui, &self.bilder);
        if let Some(r) = &self.raum {
            ui.collapsing("Räumlicher Vergleich", |ui| r.zeigen(ui));
        }
    }
    pub(crate) fn gross(&self, ui: &mut Ui, h: f32) {
        let id = ui.id().with("ansicht_fach");
        let mut drei = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if let Some(r) = &self.raum {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut drei, false, "Planvergleich");
                ui.selectable_value(&mut drei, true, "3D");
            });
            ui.data_mut(|d| d.insert_temp(id, drei));
            if drei || self.bilder.is_empty() {
                r.zeigen(ui);
                return;
            }
        }
        if self.bilder.is_empty() {
            ui.label(&self.befund);
            return;
        }
        bilder::vergleich(ui, &self.bilder, Some(h - 46.));
    }
    pub(crate) fn bereit(&self) -> bool {
        !matches!(self.satz, Some(Err(_)))
    }
    pub(super) fn uebernehmen(&self, p: &mut Plan) -> R<()> {
        let mut b = p.book.clone();
        b.agent = self.stand.book.agent.clone();
        if self.stand.doc != p.doc || self.stand.book != b {
            return Err("Der Vorschlagsstand hat sich geändert. Bitte die gesamte Folge neu prüfen.".into());
        }
        if let Some(s) = &self.satz {
            if p.sheets.pending() {
                return Err("Bitte zuerst die Blattbearbeitung abschließen.".into());
            }
            let mut neu = p.book.clone();
            neu.sheets = s.as_ref().map_err(Clone::clone)?.clone();
            p.try_commit_all(p.doc.clone(), neu, false)?;
        }
        Ok(())
    }
}
