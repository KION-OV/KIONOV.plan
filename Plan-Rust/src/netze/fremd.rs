//! IFC-10 · Leitungen und Geräte aus einer IFC-Datei im gemeinsamen
//! Netzgraph. Anlage und Aufgabe kommen aus eindeutigen Angaben der Datei
//! oder aus der Zuordnung im Auftrag, geraten wird nichts.
use super::*;

/// Leitungsart, mit der andere Module arbeiten können.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Dienst(Service);

/// Abstand, unter dem zwei Leitungsenden denselben Punkt teilen.
const NAH: f64 = 0.001;

impl Dienst {
    pub fn alle() -> impl Iterator<Item = Self> {
        SYSTEMS.into_iter().map(Self)
    }
    pub fn titel(self) -> &'static str {
        self.0.title()
    }
    pub fn schluessel(self) -> &'static str {
        match self.0 {
            Power => "power",
            Supply => "supply",
            Extract => "extract",
            Transfer => "transfer",
            Heat => "heat",
            Return => "return",
            Cold => "cold",
            CoolingReturn => "cooling_return",
            Water => "water",
            Drain => "drain",
        }
    }
    pub fn aus_schluessel(k: &str) -> Option<Self> {
        Self::alle().find(|d| d.schluessel() == k)
    }
    /// Strangname von PLAN, etwa „Zuluft 01“.
    pub fn aus_name(name: &str) -> Option<(Self, u16)> {
        let (titel, nr) = name.rsplit_once(' ')?;
        let gruppe = nr.parse::<u16>().ok().filter(|n| (1..=999).contains(n) && nr.len() >= 2)?;
        Some((Self::alle().find(|d| d.titel() == titel)?, gruppe))
    }
    /// Nur Typen, die genau eine Leitungsart meinen. Heizkreise nennen weder
    /// Vor- noch Rücklauf, Lüftungsanlagen weder Zu- noch Abluft.
    pub fn aus_typ(p: &str) -> Option<Self> {
        Some(Self(match p {
            "DOMESTICCOLDWATER" | "DOMESTICHOTWATER" => Water,
            "WASTEWATER" | "SEWAGE" => Drain,
            "EXHAUST" => Extract,
            "LIGHTING" | "ELECTRICAL" => Power,
            _ => return None,
        }))
    }
    /// Klasse der Strecken ohne `IFC`.
    pub fn strecke(self) -> &'static str {
        self.0.segment()
    }
}
/// Aufgabe eines Geräts, sofern die Klasse sie eindeutig nennt.
fn aufgabe(klasse: &str, typ: Option<&str>) -> Option<Role> {
    Some(match (klasse, typ) {
        ("IFCAIRTERMINAL", _) => Terminal,
        ("IFCSANITARYTERMINAL", _) => Tap,
        ("IFCLIGHTFIXTURE", _) => Light,
        ("IFCOUTLET", _) => Socket,
        ("IFCSWITCHINGDEVICE", _) => Switch,
        ("IFCELECTRICDISTRIBUTIONBOARD", _) => Source,
        ("IFCSPACEHEATER", _) => End,
        ("IFCPIPEFITTING" | "IFCDUCTFITTING" | "IFCCABLECARRIERFITTING", Some("BEND")) => Elbow,
        ("IFCPIPEFITTING" | "IFCDUCTFITTING" | "IFCCABLECARRIERFITTING", Some("JUNCTION")) => Junction,
        _ => return None,
    })
}
/// Kennt PLAN für diese Klasse überhaupt ein Bauteil im Leitungsnetz?
pub(crate) fn geraet_bekannt(klasse: &str, typ: Option<&str>) -> bool {
    aufgabe(klasse, typ).is_some()
}
fn formstueck(klasse: &str) -> Option<&'static str> {
    Some(match klasse {
        "IFCPIPEFITTING" => "PIPESEGMENT",
        "IFCDUCTFITTING" => "DUCTSEGMENT",
        "IFCCABLECARRIERFITTING" => "CABLECARRIERSEGMENT",
        _ => return None,
    })
}
fn punktname(name: &str, sonst: String) -> String {
    let t: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    if t.trim().is_empty() {
        sonst
    } else {
        t
    }
}

/// Zwei Enden einer Strecke, Höhe über dem Fußboden des Geschosses.
pub(crate) struct Verlauf {
    pub ebene: usize,
    pub enden: [(Pt, f64); 2],
    pub mm: [f64; 2],
}

