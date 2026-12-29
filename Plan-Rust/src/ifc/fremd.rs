//! IFC-10 · Übernommene Bauteile mit ihren ursprünglichen Kennungen und
//! externen Angaben schreiben. Was PLAN selbst führt, kommt aus dem Modell.
//! Alles Übrige geht so hinaus, wie die Quelldatei es nannte.
use super::*;
use crate::ifc_fach::step::{ascii, trennen, Satztext};
use crate::ifc_fach::{self, auftrag, Anlage, Ausschnitt, Fremdtyp, Herkunft, Jetzt, Lage, Lagenstoff, Offen, Profil, Rohteil};
use crate::netze::fachmodell::Product;
use crate::stuetze::Querschnitt;
use ifc_lite_core::{attribute_names_for_schema, is_subtype_of_for_schema};

/// Angaben je Haus, einmal vor dem Schreiben ausgewertet.
#[derive(Default)]
pub(super) struct Fach {
    teile: BTreeMap<String, (Herkunft, Jetzt)>,
    offen: BTreeMap<usize, Vec<Offen>>,
    /// Strangname und Anlage der Quelle.
    anlagen: BTreeMap<String, Anlage>,
    /// Anlagen, die nur offene Bauteile haben.
    weitere: BTreeMap<String, (Anlage, Vec<Id>)>,
    typen: BTreeMap<String, (Fremdtyp, Vec<Id>)>,
}
impl Fach {
    pub fn aus(d: &Doc, b: &Book) -> Self {
        let f = &b.fachbauteile;
        let mut out = Self { anlagen: f.anlagen.clone(), ..Default::default() };
        for (k, h) in &f.herkunft {
            if let Some(j) = ifc_fach::jetzt(d, b, k, h) {
                out.teile.insert(k.clone(), (h.clone(), j));
            }
        }
        for o in f.offen.values() {
            // Fehlt das Geschoss, bleibt das Bauteil im untersten und behält seine Lage.
            let ix = auftrag::geschoss(b, &o.ebene).unwrap_or(0);
            out.offen.entry(ix).or_default().push(o.clone());
        }
        out
    }
}

/// Welche externen Angaben am Bauteil noch gelten.
struct Gilt {
    mengen: bool,
    typ: bool,
    baustoff: Baustoff,
}
enum Baustoff {
    /// Wie in der Quelldatei.
    Original,
    /// Nur der Name, etwa nach einer Änderung des Profils.
    Name(String),
    Keiner,
}

impl File {
    /// Kennung, Name und Attribute der Quelle für ein übernommenes Bauteil.
    pub(super) fn fremder_kopf(&self, kind: &str, key: &str, name: &str, tail: &str) -> Option<(String, String, String)> {
        let (h, j) = self.fach.teile.get(key).filter(|(h, _)| h.gilt(kind, key))?;
        let t = &h.teil;
        let mut attribute = trennen(tail)?;
        let feld = |v: &Option<String>| v.as_deref().map_or("$".into(), label);
        if !j.eigener_typ {
            *attribute.first_mut()? = feld(&t.objekttyp);
        }
        *attribute.get_mut(3)? = feld(&t.tag);
        let stelle = if matches!(kind, "WINDOW" | "DOOR") { 6 } else { 4 };
        if let Some(a) = attribute.get_mut(stelle) {
            *a = t.predefined.as_ref().map_or("$".into(), |p| format!(".{p}."));
        }
        // Ein in PLAN geänderter Name gilt vor dem Namen der Datei.
        let name = if j.umbenannt { label(name) } else { feld(&t.name) };
        Some((t.guid.clone(), format!("{name},{}", feld(&t.beschreibung)), attribute.join(",")))
    }
    fn fremd(&self, key: &str) -> Option<(Herkunft, Jetzt)> {
        self.fach.teile.get(key).cloned()
    }

    // Sätze aus der Quelldatei

