//! PLN-05 · Fachoperation des Planbuchs. Von Hand und vom Agenten kommt
//! derselbe [`Auftrag`]. Jeder ist ein Schritt im Verlauf.
use super::*;
use super::{abwicklung, stand};
use crate::ausfuehrung::werkblatt::{fehlende, Auswahl}; // PLN-16

type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Lageplan, Grundrisse, Schnitte und vier Ansichten aus dem heutigen
    /// Modell, auf Wunsch mit der Abwicklung eines Raums. Vorhandene
    /// abgeleitete Blätter bleiben, nur fehlende kommen dazu.
    Ableiten {
        #[serde(default)]
        raum: Option<String>,
    },
    /// Wandabwicklung eines weiteren Raums.
    Abwicklung { raum: String },
    /// PLN-16: Werkblätter 1:20. Ohne Gegenstand für alles, was noch kein
    /// Blatt hat.
    Werkblaetter {
        auswahl: Auswahl,
        #[serde(default)]
        gegenstand: Option<String>,
    },
    /// Hebt abgeleitete Blätter auf den heutigen Modellstand. Ohne Angabe
    /// alle. Ein genanntes laufendes Blatt wird dabei festgehalten.
    Nachfuehren {
        #[serde(default)]
        blaetter: Vec<String>,
    },
    /// PLN-11: Kurztext der Änderung für den Plankopf der nächsten Ausgabe.
    /// Ausgeben und freigeben kann nur eine Person im Planbuch.
    Aenderungstext { blatt: String, text: String },
    /// PLN-18: Alle Ausführungspläne, die sich aus dem Modell zeichnen lassen,
    /// mit Planliste. Vorhandene Blätter bleiben.
    Ausfuehrungssatz,
    /// PLN-18: Ein einzelner Ausführungsplan. `zeichnung` ist der Name der
    /// Blattart, `gegenstand` die Kennung aus ihrem Angebot.
    Ausfuehrungsblatt {
        zeichnung: String,
        #[serde(default)]
        gegenstand: String,
    },
    /// PLN-18: Papier eines Ausführungsplans. Ohne `format` das kleinste, auf
    /// dem alles Platz hat. `laenger` zählt Faltfelder von 190 mm.
    Blattformat {
        blatt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        #[serde(default)]
        laenger: u32,
    },
    /// PLN-18: Angaben im Plankopf aller Ausführungspläne. Was fehlt, bleibt.
    Plankopf {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauherrschaft: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gezeichnet: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hinweise: Option<Vec<String>>,
    },
}

/// Ein Blatt vor dem Platzieren.
struct Vorhaben {
    kuerzel: &'static str,
    name: String,
    quellen: Vec<Source>,
}

const RAND: Pos2 = pos2(14., 28.);
const ABSTAND: f32 = 4.;