impl Network {
    pub(crate) fn fremd_gruppenname(d: Dienst, gruppe: u16) -> String {
        format!("{} {gruppe:02}", d.titel())
    }
    pub(crate) fn fremd_gruppe_belegt(&self, name: &str) -> bool {
        self.points.values().any(|n| n.group_name() == name)
    }
    /// Der gewünschte Strang, falls frei, sonst der nächste freie.
    pub(crate) fn fremd_gruppe_frei(&self, d: Dienst, wunsch: Option<u16>) -> Option<u16> {
        let belegt: BTreeSet<u16> = self.points.values().filter(|n| n.s == d.0).map(|n| n.group).collect();
        wunsch.into_iter().chain(1..=999).find(|g| !belegt.contains(g))
    }
    fn fremd_an(&self, d: Dienst, gruppe: u16, b: &Book, ebene: usize, p: Pt, z: f64) -> Option<Id> {
        let soll = Node::new(0, d.0, gruppe, Open, ebene, b, p, z).height(b);
        let nah = |n: &&Node| n.s == d.0 && n.group == gruppe && n.p.dist(p).hypot(n.height(b) - soll) < NAH;
        self.points.values().find(nah).map(|n| n.id)
    }
    /// Legt eine Strecke an. Fehlt an einem Ende ein Punkt, entsteht ein
    /// Hilfspunkt, der nicht als Bauteil ausgegeben wird.
    pub(crate) fn fremd_strecke(
        &mut self,
        d: Dienst,
        gruppe: u16,
        b: &Book,
        v: &Verlauf,
        hilf: &mut BTreeSet<u32>,
    ) -> Result<u32, String> {
        let [x, y] = v.enden.map(|(p, z)| {
            self.fremd_an(d, gruppe, b, v.ebene, p, z).unwrap_or_else(|| {
                let id = self.add(d.0, gruppe, Open, v.ebene, b, p, z);
                hilf.insert(id);
                id
            })
        });
        if x == y {
            return Err("Die Strecke ist kürzer als 1 mm.".into());
        }
        if self.links.values().any(|l| (l.a, l.b) == (x, y) || (l.a, l.b) == (y, x)) {
            return Err("An dieser Stelle liegt bereits eine Strecke derselben Anlage.".into());
        }
        let id = self.connect(x, y, b)?;
        if let Some(l) = self.links.get_mut(&id) {
            l.size = v.mm;
        }
        Ok(id)
    }
    /// Setzt ein Gerät. Ein Hilfspunkt an derselben Stelle wird zum Gerät.
    pub(crate) fn fremd_geraet(
        &mut self,
        d: Dienst,
        gruppe: u16,
        b: &Book,
        (klasse, typ, name): (&str, Option<&str>, &str),
        (ebene, p, z): (usize, Pt, f64),
        hilf: &mut BTreeSet<u32>,
    ) -> Result<u32, String> {
        let r = aufgabe(klasse, typ).ok_or("Diese Klasse kennt das Leitungsnetz nicht.")?;
        if !Role::roles(d.0).contains(&r) || formstueck(klasse).is_some_and(|s| s != d.strecke()) {
            return Err(format!("{} passt nicht zu {}.", r.label(), d.titel()));
        }
        let vorhanden = self.fremd_an(d, gruppe, b, ebene, p, z).filter(|id| hilf.contains(id));
        let id = vorhanden.unwrap_or_else(|| self.add(d.0, gruppe, r, ebene, b, p, z));
        hilf.remove(&id);
        if let Some(n) = self.points.get_mut(&id) {
            n.role = r;
            n.name = punktname(name, format!("{} {id}", r.label()));
        }
        Ok(id)
    }
    /// Hilfspunkte zwischen Strecken sind kein offenes Ende.
    pub(crate) fn fremd_hilfspunkte_ordnen(&mut self, hilf: &BTreeSet<u32>) {
        for id in hilf {
            let n = self.links.values().filter(|l| l.a == *id || l.b == *id).count();
            if let Some(p) = self.points.get_mut(id) {
                p.role = if n >= 2 { Junction } else { Open };
                p.name = format!("{} {id}", p.role.label());
            }
        }
    }
    /// Gilt ein Punkt noch als Hilfspunkt? Ein Mensch kann ihm eine Aufgabe geben.
    pub(crate) fn fremd_hilfspunkt(&self, id: u32) -> bool {
        self.points
            .get(&id)
            .is_some_and(|n| matches!(n.role, Open | Junction) && n.name == format!("{} {id}", n.role.label()))
    }
    /// Breite, Höhe und Länge einer Strecke in Metern, ohne Maße beim Gerät.
    pub(crate) fn fremd_masse(&self, b: &Book, id: u32) -> Option<Vec<f64>> {
        if let Some(l) = self.links.get(&id) {
            return Some(vec![l.size[0] / 1000., l.size[1] / 1000., self.length(l, b)]);
        }
        self.points.contains_key(&id).then(Vec::new)
    }
    /// Trägt das Gerät einen anderen Namen als in der Quelldatei?
    pub(crate) fn fremd_umbenannt(&self, id: u32, name: &str) -> bool {
        self.points.get(&id).is_some_and(|n| n.name != punktname(name, format!("{} {id}", n.role.label())))
    }
    /// Strangname eines Bauteils.
    pub(crate) fn fremd_strang(&self, id: u32) -> Option<String> {
        let punkt = self.links.get(&id).map_or(id, |l| l.a);
        self.points.get(&punkt).map(Node::group_name)
    }
}

#[cfg(test)]
impl Network {
    /// Ändert den Querschnitt einer Strecke wie die Eingabe im Netzdialog.
    pub(crate) fn fremd_querschnitt(&mut self, id: u32, mm: [f64; 2]) {
        self.links.get_mut(&id).expect("Strecke").size = mm;
    }
    pub(crate) fn fremd_zahl(&self) -> [usize; 2] {
        [self.points.len(), self.links.len()]
    }
}
