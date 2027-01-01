//! KI-16 · Ausführungspläne als Quelle der Offenliste.
//!
//! Geprüft wird mit der Prüfung vor der Ausgabe aus PLN-18, einmal am heutigen
//! Modell und einmal am Stand, den das Blatt zeigt. Daraus folgt:
//!
//! - Ein Blatt mit offenen Punkten oder Fehlern hat mindestens einen Eintrag,
//!   der es sperrt. Ein Blatt ohne Punkte hat keinen.
//! - Ist eine Angabe im Modell ergänzt und das Blatt noch alt, fehlt nur noch
//!   das Nachführen.
//!
//! Fehlt ein Blatt des Plansatzes, prüft die Liste seine Zeichnung trotzdem.
//! So stehen die nötigen Angaben schon vor dem ersten Blatt fest.
use super::ausfuehrungsblatt::Status;
use super::blattangaben::{Befund, Befundart, Blattangaben, Ziel as Stelle};
use super::layout::{self, Marken};
use super::vorpruefung::{self, ENTWURF, MASS_OFFEN, PLANKOPF};
use super::*;
use crate::ausfuehrung::{geruest, oeffnung, raumflaechen, rohbau::Rohbau, werkblatt::typen};
use crate::mitrechnung::Abbruch;
use crate::offenliste::{schluessel, Angabe, Blatt, Entscheidung, Lage, Rolle, Ziel};
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

/// Gleichzeitig gezeichnete Blätter. Der Rest der Kerne bleibt der Oberfläche
/// und den mitlaufenden Berechnungen.
const FAEDEN: usize = 4;
/// Reserve für tief verschachtelte Geometrie wie in der Mitrechnung.
const STAPEL: usize = 8 << 20;

impl Sheets {
    /// Liegt ein Blatt mit dieser Nummer im Planbuch?
    pub(crate) fn hat(&self, nr: &str) -> bool {
        self.pages.iter().any(|p| p.nr == nr)
    }
}

/// Prüfergebnis am festgehaltenen Stand. Es ändert sich nur mit dem Blatt.
struct Fest {
    punkte: Vec<String>,
    fehler: Vec<String>,
    bilder: Vec<String>,
    freigegeben: bool,
}
struct Teil {
    blatt: Blatt,
    angaben: Vec<Angabe>,
}
/// Geprüfte Blätter des letzten Laufs.
#[derive(Default)]
pub(crate) struct Speicher {
    fest: BTreeMap<String, Arc<Fest>>,
    teile: BTreeMap<String, Arc<Teil>>,
    /// Im letzten Lauf neu geprüfte und wiederverwendete Blätter.
    pub neu: usize,
    pub gleich: usize,
}

/// Ein Blatt des Plansatzes, vorhanden oder nicht.
struct Auftrag {
    kennung: String,
    /// Prüfsumme aller Eingaben außer dem Modell.
    summe: String,
    art: Art,
}
enum Art {
    Vorhanden(usize),
    Fehlt(View),
}

/// Kennung der Zeichnung. Sie übersteht eine neue Blattnummer.
fn quelle(v: &View) -> String {
    match &v.source {
        Source::Fach(art, objekt) if objekt.is_empty() => art.clone(),
        // Hinter dem Strichpunkt steht die Prüfzahl der Maße.
        Source::Fach(art, objekt) if art == "fensterblatt" || art == "tuerblatt" => {
            format!("{art}/{}", objekt.rsplit_once(';').map_or(objekt.as_str(), |x| x.0))
        }
        Source::Fach(art, objekt) if objekt.len() > 60 => format!("{art}/{}", schluessel::text(objekt)),
        Source::Fach(art, objekt) => format!("{art}/{objekt}"),
        Source::Plan(_) => format!("grundriss/{}", v.token),
        Source::Section(_) => format!("schnitt/{}", v.token),
        Source::Elevation(i) => format!("ansicht/{i}"),
        Source::Detail(_, i) => format!("detail/{}/{i}", v.token),
        Source::Liste(l) => format!("liste/{}", schluessel::text(&format!("{l:?}"))),
    }
}

/// Was die Zeichnung heute zeigt. Ein Fensterblatt gehört zu seiner Öffnung,
/// auch wenn deren Maße sich seit dem Anlegen geändert haben.
pub(super) fn heutige(doc: &Doc, b: &Book, q: &Source) -> Source {
    let Source::Fach(art, objekt) = q else { return q.clone() };
    let typ = match art.as_str() {
        "fensterblatt" => typen::Art::Fenster,
        "tuerblatt" => typen::Art::Tuer,
        _ => return q.clone(),
    };
    let da = typen::aufloesen(doc, b, typ, objekt);
    Source::Fach(art.clone(), da.map_or_else(|_| objekt.clone(), |g| g.objekt()))
}

