//! UX-06 · Agentenpanel in der rechten Spalte. Es ersetzt die schmale
//! Auftragszeile unter der Zeichnung: Gesprächsverlauf, sichtbarer Bezug zur
//! Auswahl, Vorschlag als Karte mit Vorher und Nachher und ein klarer Zustand.
//! Das Panel ruft ausschließlich die vorhandenen Wege auf (`Plan::start_ai`,
//! `Plan::resolve`). Agent und Hand nutzen damit dieselben Fachoperationen.
use super::*;
use crate::kern::Kind;

// KI-10 · Fachaufträge der Module.
mod fach;
pub(crate) mod gespraech;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Rolle {
    Nutzer,
    Agent,
    Fehler,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Zustand {
    Offen,
    Angenommen,
    Abgelehnt,
}

/// Ein geändertes Bauteil in der Karte.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Zeile {
    pub(crate) titel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) vorher: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) nachher: Option<String>,
}

/// Ein Vorschlag im Verlauf. Die Zeilen nennen Bauteil, Vorher und Nachher.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Karte {
    pub(crate) auftrag: String,
    pub(crate) zeilen: Vec<Zeile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hinweis: Option<String>,
    pub(crate) zustand: Zustand,
    /// Modellstand vor und nach dem angenommenen Vorschlag. Das ist der
    /// Vermerk „Agent“, der mit dem Projekt gespeichert wird.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stand: Option<[u64; 2]>,
    /// KI-10 · Anlass, Betroffenes und Unsicherheiten eines Fachauftrags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fach: Option<fach::Fachkarte>,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Eintrag {
    pub(crate) rolle: Rolle,
    pub(crate) text: String,
    /// Worauf sich der Auftrag bezog, etwa „Wand 1 · EG“.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) kontext: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) karte: Option<Karte>,
}

/// Das Gespräch mit dem Agenten, wie es im Projekt gespeichert wird. Ältere
/// Projekte haben den Eintrag nicht und laden mit leerem Gespräch.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub(crate) struct Protokoll(pub(crate) Vec<Eintrag>);

