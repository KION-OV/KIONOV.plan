//! Welche Preispositionen gehören zu welchem Bauteiltyp? Die Wahl gilt für alle
//! gleichen Bauteile und liegt im Projekt. Ohne Wahl schlägt [`vorschlag`]
//! etwas vor. Ein Vorschlag wird nie gespeichert.
use crate::{
    kosten::Rate,
    mitrechnung::mengenliste::{klassenzahl, Einheit, Einheit::*, Posten, Zustand, GLASVORDACH},
    richtpreise::Bezug,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Kostenansätze für das ganze Gebäude. Teil von [`crate::kosten::Costs`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Ansaetze {
    /// Bauteiltyp aus [`typ`] und seine gewählten Positionen.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub typen: BTreeMap<String, Zuordnung>,
    /// Aufschlag in Prozent auf die Baukosten. Nur nach ausdrücklicher Wahl.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nebenkosten: Option<f64>,
    /// Mehrwertsteuer in Prozent auf Baukosten und Nebenkosten.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mwst: Option<f64>,
    /// Bauteile ohne eigene Stufe in Geschossen, die schon im Bestand stehen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ohne_stufe: Option<OhneStufe>,
    /// KOS-05 · Bauteiltypen mit einem noch nicht bestätigten Preis des
    /// KI-Agenten und seine Begründung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub agent: BTreeMap<String, String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OhneStufe {
    Bestand,
    Neubau,
}
impl OhneStufe {
    pub fn zustand(self) -> Zustand {
        match self {
            Self::Bestand => Zustand::Bestand,
            Self::Neubau => Zustand::Neubau,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Zuordnung {
    Positionen { liste: Vec<Ansatz> },
    /// Kein eigener Preis, etwa weil ein anderes Bauteil ihn schon enthält.
    Ohne { grund: String },
}

/// Eine Preisposition für ein Bauteil. Menge des Bauteils in `aus` mal
/// `faktor` ergibt die Abrechnungsmenge in `einheit`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ansatz {
    pub leistung: String,
    pub preis: Preis,
    pub einheit: Einheit,
    pub aus: Einheit,
    /// Ohne Wert bleibt der Betrag offen, etwa beim Bewehrungsgehalt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faktor: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Preis {
    /// Position ohne Jahrespräfix. Steht nur in Vorschlägen und Aufträgen.
    Kodex(String),
    /// Position im Projekt. Sie findet sich auch in einer neuen Ausgabe wieder.
    Position(Bezug),
    /// Eigener Preis mit Quelle und Datum.
    Eigen(Rate),
}
/// Trennt die Leistung von einem Umrechnungswert, den die App annimmt.
pub(super) const ANGENOMMEN: &str = ", angenommen ";
/// Leistung und angenommener Wert, etwa „Betonstahl“ und „80 kg je m³“.
pub(crate) fn annahme(leistung: &str) -> Option<(&str, &str)> {
    leistung.split_once(ANGENOMMEN)
}
impl Ansatz {
    /// Setzt einen eigenen Umrechnungswert. Er ist keine Annahme der App mehr.
    pub fn eigener_wert(&mut self, faktor: f64) {
        self.faktor = Some(faktor).filter(|f| *f > 0.);
        if let Some((name, _)) = annahme(&self.leistung) {
            self.leistung = name.to_owned();
        }
    }
}
impl Preis {
    /// Kodex der Position ohne Jahrespräfix.
    pub fn stamm(&self) -> Option<&str> {
        match self {
            Self::Kodex(k) => Some(k),
            Self::Position(b) => Some(&b.stamm),
            Self::Eigen(_) => None,
        }
    }
}

impl Ansaetze {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> Result<(), String> {
        if self.typen.len() > 5000 {
            return Err("Zu viele Zuordnungen von Preisen.".into());
        }
        for (typ, z) in &self.typen {
            if typ.is_empty() || typ.len() > 300 || typ.split('|').count() != 3 {
                return Err("Die Zuordnung nennt einen unbekannten Bauteiltyp.".into());
            }
            z.pruefe()?;
        }
        for (typ, grund) in &self.agent {
            if !self.typen.contains_key(typ) || grund.chars().count() > 400 || grund.chars().any(char::is_control) {
                return Err("Eine Begründung des KI-Agenten gehört zu keinem Preis.".into());
            }
        }
        for (v, name) in [(self.nebenkosten, "Nebenkosten"), (self.mwst, "Mehrwertsteuer")] {
            if v.is_some_and(|v| !(0.0..=100.).contains(&v)) {
                return Err(format!("{name}: Einen Wert zwischen 0 und 100 % eingeben."));
            }
        }
        Ok(())
    }
}
impl Zuordnung {
    pub fn pruefe(&self) -> Result<(), String> {
        let text = |t: &str| !t.trim().is_empty() && t.chars().count() <= 200 && !t.chars().any(char::is_control);
        match self {
            Self::Ohne { grund } if text(grund) => Ok(()),
            Self::Ohne { .. } => Err("Kurz angeben, warum das Bauteil keinen eigenen Preis hat.".into()),
            Self::Positionen { liste } if liste.is_empty() || liste.len() > 12 => {
                Err("Einem Bauteil 1 bis 12 Preispositionen zuordnen.".into())
            }
            Self::Positionen { liste } => liste.iter().try_for_each(|a| {
                if !text(&a.leistung) {
                    return Err("Die Leistung braucht eine Bezeichnung mit höchstens 200 Zeichen.".into());
                }
                if a.faktor.is_some_and(|f| !(f > 0. && f <= 100_000.)) {
                    return Err(format!("{}: Der Umrechnungswert muss größer als 0 und höchstens 100.000 sein.", a.leistung));
                }
                match &a.preis {
                    Preis::Position(b) => b.pruefe(),
                    Preis::Kodex(_) => Err(format!("{}: Der Bezug zum Richtpreisverzeichnis fehlt.", a.leistung)),
                    Preis::Eigen(r) if r.unit.is_none() => Err(format!("{}: Der Preis fehlt.", a.leistung)),
                    Preis::Eigen(r) => r.check(),
                }
            }),
        }
    }
    /// Ein Dämmsystem enthält Kleber, Armierung und Außenputz.
    pub fn daemmsystem(&self) -> bool {
        matches!(self, Self::Positionen { liste }
            if liste.iter().any(|a| a.preis.stamm().is_some_and(|k| k.starts_with("02.12.03."))))
    }
}

/// Schlüssel für gleiche Bauteile: Bauteilart, Baustoff und Dicke in Millimetern.
pub(crate) fn typ(p: &Posten) -> String {
    let mm = p.dicke.map_or(String::new(), |d| {
        let t = format!("{:.1}", d * 1000.);
        t.strip_suffix(".0").map_or(t.clone(), str::to_owned)
    });
    let stoff: String = p.baustoff.as_deref().unwrap_or_default().replace('|', "/").chars().take(120).collect();
    format!("{}|{stoff}|{mm}", p.art)
}

/// Wände, deren Dämmung als Dämmsystem mit Putz abgerechnet wird.
pub(crate) fn daemmsysteme(posten: &[Posten], a: &Ansaetze) -> BTreeSet<String> {
    posten
        .iter()
        .filter(|p| p.art == "wand/daemmung")
        .filter(|p| match a.typen.get(&typ(p)) {
            Some(z) => z.daemmsystem(),
            None => vorschlag(p, false).is_some_and(|z| z.daemmsystem()),
        })
        .map(|p| p.kennung.clone())
        .collect()
}

fn kodex(leistung: &str, kodex: &str, einheit: Einheit, aus: Einheit, faktor: f64) -> Ansatz {
    Ansatz { leistung: leistung.into(), preis: Preis::Kodex(kodex.into()), einheit, aus, faktor: Some(faktor) }
}
/// Position, die das Bauteil in ihrer eigenen Einheit abrechnet.
fn eins(leistung: &str, k: &str, einheit: Einheit) -> Vec<Ansatz> {
    vec![kodex(leistung, k, einheit, einheit, 1.)]
}
/// KOS-04 · Position mit angenommenem Umrechnungswert. Der Wert steht im Text
/// und lässt sich im Bereich „Baukosten“ überschreiben.
fn angenommen(leistung: &str, wert: &str, k: &str, einheit: Einheit, aus: Einheit, faktor: f64) -> Ansatz {
    let text = format!("{leistung}{ANGENOMMEN}{wert} {} je {}", einheit.kurz(), aus.kurz());
    kodex(&text, k, einheit, aus, faktor)
}
/// Position für eine Ausführung, die im Modell noch fehlt. Die Annahme steht
/// im Text und gilt, bis jemand eine andere Position wählt.
fn vermutet(leistung: &str, wahl: &str, k: &str, einheit: Einheit) -> Vec<Ansatz> {
    eins(&format!("{leistung}{ANGENOMMEN}{wahl}"), k, einheit)
}
/// Zahl für einen Text mit Komma.
fn komma(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
/// Betonstahl mit angenommenem Gehalt je m³ Beton. Den genauen Gehalt liefert
/// die Statik. Die Werte sind eigene Ansätze für den Überschlag.
fn bewehrung(kg: f64) -> Ansatz {
    angenommen("Betonstahl", &format!("{kg:.0}"), "02.05.01.01.A", Kilogramm, Kubikmeter, kg)
}
const STAHL_WAND: f64 = 70.;
const STAHL_DECKE: f64 = 100.;
const STAHL_BODENPLATTE: f64 = 80.;
const STAHL_STREIFEN: f64 = 50.;
const STAHL_EINZEL: f64 = 80.;
const STAHL_TREPPE: f64 = 120.;
const STAHL_STUETZE: f64 = 150.;
const STAHL_BALKON: f64 = 130.;
/// Übliche Sparren im Überschlag: 8 cm breit, 70 cm Abstand, 20 cm hoch, wenn
/// die Höhe nicht aus der Dämmlage folgt.
const SPARREN: (f64, f64, f64) = (0.08, 0.70, 0.20);
fn beton(gruendung: bool) -> Ansatz {
    let k = if gruendung { "02.04.80.15.E" } else { "02.04.80.15.D" };
    kodex("Beton C25/30", k, Kubikmeter, Kubikmeter, 1.)
}

/// Steht im Vorschlag, wenn das Verzeichnis die genaue Dicke nicht führt.
const NAECHSTE: &str = "nächste Dicke im Verzeichnis";

/// Mauerwerk nach der Dicke der Position. Fehlt sie im Verzeichnis, gilt die
/// nächste größere bis 30 mm darüber, darüber hinaus gibt es keinen Vorschlag.
fn mauerwerk(mm: f64) -> Option<Vec<Ansatz>> {
    if let Some(l) = mauerwerk_genau(mm) {
        return Some(l);
    }
    let naechste = [80., 120., 175., 240.].into_iter().find(|d| (mm..=mm + 30.5).contains(d))?;
    let mut l = mauerwerk_genau(naechste)?;
    for a in &mut l {
        a.leistung.push_str(&format!(" ({NAECHSTE})"));
    }
    Some(l)
}
fn mauerwerk_genau(mm: f64) -> Option<Vec<Ansatz>> {
    let passt = |v: f64| (mm - v).abs() < 0.5;
    let bereich = |a: f64, b: f64| (a - 0.5..=b + 0.5).contains(&mm);
    Some(if passt(80.) {
        eins("Trennwand aus Langlochziegeln, 8 cm", "02.07.03.04.B", Quadratmeter)
    } else if passt(120.) {
        eins("Trennwand aus Langlochziegeln, 12 cm", "02.07.03.03.B", Quadratmeter)
    } else if passt(175.) {
        eins("Mauerwerk aus Hochlochziegeln, 17,5 cm", "02.07.01.08.D", Kubikmeter)
    } else if passt(240.) {
        eins("Mauerwerk aus Hochlochziegeln, 24 cm", "02.07.01.08.E", Kubikmeter)
    } else if bereich(241., 300.) {
        eins("Mauerwerk aus Leichtziegeln, 24 bis 30 cm", "02.07.01.04.D", Kubikmeter)
    } else if passt(365.) {
        eins("Mauerwerk aus Planziegeln, 36,5 cm", "02.07.01.09.C", Kubikmeter)
    } else if bereich(310., 380.) {
        eins("Mauerwerk aus Leichtziegeln, 31 bis 38 cm", "02.07.01.04.E", Kubikmeter)
    } else if passt(425.) {
        eins("Mauerwerk aus Planziegeln, 42,5 cm", "02.07.01.09.D", Kubikmeter)
    } else if passt(490.) {
        eins("Mauerwerk aus Planziegeln, 49 cm", "02.07.01.09.E", Kubikmeter)
    } else if bereich(491., 520.) {
        // Abgerechnet wird das Volumen, die Dicke ändert den Preis kaum.
        eins("Mauerwerk aus Planziegeln wie 49 cm", "02.07.01.09.E", Kubikmeter)
    } else {
        return None;
    })
}
/// Dämmsystem mit 10 cm Grunddicke und Aufpreis je weiterem Zentimeter. Das
/// Verzeichnis führt nur gerade Zentimeter, sonst gilt der nächste volle.
fn daemmsystem(stoff: &str, mm: f64) -> Option<Vec<Ansatz>> {
    let stamm = match stoff {
        "Mineralwolle" => "02.12.03.01",
        "Holzfaser" => "02.12.03.04",
        _ => return None,
    };
    // Fehlende Zentimeter über der Grunddicke, aufgerundet auf gerade Werte.
    let mehr = ((mm / 10. - 10.) / 2. - 0.03).ceil() * 2.;
    let zugabe = 100. + mehr * 10. - mm;
    if mehr < 0. || zugabe > 10.5 {
        return None;
    }
    let genau = if zugabe > 0.6 { format!(" ({NAECHSTE})") } else { String::new() };
    let text = format!("Dämmsystem mit {stoff}, 10 cm, mit Außenputz{genau}");
    let mut out = eins(&text, &format!("{stamm}.A"), Quadratmeter);
    if mehr > 0. {
        let text = format!("Dämmsystem, Aufpreis für {mehr:.0} cm mehr Dicke");
        out.push(kodex(&text, &format!("{stamm}.B"), Quadratmeter, Quadratmeter, mehr));
    }
    Some(out)
}
/// Position aus einer Reihe gleicher Leistungen mit fester Dicke in mm.
fn nach_dicke(leistung: &str, stamm: &str, mm: f64, reihe: &[(f64, &str)]) -> Option<Vec<Ansatz>> {
    let (dicke, k) = reihe.iter().find(|r| (r.0 - mm).abs() < 0.5)?;
    Some(eins(&format!("{leistung}, {dicke:.0} mm"), &format!("{stamm}.{k}"), Quadratmeter))
}

/// Wie [`nach_dicke`], abgerechnet nach Länge.
fn nach_mass(leistung: &str, stamm: &str, mm: f64, reihe: &[(f64, &str)]) -> Option<Vec<Ansatz>> {
    let (mass, k) = reihe.iter().find(|r| (r.0 - mm).abs() < 0.5)?;
    Some(eins(&format!("{leistung} {mass:.0} mm"), &format!("{stamm}.{k}"), Meter))
}

fn daemmung_im_erdreich(mm: f64) -> Option<Vec<Ansatz>> {
    nach_dicke(
        "Dämmung im Erdreich aus Extruderschaum",
        "02.12.01.10",
        mm,
        &[(30., "A"), (40., "B"), (50., "C"), (100., "D"), (140., "E"), (160., "F"), (180., "G"), (200., "H")],
    )
}
/// KOS-03 · Dreh- und zweiflügelige Türen mit 60 oder 120 Minuten Feuerschutz.
/// Das Verzeichnis führt feste Breiten bei 2,15 m Höhe. Für Schiebetüren, Tore,
/// 30 Minuten und reinen Rauchschutz fehlt eine passende Position.
fn schutztuer(p: &Posten, stoff: &str, mm: f64) -> Option<Vec<Ansatz>> {
    let (bauart, klasse) = stoff.rsplit_once(" · ")?;
    let klasse = klassenzahl(klasse).filter(|k| matches!(*k, "60" | "120"))?;
    if bauart.starts_with("Glastür Drehflügel") {
        let k = if klasse == "60" { "03.06.03.03.A" } else { "03.06.03.03.B" };
        return Some(eins(&format!("Brandschutztür aus Glas, {klasse} Minuten"), k, Quadratmeter));
    }
    let breit: &[(f64, &str)] = match (bauart, klasse) {
        ("Innentür Drehflügel" | "Haustür", "60") => {
            &[(900., "K"), (1000., "L"), (1100., "M"), (1200., "N"), (1300., "O")]
        }
        ("Innentür Drehflügel" | "Haustür", _) => &[(1000., "S"), (1100., "T"), (1200., "U"), (1300., "V")],
        ("Tür zweiflügelig", "60") => &[(1400., "P"), (2000., "Q")],
        ("Tür zweiflügelig", _) => &[(1400., "W"), (2000., "X")],
        _ => return None,
    };
    let hoehe = p.menge_in(Quadratmeter)? / mm * 1000.;
    if !(2.095..=2.155).contains(&hoehe) {
        return None;
    }
    let (b, k) = breit.iter().find(|r| (mm - 0.5..=mm + 30.5).contains(&r.0))?;
    let genau = if (b - mm).abs() < 0.5 { "" } else { " (nächste Breite im Verzeichnis)" };
    let text = format!("Brandschutztür aus Stahl, {klasse} Minuten, {b:.0} mm breit{genau}");
    Some(eins(&text, &format!("03.06.03.01.{k}"), Stueck))
}
/// Druckfeste Mineralfaser auf dem Flachdach. Eine Gefälledämmung zählt mit der
/// mittleren Dicke, über 20 cm liegt sie in zwei Lagen.
fn druckfest(mm: f64) -> Option<Vec<Ansatz>> {
    const REIHE: [(f64, &str); 8] =
        [(60., "F"), (80., "G"), (100., "H"), (120., "I"), (140., "J"), (160., "K"), (180., "L"), (200., "M")];
    let lage = |mm: f64| {
        let (d, k) = REIHE.iter().find(|r| (mm - 0.5..=mm + 20.5).contains(&r.0))?;
        let genau = if (d - mm).abs() < 0.5 { String::new() } else { format!(" ({NAECHSTE})") };
        let text = format!("Druckfeste Mineralfaserdämmung, {d:.0} mm{genau}");
        Some(eins(&text, &format!("07.01.04.02.{k}"), Quadratmeter))
    };
    if mm <= 200.5 {
        return lage(mm);
    }
    let mut l = lage(160.)?;
    l.extend(lage(mm - 160.)?);
    l.extend(eins("Dämmung, Aufpreis für zwei Lagen", "07.01.04.02.N", Quadratmeter));
    Some(l)
}
/// Flexible Holzfaser zwischen den Sparren, über 16 cm in zwei gleichen Lagen.
fn holzfaser_im_sparren(mm: f64) -> Option<Vec<Ansatz>> {
    const REIHE: [(f64, &str); 7] =
        [(40., "A"), (60., "B"), (80., "C"), (100., "D"), (120., "E"), (140., "F"), (160., "G")];
    let name = "Holzfaserdämmung zwischen den Sparren";
    if mm <= 160.5 {
        return nach_dicke(name, "07.01.04.11", mm, &REIHE);
    }
    let mut l = nach_dicke(&format!("{name}, zwei Lagen"), "07.01.04.11", mm / 2., &REIHE)?;
    l[0].faktor = Some(2.);
    Some(l)
}
/// Sparrenholz je m² Dach. Die Dämmlage ist so hoch wie der Sparren.
fn sparrenholz(mm: f64) -> Ansatz {
    let holz = mm / 1000. * SPARREN.0 / SPARREN.1;
    angenommen("Sparrenholz", &komma(holz, 3), "07.01.02.02.A", Kubikmeter, Quadratmeter, holz)
}
/// Trittschalldämmung nach der Dicke ohne Last.
fn trittschall(stoff: &str, mm: f64) -> Option<Vec<Ansatz>> {
    let (d, k) = [(20., "A"), (30., "B")].into_iter().find(|r| (r.0 - 0.5..=r.0 + 5.5).contains(&mm))?;
    let k = format!("02.12.02.09.{k}");
    Some(if stoff.is_empty() {
        vermutet("Trittschalldämmung", &format!("Mineralwolle {d:.0} mm"), &k, Quadratmeter)
    } else {
        eins(&format!("Trittschalldämmung aus Mineralwolle, {d:.0} mm"), &k, Quadratmeter)
    })
}
/// Rechteckige Stütze aus Stahlbeton. Der Umfang folgt aus Volumen und Länge,
/// genau stimmt er beim Quadrat.
fn betonstuetze(p: &Posten) -> Option<Vec<Ansatz>> {
    let (v, l) = (p.menge_in(Kubikmeter)?, p.menge_in(Meter).filter(|l| *l > 0.)?);
    let umfang = 4. * (v / l).sqrt();
    Some(vec![
        beton(false),
        angenommen("Schalung der Stütze", &komma(umfang, 2), "02.04.75.01.A", Quadratmeter, Meter, umfang),
        bewehrung(STAHL_STUETZE),
    ])
}
/// Wandstück in der Höhe des Bodenaufbaus. Das Modell nennt dort nur das
/// Volumen je Baustoff.
fn wandfuss(stoff: &str) -> Option<Vec<Ansatz>> {
    Some(match stoff {
        "Mauerwerk" => vermutet("Mauerwerk am Wandfuß", "Hochlochziegel 24 cm", "02.07.01.08.E", Kubikmeter),
        // Zwei Seiten einer Wand von 20 cm.
        "Stahlbeton" => vec![
            beton(false),
            angenommen("Schalung am Wandfuß", "10", "02.04.72.02.B", Quadratmeter, Kubikmeter, 10.),
            bewehrung(STAHL_WAND),
        ],
        // Putz von 15 mm Dicke.
        "Innenputz" => vec![angenommen("Innenputz am Wandfuß", "67", "02.09.01.03.A", Quadratmeter, Kubikmeter, 67.)],
        _ => return None,
    })
}
/// Runder Zug aus Schamotte, Mineralfaser und Mantelstein.
fn zug(klein: &str, mm: f64) -> Option<Vec<Ansatz>> {
    if !klein.starts_with("rund") || !["innenrohr schamott", "mineral", "mantelstein"].iter().all(|t| klein.contains(t)) {
        return None;
    }
    let reihe = [(140., "B"), (160., "C"), (180., "D"), (200., "E")];
    nach_mass("Schornstein mit Schamotterohr, Durchmesser", "02.13.01.02", mm, &reihe)
}

/// Vorschlag der App für ein Bauteil. `im_daemmsystem` ist wahr, wenn die
/// Dämmung derselben Wand den Außenputz schon enthält. Passt keine Position
/// eindeutig, gibt es keinen Vorschlag und der Preis bleibt offen.
pub(crate) fn vorschlag(p: &Posten, im_daemmsystem: bool) -> Option<Zuordnung> {
    let stoff = p.baustoff.as_deref().unwrap_or_default();
    let mm = p.dicke.unwrap_or_default() * 1000.;
    let klein = stoff.to_lowercase();
    let hat = |t: &str| klein.contains(t);
    let liste = match p.art.as_str() {
        "wand/kern" | "wand/schliessung" if stoff == "Mauerwerk" => mauerwerk(mm)?,
        "wand/kern" | "wand/schliessung" | "gruendung/kellerwand" | "schacht/wand" if stoff == "Stahlbeton" => vec![
            beton(false),
            kodex("Schalung auf beiden Seiten", "02.04.72.02.B", Quadratmeter, Quadratmeter, 2.),
            bewehrung(STAHL_WAND),
        ],
        "wand/kern" if stoff == "Brettsperrholz" => nach_dicke(
            "Wand aus Brettsperrholz",
            "07.01.10.02",
            mm,
            &[(80., "A"), (100., "B"), (120., "C"), (140., "D"), (160., "E")],
        )?,
        // Am Deckenrand läuft das Dämmsystem der Wand durch.
        "wand/daemmung" | "wand/randdaemmung" => daemmsystem(stoff, mm)?,
        "decke/rand" if stoff == "Stahlbeton" => vec![beton(false), bewehrung(STAHL_DECKE)],
        "wand/aussenputz" if im_daemmsystem => {
            return Some(Zuordnung::Ohne { grund: "Im Dämmsystem enthalten".into() });
        }
        "wand/aussenputz" => {
            let mut l = eins("Außenputz", "02.09.01.04.A", Quadratmeter);
            l.extend(eins("Fassadenanstrich", "04.01.02.04.B", Quadratmeter));
            l
        }
        "wand/innenputz" | "ausbau/deckenputz" => {
            let mut l = eins("Innenputz", "02.09.01.03.A", Quadratmeter);
            l.extend(eins("Innenanstrich", "04.01.03.03.A", Quadratmeter));
            l
        }
        "wand/perimeterdaemmung" => daemmung_im_erdreich(mm)?,
        "gruendung/bodenplatte" => vec![
            beton(true),
            // Randfläche aus Umfang mal Plattendicke.
            kodex("Schalung am Plattenrand", "02.04.71.01.A", Quadratmeter, Meter, mm / 1000.),
            bewehrung(STAHL_BODENPLATTE),
        ],
        // Bis 30 cm Dicke wie eine Geschossdecke, nach der Fläche geschalt.
        "balkon/platte" if mm <= 300.5 => vec![
            beton(false),
            kodex("Schalung der Balkonplatte", "02.04.73.01.A", Quadratmeter, Quadratmeter, 1.),
            bewehrung(STAHL_BALKON),
        ],
        "gruendung/streifenfundament" => vec![beton(true), bewehrung(STAHL_STREIFEN)],
        "gruendung/einzelfundament" => vec![beton(true), bewehrung(STAHL_EINZEL)],
        "decke/platte" | "dach/platte" | "dach/tragschicht" if stoff == "Stahlbeton" => {
            let mut l = vec![beton(false)];
            if mm <= 300.5 {
                l.push(kodex("Schalung der Decke", "02.04.73.01.A", Quadratmeter, Quadratmeter, 1.));
            }
            l.push(bewehrung(STAHL_DECKE));
            l
        }
        "decke/platte" | "dach/tragschicht" if stoff == "Brettsperrholz" => nach_dicke(
            "Decke aus Brettsperrholz",
            "07.01.12.01",
            mm,
            &[
                (100., "A"),
                (120., "B"),
                (140., "C"),
                (160., "D"),
                (180., "E"),
                (200., "F"),
                (220., "G"),
                (240., "I"),
                (260., "J"),
                (280., "K"),
            ],
        )?,
        "decke/balken" => eins("Deckenbalken aus Fichte", "07.01.11.01.A", Kubikmeter),
        "boden/estrich" if (49.5..=100.5).contains(&mm) => {
            let mut l = eins("Schwimmender Estrich, 5 cm", "02.10.03.01A.01", Quadratmeter);
            let mehr = mm - 50.;
            if mehr > 0.5 {
                // Der Aufpreis steht je m² und Zentimeter. Als Volumen der
                // Mehrdicke zählt er nicht noch einmal die ersten 5 cm.
                l.push(kodex("Estrich, Aufpreis für die Mehrdicke", "02.10.03.04.A", Kubikmeter, Quadratmeter, mehr / 1000.));
            }
            l
        }
        "boden/trittschall" if stoff.is_empty() || hat("mineralwolle") => trittschall(stoff, mm)?,
        "boden/belag" if stoff.is_empty() => {
            vermutet("Bodenbelag", "Fliesen 30 × 30 cm", "05.10.01.01.B", Quadratmeter)
        }
        "boden/belag" if hat("teppich") => {
            vermutet("Textiler Bodenbelag", "Webteppich 4 bis 5 mm", "06.02.05.02.A", Quadratmeter)
        }
        // Teppichfliesen sind keine Keramik.
        "boden/belag" if hat("feinsteinzeug") || (hat("fliesen") && !hat("teppich")) => {
            eins("Bodenfliesen 30 × 30 cm", "05.10.01.01.B", Quadratmeter)
        }
        "boden/belag" if hat("parkett") => eins("Fertigparkett Eiche", "06.03.02.10.A", Quadratmeter),
        // Der Preis enthält die Abhänger. Eine Rasterdecke und eine direkt
        // befestigte Bekleidung sind andere Leistungen.
        "ausbau/unterdecke" if hat("gipskarton") && (mm - 12.5).abs() < 0.1 && !hat("loch") => {
            eins("Abgehängte Gipskartondecke", "04.05.01.02.A", Quadratmeter)
        }
        // Holzleisten führt das Verzeichnis 2026 ohne Preis.
        "ausbau/sockelleiste" if hat("steinzeug") || hat("keramik") => {
            eins("Sockelleiste aus Keramik", "05.10.03.01.A", Meter)
        }
        "dach/eindeckung" if hat("ziegel") => eins("Dachziegel", "07.02.01.01.A", Quadratmeter),
        "dach/eindeckung" if hat("stehfalz") => eins("Stehfalzdeckung", "08.23.01.01.A", Quadratmeter),
        "dach/abdichtung" if hat("wurzelfest") => {
            eins("Zweilagige Dachabdichtung, wurzelfest", "02.11.20.03.D", Quadratmeter)
        }
        "dach/abdichtung" => eins("Zweilagige Dachabdichtung", "02.11.20.03.A", Quadratmeter),
        "dach/daemmung" if hat("gefälle") || hat("mineral") => druckfest(mm)?,
        "dach/daemmung" if hat("holzfaserunterdeck") => nach_dicke(
            "Holzfaserplatte mit Nut und Feder",
            "07.01.04.07",
            mm,
            &[(40., "I"), (60., "J"), (80., "A"), (100., "B"), (120., "C")],
        )?,
        "dach/daemmung" if hat("holzfaser") => nach_dicke(
            "Holzfaserdämmplatte",
            "07.01.04.06",
            mm,
            &[
                (40., "A"),
                (60., "B"),
                (80., "C"),
                (100., "D"),
                (120., "E"),
                (140., "F"),
                (160., "G"),
                (180., "H"),
                (200., "I"),
                (220., "K"),
                (240., "J"),
            ],
        )?,
        "dach/lattung" if hat("lattung und konterlattung") => {
            eins("Lattung und Konterlattung", "07.01.03.13A.13", Quadratmeter)
        }
        "dach/begruenung" if hat("dränmatte") || (hat("dränschicht") && hat("extensiv")) => {
            eins("Unterbau der extensiven Begrünung mit Schutzlage", "02.17.07.02.B", Quadratmeter)
        }
        "dach/begruenung" if hat("schutzlage") && hat("extensiv") => {
            return Some(Zuordnung::Ohne { grund: "Im Unterbau der Begrünung enthalten".into() });
        }
        "dach/begruenung" if stoff == "Substrat" || (hat("substrat") && hat("extensiv")) => {
            let mut l = nach_dicke("Substrat für extensive Begrünung", "02.17.07.04", mm, &[(80., "A"), (120., "B")])?;
            l.extend(eins("Ansaat der extensiven Begrünung", "02.17.07.05.F", Quadratmeter));
            l
        }
        "dach/abdeckung" => vermutet("Attikaabdeckung, verzinkt", "Zuschnitt 670 mm", "08.21.13.02.A", Meter),
        "dach/sparren" if hat("mineralwolle") => {
            let mut l = nach_dicke(
                "Mineralfaserdämmung zwischen den Sparren",
                "07.01.04.03",
                mm,
                &[
                    (80., "A"),
                    (100., "B"),
                    (120., "C"),
                    (140., "D"),
                    (160., "E"),
                    (180., "F"),
                    (200., "G"),
                    (240., "H"),
                ],
            )?;
            l.push(sparrenholz(mm));
            l
        }
        "dach/sparren" if hat("holzfaser") => {
            let mut l = holzfaser_im_sparren(mm)?;
            l.push(sparrenholz(mm));
            l
        }
        "dach/rinne" if stoff == "Halbrund" && mm == 0. => {
            vermutet("Halbrunde Dachrinne, verzinkt", "Zuschnitt 330 mm", "08.20.01.02.A", Meter)
        }
        "dach/rinne" => {
            let (name, stamm) = match stoff {
                "Halbrund" => ("Halbrunde Dachrinne, verzinkt, Zuschnitt", "08.20.01"),
                "Kasten" => ("Kastenrinne, verzinkt, Zuschnitt", "08.20.02"),
                _ => return None,
            };
            nach_mass(name, stamm, mm, &[(280., "01.A"), (330., "02.A"), (400., "03.A")])?
        }
        "dach/fallrohr" => nach_mass(
            "Rundes Fallrohr, verzinkt, Durchmesser",
            "08.20.11",
            mm,
            &[(80., "01.A"), (100., "02.A"), (120., "03.A")],
        )?,
        "dach/bekleidung" if hat("gipskarton") => {
            eins("Verkleidung der Dachschräge mit Gipskarton, 12,5 mm", "04.05.01.04.A", Quadratmeter)
        }
        "dach/dampfsperre" => eins("Dampfsperre", "02.11.70.02.A", Quadratmeter),
        "dach/kies" if (mm - 50.).abs() < 0.5 => eins("Schutzschicht aus Kies, 5 cm", "02.11.92.01.A", Quadratmeter),
        "dach/schneefang" => eins("Schneefang", "08.50.02.01.A", Meter),
        "treppe/massiv" => vec![
            beton(false),
            // Breite je Stufe, wie das Verzeichnis Treppenplatten abrechnet.
            kodex("Schalung der Treppe mit Stufen", "02.04.73.03.A", Meter, Meter, 1.),
            bewehrung(STAHL_TREPPE),
        ],
        // Trittflächen im Grundriss, bei 29 cm Auftritt 3,4 m Stufe je m².
        "treppe/belag" if stoff.is_empty() => vec![angenommen(
            "Stufenbelag aus Feinsteinzeug mit Setzstufe",
            "3,4",
            "05.10.03.02.A",
            Meter,
            Quadratmeter,
            3.4,
        )],
        "treppe/gelaender" | "rampe/gelaender" | "balkon/gelaender" => eins("Stahlgeländer", "03.03.02.01.A", Meter),
        "rampe/handlauf" => eins("Handlauf aus Stahl", "03.03.01.01.A", Meter),
        "tragwerk/stuetze" | "tragwerk/traeger" if stoff == "Stahl" => {
            eins("Stahlbau aus Walzprofilen", "03.01.01.01.N", Kilogramm)
        }
        "tragwerk/stuetze" if stoff == "Stahlbeton" => betonstuetze(p)?,
        "wand/fuss" => wandfuss(stoff)?,
        "balkon/trennung" => {
            vermutet("Tragendes Wärmedämmelement am Balkon", "Auskragung bis 1,50 m", "02.05.04.01.A", Meter)
        }
        "balkon/abdichtung" => vermutet("Abdichtung des Balkons", "PVC-Bahn 1,8 mm", "02.11.40.01.A", Quadratmeter),
        "decke/beplankung" if hat("holzwerkstoff") => {
            vermutet("Beplankung der Decke", "OSB-Platte 22 mm", "07.01.03.14.C", Quadratmeter)
        }
        "rueckbau/fenster" => {
            vec![angenommen("Fenster ausbauen", "1,8", "54.02.02.02A.02", Quadratmeter, Stueck, 1.8)]
        }
        "rueckbau/tuer" => vec![angenommen("Tür ausbauen", "2,0", "54.02.02.02A.02", Quadratmeter, Stueck, 2.)],
        "rueckbau/wand" => vermutet("Wand abbrechen", "Teilabbruch in Mauerwerk", "54.02.01.02.B", Kubikmeter),
        "schacht/aufzug" => {
            vermutet("Personenaufzug ohne Maschinenraum", "630 kg mit 6 Haltestellen", "16.01.01.03A.03", Stueck)
        }
        // Unterkonstruktion und Wechselrichter richten sich nach der Leistung.
        "technik/solar" if stoff == "Photovoltaik" => vermutet(
            "Photovoltaikmodul ohne Unterkonstruktion und Wechselrichter",
            "370 bis 400 Wp",
            "15.32.04.01.G",
            Stueck,
        ),
        // KOS-03 · Baugrube. Boden ohne Klasse, Abfuhr und Verbau bleiben offen.
        "erdbau/aushub" => match stoff {
            "Oberboden" => eins("Oberboden abtragen", "54.01.01.03.A", Kubikmeter),
            "Boden" | "Hinterfüllung" => eins("Aushub der Baugrube", "54.01.01.02.B", Kubikmeter),
            "Fels" => eins("Aushub in Fels", "54.01.01.15.B", Kubikmeter),
            _ => return None,
        },
        "erdbau/hinterfuellung" => match stoff {
            "aus dem Lager" => eins("Hinterfüllen mit gelagertem Boden", "54.10.02.06.B", Kubikmeter),
            "geliefert" => eins("Hinterfüllen mit geliefertem Material", "54.10.03.03.A", Kubikmeter),
            _ => return None,
        },
        "keller/abdichtung_boden" if stoff == "Bitumenbahn" && (mm - 4.).abs() < 0.05 => {
            eins("Abdichtung mit Bitumenbahn, 4 mm", "02.11.10.02.A", Quadratmeter)
        }
        "keller/schutz" if hat("extruder") || hat("xps") => daemmung_im_erdreich(mm)?,
        "keller/schutz" if hat("drainagematte") || hat("dränmatte") => {
            nach_dicke("Drainagematte", "02.11.90", mm, &[(8., "01.A"), (20., "01.B"), (23., "03.A")])?
        }
        "schornstein/zug" => zug(&klein, mm)?,
        "schornstein/reinigung" => {
            zug(&klein, mm)?;
            return Some(Zuordnung::Ohne { grund: "Im Schornstein enthalten".into() });
        }
        "schornstein/rauchrohr" => nach_mass(
            "Rauchrohr aus schwarzem Stahl, Durchmesser",
            "13.02.08.15",
            mm,
            &[(120., "A"), (130., "B"), (150., "C"), (160., "D"), (180., "E"), (200., "F")],
        )?,
        "aussen/schicht" if hat("oberboden") => eins("Oberboden liefern und andecken", "02.17.01.01.B", Kubikmeter),
        "aussen/schicht" if hat("schotter") => eins("Tragschicht aus Schotter", "54.10.05.04.A", Kubikmeter),
        "aussen/schicht" if hat("sand") && !hat("stein") && !hat("beton") => {
            eins("Schicht aus Sand", "54.10.05.02.A", Kubikmeter)
        }
        "aussen/zaun" if hat("maschendraht") => eins("Maschendrahtzaun", "03.03.04.02.A", Quadratmeter),
        "vorbau/dach" if stoff == GLASVORDACH => eins("Vordach aus Glas mit Zugstangen", "03.14.01A.01.01", Quadratmeter),
        "vorbau/zugstange" if stoff == GLASVORDACH => {
            return Some(Zuordnung::Ohne { grund: "Im Vordach enthalten".into() });
        }
        "dach/sparrenholz" => {
            // Die Lage kennt nur Längen, der Querschnitt fehlt als Zahl.
            let holz = SPARREN.0 * SPARREN.2;
            let wert = komma(holz, 3);
            vec![angenommen("Sparrenholz", &wert, "07.01.02.02.A", Kubikmeter, Meter, holz)]
        }
        "oeffnung/schutztuer" => schutztuer(p, stoff, mm)?,
        "oeffnung/fenster" => eins("Fenster aus Aluminium", "03.05.02.01.A", Quadratmeter),
        "oeffnung/innentuer" => eins("Innentür", "09.03.02.03.C", Stueck),
        "oeffnung/aussentuer" => eins("Eingangstür", "09.02.01.06.A", Stueck),
        _ => return None,
    };
    Some(Zuordnung::Positionen { liste })
}
