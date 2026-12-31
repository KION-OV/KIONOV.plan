//! KOS-02 · Baukosten des ganzen Gebäudes ab dem ersten Strich.
//!
//! Mengen kommen aus [`super::mengenliste`], Preise aus dem
//! Richtpreisverzeichnis in [`katalog`]. Für jedes Bauteil gilt der Reihe nach: Preis am
//! einzelnen Bauteil, Wahl für den Bauteiltyp, Vorschlag der App. Fehlt ein
//! Preis, bleibt der Betrag offen und zählt nie als null.

mod ansicht;
pub(crate) mod auftrag;
mod fachauftrag;
pub(crate) mod katalog;
mod luecken;
pub(crate) mod rolle; // KI-15
#[cfg(test)]
pub(crate) mod tests; // KI-15: Prüfmodell auch für die Agenten
mod zuordnung;

pub(crate) use ansicht::Uebersicht;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use luecken::Dienst;
pub(crate) use zuordnung::{typ, vorschlag, Ansaetze, Ansatz, OhneStufe, Preis, Zuordnung};

use super::{
    mengenliste::{self, Einheit, Posten, Speicher, Zustand},
    Abbruch, Fach, Guete, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe,
};
use crate::{
    kosten::{abrechnung, Costs, Rate},
    kostenfortschreibung::{self, Kurse},
};
use katalog::Katalog;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

pub(super) const OFFENER_ANTEIL:&str="Bauteile ohne vollständigen Preis";
pub(super) const PHASEN_OFFEN:&str="Bauphase ungeklärt";

/// Woher der Preis eines Bauteils kommt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Herkunft {
    /// Preis am einzelnen Bauteil aus den Einzelpreisen.
    Einzelpreis,
    /// Im Projekt für alle gleichen Bauteile gewählt.
    Gewaehlt,
    /// Vorschlag der App, noch nicht bestätigt.
    Vorschlag,
    /// KOS-05 · Vom KI-Agenten gefüllt, noch nicht bestätigt.
    Agent,
    Fehlt,
}
impl Herkunft {
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Einzelpreis => "Einzelpreis",
            Self::Gewaehlt => "gewählt",
            Self::Vorschlag => "Vorschlag",
            Self::Agent => "KI-Agent",
            Self::Fehlt => "offen",
        }
    }
}

/// PLN-10 · Eigener Preis in fremder Währung. Ohne eingetragenen Kurs bleibt
/// der Betrag in Euro offen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fremd {
    pub waehrung: String,
    /// Preis je Einheit in dieser Währung.
    pub preis: f64,
    /// Euro je Einheit der Währung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kurs: Option<f64>,
}

