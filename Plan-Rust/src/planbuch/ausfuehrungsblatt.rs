//! PLN-18 · Blattaufbau der Ausführungspläne: Rahmen mit Heftrand und
//! Faltmarken, Plankopf unten rechts und darüber eine Spalte mit Legende,
//! Aufbauten, Hinweisen, Übersicht und Revisionen.
//!
//! Die Freigabe zur Ausführung steht als [`Vermerk`] am Blatt. Sie gilt nur für
//! den Inhalt, den eine Person gesehen hat. Danach ist das Blatt wieder offen.
use super::blattangaben::{Aufbau, Blattangaben, Gruppe, Legende, MUSTERFELD};
use super::format::{Papier, HEFTRAND, PLANKOPF, RAND};
use super::*;
use crate::ausfuehrung::Schreibweise;
use crate::planblatt::width;
use std::collections::BTreeMap;

const SCHWARZ: u32 = 0x172b3b;
const GRAU: u32 = 0x526775;
const LINIE: u32 = 0x8fa3ad;
const WARNUNG: u32 = 0xb43d31;
/// Kleinste Schrift auf einem Ausführungsblatt.
pub(super) const SCHRIFT: f32 = 2.;
const TEXT: f32 = 2.5;
/// Innenrand der rechten Spalte und Breite einer halben Spalte.
const INNEN: f32 = 4.;
const HALB: f32 = (PLANKOPF.x - 3. * INNEN) * 0.5;
const UEBERSICHT: f32 = 54.;
const REVISIONSZEILE: f32 = 5.;
/// Die eingebettete Schrift läuft etwas breiter als die Rechnung in
/// [`width`].
const LAUFWEITE: f32 = 1.08;

/// Blattaufbau eines Ausführungsplans. Ohne ihn bleibt ein Blatt der Entwurf
/// mit den bisherigen Formaten.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ausfuehrung {
    pub papier: Papier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freigabe: Option<Vermerk>,
}
/// Freigabe zur Ausführung durch eine Person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Vermerk {
    pub person: String,
    pub datum: String,
    pub index: String,
    /// Prüfsumme aus [`inhalt`].
    pub inhalt: String,
}
/// Angaben im Plankopf, die für alle Ausführungspläne gelten.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Kopfangaben {
    pub bauherrschaft: String,
    pub gezeichnet: String,
    /// Eigene Hinweise zusätzlich zu den allgemeinen.
    pub hinweise: Vec<String>,
}
impl Kopfangaben {
    pub fn ist_leer(&self) -> bool {
        *self == Self::default()
    }
    /// Leere Zeilen aus der Eingabe entfernen.
    pub fn ordnen(&mut self) {
        self.bauherrschaft = self.bauherrschaft.trim().into();
        self.gezeichnet = self.gezeichnet.trim().into();
        for h in &mut self.hinweise {
            *h = h.trim().into();
        }
        self.hinweise.retain(|h| !h.is_empty());
    }
    pub fn pruefen(&self) -> Result<(), String> {
        if !valid_text(&self.bauherrschaft, 80) || !valid_text(&self.gezeichnet, 40) {
            return Err("Bauherrschaft bis 80 und „Gezeichnet“ bis 40 Zeichen eingeben.".into());
        }
        if self.hinweise.len() > 8 || self.hinweise.iter().any(|h| h.trim().is_empty() || !valid_text(h, 200)) {
            return Err("Höchstens acht Hinweise mit je 200 Zeichen eingeben.".into());
        }
        Ok(())
    }
}

