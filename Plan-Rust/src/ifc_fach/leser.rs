//! IFC-10 · Liest einzelne Bauteile einer IFC-Datei mit allem, was die Datei
//! über sie sagt. Die Datei bleibt dabei unverändert. Was der Leser nicht
//! deuten kann, steht als Grund oder Verlust am Bauteil.
use super::step::{liste, text, typisiert, verweis, verweise, wahl, wert, zahl, Datei, Satztext, Umrechnung};
use super::*;
use ifc_lite_core::{attribute_names_for_schema, is_subtype_of_for_schema};
use std::collections::HashMap;
use std::sync::Arc;

const WERTE: usize = 60;
const VERLUSTE: usize = 40;

/// Lage der Quelle im Projekt: Drehung um Z in Grad, danach Verschiebung.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ausrichtung {
    pub o: V,
    pub grad: f64,
}
impl Ausrichtung {
    fn lage(&self) -> Lage {
        let (s, c) = self.grad.to_radians().sin_cos();
        Lage { o: self.o, x: [c, s, 0.], z: [0., 0., 1.] }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kandidat {
    pub guid: String,
    pub klasse: String,
    pub name: String,
    pub geschoss: String,
}

/// Geöffnete IFC-Datei als Quelle für die Übernahme.
pub(crate) struct Quelle {
    datei: Datei,
    pub schema: String,
    pub sha: String,
    pub kandidaten: Vec<Kandidat>,
    nummern: HashMap<String, u32>,
    /// Objekt → Beziehungsklasse und Gegenstück.
    bezuege: HashMap<u32, Vec<(String, u32)>>,
    gefaerbt: HashSet<u32>,
    layer: HashSet<u32>,
}
use std::collections::HashSet;

impl std::fmt::Debug for Quelle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Quelle({}, {} Bauteile)", self.schema, self.kandidaten.len())
    }
}

/// Wandklassen, die als eigene Wand in Frage kommen.
pub(crate) fn ist_wand(k: &str) -> bool {
    matches!(k, "IFCWALL" | "IFCWALLSTANDARDCASE")
}
fn ist_stab(k: &str) -> bool {
    matches!(k, "IFCCOLUMN" | "IFCCOLUMNSTANDARDCASE" | "IFCBEAM" | "IFCBEAMSTANDARDCASE")
}
fn ist_technik(schema: &str, k: &str) -> bool {
    is_subtype_of_for_schema(schema, k, "IfcDistributionElement") && !k.ends_with("TYPE")
}

impl Quelle {
    /// `masstab` ist die Längeneinheit der Datei in Metern.
    pub fn lesen(bytes: Vec<u8>, schema: &str, masstab: f64, sha: &str) -> R<Self> {
        let schema = schema.to_ascii_uppercase();
        if crate::ifc_schema::Schema::aus_kennung(&schema).is_none() {
            return Err(format!(
                "Bauteile lassen sich aus IFC4 und IFC4.3 übernehmen. Diese Datei nennt {schema} und bleibt Referenz."
            ));
        }
        if !(masstab > 0. && masstab.is_finite()) {
            return Err("Die Längeneinheit der Datei ist nicht eindeutig.".into());
        }
        let (mut bezug, mut teile, mut einheiten, mut stil, mut layer) = (vec![], vec![], vec![], vec![], vec![]);
        let datei = Datei::lesen(Arc::new(bytes), masstab, |nr, k| match k {
            "IFCSTYLEDITEM" => stil.push(nr),
            "IFCPRESENTATIONLAYERASSIGNMENT" | "IFCPRESENTATIONLAYERWITHSTYLE" => layer.push(nr),
            "IFCUNITASSIGNMENT" => einheiten.push(nr),
            _ if k.starts_with("IFCREL") => bezug.push(nr),
            _ if ist_wand(k) || ist_stab(k) || ist_technik(&schema, k) => teile.push(nr),
            _ => {}
        });
        let mut q = Self {
            datei,
            sha: sha.into(),
            kandidaten: vec![],
            nummern: HashMap::new(),
            bezuege: HashMap::new(),
            gefaerbt: HashSet::new(),
            layer: HashSet::new(),
            schema,
        };
        for nr in stil {
            q.gefaerbt.extend(q.datei.satz(nr).and_then(|s| verweis(s.arg(0))));
        }
        for nr in layer {
            q.layer.extend(q.datei.satz(nr).map(|s| verweise(s.arg(2))).unwrap_or_default());
        }
        for nr in einheiten {
            q.einheiten_merken(nr);
        }
        for nr in bezug {
            q.beziehung(nr);
        }
        for nr in teile {
            let Some(s) = q.datei.satz(nr) else { continue };
            let Some(guid) = text(s.arg(0)).filter(|g| guid_ok(g)) else { continue };
            let geschoss = q.geschoss(nr).map_or(String::new(), |g| g.0);
            q.kandidaten.push(Kandidat { guid: guid.clone(), klasse: s.klasse.clone(), name: text(s.arg(2)).unwrap_or_default(), geschoss });
            q.nummern.insert(guid, nr);
        }
        q.kandidaten.sort_by(|a, b| (&a.klasse, &a.name, &a.guid).cmp(&(&b.klasse, &b.name, &b.guid)));
        Ok(q)
    }
    pub fn kandidat(&self, guid: &str) -> Option<&Kandidat> {
        self.kandidaten.iter().find(|k| k.guid == guid)
    }