/// Eine Preisposition an einem Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub leistung: String,
    pub kodex: Option<String>,
    pub quelle: String,
    pub menge: Option<f64>,
    pub einheit: Einheit,
    /// Euro je Einheit.
    pub preis: Option<f64>,
    /// Preis in seiner eigenen Währung, wenn sie nicht Euro ist.
    pub fremd: Option<Fremd>,
    /// Betrag in Cent, je Zeile gerundet.
    pub cent: Option<i64>,
    /// Warum der Betrag fehlt.
    pub offen: Option<String>,
    /// Die Position hat in der heutigen Ausgabe einen anderen Text.
    pub hinweis: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauteil {
    pub posten: Posten,
    pub typ: String,
    /// Die Dämmung derselben Wand enthält schon den Außenputz.
    pub im_daemmsystem: bool,
    pub herkunft: Herkunft,
    pub zeilen: Vec<Zeile>,
    /// Grund, warum das Bauteil keinen eigenen Preis hat.
    pub ohne: Option<String>,
    /// Warum das Bauteil als Ganzes offen ist.
    pub offen: Option<String>,
}
impl Bauteil {
    pub fn cent(&self) -> i64 {
        self.zeilen.iter().filter_map(|z| z.cent).sum()
    }
    /// Zählt zur Summe. Bestand kostet nichts.
    pub fn zaehlt(&self) -> bool {
        self.posten.zustand != Zustand::Bestand
    }
    pub fn vollstaendig(&self) -> bool {
        self.offen.is_none() && self.zeilen.iter().all(|z| z.cent.is_some())
    }
    /// Erster Grund für einen fehlenden Betrag.
    pub fn grund(&self) -> Option<&str> {
        self.offen.as_deref().or_else(|| self.zeilen.iter().find_map(|z| z.offen.as_deref()))
    }
    pub fn ort(&self) -> Option<(usize, u32)> {
        self.posten.objekt.map(|id| (self.posten.geschoss, id))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Summe {
    pub titel: String,
    pub cent: i64,
    pub bauteile: usize,
    pub offen: usize,
}

/// Gleiche Bauteile mit gemeinsamer Zuordnung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typsumme {
    pub typ: String,
    pub titel: String,
    pub cent: i64,
    pub offen: usize,
    /// Nummern in [`Gebaeudekosten::bauteile`], das teuerste zuerst.
    pub bauteile: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gebaeudekosten {
    pub bauteile: Vec<Bauteil>,
    /// Alle Summen in Cent.
    pub netto: i64,
    /// Nur nach ausdrücklicher Wahl.
    pub nebenkosten: Option<i64>,
    pub mwst: Option<i64>,
    pub gruppen: Vec<Summe>,
    pub geschosse: Vec<(usize, Summe)>,
    /// Bauteile, die zur Summe zählen, und davon ohne vollständigen Preis.
    pub gezaehlt: usize,
    pub offen: usize,
    /// Offene Mengen je Einheit.
    pub offene_mengen: BTreeMap<Einheit, f64>,
    pub vorschlaege: usize,
    /// KOS-05 · Bauteile mit einem unbestätigten Preis des KI-Agenten, ihr
    /// Betrag und der Teil davon ohne amtliche Position.
    pub agent: usize,
    pub agent_cent: i64,
    pub geschaetzt: i64,
    pub bestand: usize,
    pub ungeklaert: usize,
    /// Bruttogrundfläche in m².
    pub bgf: Option<f64>,
    pub quelle: Option<String>,
}
impl Gebaeudekosten {
    pub fn gesamt(&self) -> i64 {
        self.netto + self.nebenkosten.unwrap_or(0) + self.mwst.unwrap_or(0)
    }
    /// Netto in Euro je m² Bruttogrundfläche.
    pub fn je_quadratmeter(&self) -> Option<f64> {
        self.bgf.filter(|_| self.netto > 0).map(|f| euro(self.netto) / f)
    }
    /// Anteil der Bauteile ohne vollständigen Preis in Prozent.
    pub fn offener_anteil(&self) -> Option<f64> {
        (self.gezaehlt > 0).then(|| self.offen as f64 / self.gezaehlt as f64 * 100.)
    }
    /// Vorschlag der App für einen Bauteiltyp. `None`, wenn es keinen gibt oder
    /// er sich zwischen den Bauteilen unterscheidet.
    pub fn vorschlag(&self, typ: &str) -> Option<Zuordnung> {
        let mut alle =
            self.bauteile.iter().filter(|b| b.typ == typ && b.zaehlt()).map(|b| vorschlag(&b.posten, b.im_daemmsystem));
        let erster = alle.next()??;
        alle.all(|v| v.as_ref() == Some(&erster)).then_some(erster)
    }
    /// Größte Kostentreiber zuerst, danach Typen ohne Preis.
    pub fn typen(&self) -> Vec<Typsumme> {
        let mut je: BTreeMap<&str, Typsumme> = BTreeMap::new();
        for (i, b) in self.bauteile.iter().enumerate().filter(|(_, b)| b.zaehlt()) {
            let t = je.entry(&b.typ).or_insert_with(|| Typsumme {
                typ: b.typ.clone(),
                titel: typtitel(&b.typ),
                cent: 0,
                offen: 0,
                bauteile: Vec::new(),
            });
            t.cent += b.cent();
            t.offen += usize::from(!b.vollstaendig());
            t.bauteile.push(i);
        }
        let mut out: Vec<_> = je.into_values().collect();
        for t in &mut out {
            t.bauteile.sort_by_key(|i| std::cmp::Reverse(self.bauteile[*i].cent()));
        }
        out.sort_by(|a, b| b.cent.cmp(&a.cent).then(b.bauteile.len().cmp(&a.bauteile.len())).then(a.typ.cmp(&b.typ)));
        out
    }
}

pub(crate) fn euro(cent: i64) -> f64 {
    cent as f64 / 100.
}
pub(crate) fn cent(betrag: f64) -> i64 {
    (betrag * 100.).round() as i64
}
/// Betrag in deutscher Schreibweise, etwa „12.585,26 EUR“.
pub(crate) fn geld(cent: i64) -> String {
    let ganz = (cent.abs() / 100).to_string();
    let mut text = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i) % 3 == 0 {
            text.push('.');
        }
        text.push(c);
    }
    format!("{}{text},{:02} EUR", if cent < 0 { "−" } else { "" }, cent.abs() % 100)
}

