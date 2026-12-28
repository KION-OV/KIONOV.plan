//! BIM-37 · Zug als IfcChimney über alle Geschosse, Feuerstätte mit Rauchrohr
//! als IfcBuildingElementProxy. Körper und Mengen stammen aus demselben Stand
//! wie Plan und 3D. Öffnungen schreiben Platten und Dach selbst.
use super::keller::{echt, oder_offen};
use super::*;
use crate::baukoerper::Face;
use crate::dacheinbau::Farbe;
use crate::schornstein::stand::{Ofenstand, Zugstand};
use crate::schornstein::{ofenkennung, zugkennung, Stand};

type Angaben = Vec<(&'static str, String)>;

impl File {
    /// Züge und Feuerstätten, die in diesem Geschoss stehen. Die Höhen des
    /// Stands sind absolut, `z` ist der Fußboden des Geschosses.
    pub(super) fn schornstein(&mut self, s: &Stand, m: &Meta, level: Location, ebene: usize, z: f64, contained: &mut Vec<Id>) {
        for x in s.zuege.iter().filter(|x| x.angabe.von == ebene) {
            let name = tr(m, ["Schornstein", "Canna fumaria", "Chimney", "Conduit de fumée"]);
            self.feuerteil(s, level, z, "CHIMNEY", name, &zugkennung(x.id), &zugdaten(x), contained);
        }
        for x in s.oefen.iter().filter(|x| x.angabe.ebene == ebene) {
            let name = tr(m, ["Feuerstätte", "Apparecchio a fuoco", "Fireplace or stove", "Foyer"]);
            self.feuerteil(s, level, z, "BUILDINGELEMENTPROXY", name, &ofenkennung(x.id), &ofendaten(x), contained);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn feuerteil(
        &mut self,
        s: &Stand,
        level: Location,
        z: f64,
        klasse: &'static str,
        name: &str,
        kennung: &str,
        daten: &Angaben,
        contained: &mut Vec<Id>,
    ) {
        let mut teile: BTreeMap<Farbe, Vec<Face>> = BTreeMap::new();
        for k in s.ganz(kennung) {
            teile.entry(k.farbe).or_default().extend(k.dreiecke(-z).into_iter().filter(echt));
        }
        let flaechen: Vec<Id> = teile.iter().map(|(f, d)| self.faceset(d, f.zahl())).collect();
        if flaechen.is_empty() {
            return;
        }
        let rep = self.tessellation(&flaechen);
        let pos = self.place(level.place, 0., 0., 0., None);
        let key = format!("chimney-part/{kennung}");
        let titel = format!("{name} {kennung}");
        let obj = self.root(klasse, &key, &titel, &format!("$,#{pos},#{rep},{},.NOTDEFINED.", label(kennung)));
        self.properties(obj, &key, kennung, daten);
        contained.push(obj);
    }
}

fn zugdaten(x: &Zugstand) -> Angaben {
    let a = &x.angabe;
    let (breite, tiefe) = a.aussen();
    let schalen: Vec<String> = a
        .schalen
        .iter()
        .map(|s| {
            let stoff = s.baustoff.as_deref().map_or("Baustoff offen", str::trim);
            format!("{} {} mm, {stoff}", s.art.titel(), (s.dicke * 1e4).round() / 10.)
        })
        .collect();
    let mut d: Angaben = vec![
        ("Length", length(x.laenge())),
        ("ClearWidth", length(a.breite)),
        ("ClearDepth", length(a.tiefe)),
        ("ClearArea", area(a.querschnitt())),
        ("OuterWidth", length(breite)),
        ("OuterDepth", length(tiefe)),
        ("NetVolume", volume(x.volumen())),
        ("BottomElevation", length(x.unten)),
        ("TopElevation", length(x.oben)),
        ("Shells", format!("IFCTEXT({})", text(&schalen.join("; ")))),
        ("SlabOpenings", identifier(&x.decken.len().to_string())),
        ("CleaningOpenings", identifier(&a.reinigung.len().to_string())),
    ];
    if x.dach.is_some() {
        d.push(("HeightAboveRoof", length(a.ueber_dach)));
    }
    match &a.abstand {
        Some(b) => {
            d.push(("DistanceToWood", length(b.meter)));
            d.push(("DistanceToWoodSource", identifier(&b.beleg.text())));
        }
        None => d.push(("DistanceToWood", identifier("offen"))),
    }
    d
}
fn ofendaten(x: &Ofenstand) -> Angaben {
    let a = &x.angabe;
    let mut d: Angaben = vec![
        ("Kind", identifier(a.art.titel())),
        ("Width", length(a.breite)),
        ("Depth", length(a.tiefe)),
        ("Height", length(a.hoehe)),
        ("Material", oder_offen(a.baustoff.as_ref())),
    ];
    match (&a.anschluss, &x.rohr) {
        (Some(b), Some(r)) => d.extend([
            ("Chimney", identifier(&zugkennung(b.zug))),
            ("ConnectionHeight", length(b.hoehe)),
            ("PipeDiameter", length(b.durchmesser)),
            ("PipeLength", length(r.laenge())),
        ]),
        _ => d.push(("Chimney", identifier("offen"))),
    }
    d
}
