//! ELT-09 · Ansicht „Stromlaufplan“. Links Schema, Klemmen, Betriebsmittel und
//! offene Punkte eines Verteilers, rechts Geräte und Klemmen der Auswahl. Der
//! Plan folgt immer der Vorschau. Festgehalten wird er mit einem Vorgang.
use super::ansicht::{Ansicht, Auswahl, Editor};
use super::eingaben::{phasenwahl, quellenfelder, Folge};
use super::klemmen::aussenleiter;
use super::leitungsansicht::als_angabe;
use super::stromlauf::*;
use super::stromlaufblatt::{betriebsmittel, klemmenliste, schemablaetter, treffer, Kopf};
use super::stromlaufblatt::{BREITE, HOEHE};
use super::*;
use crate::{
    app::{bold, txt, GUT, INK, RED, SUB, TEAL, WARNUNG},
    planblatt::{paint_page, width, Mark, Page},
};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Tafel {
    #[default]
    Schema,
    Klemmen,
    Betriebsmittel,
    Punkte,
}

/// Was die Ansicht zeigt. Der Verteiler folgt der Auswahl.
#[derive(Default)]
pub(super) struct Anzeige {
    pub tafel: Tafel,
    pub seite: usize,
    pub ganz: bool,
    /// Auswahl des vorigen Bilds. Ein Wechsel blättert zum Stromkreis.
    zuletzt: Auswahl,
}

/// Bildpunkte je Papiermillimeter in lesbarer Größe.
const LESBAR: f32 = 3.9;

/// Eingaben zu den Klemmen eines Stromkreises. Null steht für „offen“.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Klemmenfeld {
    pub leiste: u16,
    pub n: bool,
    pub pe: bool,
    pub nummern: BTreeMap<Leiter, u16>,
}
impl Default for Klemmenfeld {
    fn default() -> Self {
        Self {
            leiste: 1,
            n: true,
            pe: true,
            nummern: BTreeMap::new(),
        }
    }
}
impl Klemmenfeld {
    pub fn aus(k: &Klemmen) -> Self {
        Self {
            leiste: k.leiste.max(1),
            nummern: k.nummern.clone(),
            ..Default::default()
        }
    }
}

fn gewaehltes_feld(e: &Editor) -> Option<u32> {
    let id = match &e.auswahl {
        Auswahl::Verteiler(id) => Some(*id),
        Auswahl::Kreis(nr) => e.entwurf.kreise.get(nr).map(|k| k.verteiler),
        Auswahl::Verbraucher(key) => e
            .entwurf
            .verbraucher
            .get(key)
            .and_then(|z| e.entwurf.kreise.get(&z.kreis))
            .map(|k| k.verteiler),
        Auswahl::Nichts => None,
    };
    id.filter(|id| e.entwurf.verteiler.contains_key(id))
        .or_else(|| e.entwurf.verteiler.keys().next().copied())
}
fn farbe(a: Art) -> Color32 {
    match a {
        Art::Widerspruch => RED,
        Art::Offen => WARNUNG,
    }
}
fn standfarbe(a: &Aktualitaet) -> Color32 {
    match a {
        Aktualitaet::NieFestgehalten => SUB,
        Aktualitaet::Aktuell => GUT,
        Aktualitaet::Veraltet(_) => RED,
    }
}

