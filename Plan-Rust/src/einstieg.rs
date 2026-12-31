//! Einstieg, Befehlssuche und direkte Maßeingabe im Grundriss.
use crate::{
    app::{bold, find, sem, txt, Plan, Tool, AQUA, EDGE, INK, NAVY, PAPER, SOFT, SUB, TEAL, WHITE},
    kern::{Kind, Pt},
    referenzgebaeude::{Gebaeude, LISTE},
    symbol::icon,
};
use eframe::egui::*;

#[derive(Default)]
pub struct Entry {
    pub open: bool,
    pub snap_reason: String,
    commands: bool,
    /// BIM-27 · Gebäude der geöffneten Auswahl „Referenzgebäude“.
    referenzen: Option<&'static [Gebaeude]>,
    query: String,
    index: usize,
    focus: bool,
    located: Option<Located>,
}

/// Interne Zeichnungseinheit Meter. Ein Suffix gilt nur für die unmittelbar
/// davor stehende Zahl, auch bei gemischten Koordinaten wie „1m;45cm“.
pub(crate) fn length(s: &str) -> Result<f64, String> {
    let raw = s.trim().to_ascii_lowercase();
    let (num, divisor) = if let Some(v) = raw.strip_suffix("mm") {
        (v, 1000.)
    } else if let Some(v) = raw.strip_suffix("cm") {
        (v, 100.)
    } else if let Some(v) = raw.strip_suffix('m') {
        (v, 1.)
    } else {
        (raw.as_str(), 1.)
    };
    let num = num.trim_end();
    if !num
        .chars()
        .all(|c| c.is_ascii_digit() || "+-,.".contains(c))
    {
        return Err("Eine Länge in mm, cm oder m eingeben.".into());
    }
    num.replace(',', ".")
        .parse::<f64>()
        .ok()
        .map(|n| n / divisor)
        .filter(|n| n.is_finite() && n.abs() < 200001.)
        .ok_or_else(|| "Ungültiges Längenmaß. Beispiel 90 cm.".into())
}

pub(crate) fn opening_width(s: &str) -> Result<f64, String> {
    let width = length(s)?;
    if !(0.001..=1000.).contains(&width) {
        return Err("Die Öffnungsbreite muss zwischen 1 mm und 1000 m liegen.".into());
    }
    Ok(width)
}

