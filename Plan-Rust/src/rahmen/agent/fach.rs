//! KI-10 · Fachaufträge im Agentenpanel. Ein gewählter Fachauftrag geht mit
//! dem kleinsten nötigen Auszug an das Sprachmodell. Die Antwort wird geprüft
//! und steht als Karte im Gespräch, mit Anlass, betroffenen Bauteilen,
//! Änderungen und Unsicherheiten. Übernommen wird nur nach Zustimmung, nur auf
//! demselben Modellstand und nur über die Fachoperation des Moduls.
//! Annehmen, Ablehnen und Zurücknehmen liegen in [`entscheidung`], die
//! Darstellung in [`karte`].
use super::*;
use crate::agent::fachauftraege::{
    antworttext, grenze,
    lauf::{Einstellung, Lauf, Weg},
    pruefen, sammlung, Anfrage, Antwort, Fachauftrag, Ruecknahme, Stand, Vorschau, R,
};
use crate::konto::massauftrag::{Packet, Review};

mod bauphysik;
mod zuordnung;
mod entscheidung;
mod mappe;
mod folge;
mod sprachprobe;
mod karte;
use crate::analyse::bauphysik::fachauftrag as physik;

/// So viele Änderungen und betroffene Bauteile speichert eine Karte.
const GRENZE_KARTE: usize = 60;

/// Fachlicher Teil einer Karte. Er wird mit dem Gespräch gespeichert.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Fachkarte {
    /// Ordnet die Karten des laufenden Gesprächs zu. Der ausführbare
    /// Auftrag selbst bleibt ausschließlich im Arbeitsspeicher.
    #[serde(default)]
    nr: u64,
    pub(crate) name: String,
    pub(crate) titel: String,
    pub(crate) anlass: String,
    pub(crate) betroffen: Vec<String>,
    pub(crate) unsicher: Vec<String>,
    /// Nur eine Auskunft, es gab nichts zu übernehmen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) auskunft: bool,
    /// Keep a stored card in the same language as its result rows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) italienisch: bool,
    /// Nach der Übernahme zurückgenommen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) zurueck: bool,
}

/// Geprüfter Vorschlag, der auf eine Entscheidung wartet.
#[derive(Clone)]
struct Offen {
    nr: u64,
    fach: &'static Fachauftrag,
    auftrag: String,
    /// Vollständige Antwort des Agenten für eine erneute Prüfung.
    antwort: String,
    json: String,
    stand: Stand,
    vorschau: Vorschau,
    /// STR-17: Auswahl je Zeile, leer ohne Einzelauswahl.
    gewaehlt: Vec<bool>,
}

/// Zuletzt übernommener Fachauftrag mit dem Stand direkt danach.
#[derive(Clone)]
struct Letzte {
    karte: Karte,
    fach: &'static Fachauftrag,
    stand: Stand,
}

struct Rueckfrage {
    stand: Stand,
    text: String,
    frage: String,
    auswahl: Option<u32>,
    gruppe: Vec<u32>,
    schnitt: bool,
    perspektive: bool,
}

#[derive(Default)]
pub(crate) struct Fachzustand {
    gewaehlt: Option<&'static Fachauftrag>,
    rueckfrage: Option<Rueckfrage>,
    /// Lokale Anfrage.
    lauf: Option<Lauf>,
    rechnung: Option<Box<physik::Rechnung>>,
    /// Externe Anfrage: Einzelfreigabe und der Ausschnitt, für den sie gilt.
    freigabe: Review,
    anfrage: Option<Anfrage>,
    offen: Option<Offen>,
    weitere: Vec<Offen>,
    zaehler: u64,
    mappe: mappe::Fachmappe,
    raumfolge: Option<folge::OffeneFrage>,
    sammelt: bool,
    sprachprobe: bool,
    letzte: Option<Letzte>,
    ctx: Context,
}
impl Fachzustand {
    pub(super) fn gewaehlt(&self) -> Option<&'static Fachauftrag> {
        self.gewaehlt
    }
    /// Eine Anfrage läuft oder wartet auf die Freigabe.
    pub(crate) fn arbeitet(&self) -> bool {
        self.lauf.is_some() || self.freigabe.open() || self.rechnung.is_some()
    }
    /// Warum gerade kein neuer Auftrag möglich ist.
    pub(super) fn gesperrt(&self) -> Option<&'static str> {
        if self.arbeitet() {
            Some("Ich arbeite noch am vorigen Fachauftrag. Du kannst ihn oben abbrechen.")
        } else {
            None
        }
    }
    pub(super) fn zustand(&self, sp: bp::model::Lang) -> Option<(Color32, String)> {
        if self.rechnung.is_some() {
            Some((
                TEAL,
                sp.t("Bauphysik wird lokal berechnet", "Calcolo locale in corso")
                    .into(),
            ))
        } else if let Some(l) = &self.lauf {
            Some((
                TEAL,
                format!(
                    "{} · {} s",
                    sp.t("Arbeitet", "Elaborazione"),
                    l.seit.elapsed().as_secs()
                ),
            ))
        } else if self.freigabe.running() {
            Some((TEAL, "Wartet auf ChatGPT".to_owned()))
        } else if self.freigabe.open() {
            Some((WARNUNG, "Freigabe prüfen".to_owned()))
        } else if self.offen.is_some() {
            Some((
                WARNUNG,
                sp.t("Vorschlag wartet auf dich", "Proposta da verificare")
                    .to_owned(),
            ))
        } else {
            None
        }
    }
}