/// Bauteilgruppen in der Reihenfolge der Übersicht. Bewusst keine Gliederung
/// nach Norm, solange die Zuordnung dazu nicht belegt ist.
const GRUPPEN: [(&str, &[&str]); 20] = [
    ("Erdarbeiten", &["erdbau"]),
    ("Gründung", &["gruendung"]),
    ("Abdichtung und Lichtschächte", &["keller"]),
    ("Wände", &["wand"]),
    ("Fenster und Türen", &["oeffnung"]),
    ("Decken und Böden", &["decke", "boden"]),
    ("Treppen", &["treppe"]),
    ("Stützen und Träger", &["tragwerk"]),
    ("Dach", &["dach"]),
    ("Fassade", &["fassade"]),
    ("Balkone und Vorbauten", &["balkon", "vorbau"]),
    ("Halle und Garage", &["halle"]),
    ("Ausbau", &["ausbau"]),
    ("Haustechnik", &["technik"]),
    ("Schornstein und Feuerstätten", &["schornstein"]),
    ("Rampen und Schächte", &["rampe", "schacht"]),
    ("Außenanlagen", &["aussen"]),
    ("Außenleitungen", &["aussenleitung"]),
    ("Möbel", &["moebel"]),
    ("Rückbau", &["rueckbau"]),
];
fn gruppe(p: &Posten) -> &'static str {
    GRUPPEN.iter().find(|g| g.1.contains(&p.gruppe())).map_or("Weitere Bauteile", |g| g.0)
}

