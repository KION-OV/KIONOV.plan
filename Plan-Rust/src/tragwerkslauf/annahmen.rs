//! Annahmen des Probelaufs und ihre Zuordnung auf die Bauteile.
//!
//! PLAN kennt Geometrie und Tragangaben. Steifigkeit, Wichte, Lasten und
//! Lagerung kennt PLAN nicht. Sie bleiben leer, bis eine Person sie einträgt.
use super::R;
use crate::tragangaben::Tragangaben;
use std::collections::BTreeMap;
use tragwerk::{
    Aktion, Ansatzart as Art, Arbeitsblatt, Bauteil, Bettung, Einwirkungen, Einwirkungsart, Lager,
    Plan, Punkt, System, Zuordnung as Ansatz,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Land {
    #[default]
    De,
    At,
}
impl Land {
    pub fn code(self) -> &'static str {
        match self {
            Self::De => "DE",
            Self::At => "AT",
        }
    }
    fn basis(self) -> &'static str {
        match self {
            Self::De => "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05",
            Self::At => "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01",
        }
    }
}

/// Alle Eingaben, die nicht aus dem Modell stammen. Null heißt „fehlt“.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Annahmen {
    pub quelle: String,
    pub pruefer: String,
    pub material: String,
    /// GPa
    pub e_modul: f64,
    pub querdehnzahl: f64,
    /// kN/m³
    pub wichte: f64,
    /// Ungeklärte Wände unter dieser Dicke in m gelten als nicht tragend.
    pub trennwand_unter: f64,
    /// kN/m³
    pub trennwand_wichte: f64,
    /// Alle Flächenlasten in kN/m².
    pub aufbau: f64,
    pub nutzlast: f64,
    pub dach: f64,
    /// BIM-23: Die Dachauflast enthält die Begrünung schon. Sonst kommt die
    /// wassergesättigte Eigenlast des Gründachs dazu.
    pub dach_mit_gruen: bool,
    pub treppe_g: f64,
    pub treppe_q: f64,
    pub oeffnung: f64,
    /// MN/m³
    pub bettung: f64,
    pub land: Land,
    pub region: String,
    pub teilung: usize,
    pub kontrollnetz: bool,
    pub knickfall: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folge: Option<Box<tragwerk::lauf::Netzauftrag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imperfektion: Option<Box<tragwerk::lauf::Imperfektion>>,
}
impl Annahmen {
    /// Werte aus dem Softwarevergleich von KIONOV.struct. Keine Vorgabe.
    pub fn pruefwerte() -> Self {
        Self {
            quelle: "Synthetische Prüfannahme zum Softwarevergleich. Kein Vorgabewert für die Bemessung.".into(),
            pruefer: "Softwarevergleich · keine Freigabe".into(),
            material: "C30/37".into(),
            e_modul: 33.,
            querdehnzahl: 0.2,
            wichte: 25.,
            trennwand_unter: 0.2,
            trennwand_wichte: 12.,
            aufbau: 2.,
            nutzlast: 2.,
            dach: 1.5,
            dach_mit_gruen: false,
            treppe_g: 5.,
            treppe_q: 3.,
            oeffnung: 0.5,
            bettung: 20.,
            land: Land::De,
            region: "Bayern".into(),
            teilung: 1,
            kontrollnetz: false,
            knickfall: None,
            folge: None,
            imperfektion: None,
        }
    }
    /// Was vor der Rechnung noch fehlt.
    pub fn luecken(&self) -> Vec<&'static str> {
        let mut aus = Vec::new();
        for (text, name) in [
            (&self.quelle, "Quelle der Annahmen"),
            (&self.pruefer, "Name"),
            (&self.material, "Material"),
            (&self.region, "Bundesland"),
        ] {
            if text.trim().is_empty() {
                aus.push(name);
            }
        }
        for (wert, name) in [
            (self.e_modul, "E-Modul"),
            (self.querdehnzahl, "Querdehnzahl"),
            (self.wichte, "Wichte"),
            (self.trennwand_unter, "Grenze für Trennwände"),
            (self.trennwand_wichte, "Wichte der Trennwände"),
            (self.aufbau, "Bodenaufbau"),
            (self.nutzlast, "Nutzlast"),
            (self.dach, "Dachauflast"),
            (self.treppe_g, "Treppe, ständig"),
            (self.treppe_q, "Treppe, Nutzung"),
            (self.oeffnung, "Fenster und Türen"),
            (self.bettung, "Bettung"),
        ] {
            if !(wert.is_finite() && wert > 0.) {
                aus.push(name);
            }
        }
        if self.teilung == 0 {
            aus.push("Netzteilung");
        }
        if let Some(q) = &self.folge {
            if !self.kontrollnetz || q.pruefen(self.teilung).is_err() {
                aus.push("Netzfolge mit Rechenzielen, Quelle und Begründung");
            }
        }
        if let Some(i) = &self.imperfektion {
            if self.knickfall.as_ref().is_none_or(|k| k.trim().is_empty()) || i.pruefen().is_err() {
                aus.push("Imperfektion mit Bezugsfall, zwei Varianten, Lastniveau und Quelle");
            }
        }
        aus
    }
}