/// Stand eines Ausführungsblatts, wie er im Plankopf steht.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Status {
    /// Mit offenen Punkten nicht für die Baustelle.
    Vorabzug(usize),
    /// Ohne offene Punkte, aber von niemandem freigegeben.
    ZurPruefung,
    Freigegeben { person: String, datum: String },
}
/// Prüfsumme über alles, was eine Freigabe umfasst. `ansichten` sind die
/// Stempel der gezeichneten Ansichten.
pub(super) fn inhalt(kopf: &Kopfangaben, p: &Sheet, m: &Meta, ansichten: &[String]) -> String {
    let papier = p.ausfuehrung.as_ref().map(|a| a.papier);
    super::revision::digest(&((&p.nr, &p.name, &p.index, papier), ansichten, kopf, (&m.project, &m.code, m.lang)))
}
pub(super) fn status(kopf: &Kopfangaben, p: &Sheet, m: &Meta, ansichten: &[String], offen: usize) -> Status {
    let vermerk = p.ausfuehrung.as_ref().and_then(|a| a.freigabe.as_ref());
    match vermerk {
        _ if offen > 0 => Status::Vorabzug(offen),
        Some(v) if v.inhalt == inhalt(kopf, p, m, ansichten) => {
            Status::Freigegeben { person: v.person.clone(), datum: v.datum.clone() }
        }
        _ => Status::ZurPruefung,
    }
}

impl Source {
    /// Ausführungspläne bekommen von selbst den neuen Blattaufbau.
    pub(super) fn ausfuehrung(&self) -> bool {
        matches!(self, Self::Fach(art, _) if blattarten::finden(art).is_some_and(|a| a.ausfuehrung))
    }
}
impl Sheet {
    /// Papiergröße in Millimetern.
    pub(super) fn groesse(&self) -> Option<Vec2> {
        match &self.ausfuehrung {
            Some(a) => a.papier.gueltig().then(|| a.papier.groesse()),
            None => SIZES.get(self.format).map(|&(w, h)| vec2(w, h)),
        }
    }
    pub(super) fn formatname(&self) -> String {
        self.ausfuehrung.as_ref().map_or_else(|| format!("A{}", 3 - self.format.min(3)), |a| a.papier.name())
    }
}
pub(super) fn pruefen(p: &Sheet) -> bool {
    p.ausfuehrung.as_ref().is_none_or(|a| {
        a.papier.gueltig()
            && a.freigabe.as_ref().is_none_or(|v| {
                super::fassung::Freigabe::neu(&v.person).is_ok()
                    && crate::ausgabe::date_ok(&v.datum)
                    && valid_text(&v.index, 12)
                    && super::revision::hex(&v.inhalt)
            })
    })
}

/// Bricht einen Satz an Wortgrenzen um.
fn umbruch(t: &str, groesse: f32, breite: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for wort in t.split_whitespace() {
        if let Some(z) = out.last_mut() {
            let neu = format!("{z} {wort}");
            if width(&neu, groesse, false) * LAUFWEITE <= breite {
                *z = neu;
                continue;
            }
        }
        out.push(wort.to_owned());
    }
    out
}
/// Fügt Angaben mehrerer Ansichten zusammen. Jede Zeile steht einmal.
pub(super) fn zusammen<'a>(alle: impl Iterator<Item = &'a Blattangaben>) -> (Vec<Legende>, Vec<Aufbau>) {
    let mut legende = BTreeMap::new();
    let mut aufbauten = BTreeMap::new();
    for a in alle {
        for l in &a.legende {
            legende.entry((l.gruppe, l.schluessel.clone())).or_insert_with(|| l.clone());
        }
        for x in &a.aufbauten {
            aufbauten.entry(x.kuerzel.clone()).or_insert_with(|| x.clone());
        }
    }
    (legende.into_values().collect(), aufbauten.into_values().collect())
}