    /// Schreibt einen Satz der Quelle, gleiche Sätze nur einmal.
    fn fremdsatz(&mut self, mut s: Satztext) -> Id {
        let zeile = format!("{}({})", s.klasse, s.args.join(","));
        if let Some(&id) = self.zeilen.get(&zeile) {
            return id;
        }
        if is_subtype_of_for_schema(self.schema.kennung(), &s.klasse, "IfcRoot") {
            let guid = s.arg(0).trim_matches('\'').to_owned();
            if !self.guids.insert(guid.clone()) {
                // Gleiche Kennung mit anderem Inhalt braucht eine neue.
                let neu = global_id(&self.uid, s.klasse.trim_start_matches("IFC"), &format!("extern/{zeile}"));
                self.duplicate |= !self.guids.insert(neu.clone());
                s.args[0] = format!("'{neu}'");
            }
        }
        let id = self.entity(format!("{}({})", s.klasse, s.args.join(",")));
        self.zeilen.insert(zeile, id);
        id
    }
    /// `None`, wenn das Zielschema den Inhalt nicht kennt.
    fn einsetzen(&mut self, a: &Ausschnitt) -> Option<Id> {
        let (schema, kontext) = (self.schema.kennung(), self.body);
        a.einsetzen(schema, kontext, |s| self.fremdsatz(s))
    }

    /// Hängt alle externen Angaben an ein schon geschriebenes Bauteil.
    pub(super) fn fremde_angaben(&mut self, key: &str, obj: Id) {
        let Some((h, j)) = self.fremd(key) else { return };
        let profilsatz = h.teil.material.as_ref().and_then(|m| m.zeilen.last()).is_some_and(|z| z.starts_with("IFCMATERIALPROFILESET"));
        let baustoff = if key.starts_with("item/") && h.teil.klasse.starts_with("IFCWALL") {
            // Die geschichtete Wand hat ihren Aufbau schon geschrieben.
            if j.geschichtet || !j.querschnitt { Baustoff::Keiner } else { Baustoff::Original }
        } else if !j.stoff {
            j.stoffname.clone().map_or(Baustoff::Keiner, Baustoff::Name)
        } else if profilsatz && !j.querschnitt {
            h.teil.stoffe.first().map_or(Baustoff::Keiner, |s| Baustoff::Name(s.name.clone()))
        } else {
            Baustoff::Original
        };
        self.anhaengen(key, obj, &h.teil, Gilt { mengen: j.masse, typ: !j.eigener_typ, baustoff });
    }
    fn anhaengen(&mut self, key: &str, obj: Id, t: &Rohteil, gilt: Gilt) {
        let mut n = 0;
        for satz in t.saetze.iter().filter(|s| gilt.mengen || !s.mengen) {
            if let Some(id) = self.einsetzen(&satz.inhalt) {
                n += 1;
                self.root("RELDEFINESBYPROPERTIES", &format!("{key}/extern/{n}"), "", &format!("(#{obj}),#{id}"));
            }
        }
        for b in &t.bezuege {
            if let Some(id) = self.einsetzen(&b.inhalt) {
                n += 1;
                self.root(&b.art, &format!("{key}/extern/{n}"), "", &format!("(#{obj}),#{id}"));
            }
        }
        if let Some(typ) = t.typ.as_ref().filter(|v| gilt.typ && v.inhalt.passt(self.schema.kennung())) {
            let k = format!("{}/{}", typ.guid, typ.inhalt.zeilen.join(";"));
            self.fach.typen.entry(k).or_insert_with(|| (typ.clone(), vec![])).1.push(obj);
        }
        let stoff = match gilt.baustoff {
            Baustoff::Keiner => None,
            Baustoff::Name(n) => Some(self.baustoffname(&n, "", "")),
            Baustoff::Original => t.material.as_ref().and_then(|m| self.einsetzen(m)).map(|id| self.schichtlage(t, id)),
        };
        if let Some(id) = stoff {
            self.root("RELASSOCIATESMATERIAL", &format!("{key}/extern"), "", &format!("(#{obj}),#{id}"));
        }
    }
    /// Der Schichtaufbau braucht an der Wand auch seine Lage.
    fn schichtlage(&mut self, t: &Rohteil, id: Id) -> Id {
        let satz = t.material.as_ref().and_then(|m| m.zeilen.last()).is_some_and(|z| z.starts_with("IFCMATERIALLAYERSET("));
        let Some(l) = t.schichtlage.filter(|_| satz) else { return id };
        self.entity(format!(
            "IFCMATERIALLAYERSETUSAGE(#{id},.{}.,.{}.,{},$)",
            if l.quer { "AXIS2" } else { "AXIS3" },
            if l.positiv { "POSITIVE" } else { "NEGATIVE" },
            real(l.versatz)
        ))
    }
    fn baustoffname(&mut self, name: &str, beschreibung: &str, kategorie: &str) -> Id {
        let feld = |v: &str| if v.is_empty() { "$".into() } else { label(v) };
        let text = format!("IFCMATERIAL({},{},{})", label(name), feld(beschreibung), feld(kategorie));
        if let Some(&id) = self.zeilen.get(&text) {
            return id;
        }
        let id = self.entity(text.clone());
        self.zeilen.insert(text, id);
        id
    }