/// Aus Modell und Annahmen abgeleitetes Tragwerk.
pub(super) struct Tragwerk {
    pub system: System,
    /// Wände ohne belegte Tragangabe. Ihre Rolle folgt nur der Wanddicke.
    pub ungeklaert: Vec<String>,
    /// Vertikale Lager unter freien Wandenden, vom Programm vorgeschlagen.
    pub ecklager: Vec<Punkt>,
}

pub(super) fn ableiten(p: &Plan, a: &Annahmen, belegt: &Tragangaben) -> R<Tragwerk> {
    let luecken = a.luecken();
    if !luecken.is_empty() {
        return Err(format!("Es fehlen noch: {}.", luecken.join(", ")));
    }
    let boden = p
        .geschosse
        .first()
        .ok_or("Der Probelauf braucht ein Gebäude mit Geschossen und Platten.")?;
    let mut blatt = Arbeitsblatt::neu(p);
    let mut ungeklaert = Vec::new();
    for t in &p.teile {
        let ansatz = zuordnen(t, a, belegt, &mut ungeklaert)?;
        blatt.ansaetze.insert(t.token.clone(), ansatz);
    }
    // STRUCT schlägt zunächst Fußpunkte als Lager vor. Hier trägt der Boden.
    let vorschau = blatt.vorbereiten(p, &System::quelle(p))?;
    if vorschau.frei > 0 {
        return Err(format!(
            "{} Bauteile sind noch offen. Zuordnung im Modell prüfen.",
            vorschau.frei
        ));
    }
    let mut s = vorschau.system;
    let grund = s
        .teile
        .iter_mut()
        .find(|t| t.id == boden.platte)
        .ok_or("Die unterste Platte fehlt.")?;
    grund.bettung = Some(Bettung {
        ks: a.bettung,
        nur_druck: false,
        quelle: a.quelle.clone(),
        grenze_kpa: None,
        setzung_mm: None,
    });
    let ring = grund.kontur.clone();
    let ecklager = freie_ecken(p, &s);
    s.lager = fuehrung(&ring)?;
    s.lager.extend(ecklager.iter().map(|&ort| Lager {
        ort,
        fix: [false, false, true, false, false, false],
        ..Default::default()
    }));
    s.teilung = a.teilung;
    if a.kontrollnetz {
        tragwerk::lauf::kontrollnetz(&mut s)?;
    }
    if let Some(q) = &a.folge {
        q.anwenden(&mut s)?;
    }
    s.annahmen = format!(
        "{} Monolithische Anschlüsse, Flächenbettung unter der untersten Platte, waagrechte Führung an zwei Ecken. Treppen ohne Steifigkeit. Volle Belegung aller Geschosse zugleich.",
        a.quelle
    );
    if let Some(fall) = &a.knickfall {
        s.annahmen
            .push_str(&format!(" Elastische Stabilität im Fall {fall}."));
        if let Some(i) = &a.imperfektion {
            s.annahmen.push_str(&format!(
                " Erste positive Eigenform mit {:?} mm bei λ = {}. Quelle {}.",
                i.start_mm, i.lastfaktor, i.quelle
            ));
        }
    }
    s.norm = Some(einwirkungen(a));
    s.pruefer = a.pruefer.trim().into();
    s.bestaetigt = s.stand(p);
    Ok(Tragwerk {
        system: s,
        ungeklaert,
        ecklager,
    })
}

