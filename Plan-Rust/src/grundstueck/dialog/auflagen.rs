//! LAND-04 · Reiter „Baufenster“: Auflagen eintragen, Hauslagen vergleichen,
//! den engsten Punkt im Schnitt zeigen und eine Lage freigeben. LAND-14
//! ergänzt Dachanteile, Eckbögen, Dachüberstand und Untergeschosse.
use super::*;
use crate::detail::Book;
use crate::grundstueck::auflagen::ansatz::{Ansatz, Giebelform, Posten};
use crate::grundstueck::auflagen::{freigabe, haus, pruefung as rechnung, schnitt, Art, Auflage, Ausnahme, Gelaendebezug, Herkunft, Verlauf, Vorgang};
use crate::grundstueck::auflagen::grundlagen::{Entscheidung, Ergebnis as Entscheid}; // EUR-08
use crate::kern::Doc;
use crate::regelwerk::grundlage::{Bindung, Grundlagenart}; // EUR-08
use crate::regelwerk::Regelwerk;
use crate::wegsuche::grenzwert::{feldzeile, meter, Angabe, Grenzwert, Urteil};
use std::collections::BTreeMap;

/// Ergebnis einer Hauslage samt Schnitt und Freigabe.
struct Ergebnis {
    haus: haus::Hauslage,
    pruefung: R<rechnung::Pruefung>,
    schnitt: R<schnitt::Schnitt>,
    sperren: Vec<String>,
    freigabe: Option<String>,
    /// EUR-08: Freigabe, die nicht mehr gilt.
    verfallen: Option<String>,
}
/// Zwischenspeicher, gültig für genau diesen Entwurf, dieses Regelwerk und
/// diesen Stand des Modells.
struct Rechenstand {
    revision: u64,
    grundstueck: Grundstueck,
    regelwerk: Regelwerk,
    ergebnisse: Vec<Ergebnis>,
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Bezugswahl {
    #[default]
    Offen,
    Tiefster,
    Mittel,
    Fest,
}

pub(super) struct Eingabe {
    stand: Option<Rechenstand>,
    lage: String,
    pub(super) im_schnitt: bool,
    art: Art,
    name: String,
    wert: String,
    mindest: String,
    ansaetze: BTreeMap<Posten, String>,
    giebelform: Option<Giebelform>,
    profil: String,
    fundstelle: String,
    dokument: String,
    dokument_stand: String,
    geschlossen: bool,
    bezug: Bezugswahl,
    bezugshoehe: String,
    unsicher: String,
    ausnahme: String,
    ausnahme_unten: bool,
    zugelassen: String,
    begruendung: String,
    beleg: String,
    /// EUR-08: Flurstücke, für die nicht entschieden wurde.
    ohne_flurstuecke: BTreeSet<String>,
    entscheid: Option<Entscheid>,
    durch: String,
    datum: String,
    bescheid: String,
    person: String,
    rolle: String,
    /// Freigabe, die nach dem Zeichnen ausgeführt wird.
    pub(super) freigeben: Option<[String; 3]>,
}
impl Default for Eingabe {
    fn default() -> Self {
        let leer = String::new;
        Self {
            stand: None,
            lage: leer(),
            im_schnitt: false,
            art: Art::Grenzabstand,
            name: leer(),
            wert: leer(),
            mindest: leer(),
            ansaetze: BTreeMap::new(),
            giebelform: None,
            profil: leer(),
            fundstelle: leer(),
            dokument: leer(),
            dokument_stand: leer(),
            geschlossen: false,
            bezug: Bezugswahl::Offen,
            bezugshoehe: leer(),
            unsicher: leer(),
            ausnahme: leer(),
            ausnahme_unten: false,
            zugelassen: leer(),
            begruendung: leer(),
            beleg: leer(),
            ohne_flurstuecke: BTreeSet::new(),
            entscheid: None,
            durch: leer(),
            datum: leer(),
            bescheid: leer(),
            person: leer(),
            rolle: leer(),
            freigeben: None,
        }
    }
}

fn rechnen(doc: &Doc, book: &Book, g: &Grundstueck, revision: u64) -> Rechenstand {
    let mut b = book.clone();
    b.site.grundstueck = Some(Box::new(g.clone()));
    let ergebnisse = haus::hauslagen(doc, &b)
        .into_iter()
        .map(|haus| {
            let pruefung = rechnung::pruefen(&b, &haus);
            let schnitt = pruefung.as_ref().map_err(Clone::clone).and_then(|p| schnitt::schneiden(&b, &haus, p));
            let (sperren, freigabe, verfallen) = match &pruefung {
                Ok(p) => (
                    freigabe::sperren(&b, p),
                    freigabe::gilt(&b, &haus, p).map(|f| format!("Freigegeben am {} durch {} ({}).", f.datum, f.person, f.rolle)),
                    freigabe::veraltet(&b, &haus, p).map(|f| format!("Veraltet: Die Freigabe vom {} durch {} gilt nicht mehr.", f.datum, f.person)),
                ),
                Err(e) => (vec![e.clone()], None, None),
            };
            Ergebnis { haus, pruefung, schnitt, sperren, freigabe, verfallen }
        })
        .collect();
    Rechenstand { revision, grundstueck: g.clone(), regelwerk: book.regelwerk.clone(), ergebnisse }
}

impl Ansicht {
    /// Wählt für die Fensterprobe Hauslage und Ansicht.
    pub(super) fn hauslage_zeigen(&mut self, lage: &str, im_schnitt: bool) {
        self.reiter = Reiter::Baufenster;
        self.bau.lage = lage.into();
        self.bau.im_schnitt = im_schnitt;
    }
    fn auflage(&mut self, v: Vorgang) -> bool {
        self.schritt(Schritt::Auflagen(v));
        self.fehler.is_empty()
    }
    /// Rechnet nur neu, wenn sich Grundstück, Regelwerk oder Modell geändert
    /// haben.
    pub(super) fn auflagen_rechnen(&mut self, p: &Plan) {
        let Some(g) = &self.entwurf else {
            self.bau.stand = None;
            return;
        };
        let aktuell = self.bau.stand.as_ref().is_some_and(|s| s.revision == p.revision.current() && s.grundstueck == *g && s.regelwerk == p.book.regelwerk);
        if !aktuell {
            self.bau.stand = Some(rechnen(&p.doc, &p.book, g, p.revision.current()));
        }
        let namen: Vec<&str> = self.bau.stand.iter().flat_map(|s| &s.ergebnisse).map(|e| e.haus.name.as_str()).collect();
        if !namen.contains(&self.bau.lage.as_str()) {
            self.bau.lage = namen.first().map_or(String::new(), |n| (*n).to_owned());
        }
    }
    fn ergebnis(&self) -> Option<&Ergebnis> {
        self.bau.stand.as_ref()?.ergebnisse.iter().find(|e| e.haus.name == self.bau.lage)
    }