/// Linke Seite der Ansicht. Kopfzeilen bleiben beim Rollen stehen.
pub(super) fn stromlaufplan(e: &mut Editor, ui: &mut Ui, h: f32) -> Option<Auswahl> {
    let plan = std::mem::take(&mut e.plan);
    let wahl = inhalt(e, ui, h, &plan);
    e.plan = plan;
    wahl
}
fn inhalt(e: &mut Editor, ui: &mut Ui, h: f32, plan: &Stromlaufplan) -> Option<Auswahl> {
    let Some(f) = gewaehltes_feld(e).and_then(|id| plan.feld(id)) else {
        ui.label(bold("Noch kein Stromlaufplan", 16.));
        ui.label(txt(
            "Übernimm Zentralen und Gruppen aus dem Modell oder lege rechts einen Verteiler an.",
        ));
        return None;
    };
    let mut wahl = None;
    let oben = ui.cursor().top();
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("elektro.plan.verteiler")
            .width(190.)
            .selected_text(format!("{} · {}", f.kennzeichen, f.name))
            .show_ui(ui, |ui| {
                for x in &plan.felder {
                    let text = format!("{} · {}", x.kennzeichen, x.name);
                    if ui.selectable_label(x.id == f.id, text).clicked() {
                        wahl = Some(Auswahl::Verteiler(x.id));
                    }
                }
            });
        for (t, text) in [
            (Tafel::Schema, "Schema".to_string()),
            (Tafel::Klemmen, "Klemmen".into()),
            (Tafel::Betriebsmittel, "Betriebsmittel".into()),
            (
                Tafel::Punkte,
                format!("Offene Punkte · {}", plan.befunde.len()),
            ),
        ] {
            ui.selectable_value(&mut e.anzeige.tafel, t, text);
        }
    });
    let a = &e.aktualitaet;
    let text = format!("Stromlaufplan {}", a.text());
    ui.add(Label::new(txt(&text).color(standfarbe(a))).truncate())
        .on_hover_text(match a {
            Aktualitaet::Veraltet(t) => t.join("\n"),
            _ => "Verglichen werden alle Angaben, die auf den Blättern stehen.".into(),
        });
    if e.auswahl != e.anzeige.zuletzt {
        e.anzeige.zuletzt = e.auswahl.clone();
        e.anzeige.seite = match &e.auswahl {
            Auswahl::Kreis(nr) => (0..)
                .map_while(|s| Some(treffer(f, s)).filter(|t| !t.is_empty()))
                .position(|t| t.iter().any(|t| t.0 == *nr))
                .unwrap_or(0),
            _ => 0,
        };
    }
    let blaetter = match (&e.base, e.anzeige.tafel) {
        (Some((_, b)), Tafel::Schema) => {
            let k = Kopf::mit(&b.meta, e.kopfstand.clone(), e.aktualitaet.clone());
            schemablaetter(&k, plan, f)
        }
        _ => Vec::new(),
    };
    if e.anzeige.tafel == Tafel::Schema {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut e.anzeige.ganz, false, "Lesbar");
            ui.selectable_value(&mut e.anzeige.ganz, true, "Ganzes Blatt");
            if blaetter.len() > 1 {
                ui.separator();
                for i in 0..blaetter.len() {
                    let text = format!("Teil {}", i + 1);
                    ui.selectable_value(&mut e.anzeige.seite, i, text);
                }
            }
        });
    }
    let rest = (h - (ui.cursor().top() - oben)).max(120.);
    let id = ("elektro.plan", e.anzeige.tafel, f.id);
    if e.anzeige.tafel == Tafel::Schema {
        let seite = e.anzeige.seite.min(blaetter.len().saturating_sub(1));
        let breite = ui.available_width();
        let k = if e.anzeige.ganz {
            (breite / BREITE).min(rest / HOEHE)
        } else {
            LESBAR
        };
        ScrollArea::both()
            .id_salt(id)
            .max_height(rest)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (r, antwort) = ui.allocate_exact_size(vec2(BREITE, HOEHE) * k, Sense::click());
                if let Some(b) = blaetter.into_iter().nth(seite) {
                    if let Err(t) = paint_page(ui.painter(), r, bildschirm(ui, b)) {
                        ui.label(txt(t).color(RED));
                    }
                }
                let auf = |q: Rect| Rect::from_min_size(r.min + q.min.to_vec2() * k, q.size() * k);
                for (nr, q) in treffer(f, seite) {
                    let q = auf(q);
                    let gewaehlt = e.auswahl == Auswahl::Kreis(nr);
                    if gewaehlt || antwort.hover_pos().is_some_and(|p| q.contains(p)) {
                        let breite = if gewaehlt { 2_f32 } else { 1. };
                        let stift = Stroke::new(breite, TEAL);
                        ui.painter().rect_stroke(q, 6, stift, StrokeKind::Inside);
                    }
                    if antwort.clicked()
                        && antwort
                            .interact_pointer_pos()
                            .is_some_and(|p| q.contains(p))
                    {
                        wahl = Some(Auswahl::Kreis(nr));
                    }
                }
            });
        return wahl;
    }
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(rest)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Platz für den Rollbalken am Rand.
            ui.set_max_width(ui.available_width() - 12.);
            let liste = match e.anzeige.tafel {
                Tafel::Klemmen => klemmen(ui, e, f),
                Tafel::Betriebsmittel => mittel(ui, f),
                _ => punkte(ui, e, plan),
            };
            wahl = wahl.take().or(liste);
        });
    wahl
}