/// Ansichten in Reihen von links oben. `None`, wenn das Format nicht reicht.
fn reihen(groessen: &[Vec2], (w, h): (f32, f32)) -> Option<Vec<Pos2>> {
    let (rechts, unten) = (w - 12., h - 42.);
    let (mut ort, mut hoch) = (RAND, 0f32);
    let mut out = Vec::new();
    for g in groessen {
        if ort.x + g.x > rechts && ort.x > RAND.x {
            ort = pos2(RAND.x, ort.y + hoch + ABSTAND);
            hoch = 0.;
        }
        if ort.x + g.x > rechts || ort.y + g.y > unten {
            return None;
        }
        out.push(ort);
        ort.x += g.x + ABSTAND;
        hoch = hoch.max(g.y);
    }
    Some(out)
}
pub(super) fn blattname(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control()).take(64).collect();
    t.trim().to_owned()
}
/// Legt ein Blatt an. Der übliche Maßstab gilt zuerst, dann das kleinste
/// Format. Reicht A1 nicht, folgt der nächstkleinere Maßstab.
fn anlegen(doc: &Doc, b: &Book, s: &mut Sheets, v: Vorhaben, stand: u32) -> R<String> {
    if s.pages.len() >= BLAETTER {
        return Err("Im Planbuch ist kein Platz für weitere Blätter.".into());
    }
    let start = v.quellen.iter().map(|q| q.startmassstab(doc, b)).max().unwrap_or(100);
    let mut stufen: Vec<u32> = v.quellen[0].scales().iter().copied().filter(|m| *m >= start).collect();
    stufen.sort_unstable();
    for massstab in stufen {
        let mut views: Vec<View> = v.quellen.iter().map(|q| View::new(q.clone(), b, 0., 0., massstab)).collect();
        let groessen = views
            .iter()
            .map(|x| layout::groesse(doc, b, x, s))
            .collect::<R<Vec<_>>>()
            .map_err(|e| format!("{} · {e}", v.name))?;
        let Some((format, orte)) = SIZES.iter().enumerate().find_map(|(i, f)| Some((i, reihen(&groessen, *f)?))) else {
            continue;
        };
        for (view, ort) in views.iter_mut().zip(orte) {
            (view.x, view.y) = (ort.x, ort.y);
        }
        let nr = (1..100)
            .map(|i| format!("{}-{i:02}", v.kuerzel))
            .find(|nr| !s.pages.iter().any(|p| p.nr.trim().eq_ignore_ascii_case(nr)))
            .ok_or("Keine freie Blattnummer.")?;
        s.pages.push(Sheet {
            nr: nr.clone(),
            name: blattname(&v.name),
            index: b.meta.revision.clone(),
            format,
            views,
            stand: Some(stand),
            ..Default::default()
        });
        return Ok(nr);
    }
    Err(format!("{} passt auch in Blattgröße A1 nicht. Bitte von Hand platzieren.", v.name))
}
fn vorhanden(s: &Sheets, q: &Source) -> bool {
    s.pages.iter().filter(|p| p.stand.is_some()).flat_map(|p| &p.views).any(|v| v.source == *q)
}
fn plansatz(doc: &Doc, b: &Book) -> Vec<Vorhaben> {
    let m = &b.meta;
    let mut out = Vec::new();
    let fach = |nur_lage: bool| -> Vec<Vorhaben> {
        let mut teil = Vec::new();
        for art in blattarten::BLATTARTEN.iter().filter(|a| !a.ausfuehrung && (a.name == "lageplan") == nur_lage) {
            for x in (art.angebot)(doc, b).into_iter().filter(|x| x.im_satz) {
                let q = Source::Fach(art.name.into(), x.objekt);
                teil.push(Vorhaben { kuerzel: art.kuerzel, name: q.label(m, b), quellen: vec![q] });
            }
        }
        teil
    };
    out.extend(fach(true));
    let weitere = fach(false);
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let leer = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix)).items.is_empty();
        if !leer {
            let q = Source::Plan(ix);
            out.push(Vorhaben { kuerzel: "A", name: q.label(m, b), quellen: vec![q] });
        }
    }
    if b.section.is_some_and(|a| a.valid()) {
        let q = Source::Section(b.house.as_ref().map_or(0, |h| h.datum.ground));
        let name = format!("{} A–A", m.t("Schnitt", "Sezione", "Section", "Coupe"));
        out.push(Vorhaben { kuerzel: "A", name, quellen: vec![q] });
    }
    out.push(Vorhaben {
        kuerzel: "A",
        name: m.t("Ansichten", "Prospetti", "Elevations", "Façades").into(),
        quellen: (0..4).map(Source::Elevation).collect(),
    });
    out.extend(weitere);
    out
}
fn abwicklung_von(doc: &Doc, b: &Book, raum: &str) -> R<Vorhaben> {
    let r = abwicklung::suchen(doc, b, raum)?;
    let q = Source::Fach(abwicklung::NAME.into(), r.key);
    Ok(Vorhaben { kuerzel: abwicklung::BLATTART.kuerzel, name: q.label(&b.meta, b), quellen: vec![q] })
}
/// PLN-16: Je Gegenstand ohne Werkblatt ein Blatt.
fn werkblaetter(doc: &Doc, b: &Book, s: &Sheets, auswahl: Auswahl, gegenstand: Option<&str>) -> R<Vec<Vorhaben>> {
    let art = auswahl.blattart();
    let blaetter = s.pages.iter().filter(|p| p.stand.is_some()).flat_map(|p| &p.views);
    let da: Vec<String> = blaetter
        .filter_map(|v| match &v.source {
            Source::Fach(name, objekt) if name == art.name => Some(objekt.clone()),
            _ => None,
        })
        .collect();
    let vorhaben = |objekt: String| {
        let q = Source::Fach(art.name.into(), objekt);
        Vorhaben { kuerzel: art.kuerzel, name: q.label(&b.meta, b), quellen: vec![q] }
    };
    Ok(fehlende(doc, b, auswahl, gegenstand, &da)?.into_iter().map(vorhaben).collect())
}