impl Protokoll {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// So viele Einträge bleiben im Projekt. Ältere fallen vorn heraus.
const GRENZE: usize = 200;

type Schnell = (&'static str, &'static str, &'static str);

/// Schnellbefehle. Sie setzen einen fertigen Auftrag ein, den man vor dem
/// Senden anpasst. Kein Befehl ändert den Plan ohne Vorschlag.
pub(crate) const SCHNELL: &[Schnell] = &[
    (
        "/wand",
        "Wand zeichnen",
        "Zeichne eine Wand von X 0 und Y 0 nach X 4 und Y 0. Stärke 24 cm.",
    ),
    (
        "/raum",
        "Raum aus vier Wänden",
        "Zeichne vier Wände für einen Raum von 4 × 3 m. Beginne bei X 0 und Y 0.",
    ),
    (
        "/fenster",
        "Fenster in die gewählte Wand",
        "Setze in die gewählte Wand mittig ein 1,50 Meter breites Fenster. Brüstung 0,90 m, Höhe 1,35 m. Sonst nichts ändern.",
    ),
    (
        "/tür",
        "Tür in die gewählte Wand",
        "Setze in die gewählte Wand mittig eine 0,90 Meter breite Tür. Sonst nichts ändern.",
    ),
    ("/verschieben", "Auswahl um ein Maß verschieben", "Verschiebe 40 cm nach rechts"),
    ("/einrichten", "Haus möblieren", "Richte das ganze Haus ein"),
];

/// Passende Schnellbefehle zur Eingabe. Leer, solange kein „/“ am Anfang steht.
pub(crate) fn schnellbefehle(eingabe: &str) -> Vec<&'static Schnell> {
    let e = eingabe.trim().to_lowercase();
    if !e.starts_with('/') || e.contains(' ') {
        return Vec::new();
    }
    SCHNELL.iter().filter(|(k, ..)| k.starts_with(&e)).collect()
}

#[derive(Default)]
pub(crate) struct Panel {
    pub(crate) offen: bool,
    pub(crate) verlauf: Vec<Eintrag>,
    /// Die Eingabe wird im nächsten Bild gesendet (Befehlssuche).
    pub(crate) senden: bool,
    /// Die Eingabe erhält im nächsten Bild den Fokus.
    fokus: bool,
    /// Ein Auftrag aus dem Panel ist unterwegs.
    wartet: bool,
    /// Zeitpunkt des Hinweises, der beim Senden schon sichtbar war.
    hinweis: Option<std::time::Instant>,
    /// Für den aktuellen Vorschlag steht schon eine Karte im Verlauf.
    vorschlag: bool,
    /// Nach neuem Inhalt ans Ende rollen.
    unten: bool,
    /// Lokales Modell eingerichtet. Einmal je Sitzung geprüft.
    modell: Option<bool>,
    /// Zuletzt mit dem Projekt abgeglichenes Gespräch.
    stand: Protokoll,
    /// Schnittbild des offenen Vorschlags mit dem Stand, für den es gilt.
    schnitt: Option<(Schnittstand, std::sync::Arc<crate::papier::Bild>)>,
    /// KI-10 · Gewählter, laufender und offener Fachauftrag.
    pub(crate) fach: Box<fach::Fachzustand>,
}

type Schnittstand = (crate::kern::Doc, [u64; 4], Option<u32>, bool);

impl Panel {
    pub(crate) fn oeffnen(&mut self) {
        self.offen = true;
        self.fokus = true;
    }
    /// Der offene Vorschlag wurde angenommen oder abgelehnt, gleich auf
    /// welchem Weg (Karte, Eigenschaften oder Esc).
    pub(crate) fn entschieden(&mut self, ja: bool, stand: Option<[u64; 2]>) {
        if let Some(k) = self
            .verlauf
            .iter_mut()
            .rev()
            .filter_map(|e| e.karte.as_mut())
            .find(|k| k.zustand == Zustand::Offen && k.fach.is_none())
        {
            k.zustand = if ja { Zustand::Angenommen } else { Zustand::Abgelehnt };
            k.stand = stand.filter(|_| ja);
        }
        self.vorschlag = false;
        self.unten = true;
    }
    fn sagen(&mut self, rolle: Rolle, text: impl Into<String>) {
        self.unten = true;
        let text = text.into();
        if !text.is_empty() {
            self.verlauf.push(Eintrag { rolle, text, kontext: String::new(), karte: None });
        }
    }
}

enum Wahl {
    Annehmen,
    Ablehnen,
    Anpassen,
    /// Vorschau im Plan zwischen Vorher und Nachher wechseln.
    Tauschen,
    Einsetzen(String),
    /// Vorschlag verwerfen und den Auftrag zum Nachschärfen in die Eingabe legen.
    Nachschaerfen(String),
    /// KI-10 · Entscheidung über einen Fachvorschlag.
    Fach(fach::Fachwahl),
    FachNr(u64, fach::Fachwahl),
    Fachmappe(u64),
}

/// Ein Merkmal eines Bauteils vor und nach dem Vorschlag, etwa
/// „4,00 m lang“ → „4,40 m lang“. Gleiche Wörter stehen nur einmal da,
/// nur die geänderten Wörter werden hervorgehoben.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Differenz(pub(crate) Vec<Teil>);

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Teil {
    Gleich(String),
    Wechsel(String, String),
}

/// Zerlegt die Beschreibung eines Bauteils in Merkmale. Die Inspektorzeilen
/// trennen sie mit „ · “ oder Zeilenumbruch.
fn merkmale(text: &str) -> Vec<&str> {
    text.split(['\n', '·']).map(str::trim).filter(|t| !t.is_empty()).collect()
}

/// Vergleicht Vorher und Nachher Merkmal für Merkmal. Liefert die geänderten
/// Merkmale und die unveränderten. Passen die Merkmale nicht zueinander
/// (andere Anzahl), gilt die ganze Zeile als ein geändertes Merkmal.
pub(crate) fn unterschiede(vorher: &str, nachher: &str) -> (Vec<Differenz>, Vec<String>) {
    let (a, b) = (merkmale(vorher), merkmale(nachher));
    if a.len() != b.len() {
        return (vec![differenz(&a.join(" · "), &b.join(" · "))], vec![]);
    }
    let mut geaendert = vec![];
    let mut gleich = vec![];
    for (x, y) in a.iter().zip(&b) {
        if x == y {
            gleich.push((*x).to_owned())
        } else {
            geaendert.push(differenz(x, y))
        }
    }
    (geaendert, gleich)
}

fn differenz(alt: &str, neu: &str) -> Differenz {
    let a: Vec<&str> = alt.split(' ').collect();
    let b: Vec<&str> = neu.split(' ').collect();
    let mut teile = vec![];
    if a.len() == b.len() {
        // Gleich gegliedert: Wort für Wort, etwa bei Koordinaten, in denen
        // sich mehrere Zahlen ändern.
        let mut i = 0;
        while i < a.len() {
            let gleich = a[i] == b[i];
            let start = i;
            while i < a.len() && (a[i] == b[i]) == gleich {
                i += 1;
            }
            teile.push(if gleich {
                Teil::Gleich(a[start..i].join(" "))
            } else {
                Teil::Wechsel(a[start..i].join(" "), b[start..i].join(" "))
            });
        }
        return Differenz(teile);
    }
    let mut vorn = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let rest = a.len().min(b.len()) - vorn;
    let hinten = a.iter().rev().zip(b.iter().rev()).take(rest).take_while(|(x, y)| x == y).count();
    // Mindestens ein Wort bleibt auf jeder Seite der Differenz stehen.
    if vorn == a.len() || vorn == b.len() {
        vorn = vorn.saturating_sub(1);
    }
    if vorn > 0 {
        teile.push(Teil::Gleich(a[..vorn].join(" ")));
    }
    teile.push(Teil::Wechsel(a[vorn..a.len() - hinten].join(" "), b[vorn..b.len() - hinten].join(" ")));
    if hinten > 0 {
        teile.push(Teil::Gleich(a[a.len() - hinten..].join(" ")));
    }
    Differenz(teile)
}

/// Eine Zeile „gleich alt → neu gleich …“, die geänderten Wörter hervorgehoben.
fn differenz_zeile(ui: &mut Ui, d: &Differenz) {
    let mut job = text::LayoutJob::default();
    let normal = TextFormat { font_id: FontId::proportional(12.), color: INK, ..Default::default() };
    for (i, t) in d.0.iter().enumerate() {
        if i > 0 {
            job.append(" ", 0., normal.clone());
        }
        match t {
            Teil::Gleich(s) => job.append(s, 0., normal.clone()),
            Teil::Wechsel(alt, neu) => {
                job.append(
                    alt,
                    0.,
                    TextFormat { color: SUB, strikethrough: Stroke::new(1f32, SUB), ..normal.clone() },
                );
                job.append(" → ", 0., TextFormat { color: SUB, ..normal.clone() });
                job.append(neu, 0., TextFormat { font_id: sem(12.), color: TEAL, ..normal.clone() });
            }
        }
    }
    ui.label(job);
}

/// Vorher und Nachher einer Zeile. Nur was sich ändert, ist hervorgehoben.
fn karte_zeile(ui: &mut Ui, z: &Zeile) {
    fachzeile(ui, z, bp::model::Lang::De, false)
}
fn fachzeile(ui: &mut Ui, z: &Zeile, l: bp::model::Lang, wert: bool) {
    match (&z.vorher, &z.nachher) {
        // Nur was sich ändert, steht hervorgehoben da.
        (Some(v), Some(n)) => {
            let (geaendert, gleich) = unterschiede(v, n);
            for d in &geaendert {
                differenz_zeile(ui, d);
            }
            if !gleich.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        l.t("unverändert:", "invariato ·"),
                        gleich.join(" · ")
                    ))
                    .size(11.)
                    .color(SUB),
                );
            }
        }
        (None, Some(n)) => {
            ui.label(
                RichText::new(format!(
                    "{}{}",
                    if wert { "" } else { l.t("neu  ", "nuovo  ") },
                    n.replace('\n', " · ")
                ))
                .size(12.)
                .color(INK),
            );
        }
        (Some(v), None) => {
            ui.label(
                RichText::new(format!(
                    "{}  {}",
                    l.t("entfällt", "rimosso"),
                    v.replace('\n', " · ")
                ))
                .size(12.)
                .color(SUB)
                .strikethrough(),
            );
        }
        (None, None) => {}
    }
}