/// Die Zeichnung richtet Text nach der PDF-Schrift aus. Auf dem Bildschirm
/// bekommt er dieselbe Breite, sonst verschieben sich die Anfänge.
fn bildschirm(ui: &Ui, mut blatt: Page) -> Page {
    const PROBE: f32 = 40.;
    for m in &mut blatt.d.marks {
        let Mark::Text(_, t, groesse, _, fett, _) = m else {
            continue;
        };
        let mut schrift = FontId::proportional(PROBE);
        if *fett {
            schrift = TextStyle::Button.resolve(ui.style());
            schrift.size = PROBE;
        }
        let g = ui.painter().layout_no_wrap(t.clone(), schrift, INK);
        if g.size().x > 0. {
            *groesse *= (width(t, PROBE, *fett) / g.size().x).clamp(0.8, 1.05);
        }
    }
    blatt
}

/// Kopfzeile und Einzelheiten. Lange Texte brechen um, seitlich rollt nichts.
fn eintrag(ui: &mut Ui, kopf: RichText, rechts: (&str, Color32), gewaehlt: bool) -> bool {
    let mut geklickt = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(rechts.0).color(rechts.1));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                geklickt = ui.selectable_label(gewaehlt, kopf).clicked();
            });
        });
    });
    geklickt
}

fn klemmen(ui: &mut Ui, e: &Editor, f: &Feld) -> Option<Auswahl> {
    let mut wahl = None;
    let liste = klemmenliste(f);
    if liste.is_empty() {
        ui.label(txt("Noch keine Stromkreise an diesem Verteiler."));
    }
    for z in &liste {
        let c = match z.stand {
            "belegt" => GUT,
            "offen" => WARNUNG,
            _ => RED,
        };
        let kopf = format!("{} · {} · {}", z.klemme, z.leiter, z.kreisname);
        let ziel = match z.pfad {
            Pfad::Kreis(nr) => Auswahl::Kreis(nr),
            Pfad::Eingang => Auswahl::Verteiler(f.id),
            // Beide Enden der Zuleitung stehen beim gespeisten Verteiler.
            Pfad::Abgang(id) => Auswahl::Verteiler(id),
        };
        let gewaehlt = e.auswahl == ziel;
        if eintrag(ui, bold(kopf, 13.).color(INK), (z.stand, c), gewaehlt) {
            wahl = Some(ziel);
        }
        let text = format!(
            "von {} · Leitung {} · {} · nach {}",
            z.innen,
            z.leitung,
            z.kabel(),
            z.ziel
        );
        ui.add(Label::new(txt(text)).wrap());
        ui.separator();
    }
    wahl
}
fn mittel(ui: &mut Ui, f: &Feld) -> Option<Auswahl> {
    for m in betriebsmittel(f) {
        let c = if m.offen { WARNUNG } else { GUT };
        let stand = if m.offen { "offen" } else { "belegt" };
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(stand).color(c));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let kopf = format!("{} · {}", m.kennzeichen, m.art);
                    ui.add(Label::new(bold(kopf, 13.).color(INK)).truncate());
                });
            });
        });
        ui.add(Label::new(txt(&m.angabe).color(INK)).wrap());
        ui.add(Label::new(txt(format!("Quelle {}", m.quelle))).wrap());
        ui.separator();
    }
    None
}
fn punkte(ui: &mut Ui, e: &Editor, plan: &Stromlaufplan) -> Option<Auswahl> {
    let mut wahl = None;
    ui.label(txt(
        "Alle Verteiler. Wähle einen Punkt, um die Angaben rechts zu ergänzen.",
    ));
    for b in &plan.befunde {
        // Ein Widerspruch zwischen Stromkreisen lässt sich dort klären.
        let kreis = b.kreis.or(b.beteiligt.last().copied());
        let ziel = match (kreis, b.verteiler) {
            (Some(nr), _) => Some(Auswahl::Kreis(nr)),
            (None, Some(id)) => Some(Auswahl::Verteiler(id)),
            _ => None,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(b.art.titel(), 12.).color(farbe(b.art)));
            let gewaehlt = ziel.as_ref() == Some(&e.auswahl);
            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
            let text = txt(&b.text).color(INK);
            if ui.selectable_label(gewaehlt, text).clicked() {
                wahl = ziel;
            }
        });
    }
    wahl
}