/// Lesbarer Name einer Bauteilart.
fn arttitel(art: &str) -> &str {
    match art {
        "wand/kern" => "Tragschicht der Wand",
        "wand/daemmung" => "Wanddämmung",
        "wand/innenputz" => "Innenputz",
        "wand/aussenputz" => "Außenputz",
        "wand/sockelputz" => "Sockelputz",
        "wand/perimeterdaemmung" => "Dämmung im Erdreich",
        "wand/randdaemmung" => "Dämmung am Deckenrand",
        "wand/sturz" => "Sturz",
        "wand/fuss" => "Wandfuß im Bodenaufbau",
        "wand/ungeschichtet" => "Wand ohne Aufbau",
        "wand/schliessung" => "Alte Öffnung schließen",
        "wand/glastrennwand" => "Glas der Trennwand",
        "wand/glasprofil" => "Profile der Glastrennwand",
        "oeffnung/fenster" => "Fenster",
        "oeffnung/innentuer" => "Innentür",
        "oeffnung/aussentuer" => "Außentür",
        "oeffnung/verschattung" => "Verschattung",
        "oeffnung/schutztuer" => "Tür mit Feuer- oder Rauchschutz",
        "oeffnung/glastuer" => "Glastür",
        "decke/platte" => "Geschossdecke",
        "decke/rand" => "Deckenrand",
        "decke/randbohle" => "Randbohle",
        "decke/balken" => "Deckenbalken",
        "decke/fuellung" => "Füllung der Balkendecke",
        "decke/beplankung" => "Beplankung der Decke",
        "decke/untersicht" => "Deckenuntersicht",
        "boden/belag" => "Bodenbelag",
        "boden/estrich" => "Estrich",
        "boden/trockenestrich" => "Trockenestrich",
        "boden/hohlboden" => "Doppel- oder Hohlboden",
        "boden/trittschall" => "Trittschalldämmung",
        "boden/daemmung" => "Bodendämmung",
        "boden/aufbau" => "Fußbodenaufbau",
        "gruendung/bodenplatte" => "Bodenplatte",
        "gruendung/streifenfundament" => "Streifenfundament",
        "gruendung/einzelfundament" => "Einzelfundament",
        "gruendung/kellerwand" => "Kellerwand",
        "treppe/massiv" => "Massivtreppe",
        "treppe/holz" => "Holztreppe",
        "treppe/stahl" => "Stahltreppe",
        "treppe/belag" => "Treppenbelag",
        "treppe/gelaender" => "Treppengeländer",
        "tragwerk/stuetze" => "Stütze",
        "tragwerk/traeger" => "Träger",
        "dach/platte" => "Dachplatte",
        "dach/tragschicht" => "Tragschicht des Dachs",
        "dach/sparren" => "Sparrenlage",
        "dach/eindeckung" => "Dachdeckung",
        "dach/daemmung" => "Dachdämmung",
        "dach/abdichtung" => "Dachabdichtung",
        "dach/dampfsperre" => "Dampfsperre",
        "dach/lattung" => "Lattung und Schalung",
        "dach/bekleidung" => "Dachbekleidung innen",
        "dach/kies" => "Kies auf dem Dach",
        "dach/begruenung" => "Dachbegrünung",
        "dach/aufbau" => "Dachaufbau",
        "dach/giebel" => "Giebel und Dachrand",
        "dach/einbau" => "Dacheinbau",
        "dach/rinne" => "Dachrinne",
        "dach/fallrohr" => "Fallrohr",
        "dach/abdeckung" => "Attikaabdeckung",
        "dach/anschlagpunkt" => "Anschlagpunkt",
        "dach/seilsystem" => "Seilsystem",
        "dach/gelaender" => "Geländer am Dachrand",
        "dach/wartungsweg" => "Wartungsweg",
        "dach/schneefang" => "Schneefang",
        "dach/sparrenholz" => "Sparrenholz",
        "dach/shedverglasung" => "Shedverglasung",
        "dach/fusspfette" => "Fußpfette",
        "dach/traufbrett" => "Traufbrett",
        "fassade/bekleidung" => "Fassadenbekleidung",
        "fassade/pfosten_riegel" => "Pfosten-Riegel-Fassade",
        "fassade/profil" => "Fassadenprofile",
        "ausbau/daemmung" => "Dämmung im Ausbau",
        "ausbau/wandbekleidung" => "Wandbekleidung",
        "ausbau/deckenbekleidung" => "Deckenbekleidung",
        "ausbau/unterdecke" => "Abgehängte Decke",
        "ausbau/rasterdecke" => "Rasterdecke",
        "ausbau/sockelleiste" => "Sockelleiste",
        "ausbau/deckenputz" => "Deckenputz",
        "ausbau/bauteil" => "Innenausbau",
        "ausbau/revision" => "Revisionsöffnung",
        "balkon/platte" => "Balkonplatte",
        "balkon/abdichtung" => "Abdichtung des Balkons",
        "balkon/belag" => "Balkonbelag",
        "balkon/gelaender" => "Balkongeländer",
        "balkon/trennung" => "Thermische Trennung am Balkon",
        "vorbau/dach" => "Vordach oder Glasdach",
        "vorbau/lueftung" => "Lüftungsflügel",
        "vorbau/sonnenschutz" => "Sonnenschutz am Vorbau",
        "vorbau/zugstange" => "Zugstange",
        "vorbau/rinne" => "Rinne am Vorbau",
        "vorbau/fallrohr" => "Fallrohr am Vorbau",
        "vorbau/giebel" => "Giebelverglasung",
        "halle/wand" => "Hallenwand",
        "halle/dach" => "Hallendach",
        "halle/fuge" => "Längsfuge der Hallenplatten",
        "halle/stoss" => "Stoß der Hallenplatten",
        "halle/stellplatz" => "Stellplatz",
        "moebel/stueck" => "Möbel",
        "technik/leitung" => "Leitung",
        "technik/anschluss" => "Anschluss",
        "technik/leuchte" => "Leuchte",
        "technik/luftauslass" => "Luftauslass",
        "technik/sanitaerobjekt" => "Sanitärobjekt",
        "technik/heizrohr" => "Heizrohr der Fußbodenheizung",
        "technik/heizkreisverteiler" => "Heizkreisverteiler",
        "technik/solar" => "Solaranlage",
        "erdbau/abtrag" => "Aushub und Abtrag",
        "erdbau/auftrag" => "Auftrag",
        "erdbau/aushub" => "Aushub der Baugrube",
        "erdbau/hinterfuellung" => "Hinterfüllung",
        "erdbau/abfuhr" => "Abfuhr",
        "erdbau/oberboden" => "Oberboden andecken",
        "erdbau/lagerrest" => "Boden im Lager ohne Ziel",
        "erdbau/verbau" => "Verbau der Baugrube",
        "keller/abdichtung_boden" => "Abdichtung unter dem Keller",
        "keller/abdichtung_wand" => "Abdichtung der Kellerwand",
        "keller/anschluss" => "Anschluss der Abdichtung",
        "keller/schutz" => "Schutz der Abdichtung",
        "keller/durchdringung" => "Durchdringung der Abdichtung",
        "keller/laibung" => "Abdichtung an einer Öffnung",
        "keller/lichtschacht" => "Lichtschacht",
        "keller/rost" => "Rost am Lichtschacht",
        "keller/drainage" => "Drainage",
        "keller/bauteil" => "Kellerbauteil",
        "schornstein/zug" => "Schornstein",
        "schornstein/reinigung" => "Reinigungsöffnung",
        "schornstein/feuerstaette" => "Feuerstätte",
        "schornstein/rauchrohr" => "Rauchrohr",
        "aussen/schicht" => "Schicht der Außenfläche",
        "aussen/belag" => "Außenfläche ohne Aufbau",
        "aussen/rasen" => "Rasen",
        "aussen/pflanzflaeche" => "Pflanzfläche",
        "aussen/pflanze" => "Pflanzen",
        "aussen/mauer" => "Gartenmauer",
        "aussen/stuetzmauer" => "Stützmauer",
        "aussen/zaun" => "Zaun",
        "aussen/tor" => "Tor",
        "aussen/baum" => "Baum",
        "aussen/ausstattung" => "Ausstattung im Garten",
        "aussenleitung/rohr" => "Leitung im Außenbereich",
        "aussenleitung/schacht" => "Schacht im Außenbereich",
        "aussenleitung/graben" => "Rohrgraben",
        "rampe/platte" => "Rampe",
        "rampe/belag" => "Rampenbelag",
        "rampe/handlauf" => "Handlauf der Rampe",
        "rampe/gelaender" => "Geländer der Rampe",
        "schacht/wand" => "Schachtwand",
        "schacht/aufzug" => "Aufzug",
        "rueckbau/wand" => "Wand abbrechen",
        "rueckbau/fenster" => "Fenster ausbauen",
        "rueckbau/tuer" => "Tür ausbauen",
        "rueckbau/technik" => "Technik ausbauen",
        "rueckbau/balkon" => "Balkon abbrechen",
        "rueckbau/aussenflaeche" => "Außenfläche entfernen",
        "rueckbau/aussenbauteil" => "Bauteil im Garten entfernen",
        "rueckbau/baum" => "Baum entfernen",
        a => a,
    }
}
/// Lesbarer Name eines Bauteiltyps, etwa „Innenputz · 20 mm“.
pub(crate) fn typtitel(typ: &str) -> String {
    let mut teile = typ.split('|');
    let art = arttitel(teile.next().unwrap_or_default());
    let stoff = teile.next().unwrap_or_default();
    let mm = teile.next().unwrap_or_default();
    let mut out = art.to_owned();
    if !stoff.is_empty() && stoff != art {
        out.push_str(&format!(" · {stoff}"));
    }
    if !mm.is_empty() {
        out.push_str(&format!(" · {} mm", mm.replace('.', ",")));
    }
    out
}