impl Plan {
    pub fn measure_keys(&mut self, c: &Context) -> bool {
        if self.perspective
            || self.section.open
            || self.ng.open
            || self.tech.open
            || self.out.open
            || self.st.open
            || self.ifc_space
            || self.proposal.is_some()
            || self.entry.open
            || !(self.tool.needs_end()
                || matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window)))
            || c.wants_keyboard_input()
        {
            return false;
        }
        let mut used = false;
        if self.zwei_felder() {
            let (vor, zurueck) = c.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::Tab),
                    i.consume_key(Modifiers::SHIFT, Key::Tab),
                )
            });
            if vor || zurueck {
                // Tab wechselt das Maßfeld am Zeiger und nicht den Tastaturfokus.
                // UX-05: Wand und Raum haben ein drittes Feld für die Höhe.
                let n = if self.drei_felder() { 3 } else { 2 };
                let jetzt = self.feldnummer();
                self.masse.tab = true;
                self.feld_setzen(if vor { (jetzt + 1) % n } else { (jetzt + n - 1) % n });
                used = true;
            }
        } else if self.hoehe_vorab()
            && c.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Tab) | i.consume_key(Modifiers::SHIFT, Key::Tab)
            })
        {
            // UX-05: Vor dem ersten Punkt schaltet Tab das Höhenfeld ein und aus.
            self.masse.tab = true;
            let an = self.feldnummer() != 2;
            self.feld_setzen(if an { 2 } else { 0 });
            used = true;
        }
        let zweites = self.masse.feld && self.zwei_felder();
        let drittes = self.feldnummer() == 2;
        let hoehe_vorher = self.masse.hoehe.clone();
        let mut nur_hoehe = false;
        c.input(|i| {
            for ev in &i.events {
                let raw = match ev {
                    Event::Text(s) if !i.modifiers.command => s.as_str(),
                    Event::Paste(s) => s.trim(),
                    _ => continue,
                };
                // Ein einzelnes M ohne vorausgehende Zahl bleibt der
                // Werkzeugwechsel zur Bemaßung.
                let feld = if drittes {
                    &mut self.masse.hoehe
                } else if zweites {
                    &mut self.masse.zweite
                } else {
                    &mut self.dist
                };
                if raw.is_empty()
                    || (feld.is_empty()
                        && !raw
                            .chars()
                            .any(|c| c.is_ascii_digit() || "=+-.,;".contains(c)))
                {
                    continue;
                }
                let erlaubt = if drittes {
                    "0123456789.,cCmM"
                } else if zweites {
                    "0123456789.,-+° cCmM"
                } else {
                    "0123456789.,-;+<=° cCmM"
                };
                if raw.chars().all(|ch| erlaubt.contains(ch)) {
                    if feld.len() + raw.len() <= 64 {
                        feld.push_str(raw);
                    } else {
                        self.note("Die Maßangabe ist zu lang.", true);
                    }
                    used = true;
                }
            }
            if !i.modifiers.command
                && i.key_pressed(Key::Backspace)
                && (self.eingabe_aktiv() || !self.masse.hoehe.is_empty())
            {
                if drittes {
                    if self.masse.hoehe.pop().is_none() {
                        self.feld_setzen(1);
                    }
                } else {
                    let feld = if zweites {
                        &mut self.masse.zweite
                    } else {
                        &mut self.dist
                    };
                    if feld.pop().is_none() {
                        self.masse.feld = !zweites;
                    }
                }
                used = true;
            }
            if !i.modifiers.command && i.key_pressed(Key::Enter) {
                if self.dist.is_empty() && self.masse.zweite.is_empty() && !self.masse.hoehe.is_empty() {
                    // UX-05: Nur die Höhe getippt. Sie gilt, der Zug läuft weiter.
                    nur_hoehe = true;
                } else if !self.eingabe_aktiv() {
                    self.stop()
                } else {
                    if !self.masse.hoehe.trim().is_empty() {
                        if let Err(e) = self.hoehe_aus_feld() {
                            self.note(e, true);
                            used = true;
                            return;
                        }
                    }
                    self.precise()
                }
                used = true;
            }
        });
        // UX-05: Die getippte Höhe gilt sofort für Vorschau und nächste Wand.
        if nur_hoehe {
            match self.hoehe_aus_feld() {
                Ok(()) => {
                    self.masse.hoehe.clear();
                    self.feld_setzen(0);
                    self.note(format!("Wandhöhe {} m.", self.height.to_string().replace('.', ",")), false);
                }
                Err(e) => self.note(e, true),
            }
        } else if self.masse.hoehe != hoehe_vorher && !self.masse.hoehe.trim().is_empty() {
            let _ = self.hoehe_aus_feld();
        }
        used
    }

    pub fn open_entry(&mut self) {
        self.entry = Entry {
            open: true,
            ..Default::default()
        };
    }
    /// BIM-27 · Auswahl der Referenzgebäude, ein Unterbereich des Einstiegs.
    pub(crate) fn open_referenzgebaeude(&mut self) {
        self.entry = Entry {
            open: true,
            referenzen: Some(LISTE),
            ..Default::default()
        };
    }
    pub fn open_commands(&mut self) {
        self.entry = Entry {
            open: true,
            commands: true,
            focus: true,
            ..Default::default()
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Start,
    Search,
    Empty,
    Recent,
    Example,
    Campus,
    Residence,
    /// BIM-27 · Öffnet die Auswahl der Referenzgebäude.
    Referenzgebaeude,
    /// BIM-20 · Nummer in `referenzgebaeude::LISTE`.
    Reference(usize),
    Hill,
    TerrainTools,
    Recovery,
    Open,
    Save,
    Undo,
    Redo,
    Draw(Tool),
    Plan,
    Model,
    Fit,
    Section,
    Stairs,
    Detail,
    Tech,
    Output,
    /// IFC-13 · Fachformate mit benanntem Umfang.
    Ausgeben,
    Snap,
    Ortho,
    Join,
    Rooms,
    /// BAA-01 · Bewegungsflächen anlegen und prüfen.
    Bewegungsflaechen,
    Types,
    Assemblies,
    Constraints,
    Field,
    Voice,
    Account,
    Analysis,
    Bauphysik,
    Office,
    /// EUR-03 · Regelprofile und eingefrorene Regelstände.
    Regeln,
    Costs,
    /// KOS-01 · Südtiroler Richtpreisverzeichnis.
    Richtpreise,
    Impact,
    /// KI-09 · Offene Lücken im Bestand nach Dringlichkeit.
    Bestandsluecken,
    Checks,
    Site,
    Grading,
    Structure,
    Journal,
    Fachmodelle, // KOD-02
    ShiftOpenings,
    Survey,
    Sources,
    Bridges,
    Sheets,
    Network,
    Verteilung,
    Luftmengen, // LUE-03
    Luftkanaele, // LUE-04
    Trinkwassernetz, // SAN-01
    Schmutzwasser, // SAN-04
    Strangschema, // SAN-06
    Tragwerkslauf, // STR-10
    Stabmodell, // STR-02, STR-05
    Kennzahlen, // LIVE-01
    Entscheidungen, // LIVE-04
    Tragwerk,        // STR-12
    TragwerkZeigen,  // STR-12
    Entwaesserung, // REG-01
    Dachrand, // BIM-13
    Gruendach, // BIM-23
    Flachdach, // BIM-25
    Solaranlage, // BIM-22
    Dacheinbauten, // BIM-24
    Vorbauten, // BIM-38
    Dachsicherheit, // BIM-26
    Erschliessung, // BIM-16
    Raumtypen, // BIM-35
    Haeuser, // BIM-40
    Hallenbau, // BIM-42
    Balkone, // BIM-32
    Aussenleitungen, // LAND-10
    Staende, // KOD-04
    Kollisionen, // KOD-05
    Offenliste, // KI-16
    Papierplan, // ENT-04
    Textentwurf, // KI-08
    Keller, // BIM-37
    Schornstein, // BIM-37
    Fussbodenheizung, // HEI-03
    Wandformen, // BIM-46
    Heizlast, // HEI-01
    ThermischeZonen, // ENE-01, KUE-01
    Waermebruecken, // ENE-02, ENE-03
    Volumes,
    Gable,
    Turns,
    Foundation,
    Render,
    RenderAI,
    Concept,
    Handskizze,
    DrawProfiles,
    FormSolid,
    Reshape,
    CutSolids,
    Blender, // CAD-12
    EditGrips,
    WindowFamilies,
    Furniture,
    WallMaterials,
    Phases,
    /// BRA-01 · Brandabschnitte zuordnen und Grenzen prüfen.
    FireSections,
    /// BIM-34 · Wohnungen und Nutzungseinheiten mit laufenden Flächen.
    Units,
    /// PLN-08 · Räume, Türen, Fenster und Bauteile als Listen.
    Schedules,
    /// PLN-09 · Leistungsverzeichnis nach Gewerken.
    Leistungen,
    /// PLN-10 · Kostenstände vergleichen, Budget und Kurse.
    Fortschreibung,
    /// PLN-12, KOD-07
    Uebergabe,
    References,
    /// IFC-11 · BCF-Pakete öffnen, bearbeiten und speichern.
    Bcf,
    Offset,
    Series,
    Workshop,
    Focus(usize, u32),
    /// UX-06 · Agentenpanel öffnen.
    Agent,
    /// UX-06 · Den Suchtext als Auftrag an den Agenten geben.
    AgentAuftrag,
    /// UX-06 · Werkzeug der Palette ohne eigenes `Tool`.
    Palette(crate::rahmen::Werkzeug),
    /// UX-05 · Geschoss über dem obersten anlegen.
    GeschossDarueber,
    /// UX-05 · Ins Geschoss darüber bzw. darunter wechseln.
    GeschossHoch,
    GeschossRunter,
}

struct Cmd<'a> {
    action: Action,
    title: &'a str,
    key: &'static str,
    icon: &'static str,
    hint: &'a str,
}
macro_rules! cmd {
    ($a:expr,$title:literal,$key:literal,$icon:literal,$hint:literal) => {
        Cmd {
            action: $a,
            title: $title,
            key: $key,
            icon: $icon,
            hint: $hint,
        }
    };
}
const ACTIONS: &[Cmd<'static>] = &[
    cmd!(
        Action::Draw(Tool::Draw(Kind::Wall)),
        "Wand zeichnen",
        "W",
        "wall",
        "Punkt setzen, Richtung zeigen und Länge tippen"
    ),
    cmd!(
        Action::Draw(Tool::Box),
        "Raum zeichnen",
        "R",
        "rect",
        "Rechteck aus vier Wänden, z. B. 4 m;350 cm"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Door)),
        "Tür einsetzen",
        "T",
        "door",
        "Breite eingeben, dann auf eine Wand klicken"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Window)),
        "Fenster einsetzen",
        "F",
        "window",
        "Öffnung auf der Wandachse platzieren"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Dim)),
        "Abstand bemaßen",
        "M",
        "dim",
        "Maß zwischen zwei Punkten eintragen"
    ),
    cmd!(
        Action::Draw(Tool::Select),
        "Auswahl",
        "V",
        "select",
        "Bauteile markieren oder verschieben"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Line)),
        "Linie zeichnen",
        "L",
        "line",
        "Strecke oder Linienzug im Grundriss"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Circle)),
        "Kreis zeichnen",
        "K",
        "circle",
        "Mittelpunkt und Radius festlegen"
    ),
    cmd!(
        Action::Agent,
        "Agent fragen",
        "Strg+J",
        "ai",
        "Auftrag beschreiben, Vorschlag im Plan prüfen, annehmen oder ablehnen"
    ),
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Decke),
        "Decke zeichnen",
        "N",
        "rect",
        "Geschossdecke über Kontur, Rechteck oder Raum"
    ),
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Dach),
        "Dach zeichnen",
        "U",
        "rect",
        "Flach-, Pult-, Sattel- oder Walmdach über einer Kontur"
    ),
    // BIM-11
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Luftraum),
        "Luftraum oder Teilgeschoss zeichnen",
        "Q",
        "rect",
        "Luftraum, Rücksprung oder Halbebene (Split-Level) im Grundriss"
    ),
    // BIM-33
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Achsen),
        "Achsraster zeichnen",
        "I",
        "rect",
        "Gebäudeachsen 1, 2, 3 und A, B, C, Zwischenachsen und Teilraster, Bauteile an Achsen binden"
    ),
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Stuetze),
        "Stütze oder Träger setzen",
        "C",
        "rect",
        "Einzelne Stütze, Stützenraster oder Träger im Grundriss"
    ),
    cmd!(
        Action::Palette(crate::rahmen::Werkzeug::Text),
        "Text schreiben",
        "X",
        "line",
        "Text, Hinweis oder Bauteilbeschriftung im Plan"
    ),
    cmd!(
        Action::Assemblies,
        "Bauteilbibliothek",
        "",
        "window",
        "Bauphysik für Wände, Geschossdecken, Dächer, Böden, Fenster und Türen zuordnen"
    ),
    cmd!(
        Action::Types,
        "Bauteiltypen",
        "",
        "window",
        "Wände, Türen und Fenster mit lokalen Ausnahmen bearbeiten"
    ),
    cmd!(
        Action::Rooms,
        "Raumbuch",
        "",
        "rect",
        "Nummer, Nutzung und Bodenbelag zuordnen"
    ),
    // BAA-01
    cmd!(
        Action::Bewegungsflaechen,
        "Bewegungsflächen",
        "",
        "rect",
        "Bewegungsflächen mit eigenem Maß an Tür, Möbel oder frei im Raum prüfen"
    ),
    cmd!(
        Action::Constraints,
        "Maßbindungen",
        "",
        "dim",
        "Abstände, Parallelität und rechte Winkel festlegen"
    ),
    cmd!(
        Action::Join,
        "Verbinden",
        "Z",
        "wall",
        "Wände und Linien trimmen oder verlängern"
    ),
    cmd!(
        Action::Field,
        "Baustelle",
        "",
        "rect",
        "Planstand übergeben und Rückmeldungen zuordnen"
    ),
    cmd!(
        Action::Account,
        "KI und Konto",
        "",
        "ai",
        "Einstellungen, ChatGPT, Modelle und lokale KI"
    ),
    cmd!(
        Action::Voice,
        "Sprachbefehle",
        "",
        "rect",
        "Zeichnen, Auswahl und Ausgabe diktieren"
    ),
    cmd!(
        Action::Analysis,
        "Gebäudeanalyse",
        "",
        "rect",
        "Hülle, Wärme, Sonnenstand und Strömung prüfen"
    ),
    cmd!(
        Action::Bauphysik,
        "Bauphysik",
        "",
        "rect",
        "Wärme, Feuchte, Licht, Schall und Raumklima am Modell berechnen und Varianten vergleichen"
    ),
    cmd!(
        Action::Office,
        "Bürovorlagen",
        "",
        "rect",
        "Projektziele und Vorlagen für Südtirol prüfen"
    ),
    cmd!(
        Action::Regeln,
        "Regelprofile",
        "",
        "rect",
        "Regelwerke mit Quelle, Lizenz und Gültigkeit wählen und als Regelstand einfrieren"
    ),
    cmd!(
        Action::Checks,
        "Maßkontrolle",
        "",
        "dim",
        "Kontrollmaße an Gebäude, Anschlussdetail und Fertigung prüfen und Nachmessungen verorten"
    ),
    cmd!(
        Action::Impact,
        "Änderungsfolgen",
        "",
        "rect",
        "Wand, Öffnungen, Mengen, Kosten und betroffene Pläne vergleichen"
    ),
    cmd!(
        Action::Bestandsluecken,
        "Bestandslücken",
        "",
        "dim",
        "Ungeklärte Maße und Bauteile im Bestand nach Dringlichkeit prüfen und im Plan zeigen"
    ),
    cmd!(
        Action::Costs,
        "Baukosten",
        "",
        "rect",
        "Mengen und Kosten des ganzen Gebäudes, Preise zuordnen und Kostentreiber finden"
    ),
    cmd!(
        Action::Richtpreise,
        "Richtpreise",
        "",
        "rect",
        "Südtiroler Richtpreisverzeichnis durchsuchen und für das Projekt festlegen"
    ),
    cmd!(
        Action::Bridges,
        "Übergänge im Aufmaß",
        "",
        "dim",
        "Aufnahmen über Passpunkte verbinden, Lage und Kontrollpunkte prüfen"
    ),
    cmd!(
        Action::Sources,
        "Quellen am Bauteil",
        "",
        "dim",
        "Messwert, Annahme oder KI-Vorschlag pro Eigenschaft nachvollziehen"
    ),
    cmd!(
        Action::Survey,
        "Aufmaß",
        "",
        "dim",
        "Messungen, Kontrollmaße, Unsicherheit und Belege"
    ),
    cmd!(
        Action::ShiftOpenings,
        "Öffnungen versetzen",
        "",
        "window",
        "Fenster und Türen in mehreren Geschossen gemeinsam verschieben"
    ),
    cmd!(
        Action::Journal,
        "Änderungsverlauf",
        "",
        "cube",
        "Schritte dieser Sitzung, geänderte Felder, Rückgängig und Wiederholen"
    ),
    cmd!(
        Action::Fachmodelle,
        "Fachmodelle",
        "",
        "cube",
        "Schreibrecht und Veröffentlichung für Architektur, Tragwerk, Elektro, Gebäudetechnik"
    ),
    cmd!(
        Action::Structure,
        "Projektstruktur",
        "",
        "cube",
        "Grundstücke, Gebäude, Gebäudeteile und Zonen verknüpfen"
    ),
    cmd!(
        Action::Site,
        "Gelände und Varianten",
        "",
        "rect",
        "Geländepunkte, Bruchlinien, Freiform und Baukörper vergleichen"
    ),
    cmd!(
        Action::Grading,
        "Abtrag und Auftrag",
        "",
        "rect",
        "Bestand und Gelände überlagern, Höhenlinien sehen und Erdmengen ausgleichen"
    ),
    cmd!(
        Action::Sheets,
        "Planbuch",
        "",
        "rect",
        "Ansichten, Ausschnitte und Details auf Plänen platzieren"
    ),
    cmd!(
        Action::Network,
        "Leitungsnetze",
        "",
        "rect",
        "Elektro, Lüftung, Heizung, Kühlung und Sanitär in 3D bearbeiten"
    ),
    cmd!(
        Action::Verteilung,
        "Elektroverteilung",
        "",
        "light",
        "Verbraucher, Stromkreise, Phasen und Leistungssummen"
    ),
    cmd!(
        Action::Luftmengen,
        "Luftmengen",
        "",
        "rect",
        "Zu-, Ab- und Überströmung je Raum und Geschoss bilanzieren"
    ),
    // HEI-01
    cmd!(
        Action::Heizlast,
        "Heizlast",
        "",
        "rect",
        "Wärmeströme je Raum durch Hülle und Luftwechsel bilanzieren"
    ),
    // ENE-01, KUE-01
    cmd!(
        Action::ThermischeZonen,
        "Thermische Zonen",
        "",
        "rect",
        "Räume zu beheizten, gekühlten und unbeheizten Zonen zusammenfassen und ihre Grenzflächen prüfen"
    ),
    // ENE-02, ENE-03
    cmd!(
        Action::Waermebruecken,
        "Hüllflächen und Wärmebrücken",
        "",
        "rect",
        "Hüllflächen mit Richtung und U-Wert, Anschlüsse mit Länge und Kennwert der beheizten Räume prüfen"
    ),
    cmd!(
        Action::Luftkanaele,
        "Kanäle und Formteile",
        "",
        "rect",
        "Lüftung: freier Querschnitt, Einzelwiderstände, Geschwindigkeit und Druckverlust je Strang"
    ),
    cmd!(
        Action::Tragwerk,
        "Tragwerk",
        "",
        "rect",
        "Tragwerksplanung mit Lasten, FEM, Nachweisen, Bewehrung, Holzbau, Stahlbau und Geotechnik"
    ),
    cmd!(
        Action::TragwerkZeigen,
        "Im Tragwerk zeigen",
        "",
        "select",
        "Gewähltes Bauteil im Tragwerk öffnen"
    ),
    cmd!(
        Action::Kennzahlen,
        "Kennzahlen ein- oder ausblenden",
        "",
        "dim",
        "Baukosten, Tragwerk, Energie und Raumluft beim Zeichnen mitrechnen"
    ),
    cmd!(
        Action::Entscheidungen,
        "Entscheidungen und Varianten vergleichen",
        "",
        "dim",
        "Wirkung auf Kosten, Statik, Energie und Raumluft ansehen"
    ),
    cmd!(
        Action::Tragwerkslauf,
        "Tragwerk · Probelauf",
        "",
        "rect",
        "Gebäude mit dem Rechenkern aus KIONOV.struct rechnen und Werte am Bauteil zeigen"
    ),
    cmd!(
        Action::Stabmodell,
        "Stabmodell aus Stützen und Trägern",
        "",
        "rect",
        "Schnittgrößen, Durchbiegung und Auflagerkräfte ansehen, Anschlüsse und Lager angeben"
    ),
    cmd!(
        Action::Trinkwassernetz,
        "Trinkwassernetz",
        "",
        "rect",
        "Druckverlust je Strecke, Fließweg und ungünstigste Entnahmestelle"
    ),
    cmd!(
        Action::Schmutzwasser,
        "Schmutzwasser",
        "",
        "rect",
        "Abfluss, Füllungsgrad, Falleitungen und Anschlussrichtung je Strecke"
    ),
    // SAN-06
    cmd!(
        Action::Strangschema,
        "Strangschema",
        "",
        "rect",
        "Stränge, Geschosse, Entnahmestellen und Nennweiten aus dem Leitungsnetz"
    ),
    cmd!(
        Action::Entwaesserung,
        "Dachentwässerung",
        "",
        "rect",
        "Rinnen, Abläufe, Fallrohre, Regenspende und Summen je Fallrohr"
    ),
    cmd!(
        Action::Dachrand,
        "Traufe und Attika",
        "",
        "rect",
        "Rinne, Fallrohr und Attikaabdeckung mit Maßen, Gefälle und Mengen"
    ),
    cmd!(
        Action::Gruendach,
        "Gründach",
        "",
        "rect",
        "Dachfläche begrünen, Kiesstreifen, Schichten, Eigenlast und Höhe gegen die Attika"
    ),
    cmd!(
        Action::Flachdach,
        "Flachdachgefälle",
        "",
        "rect",
        "Gefälledämmung zu den Abläufen, Notabläufe und Notüberläufe, Anstau und Anschlusshöhe"
    ),
    cmd!(
        Action::Solaranlage,
        "Solaranlage",
        "",
        "rect",
        "Photovoltaik und Solarthermie: Modulfelder, Abstände, Leistung und Eigenlast"
    ),
    // BIM-24
    cmd!(
        Action::Dacheinbauten,
        "Dachfenster und Einbauten",
        "",
        "rect",
        "Dachfenster, Lichtkuppel, Dachausstieg, Lüfter und Kamin im Dach mit Öffnung, Abständen und Angaben"
    ),
    // BIM-38
    cmd!(
        Action::Vorbauten,
        "Vordächer und Wintergärten",
        "",
        "rect",
        "Vordach oder Wintergarten an einer Wand mit Glasdach, Sprossen, Gefälle, Entwässerung und Raum"
    ),
    cmd!(
        Action::Dachsicherheit,
        "Dachsicherheit",
        "",
        "rect",
        "Absturzsicherung und Schneefang: Anschlagpunkte, Seilsystem, Geländer und Wartungswege"
    ),
    // BIM-32
    cmd!(
        Action::Balkone,
        "Balkone, Loggien und Terrassen",
        "",
        "rect",
        "Platte mit Gefälle, Abdichtung, Belag, Geländer, Entwässerung und Angaben für das Tragwerk"
    ),
    // BIM-16
    cmd!(
        Action::Erschliessung,
        "Erschließung",
        "",
        "rect",
        "Rampen, Schächte und Aufzüge mit Deckenöffnungen, erreichbare Ebenen vom Keller bis zum Dach"
    ),
    // BIM-35
    cmd!(
        Action::Raumtypen,
        "Raum- und Geschosstypen",
        "",
        "rect",
        "Hotelzimmer, Bad, Wohnung oder Regelgeschoss als Typ mehrfach einsetzen, auch gespiegelt und gedreht"
    ),
    // BIM-40
    cmd!(
        Action::Haeuser,
        "Häuser und Gebäudefugen",
        "",
        "rect",
        "Mehrere Häuser im Projekt: Reihenhaus, Doppelhaus, Lage, Drehung, Höhe und Haustrennwände"
    ),
    // BIM-42
    cmd!(
        Action::Hallenbau,
        "Hallen und Tiefgaragen",
        "",
        "rect",
        "Hallenrahmen, Sandwichpaneele, Trapezblech, Fertigteile, Stückliste, Stellplätze, Fahrgassen und lichte Höhe"
    ),
    // LAND-10
    cmd!(
        Action::Aussenleitungen,
        "Leitungen & Hausanschlüsse",
        "",
        "rect",
        "Bestandsleitungen, Hausanschlüsse, Schächte und Ortung mit Überdeckung, Baugrube und Stützmauer"
    ),
    // BIM-37
    cmd!(
        Action::Keller,
        "Kellerabdichtung",
        "",
        "rect",
        "Bauwerksabdichtung, Drainage, Lichtschächte und Durchdringungen am Keller"
    ),
    // BIM-37
    cmd!(
        Action::Schornstein,
        "Schornstein und Feuerstätte",
        "",
        "rect",
        "Zug von der Feuerstätte bis über Dach mit Öffnungen in Decken und Dach"
    ),
    // HEI-03
    cmd!(
        Action::Fussbodenheizung,
        "Fußbodenheizung",
        "",
        "rect",
        "Räume belegen, Kreise zum Verteiler führen und die Heizlast vergleichen"
    ),
    // BIM-46
    cmd!(
        Action::Wandformen,
        "Wandformen",
        "",
        "rect",
        "Gebogene und geneigte Wände, andere Dicke oder Höhe am Ende, Dachanschluss und schräge Laibungen"
    ),
    cmd!(
        Action::DrawProfiles,
        "Profile zeichnen",
        "",
        "plan",
        "Linie, Polylinie, Kreisbogen, Spline, Kreis und Öffnungen konstruieren"
    ),
    cmd!(
        Action::WallMaterials,
        "Baustoffe",
        "",
        "rect",
        "Wandtypen, Materialkennwerte, Mengen und Büroordner"
    ),
    cmd!(
        Action::Furniture,
        "Möbel und Materialien",
        "",
        "rect",
        "Grundriss automatisch einrichten, Möbel zeichnen, Bauteile und Baustoffe suchen"
    ),
    cmd!(
        Action::WindowFamilies,
        "Fensterfamilien",
        "",
        "rect",
        "Fenster mit zwei Flügeln, Rahmen und Teilung im Büro und im Projekt verwalten"
    ),
    cmd!(
        Action::EditGrips,
        "Am Bauteil ändern",
        "",
        "rect",
        "Griffe für Fenster und Türen in 3D, Ansicht, Schnitt und Grundriss"
    ),
    cmd!(
        Action::CutSolids,
        "Körper verschneiden",
        "",
        "rect",
        "Schacht, Durchbruch, Abziehen, Vereinigen und Schnittmenge"
    ),
    cmd!(
        Action::Blender,
        "Blender-Austausch",
        "",
        "cube",
        "Freiformteile als OBJ abgeben, Rückgabe prüfen und als Variante übernehmen"
    ),
    cmd!(
        Action::Reshape,
        "Umformen",
        "",
        "plan",
        "Auswahl drehen, spiegeln, strecken, teilen, verlängern oder kürzen"
    ),
    cmd!(
        Action::FormSolid,
        "Körper aus Profil",
        "",
        "rect",
        "Extrusion, Drehkörper, Profilführung und präzise Schnitte"
    ),
    cmd!(
        Action::Render,
        "Rendern",
        "",
        "cube",
        "Perspektive, Sonne, Materialien, PNG und Blender"
    ),
    cmd!(
        Action::Concept,
        "Gebäude entwerfen",
        "",
        "cube",
        "Skizze, Grundstück, Kataster, Grundrissfoto oder Text mit dem KI-Agenten"
    ),
    cmd!(
        Action::Handskizze,
        "Handskizze",
        "",
        "rect",
        "Raum oder Gebäude skizzieren, ein Foto nachzeichnen oder einen Anbau im aktuellen Projekt ergänzen"
    ),
    cmd!(
        Action::RenderAI,
        "KI-Rendering",
        "",
        "cube",
        "Alternative Oberflächen und Lichtstimmung am Modell prüfen"
    ),
    cmd!(
        Action::Foundation,
        "Gründung",
        "",
        "rect",
        "Bodenplatten, Streifenfundamente und Einzelfundamente zeichnen und abtreppen"
    ),
    cmd!(
        Action::Turns,
        "L- und U-Treppe",
        "",
        "plan",
        "Gewendelte Treppe mit Podest oder Wendelstufen"
    ),
    cmd!(
        Action::Gable,
        "Giebel schließen",
        "",
        "rect",
        "Außenwand bis zur Unterseite des Satteldachs ergänzen"
    ),
    cmd!(
        Action::Volumes,
        "Platten und Dächer",
        "",
        "rect",
        "Freie Konturen und Aussparungen zeichnen"
    ),
    cmd!(
        Action::Phases,
        "Umbauphasen",
        "",
        "rect",
        "Bestand, Rückbau und Neubau mit Mengen vergleichen"
    ),
    cmd!(
        Action::FireSections,
        "Brandabschnitte",
        "",
        "rect",
        "Räume zuordnen, Grenzflächen, Lücken und Belege prüfen"
    ),
    cmd!(
        Action::Units,
        "Nutzungseinheiten und Flächen",
        "",
        "rect",
        "Wohnungen aus Räumen bilden, Wohnfläche, Grundflächen und Rauminhalt sehen"
    ),
    cmd!(
        Action::Leistungen,
        "Leistungsverzeichnis",
        "",
        "rect",
        "Positionen nach Gewerken mit Mengen, Abzügen, Beträgen und festgehaltenen Ständen"
    ),
    cmd!(
        Action::Fortschreibung,
        "Kostenfortschreibung",
        "",
        "rect",
        "Kostenstände festhalten und vergleichen, Budget und Wechselkurse eintragen"
    ),
    cmd!(
        Action::Uebergabe,
        "Übergabepakete",
        "",
        "rect",
        "Pläne, Mengen, Kosten und Freigaben für Genehmigung, Ausführung oder Bestand ausgeben und erhaltene Pakete prüfen"
    ),
    cmd!(
        Action::Schedules,
        "Listen und Raumbuch",
        "",
        "rect",
        "Räume, Türen, Fenster und Bauteile je Bauzustand sehen und auf Planblätter legen"
    ),
    cmd!(
        Action::References,
        "IFC überlagern",
        "",
        "rect",
        "Referenzen ausrichten und vergleichen"
    ),
    cmd!(
        Action::Staende,
        "Stände vergleichen",
        "",
        "rect",
        "Zwei Projektstände oder Fachmodelle vergleichen: Geometrie, Typ und Eigenschaften"
    ),
    cmd!(
        Action::Kollisionen,
        "Kollisionen & Wartungsräume",
        "",
        "rect",
        "Überschneidungen, Mindestabstände und Wartungsbereiche der Leitungen prüfen"
    ),
    cmd!(
        Action::Offenliste,
        "Offenliste",
        "",
        "rect",
        "Was je Bauteil und Blatt bis zum Werkplan fehlt"
    ),
    cmd!(
        Action::Bcf,
        "BCF-Aufgaben",
        "",
        "rect",
        "Aufgaben, Blickpunkte und Kommentare in BCF 2.1 und 3.0"
    ),
    cmd!(
        Action::Offset,
        "Parallelversatz",
        "O",
        "copy",
        "Gewählte Wand oder Linie parallel kopieren"
    ),
    cmd!(
        Action::Series,
        "Öffnungsserie",
        "B",
        "window",
        "Gleichartige Fenster oder Türen bearbeiten"
    ),
    cmd!(
        Action::Workshop,
        "Fensterdetails",
        "J",
        "window",
        "Anschlüsse mehrerer Fenster ausarbeiten"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Light)),
        "Leuchte setzen",
        "E",
        "light",
        "Elektropunkt im Plan platzieren"
    ),
    cmd!(
        Action::Draw(Tool::Draw(Kind::Air)),
        "Luftauslass setzen",
        "A",
        "air",
        "Lüftungspunkt im Plan platzieren"
    ),
    cmd!(
        Action::Draw(Tool::Pan),
        "Ausschnitt verschieben",
        "H",
        "pan",
        "Mit der Hand über das Blatt ziehen"
    ),
    cmd!(
        Action::Fit,
        "Grundriss einpassen",
        "Pos1",
        "fit",
        "Alle Objekte im Zeichenbereich anzeigen"
    ),
    cmd!(
        Action::Plan,
        "Grundriss",
        "",
        "plan",
        "Zur 2D-Zeichnung wechseln"
    ),
    cmd!(
        Action::Model,
        "Gebäudemodell",
        "",
        "cube",
        "3D-Ansicht und Geschosse"
    ),
    cmd!(
        Action::Section,
        "Schnitt",
        "S",
        "line",
        "Gebäudeschnitt durch den Grundriss"
    ),
    cmd!(
        Action::Detail,
        "Detail",
        "D",
        "window",
        "Anschluss der Auswahl ausarbeiten"
    ),
    cmd!(
        Action::GeschossDarueber,
        "Geschoss darüber anlegen",
        "Umschalt+Bild auf",
        "plan",
        "Obergeschoss als Kopie des obersten, auch Gebäude anlegen"
    ),
    cmd!(
        Action::GeschossHoch,
        "Geschoss darüber",
        "Bild auf",
        "plan",
        "Ins nächsthöhere Geschoss wechseln"
    ),
    cmd!(
        Action::GeschossRunter,
        "Geschoss darunter",
        "Bild ab",
        "plan",
        "Ins nächsttiefere Geschoss wechseln"
    ),
    cmd!(
        Action::Stairs,
        "Treppe",
        "G",
        "plan",
        "Treppenlauf und Deckenöffnung"
    ),
    cmd!(
        Action::Tech,
        "Technik",
        "",
        "light",
        "Elektro, Stromkreise und Luftsysteme"
    ),
    cmd!(
        Action::Output,
        "Ausgabe",
        "P",
        "export",
        "Planblatt, PDF, IFC, Mengen und Listen"
    ),
    cmd!(
        Action::Ausgeben,
        "Dateien ausgeben",
        "",
        "export",
        "PDF, DXF, SVG, Excel, CSV, glTF und OBJ mit benanntem Umfang"
    ),
    // ENT-04: nach der Ausgabe, damit „PDF“ zuerst zu ihr führt
    cmd!(
        Action::Papierplan,
        "Papierplan als Bestand",
        "",
        "rect",
        "Scan, PDF oder Foto eines Grundrisses entzerren, lesen, prüfen und als Bestand übernehmen"
    ),
    // KI-08
    cmd!(
        Action::Textentwurf,
        "Entwurf aus Text",
        "",
        "cube",
        "Mehrfamilienhaus beschreiben, Annahmen prüfen, zwei Varianten vergleichen und übernehmen"
    ),
    cmd!(
        Action::Snap,
        "Fang umschalten",
        "",
        "select",
        "Endpunkte, Mittelpunkte, Schnittpunkte und Raster"
    ),
    cmd!(
        Action::Ortho,
        "Orthogonal umschalten",
        "F8",
        "rect",
        "Auf horizontale und vertikale Achsen beschränken"
    ),
    cmd!(
        Action::Undo,
        "Rückgängig",
        "Strg+Z",
        "undo",
        "Letzte Änderung zurücknehmen"
    ),
    cmd!(
        Action::Redo,
        "Wiederholen",
        "Strg+Y",
        "redo",
        "Zurückgenommene Änderung wiederherstellen"
    ),
    cmd!(
        Action::Empty,
        "Leeres Blatt",
        "Strg+N",
        "new",
        "Neue Zeichnung beginnen"
    ),
    cmd!(
        Action::Open,
        "Datei öffnen",
        "Strg+O",
        "open",
        "Lokales Projekt auswählen"
    ),
    cmd!(
        Action::Recent,
        "Letzte Datei",
        "",
        "open",
        "Zuletzt verwendete Zeichnung öffnen"
    ),
    cmd!(
        Action::Save,
        "Speichern",
        "Strg+S",
        "save",
        "Aktuellen Planstand als KPLAN sichern"
    ),
    cmd!(
        Action::Example,
        "Haus am Hof",
        "",
        "cube",
        "Beispiel mit zwei Geschossen öffnen"
    ),
    cmd!(
        Action::TerrainTools,
        "Gelände in 3D bearbeiten",
        "",
        "cube",
        "Grundstück · Höhenpunkte, Bruchkanten, Böschungen, Mauern, Baugruben und Bohrungen"
    ),
    cmd!(
        Action::Hill,
        "Wohnhaus am Hang",
        "",
        "cube",
        "Grundstück, Garage, Gelände, Terrasse und Erdarbeiten"
    ),
    cmd!(
        Action::Residence,
        "Wohnhaus mit Anbau",
        "",
        "cube",
        "Keller, Bestand, Anbau, Haustechnik und Satteldach"
    ),
    cmd!(
        Action::Referenzgebaeude,
        "Referenzgebäude",
        "",
        "cube",
        "Erfundene Beispiele mit Prüfblatt auswählen"
    ),
    cmd!(
        Action::Reference(0),
        "Referenzwohnhaus",
        "",
        "cube",
        "Beispiel mit Prüfblatt · Neubau, Bestand, Rückbau und Umbau ab dem leeren Blatt"
    ),
    cmd!(
        Action::Reference(1),
        "Referenzumbau",
        "",
        "cube",
        "Beispiel mit Prüfblatt · Umnutzung, Rückbau, Anbau und Dachausbau in vier Bauzuständen"
    ),
    cmd!(
        Action::Reference(2),
        "Referenzhotel",
        "",
        "cube",
        "Beispiel mit Prüfblatt · Hotel mit Restaurant, 42 Zimmern, zwei Treppenhäusern und Aufzug"
    ),
    cmd!(
        Action::Reference(3),
        "Referenzbüro",
        "",
        "cube",
        "Beispiel mit Prüfblatt · Bürogebäude mit Kern, zwei Treppenhäusern und Technik auf dem Dach"
    ),
    cmd!(
        Action::Reference(4),
        "Referenzmehrfamilienhaus",
        "",
        "cube",
        "Beispiel mit Prüfblatt · Neun Wohnungen, Keller, Aufzug, Balkone und Satteldach"
    ),
    cmd!(
        Action::Campus,
        "Büropark",
        "",
        "cube",
        "Großes Beispiel mit 8 Geschossen, 54.144 Objekten und Mittelgängen"
    ),
    cmd!(
        Action::Recovery,
        "Arbeitsstand wiederherstellen",
        "",
        "undo",
        "Lokale Sicherung öffnen"
    ),
    cmd!(
        Action::Start,
        "Startfenster",
        "",
        "plan",
        "Zur Projektauswahl wechseln"
    ),
];

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace("ctrl", "strg")
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .replace('+', "")
}

