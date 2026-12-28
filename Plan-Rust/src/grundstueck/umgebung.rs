//! LAND-03 · Umgebung in getrennten Ebenen: Straßen, Nachbargebäude, Bäume,
//! Gewässer, Luftbilder und Vermessung. Jede Ebene nennt ihre Quelle und deren
//! Stand. Ein unbekannter Stand bleibt leer und wird gemeldet, nie geraten.
use super::flurstuecke::{lot, weg};
use super::pruefung::m;
use super::*;

pub(crate) mod bildlage; // LAND-13
pub(crate) mod koerper; // LAND-13
pub(crate) mod legende; // LAND-13

const MAX_EBENEN: usize = 24;
const MAX_OBJEKTE: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ebenenart {
    Strasse,
    Nachbar,
    Baum,
    Gewaesser,
    Luftbild,
    Vermessung,
}
impl Ebenenart {
    pub(crate) const ALLE: [Self; 6] = [Self::Strasse, Self::Nachbar, Self::Baum, Self::Gewaesser, Self::Luftbild, Self::Vermessung];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Strasse => "Straßen",
            Self::Nachbar => "Nachbargebäude",
            Self::Baum => "Bäume",
            Self::Gewaesser => "Gewässer",
            Self::Luftbild => "Luftbild",
            Self::Vermessung => "Vermessung",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Form {
    Punkt,
    Linie,
    Flaeche,
}

/// Absolute Höhen im Höhensystem der Ebene. Fehlende Höhen bleiben offen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Hoehen {
    pub gelaende: Option<f64>,
    pub traufe: Option<f64>,
    /// Oberster Punkt, etwa First oder Baumkrone.
    pub oben: Option<f64>,
}
impl Hoehen {
    pub(super) fn liste(&self) -> [Option<f64>; 3] {
        [self.gelaende, self.traufe, self.oben]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Objekt {
    pub name: String,
    pub form: Form,
    /// Gitterkoordinaten, Flächen ohne Schlusspunkt.
    pub punkte: Vec<XY>,
    #[serde(default)]
    pub hoehen: Hoehen,
}

/// Lage eines Luftbilds. Das Bild bleibt eine externe Datei.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Luftbild {
    pub karte: Karte,
    pub nord: f64,
    pub massstab: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ebene {
    pub name: String,
    pub art: Ebenenart,
    /// Herausgeber und Lizenz oder wer gemessen hat.
    pub quelle: String,
    /// Datum der Daten als JJJJ-MM-TT, leer wenn unbekannt.
    pub stand: String,
    /// Höhensystem der Objekthöhen, Pflicht sobald eine Höhe eingetragen ist.
    #[serde(default)]
    pub hoehensystem: String,
    /// Eingelesene Datei mit Prüfsumme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datei: Option<Quelle>,
    #[serde(default)]
    pub objekte: Vec<Objekt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bild: Option<Luftbild>,
    #[serde(default = "ja")]
    pub sichtbar: bool,
}
fn ja() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Vorgang {
    /// Legt eine Ebene an.
    Ebene(Ebene),
    Entfernen { ebene: String },
    Objekt { ebene: String, objekt: Objekt },
    /// Entfernt ein Objekt, gezählt ab 1.
    ObjektEntfernen { ebene: String, nummer: usize },
    Sichtbar { ebene: String, an: bool },
    /// Ordnet eingelesenen Kontext den Ebenen zu. Zugeordnete Linien
    /// verlassen den Kontext, damit nichts doppelt vorkommt.
    AusKontext { kontext: usize, stand: String },
}

fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

impl Objekt {
    pub(super) fn pruefen(&self, bezug: Bezug) -> R<()> {
        if !text_ok(&self.name, 80) {
            return Err("Jedes Objekt der Umgebung braucht einen Namen mit höchstens 80 Zeichen.".into());
        }
        let n = self.punkte.len();
        let genug = match self.form {
            Form::Punkt => n == 1,
            Form::Linie => (2..=5000).contains(&n),
            Form::Flaeche => true,
        };
        if !genug || !self.punkte.iter().all(|&p| endlich(p) && bezug.plausibel(p)) {
            return Err(format!("{}: Lage im Bezugssystem {} angeben.", self.name, bezug.text()));
        }
        if self.form == Form::Flaeche {
            ring_pruefen(&self.punkte, &self.name)?;
        }
        let h = self.hoehen.liste();
        if h.iter().flatten().any(|z| !(-500.0..=9000.).contains(z)) {
            return Err(format!("{}: absolute Höhen in Metern angeben.", self.name));
        }
        let bekannt: Vec<f64> = h.into_iter().flatten().collect();
        if bekannt.windows(2).any(|w| w[1] < w[0]) {
            return Err(format!("{}: Gelände, Traufe und oberster Punkt müssen von unten nach oben steigen.", self.name));
        }
        Ok(())
    }
}
impl Ebene {
    pub(super) fn pruefen(&self, bezug: Bezug) -> R<()> {
        if !text_ok(&self.name, 80) {
            return Err("Die Ebene braucht einen Namen mit höchstens 80 Zeichen.".into());
        }
        if self.quelle.trim().chars().count() < 3 || !text_ok(&self.quelle, 240) {
            return Err(format!("{}: Quelle angeben, etwa Herausgeber und Lizenz.", self.name));
        }
        stand_pruefen(&self.stand, &self.name)?;
        if !self.hoehensystem.is_empty() && !text_ok(&self.hoehensystem, 80) {
            return Err(format!("{}: Höhensystem mit höchstens 80 Zeichen angeben.", self.name));
        }
        if self.hoehensystem.is_empty() && self.objekte.iter().any(|o| o.hoehen != Hoehen::default()) {
            return Err(format!("{}: Für Höhen das Höhensystem angeben.", self.name));
        }
        if self.objekte.len() > MAX_OBJEKTE {
            return Err(format!("{}: höchstens {MAX_OBJEKTE} Objekte je Ebene.", self.name));
        }
        if let Some(q) = &self.datei {
            quelle_pruefen(q, false)?;
        }
        if self.bild.is_some() && self.art != Ebenenart::Luftbild {
            return Err(format!("{}: Ein Bild gehört in eine Ebene „Luftbild“.", self.name));
        }
        if let Some(b) = &self.bild {
            if !(100..=100_000).contains(&b.massstab) || !(50.0..=1200.).contains(&b.karte.dpi) || !(-180.0..=180.).contains(&b.nord) || !bezug.plausibel(b.karte.ursprung) {
                return Err(format!("{}: Maßstab, Auflösung, Nordrichtung und Ursprung prüfen.", self.name));
            }
        }
        self.objekte.iter().try_for_each(|o| o.pruefen(bezug))
    }
}

fn finden<'a>(g: &'a mut Grundstueck, name: &str) -> R<&'a mut Ebene> {
    g.ebenen.iter_mut().find(|e| e.name == name).ok_or_else(|| format!("Ebene {name} ist nicht vorhanden."))
}