/// Preis in Euro. Eine fremde Währung zählt nur mit eingetragenem Kurs.
fn in_euro(r: &Rate, kurse: &Kurse) -> (Result<f64, String>, Option<Fremd>) {
    let Some(v) = r.unit else { return (Err("Der Preis fehlt.".into()), None) };
    if r.currency == "EUR" {
        return (Ok(v), None);
    }
    let kurs = kurse.get(&r.currency).map(|k| k.euro);
    let preis = kurs
        .map(|k| v * k)
        .ok_or_else(|| format!("Der Preis steht in {}. Ohne eingetragenen Kurs zählt er nicht mit.", r.currency));
    (preis, Some(Fremd { waehrung: r.currency.clone(), preis: v, kurs }))
}

fn zeile(p: &Posten, a: &Ansatz, k: Option<&Katalog>, kurse: &Kurse) -> Zeile {
    let mut z = Zeile {
        leistung: a.leistung.clone(),
        kodex: None,
        quelle: String::new(),
        menge: p.menge_in(a.aus).zip(a.faktor).map(|(m, f)| m * f),
        einheit: a.einheit,
        preis: None,
        fremd: None,
        cent: None,
        offen: None,
        hinweis: None,
    };
    let preis = match &a.preis {
        Preis::Kodex(_) | Preis::Position(_) => {
            z.kodex = a.preis.stamm().map(str::to_owned);
            match k {
                Some(k) => {
                    z.quelle = katalog::quelle(k);
                    katalog::preis(k, &a.preis, a.einheit, p.dicke).map(|e| {
                        z.quelle = e.quelle;
                        z.hinweis = e.hinweis;
                        e.euro
                    })
                }
                None => Err("Es ist kein Preisverzeichnis geladen.".into()),
            }
        }
        Preis::Eigen(r) => {
            z.quelle = format!("{}, {}", r.source, r.date);
            let (preis, fremd) = in_euro(r, kurse);
            z.fremd = fremd;
            preis
        }
    };
    match preis {
        Ok(v) => z.preis = Some(v),
        Err(e) => z.offen = Some(e),
    }
    if z.menge.is_none() {
        z.offen = Some(if a.faktor.is_none() {
            format!("Der Wert in {} je {} fehlt.", a.einheit.kurz(), a.aus.kurz())
        } else {
            format!("Für dieses Bauteil gibt es keine Menge in {}.", a.aus.kurz())
        });
    }
    z.cent = z.menge.zip(z.preis).map(|(m, v)| cent(m * v));
    z
}