    // Wand

    /// Bezeichnungen der Quelle in der Reihenfolge der PLAN-Schichten. Eine
    /// Schicht mit anderem Schlüssel und dann auch der Aufbau verlieren sie.
    pub(super) fn fremde_schichten(&self, key: &str, codes: &[&str]) -> Option<(String, Vec<Option<Lagenstoff>>)> {
        let (h, _) = self.fach.teile.get(key)?;
        let mut lagen = h.teil.stoffe.clone();
        let von_innen = lagen.len() == 4 && lagen[0].code == "INTERIOR_PLASTER";
        if von_innen {
            lagen.reverse();
        }
        let putz = |c: &str| c == "EXTERIOR_RENDER" || c == "INTERIOR_PLASTER";
        let gleich = |l: &Lagenstoff, c: &str| l.code == c || (codes.len() == 3 && putz(&l.code) && putz(c));
        if lagen.len() != codes.len() || lagen.iter().any(|l| l.code.is_empty()) {
            return None;
        }
        let lagen: Vec<_> = lagen.into_iter().zip(codes).map(|(l, c)| gleich(&l, c).then_some(l)).collect();
        let aufbau = if lagen.iter().all(Option::is_some) { h.teil.aufbau.clone() } else { String::new() };
        Some((aufbau, lagen))
    }
    pub(super) fn fremde_schicht(&mut self, l: &Lagenstoff, dicke: f64) -> Id {
        let stoff = self.baustoffname(&l.name, &l.beschreibung, &l.kategorie);
        let feld = |v: &str| if v.is_empty() { "$".into() } else { label(v) };
        self.entity(format!(
            "IFCMATERIALLAYER(#{stoff},{},$,{},$,{},$)",
            real(dicke),
            feld(&l.schicht),
            feld(&l.schichtkategorie)
        ))
    }

    // Tragwerk und Technik