fn ergaenzen(doc: &Doc, b: &Book, s: &mut Sheets, vorhaben: Vec<Vorhaben>) -> R<String> {
    let offen: Vec<_> = vorhaben
        .into_iter()
        .filter_map(|mut v| {
            v.quellen.retain(|q| !vorhanden(s, q));
            (!v.quellen.is_empty()).then_some(v)
        })
        .collect();
    if offen.is_empty() {
        return Err("Diese Blätter gibt es schon. Nach Modelländerungen lassen sie sich nachführen.".into());
    }
    let nr = stand::festhalten(s, doc, b)?;
    let neu = offen.into_iter().map(|v| anlegen(doc, b, s, v, nr)).collect::<R<Vec<_>>>()?;
    let blaetter = if neu.len() == 1 { "Blatt" } else { "Blätter" };
    let mut text = format!("{} {blaetter} aus Modellstand {nr:02} abgeleitet · {}", neu.len(), neu.join(", "));
    let ohne_schnitt = !s.pages.iter().flat_map(|p| &p.views).any(|v| matches!(v.source, Source::Section(_)));
    if ohne_schnitt && b.section.is_none() {
        text.push_str(" · Für einen Schnitt zuerst die Schnittlinie A–A zeichnen.");
    }
    Ok(text)
}

fn nachfuehren(doc: &Doc, b: &Book, s: &mut Sheets, blaetter: &[String]) -> R<String> {
    let wahl: Vec<usize> = if blaetter.is_empty() {
        (0..s.pages.len()).filter(|&i| s.pages[i].stand.is_some()).collect()
    } else {
        let mut wahl = blaetter
            .iter()
            .map(|t| {
                s.pages
                    .iter()
                    .position(|p| p.nr.trim().eq_ignore_ascii_case(t.trim()))
                    .ok_or_else(|| format!("Das Blatt {} fehlt im Planbuch.", t.trim()))
            })
            .collect::<R<Vec<_>>>()?;
        wahl.sort_unstable();
        wahl.dedup();
        wahl
    };
    if wahl.is_empty() {
        return Err("Es gibt noch keine abgeleiteten Blätter.".into());
    }
    let mut geaendert = Vec::new();
    let mut vorher = Vec::new();
    for &i in &wahl {
        let l = layout::compose(doc, b, s, i)?;
        if s.pages[i].stand.is_none() || !l.veraltet.is_empty() || l.ohne_stand {
            geaendert.push(s.pages[i].nr.clone());
        }
        vorher.push(l.errors);
    }
    if geaendert.is_empty() {
        return Err("Die Blätter zeigen schon den heutigen Stand des Modells.".into());
    }
    let nr = stand::festhalten(s, doc, b)?;
    for &i in &wahl {
        s.pages[i].stand = Some(nr);
        for v in &mut s.pages[i].views {
            *v = stand::ansicht(v, b);
        }
    }
    let mut hinweise = Vec::new();
    for (&i, vorher) in wahl.iter().zip(&vorher) {
        super::ausfuehrungssatz::nachziehen(doc, b, s, i); // PLN-18
        let blatt = &s.pages[i];
        // Fehlt der Gegenstand, bleibt das Blatt auf seinem alten Stand.
        for v in &blatt.views {
            layout::groesse(doc, b, v, s)
                .map_err(|e| format!("{} · {} · {e} Ansicht vom Blatt nehmen oder Bauteil zurückholen.", blatt.nr, v.source.label(&b.meta, b)))?;
        }
        let l = layout::compose(doc, b, s, i)?;
        hinweise.extend(l.errors.into_iter().filter(|e| !vorher.contains(e)));
    }
    let was = if geaendert.len() == 1 { "Blatt" } else { "Blätter" };
    let mut text = format!("{} {was} auf Modellstand {nr:02} nachgeführt · {}", geaendert.len(), geaendert.join(", "));
    if !hinweise.is_empty() {
        text.push_str(&format!(" · Bitte prüfen: {}", hinweise.join(" ")));
    }
    Ok(text)
}