/// Preis am einzelnen Bauteil. Rechnet wie die Einzelpreise.
fn einzelpreis(p: &Posten, c: &Costs) -> Option<Zeile> {
    let e = p.einzel.as_ref()?;
    let r = c.rates().get(&e.schluessel).filter(|r| r.unit.is_some())?;
    let menge = abrechnung(e.basis, &e.oeffnungen, e.tiefe, r);
    let (preis, fremd) = match r.check() {
        Err(m) => (Err(m), None),
        Ok(()) => in_euro(r, &c.fortschreibung.kurse),
    };
    let (preis, offen) = match preis {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };
    Some(Zeile {
        leistung: "Einzelpreis am Bauteil".into(),
        kodex: None,
        quelle: format!("{}, {}", r.source, r.date),
        menge: Some(menge),
        einheit: e.einheit,
        preis,
        fremd,
        cent: preis.map(|v| cent(menge * v)),
        offen,
        hinweis: None,
    })
}

fn bewerten(mut p: Posten, c: &Costs, k: Option<&Katalog>, im_daemmsystem: bool) -> Bauteil {
    let a = &c.gebaeude;
    if let (Zustand::Ungeklaert, Some(w)) = (p.zustand, a.ohne_stufe) {
        p.zustand = w.zustand();
    }
    let typ = typ(&p);
    let mut b = Bauteil {
        offen: p.offen.clone(),
        typ,
        im_daemmsystem,
        herkunft: Herkunft::Fehlt,
        zeilen: Vec::new(),
        ohne: None,
        posten: p,
    };
    match b.posten.zustand {
        Zustand::Bestand => return b,
        Zustand::Ungeklaert => {
            b.offen = Some("Offen ist, ob dieses Bauteil schon steht oder neu gebaut wird.".into());
            return b;
        }
        Zustand::Neubau | Zustand::Rueckbau => {}
    }
    if b.offen.is_some() {
        return b;
    }
    if let Some(z) = einzelpreis(&b.posten, c) {
        b.herkunft = Herkunft::Einzelpreis;
        b.zeilen.push(z);
        return b;
    }
    let (herkunft, z) = match a.typen.get(&b.typ) {
        Some(z) if a.agent.contains_key(&b.typ) => (Herkunft::Agent, Some(z.clone())),
        Some(z) => (Herkunft::Gewaehlt, Some(z.clone())),
        None => (Herkunft::Vorschlag, vorschlag(&b.posten, im_daemmsystem)),
    };
    match z {
        Some(Zuordnung::Positionen { liste }) => {
            b.zeilen = liste.iter().map(|x| zeile(&b.posten, x, k, &c.fortschreibung.kurse)).collect();
            b.herkunft = herkunft;
        }
        Some(Zuordnung::Ohne { grund }) => {
            b.ohne = Some(grund);
            b.herkunft = herkunft;
        }
        None => b.offen = Some("Es ist noch keine Preisposition gewählt.".into()),
    }
    b
}

