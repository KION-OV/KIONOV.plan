//! PLN-19 · Lesender Zugang der Installationspläne zum Leitungsnetz. Gelesen
//! werden Punkte und Strecken aller Gewerke mit Lage, Höhe und Maß. Verlauf
//! und Werte ändert nur das Leitungsnetz selbst.
use super::*;

mod beispiel;
pub(crate) use beispiel::beispiel;

/// Was in einer Leitung fließt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Medium {
    Strom,
    Zuluft,
    Abluft,
    Ueberstroemung,
    HeizungVor,
    HeizungRueck,
    KaelteVor,
    KaelteRueck,
    Wasser,
    Abwasser,
}
impl Medium {
    fn aus(s: Service) -> Self {
        match s {
            Power => Self::Strom,
            Supply => Self::Zuluft,
            Extract => Self::Abluft,
            Transfer => Self::Ueberstroemung,
            Heat => Self::HeizungVor,
            Return => Self::HeizungRueck,
            Cold => Self::KaelteVor,
            CoolingReturn => Self::KaelteRueck,
            Water => Self::Wasser,
            Drain => Self::Abwasser,
        }
    }
}
/// Aufgabe eines Punkts im Netz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rolle {
    Zentrale,
    Leuchte,
    Schalter,
    Steckdose,
    Verbraucher,
    Auslass,
    Entnahme,
    Anschluss,
    Steigzone,
    Abzweig,
    Bogen,
    Offen,
}
impl Rolle {
    fn aus(r: Role) -> Self {
        match r {
            Source => Self::Zentrale,
            Junction => Self::Abzweig,
            Riser => Self::Steigzone,
            Elbow => Self::Bogen,
            End => Self::Anschluss,
            Light => Self::Leuchte,
            Socket => Self::Steckdose,
            Switch => Self::Schalter,
            Load => Self::Verbraucher,
            Terminal => Self::Auslass,
            Tap => Self::Entnahme,
            Open => Self::Offen,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Punkt {
    pub id: u32,
    pub name: String,
    pub medium: Medium,
    pub rolle: Rolle,
    pub strang: u16,
    pub ix: usize,
    pub ort: Pt,
    /// Über Oberkante Fertigfußboden des eigenen Geschosses.
    pub hoehe: f64,
    /// Über ±0,00.
    pub kote: f64,
    /// Anschlusswert oder Luftmenge. `None` heißt nicht eingegeben.
    pub wert: Option<f64>,
    /// Bauteil der Zeichnung, dem der Punkt folgt.
    pub bauteil: Option<u32>,
    /// Warum die Lage nicht gilt, etwa weil das Geschoss fehlt.
    pub hinweis: Option<String>,
}
/// Gerade Strecke in Fließrichtung, Abluft und Abwasser zur Zentrale hin.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strecke {
    pub id: u32,
    pub medium: Medium,
    pub von: u32,
    pub nach: u32,
    /// Breite und Höhe oder zweimal der Durchmesser, außen, in mm.
    pub mass: [f64; 2],
    /// Wahre Länge in m.
    pub laenge: f64,
    /// Summe aller Anschlüsse dahinter. `None`, wenn einer davon fehlt, keiner
    /// da ist oder der Weg nicht eindeutig ist.
    pub menge: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Netzbild {
    pub punkte: BTreeMap<u32, Punkt>,
    pub strecken: BTreeMap<u32, Strecke>,
    /// Leuchten hinter jedem Schalter, bis zum nächsten Schalter.
    pub schaltungen: BTreeMap<u32, Vec<u32>>,
}

pub(crate) fn netzbild(d: &Doc, b: &Book) -> Netzbild {
    let g = &b.network;
    let mut out = Netzbild::default();
    if g.points.is_empty() {
        return out;
    }
    let q = g.analyze(d, b);
    for (&id, n) in &g.points {
        let hinweis = if !n.level_ok(b) {
            Some("Das Geschoss fehlt.".to_string())
        } else if n.anchor.is_some() && Network::anchor(n, d, b).is_none() {
            Some("Der Zeichenpunkt fehlt oder wurde ersetzt.".into())
        } else {
            n.wall.as_ref().and_then(|m| m.position(n, d, b).err())
        };
        let punkt = Punkt {
            id,
            name: n.name.clone(),
            medium: Medium::aus(n.s),
            rolle: Rolle::aus(n.role),
            strang: n.group,
            ix: n.ix,
            ort: n.p,
            hoehe: n.z,
            kote: n.height(b),
            wert: n.load.filter(|_| n.role.demand()),
            bauteil: Network::anchor(n, d, b).map(|i| i.id),
            hinweis,
        };
        out.punkte.insert(id, punkt);
    }
    for (&id, l) in &g.links {
        let Some(n) = g.points.get(&l.a) else { continue };
        // Null ohne fehlende Angabe heißt: Dahinter hängt kein Anschluss.
        let summe = q.sums.get(&g.ends(l).1).filter(|s| s.missing == 0 && s.load > 0.);
        let strecke = Strecke {
            id,
            medium: Medium::aus(n.s),
            von: l.a,
            nach: l.b,
            mass: l.size,
            laenge: g.length(l, b),
            menge: summe.map(|s| s.load),
        };
        out.strecken.insert(id, strecke);
    }
    for n in g.points.values().filter(|n| n.role == Switch) {
        let (mut leuchten, mut gesehen) = (Vec::new(), BTreeSet::from([n.id]));
        let mut offen: Vec<Id> = q.children.get(&n.id).cloned().unwrap_or_default();
        while let Some(id) = offen.pop() {
            let Some(rolle) = g.points.get(&id).map(|n| n.role) else { continue };
            if !gesehen.insert(id) || rolle == Switch {
                continue;
            }
            if rolle == Light {
                leuchten.push(id);
            }
            offen.extend(q.children.get(&id).into_iter().flatten());
        }
        leuchten.sort_unstable();
        out.schaltungen.insert(n.id, leuchten);
    }
    out
}