/// Festgehaltener Stand mit seiner Schaltfläche.
fn planstand(e: &Editor, ui: &mut Ui, folge: &mut Folge) {
    ui.separator();
    ui.label(bold("Planstand", 14.));
    let a = &e.aktualitaet;
    ui.label(txt(a.text()).color(standfarbe(a)));
    let widerspruch = e.plan.widersprueche().next();
    let bereit = widerspruch.is_none() && *a != Aktualitaet::Aktuell;
    let antwort = ui
        .add_enabled(bereit, Button::new("Stand festhalten"))
        .on_disabled_hover_text(widerspruch.map_or_else(
            || "Dieser Stand ist bereits festgehalten.".to_string(),
            |b| format!("Zuerst den Widerspruch klären: {}", b.text),
        ));
    if antwort.clicked() {
        folge.vorgaenge.push(Vorgang::PlanFesthalten {});
    }
    if let Some(b) = widerspruch {
        ui.label(txt(&b.text).color(RED));
    }
    ui.label(txt(
        "Jede spätere Änderung am Inhalt kennzeichnet den Plan als veraltet. Das ist keine fachliche Freigabe.",
    ));
}

pub(super) fn uebersicht(e: &Editor, ui: &mut Ui, folge: &mut Folge) {
    if !e.plan.felder.is_empty() {
        planstand(e, ui, folge);
    }
}

/// Klemmennummer eines Leiters. Null erscheint als „offen“.
pub(super) fn nummernfeld(ui: &mut Ui, l: Leiter, wert: &mut u16) {
    ui.add(
        DragValue::new(wert)
            .range(0..=9999)
            .prefix(format!("{} ", l.titel()))
            .custom_formatter(|v, _| {
                if v == 0. {
                    "offen".into()
                } else {
                    format!("{v}")
                }
            }),
    );
}

fn klemmenwahl(ui: &mut Ui, f: &mut Klemmenfeld) {
    ui.horizontal(|ui| {
        ui.label(txt("Leiste"));
        ui.add(DragValue::new(&mut f.leiste).range(1..=99).prefix("XD"));
        ui.checkbox(&mut f.n, "N");
        ui.checkbox(&mut f.pe, "PE");
    });
}