fn auftraege(doc: &Doc, b: &Book) -> Vec<Auftrag> {
    let s = &b.sheets;
    // Alles, was außer Modell und Blatt auf einer Zeichnung steht.
    let nummern: Vec<_> = s.pages.iter().map(|p| (&p.nr, p.views.iter().map(|v| &v.source).collect::<Vec<_>>())).collect();
    let gemeinsam = revision::digest(&(&s.kopf, s.terms, s.secondary, s.numbers, s.dates, &b.meta, nummern));
    let mut out = Vec::new();
    let mut da: BTreeMap<String, usize> = BTreeMap::new();
    for (i, p) in s.pages.iter().enumerate().filter(|(_, p)| p.ausfuehrung.is_some()) {
        let mut kennung = p.views.first().map_or_else(|| "leer".into(), quelle);
        let n = da.entry(kennung.clone()).or_default();
        *n += 1;
        if *n > 1 {
            kennung = format!("{kennung}#{n}");
        }
        // Die Planliste zeigt auch Index und Ausgaben der übrigen Blätter.
        let liste = if planliste::auf(p) { planliste::inhalt(s) } else { String::new() };
        let stand = p.stand.and_then(|nr| s.staende.iter().find(|x| x.nr == nr)).map(|x| &x.sha256);
        out.push(Auftrag { kennung, summe: revision::digest(&(&gemeinsam, p, liste, stand)), art: Art::Vorhanden(i) });
    }
    let plaene = s.pages.iter().filter(|p| p.ausfuehrung.is_some());
    let vorhanden: Vec<Source> = plaene.flat_map(|p| &p.views).map(|v| heutige(doc, b, &v.source)).collect();
    for a in blattarten::BLATTARTEN.iter().filter(|a| a.ausfuehrung) {
        for x in (a.angebot)(doc, b).into_iter().filter(|x| x.im_satz) {
            let q = Source::Fach(a.name.into(), x.objekt);
            if vorhanden.contains(&q) {
                continue;
            }
            let v = View::new(q, b, 0., 0., x.massstab);
            out.push(Auftrag { kennung: quelle(&v), summe: revision::digest(&(&gemeinsam, &v)), art: Art::Fehlt(v) });
        }
    }
    out
}

/// Satz des Fundamentplans zur selben Angabe wie im Plankopf.
const HOEHE_OFFEN: &str = "Absolute Höhe von ±0,00 nicht eingetragen.";
/// Satz ohne vorangestellte Kennung wie „DB-01: “.
fn ohne_vorn(t: &str) -> &str {
    t.split_once(": ").filter(|(v, _)| schluessel::mit_zahl(v)).map_or(t, |(_, r)| r)
}