/// Kosten aus Mengen, Ansätzen und Preisverzeichnis. Rechnet ohne Geometrie und
/// ist deshalb auch für einen Entwurf im Bereich „Baukosten“ schnell genug.
pub(crate) fn berechnen(
    posten: Vec<Posten>,
    c: &Costs,
    k: Option<&Katalog>,
    bgf: Option<f64>,
) -> Gebaeudekosten {
    let systeme = zuordnung::daemmsysteme(&posten, &c.gebaeude);
    let mut g = Gebaeudekosten { bgf, quelle: k.map(katalog::quelle), ..Default::default() };
    let mut gruppen: BTreeMap<&str, Summe> = BTreeMap::new();
    let mut geschosse: BTreeMap<usize, Summe> = BTreeMap::new();
    for p in posten {
        let im_system = systeme.contains(&p.kennung);
        let b = bewerten(p, c, k, im_system);
        if !b.zaehlt() {
            g.bestand += 1;
            g.bauteile.push(b);
            continue;
        }
        let (betrag, offen) = (b.cent(), !b.vollstaendig());
        g.netto += betrag;
        g.gezaehlt += 1;
        g.offen += usize::from(offen);
        g.ungeklaert += usize::from(b.posten.zustand == Zustand::Ungeklaert);
        g.vorschlaege += usize::from(b.herkunft == Herkunft::Vorschlag && b.ohne.is_none());
        if b.herkunft == Herkunft::Agent {
            g.agent += 1;
            g.agent_cent += betrag;
            let geschaetzt = b.zeilen.iter().filter(|z| z.quelle.starts_with(luecken::SCHAETZUNG));
            g.geschaetzt += geschaetzt.filter_map(|z| z.cent).sum::<i64>();
        }
        if offen && b.posten.offen.is_none() {
            *g.offene_mengen.entry(b.posten.einheit).or_default() += b.posten.menge;
        }
        for s in [
            gruppen.entry(gruppe(&b.posten)).or_default(),
            geschosse.entry(b.posten.geschoss).or_default(),
        ] {
            s.cent += betrag;
            s.bauteile += 1;
            s.offen += usize::from(offen);
        }
        g.bauteile.push(b);
    }
    let reihe = GRUPPEN.iter().map(|x| x.0).chain(["Weitere Bauteile"]);
    g.gruppen = reihe.filter_map(|t| gruppen.remove(t).map(|s| Summe { titel: t.into(), ..s })).collect();
    g.geschosse = geschosse.into_iter().collect();
    (g.nebenkosten, g.mwst) = aufschlaege(g.netto, c.gebaeude.nebenkosten, c.gebaeude.mwst);
    g
}
/// Nebenkosten und Mehrwertsteuer in Cent. Ohne Prozentsatz fehlt der Betrag.
pub(crate) fn aufschlaege(netto: i64, nebenkosten: Option<f64>, mwst: Option<f64>) -> (Option<i64>, Option<i64>) {
    let anteil = |v: i64, p: f64| (v as f64 * p / 100.).round() as i64;
    let n = nebenkosten.map(|p| anteil(netto, p));
    (n, mwst.map(|p| anteil(netto + n.unwrap_or(0), p)))
}

/// Ergebnis für die Kennzahlenleiste. Der erste Wert heißt immer
/// „Baukosten netto“ und steht in EUR.
pub(crate) fn stand(g: &Gebaeudekosten) -> Stand {
    let mut s = Stand::default();
    if g.gezaehlt == 0 {
        s.offen.push("Noch keine neuen Bauteile gezeichnet.".into());
        return s;
    }
    let wert = |name: &str, wert, einheit: &str| Kennwert { name: name.into(), wert, einheit: einheit.into() };
    let bepreist = g.bauteile.iter().any(|b| b.zeilen.iter().any(|z| z.cent.is_some()));
    if bepreist {
        s.werte.push(wert("Baukosten netto", euro(g.netto), "EUR"));
        if let Some(v) = g.je_quadratmeter() {
            s.werte.push(wert("Kosten je m² Bruttogrundfläche", v, "EUR/m²"));
        }
        if g.nebenkosten.is_some() || g.mwst.is_some() {
            s.werte.push(wert("Baukosten mit Aufschlägen", euro(g.gesamt()), "EUR"));
        }
    }
    if let Some(v) = g.offener_anteil() {
        s.werte.push(wert(OFFENER_ANTEIL, v, "%"));
    }
    s.guete = if !bepreist {
        // Ohne Betrag stünde sonst der offene Anteil in der Leiste.
        s.werte.clear();
        Guete::Offen
    } else if g.offen > 0 || g.vorschlaege > 0 || g.agent > 0 {
        Guete::Ueberschlag
    } else {
        Guete::Gerechnet
    };
    if g.vorschlaege > 0 {
        let quelle = g.quelle.as_deref().unwrap_or("ohne Preisverzeichnis");
        s.annahmen.push(format!("{} Bauteile rechnen mit einem Preisvorschlag der App. Quelle: {quelle}.", g.vorschlaege));
    }
    if g.agent > 0 {
        s.annahmen.push(format!(
            "{} Bauteile mit zusammen {} rechnen mit einem unbestätigten Preis des KI-Agenten. Davon sind {} geschätzt, ohne amtliche Position.",
            g.agent,
            geld(g.agent_cent),
            geld(g.geschaetzt)
        ));
    }
    // KOS-04 · Werte und Ausführungen, die im Modell noch fehlen.
    let werte: BTreeSet<_> =
        g.bauteile.iter().flat_map(|b| &b.zeilen).filter_map(|z| zuordnung::annahme(&z.leistung)).collect();
    if !werte.is_empty() {
        let liste: Vec<_> = werte.iter().take(6).map(|(name, wert)| format!("{name} {wert}")).collect();
        let mehr = match werte.len() {
            0..=6 => String::new(),
            n => format!(" und {} weitere", n - 6),
        };
        s.annahmen.push(format!(
            "Angenommen, bis Statik und Ausführung feststehen: {}{mehr}. Im Bereich „Baukosten“ prüfen.",
            liste.join("; ")
        ));
    }
    if g.quelle.is_none() {
        s.offen.push("Das Richtpreisverzeichnis fehlt auf diesem Rechner. Unter „Richtpreise“ laden. Eigene Preise gelten trotzdem.".into());
    }
    if g.bgf.is_none() {
        s.offen.push("Die Bruttogrundfläche steht erst fest, wenn die Außenwände in jedem Geschoss einen Raum umschließen.".into());
    }
    if g.ungeklaert > 0 {
        if bepreist { s.werte.push(wert(PHASEN_OFFEN, g.ungeklaert as f64, "Bauteile")); }
        s.meldungen.push(Meldung {
            stufe: Stufe::Warnung,
            text: format!("Bei {} Bauteilen ist offen, ob sie schon stehen oder neu gebaut werden.", g.ungeklaert),
            rat: Some("Im Bereich „Baukosten“ Bestand oder Neubau wählen.".into()),
            ort: None,
        });
    }
    let geaendert = g.bauteile.iter().filter(|b| b.zeilen.iter().any(|z| z.hinweis.is_some())).count();
    if geaendert > 0 {
        s.meldungen.push(Meldung {
            stufe: Stufe::Warnung,
            text: format!("Bei {geaendert} Bauteilen hat sich der amtliche Text der Preisposition geändert."),
            rat: Some("Im Bereich „Baukosten“ prüfen, ob die Position noch passt.".into()),
            ort: None,
        });
    }
    // Die Typen mit den meisten offenen Bauteilen zuerst.
    let mut typen: Vec<_> = g.typen().into_iter().filter(|t| t.offen > 0).collect();
    typen.sort_by_key(|t| std::cmp::Reverse(t.offen));
    for t in typen.iter().take(8) {
        let bauteil = t.bauteile.iter().map(|i| &g.bauteile[*i]).find(|b| !b.vollstaendig());
        let grund = bauteil.and_then(Bauteil::grund).unwrap_or("Der Preis fehlt.");
        s.offen.push(format!("{} ({} Bauteile): {grund}", t.titel, t.offen));
    }
    if typen.len() > 8 {
        s.offen.push(format!("Dazu {} weitere Bauteiltypen ohne vollständigen Preis.", typen.len() - 8));
    }
    s
}

