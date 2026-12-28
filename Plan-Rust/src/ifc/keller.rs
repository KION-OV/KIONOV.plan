//! BIM-37 · Abdichtung als IfcCovering, Lichtschacht und Durchdringung als
//! IfcBuildingElementProxy, Drainage als IfcPipeSegment. Körper und Mengen
//! stammen aus demselben Stand wie Plan und 3D.
use super::*;
use crate::baukoerper::Face;
use crate::dacheinbau::Farbe;
use crate::keller::{rohrkennung, schachtkennung, Art, Stand, ABDICHTUNG, DRAINAGE};

type Angaben = Vec<(&'static str, String)>;

impl File {
    /// Kellerbauteile eines Geschosses. Die Höhen des Stands sind absolut,
    /// `z` ist der Fußboden des Geschosses.
    pub(super) fn keller(&mut self, s: &Stand, m: &Meta, level: Location, ebene: usize, z: f64, contained: &mut Vec<Id>) {
        let mut bauteile: BTreeMap<String, BTreeMap<Farbe, Vec<Face>>> = BTreeMap::new();
        for k in s.koerper().into_iter().filter(|k| k.ebene == ebene) {
            let farbe = k.stueck.farbe;
            // Abdichtung und Schutzschicht sind zwei Bauteile.
            let name = if farbe == Farbe::Schutzschicht { format!("{}-S", k.kennung) } else { k.kennung };
            let ziel = bauteile.entry(name).or_default().entry(farbe).or_default();
            ziel.extend(k.stueck.dreiecke(-z).into_iter().filter(echt));
        }
        for (kennung, teile) in bauteile {
            let flaechen: Vec<Id> = teile.iter().map(|(f, d)| self.faceset(d, f.zahl())).collect();
            let rep = self.tessellation(&flaechen);
            let pos = self.place(level.place, 0., 0., 0., None);
            let key = format!("basement-part/{kennung}");
            let (klasse, name, art, daten) = angaben(s, m, &kennung);
            let obj = self.root(klasse, &key, &name, &format!("$,#{pos},#{rep},{},{art}", label(&kennung)));
            self.properties(obj, &key, &kennung, &daten);
            contained.push(obj);
        }
    }
}

/// Entartete Dreiecke am Auslauf einer Schräge gehören nicht in die Datei.
pub(super) fn echt(f: &Face) -> bool {
    let [a, b, c] = f.points;
    let v = |p: (Pt, f64), q: (Pt, f64)| [q.0.x - p.0.x, q.0.y - p.0.y, q.1 - p.1];
    let (u, w) = (v(a, b), v(a, c));
    let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
    n.iter().map(|x| x * x).sum::<f64>().sqrt() > 1e-9
}

pub(super) fn oder_offen(t: Option<&String>) -> String {
    identifier(t.map_or("offen", |t| t.trim()))
}

fn angaben(s: &Stand, m: &Meta, kennung: &str) -> (&'static str, String, &'static str, Angaben) {
    let k = &s.keller;
    let mut d: Angaben = Vec::new();
    if let Some(l) = s.schaechte.iter().find(|l| schachtkennung(l.id) == kennung) {
        let a = &l.angabe;
        d.extend([
            ("Window", identifier(&a.fenster.to_string())),
            ("ClearWidth", length(a.breite)),
            ("ClearDepth", length(a.ausladung)),
            ("ShaftDepth", length(l.tiefe())),
            ("TopElevation", length(a.oberkante)),
            ("BottomElevation", length(l.sohle)),
            ("GratingArea", area(l.rost())),
            ("NetVolume", volume(l.volumen())),
            ("Material", oder_offen(a.baustoff.as_ref())),
            ("Grating", oder_offen(a.rost.as_ref())),
            ("Drain", oder_offen(a.entwaesserung.as_ref())),
            ("WindowConnection", oder_offen(a.anschluss.as_ref())),
        ]);
        let name = tr(m, ["Lichtschacht", "Bocca di lupo", "Light well", "Cour anglaise"]);
        return ("BUILDINGELEMENTPROXY", format!("{name} {kennung}"), ".NOTDEFINED.", d);
    }
    if let (DRAINAGE, Some(x), Some(r)) = (kennung, &k.drainage, &s.ring) {
        d.extend([
            ("Length", length(r.laenge)),
            ("Diameter", length(x.durchmesser)),
            ("HighPoint", length(r.hoch)),
            ("LowPoint", length(r.tief)),
            ("Material", oder_offen(x.baustoff.as_ref())),
            ("Outlet", oder_offen(x.ableitung.as_ref())),
        ]);
        let name = tr(m, ["Drainage", "Drenaggio", "Drainage", "Drainage"]);
        return ("PIPESEGMENT", name.into(), ".NOTDEFINED.", d);
    }
    if let Some(r) = s.rohre.iter().find(|r| rohrkennung(r.id) == kennung) {
        d.push(("Diameter", length(r.angabe.durchmesser)));
        d.push(("Sealing", oder_offen(r.angabe.abdichtung.as_ref())));
        let name = tr(m, ["Durchdringung", "Attraversamento", "Penetration", "Traversée"]);
        return ("BUILDINGELEMENTPROXY", format!("{name} {}", r.angabe.name.trim()), ".NOTDEFINED.", d);
    }
    let a = k.abdichtung.as_ref();
    if kennung != ABDICHTUNG {
        d.extend(s.erdflaeche().map(|v| ("NetArea", area(v))));
        if let Some(x) = a.and_then(|a| a.schutz.as_ref()) {
            d.push(("Material", identifier(x.baustoff.trim())));
            d.extend(x.dicke.map(|v| ("Thickness", length(v))));
        }
        let name = tr(m, ["Schutzschicht", "Strato di protezione", "Protection layer", "Couche de protection"]);
        return ("COVERING", name.into(), ".CLADDING.", d);
    }
    let mut art = ".MEMBRANE.";
    if let Some(a) = a {
        if let Some(x) = &a.boden {
            d.push(("SlabMaterial", identifier(x.art.titel())));
            d.push(("SlabArea", area(s.bodenflaeche())));
            d.extend(x.dicke.map(|v| ("SlabThickness", length(v))));
        }
        if let Some(x) = &a.wand {
            d.push(("WallMaterial", identifier(x.art.titel())));
            d.extend(s.wandflaeche().map(|v| ("WallArea", area(v))));
            d.extend(x.dicke.map(|v| ("WallThickness", length(v))));
        }
        d.push(("SlabWallJoint", identifier(a.anschluss.map_or("offen", |x| x.titel()))));
        if let Some(x) = &a.sockel {
            d.push(("PlinthHeight", length(x.meter)));
            d.push(("PlinthHeightSource", identifier(&x.beleg.text())));
        }
        if a.boden.iter().chain(&a.wand).all(|x| x.art == Art::WuBeton) {
            art = ".NOTDEFINED.";
        }
    }
    if let Some(w) = &k.wasser {
        d.push(("WaterExposure", identifier(w.einwirkung.titel())));
        d.push(("WaterExposureSource", identifier(&w.beleg.text())));
    }
    let name = tr(m, ["Bauwerksabdichtung", "Impermeabilizzazione", "Waterproofing", "Étanchéité"]);
    ("COVERING", name.into(), art, d)
}