/// Satz eines Boden- oder Deckenplans, der Räume aufzählt.
struct Raumsatz {
    satz: &'static str,
    key: &'static str,
    was: &'static str,
    rolle: Rolle,
    /// Trennt Räume mit gleichem Namen.
    gilt: fn(&raumflaechen::Raum) -> bool,
}
fn ohne_boden(r: &raumflaechen::Raum) -> bool {
    r.boden.stuecke.is_empty()
}
fn mit_boden(r: &raumflaechen::Raum) -> bool {
    !ohne_boden(r)
}
const fn raumsatz(satz: &'static str, key: &'static str, was: &'static str, rolle: Rolle, gilt: fn(&raumflaechen::Raum) -> bool) -> Raumsatz {
    Raumsatz { satz, key, was, rolle, gilt }
}
static RAUMSAETZE: [Raumsatz; 9] = [
    raumsatz("Belag und Verlegung offen: ", "belag", "Belag und Verlegung festlegen.", Rolle::Ausbau, |r| r.boden.offen_m2() > 0.),
    raumsatz("Lichte Höhe ab Vorgabe des Geschosses, Fußboden offen: ", "belag", "Belag und Verlegung festlegen.", Rolle::Ausbau, ohne_boden),
    raumsatz("Verlegerichtung offen: ", "verlegerichtung", "Verlegerichtung festlegen.", Rolle::Ausbau, mit_boden),
    raumsatz("Verband offen: ", "verband", "Verband des Belags festlegen.", Rolle::Ausbau, mit_boden),
    raumsatz("Keine Fugen angegeben: ", "fugen", "Fugen des Belags angeben.", Rolle::Ausbau, mit_boden),
    raumsatz("Keine Sockelleiste im Modell: ", "sockelleiste", "Sockelleiste festlegen.", Rolle::Ausbau, mit_boden),
    raumsatz("Deckenbekleidung offen: ", "deckenbekleidung", "Deckenbekleidung festlegen.", Rolle::Ausbau, |r| r.decke.offen_m2() > 0.),
    raumsatz("Keine Rohdecke im Modell über: ", "rohdecke", "Decke über dem Raum festlegen.", Rolle::Konstruktion, |r| r.unter_decke <= 0.99),
    raumsatz(
        "Die Deckenbekleidung liegt nicht ganz unter einer Rohdecke: ",
        "rohdecke",
        "Decke über dem Raum festlegen.",
        Rolle::Konstruktion,
        |r| r.unter_decke <= 0.99,
    ),
];
fn nummern(t: &str) -> BTreeSet<u32> {
    t.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// Übersetzt Prüfpunkte eines Blatts in Angaben.
struct Leser<'a> {
    doc: &'a Doc,
    b: &'a Book,
    kennung: &'a str,
    /// Blattnummer oder Name des fehlenden Blatts.
    nr: &'a str,
    /// Rolle für Angaben, die der Zeichner im Modell vermisst.
    rolle: Rolle,
    /// Geschoss, wenn das Blatt genau eines zeigt.
    geschoss: Option<usize>,
    flaechen: OnceCell<Option<raumflaechen::Geschoss>>,
    /// Schon vergebene Schlüssel aus Sätzen und ihr Text.
    saetze: BTreeMap<String, String>,
    out: Vec<Angabe>,
}
impl<'a> Leser<'a> {
    fn neu(doc: &'a Doc, b: &'a Book, kennung: &'a str, nr: &'a str, quellen: &[&Source]) -> Self {
        let geschoss = match quellen {
            // Boden- und Deckenplan kürzen die Kennung des Geschosses.
            [Source::Fach(_, objekt)] => geruest::geschoss(b, objekt).or_else(|| crate::ausfuehrung::ebene(b, objekt).ok()),
            _ => None,
        };
        Self { doc, b, kennung, nr, rolle: rolle(quellen), geschoss, flaechen: OnceCell::new(), saetze: BTreeMap::new(), out: Vec::new() }
    }
    fn eigen(&self, was: &str) -> String {
        format!("blatt/{}/{was}", self.kennung)
    }
    fn dazu(&mut self, a: Angabe) {
        let a = a.auf(self.nr);
        self.out.push(a);
    }
    /// Angabe, die nur dieses Blatt betrifft.
    fn blatt(&mut self, was: &str, ziel: Ziel, text: &str, fehlt: bool) {
        self.dazu(Angabe::wenn(self.eigen(was), Rolle::Plaene, ziel, text, fehlt));
    }
    /// Schlüssel aus einem Satz. Zwei verschiedene Sätze bekommen nie denselben.
    fn satz(&mut self, vorn: String, teil: &str, text: &str) -> String {
        let grund = format!("{vorn}/{}", schluessel::satz(teil));
        let mut key = grund.clone();
        let mut n = 1;
        while self.saetze.get(&key).is_some_and(|t| t != text) {
            n += 1;
            key = format!("{grund}#{n}");
        }
        self.saetze.insert(key.clone(), text.to_owned());
        key
    }
    /// Wände ohne Aufbau, in einem Geschoss oder im ganzen Haus.
    fn ohne_aufbau(&self, geschoss: Option<usize>) -> BTreeSet<u32> {
        let ebenen = self.b.house.as_ref().map_or(1, |h| h.levels.len());
        let plan = |ix| self.b.house.as_ref().map_or(self.doc, |h| h.doc(self.doc, ix));
        let hier = (0..ebenen).filter(|ix| geschoss.is_none_or(|g| g == *ix));
        hier.flat_map(|ix| Rohbau::lesen(plan(ix), self.b).offen()).collect()
    }
    /// Leer, wenn der Satz etwas anderes meint oder die Wände nicht nennt.
    fn waende_im_satz(&self, satz: &str) -> BTreeSet<u32> {
        let namen = ["Wandaufbau nicht bestätigt: ", "Wandaufbau fehlt bei Wand "].iter().find_map(|v| satz.strip_prefix(v));
        if let Some(t) = namen {
            let genannt = nummern(t.split(". ").next().unwrap_or(t));
            return self.ohne_aufbau(None).intersection(&genannt).copied().collect();
        }
        match self.geschoss {
            Some(ix) if satz.starts_with("Wandaufbau fehlt bei ") => self.ohne_aufbau(Some(ix)),
            _ if satz.ends_with(" ohne Aufbau.") => self.ohne_aufbau(None),
            _ => BTreeSet::new(),
        }
    }
    /// Räume des Geschosses, das ein Boden- oder Deckenplan zeigt.
    fn raeume(&self) -> impl Iterator<Item = &raumflaechen::Raum> {
        let lesen = || raumflaechen::Geschoss::lesen(self.doc, self.b, self.geschoss?);
        self.flaechen.get_or_init(lesen).iter().flat_map(|g| &g.raeume)
    }
    /// Boden- und Deckenplan nennen Räume beim Namen und mit Fläche. Beides
    /// ändert sich, der Raum bleibt. Falsch, wenn der Satz etwas anderes meint.
    fn raeume_im_satz(&mut self, text: &str) -> bool {
        let Some((x, namen)) = RAUMSAETZE.iter().find_map(|x| text.strip_prefix(x.satz).map(|t| (x, t))) else { return false };
        let namen = namen.trim_end_matches(" Raumhöhe im Schnitt festlegen.").trim_end_matches('.');
        let namen = format!(", {namen}, ");
        let da: Vec<_> = self
            .raeume()
            .filter(|r| (x.gilt)(r) && namen.contains(&format!(", {}, ", r.name())))
            .map(|r| (r.schluessel.clone(), format!("{}: {}", r.name(), x.was)))
            .collect();
        let ebene = self.geschoss.unwrap_or_default();
        for (raum, was) in &da {
            let ziel = Ziel::Raum { ebene, schluessel: raum.clone() };
            self.dazu(Angabe::wenn(schluessel::raum(raum, x.key), x.rolle, ziel, was, true));
        }
        !da.is_empty()
    }
    /// Angabe ohne Stelle, die der Zeichner im Modell vermisst.
    fn angabe(&mut self, text: &str) {
        if text == HOEHE_OFFEN {
            return self.dazu(Angabe::wenn("projekt/hoehe-null", Rolle::Konstruktion, Ziel::Projekt, PLANKOPF[3], true));
        }
        let rest = ohne_vorn(text);
        // Mehrere Zeichner melden Wände ohne Aufbau in einem eigenen Satz. Es
        // ist dieselbe Angabe wie an der Wand.
        let waende = self.waende_im_satz(rest);
        if !waende.is_empty() {
            for id in waende {
                let ziel = Ziel::Bauteil { ebene: self.b.level(id), id };
                let was = format!("Wand {id:02}: Aufbau festlegen.");
                self.dazu(Angabe::wenn(schluessel::wandaufbau(self.b, id), Rolle::Konstruktion, ziel, was, true));
            }
            return;
        }
        if self.raeume_im_satz(text) {
            return;
        }
        if let Some(t) = rest.strip_prefix("Tragfunktion ungeklärt: ") {
            let waende = nummern(t.split(". ").next().unwrap_or(t));
            for &id in &waende {
                let ziel = Ziel::Bauteil { ebene: self.b.level(id), id };
                let key = format!("tragfunktion/{}", crate::tragangaben::wand(self.b, id));
                let was = format!("Wand {id:02}: Tragend oder nicht tragend, mit Quelle festlegen.");
                self.dazu(Angabe::wenn(key, Rolle::Tragwerk, ziel, was, true).entscheidet(Entscheidung::Standsicherheit));
            }
            if !waende.is_empty() {
                return;
            }
        }
        let vorn = &text[..text.len() - rest.len()];
        // Dieselbe Angabe auf mehreren Blättern ist ein Eintrag. Eine
        // Aufzählung gilt nur für ihr Blatt.
        let ort = if schluessel::mit_zahl(rest) { self.eigen("angabe") } else { "angabe".into() };
        let ort = if vorn.is_empty() { ort } else { format!("{ort}/{}", schluessel::text(vorn)) };
        let key = self.satz(ort, rest, text);
        let zuerst: Vec<String> = match rest {
            t if t.starts_with("Belagswechsel offen") => self.raeume().filter(|r| ohne_boden(r)).map(|r| schluessel::raum(&r.schluessel, "belag")).collect(),
            t if t.contains("Aufbau einer Wand") => self.ohne_aufbau(None).into_iter().map(|id| schluessel::wandaufbau(self.b, id)).collect(),
            _ => Vec::new(),
        };
        self.dazu(Angabe::wenn(key, self.rolle, Ziel::Projekt, text, true).braucht(zuerst));
    }
    fn punkt(&mut self, x: &Befund) {
        let blatt = Ziel::Blatt(self.nr.to_owned());
        match (&x.ziel, x.art) {
            (Some(Stelle::Bauteil { ebene, id }), art) => {
                let ziel = Ziel::Bauteil { ebene: *ebene, id: *id };
                let teil = schluessel::bauteil(self.b, *id);
                match art {
                    Befundart::Aufbau | Befundart::Baustoff => {
                        self.dazu(Angabe::wenn(schluessel::wandaufbau(self.b, *id), Rolle::Konstruktion, ziel, &x.text, true));
                    }
                    Befundart::Oeffnung if x.text.trim_end_matches('.').ends_with(MASS_OFFEN) => {
                        self.dazu(Angabe::wenn(schluessel::oeffnungsmasse(self.b, *id), Rolle::Konstruktion, ziel, &x.text, true));
                    }
                    Befundart::Oeffnung => self.blatt(&format!("oeffnung/{teil}"), ziel, &x.text, true),
                    Befundart::Mass | Befundart::Kette => self.blatt(&format!("mass/{teil}"), ziel, &x.text, true),
                    _ => {
                        let key = self.satz(format!("bauteil/{teil}"), ohne_vorn(&x.text), &x.text);
                        self.dazu(Angabe::wenn(key, self.rolle, ziel, &x.text, true));
                    }
                }
            }
            (Some(Stelle::Raum { ebene, schluessel: raum }), _) => {
                let ziel = Ziel::Raum { ebene: *ebene, schluessel: raum.clone() };
                let key = self.satz(format!("raum/{raum}"), ohne_vorn(&x.text), &x.text);
                self.dazu(Angabe::wenn(key, Rolle::Ausbau, ziel, &x.text, true));
            }
            (None, _) if PLANKOPF.contains(&x.text.as_str()) => {}
            (None, Befundart::Angabe | Befundart::Aufbau | Befundart::Baustoff) if x.text != ENTWURF && x.text != layout::SPALTE_VOLL => {
                self.angabe(&x.text);
            }
            (None, art) => {
                let key = self.satz(self.eigen(&format!("{art:?}").to_lowercase()), &x.text, &x.text);
                self.dazu(Angabe::wenn(key, Rolle::Plaene, blatt, &x.text, true));
            }
        }
    }
    fn punkte<'p>(&mut self, alle: impl Iterator<Item = &'p Befund> + Clone, angaben: &[Blattangaben]) {
        // Der Zeichner schreibt manche Punkte mit und ohne Stelle auf.
        let mit_stelle: BTreeSet<&str> = alle.clone().filter(|x| x.ziel.is_some()).map(|x| x.text.as_str()).collect();
        let raeume: BTreeSet<&str> = angaben.iter().flat_map(|a| &a.raeume).map(|r| r.schluessel.as_str()).collect();
        for x in alle {
            // Boden, Wand und Decke stehen unten einzeln.
            let einzeln = matches!((&x.ziel, x.art), (Some(Stelle::Raum { schluessel, .. }), Befundart::Aufbau) if raeume.contains(schluessel.as_str()));
            if !einzeln && !(x.ziel.is_none() && mit_stelle.contains(x.text.as_str())) {
                self.punkt(x);
            }
        }
        for a in angaben {
            self.grundriss(a);
        }
    }
    /// Was die Prüfung in einem Grundriss Teil für Teil sucht. Erledigtes zählt
    /// mit, sonst gäbe es keinen Anteil.
    fn grundriss(&mut self, a: &Blattangaben) {
        let Some(g) = a.grundriss.filter(|g| g.raeume || !a.oeffnungen.is_empty()) else { return };
        let plan = match &self.b.house {
            Some(h) if g.ebene < h.levels.len() => h.doc(self.doc, g.ebene),
            None if g.ebene == 0 => self.doc,
            _ => return,
        };
        let teil = |id| Ziel::Bauteil { ebene: g.ebene, id };
        let rohbau = Rohbau::lesen(plan, self.b);
        for w in &rohbau.waende {
            let name = format!("Wand {:02}", w.id);
            if !w.glas {
                let key = schluessel::wandaufbau(self.b, w.id);
                self.dazu(Angabe::wenn(key, Rolle::Konstruktion, teil(w.id), format!("{name}: Aufbau"), false));
            }
            if w.gerade() {
                self.blatt(&format!("mass/{}", schluessel::bauteil(self.b, w.id)), teil(w.id), &format!("{name}: Maße"), false);
            }
        }
        for o in oeffnung::alle(plan, self.b, g.ebene) {
            let key = schluessel::bauteil(self.b, o.id);
            if rohbau.wand(o.wand).is_some_and(|w| w.gerade()) {
                self.blatt(&format!("mass/{key}"), teil(o.id), &format!("{}: Maße", o.nummer), false);
            }
            self.dazu(Angabe::wenn(schluessel::oeffnungsmasse(self.b, o.id), Rolle::Konstruktion, teil(o.id), &o.nummer, false));
            self.blatt(&format!("oeffnung/{key}"), teil(o.id), &format!("{}: Angaben", o.nummer), false);
        }
        if !g.raeume {
            return;
        }
        let raeume = crate::raeume::im_projekt(plan, self.b, g.ebene);
        let stempel = crate::raumdaten::stamps(self.b, g.ebene, &raeume);
        for r in &a.raeume {
            let waende = raeume.iter().zip(&stempel).find(|(_, s)| s.key == r.schluessel).map_or(&[][..], |(x, _)| &x.waende[..]);
            let an: Vec<String> = waende.iter().map(|id| schluessel::wandaufbau(self.b, *id)).collect();
            for (was, titel, text) in [("boden", "Boden", &r.boden), ("wand", "Wände", &r.wand), ("decke", "Decke", &r.decke)] {
                let ziel = Ziel::Raum { ebene: g.ebene, schluessel: r.schluessel.clone() };
                let fehlt = text.as_ref().is_none_or(|t| t.trim().is_empty());
                let x = Angabe::wenn(schluessel::raum(&r.schluessel, was), Rolle::Ausbau, ziel, format!("{}: Aufbau für {titel} festlegen.", r.name), fehlt);
                self.dazu(if was == "wand" { x.braucht(an.clone()) } else { x });
            }
        }
    }
    /// Die vier Angaben im Plankopf gelten für das ganze Projekt.
    fn plankopf(&mut self, offen: &[&str], quellen: &[&Source], angaben: &[Blattangaben]) {
        let nur_listen = quellen.iter().all(|q| planliste::ohne_massstab(q));
        let noetig = [true, true, ausfuehrungsblatt::aufsicht(quellen, angaben), !nur_listen];
        for (i, was) in ["bauherrschaft", "gezeichnet", "nordrichtung", "hoehe-null"].into_iter().enumerate() {
            let fehlt = offen.contains(&PLANKOPF[i]);
            if noetig[i] || fehlt {
                let rolle = if i < 2 { Rolle::Plaene } else { Rolle::Konstruktion };
                self.dazu(Angabe::wenn(format!("projekt/{was}"), rolle, Ziel::Projekt, PLANKOPF[i], fehlt));
            }
        }
    }
    fn fehler(&mut self, texte: &[String]) {
        for t in texte {
            let key = self.satz(self.eigen("fehler"), t, t);
            self.dazu(Angabe::wenn(key, Rolle::Plaene, Ziel::Blatt(self.nr.to_owned()), t, true));
        }
    }
    fn offene(&self) -> Vec<String> {
        self.out.iter().filter(|a| a.lage != Lage::Erledigt).map(|a| a.schluessel.clone()).collect()
    }
    /// Schließt das Blatt ab: Freigabe durch einen Menschen, wenn nichts offen
    /// ist. Sie zählt nicht zum Anteil des Blatts.
    fn freigabe(mut self, name: String, angelegt: bool, frei: bool) -> Teil {
        let offen = self.offene();
        let was = format!("{}: Blatt prüfen und zur Ausführung freigeben.", self.nr);
        let a = Angabe::wenn(self.eigen("freigabe"), Rolle::Plaene, Ziel::Blatt(self.nr.to_owned()), was, !(frei && offen.is_empty()));
        self.out.push(a.braucht(offen).entscheidet(Entscheidung::Planfreigabe));
        Teil { blatt: Blatt { nr: self.nr.to_owned(), name, angelegt }, angaben: self.out }
    }
}