/// Laufende Schreibposition in der rechten Spalte.
struct Spalte {
    d: Drawing,
    y: f32,
    platz: f32,
    /// Es blieb etwas übrig, das nicht mehr passt.
    voll: bool,
}
impl Spalte {
    fn titel(&mut self, t: &str) -> bool {
        if self.y + 14. > self.platz {
            self.voll = true;
            return false;
        }
        if self.y > 0. {
            self.d.line(pos2(0., self.y), pos2(PLANKOPF.x, self.y), 0.18, LINIE);
        }
        self.d.text(INNEN, self.y + 4.5, t, 3.5, SCHWARZ, true, -1);
        self.y += 9.;
        true
    }
    /// Stücke in zwei Halbspalten, die linke zuerst. Passt eines nicht mehr,
    /// entfallen auch alle danach.
    fn zweispaltig(&mut self, stuecke: Vec<(Drawing, f32)>) {
        let gesamt: f32 = stuecke.iter().map(|s| s.1).sum();
        let groesstes = stuecke.iter().map(|s| s.1).fold(0., f32::max);
        // Kleinste Höhe, mit der alles in zwei Spalten passt.
        let passt = |h: f32| {
            let (mut spalte, mut y) = (0, 0f32);
            for (_, hoch) in &stuecke {
                if y + hoch > h + 1e-3 {
                    spalte += 1;
                    y = 0.;
                }
                y += hoch;
            }
            spalte < 2
        };
        let mut hoehe = (gesamt * 0.5).max(groesstes);
        while !passt(hoehe) {
            hoehe += 0.5;
        }
        let hoehe = hoehe.min((self.platz - self.y).max(0.));
        let (mut spalte, mut y, mut unten) = (0, 0f32, 0f32);
        for (mut d, hoch) in stuecke {
            if y + hoch > hoehe + 1e-3 {
                spalte += 1;
                y = 0.;
            }
            if spalte > 1 || hoch > hoehe + 1e-3 {
                self.voll = true;
                break;
            }
            d.translate(vec2(INNEN + spalte as f32 * (HALB + INNEN), self.y + y));
            self.d.marks.append(&mut d.marks);
            y += hoch;
            unten = unten.max(y);
        }
        self.y += unten + 3.;
    }
    fn zeilen(&mut self, texte: &[String]) {
        let zeilen = texte.iter().flat_map(|t| {
            umbruch(t, TEXT, PLANKOPF.x - 2. * INNEN - 4.).into_iter().enumerate().map(|(i, z)| (i == 0, z)).collect::<Vec<_>>()
        });
        for (erste, z) in zeilen {
            if self.y + 4.2 > self.platz {
                self.voll = true;
                return;
            }
            if erste {
                self.d.text(INNEN, self.y + 2., "–", TEXT, SCHWARZ, false, -1);
            }
            self.d.text(INNEN + 4., self.y + 2., z, TEXT, SCHWARZ, false, -1);
            self.y += 4.2;
        }
        self.y += 3.;
    }
}
fn legendenzeile(l: &Legende) -> (Drawing, f32) {
    let mut d = l.muster.clone().unwrap_or_default();
    let (x, hoch) = if l.gruppe == Gruppe::Kuerzel {
        d.text(0., 2.2, &l.schluessel, TEXT, SCHWARZ, true, -1);
        ((width(&l.schluessel, TEXT, true) * LAUFWEITE + 2.).max(17.), 4.4)
    } else {
        (MUSTERFELD[0] + 3., MUSTERFELD[1] + 2.)
    };
    let zeilen = umbruch(&l.text, TEXT, HALB - x);
    let mitte = if l.gruppe == Gruppe::Kuerzel { 2.2 } else { MUSTERFELD[1] * 0.5 };
    // Zwei Zeilen stehen mittig neben dem Muster.
    let start = if l.gruppe == Gruppe::Kuerzel { mitte } else { mitte - 1.6 * (zeilen.len().saturating_sub(1)) as f32 };
    for (i, z) in zeilen.iter().enumerate() {
        d.text(x, start + 3.4 * i as f32, z, TEXT, SCHWARZ, false, -1);
    }
    (d, hoch + 3.4 * zeilen.len().saturating_sub(1) as f32)
}
fn aufbaublock(a: &Aufbau, m: &Meta, zahlen: usize) -> (Drawing, f32) {
    let mut d = Drawing::default();
    // Dicken in Millimetern, halbe Millimeter mit Komma.
    let mm = |v: f64| {
        let v = (v * 10_000.).round() / 10.;
        blattarten::zahl(v, usize::from((v - v.round()).abs() > 0.05), zahlen)
    };
    let kopf = width(&a.kuerzel, TEXT, true) * LAUFWEITE + 2.5;
    d.text(0., 2.2, &a.kuerzel, TEXT, SCHWARZ, true, -1);
    let gesamt = a.schichten.iter().map(|s| s.dicke).sum::<Option<f64>>().filter(|_| !a.schichten.is_empty());
    let rechts = gesamt.map_or_else(|| m.t("offen", "da definire", "open", "ouvert").to_owned(), |g| format!("{} mm", mm(g)));
    let platz = HALB - kopf - width(&rechts, TEXT, true) * LAUFWEITE - 2.;
    d.field(kopf, 2.2, &a.name, TEXT, platz / LAUFWEITE, true);
    d.text(HALB, 2.2, rechts, TEXT, if gesamt.is_some() { SCHWARZ } else { WARNUNG }, true, 1);
    let mut y = 4.6;
    d.line(pos2(0., y - 0.4), pos2(HALB, y - 0.4), 0.13, LINIE);
    for s in &a.schichten {
        let (t, farbe) = match s.dicke {
            Some(v) => (mm(v), SCHWARZ),
            None => (m.t("offen", "da definire", "open", "ouvert").to_owned(), WARNUNG),
        };
        d.text(HALB, y + 1.8, t, TEXT, farbe, false, 1);
        for z in umbruch(&s.name, TEXT, HALB - 16.) {
            d.text(2., y + 1.8, z, TEXT, SCHWARZ, false, -1);
            y += 3.6;
        }
    }
    (d, y + 2.5)
}
fn allgemeine_hinweise(m: &Meta) -> [String; 3] {
    [
        m.t(
            "Es gelten die geschriebenen Maße. Nicht aus dem Plan abgreifen.",
            "Valgono le quote scritte. Non misurare dal disegno.",
            "Written dimensions apply. Do not scale from the drawing.",
            "Les cotes écrites font foi. Ne pas mesurer sur le plan.",
        ),
        m.t(
            "Maße vor der Ausführung am Bau prüfen. Abweichungen sofort der Bauleitung melden.",
            "Verificare le quote in cantiere prima dell'esecuzione. Segnalare subito le differenze alla direzione lavori.",
            "Check dimensions on site before work starts. Report deviations to the site manager at once.",
            "Vérifier les cotes sur place avant l'exécution. Signaler tout écart à la direction des travaux.",
        ),
        m.t(
            "Gültig ist nur der letzte Index aus der Planliste.",
            "È valido solo l'ultimo indice dell'elenco elaborati.",
            "Only the latest revision in the drawing list is valid.",
            "Seul le dernier indice de la liste des plans est valable.",
        ),
    ]
    .map(str::to_owned)
}
/// Inhalt der rechten Spalte auf `platz` mm Höhe. `true`, wenn alles passt.
fn spalteninhalt(angaben: &[Blattangaben], kopf: &Kopfangaben, masse: Schreibweise, m: &Meta, zahlen: usize, platz: f32) -> (Drawing, bool) {
    let (legende, aufbauten) = zusammen(angaben.iter());
    let mut s = Spalte { d: Drawing::default(), y: 0., platz, voll: false };
    // Hinweise stehen zuerst, sie gelten auf jedem Blatt.
    let mut hinweise: Vec<String> = Vec::new();
    if angaben.iter().any(|a| !a.ketten.is_empty()) {
        hinweise.push(format!("{}.", masse.hinweis()));
    }
    hinweise.extend(allgemeine_hinweise(m));
    hinweise.extend(kopf.hinweise.iter().cloned());
    if s.titel(m.t("Hinweise", "Note", "Notes", "Remarques")) {
        s.zeilen(&hinweise);
    }
    if !legende.is_empty() && s.titel(m.t("Legende", "Legenda", "Legend", "Légende")) {
        let (kuerzel, muster): (Vec<_>, Vec<_>) = legende.iter().partition(|l| l.gruppe == Gruppe::Kuerzel);
        for teil in [muster, kuerzel] {
            if !teil.is_empty() {
                s.zweispaltig(teil.into_iter().map(legendenzeile).collect());
            }
        }
    }
    if !aufbauten.is_empty() && s.titel(m.t("Aufbauten, Dicken in mm", "Stratigrafie, spessori in mm", "Build-ups, thickness in mm", "Compositions, épaisseurs en mm")) {
        s.zweispaltig(aufbauten.iter().map(|a| aufbaublock(a, m, zahlen)).collect());
    }
    (s.d, !s.voll)
}
fn revisionshoehe(p: &Sheet) -> f32 {
    match p.revisionen.len().min(4) {
        0 => 0.,
        n => REVISIONSZEILE * (n + 1) as f32,
    }
}
/// Reicht die rechte Spalte für Legende und Aufbauten? Platz für eine erste
/// Revisionszeile ist eingerechnet.
pub(super) fn spalte_reicht(papier: Papier, angaben: &[Blattangaben], kopf: &Kopfangaben, masse: Schreibweise, m: &Meta) -> bool {
    let platz = papier.spalte().height() - UEBERSICHT - 2. * REVISIONSZEILE;
    spalteninhalt(angaben, kopf, masse, m, m.lang, platz).1
}