    /// Platzierung mit freier Achse, relativ zu `parent`.
    fn platz(&mut self, parent: Id, l: &Lage) -> Id {
        let o = self.entity(format!("IFCCARTESIANPOINT(({},{},{}))", real(l.o[0]), real(l.o[1]), real(l.o[2])));
        let [z, x] = [l.z, l.x].map(|v| self.entity(format!("IFCDIRECTION(({},{},{}))", real(v[0]), real(v[1]), real(v[2]))));
        let a = self.entity(format!("IFCAXIS2PLACEMENT3D(#{o},#{z},#{x})"));
        self.entity(format!("IFCLOCALPLACEMENT(#{parent},#{a})"))
    }
    /// Übernommener Stab als gezogenes Profil. `l` liegt relativ zum Geschoss.
    pub(super) fn fremder_stab(&mut self, key: &str, q: &Querschnitt, l: &Lage, laenge: f64, parent: Id, color: u32) -> Option<(Id, Id)> {
        let (h, j) = self.fremd(key)?;
        let alt = h.teil.form.as_ref().filter(|_| j.querschnitt);
        let name = alt.map(|f| f.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| q.text());
        let name = label(&name);
        let profil = match q {
            Querschnitt::Rechteck { breite, tiefe } => {
                format!("IFCRECTANGLEPROFILEDEF(.AREA.,{name},$,{},{})", real(*breite), real(*tiefe))
            }
            Querschnitt::Rund { durchmesser } => format!("IFCCIRCLEPROFILEDEF(.AREA.,{name},$,{})", real(durchmesser / 2.)),
            Querschnitt::Profil { .. } => {
                let [h, b, s, f] = q.profil()?;
                let radius = match alt.map(|f| &f.profil) {
                    Some(Profil::DoppelT { radius: Some(r), .. }) => real(*r),
                    _ => "$".into(),
                };
                format!("IFCISHAPEPROFILEDEF(.AREA.,{name},$,{},{},{},{},{radius},$,$)", real(b), real(h), real(s), real(f))
            }
        };
        let profil = self.entity(profil);
        let pos = self.axis(0., 0., 0., None);
        let solid = self.extrude(profil, pos, laenge, color);
        let shape = self.body(&[solid]);
        Some((self.platz(parent, l), shape))
    }
    /// Rundes Profil einer übernommenen Leitung, sonst `None`.
    pub(super) fn rundes_profil(&mut self, v: &Product) -> Option<Id> {
        let (h, j) = self.fremd(&v.key)?;
        let f = h.teil.form.as_ref()?;
        let [b, t] = v.size;
        let name = if f.name.is_empty() || !j.querschnitt { "$".into() } else { label(&f.name) };
        let text = match f.profil {
            Profil::Rohr { wand, .. } if j.querschnitt => {
                format!("IFCCIRCLEHOLLOWPROFILEDEF(.AREA.,{name},$,{},{})", real(b / 2.), real(wand))
            }
            Profil::Rohr { .. } | Profil::Kreis { .. } if (b - t).abs() < 1e-9 => {
                format!("IFCCIRCLEPROFILEDEF(.AREA.,{name},$,{})", real(b / 2.))
            }
            _ => return None,
        };
        Some(self.entity(text))
    }
    /// Klasse der Quelle, etwa für einen Heizkörper, den PLAN allgemeiner führt.
    pub(super) fn fremde_klasse(&self, v: &Product) -> Option<String> {
        let (h, _) = self.fach.teile.get(&v.key)?;
        let felder = attribute_names_for_schema(self.schema.kennung(), &h.teil.klasse)?;
        // Kopf mit acht Attributen und `PredefinedType`, wie ihn das Netz schreibt.
        (felder.len() == 9).then(|| h.teil.klasse[3..].to_owned())
    }
    /// Gerät mit der Gestalt der Quelle an der heutigen Stelle.
    pub(super) fn fremdes_geraet(&mut self, v: &Product, parent: Id) -> Option<(Id, Id)> {
        let (h, _) = self.fremd(&v.key)?;
        let shape = self.fremder_koerper(&h.teil)?;
        let l = Lage { o: v.p, ..h.teil.lage };
        Some((self.platz(parent, &l), shape))
    }
    fn fremder_koerper(&mut self, t: &Rohteil) -> Option<Id> {
        let rep = self.einsetzen(t.koerper.as_ref()?)?;
        let rep = if (t.masstab - 1.).abs() < 1e-12 {
            rep
        } else {
            // Der Körper bleibt in seiner Einheit, der Maßstab führt nach Metern.
            let o = self.axis(0., 0., 0., None);
            let map = self.entity(format!("IFCREPRESENTATIONMAP(#{o},#{rep})"));
            let p = self.entity("IFCCARTESIANPOINT((0.,0.,0.))".into());
            let op = self.entity(format!("IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#{p},{},$)", real(t.masstab)));
            let item = self.entity(format!("IFCMAPPEDITEM(#{map},#{op})"));
            self.entity(format!("IFCSHAPEREPRESENTATION(#{},'Body','MappedRepresentation',(#{item}))", self.body))
        };
        Some(self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))")))
    }

    // Offene Bauteile, Anlagen und Typen

    pub(super) fn offene_bauteile(&mut self, level: Location, z: f64, i: usize, contained: &mut Vec<Id>) {
        for o in self.fach.offen.remove(&i).unwrap_or_default() {
            let t = &o.teil;
            let Some(shape) = self.fremder_koerper(t) else {
                self.fehlt.push(t.titel());
                continue;
            };
            let mut l = t.lage;
            l.o[2] -= z;
            let at = self.platz(level.place, &l);
            let schema = self.schema.kennung();
            let bekannt = attribute_names_for_schema(schema, &t.klasse).filter(|f| f.len() >= 8);
            let feld = |v: &Option<String>| v.as_deref().map_or("$".into(), label);
            let (klasse, objekttyp, felder) = match bekannt {
                Some(f) => (t.klasse.as_str(), feld(&t.objekttyp), f),
                // Das Zielschema kennt die Klasse nicht, ihr Name bleibt lesbar.
                None => {
                    let k = "IFCBUILDINGELEMENTPROXY";
                    (k, label(&t.klasse), attribute_names_for_schema(schema, k).unwrap_or_default())
                }
            };
            let rest = felder.iter().skip(8).map(|name| {
                if bekannt.is_none() {
                    "$".into()
                } else if name.eq_ignore_ascii_case("PredefinedType") {
                    t.predefined.as_ref().map_or("$".into(), |p| format!(".{p}."))
                } else {
                    t.weitere.iter().find(|(n, _)| n == name).map_or("$".into(), |(_, w)| ascii(w))
                }
            });
            let mut args = vec![
                format!("'{}'", t.guid),
                "$".into(),
                feld(&t.name),
                feld(&t.beschreibung),
                objekttyp,
                format!("#{at}"),
                format!("#{shape}"),
                feld(&t.tag),
            ];
            args.extend(rest);
            self.duplicate |= !self.guids.insert(t.guid.clone());
            let obj = self.entity(format!("{klasse}({})", args.join(",")));
            contained.push(obj);
            self.anhaengen(&format!("extern/{}", t.guid), obj, t, Gilt { mengen: true, typ: bekannt.is_some(), baustoff: Baustoff::Original });
            for a in &t.anlagen {
                let strang = self.fach.anlagen.iter().find(|(_, x)| x.guid == a.guid).map(|(n, _)| n.clone());
                match strang {
                    Some(name) => self.systems.entry(name).or_default().push(obj),
                    None => self.fach.weitere.entry(a.guid.clone()).or_insert_with(|| (a.clone(), vec![])).1.push(obj),
                }
            }
        }
    }
    /// Anlage mit den Angaben der Quelle, sonst `None`.
    pub(super) fn fremde_anlage(&mut self, strang: &str) -> Option<Id> {
        let a = self.fach.anlagen.get(strang)?.clone();
        Some(self.anlage(&a))
    }
    fn anlage(&mut self, a: &Anlage) -> Id {
        let feld = |v: &Option<String>| v.as_deref().map_or("$".into(), label);
        let mut args = vec![format!("'{}'", a.guid), "$".into(), label(&a.name), feld(&a.beschreibung), feld(&a.objekttyp)];
        if a.klasse != "IFCSYSTEM" {
            args.push(feld(&a.lang));
            args.push(a.predefined.as_ref().map_or("$".into(), |p| format!(".{p}.")));
        }
        self.duplicate |= !self.guids.insert(a.guid.clone());
        self.entity(format!("{}({})", a.klasse, args.join(",")))
    }
    /// Zum Schluss je Haus: übrige Anlagen und Bauteiltypen der Quelle.
    pub(super) fn fremde_gruppen(&mut self) {
        for (guid, (a, ids)) in std::mem::take(&mut self.fach.weitere) {
            let id = self.anlage(&a);
            self.root("RELASSIGNSTOGROUP", &format!("extern/{guid}"), "", &format!("({}),$,#{id}", refs(&ids)));
        }
        for (k, (typ, ids)) in std::mem::take(&mut self.fach.typen) {
            if let Some(id) = self.einsetzen(&typ.inhalt) {
                self.root("RELDEFINESBYTYPE", &format!("extern/{k}"), "", &format!("({}),#{id}", refs(&ids)));
            }
        }
    }
}