/// Wer eine Angabe ergänzt, die ein Zeichner im Modell vermisst.
fn rolle(quellen: &[&Source]) -> Rolle {
    let Some(Source::Fach(art, _)) = quellen.first() else { return Rolle::Konstruktion };
    match art.as_str() {
        "bewehrung" | "biegeliste" | "montageliste" => Rolle::Tragwerk,
        t if t.starts_with("montage") || t.starts_with("bewehrung") => Rolle::Tragwerk,
        t if t.starts_with("installation") => Rolle::Technik,
        "bodenplan" | "deckenplan" | "badplan" | "tuerblatt" => Rolle::Ausbau,
        _ => Rolle::Konstruktion,
    }
}

fn texte(alle: &[vorpruefung::Punkt]) -> Vec<String> {
    let mut t: Vec<String> = alle.iter().map(|x| x.befund.text.clone()).collect();
    t.sort();
    t
}
fn kopfpunkte(alle: &[vorpruefung::Punkt]) -> Vec<&str> {
    alle.iter().map(|x| x.befund.text.as_str()).filter(|t| PLANKOPF.contains(t)).collect()
}

fn vorhanden(doc: &Doc, b: &Book, ix: usize, kennung: &str, fest: &Mutex<BTreeMap<String, Arc<Fest>>>, summe: &str) -> Teil {
    let s = &b.sheets;
    let p = &s.pages[ix];
    let quellen: Vec<&Source> = p.views.iter().map(|v| &v.source).collect();
    let mut l = Leser::neu(doc, b, kennung, &p.nr, &quellen);
    let ziel = Ziel::Blatt(p.nr.clone());
    l.blatt("anlegen", ziel.clone(), "Blatt angelegt.", false);
    let heute = match layout::compose_mit(doc, b, s, ix, &Marken::Heute) {
        Ok(h) => h,
        Err(e) => {
            l.fehler(&[e]);
            return l.freigabe(p.name.clone(), true, false);
        }
    };
    l.punkte(heute.offen.iter().map(|x| &x.befund), &heute.angaben);
    l.plankopf(&kopfpunkte(&heute.offen), &quellen, &heute.angaben);
    l.fehler(&heute.errors);
    let mut frei = matches!(heute.status, Some(Status::Freigegeben { .. }));
    if p.stand.is_some() {
        let da = fest.lock().unwrap_or_else(|e| e.into_inner()).get(summe).cloned();
        let da = da.or_else(|| {
            let l = layout::compose_mit(doc, b, s, ix, &Marken::Stand).ok()?;
            let f = Arc::new(Fest {
                punkte: texte(&l.offen),
                fehler: l.errors,
                bilder: l.windows.into_iter().map(|w| w.hash).collect(),
                freigegeben: matches!(l.status, Some(Status::Freigegeben { .. })),
            });
            fest.lock().unwrap_or_else(|e| e.into_inner()).insert(summe.to_owned(), f.clone());
            Some(f)
        });
        let gleich = da.as_ref().is_some_and(|f| {
            f.punkte == texte(&heute.offen) && f.fehler == heute.errors && f.bilder.iter().eq(heute.windows.iter().map(|w| &w.hash))
        });
        let vorher = l.offene();
        let was = format!("{}: Blatt auf den heutigen Modellstand nachführen.", p.nr);
        let a = Angabe::wenn(l.eigen("nachfuehren"), Rolle::Plaene, ziel, was, !gleich).braucht(vorher);
        l.dazu(a);
        frei = gleich && da.is_some_and(|f| f.freigegeben);
    }
    l.freigabe(p.name.clone(), true, frei)
}