pub(super) fn anwenden(g: &mut Grundstueck, v: Vorgang) -> R<String> {
    Ok(match v {
        Vorgang::Ebene(e) => {
            let t = format!("Ebene {} ({}) angelegt.", e.name, e.art.titel());
            g.ebenen.push(e);
            t
        }
        Vorgang::Entfernen { ebene } => {
            finden(g, &ebene)?;
            g.ebenen.retain(|e| e.name != ebene);
            format!("Ebene {ebene} entfernt.")
        }
        Vorgang::Objekt { ebene, objekt } => {
            let t = format!("{} in Ebene {ebene} eingetragen.", objekt.name);
            finden(g, &ebene)?.objekte.push(objekt);
            t
        }
        Vorgang::ObjektEntfernen { ebene, nummer } => {
            let e = finden(g, &ebene)?;
            if nummer == 0 || nummer > e.objekte.len() {
                return Err(format!("Dieses Objekt gibt es in Ebene {ebene} nicht."));
            }
            format!("{} aus Ebene {ebene} entfernt.", e.objekte.remove(nummer - 1).name)
        }
        Vorgang::Sichtbar { ebene, an } => {
            finden(g, &ebene)?.sichtbar = an;
            format!("Ebene {ebene} {}.", if an { "eingeblendet" } else { "ausgeblendet" })
        }
        Vorgang::AusKontext { kontext, stand } => aus_kontext(g, kontext, &stand)?,
    })
}

