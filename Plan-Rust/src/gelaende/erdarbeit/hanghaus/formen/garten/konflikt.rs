//! LAND-09 · Konflikte mit Bäumen und offene Angaben.
//!
//! Geprüft wird nur gegen Werte, die mit Quelle eingetragen sind. Fehlt ein
//! Wert, bleibt die Aussage offen.
use super::{
    bilanz::{Bilanz, Feldart},
    *,
};
use netz::meter;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum Stufe {
    Hinweis,
    Offen,
    Konflikt,
}
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Meldung {
    pub stufe: Stufe,
    /// Betroffene Teile, der Baum zuerst.
    pub teile: Vec<String>,
    /// Was ist das Problem?
    pub text: String,
    /// Was hilft?
    pub hilfe: String,
    /// Bauteil im Wurzelbereich in m², bei Mauern und Zäunen in m.
    pub im_wurzelbereich: Option<f64>,
    /// So viel fehlt zum Schutzabstand.
    pub fehlt: Option<f64>,
}
impl Meldung {
    fn neu(stufe: Stufe, teil: &str, text: String, hilfe: &str) -> Self {
        Self {
            stufe,
            teile: vec![teil.into()],
            text,
            hilfe: hilfe.into(),
            im_wurzelbereich: None,
            fehlt: None,
        }
    }
    pub fn betrifft(&self, name: &str) -> bool {
        self.teile.iter().any(|t| t == name)
    }
}

fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn mal(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Anteile der Strecke `a → b` im Kreis um den Ursprung.
fn im_kreis(a: Pt, b: Pt, r: f64) -> Option<(f64, f64)> {
    let d = b - a;
    let (q, p, c) = (mal(d, d), mal(a, d), mal(a, a) - r * r);
    let w = p * p - q * c;
    if q < 1e-18 || w <= 0. {
        return None;
    }
    let (t1, t2) = ((-p - w.sqrt()) / q, (-p + w.sqrt()) / q);
    (t1 < 1. && t2 > 0.).then_some((t1.max(0.), t2.min(1.)))
}
/// Inhalt des Dreiecks Ursprung, a, b innerhalb des Kreises, mit Vorzeichen.
fn segment(a: Pt, b: Pt, r: f64) -> f64 {
    if kreuz(a, b).abs() < 1e-12 {
        return 0.;
    }
    let bogen = |p: Pt, q: Pt| kreuz(p, q).atan2(mal(p, q)) * r * r / 2.;
    match im_kreis(a, b, r) {
        None => bogen(a, b),
        Some((s, t)) => {
            let (p, q) = (a + (b - a) * s, a + (b - a) * t);
            bogen(a, p) + kreuz(p, q) / 2. + bogen(q, b)
        }
    }
}
/// Fläche im Kreis um `mitte` in m², exakt gerechnet.
pub(super) fn kreisanteil(mitte: Pt, r: f64, f: &bau::Flaeche) -> f64 {
    bau::dreiecke(f)
        .into_iter()
        .map(|d| {
            let [a, b, c] = d.map(|p| p - mitte);
            segment(a, b, r) + segment(b, c, r) + segment(c, a, r)
        })
        .sum()
}
fn zur_strecke(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let u = mal(p - a, d) / mal(d, d).max(1e-18);
    p.dist(a + d * u.clamp(0., 1.))
}
/// Kleinster Abstand zur Fläche, 0 im Inneren.
pub(super) fn abstand(p: Pt, f: &bau::Flaeche) -> f64 {
    if bau::dreiecke(f).iter().any(|d| terrain::inside(p, d)) {
        return 0.;
    }
    let rand = bau::raender(f).into_iter();
    rand.map(|(a, b)| zur_strecke(p, a, b))
        .fold(f64::INFINITY, f64::min)
}

/// Bauteil, das neu neben einen Baum kommt.
struct Neu<'a> {
    name: &'a str,
    form: Form<'a>,
    /// Tiefe des Aufbaus.
    tief: f64,
}
enum Form<'a> {
    Flaeche(&'a bau::Flaeche),
    Linie(Vec<Strich>),
    Punkt(Pt),
}
impl Neu<'_> {
    fn abstand(&self, p: Pt) -> f64 {
        match &self.form {
            Form::Flaeche(f) => abstand(p, f),
            Form::Linie(v) => v
                .iter()
                .map(|(a, b)| zur_strecke(p, *a, *b))
                .fold(f64::INFINITY, f64::min),
            Form::Punkt(q) => p.dist(*q),
        }
    }
    /// Maß im Wurzelbereich und seine Beschreibung.
    fn im_wurzelbereich(&self, p: Pt, r: f64) -> Option<(f64, String)> {
        match &self.form {
            Form::Flaeche(f) => {
                let m2 = kreisanteil(p, r, f);
                (m2 > 0.0005).then(|| (m2, format!("mit {} m²", meter(m2))))
            }
            Form::Linie(v) => {
                let teil = |&(a, b): &Strich| {
                    im_kreis(a - p, b - p, r).map_or(0., |(s, t)| (t - s) * a.dist(b))
                };
                let l = v.iter().map(teil).sum::<f64>();
                (l > 0.0005).then(|| (l, format!("auf {} m", meter(l))))
            }
            Form::Punkt(q) => (p.dist(*q) < r - 1e-6).then(|| (0., String::new())),
        }
    }
}