/// Entscheidung auf einer Fachkarte.
#[derive(Clone, Copy)]
pub(super) enum Fachwahl {
    Uebernehmen,
    /// STR-17: Einen Vorschlag der Sammlung an- oder abwählen.
    Auswahl(usize),
    Verwerfen,
    Erneut,
    Zuruecknehmen,
}

impl Panel {
    /// Schließt die offene Fachkarte und gibt sie zurück.
    fn fach_schliessen(&mut self, zustand: Zustand, stand: Option<[u64; 2]>) -> Option<Karte> {
        self.fach.rechnung = None;
        let nr = self.fach.offen.take()?.nr;
        self.fach.offen = self.fach.weitere.pop();
        self.fach.mappe.entfernen(nr);
        self.unten = true;
        let k = self
            .verlauf
            .iter_mut()
            .rev()
            .filter_map(|e| e.karte.as_mut())
            .find(|k| k.zustand == Zustand::Offen && k.fach.as_ref().is_some_and(|f| f.nr == nr))?;
        k.zustand = zustand;
        k.stand = stand;
        Some(k.clone())
    }
    /// Neues oder anderes Projekt: Laufende Anfragen enden, offene Fachkarten
    /// gelten nicht mehr.
    pub(crate) fn fach_zuruecksetzen(&mut self) {
        for k in self.verlauf.iter_mut().filter_map(|e| e.karte.as_mut()) {
            if k.zustand == Zustand::Offen && k.fach.is_some() {
                k.zustand = Zustand::Abgelehnt;
            }
        }
        self.fach = Default::default();
    }
}