    pub(super) fn auflagen_seite(&mut self, ui: &mut Ui, p: &Plan) {
        let Some(g) = self.entwurf.clone().filter(|g| g.lage.is_some()) else {
            ui.label(txt("Zuerst ein Kataster einlesen und die Flurstücke des Baugrundstücks wählen."));
            return;
        };
        let eigene = g.baugrundstueck();
        ui.label(bold(format!("Baugrundstück · {}", if eigene.is_empty() { "keines gewählt".into() } else { eigene.join(", ") }), 14.));
        ui.horizontal(|ui| {
            if ui.add_enabled(!g.auswahl.is_empty() && g.auflagen.baugrundstueck != g.auswahl, Button::new("Auswahl festhalten")).clicked() {
                self.auflage(Vorgang::Baugrundstueck(g.auswahl.clone()));
            }
            if ui.add_enabled(!g.auflagen.baugrundstueck.is_empty(), Button::new("Der Auswahl folgen")).clicked() {
                self.auflage(Vorgang::Baugrundstueck(vec![]));
            }
        });
        ui.separator();
        self.ergebnis_seite(ui);
        self.auflagen_liste(ui, &g, &p.book.regelwerk);
        self.auflage_eingeben(ui, p);
        self.ausnahme_eingeben(ui, &g, &p.book.regelwerk);
        self.freigabe_eingeben(ui);
    }