/// Hinweis bei mehreren Häusern. Gerechnet wird das Haus in der Zeichnung.
pub(crate) fn nur_dieses_haus(book: &crate::detail::Book) -> Option<String> {
    let g = &book.hausgruppe;
    let h = g.aktiv().filter(|_| g.haeuser.len() > 1)?;
    Some(format!("Gerechnet ist nur {}. Die übrigen Häuser und die Fugen dazwischen zählen hier nicht mit.", h.name))
}

/// Mengen, Bruttogrundfläche und Kosten in einem Lauf. `None` heißt abgebrochen.
pub(crate) fn gebaeude(
    speicher: &mut Speicher,
    doc: &crate::kern::Doc,
    book: &crate::detail::Book,
    k: Option<&Katalog>,
    abbruch: &Abbruch,
) -> Option<Gebaeudekosten> {
    let posten = speicher.liste(doc, book, abbruch)?;
    let bgf = mengenliste::bruttogrundflaeche(doc, book);
    (!abbruch.gesetzt()).then(|| berechnen(posten, &book.costs, k, bgf))
}

pub(crate) struct Kosten;
/// Mengen des letzten Laufs. Nur Geändertes rechnet neu.
static SPEICHER: Mutex<Option<Speicher>> = Mutex::new(None);

impl Rechner for Kosten {
    fn fach(&self) -> Fach {
        Fach::Kosten
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        let mut speicher = SPEICHER.lock().unwrap_or_else(|e| e.into_inner());
        let k = katalog::fuer(&m.book);
        let g = gebaeude(speicher.get_or_insert_with(Speicher::default), &m.doc, &m.book, k.as_deref(), abbruch);
        Ok(g.map(|g| {
            let mut s = stand(&g);
            kostenfortschreibung::einordnen(&mut s, &m.doc, &m.book, &g, k.as_deref()); // PLN-10
            // Etwa eine noch nicht festgelegte Ausgabe der Richtpreise.
            if let (Some(_), Some((was, _))) = (&k, m.book.richtpreise.stand().hinweis()) {
                s.annahmen.push(was);
            }
            s.annahmen.extend(nur_dieses_haus(&m.book));
            s
        }))
    }
}