fn fehlend(doc: &Doc, b: &Book, v: &View, kennung: &str) -> Teil {
    let name = v.source.label(&b.meta, b).split_whitespace().collect::<Vec<_>>().join(" ");
    let quellen = [&v.source];
    let mut l = Leser::neu(doc, b, kennung, &name, &quellen);
    match layout::vorschau(doc, b, &b.sheets, v) {
        Ok((punkte, angaben)) => {
            let angaben = [angaben];
            l.punkte(punkte.iter(), &angaben);
            let kopf = vorpruefung::plankopf(&b.sheets, &b.meta, b, Rect::ZERO, &quellen, &angaben);
            l.plankopf(&kopfpunkte(&kopf), &quellen, &angaben);
        }
        Err(e) => l.fehler(&[e]),
    }
    l.blatt("anlegen", Ziel::Blatt(name.clone()), &format!("{name}: Blatt im Planbuch anlegen."), true);
    l.freigabe(name.clone(), false, false)
}

/// Prüft alle Blätter. `modell` zählt mit jeder Änderung hoch, die eine
/// Zeichnung betreffen kann. `None`, wenn der Lauf abgebrochen wurde.
pub(crate) fn angaben(sp: &mut Speicher, doc: &Doc, b: &Book, modell: u64, abbruch: &Abbruch) -> Option<(Vec<Blatt>, Vec<Angabe>)> {
    let alle = auftraege(doc, b);
    let marke = |a: &Auftrag| format!("{modell}/{}", a.summe);
    let neu: Vec<&Auftrag> = alle.iter().filter(|a| !sp.teile.contains_key(&marke(a))).collect();
    (sp.neu, sp.gleich) = (neu.len(), alle.len() - neu.len());
    let naechster = AtomicUsize::new(0);
    let fest = Mutex::new(std::mem::take(&mut sp.fest));
    let fertig: Mutex<Vec<(String, Arc<Teil>)>> = Mutex::new(Vec::new());
    let arbeiten = || {
        while let Some(a) = neu.get(naechster.fetch_add(1, Ordering::Relaxed)).filter(|_| !abbruch.gesetzt()) {
            // Ein Blatt, das sich nicht zeichnen lässt, hält die übrigen nicht auf.
            let teil = catch_unwind(AssertUnwindSafe(|| match &a.art {
                Art::Vorhanden(ix) => vorhanden(doc, b, *ix, &a.kennung, &fest, &a.summe),
                Art::Fehlt(v) => fehlend(doc, b, v, &a.kennung),
            }))
            .unwrap_or_else(|_| {
                let (nr, name, angelegt) = match &a.art {
                    Art::Vorhanden(ix) => (b.sheets.pages[*ix].nr.clone(), b.sheets.pages[*ix].name.clone(), true),
                    Art::Fehlt(v) => (quelle(v), quelle(v), false),
                };
                let mut l = Leser::neu(doc, b, &a.kennung, &nr, &[]);
                let key = l.eigen("zeichnung");
                let was = format!("{nr}: Das Blatt lässt sich nicht prüfen.");
                l.dazu(Angabe::neu(key, Rolle::Plaene, Ziel::Blatt(nr.clone()), was, Lage::NichtPruefbar));
                l.freigabe(name, angelegt, false)
            });
            fertig.lock().unwrap_or_else(|e| e.into_inner()).push((marke(a), Arc::new(teil)));
        }
    };
    std::thread::scope(|s| {
        for i in 0..FAEDEN.min(neu.len()) {
            let faden = std::thread::Builder::new().name(format!("offenliste-blatt-{i}")).stack_size(STAPEL);
            // Startet kein weiterer Faden, übernehmen die vorhandenen alles.
            if faden.spawn_scoped(s, &arbeiten).is_err() && i == 0 {
                arbeiten();
            }
        }
    });
    sp.fest = fest.into_inner().unwrap_or_else(|e| e.into_inner());
    sp.teile.extend(fertig.into_inner().unwrap_or_else(|e| e.into_inner()));
    if abbruch.gesetzt() {
        return None;
    }
    let marken: BTreeSet<String> = alle.iter().map(marke).collect();
    let summen: BTreeSet<&str> = alle.iter().map(|a| a.summe.as_str()).collect();
    sp.teile.retain(|k, _| marken.contains(k));
    sp.fest.retain(|k, _| summen.contains(k.as_str()));
    let mut out = (Vec::new(), Vec::new());
    for t in alle.iter().filter_map(|a| sp.teile.get(&marke(a))) {
        out.0.push(t.blatt.clone());
        out.1.extend(t.angaben.iter().cloned());
    }
    Some(out)
}