    fn ergebnis_seite(&mut self, ui: &mut Ui) {
        let lagen: Vec<(String, String)> = self
            .bau
            .stand
            .iter()
            .flat_map(|s| &s.ergebnisse)
            .map(|e| {
                let t = match &e.pruefung {
                    Ok(p) => match p.zahlen() {
                        (0, 0) => "eingehalten".into(),
                        (a, o) => format!("{a} Abweichungen, {o} offen"),
                    },
                    Err(_) => "nicht prüfbar".into(),
                };
                (e.haus.name.clone(), t)
            })
            .collect();
        ui.label(bold("Hauslage", 14.));
        if lagen.is_empty() {
            ui.label(txt("Im Projekt gibt es noch kein Gebäude und keine Variante der Standortstudie."));
            return;
        }
        for (n, t) in lagen {
            ui.radio_value(&mut self.bau.lage, n.clone(), format!("{n} · {t}"));
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.bau.im_schnitt, false, "Lageplan");
            ui.selectable_value(&mut self.bau.im_schnitt, true, "Schnitt an der Grenze");
        });
        let Some(e) = self.ergebnis() else { return };
        match &e.pruefung {
            Ok(p) => {
                for b in &p.befunde {
                    ui.label(bold(b.titel(), 12.5));
                    ui.label(txt(format!("Ist {} · Soll {}", b.ist, b.soll)));
                    ui.label(txt(b.urteil.text()).color(if b.urteil == Urteil::Eingehalten { GUT } else { b.urteil.farbe() }));
                    for t in &b.veraltet {
                        ui.label(bold(format!("Veraltet: {t}"), 12.).color(RED));
                    }
                    if !b.ausnahme_grund.is_empty() {
                        ui.label(txt(&b.ausnahme_grund).color(WARNUNG));
                    }
                }
                for t in &p.ueberbau {
                    ui.label(txt(t).color(RED));
                }
                for h in &p.hinweise {
                    ui.label(txt(h));
                }
            }
            Err(t) => {
                ui.label(txt(t).color(RED));
            }
        }
        ui.separator();
    }

    fn auflagen_liste(&mut self, ui: &mut Ui, g: &Grundstueck, r: &Regelwerk) {
        ui.label(bold("Auflagen", 14.));
        for a in &g.auflagen.liste {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{} · {}", a.name, a.art.titel())));
                if ui.small_button("Entfernen").clicked() {
                    self.auflage(Vorgang::Entfernen { name: a.name.clone() });
                }
            });
            for (was, w) in a.angaben() {
                ui.label(txt(format!("{was} {} · {}", de(w.wert, 3), w.herkunft())).color(SUB));
            }
            if let Some(f) = a.giebelform {
                ui.label(txt(format!("Giebelseite: {}", f.titel())).color(SUB));
            }
            let namen: Vec<String> = a.bindungen().iter().map(|b| format!("{}, Ausgabe {}", b.name(r), b.fassung)).collect();
            if !namen.is_empty() {
                ui.label(txt(format!("Grundlage: {}", namen.join(" · "))).color(SUB));
            }
            if a.veraltet(r) {
                ui.label(bold("Veraltet: Die Grundlage hat sich geändert.", 12.).color(RED));
                if ui.small_button("Verglichen, Angaben gelten weiter").on_hover_text("Nur bestätigen, wenn alle Werte und der Verlauf mit der gewählten Ausgabe übereinstimmen. Sonst die Auflage neu eintragen.").clicked() {
                    match a.nachgefuehrt(r) {
                        Ok(a) => {
                            self.auflage(Vorgang::Auflage(a));
                        }
                        Err(e) => self.fehler = e,
                    }
                }
            }
        }
        ui.separator();
    }

    fn auflage_eingeben(&mut self, ui: &mut Ui, p: &Plan) {
        ui.label(bold("Auflage eintragen", 14.));
        ui.label(txt("PLAN liefert keine Rechtswerte. Wert und Verlauf aus dem Bescheid oder Plan übernehmen. Was fehlt, bleibt offen."));
        let b = &mut self.bau;
        ComboBox::from_id_salt("auflage.art").selected_text(b.art.titel()).show_ui(ui, |ui| {
            for a in Art::ALLE {
                ui.selectable_value(&mut b.art, a, a.titel());
            }
        });
        feldzeile(ui, "Name", &mut b.name, b.art.titel());
        let posten = Posten::fuer(b.art);
        {
            // EUR-08: Werte und Verlauf verweisen auf dieselbe Grundlage.
            let profile: Vec<_> = p.book.regelwerk.auswahl_profile().into_iter().filter(|r| r.art != Some(Grundlagenart::Grenzen)).collect();
            if profile.is_empty() {
                b.profil.clear();
                ui.label(txt("Es gibt noch keine Grundlage. Zuerst unter „Was gilt hier“ eintragen, woher die Vorgabe stammt.").color(WARNUNG));
            } else {
                if !profile.iter().any(|r| r.kennung == b.profil) {
                    b.profil = profile[0].kennung.clone();
                }
                ComboBox::from_id_salt("auflage.profil").width(300.).selected_text(profile.iter().find(|r| r.kennung == b.profil).map_or(String::new(), |r| format!("{} · {}", r.titel, r.fassung))).show_ui(ui, |ui| {
                    for r in &profile {
                        ui.selectable_value(&mut b.profil, r.kennung.clone(), format!("{} · {}", r.titel, r.fassung));
                    }
                });
                if !b.art.wert().is_empty() {
                    feldzeile(ui, "Wert", &mut b.wert, b.art.wert());
                }
                if b.art == Art::Abstandsflaeche {
                    feldzeile(ui, "Mindesttiefe", &mut b.mindest, "In m, sonst leer");
                }
                for p in posten {
                    feldzeile(ui, p.kurz(), b.ansaetze.entry(*p).or_default(), p.titel(b.art));
                }
                if b.art == Art::Abstandsflaeche {
                    ComboBox::from_id_salt("auflage.giebelform").width(300.).selected_text(b.giebelform.map_or("Form der Giebelseite offen", Giebelform::titel)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut b.giebelform, None, "Form der Giebelseite offen");
                        for f in Giebelform::ALLE {
                            ui.selectable_value(&mut b.giebelform, Some(f), f.titel());
                        }
                    });
                }
                if !posten.is_empty() {
                    ui.label(txt("0 heißt, dass etwas nicht zählt. Leere Ansätze bleiben offen.").color(SUB));
                }
                if !b.art.wert().is_empty() || !posten.is_empty() {
                    feldzeile(ui, "Fundstelle", &mut b.fundstelle, "Abschnitt, Blatt oder Seite");
                }
            }
        }
        if b.art.mit_bezug() {
            ComboBox::from_id_salt("auflage.bezug")
                .width(300.)
                .selected_text(match b.bezug {
                    Bezugswahl::Offen => "Höhenbezug offen",
                    Bezugswahl::Tiefster => "Tiefstes Gelände",
                    Bezugswahl::Mittel => "Mittel der Ecken",
                    Bezugswahl::Fest => "Feste Höhe",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut b.bezug, Bezugswahl::Offen, "Höhenbezug offen");
                    ui.selectable_value(&mut b.bezug, Bezugswahl::Tiefster, "Tiefstes Gelände");
                    ui.selectable_value(&mut b.bezug, Bezugswahl::Mittel, "Mittel der Ecken");
                    ui.selectable_value(&mut b.bezug, Bezugswahl::Fest, "Feste Höhe");
                });
            if b.bezug == Bezugswahl::Fest {
                feldzeile(ui, "Höhe", &mut b.bezugshoehe, "Absolute Höhe in m");
            }
        }
        let verlauf = b.art.verlauf();
        if verlauf != Verlauf::Keiner {
            feldzeile(ui, "Dokument", &mut b.dokument, "Plan mit dem Verlauf");
            feldzeile(ui, "Stand", &mut b.dokument_stand, "JJJJ-MM-TT");
            if verlauf == Verlauf::LinieOderFlaeche {
                ui.checkbox(&mut b.geschlossen, "Verlauf ist eine geschlossene Fläche");
            }
        }
        feldzeile(ui, "Offen", &mut b.unsicher, "Was noch ungeklärt ist");
        if verlauf != Verlauf::Keiner {
            self.zeichnen_zeile(ui, "Verlauf");
        }
        if ui.button("Auflage übernehmen").clicked() {
            match self.auflage_bilden(&p.book.regelwerk) {
                Ok(a) => {
                    if self.auflage(Vorgang::Auflage(a)) {
                        self.zeichnen_beenden();
                        let b = &mut self.bau;
                        for t in [&mut b.name, &mut b.wert, &mut b.mindest, &mut b.unsicher] {
                            t.clear();
                        }
                        b.ansaetze.clear();
                        b.giebelform = None;
                    }
                }
                Err(e) => self.fehler = e,
            }
        }
        ui.separator();
    }
    fn auflage_bilden(&self, r: &Regelwerk) -> R<Auflage> {
        let b = &self.bau;
        // EUR-08: Die Ausgabe kommt aus der gewählten Grundlage.
        let ausgabe = r.auswahl.get(&b.profil).cloned();
        let angabe = |t: &str| -> R<Angabe> { Ok(Angabe { wert: meter(t)?, fundstelle: b.fundstelle.clone(), stand: ausgabe.clone().ok_or("Zuerst eine Grundlage wählen.")?, profil: b.profil.clone() }) };
        let wert = |t: &str| -> R<Option<Grenzwert>> {
            if t.trim().is_empty() || b.art.wert().is_empty() {
                return Ok(None);
            }
            angabe(t)?.binden(r).map(Some)
        };
        let ansaetze = Posten::fuer(b.art)
            .iter()
            .filter_map(|p| Some((*p, b.ansaetze.get(p).filter(|t| !t.trim().is_empty())?)))
            .map(|(p, t)| Ok((p, Ansatz::binden(&angabe(t)?, r)?)))
            .collect::<R<BTreeMap<_, _>>>()?;
        let verlauf = b.art.verlauf();
        let name = if b.name.trim().is_empty() { b.art.titel() } else { b.name.trim() };
        Ok(Auflage {
            verlauf: if verlauf == Verlauf::Keiner { vec![] } else { self.punkte.clone() },
            grundlage: if verlauf != Verlauf::Keiner && ausgabe.is_some() { Some(Bindung::an(r, &b.profil)?) } else { None },
            geschlossen: verlauf == Verlauf::Flaeche || verlauf == Verlauf::LinieOderFlaeche && b.geschlossen,
            herkunft: (verlauf != Verlauf::Keiner && !b.dokument.trim().is_empty())
                .then(|| Herkunft { dokument: b.dokument.trim().into(), stand: b.dokument_stand.trim().into() }),
            wert: wert(&b.wert)?,
            mindest: if b.art == Art::Abstandsflaeche { wert(&b.mindest)? } else { None },
            bezug: match b.bezug {
                _ if !b.art.mit_bezug() => None,
                Bezugswahl::Offen => None,
                Bezugswahl::Tiefster => Some(Gelaendebezug::TiefsterPunkt),
                Bezugswahl::Mittel => Some(Gelaendebezug::Eckenmittel),
                Bezugswahl::Fest => Some(Gelaendebezug::Fest(meter(&b.bezugshoehe)?)),
            },
            ansaetze,
            giebelform: b.giebelform.filter(|_| b.art == Art::Abstandsflaeche),
            unsicher: b.unsicher.trim().into(),
            ..Auflage::neu(name, b.art)
        })
    }

    fn ausnahme_eingeben(&mut self, ui: &mut Ui, g: &Grundstueck, r: &Regelwerk) {
        ui.label(bold("Ausnahmen", 14.));
        for a in &g.auflagen.ausnahmen {
            ui.horizontal_wrapped(|ui| {
                let fehlt = a.fehlt();
                let t = if fehlt.is_empty() { format!("belegt durch {}", a.angaben.beleg) } else { format!("nicht belegt, es fehlt {}", fehlt.join(" und ")) };
                ui.label(txt(format!("{}: {t}", a.wofuer())).color(if fehlt.is_empty() { INK } else { WARNUNG }));
                if ui.small_button("Entfernen").clicked() {
                    self.auflage(Vorgang::AusnahmeEntfernen { auflage: a.auflage.clone(), hauslage: a.hauslage.clone(), unten: a.unten, flurstuecke: a.flurstuecke.clone() });
                }
            });
            if let Some(e) = &a.entscheidung {
                ui.label(txt(e.text()).color(SUB));
            }
            if a.belegt() {
                if let Err(t) = a.wirkung(r, g.baugrundstueck()) {
                    ui.label(txt(t).color(WARNUNG));
                }
            }
        }
        let Some(erste) = g.auflagen.liste.first().filter(|_| !self.bau.lage.is_empty()) else {
            ui.separator();
            return;
        };
        let b = &mut self.bau;
        if g.auflagen.finden(&b.ausnahme).is_none() {
            b.ausnahme = erste.name.clone();
        }
        ComboBox::from_id_salt("auflage.ausnahme").width(300.).selected_text(&b.ausnahme).show_ui(ui, |ui| {
            for a in &g.auflagen.liste {
                ui.selectable_value(&mut b.ausnahme, a.name.clone(), &a.name);
            }
        });
        let einheit = g.auflagen.finden(&b.ausnahme).map_or("", |a| a.art.einheit());
        feldzeile(ui, "Zugelassen", &mut b.zugelassen, if einheit.is_empty() { "Zahl laut Beleg" } else if einheit == "m" { "In m laut Beleg" } else { "In m² laut Beleg" });
        ui.checkbox(&mut b.ausnahme_unten, "Für die Untergeschosse");
        feldzeile(ui, "Begründung", &mut b.begruendung, "Warum sie nötig ist");
        ui.label(txt("Die Ausnahme gilt nur für die angekreuzten Flurstücke:"));
        for n in g.baugrundstueck() {
            let mut an = !b.ohne_flurstuecke.contains(n);
            if ui.checkbox(&mut an, n).changed() && !b.ohne_flurstuecke.remove(n) {
                b.ohne_flurstuecke.insert(n.clone());
            }
        }
        let wahl = |e: Option<Entscheid>| match e {
            None => "Noch nicht entschieden",
            Some(Entscheid::Erteilt) => "Ausnahme erteilt",
            Some(Entscheid::Abgelehnt) => "Ausnahme abgelehnt",
        };
        ComboBox::from_id_salt("auflage.entscheid").width(300.).selected_text(wahl(b.entscheid)).show_ui(ui, |ui| {
            for e in [None, Some(Entscheid::Erteilt), Some(Entscheid::Abgelehnt)] {
                ui.selectable_value(&mut b.entscheid, e, wahl(e));
            }
        });
        if b.entscheid.is_some() {
            feldzeile(ui, "Durch", &mut b.durch, "Behörde oder Person");
            feldzeile(ui, "Datum", &mut b.datum, "JJJJ-MM-TT");
            let bescheide: Vec<_> = r.auswahl_profile().into_iter().filter(|q| q.art == Some(Grundlagenart::Bescheid)).collect();
            if !bescheide.iter().any(|q| q.kennung == b.bescheid) {
                b.bescheid.clear();
            }
            let titel = bescheide.iter().find(|q| q.kennung == b.bescheid).map_or("Ohne eingetragenen Bescheid".to_owned(), |q| q.titel.clone());
            ComboBox::from_id_salt("auflage.bescheid").width(300.).selected_text(titel).show_ui(ui, |ui| {
                ui.selectable_value(&mut b.bescheid, String::new(), "Ohne eingetragenen Bescheid");
                for q in &bescheide {
                    ui.selectable_value(&mut b.bescheid, q.kennung.clone(), &q.titel);
                }
            });
        }
        feldzeile(ui, "Beleg", &mut b.beleg, "Bescheid mit Datum");
        if ui.button(format!("Ausnahme für {} eintragen", b.lage)).clicked() {
            let eingabe = (|| -> R<_> {
                let wert = if b.zugelassen.trim().is_empty() { None } else { Some(meter(&b.zugelassen)?) };
                let flurstuecke: Vec<String> = g.baugrundstueck().iter().filter(|n| !b.ohne_flurstuecke.contains(*n)).cloned().collect();
                if flurstuecke.is_empty() {
                    return Err("Mindestens ein Flurstück ankreuzen.".into());
                }
                let entscheidung = match b.entscheid {
                    None => None,
                    Some(ergebnis) => Some(Entscheidung {
                        ergebnis,
                        durch: b.durch.trim().into(),
                        datum: b.datum.trim().into(),
                        bescheid: if b.bescheid.is_empty() { None } else { Some(Bindung::an(r, &b.bescheid)?) },
                    }),
                };
                Ok((wert, flurstuecke, entscheidung))
            })();
            match eingabe {
                Ok((wert, flurstuecke, entscheidung)) => {
                    let a = Ausnahme {
                        auflage: b.ausnahme.clone(),
                        hauslage: b.lage.clone(),
                        unten: b.ausnahme_unten,
                        wert,
                        angaben: crate::regelwerk::Ausnahme {
                            gegenstand: format!("{} · {}", b.ausnahme, b.lage),
                            begruendung: b.begruendung.trim().into(),
                            beleg: b.beleg.trim().into(),
                        },
                        flurstuecke,
                        entscheidung,
                    };
                    if self.auflage(Vorgang::Ausnahme(a)) {
                        let b = &mut self.bau;
                        for t in [&mut b.zugelassen, &mut b.begruendung, &mut b.beleg, &mut b.durch, &mut b.datum] {
                            t.clear();
                        }
                        b.entscheid = None;
                        b.ausnahme_unten = false;
                    }
                }
                Err(e) => self.fehler = e,
            }
        }
        ui.separator();
    }

    fn freigabe_eingeben(&mut self, ui: &mut Ui) {
        let Some((sperren, frei, verfallen)) = self.ergebnis().map(|e| (e.sperren.clone(), e.freigabe.clone(), e.verfallen.clone())) else { return };
        ui.label(bold(format!("Freigabe · {}", self.bau.lage), 14.));
        if let Some(t) = frei {
            ui.label(txt(t).color(GUT));
            return;
        }
        if let Some(t) = verfallen {
            ui.label(txt(t).color(RED));
        }
        if !sperren.is_empty() {
            ui.label(txt("Nicht freigabefähig:").color(WARNUNG));
            for s in sperren.iter().take(12) {
                ui.label(txt(s));
            }
            if sperren.len() > 12 {
                ui.label(txt(format!("… {} weitere Gründe", sperren.len() - 12)));
            }
            return;
        }
        let gespeichert = !self.offen_geaendert();
        let b = &mut self.bau;
        feldzeile(ui, "Name", &mut b.person, "Verantwortliche Person");
        feldzeile(ui, "Rolle", &mut b.rolle, "Fachliche Rolle");
        if ui
            .add_enabled(gespeichert && !b.person.trim().is_empty() && !b.rolle.trim().is_empty(), Button::new("Hauslage freigeben"))
            .on_disabled_hover_text("Zuerst die Änderungen übernehmen, dann Name und Rolle eingeben.")
            .clicked()
        {
            b.freigeben = Some([b.lage.clone(), b.person.clone(), b.rolle.clone()]);
        }
    }

    /// Auflagen, Hauslage und Abstandsflächen im Lageplan.
    pub(super) fn auflagen_zeichnen(&self, painter: &Painter, g: &Grundstueck, bild: &impl Fn(XY) -> Pos2) {
        let Some(lage) = g.lage else { return };
        let e = self.ergebnis();
        let befund = |n: &str| e.and_then(|e| e.pruefung.as_ref().ok()).and_then(|p| p.finden(n));
        if let Some(p) = e.and_then(|e| e.pruefung.as_ref().ok()) {
            for w in &p.waende {
                // Vor einem Giebel ist die Fläche nicht konvex.
                for s in w.streifen() {
                    painter.add(Shape::convex_polygon(s.map(bild).to_vec(), TEAL.gamma_multiply(0.10), Stroke::NONE));
                }
                painter.add(Shape::closed_line(w.feld().into_iter().map(bild).collect(), Stroke::new(1_f32, TEAL.gamma_multiply(0.6))));
            }
            for e in &p.ecken {
                painter.add(Shape::convex_polygon(e.feld().into_iter().map(bild).collect(), TEAL.gamma_multiply(0.10), Stroke::new(1_f32, TEAL.gamma_multiply(0.6))));
            }
        }
        for a in g.auflagen.liste.iter().filter(|a| a.verlauf.len() >= 2) {
            let farbe = befund(&a.name).map_or(SUB, |b| if b.urteil == Urteil::Eingehalten { GUT } else { b.urteil.farbe() });
            let mut pts: Vec<Pos2> = a.verlauf.iter().map(|&p| bild(p)).collect();
            if a.geschlossen {
                pts.push(pts[0]);
            }
            painter.extend(Shape::dashed_line(&pts, Stroke::new(2_f32, farbe), 12., 4.));
            painter.text(pts[pts.len() - 1] + vec2(4., -4.), Align2::LEFT_BOTTOM, &a.name, sem(10.5), farbe);
        }
        if let Some(e) = e {
            let ring = |r: &[Pt]| r.iter().chain(r.first()).map(|&p| bild(lage.gitter(p))).collect::<Vec<_>>();
            for d in &e.haus.dach {
                painter.extend(Shape::dashed_line(&ring(&d.ring), Stroke::new(1_f32, SUB), 5., 4.));
            }
            for v in &e.haus.vorbauten {
                let pts = ring(&v.ring);
                painter.text(pts[0] + vec2(4., -4.), Align2::LEFT_BOTTOM, &v.name, sem(10.5), SUB);
                painter.extend(Shape::dashed_line(&pts, Stroke::new(1.4_f32, SUB), 3., 3.));
            }
            let ausserhalb = e.pruefung.as_ref().is_ok_and(|p| !p.ueberbau.is_empty() || p.befunde.iter().any(|b| b.unten && b.urteil.rang() == 2));
            for u in &e.haus.untergeschosse {
                let farbe = if ausserhalb { RED } else { NAVY };
                let pts = ring(&u.ring);
                painter.text(pts[0] + vec2(4., -4.), Align2::LEFT_BOTTOM, &u.name, sem(10.5), farbe);
                painter.extend(Shape::dashed_line(&pts, Stroke::new(1.8_f32, farbe), 7., 4.));
            }
            for k in &e.haus.koerper {
                let pts = k.ring.iter().map(|&p| bild(lage.gitter(p))).collect();
                painter.add(Shape::closed_line(pts, Stroke::new(2.4_f32, NAVY)));
            }
            if let Ok(s) = &e.schnitt {
                let bei = |x: f64| bild([s.ort[0] + s.richtung[0] * x, s.ort[1] + s.richtung[1] * x]);
                painter.extend(Shape::dashed_line(&[bei(-15.), bei(15.)], Stroke::new(1.2_f32, INK), 10., 3.));
                painter.text(bei(15.), Align2::CENTER_CENTER, "Schnitt", sem(10.), INK);
            }
        }
    }

    /// Schnitt durch die engste Stelle. Höhen und Längen im selben Maßstab.
    pub(super) fn schnitt_zeichnen(&self, ui: &mut Ui, h: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 6, PAPER);
        painter.rect_stroke(r, 6, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        let s = match self.ergebnis().map(|e| &e.schnitt) {
            Some(Ok(s)) => s,
            Some(Err(t)) => {
                painter.text(r.center(), Align2::CENTER_CENTER, t, sem(13.), SUB);
                return;
            }
            None => {
                painter.text(r.center(), Align2::CENTER_CENTER, "Zuerst eine Hauslage wählen.", sem(13.), SUB);
                return;
            }
        };
        let (links, rechts) = (
            s.haus.iter().chain(&s.unten).map(|t| t.von).fold(-10., f64::min) - 3.,
            s.nachbarn.iter().map(|n| n.bis).chain(s.abstandsflaeche.map(|a| a[1])).chain(s.unten.iter().map(|t| t.bis)).chain([s.hauskante()]).fold(8., f64::max) + 3.,
        );
        let boden: Vec<f64> = s.gelaende.iter().flatten().filter(|p| (links..=rechts).contains(&p[0])).map(|p| p[1]).chain(s.haus.iter().chain(&s.unten).map(|t| t.unten)).collect();
        let unten = boden.into_iter().fold(f64::INFINITY, f64::min) - 2.;
        let oben = s.haus.iter().chain(&s.unten).map(|t| t.oben).chain(s.dach.iter().flatten().map(|p| p[1])).chain(s.nachbarn.iter().filter_map(|n| n.hoehen.oben)).fold(f64::NEG_INFINITY, f64::max) + 2.;
        let m = ((r.width() - 40.) as f64 / (rechts - links)).min((r.height() - 60.) as f64 / (oben - unten));
        let x0 = r.center().x as f64 - (links + rechts) * 0.5 * m;
        let y0 = r.center().y as f64 + (unten + oben) * 0.5 * m;
        let bei = |x: f64, z: f64| pos2((x0 + x * m) as f32, (y0 - z * m) as f32);
        let lauf = crate::text::bildschirm::beginnen(&painter); // PLN-07
        // Abstandsfläche und geforderter Abstand liegen unter dem Haus.
        let grund = |x: f64| s.gelaende_bei(x).unwrap_or(unten + 2.);
        if let Some([a, b]) = s.abstandsflaeche {
            let zu_weit = b > 1e-6;
            let farbe = if zu_weit { RED } else { TEAL };
            painter.rect_filled(Rect::from_two_pos(bei(a, unten), bei(b, unten + 1.)), 0, farbe.gamma_multiply(0.25));
            painter.text(bei((a + b) * 0.5, unten + 1.), Align2::CENTER_BOTTOM, format!("Abstandsfläche {} m", de(b - a, 2)), sem(10.5), farbe);
        }
        for z in &s.gelaende {
            let pts: Vec<Pos2> = z.iter().filter(|p| (links..=rechts).contains(&p[0])).map(|p| bei(p[0], p[1])).collect();
            painter.add(Shape::line(pts, Stroke::new(2_f32, Color32::from_rgb(126, 84, 60))));
        }
        for t in &s.unten {
            let farbe = if t.bis > 0.01 { RED } else { NAVY };
            painter.rect(Rect::from_two_pos(bei(t.von, t.unten), bei(t.bis, t.oben)), 0, farbe.gamma_multiply(0.12), Stroke::new(1.6_f32, farbe), StrokeKind::Middle);
        }
        for d in &s.dach {
            painter.line_segment(d.map(|p| bei(p[0], p[1])), Stroke::new(2.4_f32, NAVY));
        }
        for t in &s.haus {
            painter.rect(Rect::from_two_pos(bei(t.von, t.unten), bei(t.bis, t.oben)), 0, SOFT, Stroke::new(2_f32, NAVY), StrokeKind::Middle);
        }
        for n in &s.nachbarn {
            // Fehlende Höhen bleiben offen und bekommen keinen Umriss.
            let fuss = n.hoehen.gelaende.unwrap_or_else(|| grund(n.von));
            let farbe = super::umgebung::farbe(crate::grundstueck::umgebung::Ebenenart::Nachbar);
            match n.hoehen.traufe.or(n.hoehen.oben) {
                Some(z) => {
                    painter.rect_stroke(Rect::from_two_pos(bei(n.von, fuss), bei(n.bis, z)), 0, Stroke::new(1.6_f32, farbe), StrokeKind::Middle);
                    if let Some(o) = n.hoehen.oben {
                        painter.line_segment([bei(n.von, o), bei(n.bis, o)], Stroke::new(1.2_f32, farbe));
                    }
                    painter.text(bei((n.von + n.bis) * 0.5, (fuss + z) * 0.5), Align2::CENTER_CENTER, format!("{}\noben {} m\n{}", n.name, n.hoehen.oben.map_or("offen".into(), |o| de(o, 2)), n.hoehensystem), sem(10.5), farbe);
                }
                None => {
                    painter.text(bei((n.von + n.bis) * 0.5, fuss), Align2::CENTER_BOTTOM, format!("{}\nHöhe offen", n.name), sem(10.5), WARNUNG);
                }
            }
        }
        painter.line_segment([bei(0., unten), bei(0., oben)], Stroke::new(2_f32, RED));
        painter.text(bei(0., oben), Align2::CENTER_BOTTOM, s.drueben.as_ref().map_or("Grenze".into(), |k| format!("Grenze zu {k}")), sem(11.), RED);
        let kante = s.hauskante();
        if let Some(a) = s.abstand {
            painter.extend(Shape::dashed_line(&[bei(a, unten + 1.), bei(a, oben - 1.)], Stroke::new(1.6_f32, WARNUNG), 8., 4.));
            painter.text(bei(a, oben - 1.), Align2::RIGHT_BOTTOM, format!("gefordert {} m", de(-a, 2)), sem(10.5), WARNUNG);
        }
        if let Some(a) = s.abstand_unten {
            painter.extend(Shape::dashed_line(&[bei(a, unten + 0.3), bei(a, grund(a))], Stroke::new(1.6_f32, WARNUNG), 4., 3.));
            painter.text(bei(a, unten + 0.3), Align2::RIGHT_BOTTOM, format!("Keller gefordert {} m", de(-a, 2)), sem(10.5), WARNUNG);
        }
        if let Some(t) = s.unten.iter().max_by(|x, y| x.bis.total_cmp(&y.bis)).filter(|t| t.bis > 0.01) {
            painter.text(bei(t.bis, t.unten), Align2::LEFT_BOTTOM, format!(" Keller {} m über der Grenze", de(t.bis, 2)), sem(10.5), RED);
        }
        let z = grund(kante) + 1.;
        painter.line_segment([bei(kante, z), bei(0., z)], Stroke::new(1.6_f32, INK));
        painter.text(bei(kante * 0.5, z), Align2::CENTER_BOTTOM, format!("{} m", de(-kante, 2)), sem(11.), INK);
        crate::text::bildschirm::fest(&painter, || {
            painter.text(r.left_bottom() + vec2(12., -8.), Align2::LEFT_BOTTOM, "Schnitt an der engsten Stelle, Längen und Höhen im selben Maßstab", sem(10.5), SUB)
        });
        lauf.ordnen(&painter, None);
    }
}