fn aus_kontext(g: &mut Grundstueck, ix: usize, stand: &str) -> R<String> {
    let k = g.kontext.get(ix).cloned().ok_or("Kontext nicht vorhanden.")?;
    let datei = k.quelle.datei.clone();
    let namen: BTreeSet<String> = g.ebenen.iter().map(|e| e.name.clone()).collect();
    let frei = |art: Ebenenart| {
        let basis = format!("{} · {}", art.titel(), sauber(&datei, 50));
        (1..).map(|i| if i == 1 { basis.clone() } else { format!("{basis} ({i})") }).find(|n| !namen.contains(n)).unwrap_or(basis)
    };
    let neu = |art, objekte, bild| Ebene {
        name: frei(art),
        art,
        quelle: k.quelle.hinweis.clone(),
        stand: stand.trim().into(),
        hoehensystem: String::new(),
        datei: Some(k.quelle.clone()),
        objekte,
        bild,
        sichtbar: true,
    };
    if let (Some(karte), Some(massstab)) = (&k.karte, k.massstab) {
        let rahmen = k.linien.first().map(|l| l.punkte.clone()).unwrap_or_default();
        let e = neu(
            Ebenenart::Luftbild,
            vec![Objekt { name: "Bildrahmen".into(), form: Form::Flaeche, punkte: rahmen, hoehen: Hoehen::default() }],
            Some(Luftbild { karte: karte.clone(), nord: k.nord, massstab }),
        );
        let t = format!("{datei} als Ebene {} zugeordnet.", e.name);
        g.ebenen.push(e);
        g.kontext.remove(ix);
        return Ok(t);
    }
    let art = |l: &Linie| match l.art.as_str() {
        "Straße" => Some(Ebenenart::Strasse),
        "Gebäude" => Some(Ebenenart::Nachbar),
        "Gewässer" => Some(Ebenenart::Gewaesser),
        einlesen::BAUM => Some(Ebenenart::Baum),
        _ => None,
    };
    let mut ebenen = Vec::new();
    for a in [Ebenenart::Strasse, Ebenenart::Nachbar, Ebenenart::Baum, Ebenenart::Gewaesser] {
        let objekte: Vec<Objekt> = k
            .linien
            .iter()
            .filter(|l| art(l) == Some(a))
            .enumerate()
            .map(|(i, l)| {
                // Eine Fläche ohne gültigen Umriss bleibt als Linie erhalten.
                let punkte = if l.geschlossen { einlesen::ring_schliessen(l.punkte.clone()) } else { l.punkte.clone() };
                let form = if punkte.len() == 1 {
                    Form::Punkt
                } else if l.geschlossen && ring_pruefen(&punkte, "").is_ok() {
                    Form::Flaeche
                } else {
                    Form::Linie
                };
                Objekt { name: format!("{} {}", l.art, i + 1), form, punkte, hoehen: Hoehen::default() }
            })
            .collect();
        if !objekte.is_empty() {
            ebenen.push(neu(a, objekte, None));
        }
    }
    if ebenen.is_empty() {
        return Err(format!("{datei} enthält keine Straßen, Gebäude, Bäume oder Gewässer mit erkennbarer Art."));
    }
    let t = format!("{datei} auf {} zugeordnet.", if ebenen.len() == 1 { "eine Ebene".into() } else { format!("{} Ebenen", ebenen.len()) });
    g.ebenen.extend(ebenen);
    g.kontext[ix].linien.retain(|l| art(l).is_none());
    if g.kontext[ix].linien.is_empty() {
        g.kontext.remove(ix);
    }
    Ok(t)
}