impl Study {
    /// Alle Meldungen, die schwersten zuerst.
    pub(in super::super) fn garten_pruefen(&self, bilanz: &Bilanz) -> Vec<Meldung> {
        let Some(g) = self.garten() else {
            return vec![];
        };
        let mut out = vec![];
        let mut neu = vec![];
        for f in &bilanz.felder {
            // Mauern des Gartens prüft ihre Achse, sonst käme jede doppelt.
            if f.zustand == Zustand::Planung
                && !f.art.pflege()
                && f.art != Feldart::Mauer
                && f.m2 > 0.0005
            {
                neu.push(Neu {
                    name: &f.name,
                    form: Form::Flaeche(&f.netto),
                    tief: f.schichten.iter().map(|s| s.dicke).sum(),
                });
            }
        }
        for l in g.linien.iter().filter(|l| l.zustand == Zustand::Planung) {
            neu.push(Neu {
                name: &l.name,
                form: Form::Linie(l.zerlegt().0),
                tief: 0.,
            });
        }
        for d in g.dinge.iter().filter(|d| d.zustand == Zustand::Planung) {
            neu.push(Neu {
                name: &d.name,
                form: Form::Punkt(d.ort),
                tief: 0.,
            });
        }
        let haus = bilanz.felder.iter().find(|f| f.art == Feldart::Gebaeude);
        for b in g.baeume.iter().filter(|b| b.zustand != Zustand::Entfall) {
            baum(b, &neu, &mut out);
            if let (Some(k), Some(f)) = (&b.krone, haus.filter(|f| f.m2 > 0.0005)) {
                let ueber = k.wert / 2. - abstand(b.ort, &f.netto);
                if ueber > 1e-6 {
                    out.push(Meldung::neu(
                        Stufe::Offen,
                        &b.name,
                        format!(
                            "Die Krone von „{}“ reicht im Grundriss {} m über das Gebäude.",
                            b.name,
                            meter(ueber)
                        ),
                        "Höhe der Krone am Gebäude prüfen. Standort des Baums oder des Gebäudes ändern oder einen Rückschnitt mit einer Fachperson klären.",
                    ));
                }
            }
        }
        for b in self.verwaiste_baeume() {
            out.push(Meldung::neu(
                Stufe::Offen,
                &b.name,
                format!("„{}“ liegt in der Umgebung nicht mehr an dieser Stelle.", b.name),
                "Lage mit der Baumebene des Grundstücks vergleichen und den Baum neu übernehmen.",
            ));
        }
        let fremd = self.umgebungsbaeume().len();
        if fremd > 0 {
            out.push(Meldung::neu(
                Stufe::Offen,
                "Umgebung",
                format!("{fremd} Bäume der Umgebung sind noch nicht übernommen und deshalb nicht geprüft."),
                "Bäume am Grundstück als Bestand übernehmen und Wurzelbereich und Schutzabstand eintragen.",
            ));
        }
        angaben(g, bilanz, &mut out);
        let wege = self.verkehr();
        for b in &g.belaege {
            let da = wege.is_some_and(|v| v.namen().any(|n| n == b.weg));
            if !da {
                out.push(Meldung::neu(
                    Stufe::Offen,
                    &b.weg,
                    format!("Die Verkehrsfläche „{}“ gibt es nicht mehr. Ihr Aufbau zählt nicht mit.", b.weg),
                    "Den Aufbau entfernen oder die Fläche unter „Wege & Zufahrt“ mit demselben Namen anlegen.",
                ));
            }
        }
        out.sort_by(|a, b| b.stufe.cmp(&a.stufe));
        out
    }
}
fn baum(b: &Baum, neu: &[Neu], out: &mut Vec<Meldung>) {
    for n in neu {
        let wurzel = b.wurzel.as_ref();
        let wurzel = wurzel.and_then(|a| n.im_wurzelbereich(b.ort, a.wert));
        let d = n.abstand(b.ort);
        let schutz = b.schutz.as_ref().filter(|a| d < a.wert - 1e-6);
        if wurzel.is_none() && schutz.is_none() {
            continue;
        }
        let mut saetze = vec![];
        if let Some((_, wie)) = &wurzel {
            let wie = if wie.is_empty() {
                String::new()
            } else {
                format!("{wie} ")
            };
            let mut t = format!("„{}“ liegt {wie}im Wurzelbereich von „{}“.", n.name, b.name);
            if n.tief > 0. {
                t += &format!(" Der Aufbau reicht {} m tief.", meter(n.tief));
            }
            saetze.push(t);
        }
        if let Some(a) = schutz {
            saetze.push(format!(
                "Bis zum Stamm von „{}“ sind es {} m, verlangt sind {} m. Es fehlen {} m.",
                b.name,
                meter(d),
                meter(a.wert),
                meter(a.wert - d)
            ));
        }
        out.push(Meldung {
            stufe: Stufe::Konflikt,
            teile: vec![b.name.clone(), n.name.into()],
            text: saetze.join(" "),
            hilfe: format!(
                "„{}“ vom Baum wegrücken oder verkleinern. Sonst die Ausführung mit einer Fachperson für Baumschutz klären.",
                n.name
            ),
            im_wurzelbereich: wurzel.map(|w| w.0),
            fehlt: schutz.map(|a| a.wert - d),
        });
    }
    let fehlt = [
        ("Wurzelbereich", b.wurzel.is_none()),
        ("Schutzabstand", b.schutz.is_none()),
        ("Krone", b.krone.is_none()),
        ("Höhe", b.hoehe.is_none()),
    ];
    let fehlt = fehlt.iter().filter(|f| f.1).map(|f| f.0);
    let fehlt = fehlt.collect::<Vec<_>>();
    if !fehlt.is_empty() {
        out.push(Meldung::neu(
            Stufe::Offen,
            &b.name,
            format!("Bei „{}“ fehlen Angaben: {}.", b.name, fehlt.join(", ")),
            "Werte aus Baumkataster, Aufmaß oder Gutachten mit Quelle eintragen. Ohne Wurzelbereich und Schutzabstand bleibt der Konflikt ungeprüft.",
        ));
    }
}
fn angaben(g: &Garten, bilanz: &Bilanz, out: &mut Vec<Meldung>) {
    for f in bilanz.aussen() {
        if f.zustand == Zustand::Planung && f.art.befestigt() && f.schichten.is_empty() {
            out.push(Meldung::neu(
                Stufe::Offen,
                &f.name,
                format!("„{}“ hat noch keinen Aufbau.", f.name),
                "Schichten mit Baustoff und Dicke eintragen. Erst dann entstehen Schichtmengen.",
            ));
        }
        if f.versiegelung.is_none() && f.m2 > 0.0005 {
            out.push(Meldung::neu(
                Stufe::Offen,
                &f.name,
                format!(
                    "Der Versiegelungsgrad von „{}“ fehlt ({} m²).",
                    f.name,
                    meter(f.m2)
                ),
                "Den Wert aus Vorschrift oder Produktblatt mit Quelle eintragen.",
            ));
        }
        for p in f.pflanzen.iter().filter(|p| p.anzahl(f.m2).is_none()) {
            out.push(Meldung::neu(
                Stufe::Offen,
                &f.name,
                format!("„{}“ · Die Stückzahl für {} fehlt.", f.name, p.art),
                "Stückzahl oder Stück je m² mit Quelle eintragen.",
            ));
        }
        // Rasen wird gewöhnlich unter allem durchgezeichnet.
        let weg = f.brutto - f.m2;
        if f.id > 0 && f.art != Feldart::Rasen && weg > 0.005 {
            out.push(Meldung::neu(
                Stufe::Hinweis,
                &f.name,
                format!(
                    "Andere Teile überdecken „{}“ mit {} m². Es zählen {} von {} m².",
                    f.name,
                    meter(weg),
                    meter(f.m2),
                    meter(f.brutto)
                ),
                "Umriss anpassen, wenn die Fläche an anderer Stelle weitergehen soll.",
            ));
        }
    }
    for f in g.flaechen.iter().filter(|f| f.zustand == Zustand::Entfall) {
        if !f.schichten.is_empty() {
            out.push(Meldung::neu(
                Stufe::Hinweis,
                &f.name,
                format!("„{}“ entfällt. In den Mengen steht nur die Fläche.", f.name),
                "Den Rückbau der Schichten gesondert erfassen.",
            ));
        }
    }
}