/// Offene Punkte und Fehler der Prüfung vor der Ausgabe je Ausführungsplan und
/// ob das Blatt veraltet ist. Nur zum Vergleich in den Tests.
#[cfg(test)]
pub(crate) fn pruefstand(doc: &Doc, b: &Book) -> Vec<(String, usize, bool)> {
    let s = &b.sheets;
    let plaene = (0..s.pages.len()).filter(|i| s.pages[*i].ausfuehrung.is_some());
    plaene
        .map(|i| {
            let l = layout::compose(doc, b, s, i).unwrap();
            (s.pages[i].nr.clone(), l.offen.len() + l.errors.len(), !l.veraltet.is_empty())
        })
        .collect()
}
/// Vergibt andere Blattnummern, wie es eine Person im Planbuch kann.
#[cfg(test)]
pub(crate) fn umnummerieren(b: &mut Book) {
    b.sheets.pages.iter_mut().for_each(|p| p.nr = format!("N-{}", p.nr));
}

/// Blattpaar für die Mappe. Vorhandene Blätter behalten ihren eingefrorenen
/// Modellstand. Die Zeichnungen entstehen im selben Layout wie beim Druck.
pub(crate) fn blattpaare<'a>(
    vor:&'a crate::mitrechnung::Modellstand,neu:&'a crate::app::Plan
)->impl Iterator<Item=(String,Option<crate::planblatt::Page>,crate::planblatt::Page)>+'a{
    let alt=&vor.book.sheets;
    let s=&neu.book.sheets;
    s.pages.iter().enumerate().filter_map(move |(ix,p)|{
        let i=alt.pages.iter().position(|a|a.nr==p.nr);
        if i.is_some_and(|i|alt.pages[i]==*p){return None}
        let a=i.and_then(|i|layout::compose(&vor.doc,&vor.book,alt,i).ok().map(|l|l.page));
        let b=layout::compose(&neu.doc,&neu.book,s,ix).ok()?.page;
        Some((format!("{} · {}",p.nr,p.name),a,b))
    })
}