fn results(query: &str, recent: bool, recovery: bool) -> Vec<&'static Cmd<'static>> {
    let q = normalize(query.trim());
    let mut list = Vec::new();
    for cmd in ACTIONS {
        if (!recent && cmd.action == Action::Recent)
            || (!recovery && cmd.action == Action::Recovery)
        {
            continue;
        }
        let title = normalize(cmd.title);
        let key = normalize(cmd.key);
        let text = format!("{title} {key} {}", normalize(cmd.hint));
        if !q.split_whitespace().all(|w| text.contains(w)) {
            continue;
        }
        let score = if q.is_empty() || key == q {
            0
        } else if title.starts_with(&q) {
            1
        } else if title.contains(&q) {
            2
        } else {
            3
        };
        list.push((score, cmd));
    }
    list.sort_by_key(|r| r.0);
    list.into_iter().map(|v| v.1).collect()
}

impl Action {
    /// Diese Befehle wirken im geöffneten Bereich und verlassen ihn nicht.
    fn sofort(self) -> bool {
        matches!(
            self,
            Action::Save
                | Action::Undo
                | Action::Redo
                | Action::Snap
                | Action::Ortho
                | Action::Account
                | Action::Search
        )
    }
}
impl Entry {
    pub(crate) fn startseite(&self) -> bool {
        self.open && !self.commands
    }
}
impl Plan {
    pub(crate) fn run_entry_action(&mut self, action: Action) {
        match action {
            Action::Start => self.open_entry(),
            Action::Agent | Action::AgentAuftrag => {
                // Das Panel steht neben Grundriss und 3D. Aus einem
                // Fachbereich führt der Befehl zuerst zurück in den Plan.
                if self.tech.open || self.out.open || self.st.open || self.ng.open || self.section.open
                    || self.tragwerk.open // STR-12
                {
                    self.run_entry_action(Action::Plan);
                }
                self.agent_oeffnen()
            }
            Action::Palette(w) => self.werkzeug(w),
            Action::GeschossDarueber => {
                self.geschoss_darueber();
            }
            Action::GeschossHoch => {
                self.geschoss_wechseln(1);
            }
            Action::GeschossRunter => {
                self.geschoss_wechseln(-1);
            }
            Action::Focus(ix, id) => {
                if !self.objekt_zeigen(ix, Some(id), true) {
                    return;
                }
                let Some(i) = find(&self.doc, id) else {
                    self.note("Das gewählte Bauteil ist nicht mehr vorhanden.", true);
                    return;
                };
                let focus = (i.a + i.b) * 0.5;
                let span = i.a.dist(i.b).max(1.5) as f32;
                self.tool(Tool::Select);
                self.ng.agenda = false;
                self.workspace.plan_rect = None;
                self.center = focus;
                self.scale = (294. / span).clamp(0.0005, 170.);
                self.fit = false;
            }
            Action::Rooms => self.open_rooms(),
            Action::Bewegungsflaechen => self.bewegung_oeffnen(), // BAA-01
            Action::Types => self.open_types(),
            Action::Assemblies => self.open_parts(),
            Action::Constraints => self.open_constraints(),
            Action::Field => self.open_field(),
            Action::Voice => self.open_voice(),
            Action::Account => self.konto.show(),
            Action::Analysis => self.open_analysis(),
            Action::Bauphysik => self.open_bauphysik(),
            Action::Office => self.open_office(),
            Action::Regeln => self.open_regeln(),
            Action::Costs => self.open_costs(),
            Action::Richtpreise => self.open_richtpreise(), // KOS-01
            Action::Impact => self.open_impact(),
            Action::Bestandsluecken => self.bestandsluecken_oeffnen(None),
            Action::Checks => self.open_checks(None),
            Action::Site => self.open_site(),
            Action::Grading => self.open_earthwork(""),
            Action::Structure => self.open_structure(),
            Action::Journal => self.open_journal(),
            Action::Fachmodelle => self.open_fachmodelle(),
            Action::ShiftOpenings => self.open_moves(""),
            Action::Survey => self.open_survey(),
            Action::Sources => self.open_sources(self.sel),
            Action::Bridges => self.open_bridges(),
            Action::Sheets => self.open_sheets(),
            Action::Network => self.open_network(),
            Action::Verteilung => self.open_elektro(),
            Action::Luftmengen => {
                // Das Fenster gehört zum Grundriss.
                self.run_entry_action(Action::Plan);
                self.luft_oeffnen(None)
            }
            Action::Luftkanaele => {
                self.run_entry_action(Action::Plan);
                self.kanal_oeffnen()
            }
            Action::Tragwerk => {
                self.tragwerk_oeffnen(); // STR-12
            }
            Action::TragwerkZeigen => self.tragwerk_zeigen(), // STR-12
            Action::Kennzahlen => self.kennzahlen_umschalten(), // LIVE-01
            Action::Entscheidungen => self.entscheidungen_oeffnen(), // LIVE-04
            Action::Tragwerkslauf => {
                // STR-10: Die Werte erscheinen im Grundriss.
                self.run_entry_action(Action::Plan);
                self.tragwerkslauf_oeffnen()
            }
            Action::Stabmodell => {
                // STR-02: Das Fenster steht neben dem Grundriss.
                self.run_entry_action(Action::Plan);
                self.stabmodell_oeffnen()
            }
            Action::Trinkwassernetz => {
                // SAN-01: Der Weg erscheint im Grundriss.
                self.run_entry_action(Action::Plan);
                self.trinkwasser_oeffnen()
            }
            Action::Schmutzwasser => {
                // SAN-04: Das Netz erscheint im Grundriss.
                self.run_entry_action(Action::Plan);
                self.abwasser_oeffnen()
            }
            Action::Entwaesserung => self.entwaesserung_oeffnen(None), // REG-01
            Action::Strangschema => self.strangschema_oeffnen(), // SAN-06
            Action::Dachrand => self.dachrand_oeffnen(None, Default::default()), // BIM-13
            Action::Gruendach => self.gruendach_oeffnen(None), // BIM-23
            Action::Flachdach => self.flachdach_oeffnen(None), // BIM-25
            Action::Solaranlage => self.solar_oeffnen(None), // BIM-22
            Action::Dacheinbauten => self.dacheinbau_oeffnen(None), // BIM-24
            Action::Vorbauten => self.vorbau_oeffnen(None), // BIM-38
            Action::Dachsicherheit => self.dachsicherheit_oeffnen(None), // BIM-26
            Action::Haeuser => self.hausgruppe_oeffnen(), // BIM-40
            Action::Erschliessung => self.erschliessung_oeffnen(crate::erschliessung::Einstieg::Uebersicht), // BIM-16
            Action::Raumtypen => self.raumtypen_oeffnen(None), // BIM-35
            Action::Hallenbau => self.halle_oeffnen(crate::halle::Einstieg::Uebersicht), // BIM-42
            Action::Balkone => self.balkone_oeffnen(crate::balkon::Einstieg::Uebersicht), // BIM-32
            Action::Aussenleitungen => self.aussenleitungen_oeffnen(crate::aussenleitungen::Einstieg::Uebersicht), // LAND-10
            Action::Keller => crate::werkbereich::oeffnen::<crate::keller::Bereich>(self), // BIM-37
            Action::Schornstein => crate::werkbereich::oeffnen::<crate::schornstein::Bereich>(self), // BIM-37
            Action::Fussbodenheizung => crate::werkbereich::oeffnen::<crate::fussbodenheizung::Bereich>(self), // HEI-03
            Action::Wandformen => crate::werkbereich::oeffnen::<crate::baukoerper::wandform::auftrag::Bereich>(self), // BIM-46
            Action::ThermischeZonen => self.zonen_oeffnen(None), // ENE-01, KUE-01
            Action::Waermebruecken => self.huelle_oeffnen(), // ENE-02, ENE-03
            // HEI-01
            Action::Heizlast => {
                self.run_entry_action(Action::Plan);
                self.heizlast_oeffnen(None)
            }
            Action::Volumes => self.open_volumes(),
            Action::Gable => self.open_gable(),
            Action::Turns => self.open_turns(),
            Action::Foundation => self.open_footing(""),
            Action::Render => self.open_studio(""),
            Action::Concept => self.open_concept(),
            Action::Handskizze => self.handskizze_oeffnen(),
            Action::RenderAI => self.open_studio("KI"),
            Action::DrawProfiles => self.open_profiles(""),
            Action::FormSolid => self.open_former(""),
            Action::Reshape => self.open_reshape(""),
            Action::CutSolids => self.open_cut(""),
            Action::Blender => self.open_blender(), // CAD-12
            Action::EditGrips => self.open_grips(""),
            Action::WindowFamilies => self.open_families(""),
            Action::Furniture => self.open_furniture(),
            Action::WallMaterials => self.open_materials(),
            Action::Phases => self.open_phases(),
            Action::FireSections => self.brandschutz.fenster = true, // BRA-01
            Action::Units => self.einheiten.fenster = true, // BIM-34
            Action::Schedules => self.listen_oeffnen(), // PLN-08
            Action::Leistungen => self.leistungen_oeffnen(), // PLN-09
            Action::Fortschreibung => self.fortschreibung_oeffnen(), // PLN-10
            Action::Uebergabe => self.uebergabe_oeffnen(), // PLN-12, KOD-07
            Action::References => self.open_references(),
            Action::Staende => self.staende_oeffnen(), // KOD-04
            Action::Kollisionen => self.kollision_oeffnen(None), // KOD-05
            Action::Offenliste => self.offenliste_oeffnen(), // KI-16
            Action::Papierplan => self.papierplan_oeffnen(), // ENT-04
            Action::Textentwurf => self.textentwurf_oeffnen(), // KI-08
            Action::Bcf => self.open_bcf(),
            Action::Search => self.open_commands(),
            Action::Empty => {
                self.request_empty();
            }
            Action::Example => {
                self.request_example();
            }
            Action::Campus => self.request_campus(),
            Action::Hill => self.request_hill(),
            Action::TerrainTools => self.open_terrain_tools(),
            Action::Residence => self.request_residence(),
            Action::Referenzgebaeude => self.open_referenzgebaeude(),
            Action::Reference(ix) => self.request_reference(ix),
            Action::Recovery => {
                self.request_recovery();
            }
            Action::Recent => {
                if let Some(path) = self.files.recent.clone() {
                    self.request_path(path);
                }
            }
            Action::Open => {
                self.open();
            }
            Action::Save => {
                self.save("kplan");
            }
            Action::Undo => self.history(false),
            Action::Redo => self.history(true),
            Action::Snap => {
                self.snap = !self.snap;
                self.note(
                    if self.snap {
                        "Fang eingeschaltet."
                    } else {
                        "Fang ausgeschaltet."
                    },
                    false,
                )
            }
            Action::Ortho => {
                self.ortho = !self.ortho;
                self.note(
                    if self.ortho {
                        "Orthogonal eingeschaltet."
                    } else {
                        "Orthogonal ausgeschaltet."
                    },
                    false,
                )
            }
            Action::Section if !self.ng.open && !self.st.open && !self.section.open => self.split_section(),
            Action::Section => self.open_section(),
            Action::Detail => {
                if self.section.open {
                    self.section_detail()
                } else {
                    self.detail_link()
                }
            }
            Action::Stairs if !self.ng.open && !self.st.open && !self.section.open => self.draw_stair_in_plan(),
            Action::Stairs => self.stair_link(),
            Action::Output => self.open_output(self.out.tab),
            Action::Ausgeben => self.ausgeben_oeffnen(), // IFC-13
            Action::Tech => {
                if self.proposal.is_none() && self.job.is_none() {
                    self.tool(Tool::Select);
                    self.ng.agenda = false;
                    self.tech.open = true;
                } else {
                    self.note("Zuerst den Grundrissauftrag abschließen.", false);
                }
            }
            Action::Draw(t) => {
                self.tool(t);
                self.perspective = false;
            }
            Action::Model | Action::Plan | Action::Fit => {
                self.tool(Tool::Select);
                self.perspective = action == Action::Model;
                if action == Action::Fit {
                    self.fit = true;
                }
            }
            Action::Join | Action::Offset | Action::Workshop | Action::Series => {
                self.tool(Tool::Select);
                self.perspective = false;
                match action {
                    Action::Join => {
                        self.open_join();
                    }
                    Action::Offset => self.open_offset(),
                    Action::Workshop => self.open_campaign(),
                    _ => {
                        if let Some(id) = self
                            .sel
                            .filter(|id| find(&self.doc, *id).is_some_and(|p| p.kind.is_opening()))
                        {
                            self.open_series(id)
                        } else {
                            self.note("Zuerst eine Tür oder ein Fenster wählen.", false)
                        }
                    }
                }
            }
        }
    }
}