fn knopf(ui: &mut Ui, text: &str, haupt: bool, breite: f32) -> Response {
    let r = ui.add_sized(
        [breite, 32.],
        Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
            .fill(if haupt { HAUPT } else { WHITE })
            .stroke(Stroke::new(1f32, if haupt { HAUPT } else { EDGE }))
            .corner_radius(9),
    );
    if cfg!(test) || crate::fensterprobe::size().is_some() {
        ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Agent", text.to_owned())), r.rect));
    }
    r
}

impl Plan {
    /// Öffnet das Panel mit der aktuellen Auswahl als Bezug.
    pub(crate) fn agent_oeffnen(&mut self) {
        self.rahmen.agent.oeffnen();
    }
    pub(crate) fn agent_umschalten(&mut self) {
        if self.rahmen.agent.offen {
            self.rahmen.agent.offen = false;
        } else {
            self.agent_oeffnen();
        }
    }
    /// Worauf sich der nächste Auftrag bezieht. Folgt der Auswahl.
    pub(crate) fn agent_kontext(&self) -> String {
        if let Some(t)=self.agentenlauf.fenster.kontext(self){return t;}
        let geschoss = self.book.level_name(self.book.index());
        if self.group_active() {
            return format!("{} Bauteile · {geschoss}", self.highlighted().len());
        }
        match self.sel.and_then(|id| find(&self.doc, id)).filter(|_| self.focus_selection) {
            Some(i) => format!("{} {} · {geschoss}", name(i.kind), i.id),
            None => format!("Gesamter Plan · {geschoss}"),
        }
    }
    /// Beispielaufträge passend zur Auswahl.
    fn agent_beispiele(&self) -> Vec<&'static str> {
        if self.group_active() {
            return vec![crate::gruppenauftrag::EXAMPLE];
        }
        if self.doc.items.is_empty() {
            return vec!["Zeichne vier Wände für einen Raum von 6 × 4 m. Beginne bei X 0 und Y 0."];
        }
        match self.sel.and_then(|id| find(&self.doc, id)).map(|i| i.kind) {
            Some(Kind::Wall) => vec![
                "Setze in die gewählte Wand mittig ein 2 Meter breites Fenster. Brüstung 0,90 m, Höhe 1,50 m. Sonst nichts ändern.",
                "Verschiebe 40 cm nach oben",
            ],
            Some(_) => vec!["Verschiebe 40 cm nach rechts"],
            None => vec![
                "Ergänze einen Kreis mit Radius 1 m um X 2 und Y 3.",
                "Richte das ganze Haus ein",
            ],
        }
    }
    /// Schickt die Eingabe über denselben Weg wie bisher die Auftragszeile.
    pub(crate) fn agent_senden(&mut self, c: &Context) {
        let text = self.prompt.trim().to_owned();
        if text.is_empty() {
            return;
        }
        if let Some((_, _, auftrag)) = schnellbefehle(&text).first() {
            self.prompt = (*auftrag).to_owned();
            self.rahmen.agent.fokus = true;
            return;
        }
        if self.job.is_none() && self.proposal.is_none() && self.sommerfrage(&text) {
            self.sommerantwort(&text);
            return;
        }
        if let Some(grund) = self.rahmen.agent.fach.gesperrt() {
            self.rahmen.agent.sagen(Rolle::Agent, grund);
            return;
        }
        if self.proposal.is_some() {
            self.rahmen
                .agent
                .sagen(Rolle::Agent, "Bitte zuerst den offenen Vorschlag annehmen oder ablehnen.");
            return;
        }
        if self.job.is_some() {
            self.rahmen
                .agent
                .sagen(Rolle::Agent, "Ich arbeite noch am vorigen Auftrag. Du kannst ihn oben abbrechen.");
            return;
        }
        if self.gespraech(c, &text) { return; }
        // LIVE-04: Fragen zum letzten Schritt beantwortet PLAN selbst. Es geht nichts hinaus.
        if let Some(antwort) = self.wirkung_erklaeren(&text) {
            let kontext = self.agent_kontext();
            let a = &mut self.rahmen.agent;
            a.verlauf.push(Eintrag { rolle: Rolle::Nutzer, text, kontext, karte: None });
            a.sagen(Rolle::Agent, antwort);
            self.prompt.clear();
            self.agent_beobachten();
            return;
        }
        if self.fach_verweisen(c) {
            return;
        }
        if self.rahmen.agent.fach.gewaehlt().is_some() {
            self.fach_senden(c);
            return;
        }
        let kontext = self.agent_kontext();
        let hinweis = self.notice.as_ref().map(|n| n.2);
        let a = &mut self.rahmen.agent;
        a.verlauf.push(Eintrag { rolle: Rolle::Nutzer, text, kontext, karte: None });
        a.wartet = true;
        a.unten = true;
        a.hinweis = hinweis;
        self.start_ai_mit_fachwahl(c,true);
        // Der Auftrag steht im Verlauf. Die Eingabe ist frei für den nächsten.
        self.prompt.clear();
        self.agent_beobachten();
    }
    /// Überträgt Ergebnisse in den Verlauf: neuer Vorschlag, Antwort oder
    /// Fehler. Läuft in jedem Bild nach `Plan::poll`.
    pub(crate) fn agent_beobachten(&mut self) {
        self.agent_abgleichen();
        self.fach_beobachten();
        self.agent_folgen();
        self.agent_abgleichen();
    }
    /// Hält Gespräch und Projekt gleich. Ein geladenes oder neues Projekt
    /// bringt sein Gespräch mit, Änderungen im Panel gehen ins Projekt.
    fn agent_abgleichen(&mut self) {
        let a = &mut self.rahmen.agent;
        if self.book.agent != a.stand {
            a.verlauf = self.book.agent.0.clone();
            a.fach_zuruecksetzen();
            if self.proposal.is_none() {
                // Ein gespeicherter offener Vorschlag existiert nicht mehr.
                for k in a.verlauf.iter_mut().filter_map(|e| e.karte.as_mut()) {
                    if k.zustand == Zustand::Offen {
                        k.zustand = Zustand::Abgelehnt;
                    }
                }
                a.vorschlag = false;
            }
            a.wartet = false;
            a.unten = true;
            a.stand = self.book.agent.clone();
        }
        if a.verlauf.len() > GRENZE {
            let mut zu_viel = a.verlauf.len() - GRENZE;
            a.verlauf.retain(|e| {
                if zu_viel == 0 || e.karte.as_ref().is_some_and(|k| k.zustand == Zustand::Offen) {
                    return true;
                }
                zu_viel -= 1;
                false
            });
        }
        if a.verlauf != a.stand.0 {
            a.stand = Protokoll(a.verlauf.clone());
            self.book.agent = a.stand.clone();
        }
    }
    fn agent_folgen(&mut self) {
        if self.proposal.is_none() {
            self.rahmen.agent.vorschlag = false;
        } else if !self.rahmen.agent.vorschlag {
            let pr = self.proposal.as_ref().expect("Vorschlag vorhanden");
            let zeilen = crate::inspektor::aenderungen(&self.doc, &pr.next)
                .into_iter()
                .map(|a| Zeile { titel: a.titel, vorher: a.vorher, nachher: a.nachher })
                .collect();
            let karte = Karte {
                auftrag: pr.request.clone(),
                zeilen,
                hinweis: pr.scope_info.clone(),
                zustand: Zustand::Offen,
                stand: None,
                fach: None,
            };
            let auftrag = pr.request.clone();
            let kontext = self.agent_kontext();
            let a = &mut self.rahmen.agent;
            if !a.wartet {
                // Auftrag kam über Sprache oder einen anderen Einstieg.
                a.verlauf.push(Eintrag { rolle: Rolle::Nutzer, text: auftrag, kontext, karte: None });
            }
            let n = karte.zeilen.len();
            a.verlauf.push(Eintrag {
                rolle: Rolle::Agent,
                text: if n == 1 {
                    "Ein Bauteil würde sich ändern. Im Plan ist es markiert.".into()
                } else {
                    format!("{n} Bauteile würden sich ändern. Im Plan sind sie markiert.")
                },
                kontext: String::new(),
                karte: Some(karte),
            });
            a.vorschlag = true;
            a.wartet = false;
            a.unten = true;
            return;
        }
        if !self.rahmen.agent.wartet || self.job.is_some() || self.konto.running() {
            return;
        }
        let neu = self
            .notice
            .as_ref()
            .filter(|n| Some(n.2) != self.rahmen.agent.hinweis)
            .map(|n| (n.0.clone(), n.1));
        match neu {
            Some((text, fehler)) => {
                self.rahmen
                    .agent
                    .sagen(if fehler { Rolle::Fehler } else { Rolle::Agent }, text);
                // Die Antwort steht im Verlauf. Kein zweiter Hinweis im Plan.
                if self.rahmen.agent.offen {
                    self.notice = None;
                }
            }
            None if self.konto.showing() => self.rahmen.agent.sagen(
                Rolle::Agent,
                "Externer Dienst: Prüfe im Fenster, welche Daten gesendet würden. Ohne deine Freigabe verlässt nichts den Rechner.",
            ),
            None => self
                .rahmen
                .agent
                .sagen(Rolle::Agent, "Dafür habe ich das passende Werkzeug geöffnet."),
        }
        self.rahmen.agent.wartet = false;
    }

    fn agent_abbrechen(&mut self) {
        if self.job.is_none() && self.fach_abbrechen() {
            return;
        }
        self.job = None;
        if self.konto.running() {
            self.konto.cancel_drawing()
        } else {
            self.loading = None;
            self.server = None;
        }
        self.rahmen.agent.wartet = false;
        self.rahmen
            .agent
            .sagen(Rolle::Agent, "Auftrag abgebrochen. Der Plan ist unverändert.");
    }

    /// Eine Zeile: arbeitet, wartet auf Entscheidung, Fehler oder bereit, dazu
    /// lokal oder extern.
    fn agent_zustand(&mut self, ui: &mut Ui) {
        let sp = self.auftragssprache();
        let fehler = self.rahmen.agent.verlauf.last().is_some_and(|e| e.rolle == Rolle::Fehler);
        let (farbe, text) = if let Some(job) = &self.job {
            (TEAL, format!("Arbeitet · {} s", job.since.elapsed().as_secs()))
        } else if self.proposal.is_some() {
            (WARNUNG, "Vorschlag wartet auf dich".to_owned())
        } else if let Some(z) = self.rahmen.agent.fach.zustand(sp) {
            z
        } else if self.dictation.is_some() {
            (TEAL, sp.t("Diktat läuft · sprich jetzt einen Satz", "Dettatura attiva · parla ora").to_owned())
        } else if fehler {
            (RED, sp.t("Fehler · siehe letzte Antwort", "Errore · vedi ultima risposta").to_owned())
        } else {
            (GUT, sp.t("Bereit", "Pronto").to_owned())
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(10., 20.), Sense::hover());
            ui.painter().circle_filled(r.center(), 4., farbe);
            ui.label(bold(text, 12.5).color(farbe));
            if self.job.is_some() || self.rahmen.agent.fach.arbeitet() {
                ui.spinner();
                if ui.small_button(sp.t("Abbrechen", "Interrompi")).clicked() {
                    self.agent_abbrechen();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fern = self.konto.remote || (self.konto.configured() && !self.konto.builtin() && !self.konto.manual());
                if ui
                    .add(Button::new(txt(match self.konto.provider_label() { "Ohne KI"=>sp.t("Ohne KI","Senza IA"), "Lokal"=>sp.t("Lokal","Locale"),name=>name })).frame(false))
                    .on_hover_text(if fern {
                        sp.t("Anbieter für Planaufträge auswählen. Klick öffnet „KI und Konto“.", "Seleziona un servizio per il progetto nelle impostazioni dell’account.")
                    } else {
                        sp.t("Die KI rechnet auf diesem Rechner. Es wird nichts übertragen. Klick öffnet „KI und Konto“.", "Elaborazione locale. Apri le impostazioni dell’account.")
                    })
                    .clicked()
                {
                    self.konto.show()
                }
            });
        });
        if !self.konto.remote && !self.konto.configured() {
            let da = *self.rahmen.agent.modell.get_or_insert_with(crate::lokal::available);
            if !da {
                ui.label(txt(
                    sp.t("Das lokale Sprachmodell ist nicht eingerichtet. Maßbefehle wie „Verschiebe 40 cm nach rechts“ gehen ohne Modell.", "Modello linguistico locale non configurato. I comandi per le misure funzionano comunque."),
                ));
            }
        }
    }

    fn agent_karte(&self, ui: &mut Ui, nr: usize, k: &Karte, wahl: &mut Option<Wahl>) {
        if let Some(f) = &k.fach {
            self.fach_karte(ui, k, f, wahl);
            return;
        }
        let offen = k.zustand == Zustand::Offen && self.proposal.is_some();
        Frame::new()
            .fill(WHITE)
            .stroke(Stroke::new(1f32, if offen { TEAL } else { EDGE }))
            .corner_radius(9)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.;
                ui.horizontal(|ui| {
                    ui.label(bold("Vorschlag", 14.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (text, farbe) = match k.zustand {
                            Zustand::Offen => ("noch nicht im Plan", WARNUNG),
                            Zustand::Angenommen => ("angenommen", GUT),
                            Zustand::Abgelehnt => ("abgelehnt", SUB),
                        };
                        ui.label(bold(text, 12.).color(farbe));
                    });
                });
                // Drei Bauteile sofort, alle weiteren auf Wunsch.
                let merker = Id::new(("Agentenkarte", nr));
                let alle = ui.data(|d| d.get_temp::<bool>(merker)).unwrap_or(false);
                let kurz = if offen { 3 } else { 2 };
                let zeigen = if alle { k.zeilen.len() } else { kurz };
                for z in k.zeilen.iter().take(zeigen) {
                    ui.label(bold(&z.titel, 12.5).color(TEAL));
                    if offen || alle {
                        karte_zeile(ui, z);
                    }
                }
                let mehr = k.zeilen.len().saturating_sub(kurz);
                if mehr > 0 {
                    let text = if alle {
                        "Weniger zeigen".to_owned()
                    } else if mehr == 1 {
                        "1 weiteres Bauteil zeigen".to_owned()
                    } else {
                        format!("{mehr} weitere Bauteile zeigen")
                    };
                    let r = ui.add(Button::new(RichText::new(text).size(12.).color(TEAL)).frame(false));
                    #[cfg(test)]
                    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Agent", "Aufklappen".to_owned())), r.rect));
                    if r.clicked() {
                        ui.data_mut(|d| d.insert_temp(merker, !alle));
                    }
                }
                if !offen {
                    match k.zustand {
                        Zustand::Angenommen => {
                            ui.label(txt(match k.stand {
                                Some(_) => "Vom Agenten übernommen. Der Vermerk wird mit dem Projekt gespeichert, Strg+Z nimmt den Schritt zurück.",
                                None => "Ein Schritt im Änderungsverlauf, gekennzeichnet mit „Agent“.",
                            }));
                        }
                        Zustand::Abgelehnt => {
                            ui.horizontal(|ui| {
                                ui.label(txt("Der Plan blieb unverändert."));
                                if ui.small_button("Auftrag ändern").clicked() {
                                    *wahl = Some(Wahl::Einsetzen(k.auftrag.clone()));
                                }
                            });
                        }
                        Zustand::Offen => {}
                    }
                    return;
                }
                if let Some(h) = &k.hinweis {
                    ui.label(txt(h.replace('\n', " · ")));
                }
                ui.add_space(2.);
                ui.horizontal(|ui| {
                    ui.label(txt("Im Plan zeigen"));
                    // `swap` schaltet die Zeichnung zwischen Vorschlag und Original.
                    let vorher = self.swap;
                    if ui.selectable_label(!vorher, "Nachher").clicked() && vorher {
                        *wahl = Some(Wahl::Tauschen);
                    }
                    if ui.selectable_label(vorher, "Vorher").clicked() && !vorher {
                        *wahl = Some(Wahl::Tauschen);
                    }
                });
                ui.add_space(2.);
                let b = ((ui.available_width() - 12.) / 3.).max(60.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    if ui
                        .add_enabled_ui(!self.swap, |ui| knopf(ui, "Annehmen", true, b))
                        .inner
                        .on_hover_text("In den Plan übernehmen. Strg+Z nimmt die Änderung als einen Schritt zurück.")
                        .clicked()
                    {
                        *wahl = Some(Wahl::Annehmen);
                    }
                    if knopf(ui, "Ablehnen", false, b)
                        .on_hover_text("Vorschlag verwerfen. Der Plan bleibt, wie er ist. Esc")
                        .clicked()
                    {
                        *wahl = Some(Wahl::Ablehnen);
                    }
                    if knopf(ui, "Anpassen", false, b)
                        .on_hover_text("Werte des Vorschlags in den Eigenschaften von Hand ändern, dann übernehmen.")
                        .clicked()
                    {
                        *wahl = Some(Wahl::Anpassen);
                    }
                });
                // Den Auftrag selbst ändern, ohne erst abzulehnen.
                let r = ui
                    .add(Button::new(RichText::new("Auftrag ändern …").size(12.).color(TEAL)).frame(false))
                    .on_hover_text("Vorschlag verwerfen und den Auftrag zum Ändern in die Eingabe legen");
                #[cfg(test)]
                ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Agent", "Auftrag ändern".to_owned())), r.rect));
                if r.clicked() {
                    *wahl = Some(Wahl::Nachschaerfen(k.auftrag.clone()));
                }
            });
    }

    fn agent_verlauf(&mut self, ui: &mut Ui, wahl: &mut Option<Wahl>) {
        let sp = self.auftragssprache();
        let verlauf = std::mem::take(&mut self.rahmen.agent.verlauf);
        if verlauf.is_empty() {
            ui.label(
                RichText::new(sp.t("Beschreibe, was sich ändern soll. Der Agent zeichnet einen Vorschlag in den Plan, du nimmst ihn an oder lehnst ihn ab.", "Descrivi cosa vuoi verificare. Puoi accettare o rifiutare ogni proposta."))
                    .size(13.)
                    .color(SUB),
            );
            ui.add_space(6.);
            ui.label(bold(sp.t("Zum Ausprobieren", "Esempi"), 12.).color(SUB));
            let beispiele = if self.bauphysik_aktiv() {
                vec![
                    sp.t("Zeige den Stand der Variante A","Mostra lo stato della variante A"),
                    sp.t("Vergleiche Wärmedurchgang für Variante A und B","Confronta la trasmittanza per le varianti A e B"),
                    sp.t("Setze das markierte Fenster auf 3 m Breite","Imposta la larghezza della finestra a tre metri")
                ]
            } else { self.agent_beispiele() };
            for b in beispiele {
                let r = ui.add(
                    Button::new(RichText::new(b).size(12.5).color(TEAL))
                        .wrap()
                        .fill(PAPER)
                        .stroke(Stroke::new(1f32, EDGE))
                        .corner_radius(9),
                );
                if r.on_hover_text(sp.t("In die Eingabe übernehmen", "Copia nel campo di testo")).clicked() {
                    *wahl = Some(Wahl::Einsetzen(b.to_owned()));
                }
            }
            ui.add_space(4.);
            ui.label(txt(sp.t("Tipp: „/“ zeigt Schnellbefehle. Rechtsklick auf ein Bauteil und „Agent fragen …“ nimmt es als Bezug.", "Seleziona un elemento per usarlo come riferimento. Digita / per i comandi rapidi.")));
        }
        for (nr, e) in verlauf.iter().enumerate() {
            match e.rolle {
                Rolle::Nutzer => {
                    Frame::new().fill(PAPER).corner_radius(9).inner_margin(8).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.label(bold(format!("{} {}", sp.t("Du · zu","Tu ·"), e.kontext), 11.5).color(SUB));
                        ui.label(RichText::new(&e.text).size(13.).color(INK));
                    });
                }
                Rolle::Agent | Rolle::Fehler => {
                    let fehler = e.rolle == Rolle::Fehler;
                    ui.label(
                        bold(if fehler { sp.t("Agent · Fehler", "Agent · Errore") } else { "Agent" }, 11.5)
                            .color(if fehler { RED } else { TEAL }),
                    );
                    ui.label(RichText::new(&e.text).size(13.).color(if fehler { RED } else { INK }));
                    if let Some(k) = &e.karte {
                        self.agent_karte(ui, nr, k, wahl);
                    }
                }
            }
            ui.add_space(4.);
        }
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt("Der Agent arbeitet. Du kannst von Hand weiterzeichnen."));
            });
        }
        self.rahmen.agent.verlauf = verlauf;
        self.raumfolge_auswahl(ui);
        self.werkplan_panel(ui);
        if let Some(t) = self.fenster_panel(ui) {
            self.rahmen.agent.sagen(Rolle::Agent, t);
        }
    }

    fn agent_eingabe(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 5.;
        ui.add_space(4.);
        let sp = self.auftragssprache();
        // Sichtbarer Bezug. Er folgt der Auswahl im Plan.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.label(txt(sp.t("Bezieht sich auf", "Riferimento")));
            ui.label(bold(self.fachbezug(), 12.5).color(TEAL));
            if self.sel.is_some() && !self.group_active() {
                let nur = self.focus_selection;
                if ui
                    .small_button(if nur { sp.t("ganzer Plan", "intero progetto") } else { sp.t("nur Auswahl", "solo selezione") })
                    .on_hover_text(if nur {
                        sp.t("Dem Agenten den ganzen Plan zeigen statt nur der Auswahl mit ihren Öffnungen.", "Usa l’intero progetto come riferimento.")
                    } else {
                        sp.t("Dem Agenten nur die Auswahl mit ihren Öffnungen zeigen.", "Usa solo la selezione con le sue aperture.")
                    })
                    .clicked()
                {
                    self.focus_selection = !nur;
                }
            }
        });
        self.fach_eingabe(ui);
        let sp = self.auftragssprache();
        let id = Id::new("agentEingabe");
        for (kurz, titel, auftrag) in schnellbefehle(&self.prompt).into_iter().copied() {
            let r = ui.add(
                Button::new(RichText::new(format!("{kurz}   {titel}")).size(12.5))
                    .frame(false)
                    .min_size(vec2(ui.available_width(), 24.)),
            );
            if r.on_hover_text(auftrag).clicked() {
                self.prompt = auftrag.to_owned();
                self.rahmen.agent.fokus = true;
            }
        }
        // Enter sendet, Umschalt+Enter beginnt eine neue Zeile.
        let enter = c.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| !i.modifiers.shift && i.consume_key(Modifiers::NONE, Key::Enter));
        let frei = self.dictation.is_none();
        let gruppe = self.group_active();
        let fach = self.rahmen.agent.fach.gewaehlt().is_some();
        let r = ui.add_enabled(
            frei,
            TextEdit::multiline(&mut self.prompt)
                .id(id)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 8))
                .hint_text(if fach {
                    sp.t("Was soll der Fachauftrag ändern?", "Cosa vuoi verificare?")
                } else if gruppe {
                    "Auswahl verschieben oder kopieren …"
                } else {
                    "Was soll sich ändern?  „/“ für Schnellbefehle"
                })
                .font(FontId::proportional(14.)),
        );
        if cfg!(test) || crate::fensterprobe::size().is_some() {
            c.data_mut(|d| d.insert_temp(Id::new(("Agent", "Eingabe".to_owned())), r.rect));
        }
        if std::mem::take(&mut self.rahmen.agent.fokus) {
            r.request_focus();
        }
        ui.horizontal(|ui| {
            if !self.live.listening()
                && crate::bedienung::key(ui, 62., 30., "", sp.t("Diktat", "Detta"), false, false)
                    .on_hover_text(sp.t("Einen Satz am Mikrofon diktieren. Die Erkennung läuft lokal, der Text erscheint zur Prüfung in der Eingabe.", "Detta una frase. Il riconoscimento è locale. Controlla il testo prima di inviarlo."))
                    .clicked()
            {
                self.ng.voice = false;
                self.dictate(&c);
            }
            // Sprachbegleitung: fortlaufend sprechen statt einen Satz diktieren.
            let laeuft = self.live.open;
            let r = crate::bedienung::key(ui, 84., 30., "", if laeuft { sp.t("Gespräch ●", "Dialogo ●") } else { sp.t("Gespräch", "Dialogo") }, laeuft, false)
                .on_hover_text(if laeuft {
                    sp.t("Sprachbegleitung beenden", "Termina il dialogo")
                } else {
                    sp.t("Sprachbegleitung: beim Zeichnen mit dem Agenten sprechen. Die Leiste dazu erscheint unter der Zeichnung.", "Parla con l’agente mentre disegni. La barra appare sotto il disegno.")
                });
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Agent", "Gespräch".to_owned())), r.rect));
            if r.clicked() {
                self.agent_begleitung();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fertig = !self.prompt.trim().is_empty()
                    && self.job.is_none()
                    && (self.rahmen.agent.fach.gesperrt().is_none() || self.sommerfrage(&self.prompt));
                let direkt = !fach && self.direct_hint();
                // KI-10: Ein eingefügter Auftrag wird ohne Sprachmodell geprüft.
                let eingefuegt = fach && (self.prompt.trim_start().starts_with('{')
                    || self.rahmen.agent.fach.gewaehlt().is_some_and(|f| f.name == "bauphysik"));
                let text = if direkt {
                    "Direkt ausführen"
                } else if eingefuegt {
                    sp.t("Prüfen", "Verifica")
                } else if self.konto.remote || (self.konto.configured() && !self.konto.builtin() && !self.konto.manual()) {
                    "Daten prüfen"
                } else {
                    "Senden"
                };
                let klick = ui
                    .add_enabled_ui(fertig, |ui| knopf(ui, text, fertig, if direkt { 132. } else { 104. }))
                    .inner
                    .on_hover_text(if direkt {
                        "Exakter Maßbefehl ohne Sprachmodell. Du siehst die Änderung zuerst als Vorschlag."
                    } else if eingefuegt {
                        sp.t("Prüft den Auftrag auf diesem Rechner. Geändert wird erst nach deiner Zustimmung.", "Verifica locale. Le modifiche richiedono la tua conferma.")
                    } else if self.konto.remote || (self.konto.configured() && !self.konto.builtin() && !self.konto.manual()) {
                        "Zeigt den Ausschnitt, bevor etwas gesendet wird."
                    } else {
                        "Lokal berechnen. Geändert wird erst nach deiner Zustimmung."
                    })
                    .clicked();
                let sofort = std::mem::take(&mut self.rahmen.agent.senden);
                if klick || ((enter || sofort) && fertig) {
                    self.agent_senden(&c);
                }
            });
        });
        ui.add_space(2.);
    }

    /// Schaltet die Sprachbegleitung ein oder aus.
    pub(crate) fn agent_begleitung(&mut self) {
        self.live.open = !self.live.open;
        if !self.live.open {
            self.live.stop();
            self.end_talk()
        }
    }
    /// UX-06 · Bild des Schnitts mit dem offenen Vorschlag („Nachher“).
    /// `None`, wenn kein Vorschlag wartet oder „Vorher“ gewählt ist. Das Bild
    /// entsteht einmal je Vorschlag, Schnittlinie und Auswahl.
    pub(crate) fn agent_schnittbild(
        &mut self,
        p: &crate::schnitt::Profil,
        compact: bool,
    ) -> Option<std::sync::Arc<crate::papier::Bild>> {
        let Some(pr) = self.proposal.as_ref().filter(|_| !self.swap) else {
            self.rahmen.agent.schnitt = None;
            return None;
        };
        let linie = [p.a.x.to_bits(), p.a.y.to_bits(), p.b.x.to_bits(), p.b.y.to_bits()];
        if let Some(((doc, l, sel, c), bild)) = &self.rahmen.agent.schnitt {
            if *l == linie && *sel == self.sel && *c == compact && *doc == pr.next {
                return Some(bild.clone());
            }
        }
        let profil = crate::schnitt::berechne(&pr.next, p.a, p.b);
        let bild = std::sync::Arc::new(
            crate::schnittbild::working(&pr.next, &self.book, &profil, self.sel, compact, None).0,
        );
        self.rahmen.agent.schnitt = Some(((pr.next.clone(), linie, self.sel, compact), bild.clone()));
        Some(bild)
    }
    /// Marke im Schnitt, solange ein Vorschlag wartet.
    pub(crate) fn agent_schnittmarke(&self, pen: &Painter, r: Rect) {
        if self.proposal.is_none() {
            return;
        }
        let (text, farbe) = if self.swap {
            ("Vorher · Bestand", SUB)
        } else {
            ("Nachher · Vorschlag", TEAL)
        };
        let g = pen.layout_no_wrap(text.to_owned(), sem(12.), WHITE);
        let feld = Rect::from_min_size(r.min + vec2(10., 10.), g.size() + vec2(16., 10.));
        pen.rect_filled(feld, 6, farbe);
        pen.galley(feld.min + vec2(8., 5.), g, WHITE);
    }
    /// Inhalt der rechten Spalte, wenn der Agent offen ist.
    pub(crate) fn agent_panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(22., 24.), Sense::hover());
            crate::symbol::icon(ui.painter(), r.center(), "ai", TEAL);
            ui.label(bold("Agent", 17.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::bedienung::key(ui, 26., 26., "close", "", false, false)
                    .on_hover_text("Agent schließen   Strg+J")
                    .clicked()
                {
                    self.rahmen.agent.offen = false;
                }
                ui.menu_button(bold("…", 14.), |ui| {
                    ui.set_min_width(214.);
                    // Früher „KI parallel“ in der Ansichtsleiste.
                    let mut auto = self.ng.auto;
                    if ui
                        .checkbox(&mut auto, "Details beim Zeichnen ausarbeiten")
                        .on_hover_text("Neue und geänderte Fenster und Wände automatisch zur Detailausarbeitung vormerken. Vor dem Übernehmen prüfst du jeden Entwurf.")
                        .changed()
                    {
                        self.details_automatisch(auto);
                    }
                    ui.separator();
                    if ui.button("KI und Konto …").clicked() {
                        ui.close_menu();
                        self.konto.show()
                    }
                    if ui.button("Änderungsverlauf …").clicked() {
                        ui.close_menu();
                        self.run_entry_action(crate::einstieg::Action::Journal)
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.proposal.is_none() && self.rahmen.agent.fach.gesperrt().is_none()
                                && !self.rahmen.agent.fach.hat_karten(),
                            Button::new("Gespräch leeren"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.rahmen.agent.verlauf.clear();
                        self.agentenlauf.fenster=Default::default();
                        self.rahmen.agent.fach_zuruecksetzen();
                    }
                })
                .response
                .on_hover_text("Weitere Befehle");
            });
        });
        self.agent_zustand(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1f32, EDGE));
        TopBottomPanel::bottom("agent-eingabe")
            .frame(Frame::new().fill(WHITE))
            .show_inside(ui, |ui| self.agent_eingabe(ui));
        let mut wahl = None;
        let unten = std::mem::take(&mut self.rahmen.agent.unten);
        ScrollArea::vertical()
            .id_salt("agent-verlauf")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                self.agent_verlauf(ui, &mut wahl);
                if unten {
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                }
            });
        match wahl {
            Some(Wahl::Annehmen) => {
                if self.update_proposal_item() {
                    self.resolve(true);
                }
            }
            Some(Wahl::Ablehnen) => self.resolve(false),
            Some(Wahl::Anpassen) => {
                // Die Eigenschaften zeigen den Vorschlag zum Bearbeiten.
                self.rahmen.agent.offen = false;
                self.workspace.inspector = Some(true);
            }
            Some(Wahl::Fach(w)) => self.fach_entscheiden(w),
            Some(Wahl::FachNr(nr, w)) => {
                if self.rahmen.agent.fach.aktivieren(nr) { self.fach_entscheiden(w); }
            }
            Some(Wahl::Fachmappe(nr)) => self.fachmappe_oeffnen(Some(nr)),
            Some(Wahl::Tauschen) => self.swap = !self.swap,
            Some(Wahl::Einsetzen(text)) => {
                self.prompt = text;
                self.rahmen.agent.fokus = true;
            }
            Some(Wahl::Nachschaerfen(text)) => {
                self.resolve(false);
                self.prompt = text;
                self.rahmen.agent.fokus = true;
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karte_hebt_nur_die_geaenderten_merkmale_hervor() {
        let vorher = "8,00 / 2,00 bis 12,00 / 2,00 m · 4,00 m lang · 0,36 m stark · 3,00 m hoch";
        let nachher = "8,00 / 2,00 bis 12,40 / 2,00 m · 4,40 m lang · 0,36 m stark · 3,00 m hoch";
        // Kurzschrift für die Prüfung: Wechsel als [alt→neu].
        fn kurz(d: &Differenz) -> String {
            d.0.iter()
                .map(|t| match t {
                    Teil::Gleich(s) => s.clone(),
                    Teil::Wechsel(a, n) => format!("[{a}→{n}]"),
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        let (geaendert, gleich) = unterschiede(vorher, nachher);
        assert_eq!(gleich, ["0,36 m stark", "3,00 m hoch"]);
        let zeilen: Vec<String> = geaendert.iter().map(kurz).collect();
        assert_eq!(zeilen, ["8,00 / 2,00 bis [12,00→12,40] / 2,00 m", "[4,00→4,40] m lang"]);
        // Mehrere Zahlen ändern sich: nur diese sind markiert.
        let d = differenz("0,00 / 0,00 bis 8,00 / 0,00 m", "0,00 / -0,40 bis 8,00 / -0,40 m");
        assert_eq!(kurz(&d), "0,00 / [0,00→-0,40] bis 8,00 / [0,00→-0,40] m");
        // Andere Gliederung: die ganze Zeile als eine Änderung.
        let (geaendert, gleich) = unterschiede("Fenster · 1,20 m breit", "Tür");
        assert!(gleich.is_empty());
        assert_eq!(geaendert.iter().map(kurz).collect::<Vec<_>>(), ["[Fenster · 1,20 m breit→Tür]"]);
        // Ein Wort mehr: gleicher Anfang bleibt stehen.
        let d = differenz("Typ Außenwand", "Typ Außenwand Holz");
        assert_eq!(kurz(&d), "Typ [Außenwand→Außenwand Holz]");
    }

    #[test]
    fn schnellbefehle_erscheinen_nur_nach_dem_schraegstrich() {
        assert!(schnellbefehle("wand").is_empty());
        assert_eq!(schnellbefehle("/").len(), SCHNELL.len());
        assert_eq!(schnellbefehle("/wa")[0].0, "/wand");
        assert_eq!(schnellbefehle("/Tür")[0].0, "/tür");
        // Ein ausgeschriebener Auftrag ist kein Schnellbefehl mehr.
        assert!(schnellbefehle("/wand bitte 5 m").is_empty());
        let mut kurz: Vec<_> = SCHNELL.iter().map(|s| s.0).collect();
        kurz.sort();
        kurz.dedup();
        assert_eq!(kurz.len(), SCHNELL.len());
    }

    #[test]
    fn entscheidung_schliesst_nur_die_offene_karte() {
        let karte = |zustand| Eintrag {
            rolle: Rolle::Agent,
            text: String::new(),
            kontext: String::new(),
            karte: Some(Karte { auftrag: "a".into(), zeilen: vec![], hinweis: None, zustand, stand: None, fach: None }),
        };
        let mut p = Panel::default();
        p.verlauf.push(karte(Zustand::Abgelehnt));
        p.verlauf.push(karte(Zustand::Offen));
        p.entschieden(true, Some([4, 5]));
        assert_eq!(p.verlauf[0].karte.as_ref().unwrap().stand, None);
        assert_eq!(p.verlauf[1].karte.as_ref().unwrap().stand, Some([4, 5]));
        let z: Vec<_> = p.verlauf.iter().map(|e| e.karte.as_ref().unwrap().zustand).collect();
        assert_eq!(z, [Zustand::Abgelehnt, Zustand::Angenommen]);
    }
}