    /// Unser Export nennt m, m², m³ und rad. Alles andere muss am Wert stehen.
    fn einheiten_merken(&mut self, nr: u32) {
        let Some(s) = self.datei.satz(nr) else { return };
        for n in verweise(s.arg(0)) {
            let Some(e) = self.datei.satz(n) else { continue };
            let Some(art) = wahl(e.arg(1)) else { continue };
            let eigen = e.klasse == "IFCSIUNIT"
                && matches!(
                    (art.as_str(), e.arg(2), e.arg(3)),
                    ("LENGTHUNIT", "$", ".METRE.")
                        | ("AREAUNIT", "$", ".SQUARE_METRE.")
                        | ("VOLUMEUNIT", "$", ".CUBIC_METRE.")
                        | ("PLANEANGLEUNIT", "$", ".RADIAN.")
                );
            if !eigen {
                self.datei.einheiten.insert(art, n);
            }
        }
    }
    fn beziehung(&mut self, nr: u32) {
        let Some(s) = self.datei.satz(nr) else { return };
        let (von, nach): (Vec<u32>, Vec<u32>) = match s.klasse.as_str() {
            // Eine Beziehung kann mehrere Eigenschaftssätze zugleich nennen.
            "IFCRELDEFINESBYPROPERTIES" | "IFCRELDEFINESBYTYPE" | "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                (verweise(s.arg(4)), verweise(s.arg(5)))
            }
            k if k.starts_with("IFCRELASSOCIATES") => (verweise(s.arg(4)), verweise(s.arg(5))),
            "IFCRELASSIGNSTOGROUP" | "IFCRELASSIGNSTOGROUPBYFACTOR" => (verweise(s.arg(4)), verweise(s.arg(6))),
            "IFCRELVOIDSELEMENT" | "IFCRELFILLSELEMENT" | "IFCRELNESTS" | "IFCRELAGGREGATES" => {
                let (oben, unten) = (verweise(s.arg(4)), verweise(s.arg(5)));
                for u in &unten {
                    let teil = oben.iter().map(|o| (format!("TEIL:{}", s.klasse), *o));
                    self.bezuege.entry(*u).or_default().extend(teil);
                }
                (oben, unten)
            }
            _ => {
                let alle: Vec<u32> = s.args.iter().skip(4).flat_map(|a| verweise(a)).collect();
                for a in alle {
                    self.bezuege.entry(a).or_default().push((s.klasse.clone(), nr));
                }
                return;
            }
        };
        for v in von {
            self.bezuege.entry(v).or_default().extend(nach.iter().map(|n| (s.klasse.clone(), *n)));
        }
    }
    fn gegenstuecke(&self, nr: u32, klasse: &str) -> Vec<u32> {
        let alle = self.bezuege.get(&nr).into_iter().flatten();
        alle.filter(|(k, _)| k == klasse).map(|(_, n)| *n).collect()
    }
    /// Name und Lage des Geschosses, falls eindeutig.
    fn geschoss(&self, nr: u32) -> Option<(String, Lage)> {
        let orte = self.gegenstuecke(nr, "IFCRELCONTAINEDINSPATIALSTRUCTURE");
        let [ort] = orte.as_slice() else { return None };
        let s = self.datei.satz(*ort).filter(|s| s.klasse == "IFCBUILDINGSTOREY")?;
        Some((text(s.arg(2)).unwrap_or_default(), self.platz(s.arg(5), 0)?))
    }

    // Lage und Form

    fn punkt(&self, a: &str) -> Option<V> {
        let (_, s) = self.datei.folge(a)?;
        let v = liste(s.arg(0));
        let n = |i: usize| v.get(i).map_or(Some(0.), |x| zahl(x));
        (s.klasse == "IFCCARTESIANPOINT").then_some([n(0)?, n(1)?, n(2)?].map(|x| x * self.datei.masstab))
    }
    fn richtung(&self, a: &str, sonst: V) -> Option<V> {
        if a == "$" {
            return Some(sonst);
        }
        let (_, s) = self.datei.folge(a)?;
        let v = liste(s.arg(0));
        let n = |i: usize| v.get(i).map_or(Some(0.), |x| zahl(x));
        einheit([n(0)?, n(1)?, n(2)?])
    }
    /// `IfcAxis2Placement3D` oder die Grundlage bei `$`.
    fn achsen(&self, a: &str) -> Option<Lage> {
        if a == "$" {
            return Some(Lage::default());
        }
        let (_, s) = self.datei.folge(a)?;
        if s.klasse != "IFCAXIS2PLACEMENT3D" {
            return None;
        }
        let z = self.richtung(s.arg(1), [0., 0., 1.])?;
        let x = self.richtung(s.arg(2), if z[0].abs() < 1. - 1e-9 { [1., 0., 0.] } else { [0., 1., 0.] })?;
        let y = einheit(kreuz(z, x))?;
        Some(Lage { o: self.punkt(s.arg(0))?, x: kreuz(y, z), z })
    }
    fn platz(&self, a: &str, tiefe: usize) -> Option<Lage> {
        let (_, s) = self.datei.folge(a)?;
        if s.klasse != "IFCLOCALPLACEMENT" || tiefe > 64 {
            return None;
        }
        let eigen = self.achsen(s.arg(1))?;
        Some(if s.arg(0) == "$" { eigen } else { self.platz(s.arg(0), tiefe + 1)?.darin(&eigen) })
    }
    /// Gerade gezogener Körper mit bekanntem Profil, sonst der Grund.
    fn koerper(&self, nr: u32, basis: &Lage) -> R<Koerper> {
        let s = self.datei.satz(nr).ok_or("Der Körper fehlt in der Datei.")?;
        if s.klasse == "IFCMAPPEDITEM" {
            return self.abbild(&s, basis);
        }
        if s.klasse != "IFCEXTRUDEDAREASOLID" {
            return Err(format!("Die Form {} hat kein einzelnes Profil.", s.klasse.trim_start_matches("IFC")));
        }
        let lage = basis.darin(&self.achsen(s.arg(1)).ok_or("Die Lage des Körpers ist unvollständig.")?);
        let r = self.richtung(s.arg(2), [0., 0., 1.]).ok_or("Die Ziehrichtung fehlt.")?;
        let laenge = zahl(s.arg(3)).map(|v| v * self.datei.masstab).filter(|v| *v > 0.).ok_or("Die Länge des Körpers fehlt.")?;
        if r[2].abs() < 1. - 1e-9 {
            return Err("Der Körper ist schräg zum Profil gezogen.".into());
        }
        let (profil, name, mitte, dreh) = self.profil(s.arg(0))?;
        let mut o = lage.punkt([mitte[0], mitte[1], 0.]);
        if r[2] < 0. {
            o = weiter(o, lage.z, -laenge);
        }
        let x = lage.vektor([dreh[0], dreh[1], 0.]);
        Ok(Koerper { profil, name, lage: Lage { o, x, z: lage.z }, laenge })
    }
    fn abbild(&self, s: &Satztext, basis: &Lage) -> R<Koerper> {
        let eigen = || "Die Form ist eine Abbildung mit eigener Lage oder eigenem Maßstab.".to_owned();
        let (_, karte) = self.datei.folge(s.arg(0)).ok_or("Die abgebildete Form fehlt.")?;
        let (_, ziel) = self.datei.folge(s.arg(1)).ok_or("Die Lage der Abbildung fehlt.")?;
        let ursprung = self.achsen(karte.arg(0)).ok_or_else(eigen)?;
        let gerade = |a: &str, soll: V| self.richtung(a, soll).is_some_and(|v| abstand(v, soll) < 1e-9);
        let gleich = ziel.klasse == "IFCCARTESIANTRANSFORMATIONOPERATOR3D"
            && gerade(ziel.arg(0), [1., 0., 0.])
            && gerade(ziel.arg(1), [0., 1., 0.])
            && gerade(ziel.arg(4), [0., 0., 1.])
            && self.punkt(ziel.arg(2)).is_some_and(|p| abstand(p, [0.; 3]) < 1e-9)
            && abstand(ursprung.o, [0.; 3]) < 1e-9
            && abstand(ursprung.x, [1., 0., 0.]) < 1e-9
            && abstand(ursprung.z, [0., 0., 1.]) < 1e-9;
        let faktor = if ziel.arg(3) == "$" { Some(1.) } else { zahl(ziel.arg(3)) };
        let faktor = faktor.filter(|v| gleich && *v > 0.).ok_or_else(eigen)?;
        let (_, form) = self.datei.folge(karte.arg(1)).ok_or("Die abgebildete Form fehlt.")?;
        match verweise(form.arg(3)).as_slice() {
            [n] if self.datei.satz(*n).is_some_and(|s| s.klasse != "IFCMAPPEDITEM") => {
                let k = self.koerper(*n, &Lage::default())?;
                Ok(k.im_massstab(faktor, basis))
            }
            _ => Err("Das Bauteil besteht aus mehreren Körpern.".into()),
        }
    }
    /// Profil, Name, Mittelpunkt und lokale X-Richtung in der Profilebene.
    fn profil(&self, a: &str) -> R<(Profil, String, [f64; 2], [f64; 2])> {
        let (_, s) = self.datei.folge(a).ok_or("Das Profil fehlt in der Datei.")?;
        if wahl(s.arg(0)).as_deref() != Some("AREA") {
            return Err("Das Profil beschreibt keine Fläche.".into());
        }
        let name = text(s.arg(1)).unwrap_or_default();
        let m = |i: usize| -> R<f64> {
            let v = zahl(s.arg(i)).map(|v| v * self.datei.masstab).filter(|v| *v > 0.);
            v.ok_or_else(|| "Ein Profilmaß fehlt.".to_owned())
        };
        let profil = match s.klasse.as_str() {
            "IFCRECTANGLEPROFILEDEF" => Profil::Rechteck { x: m(3)?, y: m(4)? },
            "IFCCIRCLEPROFILEDEF" => Profil::Kreis { d: 2. * m(3)? },
            "IFCCIRCLEHOLLOWPROFILEDEF" => Profil::Rohr { d: 2. * m(3)?, wand: m(4)? },
            "IFCISHAPEPROFILEDEF" => {
                if (8..=9).any(|i| s.arg(i) != "$" && zahl(s.arg(i)) != Some(0.)) {
                    return Err("Das I-Profil hat geneigte oder gerundete Flansche.".into());
                }
                Profil::DoppelT { breite: m(3)?, hoehe: m(4)?, steg: m(5)?, flansch: m(6)?, radius: m(7).ok() }
            }
            k => return Err(format!("Das Profil {} kennt PLAN nicht.", k.trim_start_matches("IFC"))),
        };
        let (mut mitte, mut dreh) = ([0.; 2], [1., 0.]);
        if s.arg(2) != "$" {
            let (_, p) = self.datei.folge(s.arg(2)).ok_or("Die Lage des Profils fehlt.")?;
            let o = self.punkt(p.arg(0)).ok_or("Die Lage des Profils fehlt.")?;
            let r = self.richtung(p.arg(1), [1., 0., 0.]).ok_or("Die Lage des Profils fehlt.")?;
            (mitte, dreh) = ([o[0], o[1]], [r[0], r[1]]);
        }
        Ok((profil, name, mitte, dreh))
    }

    // Bauteil mit allen Angaben

    /// Ein Bauteil mit seinen Öffnungen, in Projektlage.
    pub fn rohteil(&self, guid: &str, a: &Ausrichtung) -> R<Rohteil> {
        let nr = *self.nummern.get(guid).ok_or("Dieses Bauteil gibt es in der geöffneten Datei nicht.")?;
        let mut t = self.teil(nr, a)?;
        for loch in self.gegenstuecke(nr, "IFCRELVOIDSELEMENT") {
            let teil = self.teil(loch, a)?;
            let fuellungen = self.gegenstuecke(loch, "IFCRELFILLSELEMENT");
            let fuellungen = fuellungen.into_iter().map(|f| self.teil(f, a)).collect::<R<Vec<_>>>()?;
            t.oeffnungen.push(Oeffnung { teil, fuellungen });
        }
        Ok(t)
    }
    fn teil(&self, nr: u32, a: &Ausrichtung) -> R<Rohteil> {
        let s = self.datei.satz(nr).ok_or("Ein Bauteil der Datei ist unlesbar.")?;
        let guid = text(s.arg(0)).filter(|g| guid_ok(g)).ok_or("Ein Bauteil hat keine gültige GlobalId.")?;
        let welt = a.lage();
        let ort = self.platz(s.arg(5), 0).ok_or("Die Platzierung in der Datei ist nicht eindeutig.")?;
        let mut t = Rohteil {
            guid,
            klasse: s.klasse.clone(),
            name: text(s.arg(2)),
            beschreibung: text(s.arg(3)),
            objekttyp: text(s.arg(4)),
            tag: text(s.arg(7)),
            lage: welt.darin(&ort),
            masstab: self.datei.masstab,
            ..Default::default()
        };
        if s.arg(1) != "$" {
            t.verlust("Bearbeitungsvermerk", "IfcOwnerHistory wird nicht weitergegeben");
        }
        if let Some((name, g)) = self.geschoss(nr) {
            t.geschoss = name;
            t.geschoss_z = Some(welt.darin(&g).o[2]);
        }
        self.attribute(&s, &mut t);
        self.form(&s, &mut t);
        self.stoffe(nr, &mut t);
        self.angaben(nr, &mut t);
        Ok(t)
    }
    fn attribute(&self, s: &Satztext, t: &mut Rohteil) {
        let namen = attribute_names_for_schema(&self.schema, &s.klasse).unwrap_or_default();
        for (i, name) in namen.iter().enumerate().skip(8) {
            let roh = s.arg(i);
            if roh == "$" {
                continue;
            }
            if name.eq_ignore_ascii_case("PredefinedType") {
                t.predefined = wahl(roh).filter(|p| aufzaehlung_ok(p));
            } else if step::einfach(roh) {
                t.weitere.push(((*name).to_owned(), roh.to_owned()));
            } else {
                t.verlust(name, "Verweis auf einen anderen Satz");
            }
        }
    }
    fn form(&self, s: &Satztext, t: &mut Rohteil) {
        let formen = self.datei.folge(s.arg(6)).map(|(_, s)| verweise(s.arg(2))).unwrap_or_default();
        let mut koerper = Vec::new();
        for f in formen {
            let Some(r) = self.datei.satz(f) else { continue };
            let art = text(r.arg(1)).unwrap_or_default();
            if art.eq_ignore_ascii_case("Body") {
                koerper.push((f, r));
            } else {
                t.verlust(&format!("Darstellung {art}"), "Nur der Körper wird übernommen");
            }
        }
        let [(nr, r)] = koerper.as_slice() else {
            t.formgrund = if koerper.is_empty() { "Das Bauteil hat keinen Körper." } else { "Das Bauteil hat mehrere Körperdarstellungen." }.into();
            return;
        };
        let teile = verweise(r.arg(3));
        if teile.iter().any(|n| self.gefaerbt.contains(n)) {
            t.verlust("Farbe und Oberfläche", "PLAN färbt nach Baustoff und Gewerk");
        }
        if teile.iter().chain([nr]).any(|n| self.layer.contains(n)) {
            t.verlust("Layer", "Layer werden nicht ausgetauscht");
        }
        match teile.as_slice() {
            [n] => match self.koerper(*n, &t.lage) {
                Ok(k) => t.form = Some(k),
                Err(e) => t.formgrund = e,
            },
            _ => t.formgrund = "Das Bauteil besteht aus mehreren Körpern.".into(),
        }
        match self.datei.ausschnitt(*nr, Umrechnung::Keine) {
            Ok(a) => t.koerper = Some(a),
            Err(e) => t.verlust("Originalkörper", &e),
        }
    }

    // Baustoffe

    fn stoffe(&self, nr: u32, t: &mut Rohteil) {
        let mut wurzeln = self.gegenstuecke(nr, "IFCRELASSOCIATESMATERIAL");
        if wurzeln.is_empty() {
            for typ in self.gegenstuecke(nr, "IFCRELDEFINESBYTYPE") {
                wurzeln.extend(self.gegenstuecke(typ, "IFCRELASSOCIATESMATERIAL"));
            }
        }
        let wurzel = match wurzeln.as_slice() {
            [] => return,
            [w] => *w,
            _ => return t.verlust("Baustoff", "Mehrere Baustoffangaben an einem Bauteil"),
        };
        let Some(mut s) = self.datei.satz(wurzel) else { return };
        let mut satz_nr = wurzel;
        if matches!(s.klasse.as_str(), "IFCMATERIALLAYERSETUSAGE" | "IFCMATERIALPROFILESETUSAGE") {
            if s.klasse == "IFCMATERIALLAYERSETUSAGE" {
                t.schichtlage = zahl(s.arg(3)).map(|v| Schichtlage {
                    quer: wahl(s.arg(1)).as_deref() == Some("AXIS2"),
                    positiv: wahl(s.arg(2)).as_deref() == Some("POSITIVE"),
                    versatz: v * self.datei.masstab,
                });
            } else {
                t.verlust("Bezugspunkt des Profils", "Die Achse liegt in PLAN in der Profilmitte");
            }
            let Some((n, innen)) = self.datei.folge(s.arg(0)) else { return };
            (satz_nr, s) = (n, innen);
        }
        match s.klasse.as_str() {
            "IFCMATERIALLAYERSET" => {
                t.aufbau = text(s.arg(1)).unwrap_or_default();
                for n in verweise(s.arg(0)) {
                    let Some(l) = self.datei.satz(n) else { continue };
                    let mut lage = self.stoff(l.arg(0));
                    lage.dicke = zahl(l.arg(1)).map(|v| v * self.datei.masstab);
                    lage.schicht = text(l.arg(3)).unwrap_or_default();
                    lage.schichtkategorie = text(l.arg(5)).unwrap_or_default();
                    t.stoffe.push(lage);
                }
            }
            "IFCMATERIALPROFILESET" => {
                for n in verweise(s.arg(2)) {
                    t.stoffe.extend(self.datei.satz(n).map(|p| self.stoff(p.arg(2))));
                }
            }
            "IFCMATERIALCONSTITUENTSET" => {
                for n in verweise(s.arg(2)) {
                    t.stoffe.extend(self.datei.satz(n).map(|p| self.stoff(p.arg(2))));
                }
            }
            "IFCMATERIALLIST" => {
                let namen = liste(s.arg(0));
                t.stoffe.extend(namen.iter().map(|m| self.stoff(m)));
            }
            "IFCMATERIAL" => t.stoffe.push(self.stoff(&format!("#{satz_nr}"))),
            k => return t.verlust("Baustoff", &format!("{k} kennt PLAN nicht")),
        }
        match self.datei.ausschnitt(satz_nr, Umrechnung::Meter) {
            Ok(a) => t.material = Some(a),
            Err(e) => t.verlust("Baustoffangaben im Original", &e),
        }
    }
    fn stoff(&self, a: &str) -> Lagenstoff {
        let Some((_, m)) = self.datei.folge(a) else { return Lagenstoff::default() };
        Lagenstoff {
            name: text(m.arg(0)).unwrap_or_default(),
            beschreibung: text(m.arg(1)).unwrap_or_default(),
            kategorie: text(m.arg(2)).unwrap_or_default(),
            ..Default::default()
        }
    }

    // Eigenschaften, Typ und übrige Beziehungen

    fn angaben(&self, nr: u32, t: &mut Rohteil) {
        for (art, n) in self.bezuege.get(&nr).into_iter().flatten() {
            match art.as_str() {
                "IFCRELDEFINESBYPROPERTIES" => self.eigenschaften(*n, t),
                "IFCRELDEFINESBYTYPE" => self.typ(*n, t),
                "IFCRELASSIGNSTOGROUP" => self.gruppe(*n, t),
                "IFCRELNESTS" | "IFCRELAGGREGATES" => {
                    let kind = self.datei.satz(*n).map_or(String::new(), |s| s.klasse);
                    if kind == "IFCDISTRIBUTIONPORT" {
                        t.verlust("Anschlüsse", "Ports werden nicht übernommen, Leitungen verbinden sich über gemeinsame Enden");
                    } else {
                        t.verlust("Einzelteile", &format!("{} gehört in der Datei zu diesem Bauteil", klassentitel(&kind)));
                    }
                }
                "IFCRELCONNECTSPORTTOELEMENT" | "IFCRELCONNECTSPORTS" => {
                    t.verlust("Anschlüsse", "Ports werden nicht übernommen, Leitungen verbinden sich über gemeinsame Enden");
                }
                k if k.starts_with("IFCRELASSOCIATES") && BEZUEGE.contains(&&k[3..]) => self.verweis_auf(&k[3..], *n, t),
                "IFCRELASSOCIATESMATERIAL" | "IFCRELCONTAINEDINSPATIALSTRUCTURE" | "IFCRELVOIDSELEMENT" | "IFCRELFILLSELEMENT" => {}
                "TEIL:IFCRELVOIDSELEMENT" | "TEIL:IFCRELFILLSELEMENT" => {}
                k if k.starts_with("TEIL:") => t.verlust("Zusammenstellung", "Das Bauteil gehört in der Datei zu einer Baugruppe"),
                k => t.verlust("Weitere Beziehung", k),
            }
        }
    }
    fn eigenschaften(&self, nr: u32, t: &mut Rohteil) {
        let Some(s) = self.datei.satz(nr) else { return };
        let name = text(s.arg(2)).unwrap_or_default();
        // Diesen Satz schreibt PLAN bei jedem Export selbst neu.
        if name == "KIONOV" {
            return;
        }
        let mengen = s.klasse == "IFCELEMENTQUANTITY";
        let mut werte = Vec::new();
        for n in verweise(s.arg(if mengen { 5 } else { 4 })) {
            let Some(e) = self.datei.satz(n) else { continue };
            let v = match e.klasse.as_str() {
                "IFCPROPERTYSINGLEVALUE" => self.mit_einheit(e.arg(2), e.arg(3)),
                "IFCPROPERTYENUMERATEDVALUE" | "IFCPROPERTYLISTVALUE" => {
                    // Bei einer Aufzählung steht die Einheit an deren Vorgabe.
                    let vorgabe = self.datei.folge(e.arg(3)).filter(|(_, s)| s.klasse == "IFCPROPERTYENUMERATION");
                    let einheit = vorgabe.as_ref().map_or(e.arg(3), |(_, s)| s.arg(2));
                    liste(e.arg(2)).iter().map(|v| self.mit_einheit(v, einheit)).collect::<Vec<_>>().join(", ")
                }
                "IFCPROPERTYBOUNDEDVALUE" => {
                    format!("{} bis {}", self.mit_einheit(e.arg(3), e.arg(4)), self.mit_einheit(e.arg(2), e.arg(4)))
                }
                k if k.starts_with("IFCQUANTITY") => self.menge(k, e.arg(3), e.arg(2)),
                k => k.trim_start_matches("IFC").to_owned(),
            };
            werte.push((text(e.arg(0)).unwrap_or_default(), v));
        }
        werte.truncate(WERTE);
        match self.datei.ausschnitt(nr, Umrechnung::Einheiten) {
            Ok(inhalt) => t.saetze.push(Satz { name, mengen, werte, inhalt }),
            Err(e) => t.verlust(&format!("Eigenschaftssatz {name}"), &e),
        }
    }
    /// Längen zeigt die Übersicht in Millimetern, andere Werte wie in der Datei.
    fn mit_einheit(&self, v: &str, einheit: &str) -> String {
        match typisiert(v) {
            Some((k, w)) if k.ends_with("LENGTHMEASURE") => self.laenge(&w, einheit),
            _ => wert(v),
        }
    }
    fn menge(&self, k: &str, v: &str, einheit: &str) -> String {
        match k {
            "IFCQUANTITYLENGTH" => self.laenge(v, einheit),
            _ => wert(v),
        }
    }
    /// Eine am Wert genannte Einheit geht der des Projekts vor. Eine
    /// unbekannte wird nicht geraten, dann steht der Wert wie in der Datei.
    fn laenge(&self, v: &str, einheit: &str) -> String {
        match (zahl(v), self.in_metern(einheit)) {
            (Some(x), Some(f)) => format!("{} mm", super::zahl(x * f * 1000., 3)),
            _ => wert(v),
        }
    }
    /// Länge einer Einheit in Metern.
    fn in_metern(&self, einheit: &str) -> Option<f64> {
        if einheit == "$" {
            return Some(self.datei.masstab);
        }
        let si = |s: &Satztext| {
            let laenge = s.klasse == "IFCSIUNIT" && wahl(s.arg(1)).as_deref() == Some("LENGTHUNIT") && s.arg(3) == ".METRE.";
            match s.arg(2) {
                _ if !laenge => None,
                "$" => Some(1.),
                ".MILLI." => Some(1e-3),
                ".CENTI." => Some(1e-2),
                ".DECI." => Some(1e-1),
                ".KILO." => Some(1e3),
                _ => None,
            }
        };
        let (_, s) = self.datei.folge(einheit)?;
        if s.klasse != "IFCCONVERSIONBASEDUNIT" || wahl(s.arg(1)).as_deref() != Some("LENGTHUNIT") {
            return si(&s);
        }
        // Fuß und Zoll nennen ihren Faktor zu einer SI-Einheit.
        let (_, m) = self.datei.folge(s.arg(3)).filter(|(_, m)| m.klasse == "IFCMEASUREWITHUNIT")?;
        let faktor = typisiert(m.arg(0)).map_or_else(|| zahl(m.arg(0)), |(_, w)| zahl(&w))?;
        Some(faktor * si(&self.datei.folge(m.arg(1))?.1)?)
    }
    fn typ(&self, nr: u32, t: &mut Rohteil) {
        let Some(s) = self.datei.satz(nr) else { return };
        let name = text(s.arg(2)).unwrap_or_default();
        let Some(guid) = text(s.arg(0)).filter(|g| guid_ok(g)) else {
            return t.verlust("Bauteiltyp", "Der Typ hat keine gültige GlobalId");
        };
        // Sätze am Typ gelten für alle Vorkommen und gehen mit dem Typ hinaus.
        let form = verweis(liste(s.arg(6)).first().map_or("$", String::as_str)).is_some();
        if form {
            t.verlust("Typgeometrie", "Die Form steht am Bauteil, nicht am Typ");
        }
        match self.datei.ausschnitt_aus(nr, Umrechnung::Einheiten, |s| {
            if let Some(a) = s.args.get_mut(6) {
                *a = "$".into();
            }
        }) {
            Ok(inhalt) if t.typ.is_none() => t.typ = Some(Fremdtyp { guid, name, inhalt }),
            Ok(_) => t.verlust("Bauteiltyp", "Mehrere Typen an einem Bauteil"),
            Err(e) => t.verlust(&format!("Bauteiltyp {name}"), &e),
        }
    }
    fn gruppe(&self, nr: u32, t: &mut Rohteil) {
        let Some(s) = self.datei.satz(nr) else { return };
        let name = text(s.arg(2)).unwrap_or_default();
        let guid = text(s.arg(0)).filter(|g| guid_ok(g));
        let (Some(guid), true) = (guid, ANLAGEN.contains(&s.klasse.as_str())) else {
            return t.verlust(&format!("Gruppe {name}"), &format!("{} wird nicht übernommen", s.klasse));
        };
        if self.bezuege.get(&nr).is_some_and(|b| !b.is_empty()) {
            t.verlust("Angaben an der Anlage", "Eigenschaften, Klassifikation und Zuordnungen der Anlage selbst werden nicht übernommen");
        }
        t.anlagen.push(Anlage {
            guid,
            name,
            beschreibung: text(s.arg(3)),
            objekttyp: text(s.arg(4)),
            lang: text(s.arg(5)),
            predefined: wahl(s.arg(6)).filter(|p| aufzaehlung_ok(p)),
            klasse: s.klasse,
        });
    }
    fn verweis_auf(&self, art: &str, nr: u32, t: &mut Rohteil) {
        let Some(s) = self.datei.satz(nr) else { return };
        let teile: Vec<String> = s.args.iter().take(4).filter_map(|a| text(a)).filter(|a| !a.is_empty()).collect();
        match self.datei.ausschnitt(nr, Umrechnung::Keine) {
            Ok(inhalt) => t.bezuege.push(Bezug { art: art.into(), text: teile.join(" · "), inhalt }),
            Err(e) => t.verlust("Klassifikation oder Dokument", &e),
        }
    }
}
impl Koerper {
    fn im_massstab(self, f: f64, basis: &Lage) -> Self {
        let profil = match self.profil {
            Profil::Rechteck { x, y } => Profil::Rechteck { x: x * f, y: y * f },
            Profil::Kreis { d } => Profil::Kreis { d: d * f },
            Profil::Rohr { d, wand } => Profil::Rohr { d: d * f, wand: wand * f },
            Profil::DoppelT { breite, hoehe, steg, flansch, radius } => Profil::DoppelT {
                breite: breite * f,
                hoehe: hoehe * f,
                steg: steg * f,
                flansch: flansch * f,
                radius: radius.map(|r| r * f),
            },
        };
        let innen = Lage { o: self.lage.o.map(|v| v * f), ..self.lage };
        Self { profil, name: self.name, lage: basis.darin(&innen), laenge: self.laenge * f }
    }
}
fn einheit(v: V) -> Option<V> {
    let l = skalar(v, v).sqrt();
    (l > 1e-12 && l.is_finite()).then(|| v.map(|x| x / l))
}
impl Rohteil {
    fn verlust(&mut self, eigenschaft: &str, grund: &str) {
        let neu = (eigenschaft.to_owned(), grund.to_owned());
        if self.verluste.len() < VERLUSTE && !self.verluste.contains(&neu) {
            self.verluste.push(neu);
        }
    }
}