impl Grundstueck {
    pub(super) fn ebenen_validieren(&self) -> R<()> {
        if self.ebenen.len() > MAX_EBENEN {
            return Err(format!("Höchstens {MAX_EBENEN} Ebenen der Umgebung."));
        }
        let mut namen = BTreeSet::new();
        for e in &self.ebenen {
            e.pruefen(self.bezug)?;
            if !namen.insert(e.name.trim().to_lowercase()) {
                return Err(format!("Ebene {} ist doppelt vorhanden.", e.name));
            }
        }
        Ok(())
    }
    pub(super) fn umgebung_pruefen(&self, out: &mut Vec<Meldung>) {
        for e in &self.ebenen {
            let ohne = e.objekte.iter().filter(|o| o.hoehen.oben.is_none()).count();
            let mut offen = Vec::new();
            if e.stand.is_empty() {
                offen.push("Stand unbekannt".to_owned());
            }
            if e.art == Ebenenart::Nachbar && ohne > 0 {
                offen.push(format!("{ohne} ohne Höhe"));
            }
            let text = format!("{}: {} Objekte, {}{}", e.name, e.objekte.len(), e.quelle, if e.stand.is_empty() { String::new() } else { format!(", Stand {}", e.stand) });
            out.push(if offen.is_empty() {
                m(Stufe::Ok, Thema::Umgebung, format!("{text}."))
            } else {
                m(Stufe::Hinweis, Thema::Umgebung, format!("{text}. Offen: {}.", offen.join(", ")))
            });
        }
        // Verschiedene Höhensysteme lassen sich nicht vergleichen.
        let systeme: BTreeSet<&str> = self.ebenen.iter().map(|e| e.hoehensystem.trim()).filter(|h| !h.is_empty()).collect();
        if systeme.len() > 1 {
            out.push(m(Stufe::Hinweis, Thema::Umgebung, format!("Die Ebenen nutzen verschiedene Höhensysteme: {}.", systeme.into_iter().collect::<Vec<_>>().join(", "))));
        }
    }
    /// Objekte der Ebene, die das Segment schneiden oder berühren, mit
    /// Anfang und Ende als Anteil der Strecke.
    pub(super) fn geschnitten(&self, a: XY, b: XY, art: Ebenenart) -> Vec<(&Ebene, &Objekt, f64, f64)> {
        let l = weg(a, b);
        let mut out = Vec::new();
        for e in self.ebenen.iter().filter(|e| e.art == art) {
            for o in e.objekte.iter().filter(|o| o.form == Form::Flaeche) {
                let mut t: Vec<f64> = Vec::new();
                for (p, q) in flurstuecke::kanten(&o.punkte) {
                    if let Some(x) = treffpunkt(a, b, p, q) {
                        t.push(x);
                    }
                }
                for (ende, x) in [(a, 0.), (b, 1.)] {
                    if innen_punkt(ende, &o.punkte) {
                        t.push(x);
                    }
                }
                let (lo, hi) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| (lo.min(x), hi.max(x)));
                if (hi - lo) * l > 0.01 {
                    out.push((e, o, lo, hi));
                }
            }
        }
        out
    }
}
/// Anteil auf a–b, an dem c–d die Strecke trifft.
pub(super) fn treffpunkt(a: XY, b: XY, c: XY, d: XY) -> Option<f64> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let n = r[0] * s[1] - r[1] * s[0];
    if n.abs() < 1e-12 {
        return None;
    }
    let k = [c[0] - a[0], c[1] - a[1]];
    let (t, u) = ((k[0] * s[1] - k[1] * s[0]) / n, (k[0] * r[1] - k[1] * r[0]) / n);
    ((-1e-9..=1. + 1e-9).contains(&t) && (-1e-9..=1. + 1e-9).contains(&u)).then_some(t.clamp(0., 1.))
}
/// Kleinster Abstand zweier Strecken.
pub(super) fn abstand_strecken(a: XY, b: XY, c: XY, d: XY) -> f64 {
    if treffpunkt(a, b, c, d).is_some() {
        return 0.;
    }
    [lot(a, c, d).0, lot(b, c, d).0, lot(c, a, b).0, lot(d, a, b).0].into_iter().fold(f64::INFINITY, f64::min)
}