/// Eigenschaften eines Verteilers: gemeinsame Fehlerstrom-Schutzgeräte, alle
/// offenen Klemmen und der Planstand.
pub(super) fn verteiler(e: &mut Editor, ui: &mut Ui, id: u32) -> Folge {
    let mut folge = Folge::default();
    let Some(v) = e.entwurf.verteiler.get(&id).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    ui.label(bold(format!("{} · {}", ortskennzeichen(id), v.name), 16.));
    befunde(e, ui, |b| b.verteiler == Some(id) && b.kreis.is_none());
    super::netzansicht::einspeisung(e, ui, id, &v, &mut folge);
    ui.separator();
    ui.label(bold("Fehlerstrom-Schutzgeräte", 14.));
    for (&nr, a) in &v.fehlerstromschutz {
        let kreise: Vec<String> = e
            .entwurf
            .kreise
            .iter()
            .filter(|(_, k)| k.verteiler == id && k.fehlerstromgeraet == Some(nr))
            .map(|(&nr, _)| kreisname(nr))
            .collect();
        let daran = if kreise.is_empty() {
            "ohne Stromkreis".into()
        } else {
            aufzaehlung(&kreise, 8)
        };
        let text = format!("FB{nr} · {} · {daran}", a.text.trim());
        ui.label(txt(text).color(INK)).on_hover_text(a.herkunft());
        if kreise.is_empty() && ui.button(format!("FB{nr} entfernen")).clicked() {
            folge.vorgaenge.push(Vorgang::FehlerstromschutzSetzen {
                verteiler: id,
                geraet: nr,
                angabe: None,
            });
        }
    }
    let frei = (1..=99).find(|n| !v.fehlerstromschutz.contains_key(n));
    if let Some(nr) = frei {
        let f = &mut e.felder.geraet;
        ui.add(
            TextEdit::singleline(&mut f.text)
                .char_limit(96)
                .desired_width(292.)
                .hint_text("Typ und Bezeichnung"),
        );
        quellenfelder(ui, &mut f.quelle, &mut f.stand);
        let a = als_angabe(f);
        let antwort = ui
            .add_enabled(a.pruefe("").is_ok(), Button::new(format!("FB{nr} anlegen")))
            .on_disabled_hover_text("Bezeichnung, Quelle und Stand angeben.");
        if antwort.clicked() {
            folge.vorgaenge.push(Vorgang::FehlerstromschutzSetzen {
                verteiler: id,
                geraet: nr,
                angabe: Some(a),
            });
            *f = Default::default();
        }
    }
    ui.separator();
    ui.label(bold("Klemmen aller Stromkreise", 14.));
    klemmenwahl(ui, &mut e.felder.klemmen);
    let f = &e.felder.klemmen;
    let passend: Vec<u16> = e
        .entwurf
        .kreise
        .iter()
        .filter(|(_, k)| k.verteiler == id && k.phase.is_some())
        .filter(|(_, k)| k.klemmen.is_empty() || k.klemmen.leiste == f.leiste)
        .filter(|(_, k)| {
            let mut soll = aussenleiter(k.phase).to_vec();
            soll.extend(f.n.then_some(Leiter::N));
            soll.extend(f.pe.then_some(Leiter::Pe));
            soll.iter().any(|l| !k.klemmen.nummern.contains_key(l))
        })
        .map(|(&nr, _)| nr)
        .collect();
    if ui
        .add_enabled(
            !passend.is_empty(),
            Button::new("Fehlende Klemmen vergeben"),
        )
        .on_hover_text("Fortlaufend nach der höchsten belegten Klemme. Vergebene Nummern bleiben.")
        .on_disabled_hover_text("Kein Stromkreis mit Phase und fehlender Klemme auf dieser Leiste.")
        .clicked()
    {
        folge.vorgaenge.push(Vorgang::KlemmenVergeben {
            kreise: passend,
            leiste: f.leiste,
            neutralleiter: f.n,
            schutzleiter: f.pe,
        });
    }
    planstand(e, ui, &mut folge);
    folge
}

fn befunde(e: &Editor, ui: &mut Ui, passt: impl Fn(&Planbefund) -> bool) {
    for b in e.plan.befunde.iter().filter(|b| passt(b)) {
        // Der Ort steht schon in der Überschrift.
        let text = b.text.split_once(" · ").map_or(b.text.as_str(), |t| t.1);
        ui.label(txt(text).color(farbe(b.art)));
    }
}