impl Plan {
    /// Wählt den Fachauftrag für die nächste Eingabe.
    pub(crate) fn fach_waehlen(&mut self, fach: Option<&'static Fachauftrag>) {
        self.rahmen.agent.fach.rueckfrage = None;
        self.rahmen.agent.fach.gewaehlt = fach;
        self.rahmen.agent.fokus = true;
    }
    pub(super) fn fach_auskunft(&mut self, c: &Context, f: &'static Fachauftrag, text: &str, json: &str) {
        let kontext=self.agent_kontext();
        self.rahmen.agent.verlauf.push(Eintrag {rolle:Rolle::Nutzer,text:text.into(),kontext,karte:None});
        self.rahmen.agent.fach.ctx=c.clone();
        let antwort=serde_json::json!({"fachauftrag":f.name,"anlass":text,"unsicherheiten":[],"auftrag":serde_json::from_str::<serde_json::Value>(json).unwrap()});
        if let Err(e)=self.fach_empfangen(f,Some(text),&antwort.to_string(),None){
            self.rahmen.agent.sagen(Rolle::Fehler,e);
        }
        self.prompt.clear();
        self.agent_abgleichen();
    }
    pub(crate) fn fach_folge(&self, fach: &Fachauftrag, text: &str) -> R<String> {
        let Some(r) = &self.rahmen.agent.fach.rueckfrage else {
            return Ok(text.to_owned());
        };
        if Stand::neu(self, fach)? != r.stand || self.sel != r.auswahl
            || self.highlighted() != r.gruppe || self.section.open != r.schnitt || self.perspective != r.perspektive
        {
            return Err("Der Bezug hat sich geändert. Bitte den Auftrag für die neue Auswahl wiederholen.".into());
        }
        Ok(format!("{}\nRückfrage des Agenten: {}\nAntwort: {text}", r.text, r.frage))
    }
    /// Schickt die Eingabe als Fachauftrag. Beginnt sie mit `{`, ist sie schon
    /// die fertige Antwort und wird ohne Sprachmodell geprüft.
    pub(super) fn fach_senden(&mut self, c: &Context) {
        let Some(f) = self.rahmen.agent.fach.gewaehlt else {
            return;
        };
        let text = self.prompt.trim().to_owned();
        let fertig = text.starts_with('{');
        let kontext = format!("{} · {}", f.titel, self.agent_kontext());
        let a = &mut self.rahmen.agent;
        a.fach.ctx = c.clone();
        a.verlauf.push(Eintrag {
            rolle: Rolle::Nutzer,
            text: if fertig {
                "Fertigen Auftrag als JSON eingefügt.".to_owned()
            } else {
                text.clone()
            },
            kontext,
            karte: None,
        });
        a.unten = true;
        let ergebnis = if fertig {
            self.fach_empfangen(f, None, &text, None)
        } else {
            let auftrag = self.fach_folge(f, &text);
            if auftrag.is_err() {
                self.rahmen.agent.fach.rueckfrage = None;
                self.rahmen.agent.fach.gewaehlt = None;
            }
            auftrag.and_then(|t| self.fach_starten(f, &t, c))
        };
        match ergebnis {
            Ok(()) => {
                self.prompt.clear();
                if self.rahmen.agent.fach.rueckfrage.take().is_some() {
                    self.rahmen.agent.fach.gewaehlt = None;
                }
            }
            Err(e) => self.rahmen.agent.sagen(Rolle::Fehler, e),
        }
        self.agent_abgleichen();
    }
    /// Fragt der Auftrag nach etwas, das ein anderes KIONOV-Modul leistet,
    /// nennt der Agent es sofort. Dann wird nichts gesendet.
    pub(super) fn fach_verweisen(&mut self, c: &Context) -> bool {
        if self.bauphysik_lokal(c) {
            return true;
        }
        let text = self.prompt.trim().to_owned();
        if text.starts_with('{') {
            return false;
        }
        let Some(thema) = grenze::vorab(self.rahmen.agent.fach.gewaehlt, &text) else {
            return false;
        };
        let kontext = self.agent_kontext();
        let a = &mut self.rahmen.agent;
        a.verlauf.push(Eintrag {
            rolle: Rolle::Nutzer,
            text,
            kontext,
            karte: None,
        });
        a.sagen(Rolle::Agent, thema.verweis());
        self.prompt.clear();
        self.agent_abgleichen();
        true
    }
    fn fach_starten(&mut self, f: &'static Fachauftrag, auftrag: &str, c: &Context) -> R<()> {
        let weg = Einstellung::aus(&self.konto).weg(crate::lokal::available)?;
        let anfrage = Anfrage::neu(self, f, auftrag)?;
        match weg {
            Weg::Lokal => {
                let lauf = Lauf::starten(anfrage, self.server.clone(), c)?;
                self.rahmen.agent.fach.lauf = Some(lauf);
            }
            Weg::Freigabe => {
                let paket = anfrage.paket()?;
                let a = &mut self.rahmen.agent;
                a.fach.freigabe.stage(&self.konto, paket)?;
                a.fach.anfrage = Some(anfrage);
                a.sagen(
                    Rolle::Agent,
                    "Externer Dienst: Prüfe unten, welche Daten gesendet würden. Ohne deine Freigabe verlässt nichts den Rechner.",
                );
            }
        }
        Ok(())
    }
    /// Der freizugebende Ausschnitt mit dem aktuellen Stand. Ändert sich das
    /// Projekt, passt er nicht mehr zur Freigabe und sie verfällt.
    fn fach_paket(&self, a: &Anfrage) -> R<Packet> {
        let mut a = a.clone();
        a.stand = Stand::neu(self, a.fach)?;
        a.paket()
    }
    /// Holt fertige Antworten ab. Läuft in jedem Bild.
    pub(super) fn fach_beobachten(&mut self) {
        self.bauphysik_abholen();
        self.fach_bild_abholen();
        let fertig = match &self.rahmen.agent.fach.lauf {
            Some(l) => l.holen().map(|r| (l.anfrage.clone(), r)),
            None => None,
        };
        if let Some((a, r)) = fertig {
            if self.rahmen.agent.fach.sprachprobe {
                let l=self.rahmen.agent.fach.lauf.as_ref().unwrap();
                println!("Lokale Fachwahl · {:.2} s · {:?}",l.seit.elapsed().as_secs_f64(),r.as_ref().map(|(_,t)|t));
            }
            self.rahmen.agent.fach.lauf = None;
            let r = r.map(|(server, text)| {
                if server.is_some() {
                    self.server = server;
                }
                text
            });
            self.fach_antwort(&a, r);
            return;
        }
        let Some(a) = self.rahmen.agent.fach.anfrage.clone() else {
            return;
        };
        let paket = self.fach_paket(&a);
        let z = &mut self.rahmen.agent.fach;
        let ctx = z.ctx.clone();
        let Some(r) = z.freigabe.poll(&self.konto, paket, &ctx) else {
            return;
        };
        z.anfrage = None;
        self.fach_antwort(&a, r.and_then(|(_, v)| antworttext(&v)));
    }
    fn fach_antwort(&mut self, a: &Anfrage, text: R<String>) {
        let ergebnis =
            text.and_then(|t| self.fach_empfangen(a.fach, Some(&a.auftrag), &t, Some(&a.stand)));
        if let Err(e) = ergebnis {
            self.rahmen.agent.sagen(Rolle::Fehler, e);
            self.fach_eingabe_zurueck(&a.auftrag);
        }
    }
    /// Legt den Auftrag zum Ändern wieder in die leere Eingabe.
    fn fach_eingabe_zurueck(&mut self, auftrag: &str) {
        if self.prompt.trim().is_empty() {
            self.prompt = auftrag.to_owned();
        }
    }
    /// Prüft eine Antwort und stellt sie als Karte ins Gespräch. Das Projekt
    /// bleibt unverändert. Gehört sie zu einem alten Stand, entsteht keine
    /// Karte.
    fn fach_empfangen(
        &mut self,
        fach: &'static Fachauftrag,
        auftrag: Option<&str>,
        antwort: &str,
        gefragt: Option<&Stand>,
    ) -> R<()> {
        let it = fach.name == physik::AUFTRAG.name && physik::sprache(self) == bp::model::Lang::It;
        let stand = Stand::neu(self, fach)?;
        if gefragt.is_some_and(|s| *s != stand) {
            if it {
                return Err("Il progetto è cambiato dopo la richiesta. La risposta è stata scartata. Ripeti la richiesta.".into());
            }
            return Err("Das Projekt hat sich seit der Anfrage geändert. Die Antwort gilt nicht mehr und wurde verworfen. Bitte den Auftrag erneut senden.".into());
        }
        let umschlag;
        let antwort = if fach.name == "fachwahl" {
            umschlag = zuordnung::umschlag(antwort)?;
            &umschlag
        } else {
            antwort
        };
        let v = match pruefen(self, fach, antwort)? {
            Antwort::Frage(t) => {
                if let Some(text)=auftrag.filter(|_|gefragt.is_some()){
                    self.rahmen.agent.fach.gewaehlt=Some(fach);
                    self.rahmen.agent.fach.rueckfrage = Some(Rueckfrage {
                        stand, text: text.to_owned(), frage: t.clone(), auswahl: self.sel,
                        gruppe: self.highlighted(), schnitt: self.section.open, perspektive: self.perspective,
                    });
                }else{self.fach_eingabe_zurueck(auftrag.unwrap_or_default());}
                self.rahmen.agent.sagen(Rolle::Agent, t);
                return Ok(());
            }
            Antwort::Verweis(t) => {
                self.rahmen.agent.sagen(Rolle::Agent, t.verweis());
                return Ok(());
            }
            Antwort::Vorschlag(v) => v,
        };
        if fach.name=="fachwahl" {
            return self.zuordnen(auftrag.ok_or("Der ursprüngliche Auftrag fehlt.")?,&v.json,!v.unsicher.is_empty())
        }
        if let Some(text)=auftrag.filter(|_|gefragt.is_some() && fach.name=="fensterbreite"){
            crate::agentenlauf::fenster::messwert_pruefen(text,&v.json)?;
        }
        let auskunft = v.vorschau.auskunft || auftrag.is_some_and(super::gespraech::nur_zeigen);
        let mut unsicher = v.unsicher;
        for t in &v.vorschau.unsicher {
            if !unsicher.contains(t) {
                unsicher.push(t.clone());
            }
        }
        let auftrag = auftrag.unwrap_or(&v.anlass).to_owned();
        let (zeilen, betroffen) = (&v.vorschau.aenderungen, &v.vorschau.betroffen);
        let mehr = zeilen.len().max(betroffen.len());
        self.rahmen.agent.fach.zaehler += 1;
        let nr = self.rahmen.agent.fach.zaehler;
        let karte = Karte {
            auftrag: auftrag.clone(),
            zeilen: zeilen.iter().take(GRENZE_KARTE).cloned().collect(),
            hinweis: (mehr > GRENZE_KARTE).then(|| {
                if it {return format!("La scheda mostra fino a {GRENZE_KARTE} voci. Modifiche totali {} in {} punti.",zeilen.len(),betroffen.len())}
                format!(
                    "Die Karte zeigt höchstens {GRENZE_KARTE} Einträge. Insgesamt sind es {} Änderungen an {} Stellen.",
                    zeilen.len(),
                    betroffen.len()
                )
            }),
            // Ältere Programme zeigen eine Auskunft so als „Plan blieb unverändert“.
            zustand: if auskunft {
                Zustand::Abgelehnt
            } else {
                Zustand::Offen
            },
            stand: None,
            fach: Some(Fachkarte {
                nr,
                name: fach.name.to_owned(),
                titel: if it{"Fisica tecnica"}else{fach.titel}.to_owned(),
                anlass: v.anlass,
                betroffen: betroffen.iter().take(GRENZE_KARTE).cloned().collect(),
                unsicher,
                auskunft,
                italienisch:it,
                zurueck: false,
            }),
        };
        let a = &mut self.rahmen.agent;
        a.unten = true;
        a.verlauf.push(Eintrag {
            rolle: Rolle::Agent,
            text: if it {
                if auskunft {
                    "Risultato della verifica. Nessuna modifica applicata.".to_owned()
                } else {
                    "Proposta verificata. Le modifiche richiedono la tua conferma.".to_owned()
                }
            } else if auskunft {
                "Das ergibt die Prüfung. Geändert wurde nichts.".to_owned()
            } else {
                "Der Vorschlag ist geprüft. Geändert wird erst, wenn du ihn annimmst.".to_owned()
            },
            kontext: String::new(),
            karte: Some(karte),
        });
        if !auskunft {
            if let Some(bisher) = a.fach.offen.take() {
                a.fach.weitere.push(bisher);
            }
            a.fach.offen = Some(Offen {
                nr,
                fach,
                auftrag,
                antwort: antwort.to_owned(),
                json: v.json,
                stand,
                gewaehlt: match (sammlung(fach), v.vorschau.aenderungen.len()) {
                    (Some(_), n @ 2..) => vec![true; n],
                    _ => Vec::new(),
                },
                vorschau: v.vorschau,
            });
            if !self.rahmen.agent.fach.sammelt {self.fach_bild_start(nr);}
        }
        Ok(())
    }
    /// Bricht Anfrage oder Freigabe ab. `false`, wenn nichts läuft.
    pub(super) fn fach_abbrechen(&mut self) -> bool {
        if self.rahmen.agent.fach.rechnung.is_some() {
            self.fach_verwerfen();
            let msg = physik::sprache(self).t(
                "Bauphysik abgebrochen. Das Projekt ist unverändert.",
                "Calcolo interrotto. Progetto invariato.",
            );
            self.rahmen.agent.sagen(Rolle::Agent, msg);
            return true;
        }
        let a = &mut self.rahmen.agent;
        if !a.fach.arbeitet() {
            return false;
        }
        let gesendet = a.fach.freigabe.running();
        a.fach.lauf = None;
        a.fach.freigabe.cancel();
        a.fach.anfrage = None;
        a.sagen(
            Rolle::Agent,
            if gesendet {
                "Auftrag abgebrochen. Das Projekt ist unverändert. Bereits übertragene Daten können nicht zurückgeholt werden."
            } else {
                "Auftrag abgebrochen. Das Projekt ist unverändert."
            },
        );
        true
    }
    /// Lauf ohne Dienst, dessen Antwort der Test liefert.
    #[cfg(test)]
    pub(crate) fn fach_lauf_probe(&mut self, lauf: Lauf) {
        self.rahmen.agent.fach.lauf = Some(lauf);
    }
}