impl Auftrag {
    pub(crate) fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Planbuch unlesbar: {e}"))
    }
    /// Reine Fachoperation ohne Seiteneffekt.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, String)> {
        let mut s = book.sheets.clone();
        let text = match self {
            Self::Ableiten { raum } => {
                let mut v = plansatz(doc, book);
                if let Some(r) = raum {
                    v.push(abwicklung_von(doc, book, r)?);
                }
                ergaenzen(doc, book, &mut s, v)?
            }
            Self::Abwicklung { raum } => {
                let v = vec![abwicklung_von(doc, book, raum)?];
                ergaenzen(doc, book, &mut s, v)?
            }
            Self::Werkblaetter { auswahl, gegenstand } => {
                let v = werkblaetter(doc, book, &s, *auswahl, gegenstand.as_deref())?;
                ergaenzen(doc, book, &mut s, v)?
            }
            Self::Nachfuehren { blaetter } => nachfuehren(doc, book, &mut s, blaetter)?,
            Self::Aenderungstext { blatt, text } => {
                s.aenderung_setzen(blatt, text.trim())?;
                if s == book.sheets {
                    return Err("Dieser Kurztext steht schon am Blatt.".into());
                }
                format!("{} · Kurztext für die nächste Ausgabe gespeichert.", blatt.trim())
            }
            // PLN-18
            Self::Ausfuehrungssatz => super::ausfuehrungssatz::anlegen(doc, book, &mut s)?,
            Self::Ausfuehrungsblatt { zeichnung, gegenstand } => {
                super::ausfuehrungssatz::einzeln(doc, book, &mut s, zeichnung, gegenstand)?
            }
            Self::Blattformat { blatt, format, laenger } => {
                super::ausfuehrungssatz::blattformat(doc, book, &mut s, blatt, format.as_deref(), *laenger)?
            }
            Self::Plankopf { bauherrschaft, gezeichnet, hinweise } => {
                super::ausfuehrungssatz::plankopf(&mut s, bauherrschaft.as_deref(), gezeichnet.as_deref(), hinweise.as_deref())?
            }
        };
        super::ausfuehrungssatz::planliste_nachziehen(doc, book, &mut s); // PLN-18
        s.aufraeumen();
        s.validate()?;
        let mut neu = book.clone();
        neu.sheets = s;
        Ok((neu, text))
    }
    /// Ein Schritt im Verlauf.
    pub(crate) fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        if p.sheets.pending() {
            return Err("Bitte zuerst die Änderungen am Planblatt abschließen.".into());
        }
        let (book, text) = self.anwenden(&p.doc, &p.book)?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        if p.sheets.open {
            p.sheets.neu_laden(&p.book.sheets);
        }
        Ok(text)
    }
}
impl Plan {
    /// Schlüssel des Raums an einem Ort, wie ihn „Abwicklung“ erwartet.
    pub(crate) fn raum_im_plansatz(&self, ix: usize, ort: Pt) -> Option<String> {
        let mut raeume = abwicklung::raeume(&self.doc, &self.book).into_iter();
        raeume.find(|r| r.ix == ix && crate::gelaende::contains_path(&r.raum.punkte, &[ort])).map(|r| r.key)
    }
    /// PLN-19: Leitet ein einzelnes Fachblatt ab, mit passendem Format.
    pub(crate) fn fachblatt_ableiten(&mut self, art: &'static blattarten::Blattart, objekt: &str) -> R<String> {
        let q = Source::Fach(art.name.into(), objekt.into());
        let v = Vorhaben { kuerzel: art.kuerzel, name: q.label(&self.book.meta, &self.book), quellen: vec![q] };
        let mut book = self.book.clone();
        let text = ergaenzen(&self.doc, &self.book, &mut book.sheets, vec![v])?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(text)
    }
    /// Öffnet das Planbuch auf einem Blatt.
    pub(crate) fn blatt_oeffnen(&mut self, nr: &str) -> R<()> {
        self.open_sheets();
        self.sheets.page = self.sheets.draft.pages.iter().position(|p| p.nr == nr).ok_or_else(|| format!("Das Blatt {nr} fehlt."))?;
        self.sheets.active = 0;
        Ok(())
    }
}
impl Editor {
    /// Zeigt nach einem Auftrag den Stand im Projekt.
    pub(super) fn neu_laden(&mut self, s: &Sheets) {
        self.start = s.clone();
        self.draft = s.clone();
        self.vorlage = s.clone();
        self.page = self.page.min(s.pages.len().saturating_sub(1));
        self.active = 0;
        self.first_point = None;
        self.addition = false;
        self.discard = false;
        self.review = None;
        self.abgleich = None;
    }
    /// Auftrag aus dem geöffneten Planbuch. Ungespeicherte Änderungen an den
    /// Blättern gehen in denselben Schritt ein.
    pub(super) fn auftrag(&mut self, p: &mut Plan, a: &Auftrag) -> R<String> {
        if p.book.sheets != self.start {
            return Err("Das Planbuch hat sich zwischenzeitlich geändert.".into());
        }
        let mut b = p.book.clone();
        // Das vorbereitete leere Blatt beim ersten Öffnen ist keine Eingabe.
        if self.draft != self.vorlage {
            b.sheets = self.draft.clone();
            b.sheets.kopf.ordnen(); // PLN-18
        }
        let erstes_neues = b.sheets.pages.len();
        let da: BTreeSet<String> = b.sheets.pages.iter().map(|p| p.nr.clone()).collect();
        let (b, text) = a.anwenden(&p.doc, &b)?;
        p.try_commit_all(p.doc.clone(), b, false)?;
        self.neu_laden(&p.book.sheets);
        if self.draft.pages.len() > erstes_neues {
            // PLN-18: Die Planliste kann vor früheren Blättern stehen.
            self.page = (0..self.draft.pages.len()).find(|i| !da.contains(&self.draft.pages[*i].nr)).unwrap_or(erstes_neues);
        }
        Ok(text)
    }
}

