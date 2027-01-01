//! Aufträge aus der Unterhaltung. Die Rollen kommen aus dem Verzeichnis,
//! die örtlichen Prüfungen brauchen weder Konto noch Modellantwort.
use super::*;
use crate::agent::fachauftraege::{finde, Fachauftrag, VERZEICHNIS};

/// Bei einer Einschränkung bleibt die Antwort lesend. Auch eine zweite
/// Auslegung durch das Modell darf diesen Wunsch nicht aufheben.
pub(crate) fn nur_zeigen(t: &str) -> bool {
    let t = t.to_lowercase().replace(['’', '‘'], "'");
    let woerter = t
        .split(|c: char| !c.is_alphabetic())
        .collect::<std::collections::BTreeSet<_>>();
    [
        "nicht",
        "nichts",
        "keinesfalls",
        "keinerlei",
        "non",
        "not",
        "mai",
        "never",
    ]
    .iter()
    .any(|w| woerter.contains(w))
        || [
            "nur den stand",
            "nur die lücken",
            "nur anzeigen",
            "nur zeigen",
            "nur die folgen",
            "nur die auswirkungen",
            "nur prüfen",
            "nur ansehen",
            "nur wissen",
            "nur auskunft",
            "keine änder",
            "keine vorschläge",
            "ohne vor",
            "ohne etwas",
            "don't",
            "just show",
            "only show",
            "solo mostra",
        ]
        .iter()
        .any(|s| t.contains(s))
}
fn fach(text: &str) -> Option<&'static Fachauftrag> {
    let s = text.to_lowercase();
    let t = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<std::collections::BTreeSet<_>>();
    // Nur ein eindeutiger Fachbezug darf einen Auszug vorbereiten.
    let mut namen = Vec::new();
    for (name, begriffe) in [
        (
            "entwurf_aus_text",
            &[
                "textentwurf",
                "entwurf aus text",
                "aus der beschreibung",
                "progetto da testo",
            ][..],
        ),
        ("papierplan", &["papierplan", "planscan", "piano cartaceo"]),
        (
            "bestandspruefung",
            &[
                "kontrollmessung",
                "bestand prüfen",
                "bestandsprüfung",
                "verifica del rilievo",
            ],
        ),
        (
            "innenausbau",
            &[
                "innenausbau",
                "wandfliesen",
                "sockelleiste",
                "abgehängte decke",
                "controsoffitto",
            ],
        ),
        (
            "raumbuch",
            &["raumbuch", "raumnamen", "bodenbelag", "registro dei locali"],
        ),
        (
            "planbuch",
            &["planbuch", "ausführungssatz", "blattformat", "plankopf", "cartiglio"],
        ),
        (
            "tragwerksangaben",
            &["tragfunktion", "tragwerksangaben", "nutzungskategorie"],
        ),
        ("stabmodell", &["stabmodell", "modello ad aste"]),
        ("durchbrueche", &["durchbruchsanfrage", "durchbrüche"]),
        ("trinkwasser", &["trinkwasser", "acqua potabile"]),
        ("baukosten", &["baukosten", "preiszuordnung", "costi di costruzione"]),
        (
            "entscheidungen",
            &[
                "varianten vergleichen",
                "rechenstände vergleichen",
                "confronta varianti",
            ],
        ),
    ] {
        if begriffe.iter().any(|b| s.contains(b)) {
            namen.push(name);
        }
    }
    if namen.is_empty() {
        for f in VERZEICHNIS {
            if f.titel.chars().count() >= 8 && s.contains(&f.titel.to_lowercase())
                || f.name.len() >= 8 && t.contains(f.name)
            {
                namen.push(f.name);
            }
        }
    }
    match namen.as_slice() {
        [name] => finde(name),
        _ => None,
    }
}