/// Alles, was Rahmen, Plankopf und Spalte brauchen.
pub(super) struct Rahmen<'a> {
    pub kopf: &'a Kopfangaben,
    pub p: &'a Sheet,
    pub papier: Papier,
    pub m: &'a Meta,
    /// Modell, aus dem das Blatt gezeichnet ist.
    pub doc: &'a Doc,
    pub b: &'a Book,
    pub zahlen: usize,
    pub datum: usize,
    pub angaben: &'a [Blattangaben],
    /// Quellen in der Reihenfolge der Angaben.
    pub quellen: Vec<(&'a Source, u32)>,
    pub status: Status,
    pub veraltet: bool,
}
impl Rahmen<'_> {
    fn t(&self, de: &'static str, it: &'static str, en: &'static str, fr: &'static str) -> &'static str {
        self.m.t(de, it, en, fr)
    }
    pub fn nur_quellen(&self) -> Vec<&Source> {
        self.quellen.iter().map(|q| q.0).collect()
    }
    /// Zeigt das Blatt eine Aufsicht, die einen Nordpfeil braucht?
    fn aufsicht(&self) -> bool {
        aufsicht(&self.nur_quellen(), self.angaben)
    }
    /// Legende, Hinweise und Aufbauten über Übersicht und Revisionen. `false`,
    /// wenn die Spalte nicht alles fasst.
    fn inhalt(&self) -> (Drawing, bool) {
        let platz = self.papier.spalte().height() - revisionshoehe(self.p) - UEBERSICHT;
        spalteninhalt(self.angaben, self.kopf, self.b.ausfuehrung.schreibweise, self.m, self.zahlen, platz)
    }
    pub fn spalte_reicht(&self) -> bool {
        self.inhalt().1
    }
    /// Zeichnet alles außerhalb der Zeichenfläche.
    pub fn zeichnen(&self, d: &mut Drawing) {
        let g = self.papier.groesse();
        d.border(Rect::from_min_size(Pos2::ZERO, g), LINIE, 0.13);
        d.border(self.papier.rahmen(), SCHWARZ, 0.5);
        self.faltmarken(d);
        let spalte = self.papier.spalte();
        d.line(spalte.left_top(), self.papier.plankopf().left_bottom(), 0.35, SCHWARZ);
        self.plankopf(d);

        let mut unten = spalte.bottom();
        let hoch = revisionshoehe(self.p);
        if hoch > 0. {
            self.revisionen(d, Rect::from_min_max(pos2(spalte.left(), unten - hoch), pos2(spalte.right(), unten)));
            unten -= hoch;
        }
        let feld = Rect::from_min_max(pos2(spalte.left(), unten - UEBERSICHT), pos2(spalte.right(), unten));
        d.line(feld.left_top(), feld.right_top(), 0.25, SCHWARZ);
        super::uebersicht::zeichnen(d, feld, self.doc, self.b, self.m, &self.nur_quellen(), self.angaben);
        let mut inhalt = self.inhalt().0;
        inhalt.translate(spalte.min.to_vec2());
        d.marks.append(&mut inhalt.marks);
    }
    /// Kurze Striche am Blattrand, wo gefaltet wird.
    fn faltmarken(&self, d: &mut Drawing) {
        let g = self.papier.groesse();
        const LANG: f32 = 6.;
        for x in self.papier.falten_x() {
            d.line(pos2(x, 0.), pos2(x, LANG), 0.18, SCHWARZ);
            d.line(pos2(x, g.y - LANG), pos2(x, g.y), 0.18, SCHWARZ);
        }
        for y in self.papier.falten_y() {
            d.line(pos2(0., y), pos2(LANG, y), 0.18, SCHWARZ);
            d.line(pos2(g.x - LANG, y), pos2(g.x, y), 0.18, SCHWARZ);
        }
        // Mitte des untersten Felds für die Lochung im Heftrand.
        let y = g.y - 148.5;
        d.line(pos2(LANG, y), pos2(HEFTRAND - RAND, y), 0.18, LINIE);
    }
    fn zelle(&self, d: &mut Drawing, r: Rect, name: &str, wert: &str, groesse: f32, fett: bool) {
        d.text(r.left() + 2., r.top() + 2.6, name, SCHRIFT, GRAU, false, -1);
        let y = r.bottom() - (r.height() - 4.) * 0.5;
        if wert.is_empty() {
            d.text(r.left() + 2., y, self.t("offen", "da definire", "open", "ouvert"), groesse.min(3.), WARNUNG, true, -1);
        } else {
            d.field(r.left() + 2., y, wert, groesse, (r.width() - 4.) / LAUFWEITE, fett);
        }
    }
    fn plankopf(&self, d: &mut Drawing) {
        let k = self.papier.plankopf();
        d.line(k.left_top(), k.right_top(), 0.5, SCHWARZ);
        let (p, m) = (self.p, self.m);
        // Reihen von oben: Höhe und Teilungen in mm ab linker Kante.
        let reihen: [(f32, &[f32]); 7] = [
            (14., &[]),
            (11., &[]),
            (18., &[]),
            (11., &[84., 132.]),
            (11., &[60., 120.]),
            (20., &[150.]),
            (20., &[60., 90.]),
        ];
        let mut felder: Vec<Vec<Rect>> = Vec::new();
        let mut y = k.top();
        for (i, (hoch, teile)) in reihen.iter().enumerate() {
            if i > 0 {
                d.line(pos2(k.left(), y), pos2(k.right(), y), 0.18, SCHWARZ);
            }
            let mut kanten = vec![k.left()];
            kanten.extend(teile.iter().map(|x| k.left() + x));
            kanten.push(k.right());
            for x in &kanten[1..kanten.len() - 1] {
                d.line(pos2(*x, y), pos2(*x, y + hoch), 0.18, SCHWARZ);
            }
            felder.push(kanten.windows(2).map(|x| Rect::from_min_max(pos2(x[0], y), pos2(x[1], y + hoch))).collect());
            y += hoch;
        }
        let projekt = format!("{}   ·   {}", m.project, m.code);
        self.zelle(d, felder[0][0], self.t("Projekt", "Progetto", "Project", "Projet"), &projekt, 4., true);
        self.zelle(d, felder[1][0], self.t("Bauherrschaft", "Committente", "Client", "Maître d'ouvrage"), self.kopf.bauherrschaft.trim(), 3., false);
        self.zelle(d, felder[2][0], self.t("Planinhalt", "Contenuto", "Drawing title", "Contenu"), &p.name, 5., true);

        let art = self.t("Ausführungsplan", "Progetto esecutivo", "Construction drawing", "Plan d'exécution");
        self.zelle(d, felder[3][0], self.t("Planart", "Tipo", "Type", "Type"), art, 3., false);
        self.zelle(d, felder[3][1], self.t("Maßstab", "Scala", "Scale", "Échelle"), &self.massstab(), 3.5, true);
        self.zelle(d, felder[3][2], self.t("Format", "Formato", "Size", "Format"), &p.formatname(), 3., false);

        let (datum, geprueft) = match &self.status {
            Status::Freigegeben { person, datum } => (datum.as_str(), person.as_str()),
            _ => (m.date.as_str(), p.revisionen.last().filter(|r| r.index == p.index).map_or("–", |r| r.geprueft.as_str())),
        };
        self.zelle(d, felder[4][0], self.t("Gezeichnet", "Disegnato", "Drawn", "Dessiné"), gezeichnet(self.kopf, m), 3., false);
        self.zelle(d, felder[4][1], self.t("Geprüft", "Verificato", "Checked", "Vérifié"), geprueft, 3., false);
        self.zelle(d, felder[4][2], self.t("Datum", "Data", "Date", "Date"), &super::sprache::datum(datum, self.datum), 3., false);

        self.hoehenbezug(d, felder[5][0]);
        let nord = felder[5][1];
        match self.b.analysis.nordwinkel().filter(|_| self.aufsicht()) {
            Some(w) => super::lageplan::nordpfeil(d, pos2(nord.center().x, nord.top() + 12.), w),
            None if self.aufsicht() => self.zelle(d, nord, self.t("Norden", "Nord", "North", "Nord"), "", 3., false),
            None => {}
        }

        self.zelle(d, felder[6][0], self.t("Plannummer", "Numero", "Drawing no.", "Numéro"), &p.nr, 7., true);
        self.zelle(d, felder[6][1], self.t("Index", "Indice", "Revision", "Indice"), &p.index, 7., true);
        self.stempel(d, felder[6][2]);
    }
    fn massstab(&self) -> String {
        let mut alle: Vec<u32> = self.quellen.iter().filter(|q| !super::planliste::ohne_massstab(q.0)).map(|q| q.1).collect();
        alle.sort_unstable();
        alle.dedup();
        match &alle[..] {
            [] => self.t("ohne", "senza", "none", "sans").to_owned(),
            x => x.iter().map(|m| format!("1:{m}")).collect::<Vec<_>>().join(", "),
        }
    }
    fn hoehenbezug(&self, d: &mut Drawing, r: Rect) {
        let null = self.b.site.projektnull();
        let (x, y) = (r.left() + 2., r.top());
        d.text(x, y + 2.6, self.t("Höhenbezug", "Riferimento quote", "Level datum", "Niveau de référence"), SCHRIFT, GRAU, false, -1);
        let ebene = self.b.house.as_ref().map_or(0, |h| h.datum.ground);
        let kote = blattarten::kote(0., self.zahlen);
        let boden = self.t("OK Fertigfußboden", "pavimento finito", "finished floor level", "sol fini");
        d.field(x, y + 8.5, &format!("{kote} = {boden} {}", self.b.level_label(ebene, self.m.lang, false)), 3., (r.width() - 4.) / LAUFWEITE, true);
        if null.abs() > 1e-9 {
            let einheit = self.t("m absolut", "m assoluti", "m absolute", "m absolu");
            d.field(x, y + 14.5, &format!("{kote} = {} {einheit}", blattarten::zahl(null, 2, self.zahlen)), 3., (r.width() - 4.) / LAUFWEITE, false);
        } else {
            let t = self.t("Absolute Höhe offen", "Quota assoluta da definire", "Absolute level open", "Niveau absolu ouvert");
            d.text(x, y + 14.5, t, TEXT, WARNUNG, false, -1);
        }
    }
    fn stempel(&self, d: &mut Drawing, r: Rect) {
        let nicht_bauen = self.t("Nicht bauen", "Non costruire", "Do not build", "Ne pas construire");
        let (titel, farbe, zeile) = match &self.status {
            _ if self.veraltet => (self.t("VERALTET", "SUPERATA", "OUT OF DATE", "PÉRIMÉ"), WARNUNG, nicht_bauen.to_owned()),
            Status::Vorabzug(n) => (
                self.t("VORABZUG", "NON ESECUTIVO", "PRELIMINARY", "PRÉLIMINAIRE"),
                WARNUNG,
                format!(
                    "{n} {}   ·   {nicht_bauen}",
                    if *n == 1 {
                        self.t("offener Punkt", "punto aperto", "open item", "point ouvert")
                    } else {
                        self.t("offene Punkte", "punti aperti", "open items", "points ouverts")
                    }
                ),
            ),
            Status::ZurPruefung => (
                self.t("ZUR PRÜFUNG", "IN VERIFICA", "FOR REVIEW", "À VÉRIFIER"),
                SCHWARZ,
                self.t("Noch nicht freigegeben", "Non ancora approvato", "Not yet approved", "Pas encore approuvé").to_owned(),
            ),
            Status::Freigegeben { person, datum } => (
                self.t("FREIGEGEBEN", "APPROVATO", "APPROVED", "APPROUVÉ"),
                SCHWARZ,
                format!("{person}   ·   {}", super::sprache::datum(datum, self.datum)),
            ),
        };
        d.border(r.shrink(2.), farbe, 0.5);
        let breite = (r.width() - 8.) / LAUFWEITE;
        let size = 6f32.min(breite * 6. / width(titel, 6., true));
        d.text(r.center().x, r.top() + 8., titel, size, farbe, true, 0);
        d.field(r.left() + 4., r.top() + 14.5, &zeile, TEXT, breite, false);
    }
    /// Kopfzeile und die letzten vier Ausgaben, die neueste oben.
    fn revisionen(&self, d: &mut Drawing, r: Rect) {
        const TEILE: [f32; 4] = [0., 14., 36., 134.];
        d.line(r.left_top(), r.right_top(), 0.25, SCHWARZ);
        for x in &TEILE[1..] {
            d.line(pos2(r.left() + x, r.top()), pos2(r.left() + x, r.bottom()), 0.13, LINIE);
        }
        let breit = |i: usize| (TEILE.get(i + 1).copied().unwrap_or(PLANKOPF.x) - TEILE[i] - 3.) / LAUFWEITE;
        let mut zeile = |i: usize, texte: [&str; 4], fett: bool| {
            let y = r.top() + REVISIONSZEILE * i as f32;
            if i > 0 {
                d.line(pos2(r.left(), y), pos2(r.right(), y), 0.13, LINIE);
            }
            for (j, t) in texte.into_iter().enumerate() {
                d.field(r.left() + TEILE[j] + 1.5, y + REVISIONSZEILE * 0.5, t, TEXT, breit(j), fett || j == 0);
            }
        };
        zeile(
            0,
            [
                self.t("Index", "Indice", "Rev.", "Indice"),
                self.t("Datum", "Data", "Date", "Date"),
                self.t("Änderung", "Modifica", "Change", "Modification"),
                self.t("Geprüft", "Verificato", "Checked", "Vérifié"),
            ],
            true,
        );
        for (i, x) in self.p.revisionen.iter().rev().take(4).enumerate() {
            let datum = super::sprache::datum(&x.datum, self.datum);
            zeile(i + 1, [x.index.as_str(), datum.as_str(), x.text.as_str(), x.geprueft.as_str()], false);
        }
    }
}
pub(super) fn aufsicht(quellen: &[&Source], angaben: &[Blattangaben]) -> bool {
    angaben.iter().any(|a| a.grundriss.is_some()) || quellen.iter().any(|q| matches!(q, Source::Plan(_)))
}
/// Wer gezeichnet hat. Ohne eigene Angabe gilt das Kürzel aus den Projektdaten.
pub(super) fn gezeichnet<'a>(kopf: &'a Kopfangaben, m: &'a Meta) -> &'a str {
    let eigen = kopf.gezeichnet.trim();
    if eigen.is_empty() { Some(m.author.trim()).filter(|a| *a != "–").unwrap_or_default() } else { eigen }
}