fn header(ui: &mut Ui, logo: TextureId, titel: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 106.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        r,
        CornerRadius {
            nw: 11,
            ne: 11,
            sw: 0,
            se: 0,
        },
        NAVY,
    );
    let logo_box = Rect::from_min_size(r.min + vec2(23., 23.), vec2(99., 21.6));
    p.image(
        logo,
        logo_box,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        WHITE,
    );
    p.text(
        logo_box.right_center() + vec2(5., -1.),
        Align2::LEFT_CENTER,
        ".plan",
        sem(17.),
        AQUA,
    );
    p.text(
        r.min + vec2(22., 54.),
        Align2::LEFT_TOP,
        titel,
        sem(25.),
        WHITE,
    );

    // Axonometrie des Musterhauses mit dem zurückgesetzten Eingang.
    let base = r.right_center() + vec2(-143., -15.);
    let at = |q: Pt, z: f32| {
        base + vec2(
            8.7 * q.x as f32 - 7.5 * q.y as f32,
            2.7 * q.x as f32 + 2.9 * q.y as f32 - z,
        )
    };
    let sample = crate::beispiel::haus();
    let thin = Color32::from_rgb(63, 94, 116);
    for wall in sample.items.iter().filter(|v| v.kind == Kind::Wall) {
        let edge = wall.id <= 6;
        p.line_segment([at(wall.a, 0.), at(wall.b, 0.)], Stroke::new(1f32, thin));
        if edge {
            p.line_segment(
                [at(wall.a, 0.), at(wall.a, 17.)],
                Stroke::new(1f32, Color32::from_rgb(74, 159, 177)),
            );
            p.line_segment(
                [at(wall.a, 17.), at(wall.b, 17.)],
                Stroke::new(1.7f32, AQUA),
            );
        } else {
            p.line_segment(
                [at(wall.a, 14.), at(wall.b, 14.)],
                Stroke::new(1f32, Color32::from_rgb(91, 179, 196)),
            );
        }
    }
    for window in sample.items.iter().filter(|v| v.kind == Kind::Window) {
        p.line_segment(
            [at(window.a, 7.), at(window.b, 7.)],
            Stroke::new(2f32, WHITE),
        );
    }
    let x = Rect::from_center_size(r.right_top() + vec2(-24., 23.), vec2(30., 30.));
    let close = ui.interact(x, ui.id().with("einstieg_schliessen"), Sense::click());
    if close.hovered() || close.has_focus() {
        p.rect_filled(x, 5, Color32::from_rgb(48, 69, 92));
    }
    icon(p, x.center(), "close", WHITE);
    close
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Schließen   Esc")
        .clicked()
}