impl Plan {
    pub(crate) fn fenster_befund(&mut self, text: String, fehler: bool) {
        self.agent_abgleichen();
        self.rahmen
            .agent
            .sagen(if fehler { Rolle::Fehler } else { Rolle::Agent }, text);
        self.agent_abgleichen();
    }
    pub(super) fn gespraech(&mut self, c: &Context, text: &str) -> bool {
        if text.starts_with('{') {
            return false;
        }
        if let Some(antwort)=self.raumfolge_antwort(text).or_else(||self.fachfolgen_frage(text,false)){
            let kontext=self.agent_kontext();
            let a=&mut self.rahmen.agent;
            a.verlauf.push(Eintrag{rolle:Rolle::Nutzer,text:text.into(),kontext,karte:None});
            a.sagen(Rolle::Agent,antwort);
            self.prompt.clear();
            self.agent_abgleichen();
            return true;
        }
        if let Some(f) = self.rahmen.agent.fach.gewaehlt() {
            if f.name != "fensterbreite" {
                return false;
            }
            if let Some(antwort) = self.fenster_auftrag(text, c) {
                let kontext = self.agent_kontext();
                let a = &mut self.rahmen.agent;
                a.verlauf.push(Eintrag {
                    rolle: Rolle::Nutzer,
                    text: text.into(),
                    kontext,
                    karte: None,
                });
                a.sagen(Rolle::Agent, antwort);
                self.prompt.clear();
                self.agent_abgleichen();
                return true;
            }
            return false;
        }
        let t = text.to_lowercase();
        let hat = |teile: &[&str]| teile.iter().any(|s| t.contains(s));
        let kontext = self.agent_kontext();
        let lauf = self.agentenlauf.werkplan && !nur_zeigen(text);
        let antwort = if lauf
            && hat(&[
                "lauf abbrechen",
                "vorbereitung abbrechen",
                "werkplan abbrechen",
                "vorschlagsmappe verwerfen",
            ]) {
            self.agentenlauf.abbrechen();
            Some("Ich habe den Lauf beendet und die Vorschläge verworfen. Das Haus bleibt unverändert.".into())
        } else if lauf
            && (hat(&[
                "pausier",
                "anhalten",
                "leg eine pause ein",
                "fortsetzen",
                "mach weiter",
                "weiterarbeiten",
                "continua",
                "pausa",
            ]) || t == "weiter")
        {
            let pause = hat(&["pausier", "anhalten", "pause", "pausa"]);
            if self.agentenlauf.an == pause {
                let _ = self.agentenlauf.umschalten();
            }
            Some(
                if pause {
                    "Der Lauf pausiert. Die Mappe bleibt erhalten."
                } else {
                    "Ich arbeite am aktuellen Stand weiter."
                }
                .into(),
            )
        } else if hat(&[
            "werkplan",
            "ausführungsreif",
            "ausführungsplanung",
            "piano esecutivo",
            "disegni esecutivi",
            "working drawings",
            "construction drawings",
        ]) && hat(&[
            "fehl",
            "vorbereit",
            "bereite",
            "offen",
            "fertig",
            "prüf",
            "manca",
            "prepara",
            "missing",
            "prepare",
            "ready",
        ]) {
            let start = !nur_zeigen(text) && hat(&["vorbereiten", "bereite ", "prepara ", "prepare ", "mach fertig"]);
            if start {
                self.offenliste.wiederholen();
                self.agentenlauf.werkplan_start();
            } else {
                self.offenliste_oeffnen();
            }
            Some(if start {"Ich prüfe das Haus und sammle die Vorschläge in der Mappe. Du kannst weiterzeichnen. Übernahme und Freigabe bleiben bei dir."}else{"Die Offenliste zeigt die fehlenden Angaben pro Blatt und Fachbereich."}.to_owned())
        } else if self.agentenlauf.werkplan
            && hat(&[
                "mappe öffnen",
                "zeige die vorschläge",
                "zeig die vorschläge",
                "öffne die mappe",
            ])
        {
            self.agentenlauf.offen = true;
            Some("Hier sind die Vorschläge zum aktuellen Modell.".into())
        } else if hat(&["kollision", "kollidier", "interferenze"])
            && !hat(&["ifc", "fremd", "extern", "verschieb", "ausnahme", "abstand setzen"])
        {
            if self.kollision.befunde(self.modellrevision()).is_some() {
                let f = finde("kollisionen").expect("KOD-05");
                self.fach_auskunft(c, f, text, r#"{"vorgang":"befunde"}"#);
                return true;
            }
            self.kollision_oeffnen(None);
            Some("Ich prüfe die Leitungswege und die Wartungsflächen. Die Befunde erscheinen direkt am Modell.".into())
        } else {
            self.fenster_auftrag(text, c)
        };
        if let Some(antwort) = antwort {
            let a = &mut self.rahmen.agent;
            a.verlauf.push(Eintrag {
                rolle: Rolle::Nutzer,
                text: text.into(),
                kontext,
                karte: None,
            });
            a.sagen(Rolle::Agent, antwort);
            self.prompt.clear();
            self.agent_abgleichen();
            return true;
        }
        if let Some(f) = fach(text) {
            if f.name == "bauphysik" || self.konto.builtin() && crate::agentenlauf::folge::gemeinsam(f) {
                return false;
            }
            self.fach_waehlen(Some(f));
            self.fach_senden(c);
            self.fach_waehlen(None);
            return true;
        }
        false
    }

    pub(super) fn werkplan_panel(&mut self, ui: &mut Ui) {
        if !self.agentenlauf.werkplan {
            return;
        }
        let rev = self.modellrevision();
        ui.separator();
        if let Some(l) = self.offenliste.liste(rev) {
            let anteil = l.stand.gesamt;
            let entscheide = l.eintraege.iter().filter(|e| e.entscheidung.is_some()).count();
            let unklar = l.eintraege.iter().filter(|e| !e.pruefbar).count();
            let bereit = l
                .blaetter
                .iter()
                .filter(|b| b.angelegt && !l.eintraege.iter().any(|e| e.sperrt_blatt.contains(&b.nr)))
                .count();
            ui.strong(format!("Werkplan · {} von {} Angaben", anteil.erledigt, anteil.noetig));
            ui.label(format!(
                "{} offen · {entscheide} Entscheidungen · {unklar} nicht prüfbar",
                l.eintraege.len()
            ));
            ui.label(format!(
                "PLN-18 · {bereit} von {} Blättern ohne offene Angaben",
                l.blaetter.len()
            ));
            let mut ziel = None;
            ui.collapsing("Was fehlt noch?", |ui| {
                for (rolle, a) in &l.stand.je_rolle {
                    if a.erledigt == a.noetig {
                        continue;
                    }
                    ui.strong(format!("{} · {} offen", rolle.titel(), a.noetig - a.erledigt));
                    for e in l.eintraege.iter().filter(|e| e.rolle == *rolle).take(2) {
                        let art = if !e.pruefbar {
                            "Nicht prüfbar · "
                        } else if e.entscheidung.is_some() {
                            "Entscheidung · "
                        } else {
                            ""
                        };
                        if ui.link(format!("{art}{}", e.was)).clicked() {
                            ziel = Some(e.clone());
                        }
                    }
                }
            });
            if let Some(e) = ziel {
                if let Err(t) = self.offenliste_zeigen(&e) {
                    self.note(t, true);
                }
            }
        } else if let Some(t) = self.offenliste.fehler() {
            ui.label(t);
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Werkplan wird geprüft …");
            });
        }
        ui.horizontal_wrapped(|ui| {
            let text = self
                .agentenlauf
                .vorschlaege(rev)
                .map_or_else(|| "Vorschlagsmappe".into(), |n| format!("Vorschlagsmappe ({n})"));
            if ui.button(text).clicked() {
                self.agentenlauf.offen = true;
            }
            if ui.link("Offenliste").clicked() {
                self.offenliste_oeffnen();
            }
        });
    }
}