/// Welche Blätter veraltet sind. Je Bild wird höchstens ein Blatt geprüft,
/// damit ein großes Planbuch die Bedienung nicht aufhält.
#[derive(Default)]
pub(super) struct Lagen {
    epoche: Option<u64>,
    blaetter: Sheets,
    veraltet: Vec<Option<bool>>,
}
impl Lagen {
    /// `true`, solange noch Blätter zu prüfen sind.
    pub fn pruefen(&mut self, epoche: u64, doc: &Doc, b: &Book, s: &Sheets) -> bool {
        if self.epoche != Some(epoche) || self.blaetter != *s {
            self.epoche = Some(epoche);
            self.blaetter = s.clone();
            self.veraltet = s.pages.iter().map(|p| p.stand.is_none().then_some(false)).collect();
        }
        if let Some(i) = self.veraltet.iter().position(Option::is_none) {
            let alt = layout::compose(doc, b, s, i).is_ok_and(|l| !l.veraltet.is_empty() || l.ohne_stand);
            self.veraltet[i] = Some(alt);
        }
        self.veraltet.contains(&None)
    }
    pub fn veraltet(&self, i: usize) -> bool {
        self.veraltet.get(i).copied().flatten().unwrap_or(false)
    }
    pub fn anzahl(&self) -> usize {
        self.veraltet.iter().filter(|v| **v == Some(true)).count()
    }
}