fn keycap(p: &Painter, right: Pos2, s: &str) {
    if s.is_empty() {
        return;
    }
    let g = p.layout_no_wrap(s.to_owned(), sem(11.5), SUB);
    let rect = Rect::from_center_size(
        right - vec2(g.size().x / 2. + 8., 0.),
        vec2(g.size().x + 16., 23.),
    );
    p.rect(rect, 5, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    p.galley(rect.center() - g.size() / 2., g, SUB);
}

fn choice(ui: &mut Ui, cmd: &Cmd, sub: &str, active: bool, large: bool, enabled: bool) -> Response {
    let compact = ui.ctx().screen_rect().height() < 810.;
    let size = vec2(
        ui.available_width(),
        if large && !compact { 61. } else if large && ui.ctx().screen_rect().height()<670. { 42. } else { 48. },
    );
    let (r, res) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    let mark = enabled && (active || res.has_focus() || res.hovered());
    let ink = if !enabled {
        SUB
    } else if mark {
        TEAL
    } else {
        INK
    };
    p.rect(
        r,
        7,
        if mark {
            SOFT
        } else if enabled {
            WHITE
        } else {
            PAPER
        },
        if mark {
            Stroke::new(1f32, Color32::from_rgb(121, 196, 207))
        } else if large {
            Stroke::new(1f32, EDGE)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );
    let symbol = r.left_center() + vec2(if large { 29. } else { 22. }, 0.);
    if large {
        p.rect_filled(
            Rect::from_center_size(symbol, vec2(35., 35.)),
            6,
            if mark { WHITE } else { PAPER },
        );
    }
    icon(p, symbol, cmd.icon, if enabled { TEAL } else { SUB });
    let text = symbol + vec2(if large { 29. } else { 22. }, 0.);
    p.text(
        text - vec2(0., if large { 10. } else { 9. }),
        Align2::LEFT_CENTER,
        cmd.title,
        sem(if large { 15. } else { 13.5 }),
        ink,
    );
    let right = r.right()
        - if cmd.key.chars().count() > 2 {
            94.
        } else {
            55.
        };
    let sub_box = Rect::from_min_max(pos2(text.x, r.top()), pos2(right, r.bottom()));
    p.with_clip_rect(sub_box.intersect(p.clip_rect())).text(
        text + vec2(0., 10.),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(12.),
        SUB,
    );
    if enabled {
        keycap(p, r.right_center() - vec2(13., 0.), cmd.key);
    }
    if large && cmd.key.is_empty() && enabled {
        let c = r.right_center() - vec2(22., 0.);
        p.add(Shape::line(
            vec![c - vec2(3., 5.), c + vec2(2., 0.), c + vec2(-3., 5.)],
            Stroke::new(1.6f32, TEAL),
        ));
    }
    if enabled {
        res.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        res
    }
}

/// BIM-27 · Liste der Referenzgebäude. Sie steht einspaltig, damit Name und
/// Hinweis auch in niedrigen Fenstern ungekürzt bleiben. Ergebnis: Nummer des
/// gewählten Gebäudes und ob es zurück zur Startseite geht.
fn referenzliste(ui: &mut Ui, liste: &[Gebaeude]) -> (Option<usize>, bool) {
    let mut wahl = None;
    ui.label(txt("Erfundene Beispiele, jedes mit eigenem Prüfblatt"));
    for (ix, g) in liste.iter().enumerate() {
        let cmd = Cmd {
            action: Action::Reference(ix),
            title: g.name,
            key: "",
            icon: "cube",
            hint: g.hinweis,
        };
        if choice(ui, &cmd, g.hinweis, false, true, true).clicked() {
            wahl = Some(ix);
        }
    }
    ui.add_space(3.);
    let zurueck = crate::bedienung::key(ui, 170., 35., "", "Zurück zum Start", true, false)
        .on_hover_text("Esc")
        .clicked();
    (wahl, zurueck)
}

struct Located {
    query: String,
    title: String,
    hint: String,
    action: Action,
}

// Erst eine Kennung löst die Suche aus. Bei großen Häusern bleibt das
// Ergebnis so lange erhalten, wie derselbe Suchbegriff im Dialog steht.
fn object_query(p: &Plan, text: &str) -> Option<Located> {
    let q = normalize(text.trim()).replace([' ', '-', '#'], "");
    let start = q.find(|c: char| c.is_ascii_digit())?;
    let id = q[start..].parse::<u32>().ok()?;
    let cat = &q[..start];
    let h = p.book.house.as_ref();
    for level in 0..h.map_or(1, |h| h.levels.len()) {
        let doc = h.map_or(&p.doc, |h| h.doc(&p.doc, level));
        let Some(i) = find(doc, id) else { continue };
        let name = crate::app::name(i.kind);
        if !cat.is_empty() && !normalize(name).starts_with(cat) && cat != "id" {
            return None;
        }
        let coords = (i.a + i.b) * 0.5;
        let floor = p.book.level_name(level);
        return Some(Located {
            query: text.to_owned(),
            title: format!("{name}  #{id}    ·    {floor}"),
            hint: format!(
                "Im Grundriss zeigen    ·    X {:.3} m    Y {:.3} m",
                coords.x, coords.y
            ),
            action: Action::Focus(level, id),
        });
    }
    None
}

fn command_list(
    p: &Plan,
    ui: &mut Ui,
    e: &mut Entry,
    recent: bool,
    recovery: bool,
) -> (Option<Action>, bool) {
    let mut go = None;
    let mut close = false;
    ui.spacing_mut().item_spacing.y = 4.;
    ui.horizontal(|ui| {
        ui.label(bold("Befehl oder Bauteil suchen", 19.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = crate::bedienung::key(ui, 30., 29., "close", "", false, false)
                .on_hover_text("Schließen   Esc")
                .clicked();
            ui.label(txt("Strg+K"));
        });
    });
    let (up, down, enter) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    ui.add_space(4.);
    let edit = TextEdit::singleline(&mut e.query)
        .id_salt("befehl_suchen")
        .hint_text("Werkzeug, Kürzel oder Bauteil, etwa Fenster 21 oder #21 …")
        .font(FontId::proportional(16.))
        .margin(Margin::symmetric(12, 9))
        .desired_width(f32::INFINITY)
        .char_limit(90);
    let response = ui.add(edit);
    if e.focus {
        response.request_focus();
        e.focus = false;
    }
    let reset = response.changed();
    if reset {
        e.index = 0;
    }
    if reset || e.located.as_ref().is_some_and(|hit| hit.query != e.query) {
        e.located = object_query(p, &e.query);
    }
    let located = e.located.as_ref().map(|hit| Cmd {
        action: hit.action,
        title: &hit.title,
        key: "",
        icon: "plan",
        hint: &hit.hint,
    });
    let mut list: Vec<&Cmd<'_>> = results(&e.query, recent, recovery);
    if let Some(hit) = located.as_ref() {
        list.insert(0, hit);
    }
    // UX-06: Jeder Suchtext lässt sich als Auftrag an den Agenten geben.
    // Der Eintrag steht am Ende, damit Befehle und Bauteile Vorrang behalten.
    let frage = e.query.trim();
    let auftrag = format!("Agent fragen: „{frage}“");
    let an_agent = Cmd {
        action: Action::AgentAuftrag,
        title: &auftrag,
        key: "",
        icon: "ai",
        hint: "Als Auftrag senden. Du siehst zuerst einen Vorschlag im Plan.",
    };
    if frage.chars().count() > 3 && p.proposal.is_none() {
        list.push(&an_agent);
    }
    if !list.is_empty() {
        e.index = e.index.min(list.len() - 1);
        if up {
            e.index = (e.index + list.len() - 1) % list.len();
        }
        if down {
            e.index = (e.index + 1) % list.len();
        }
        if enter {
            go = Some(list[e.index].action);
        }
    }
    ui.add_space(4.);
    let available = (ui.ctx().screen_rect().height() - 224.).clamp(146., 352.);
    ScrollArea::vertical()
        .id_salt("befehle_liste")
        .auto_shrink([false, false])
        .max_height(available)
        .show(ui, |ui| {
            if list.is_empty() {
                ui.add_space(24.);
                ui.vertical_centered(|ui| {
                    ui.label(bold("Kein Treffer", 15.));
                    ui.label(txt("Versuche „Wand“, „#21“ oder „PDF“."));
                });
            }
            for (ix, cmd) in list.iter().enumerate() {
                let active = e.index == ix;
                let r = choice(ui, cmd, cmd.hint, active, false, true);
                if active && (down || up || reset) {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    go = Some(cmd.action);
                }
            }
        });
    ui.separator();
    ui.label(txt("↑ ↓  auswählen      Enter  ausführen      Esc  zurück"));
    if go.is_some() || close {
        response.surrender_focus();
    }
    (go, close)
}

impl Plan {
    pub fn entry_ui(&mut self, c: &Context) {
        if !self.entry.open {
            return;
        }
        if !self.entry.commands && c.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
            self.open_commands();
        }
        let mut state = std::mem::take(&mut self.entry);
        let mut go = None;
        let mut close = false;
        let recent = self.files.recent.as_ref();
        let recovery = self.files.recovery.is_some();
        // In niedrigen Fenstern stehen die Projekte zweispaltig. Alle Einstiege
        // bleiben so ohne Scrollen sichtbar.
        let raum = crate::bereich::feld(c).size();
        let flach = !state.commands && raum.y < 900.;
        let auswahl = state.referenzen.filter(|_| !state.commands); // BIM-27
        let mut zurueck = false;
        let w = if auswahl.is_some() {
            (raum.x - 44.).clamp(360., 720.)
        } else if flach {
            (raum.x - 44.).clamp(360., 860.)
        } else {
            (c.screen_rect().width() - 60.).clamp(360., 568.)
        };
        let frame = Frame::new()
            .fill(WHITE)
            .corner_radius(14)
            .stroke(Stroke::new(1f32, EDGE));
        let suche = state.commands;
        let inhalt = |ui: &mut Ui| {
                ui.set_width(w);
                if state.commands {
                    Frame::new().inner_margin(17).show(ui, |ui| {
                        (go, close) =
                            command_list(self, ui, &mut state, recent.is_some(), recovery);
                    });
                } else if let Some(liste) = auswahl {
                    close = header(ui, self.logo.id(), "Referenzgebäude");
                    Frame::new()
                        .inner_margin(Margin::symmetric(19, 12))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = if c.screen_rect().height()<670. { 4. } else { 7. };
                            let (wahl, start) = referenzliste(ui, liste);
                            go = wahl.map(Action::Reference);
                            zurueck = start;
                        });
                } else {
                    close = header(ui, self.logo.id(), "Projekt starten");
                    Frame::new()
                        .inner_margin(Margin::symmetric(19, 12))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = if c.screen_rect().height()<670. { 4. } else { 7. };
                            let filename = recent
                                .and_then(|path| path.file_name())
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "Noch keine Zeichnung geöffnet".into());
                            let options = [
                                (
                                    Action::Recovery,
                                    "Lokale Sicherung der letzten Sitzung prüfen",
                                    recovery,
                                ),
                                (
                                    Action::Empty,
                                    "Mit W eine Wand oder mit R einen Raum zeichnen",
                                    true,
                                ),
                                (Action::Concept, "Neues Projekt aus Text, Skizze oder Papierplan", true),
                                (Action::Papierplan, "Bestand aus Scan, PDF oder Foto eines Papierplans", true), // ENT-04
                                (Action::Textentwurf, "Zwei Varianten eines Mehrfamilienhauses aus einer Beschreibung", true), // KI-08
                                (Action::Recent, filename.as_str(), recent.is_some()),
                                (
                                    Action::Hill,
                                    "Hanggrundstück · Garage, Zufahrt, Terrasse und Garten",
                                    true,
                                ),
                                (
                                    Action::Residence,
                                    "Umbau · Keller, 2 Wohnebenen, Dach und Technik",
                                    true,
                                ),
                                (
                                    Action::Example,
                                    "Das Beispiel mit zwei Geschossen erkunden",
                                    true,
                                ),
                                (
                                    Action::Campus,
                                    "8 Geschosse · 54.144 Objekte · synthetisches Beispiel",
                                    true,
                                ),
                                (Action::Referenzgebaeude, "Erfundene Beispiele mit Prüfblatt", true), // BIM-27
                            ];
                            let mut eintrag = |ui: &mut Ui, (act, hint, enabled): (Action, &str, bool)| {
                                let cmd = ACTIONS.iter().find(|r| r.action == act).unwrap();
                                let response =
                                    choice(ui, cmd, hint, act == Action::Recovery, true, enabled);
                                if response.clicked() && enabled {
                                    go = Some(act);
                                }
                                if act == Action::Recent {
                                    if let Some(path) = recent {
                                        response.on_hover_text(path.display().to_string());
                                    }
                                }
                            };
                            let liste: Vec<_> = options
                                .into_iter()
                                .filter(|o| o.0 != Action::Recovery || o.2)
                                .collect();
                            if flach {
                                for paar in liste.chunks(2) {
                                    ui.columns(2, |cols| {
                                        for (ui, o) in cols.iter_mut().zip(paar) {
                                            eintrag(ui, *o);
                                        }
                                    });
                                }
                            } else {
                                for o in liste {
                                    eintrag(ui, o);
                                }
                            }
                            ui.add_space(3.);
                            ui.horizontal(|ui| {
                                let half = (ui.available_width() - 8.) * 0.5;
                                if crate::bedienung::key(
                                    ui,
                                    half,
                                    35.,
                                    "open",
                                    "Datei öffnen …",
                                    false,
                                    false,
                                )
                                .clicked()
                                {
                                    go = Some(Action::Open);
                                }
                                if crate::bedienung::key(
                                    ui,
                                    half,
                                    35.,
                                    "",
                                    "Befehl suchen    Strg+K",
                                    true,
                                    false,
                                )
                                .clicked()
                                {
                                    go = Some(Action::Search);
                                }
                            });
                            if ui.link("Einstellungen   ·   KI und Konto").clicked() {
                                go = Some(Action::Account);
                            }
                        });
                }
            };
        let ende = if suche {
            Modal::new(Id::new(("einstieg", true)))
                .frame(frame)
                .show(c, inhalt)
                .should_close()
        } else {
            // Die Auswahl der Referenzgebäude ist ein eigener Unterbereich. Ein
            // Zielwechsel in der Navigation verlässt sie über die Startseite.
            let id = if auswahl.is_some() {
                Id::new(("einstieg", "referenzgebaeude"))
            } else {
                Id::new(("einstieg", false))
            };
            crate::bereich::show(c, id, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(((raum.y - 28. - if flach { 420. } else { 640. }) * 0.4).max(0.));
                    ui.allocate_ui_with_layout(vec2(w, 0.), Layout::top_down(Align::Min), |ui| {
                        frame.show(ui, inhalt)
                    });
                });
            })
            .should_close()
        };
        if auswahl.is_some() && (ende || zurueck) && !close && go.is_none() {
            state.referenzen = None;
            c.request_repaint();
        } else if close || ende || go.is_some() {
            state.open = false;
        }
        self.entry = state;
        if let Some(action) = go.filter(|_| !close) {
            if action == Action::AgentAuftrag {
                self.prompt = self.entry.query.trim().to_owned();
                self.rahmen.agent.senden = true;
            }
            if action == Action::Concept && !suche {
                self.request_concept();
            } else if suche && !action.sofort() {
                self.gehe_zu(c, action);
            } else {
                self.run_entry_action(action);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::{Doc, Item};

    struct Desk {
        plan: Plan,
        c: Context,
        size: Vec2,
        time: f64,
    }

    impl Desk {
        fn new(size: Vec2) -> Self {
            let c = Context::default();
            let mut plan = Plan::new(&c);
            plan.replace(Doc::default(), "Leer");
            let mut d = Self {
                plan,
                c,
                size,
                time: 0.,
            };
            d.draw(Vec::new());
            d
        }
        fn draw(&mut self, events: Vec<Event>) -> FullOutput {
            self.time += 1. / 30.;
            let modifiers = events
                .iter()
                .find_map(|e| {
                    if let Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } = e {
                        Some(*modifiers)
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            self.c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                    time: Some(self.time),
                    events,
                    modifiers,
                    focused: true,
                    ..Default::default()
                },
                |ctx| self.plan.ui(ctx),
            )
        }
        fn key(&mut self, key: Key, ctrl: bool) {
            let modifiers = Modifiers {
                ctrl,
                command: ctrl,
                ..Default::default()
            };
            for pressed in [true, false] {
                self.draw(vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }]);
            }
        }
        fn label(&mut self, text: &str) -> Pos2 {
            for _ in 0..4 {
                self.draw(vec![]);
            }
            let out = self.draw(vec![]);
            out.shapes
                .iter()
                .rev()
                .find_map(|shape| {
                    let Shape::Text(t) = &shape.shape else {
                        return None;
                    };
                    let r = Rect::from_min_size(t.pos, t.galley.size());
                    (t.galley.text() == text
                        && shape.clip_rect.expand(1.).contains_rect(r)
                        && Rect::from_min_size(Pos2::ZERO, self.size).contains_rect(r))
                    .then_some(r.center())
                })
                .unwrap_or_else(|| panic!("Nicht sichtbar bei {:?} · {text}", self.size))
        }
        fn click(&mut self, q: Pos2) {
            self.draw(vec![Event::PointerMoved(q)]);
            for pressed in [true, false] {
                self.draw(vec![Event::PointerButton {
                    pos: q,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.draw(vec![]);
        }
        fn text(&mut self, s: &str) {
            self.draw(vec![Event::Text(s.to_owned())]);
        }
        fn at(&self, p: Pt) -> Pos2 {
            let a = p - self.plan.center;
            self.plan.area.center() + vec2(a.x as f32, a.y as f32) * self.plan.scale
        }
    }
    const SIZES: [Vec2; 2] = [Vec2::new(1024., 620.), Vec2::new(1440., 900.)];

    #[test]
    fn stoffe_suche_und_ersatz_im_fenster() -> Result<(),String> {
        let mut d=Box::new(Desk::new(SIZES[1]));
        d.plan.furniture_demo()?;
        d.plan.furnishing.open=false;
        d.draw(vec![]);
        d.key(Key::K,true);
        d.text("Baustoffe");
        d.label("Baustoffe");
        d.key(Key::Enter,false);
        let start=d.label("Variante anlegen");
        d.click(start);
        let field=d.label("Quelle und Stand");
        d.click(field);
        d.text("Synthetische Büroprobe");
        let apply=d.label("Material ersetzen");
        let old=d.plan.book.walls.clone();
        d.click(apply);
        for id in 1..=4 {
            assert_eq!(d.plan.book.walls[&id].library_entry().unwrap().materials[1].source,"Synthetische Büroprobe");
        }
        let undo=d.label("Zurück");
        d.click(undo);
        assert_eq!(d.plan.book.walls,old);
        Ok(())
    }

    #[test]
    fn bueropark_ist_per_startfenster_und_tastatur_erreichbar() {
        let mut d = Desk::new(SIZES[0]);
        d.plan.open_entry();
        let start = d.label("Büropark");
        d.click(start);
        assert_eq!(d.plan.doc.items.len(), 6768);
        assert_eq!(d.plan.book.house.as_ref().unwrap().levels.len(), 8);
        assert!(!d.plan.entry.open);
        assert!(results("Büropark", false, false)[0].action == Action::Campus);
        d.key(Key::K, true);
        d.text("Büropark");
        d.label("Büropark");
        d.key(Key::Enter, false);
        assert!(!d.plan.entry.open);
        assert_eq!(d.plan.doc.items.len(), 6768);
    }
    #[test]
    fn bereiche_und_auswahl_bleiben_auch_schmal_bedienbar() {
        for sz in [
            vec2(1440., 900.),
            vec2(1280., 720.),
            vec2(1024., 620.),
            vec2(720., 640.),
        ] {
            let mut d = Desk::new(sz);
            d.plan.replace(crate::beispiel::haus(), "Haus am Hof");
            d.plan.select(Some(21));
            let original = d.plan.doc.clone();
            for label in [
                "Grundriss",
                "Speichern",
                "Datei",
                "Schnitt",
                "Teilen",
                "3D",
                // UX-06: Der Agent steht als Knopf in der Ansichtsleiste.
                // Die frühere Auftragszeile mit „Diktat“ entfällt.
                "Agent",
            ] {
                d.label(label);
            }
            assert!(
                d.plan.area.width() > sz.x * 0.49 && d.plan.area.height() > 220.,
                "{:?} bei {sz:?}",
                d.plan.area
            );
            let start = d.plan.area.width();
            for (name, model) in [("3D", true), ("Grundriss", false)] {
                let center = d.label(name);
                d.click(center);
                d.draw(vec![]);
                assert_eq!(d.plan.perspective, model, "{name} · {sz:?}");
                assert_eq!(d.plan.sel, Some(21));
                assert_eq!(d.plan.doc, original);
                // Außerhalb des Grundrisses startet die Navigation nach
                // Standard im großen Fenster aufgeklappt.
                if model && sz.x >= 1400. {
                    for label in [
                        "Projekt",
                        "Architektur",
                        "Gebäudetechnik",
                        "Koordination",
                        "Planausgabe",
                    ] {
                        d.label(label);
                    }
                }
            }
            if sz.x == 1440. {
                use crate::arbeitsplatz::Menu;
                // Im Grundriss startet sie eingeklappt (UX-03), der erste
                // Klick klappt sie auf. Danach gilt der bisherige Wechsel.
                assert_eq!(d.plan.workspace.left, Menu::Auto);
                let toggle = pos2(32., 29.);
                for mode in [Menu::Text, Menu::Symbole, Menu::Aus, Menu::Text] {
                    d.click(toggle);
                    d.draw(vec![]);
                    d.draw(vec![]);
                    assert_eq!(d.plan.workspace.left, mode);
                    match mode {
                        Menu::Text => {
                            d.label("Architektur");
                            assert!(d.plan.area.width() < start);
                        }
                        Menu::Symbole => assert!(d.plan.area.width() >= start - 1.),
                        _ => assert!(d.plan.area.width() > start),
                    }
                }
            }
            let at = d.label("Eigenschaften");
            d.click(at);
            d.draw(vec![]);
            assert_eq!(d.plan.sel, Some(21));
            assert_eq!(d.plan.doc, original);
        }
    }

    #[test]
    fn navigation_merkt_sich_ihren_zustand_ohne_projektinhalt() {
        let mut d = Desk::new(vec2(1440., 900.));
        let path = std::env::temp_dir().join(format!(
            "kionov-nav-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        d.plan.workspace.restore(path.clone());
        d.click(pos2(32., 30.));
        // Im Grundriss startet die Navigation eingeklappt (UX-03), der erste
        // Klick klappt sie auf und wird gespeichert.
        assert_eq!(d.plan.workspace.left, crate::arbeitsplatz::Menu::Text);
        let mut second = Desk::new(vec2(1440., 900.));
        second.plan.workspace.restore(path.clone());
        assert_eq!(second.plan.workspace.left, d.plan.workspace.left);
        assert!(second.plan.doc.items.is_empty());
        std::fs::remove_file(path.join("Navigation.json")).unwrap();
        std::fs::remove_dir(path).unwrap();
    }

    #[test]
    fn hanghaus_3d_gemeinsam_pruefen_und_korrigieren() {
        for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(1024.,620.),vec2(720.,640.)] {
            let mut d=Desk::new(size);
            d.plan.open_entry();
            let open=d.label("Wohnhaus am Hang");
            d.click(open);
            let stock=d.plan.book.site.clone();
            for label in ["Gelände in 3D bearbeiten","Hangvariante vorschlagen","Änderungen prüfen","Korrigieren","Änderungen prüfen"] {
                let pos=d.label(label);
                d.click(pos);
                assert_eq!(d.plan.book.site,stock);
            }
            let accept=d.label("Gelände übernehmen");
            d.click(accept);
            assert!(d.plan.land_tools.is_none());
            assert_ne!(d.plan.book.site,stock);
            assert!(d.plan.apply_step(false).unwrap());
            assert_eq!(d.plan.book.site,stock);
        }
    }
    #[test]
    fn hanghaus_3d_bauphasen_pruefen() {
        for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(720.,640.)] {
            let mut d=Desk::new(size);
            d.plan.open_entry();
            for label in ["Wohnhaus am Hang","Gelände in 3D bearbeiten","Bauphasen am Hang","Schichten","Profilschnitt","Nachweis","Bauphasen","Phase 2","Änderungen prüfen","Gelände übernehmen"] {
                let pos=d.label(label);
                d.click(pos);
            }
            assert!(d.plan.land_tools.is_none());
            let saved=d.plan.book.site.clone();
            assert!(d.plan.apply_step(false).unwrap());
            assert_ne!(saved,d.plan.book.site);
            assert!(d.plan.apply_step(true).unwrap());
            assert_eq!(saved,d.plan.book.site);
        }
    }
    #[test]
    fn hanghaus_3d_hof_mit_baugrund() {
        for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(720.,640.)] {
            let mut d=Desk::new(size);
            d.plan.open_entry();
            for label in ["Wohnhaus am Hang","Gelände in 3D bearbeiten","Hof mit zwei Gruben","Baugrund","Bruchkante","Baugrube","Änderungen prüfen","Gelände übernehmen"] {
                let pos=d.label(label);
                d.click(pos);
            }
            assert!(d.plan.land_tools.is_none());
            let saved=d.plan.book.site.clone();
            assert!(d.plan.apply_step(false).unwrap());
            assert_ne!(saved,d.plan.book.site);
            assert!(d.plan.apply_step(true).unwrap());
            assert_eq!(saved,d.plan.book.site);
        }
    }
    #[test]
    fn hanghaus_start_hoehenvergleich_freigabe_und_ruecknahme() {
        for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(1024.,620.),vec2(720.,640.)] {
            let mut d=Desk::new(size);
            d.plan.open_entry();
            let open=d.label("Wohnhaus am Hang");
            d.click(open);
            assert!(d.plan.perspective && !d.plan.entry.open);
            let stock=d.plan.book.site.clone();
            for label in ["+30 cm","Höhe prüfen","Verwerfen","+30 cm","Höhe prüfen"] {
                let pos=d.label(label);
                d.click(pos);
                assert_eq!(d.plan.book.site,stock);
            }
            let accept=d.label("Höhe übernehmen");
            d.click(accept);
            assert_ne!(d.plan.book.site,stock);
            assert!(d.plan.apply_step(false).unwrap());
            assert_eq!(d.plan.book.site,stock);
        }
    }
    #[test]
    fn jedes_referenzgebaeude_steht_in_der_befehlsliste() {
        for (ix, g) in LISTE.iter().enumerate() {
            let cmd = ACTIONS.iter().find(|c| c.action == Action::Reference(ix)).expect(g.name);
            assert_eq!(cmd.title, g.name);
        }
    }
    const fn beispiel(name: &'static str, hinweis: &'static str) -> Gebaeude {
        Gebaeude { name, hinweis, neubau: &[], umbau: &[], start: 0 }
    }
    /// Die volle Serie mit den vorgesehenen Texten. Noch nicht jedes Gebäude
    /// steht schon in `LISTE`, der Platz ist trotzdem geprüft.
    static SERIE: [Gebaeude; 5] = [
        beispiel("Referenzwohnhaus", "Neubau und Umbau · mit Strg+Z bis zum leeren Blatt"),
        beispiel("Referenzumbau", "Umnutzung, Anbau und Dachausbau · mit Strg+Z bis zum leeren Blatt"),
        beispiel("Referenzhotel", "Restaurant, 42 Zimmer und Flachdach · mit Strg+Z bis zum leeren Blatt"),
        beispiel("Referenzbüro", "Bürogebäude mit Kern und vier Geschossen · mit Strg+Z bis zum leeren Blatt"),
        beispiel("Referenzmehrfamilienhaus", "Neun Wohnungen, Aufzug, Satteldach · mit Strg+Z bis zum leeren Blatt"),
    ];
    const FENSTER: [Vec2; 3] = [Vec2::new(1024., 620.), Vec2::new(1280., 720.), Vec2::new(1440., 900.)];
    #[test]
    fn auswahl_der_referenzgebaeude_fasst_fuenf_eintraege() {
        for size in FENSTER {
            let mut d = Desk::new(size);
            d.plan.open_entry();
            let at = d.label("Referenzgebäude");
            d.click(at);
            // `label` verlangt, dass der ganze Text ungekürzt sichtbar ist.
            for g in LISTE {
                d.label(g.name);
                d.label(g.hinweis);
            }
            d.plan.entry.referenzen = Some(&SERIE);
            let mut zuletzt = 0.;
            for g in &SERIE {
                let y = d.label(g.name).y;
                assert!(y > zuletzt, "{size:?} · {}", g.name);
                zuletzt = d.label(g.hinweis).y;
                assert!(zuletzt > y, "{size:?} · {}", g.hinweis);
            }
            assert!(d.label("Zurück zum Start").y > zuletzt, "{size:?}");
        }
    }
    #[test]
    fn auswahl_der_referenzgebaeude_fuehrt_zurueck_und_oeffnet() {
        for size in FENSTER {
            let mut d = Desk::new(size);
            d.plan.open_entry();
            // Knopf und Esc führen beide zur Startseite, ein zweites Esc schließt.
            for esc in [false, true] {
                let at = d.label("Referenzgebäude");
                d.click(at);
                let knopf = d.label("Zurück zum Start");
                assert!(d.plan.entry.referenzen.is_some());
                if esc {
                    d.key(Key::Escape, false);
                } else {
                    d.click(knopf);
                }
                assert!(d.plan.entry.open && d.plan.entry.referenzen.is_none(), "{size:?}");
                d.label("Leeres Blatt");
            }
            d.key(Key::Escape, false);
            assert!(!d.plan.entry.open && d.plan.doc.items.is_empty());
        }
        // Über die Befehlssuche und mit einem Klick bis ins Gebäude.
        let mut d = Desk::new(SIZES[0]);
        d.key(Key::K, true);
        d.text("Referenzgebäude");
        d.label("Referenzgebäude");
        d.key(Key::Enter, false);
        let haus = d.label("Referenzwohnhaus");
        assert!(d.plan.entry.referenzen.is_some());
        d.click(haus);
        assert_eq!(d.plan.title, LISTE[0].name);
        assert!(!d.plan.entry.open && !d.plan.back.is_empty());
    }
    #[test]
    fn navigation_verlaesst_die_auswahl_der_referenzgebaeude() {
        let mut d = Desk::new(SIZES[1]);
        d.plan.replace(crate::beispiel::haus(), "Haus am Hof");
        d.plan.run_entry_action(Action::Referenzgebaeude);
        d.label("Zurück zum Start");
        let c = d.c.clone();
        d.plan.gehe_zu(&c, Action::Plan);
        for _ in 0..12 {
            d.draw(vec![]);
        }
        assert!(!d.plan.entry.open);
    }
    #[test]
    fn project_choices_and_command_palette_fit_both_window_sizes() {
        for size in SIZES {
            let mut d = Desk::new(size);
            d.plan.files.recent = Some("Musterzeichnung.json".into());
            d.plan.files.recovery = Some("Nicht_geladene_Testkopie.json".into());
            d.plan.open_entry();
            for text in [
                "Arbeitsstand wiederherstellen",
                "Leeres Blatt",
                "Letzte Datei",
                "Haus am Hof",
                "Wohnhaus mit Anbau",
                "Wohnhaus am Hang",
                "Referenzgebäude",
                "Büropark",
                "Datei öffnen …",
                "Befehl suchen    Strg+K",
            ] {
                d.label(text);
            }
            d.key(Key::Escape, false);
            assert!(!d.plan.entry.open);
            d.plan.files.recent = None;
            d.plan.files.recovery = None;
            d.plan.open_entry();
            let start = d.label("Leeres Blatt");
            d.click(start);
            assert!(d.plan.doc.items.is_empty() && !d.plan.entry.open);
            d.key(Key::K, true);
            assert!(d.plan.entry.open && d.plan.entry.commands);
            d.label("Befehl oder Bauteil suchen");
            d.text("wand");
            d.label("Wand zeichnen");
            d.key(Key::Enter, false);
            assert_eq!(d.plan.tool, Tool::Draw(Kind::Wall));
            assert!(!d.plan.entry.open);
            d.text("=3m;350cm");
            d.key(Key::Enter, false);
            d.text("900mm<0°");
            d.key(Key::Enter, false);
            let wall = &d.plan.doc.items[0];
            assert_eq!(wall.kind, Kind::Wall);
            assert!((wall.a.dist(wall.b) - 0.9).abs() < 1e-8);
            d.key(Key::Z, true);
            assert!(d.plan.doc.items.is_empty());
        }
    }

    #[test]
    fn mm_cm_and_decimal_metres_create_identical_openings() {
        for size in SIZES {
            let mut d = Desk::new(size);
            for k in [Kind::Door, Kind::Window] {
                let mut reference = None;
                for s in ["900 mm", "90 cm", "0,9 m"] {
                    d.plan.replace(
                        Doc {
                            items: vec![Item {
                                id: 1,
                                a: Pt::new(2., 3.),
                                b: Pt::new(8., 3.),
                                ..Default::default()
                            }],
                        },
                        "Wand",
                    );
                    d.plan.tool(Tool::Draw(k));
                    d.draw(vec![]);
                    let q = d.at(Pt::new(5., 3.));
                    d.draw(vec![Event::PointerMoved(q)]);
                    assert_eq!(d.plan.entry.snap_reason, "Mittelpunkt");
                    for ch in s.chars() {
                        let mut events = vec![Event::Text(ch.to_string())];
                        if ch == 'm' {
                            events.push(Event::Key {
                                key: Key::M,
                                physical_key: Some(Key::M),
                                pressed: true,
                                repeat: false,
                                modifiers: Modifiers::NONE,
                            });
                        }
                        d.draw(events);
                        if ch == 'm' {
                            d.draw(vec![Event::Key {
                                key: Key::M,
                                physical_key: Some(Key::M),
                                pressed: false,
                                repeat: false,
                                modifiers: Modifiers::NONE,
                            }]);
                        }
                    }
                    assert_eq!(d.plan.tool, Tool::Draw(k));
                    assert_eq!(d.plan.dist, s);
                    d.key(Key::Enter, false);
                    d.click(q);
                    assert_eq!(d.plan.doc.items.len(), 2);
                    let opening = d.plan.doc.items[1].clone();
                    assert_eq!(opening.kind, k);
                    assert_eq!(opening.host, 1);
                    assert!((opening.a.dist(opening.b) - 0.9).abs() < 1e-8);
                    assert_eq!(&opening, reference.get_or_insert(opening.clone()));
                }
            }
        }
    }

    #[test]
    fn invalid_dimensions_leave_model_and_tool_setting_unchanged() {
        for s in ["mm", "0.1.3", "1,5 cm m", "NaN", "100k", "90,1.2m", "1m2"] {
            assert!(length(s).is_err());
        }
        assert_eq!(length(" -35 CM ").unwrap(), -0.35);
        assert_eq!(length("0,9").unwrap(), 0.9);
        let mut d = Desk::new(SIZES[0]);
        d.plan.tool(Tool::Draw(Kind::Door));
        let width = d.plan.door;
        d.text("-20 cm");
        d.key(Key::Enter, false);
        assert_eq!(d.plan.door, width);
        assert!(d.plan.doc.items.is_empty());
        d.key(Key::Escape, false);
        assert!(d.plan.dist.is_empty());
        d.plan.tool(Tool::Draw(Kind::Line));
        d.text("1m;2m");
        d.key(Key::Enter, false);
        d.text("90cm<30mm");
        d.key(Key::Enter, false);
        assert_eq!(d.plan.anchor, Some(Pt::new(1., 2.)));
        assert!(d.plan.doc.items.is_empty());
    }

    #[test]
    fn object_shortcuts_across_storeys_do_not_edit_the_model() {
        let mut d = Desk::new(SIZES[0]);
        d.plan.sample_house();
        let other = d.plan.book.house.as_ref().unwrap().doc(&d.plan.doc, 1);
        let id = other
            .items
            .iter()
            .find(|i| i.kind == Kind::Window)
            .unwrap()
            .id;
        assert!(object_query(&d.plan, &format!("Wand {id}")).is_none());
        for q in [
            format!("#{id}"),
            format!("F-{id}"),
            format!("Fenster {id:02}"),
        ] {
            assert_eq!(
                object_query(&d.plan, &q).unwrap().action,
                Action::Focus(1, id)
            );
        }
        let before = other.clone();
        d.plan.open_commands();
        d.label("Wand zeichnen");
        d.text(&format!("#{id}"));
        d.key(Key::Enter, false);
        assert_eq!(d.plan.book.index(), 1);
        assert_eq!(d.plan.sel, Some(id));
        assert_eq!(d.plan.doc, before);
        assert!(!d.plan.perspective && !d.plan.fit);
        d.plan.letzte_auswahl();
        assert_eq!(d.plan.book.index(), 0);
        d.size = vec2(2560., 1440.);
        d.plan.rahmen.cae.daten = Some(true);
        assert!(d.plan.objekt_zeigen(1, Some(id), true));
        let merken = d.label("Stand merken");
        d.click(merken);
        d.label("Änderung");
        let zeile = d.label(&format!("F{id}"));
        d.plan.select(None);
        d.click(zeile);
        assert_eq!(d.plan.sel, Some(id));
        assert_eq!(d.plan.doc, before);
        let schritte = d.plan.back.len();
        for (eingabe, taste) in [("0,8", Key::Escape), ("-1", Key::Enter), ("0.8", Key::Enter)] {
            for _ in 0..4 {
                d.draw(vec![]);
            }
            let feld = d.c.data(|m| m.get_temp::<Rect>(Id::new(("Eingabe", "Breite")))).unwrap();
            d.click(feld.center());
            assert!(d.c.wants_keyboard_input(), "{eingabe} · {feld:?}");
            d.key(Key::A, true);
            d.text(eingabe);
            if eingabe=="-1"{
                assert!(d.draw(vec![]).shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text().contains("Esc verwirft den Entwurf"))));
            }
            assert_eq!(d.plan.doc, before, "vor {taste:?}");
            d.key(taste, false);
            for _ in 0..3 {
                d.draw(vec![]);
            }
            assert_eq!(d.plan.sel, Some(id), "Auswahl nach {eingabe} und {taste:?}");
            if eingabe != "0.8" {
                assert_eq!(d.plan.back.len(), schritte, "{eingabe}");
                assert_eq!(d.plan.doc, before, "{eingabe}");
            }
        }
        assert_eq!(d.plan.back.len(), schritte + 1, "{:?}", d.plan.notice);
        let fenster = find(&d.plan.doc, id).unwrap();
        assert!((fenster.a.dist(fenster.b) - 0.8).abs() < 1e-8, "{fenster:?} · {:?}", d.plan.notice);
        let neu=d.plan.doc.clone();
        let alt=find(&before,id).unwrap();
        let delta=format!("{:.3}",0.8-alt.a.dist(alt.b)).replace('.',",");
        d.label(&delta);
        d.key(Key::Z, true);
        assert_eq!(d.plan.doc, before);
        assert_eq!(d.plan.sel,Some(id));
        d.label("0,000");
        d.key(Key::Y,true);
        assert_eq!(d.plan.doc,neu);
        assert_eq!(d.plan.sel,Some(id));
        d.label(&delta);
        let ort=(d.plan.center,d.plan.scale);
        for (taste,fach) in [(Key::Num4,true),(Key::Num2,false)]{
            let modifiers=Modifiers{alt:true,ctrl:true,command:true,..Default::default()};
            for pressed in [true,false]{
                d.draw(vec![Event::Key{key:taste,physical_key:Some(taste),pressed,repeat:false,modifiers}]);
            }
            for _ in 0..8{d.draw(vec![]);}
            assert_eq!(d.plan.analysis.open,fach);
            if fach{d.label("Analyse");}else{d.label(&delta);}
            assert_eq!(d.plan.sel,Some(id));
            assert_eq!(d.plan.doc,neu);
        }
        assert_eq!((d.plan.center,d.plan.scale),ort);
    }
    #[test]
    fn cae_fenstergruppe_mit_ausnahme_bei_fehleingabe() {
        let mut d = Desk::new(vec2(2560., 1440.));
        let haus = &crate::referenzwohnhaus::GEBAEUDE;
        d.plan.show_reference(haus, crate::referenzgebaeude::bauen(haus).unwrap());
        d.plan.perspective = false;
        d.plan.entry.open = false;
        d.plan.rahmen.cae.daten = Some(true);
        assert!(d.plan.objekt_zeigen(d.plan.book.level(9), Some(9), true));
        let vor = d.plan.doc.clone();
        let anzahl = d.plan.back.len();
        let pos = d.label("F10");
        d.draw(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            d.draw(vec![Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::SHIFT,
            }]);
        }
        assert!(d.plan.group.direkt(9) && d.plan.group.direkt(10));
        for titel in ["Fenster · 2","Brüstung","m, cm, mm"] {
            let ort = d.label(titel);
            d.click(ort);
        }
        d.text("-1 cm");
        d.key(Key::Enter,false);
        assert_eq!(d.plan.doc,vor);
        assert_eq!(d.plan.back.len(),anzahl);
        let feld = d.label("-1 cm");
        d.click(feld);
        d.key(Key::A,true);
        d.text("81,5 cm");
        d.key(Key::Enter,false);
        let ok = d.label("Gruppe übernehmen");
        assert_eq!(d.plan.doc,vor);
        d.click(ok);
        assert_eq!(d.plan.back.len(),anzahl+1);
        for id in [9,10] {assert!((find(&d.plan.doc,id).unwrap().sill-0.815).abs()<1e-8);}
        let nach=d.plan.doc.clone();
        d.key(Key::Z,true);
        assert_eq!(d.plan.doc,vor);
        d.key(Key::Y,true);
        assert_eq!(d.plan.doc,nach);
    }
    #[test]
    fn cae_hotelprofil_mit_quelle_und_rueckweg() {
        let mut d=Box::new(Desk::new(vec2(2560.,1440.)));
        let hotel=&crate::referenzhotel::GEBAEUDE;
        d.plan.show_reference(hotel,crate::referenzgebaeude::bauen(hotel).unwrap());
        d.plan.entry.open=false;
        d.plan.perspective=false;
        d.plan.hotelprofil_probe();
        d.size=vec2(1280.,800.);
        d.plan.fit=true;
        for _ in 0..5 {d.draw(vec![]);}
        let klein=d.plan.scale;
        d.size=vec2(2560.,1440.);
        for _ in 0..5 {d.draw(vec![]);}
        assert!(d.plan.scale>klein,"Automatischer Ausschnitt bei größerem Fenster");
        d.plan.scale*=1.15;
        let manuell=(d.plan.center,d.plan.scale);
        d.size=vec2(2260.,1360.);
        d.draw(vec![]);
        assert_eq!((d.plan.center,d.plan.scale),manuell);
        d.size=vec2(2560.,1440.);
        d.plan.fit=true;
        let key=d.plan.book.rooms.linked_labels().find(|(_,_,i)|i.name.contains("Restaurant")).unwrap().1.to_owned();
        let vorher=d.plan.back.len();
        let zeigen=d.label("Im Plan zeigen");
        let ort=(d.plan.center,d.plan.scale);
        d.click(zeigen);
        let zurueck=d.label("Zurück zum Ausgangsort");
        d.click(zurueck);
        assert_eq!((d.plan.center,d.plan.scale),ort);
        for (feld,inhalt) in [("Wert","17,5 W"),("Quelle","Bedienprobe"),("Quellenstand","Index A")]{
            let pos=d.label(feld);
            d.click(pos);
            d.text(inhalt);
        }
        let pruefen=d.label("Profil prüfen");
        d.click(pruefen);
        let uebernehmen=d.label("Raumprofil übernehmen");
        assert_eq!(d.plan.back.len(),vorher);
        assert!(d.plan.book.zonen.lasten.is_empty());
        d.click(uebernehmen);
        assert_eq!(d.plan.back.len(),vorher+1);
        assert_eq!(d.plan.book.zonen.lasten.len(),13);
        assert!(!d.plan.book.zonen.lasten.contains_key(&key));
        let nach=d.plan.book.zonen.clone();
        d.key(Key::Z,true);
        assert!(d.plan.book.zonen.lasten.is_empty());
        d.key(Key::Y,true);
        assert_eq!(d.plan.book.zonen,nach);
    }
    #[test]
    fn shortcut_search_and_keyboard_selection() {
        assert_eq!(results("Z", false, false)[0].action, Action::Join);
        assert_eq!(
            results("tuer", false, false)[0].action,
            Action::Draw(Tool::Draw(Kind::Door))
        );
        assert_eq!(results("Ctrl+S", false, false)[0].action, Action::Save);
        assert_eq!(results("pdf", false, false)[0].action, Action::Output);
        let mut d = Desk::new(SIZES[0]);
        d.plan.open_commands();
        d.label("Wand zeichnen");
        d.key(Key::ArrowDown, false);
        d.key(Key::Enter, false);
        assert_eq!(d.plan.tool, Tool::Box);
    }
}