fn zuordnen(
    t: &Bauteil,
    a: &Annahmen,
    belegt: &Tragangaben,
    ungeklaert: &mut Vec<String>,
) -> R<Ansatz> {
    let mut x = Ansatz {
        beleg: a.quelle.trim().into(),
        ..Default::default()
    };
    let schale = |x: &mut Ansatz| {
        x.art = Art::Schale;
        x.material = a.material.trim().into();
        x.e_gpa = a.e_modul;
        x.nu = a.querdehnzahl;
        x.wichte = a.wichte;
    };
    let angabe = belegt.zu(&t.token).map(|v| v.tragend);
    match t.art.as_str() {
        "Wand" => {
            let tragend = angabe.unwrap_or_else(|| {
                ungeklaert.push(t.token.clone());
                t.dicke >= a.trennwand_unter
            });
            if tragend {
                schale(&mut x);
            } else {
                x.art = Art::Fest;
                x.wichte = a.trennwand_wichte;
            }
        }
        "Gründung" | "Decke" | "Dach" => {
            if angabe == Some(false) {
                return Err(format!(
                    "{} · Eine nicht tragende Platte rechnet der Probelauf nicht.",
                    t.label()
                ));
            }
            schale(&mut x);
            if t.art == "Dach" {
                x.g = a.dach;
            } else {
                x.q = a.nutzlast;
            }
        }
        "Bodenaufbau" => {
            x.art = Art::Aufbau;
            x.g = a.aufbau;
        }
        "Treppe" => {
            x.art = Art::Treppe;
            x.g = a.treppe_g;
            x.q = a.treppe_q;
        }
        "Fenster" | "Tür" => {
            x.art = Art::Fuellung;
            x.g = a.oeffnung;
        }
        "Maß" | "Linie" | "Kreis" | "Luftauslass" | "Leuchte" => {
            x.art = Art::Ohne;
            x.beleg = "Zeichenhilfe oder leichte Ausstattung, in der Auflast der Fläche enthalten."
                .into();
        }
        // STR-14 · Freie Platten, Dachflächen und Kellerwände bleiben ohne
        // Ansatz. Das Ergebnis nennt sie unter „Nicht enthalten“.
        _ if t.frei() => {
            let belegt_tragend = angabe
                .or_else(|| belegt.zu(t.kennung()).map(|v| v.tragend))
                .unwrap_or(false);
            if belegt_tragend {
                return Err(format!(
                    "{} · Als tragend belegt. Freie Dächer, Platten und Kellerwände rechnet der Probelauf noch nicht.",
                    t.titel()
                ));
            }
            x.art = Art::Ohne;
            x.beleg = "Freier Baukörper. Last und Steifigkeit fehlen im Probelauf.".into();
        }
        _ => {
            return Err(format!(
                "{} · Diese Bauteilart rechnet der Probelauf noch nicht.",
                t.label()
            ))
        }
    }
    Ok(x)
}

/// Hält das Gebäude waagrecht an zwei Ecken der untersten Platte. Senkrecht
/// trägt allein die Bettung.
fn fuehrung(ring: &[Punkt]) -> R<Vec<Lager>> {
    let (Some(&a), Some(&b)) = (ring.first(), ring.get(1)) else {
        return Err("Der Rand der untersten Platte fehlt.".into());
    };
    let quer = if (b[0] - a[0]).abs() >= (b[1] - a[1]).abs() {
        [false, true]
    } else {
        [true, false]
    };
    Ok([(a, [true, true]), (b, quer)]
        .map(|(ort, [x, y])| Lager {
            ort,
            fix: [x, y, false, false, false, false],
            ..Default::default()
        })
        .to_vec())
}

/// Fußpunkte tragender Wände, unter denen weder die Platte ihres Geschosses
/// noch eine tragende Wand liegt, etwa an einem aufgeständerten Anbau. Eine
/// auskragende Platte bekommt dagegen kein Lager.
fn freie_ecken(p: &Plan, s: &System) -> Vec<Punkt> {
    let teil = |id: &str| s.teile.iter().find(|t| t.id == id);
    let waende: Vec<(&Bauteil, &[Punkt])> = p
        .teile
        .iter()
        .filter(|t| t.art == "Wand")
        .filter_map(|t| Some((t, teil(&t.token)?.kontur.as_slice())))
        .filter(|(_, k)| !k.is_empty())
        .collect();
    let mut aus: Vec<Punkt> = Vec::new();
    for (wand, kontur) in &waende {
        let Some(platte) = p.geschosse.get(wand.geschoss).and_then(|g| teil(&g.platte)) else {
            continue;
        };
        let fuss = kontur.iter().fold(f64::INFINITY, |m, o| m.min(o[2]));
        for &e in kontur.iter().filter(|o| o[2] - fuss < 1e-6) {
            let auf_wand = waende.iter().any(|(t, _)| {
                t.geschoss + 1 == wand.geschoss && abstand([t.a.x, t.a.y], [t.b.x, t.b.y], e) < 1e-6
            });
            let doppelt = aus
                .iter()
                .any(|o| o.iter().zip(e).all(|(x, y)| (x - y).abs() < 1e-6));
            if !auf_wand && !doppelt && !im_ring(&platte.kontur, e) {
                aus.push(e);
            }
        }
    }
    aus
}
fn abstand(a: [f64; 2], b: [f64; 2], p: Punkt) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0. {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
/// Innen oder auf dem Rand.
fn im_ring(ring: &[Punkt], p: Punkt) -> bool {
    let mut innen = false;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if abstand([a[0], a[1]], [b[0], b[1]], p) < 1e-6 {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            innen = !innen;
        }
    }
    innen
}

fn einwirkungen(a: &Annahmen) -> Einwirkungen {
    let quelle = a.quelle.trim().to_owned();
    Einwirkungen {
        country: a.land.code().into(),
        region: a.region.clone(),
        generation: 1,
        basis: a.land.basis().into(),
        probe: true,
        geltung: quelle.clone(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Einwirkungsart::G,
                    kategorie: "Eigengewicht und ständige Auflast".into(),
                    quelle: quelle.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Einwirkungsart::Q,
                    kategorie: "Nutzung und Treppen".into(),
                    quelle,
                    alpha: 1.,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    }
}