/// Eigenschaften eines Stromkreises: Verteiler, Fehlerstrom-Schutzgerät und
/// Klemmen. Schutzorgan und Leitung stehen in ihren eigenen Ansichten.
pub(super) fn kreis(e: &mut Editor, ui: &mut Ui, nr: u16) -> Folge {
    let mut folge = Folge::default();
    let Some(k) = e.entwurf.kreise.get(&nr).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    ui.label(bold(format!("{} · {}", kreisname(nr), k.name), 16.));
    if let Some((_, a)) = e.plan.abgang(nr) {
        ui.label(txt(format!("Schutzorgan {}", a.schutz.kennzeichen)).color(INK));
        ui.label(txt(format!("Leitung {}", a.leitung)).color(INK));
    }
    befunde(e, ui, |b| b.betrifft(nr));
    ui.separator();
    ui.label(txt("Verteiler"));
    ComboBox::from_id_salt("elektro.plan.wechsel")
        .width(270.)
        .selected_text(
            e.entwurf
                .verteiler
                .get(&k.verteiler)
                .map_or("fehlt", |v| v.name.as_str()),
        )
        .show_ui(ui, |ui| {
            for (&id, v) in &e.entwurf.verteiler {
                let text = format!("{} · {}", ortskennzeichen(id), v.name);
                if ui.selectable_label(k.verteiler == id, text).clicked() && k.verteiler != id {
                    folge.vorgaenge.push(Vorgang::VerteilerWechseln {
                        kreis: nr,
                        verteiler: id,
                    });
                }
            }
        });
    ui.label(txt("Phase"));
    if let Some(phase) = phasenwahl(ui, k.phase) {
        folge.vorgaenge.push(Vorgang::KreisSetzen {
            kreis: nr,
            name: k.name.clone(),
            verteiler: k.verteiler,
            phase,
        });
    }
    ui.label(txt("Fehlerstrom-Schutzgerät"));
    let geraete = e.entwurf.verteiler.get(&k.verteiler);
    let geraete = geraete
        .map(|v| v.fehlerstromschutz.clone())
        .unwrap_or_default();
    let name = |g: Option<u16>| {
        g.map_or_else(
            || "nicht zugeordnet".to_string(),
            |g| {
                let typ = geraete.get(&g).map_or("fehlt", |a| a.text.trim());
                format!("FB{g} · {typ}")
            },
        )
    };
    ComboBox::from_id_salt("elektro.plan.fehlerstrom")
        .width(270.)
        .selected_text(name(k.fehlerstromgeraet))
        .show_ui(ui, |ui| {
            for g in std::iter::once(None).chain(geraete.keys().copied().map(Some)) {
                let aktuell = k.fehlerstromgeraet == g;
                if ui.selectable_label(aktuell, name(g)).clicked() && !aktuell {
                    folge.vorgaenge.push(Vorgang::FehlerstromschutzZuordnen {
                        kreise: vec![nr],
                        geraet: g,
                    });
                }
            }
        });
    if geraete.is_empty() {
        ui.label(txt("Geräte legst du am Verteiler an."));
    }
    ui.separator();
    ui.label(bold("Klemmen", 14.));
    klemmenwahl(ui, &mut e.felder.klemmen);
    let f = &mut e.felder.klemmen;
    if ui
        .add_enabled(k.phase.is_some(), Button::new("Nächste freie Klemmen"))
        .on_hover_text("Nur für Leiter ohne Klemme. Vergebene Nummern bleiben.")
        .on_disabled_hover_text("Zuerst die Phase festlegen.")
        .clicked()
    {
        folge.vorgaenge.push(Vorgang::KlemmenVergeben {
            kreise: vec![nr],
            leiste: f.leiste,
            neutralleiter: f.n,
            schutzleiter: f.pe,
        });
    }
    ui.horizontal_wrapped(|ui| {
        for l in Leiter::ALLE {
            let zeigen = !l.aussen()
                || aussenleiter(k.phase).contains(&l)
                || k.klemmen.nummern.contains_key(&l);
            if !zeigen {
                continue;
            }
            let wert = f.nummern.entry(l).or_insert(0);
            nummernfeld(ui, l, wert);
        }
    });
    let neu: BTreeMap<Leiter, u16> = f
        .nummern
        .iter()
        .filter(|(_, n)| **n > 0)
        .map(|(l, n)| (*l, *n))
        .collect();
    let geaendert = neu != k.klemmen.nummern || (!neu.is_empty() && f.leiste != k.klemmen.leiste);
    ui.horizontal(|ui| {
        let leiste = f.leiste;
        if ui
            .add_enabled(geaendert, Button::new("Nummern ansetzen"))
            .clicked()
        {
            folge.vorgaenge.push(Vorgang::KlemmenSetzen {
                kreis: nr,
                leiste,
                nummern: neu,
            });
        }
        if !k.klemmen.is_empty() && ui.button("Zurücknehmen").clicked() {
            folge.vorgaenge.push(Vorgang::KlemmenSetzen {
                kreis: nr,
                leiste,
                nummern: BTreeMap::new(),
            });
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("Schutzorgan bearbeiten").clicked() {
            e.ansicht = Ansicht::Bemessung;
        }
        if ui.button("Leitung bearbeiten").clicked() {
            e.ansicht = Ansicht::Leitungen;
        }
    });
    folge
}
