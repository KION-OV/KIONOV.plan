//! Ergänzende Projektdaten. Fehlende Zuordnungen sind etwas anderes als
//! gespeicherte Standardwerte. Der Test auf alle Buchfelder ist absichtlich
//! vollständig, damit eine neue Funktion nicht aus der Rücknahme fällt.
use super::Book;
mod felder;
use crate::detail::{Note, Spec};
use crate::gebaeude::House;
use std::collections::BTreeMap;

macro_rules! fields {
    ($($tag:ident($key:ident:$ty:ty) => $title:literal,)*)=>{
        #[derive(Clone)]
        enum Section { $($tag(Box<[$ty;2]>),)* }
        impl Section {
            fn changes(a:&Book,b:&Book)->Vec<Self>{
                let Book { $($key:_,)* house:_, identity:_, sketches:_, solids:_, cuts:_, feet:_, walls:_, windows:_, profiles:_, history:_, releases:_, agent:_, tragwerksstand:_, rechenarchiv:_ } =a;
                let mut out=vec![];
                $(if a.$key!=b.$key{out.push(Self::$tag(Box::new([a.$key.clone(),b.$key.clone()])))})*
                out
            }
            fn matches(&self,b:&Book,i:usize)->bool{
                match self {$(Self::$tag(v)=>v[i]==b.$key,)*}
            }
            fn set(&self,b:&mut Book,i:usize){
                match self {$(Self::$tag(v)=>b.$key=v[i].clone(),)*}
            }
            fn label(&self)->&'static str{
                match self {$(Self::$tag(_)=>$title,)*}
            }
            fn feld(&self)->&'static str{
                match self {$(Self::$tag(_)=>stringify!($key),)*}
            }
        }
    }
}
fields! {
    Bauphysik(bauphysik : Option<Box<crate::analyse::bauphysik::Stand>>) => "Bauphysik",
    Thresholds(thresholds : BTreeMap<u32,crate::platte::boden::schwelle::Record>) => "Türübergänge",
    Decken(decken : crate::platte::decke::Decken) => "Mehrschichtige Decken",
    Ausbau(ausbau : crate::ausbau::Innenausbau) => "Innenausbau", // BIM-17
    Fassaden(fassaden : crate::fassade::Fassaden) => "Fassaden", // BIM-15
    Glaswaende(glaswaende : crate::glaswand::Glaswaende) => "Glastrennwände", // BIM-39
    Texte(texte : crate::text::Texte) => "Texte",
    Tragwerk(tragwerk : crate::stuetze::Tragwerk) => "Stützen und Träger",
    Oeffnungen(oeffnungen : crate::oeffnung::Oeffnungen) => "Öffnung und Verschattung",
    Teilebenen(teilebenen : crate::teilgeschoss::Teilebenen) => "Teilgeschosse und Lufträume",
    Detailauftraege(detailauftraege : crate::detailauftrag::Register) => "Detailaufträge", // DET-01
    Freiraeume(freiraeume : crate::anschlusskante::Freiraeume) => "Freiräume am Fenster", // DET-02
    Anschlussdetails(anschlussdetails : crate::anschlussdetail::Anschlussdetails) => "Anschlussdetails", // DET-03
    Bestand(bestand : crate::bestand::Bestand) => "Bestand und Schäden", // BIM-18
    Kandidaten(kandidaten : crate::laserscan::kandidaten::Kandidaten) => "Scankandidaten", // AUF-15
    Blender(blender : crate::blender::Austausch) => "Blender-Varianten", // CAD-12
    Regelwerk(regelwerk : crate::regelwerk::Regelwerk) => "Regelprofile", // EUR-03
    Lueftung(lueftung : crate::lueftung::Lueftung) => "Luftmengen", // LUE-03
    Trinkwasser(trinkwasser : crate::trinkwasser::Kennwerte) => "Trinkwasser", // SAN-01
    Abwasser(abwasser : crate::abwasser::Abwasser) => "Schmutzwasser", // SAN-04
    Strangschema(strangschema : crate::strangschema::Strangschema) => "Strangschema", // SAN-06
    Regenwasser(regenwasser : crate::regenwasser::Entwaesserung) => "Dachentwässerung", // REG-01
    Solar(solar : crate::solar::Solaranlage) => "Solaranlage", // BIM-22
    Dacheinbauten(dacheinbauten : crate::dacheinbau::Dacheinbauten) => "Dacheinbauten", // BIM-24
    Vorbauten(vorbauten : crate::vorbau::Vorbauten) => "Vordächer und Wintergärten", // BIM-38
    Dachsicherheit(dachsicherheit : crate::dachsicherheit::Dachsicherheit) => "Dachsicherheit", // BIM-26
    Flachdach(flachdach : crate::flachdach::Flachdaecher) => "Flachdachgefälle", // BIM-25
    Erschliessung(erschliessung : crate::erschliessung::Erschliessung) => "Rampen, Schächte und Aufzüge", // BIM-16
    Abfangungen(abfangungen : crate::tragwerksumbau::Abfangungen) => "Abfangungen", // STR-09
    Stabmodell(stabmodell : crate::stabmodell::Angaben) => "Stabmodell", // STR-02
    Achsen(achsen : crate::achsen::Achsraster) => "Achsraster", // BIM-33
    Raumtypen(raumtypen : crate::raumtypen::Raumtypen) => "Raum- und Geschosstypen", // BIM-35
    Hallenbau(hallenbau : crate::halle::Hallenbau) => "Hallen und Tiefgaragen", // BIM-42
    Balkone(balkone : crate::balkon::Balkone) => "Balkone, Loggien und Terrassen", // BIM-32
    Aussenleitungen(aussenleitungen : crate::aussenleitungen::Aussenleitungen) => "Leitungen im Außenbereich", // LAND-10
    Kollisionen(kollisionen : crate::kollision::Pruefangaben) => "Kollisionsprüfung", // KOD-05
    Durchbruchsanfragen(durchbruchsanfragen : crate::durchbruch::Anfragen) => "Durchbruchsanfragen", // KOD-06
    Uebergaben(uebergaben : crate::uebergabe::Uebergaben) => "Übergabepakete", // PLN-12, KOD-07
    Durchbrueche(durchbrueche : crate::durchbruch::Durchbrueche) => "Durchbrüche", // KOD-06
    Skizzen(skizzen : Vec<crate::entwurf::Vorlage>) => "Handskizzen",
    Papierplaene(papierplaene : crate::papierplan::Register) => "Papierpläne", // ENT-04
    Fachbauteile(fachbauteile : crate::ifc_fach::Fachbauteile) => "Bauteile aus IFC", // IFC-10
    Keller(keller : crate::keller::Keller) => "Kellerabdichtung", // BIM-37
    Schornstein(schornsteine : crate::schornstein::Schornsteine) => "Schornsteine und Feuerstätten", // BIM-37
    Fussbodenheizung(fussbodenheizung : Box<crate::fussbodenheizung::Fussbodenheizungen>) => "Fußbodenheizung", // HEI-03
    Heizung(heizung : crate::heizlast::Heizung) => "Heizlast", // HEI-01
    Brandschutz(brandschutz : crate::brandschutz::Brandschutz) => "Brandabschnitte", // BRA-01
    Einheiten(einheiten : crate::einheiten::Einheiten) => "Nutzungseinheiten", // BIM-34
    Zonen(zonen : crate::zonen::Zonen) => "Thermische Zonen", // ENE-01, KUE-01
    Waermebruecken(waermebruecken : crate::gebaeudehuelle::Waermebruecken) => "Wärmebrücken", // ENE-03
    Barrierefrei(barrierefrei : crate::barrierefrei::Bewegungsflaechen) => "Bewegungsflächen", // BAA-01
    Hausgruppe(hausgruppe : crate::hausgruppe::Hausgruppe) => "Häuser", // BIM-40
    Tragannahmen(tragannahmen : Option<crate::tragwerkslauf::Annahmen>) => "Tragwerksannahmen", // STR-03/06
    Tragangaben(tragangaben : crate::tragangaben::Tragangaben) => "Tragangaben", // STR-01
    Coordinates(coordinates : Option<crate::vermessung::System>) => "Vermessung",
    Cameras(cameras : crate::kamera::Catalog) => "Kameraprofile",
    Scans(scans : crate::laserscan::Register) => "Scanstandorte",
    Stock(stock : crate::laserscan::modell::Archive) => "Bestandsnachweise",
    Images(images : crate::bildserie::History) => "Bildfolgen",
    Bridges(bridges : crate::uebergaenge::Atlas) => "Übergänge",
    Survey(survey : crate::aufmass::Survey) => "Feldbuch",
    Sources(sources : crate::aufmass::belege::Ledger) => "Bauteilquellen",
    Results(results : crate::folgen::Archive) => "Berechnungsstände",
    Inspections(inspections : crate::aufmass::kontrollstand::Register) => "Maßkontrollen",
    Media(media : crate::aufnahme::Library) => "Aufnahmen",
    Structure(structure : crate::gliederung::Structure) => "Projektstruktur",
    Physics(physics : Option<crate::library::components::Bindings>) => "Bauteilbibliothek",
    Types(types : crate::typen::TypeBook) => "Bauteiltypen",
    Rooms(rooms : crate::raumdaten::RoomBook) => "Raumbuch",
    Constraints(constraints : crate::bindungen::Constraints) => "Maßbindungen",
    Field(field : crate::baustelle::Field) => "Baustelle",
    Rechenstand(rechenstaende : crate::rechnung::Ablage) => "Rechenstand",
    Analysis(analysis : crate::analyse::Settings) => "Analyse",
    Office(office : crate::buero::Office) => "Bürostandard",
    Costs(costs : crate::kosten::Costs) => "Kosten",
    Richtpreise(richtpreise : crate::richtpreise::Projektpreise) => "Richtpreise", // KOS-01
    Standortlasten(standortlasten : crate::mitrechnung::tragwerk::standort::Standortlasten) => "Schnee und Wind am Standort", // LIVE-06
    Site(site : crate::gelaende::Site) => "Gelände",
    Sheets(sheets : crate::planbuch::Sheets) => "Planblätter",
    Ausfuehrung(ausfuehrung : crate::ausfuehrung::Vorgaben) => "Ausführungspläne", // PLN-13
    Network(network : crate::netze::Network) => "Leitungsnetz",
    Elektro(elektro : crate::elektro::Elektro) => "Elektroverteilung", // ELT-04
    Volumes(volumes : crate::baukoerper::Volumes) => "Baukörper",
    Phases(phases : crate::phasen::Baseline) => "Bauphasen",
    Renovation(renovation : Option<Box<crate::phasen::Register>>) => "Umbaustände",
    References(references : crate::referenzen::References) => "Referenzmodelle",
    Tech(tech : crate::technik::Systems) => "Technik",
    Meta(meta : crate::ausgabe::Meta) => "Projektdaten",
    Section(section : Option<crate::querschnitt::Axis>) => "Schnitt",
    SectionLinks(section_links : BTreeMap<String, crate::querschnitt::Link>) => "Schnittbezüge",
    SectionLines(section_lines : BTreeMap<String, crate::querschnitt::Axis>) => "Schnittlinien",
}
#[derive(Clone)]
struct Entry<K, T> {
    pub key: K,
    pub data: [Option<T>; 2],
}
impl<K: Ord + Clone, T: PartialEq + Clone> Entry<K, T> {
    fn changes(a: &BTreeMap<K, T>, b: &BTreeMap<K, T>) -> Vec<Self> {
        if a == b {
            return vec![];
        }
        let mut out = Vec::new();
        for (k, v) in a {
            if Some(v) != b.get(k) {
                out.push(Self {
                    key: k.clone(),
                    data: [Some(v.clone()), b.get(k).cloned()],
                })
            }
        }
        for (k, v) in b {
            if !a.contains_key(k) {
                out.push(Self {
                    key: k.clone(),
                    data: [None, Some(v.clone())],
                })
            }
        }
        out
    }
    fn matches(rows: &[Self], current: &BTreeMap<K, T>, i: usize) -> bool {
        rows.iter()
            .all(|v| current.get(&v.key) == v.data[i].as_ref())
    }
    fn set(rows: &[Self], current: &mut BTreeMap<K, T>, i: usize) {
        for row in rows {
            if let Some(value) = row.data[i].as_ref() {
                current.insert(row.key.clone(), value.clone());
            } else {
                current.remove(&row.key);
            }
        }
    }
}
#[derive(Clone)]
struct Tail<T> {
    start: usize,
    rest: [Vec<T>; 2],
}
impl<T: PartialEq + Clone> Tail<T> {
    fn new(a: &[T], b: &[T]) -> Self {
        let start = a.iter().zip(b).take_while(|(v, w)| v == w).count();
        Self {
            start,
            rest: [a[start..].to_vec(), b[start..].to_vec()],
        }
    }
    fn changed(&self) -> bool {
        self.rest.iter().any(|rows| !rows.is_empty())
    }
    fn matches(&self, rows: &[T], i: usize) -> bool {
        !self.changed() || rows.get(self.start..) == Some(self.rest[i].as_slice())
    }
    fn set(&self, rows: &mut Vec<T>, i: usize) {
        if self.changed() {
            rows.truncate(self.start);
            rows.extend_from_slice(&self.rest[i])
        }
    }
}
fn shell(b: &Book) -> Option<House> {
    let mut h = b.house.clone()?;
    h.active = 0;
    for floor in &mut h.levels {
        floor.plan = Default::default()
    }
    Some(h)
}
#[derive(Clone)]
pub(super) struct Meta {
    storeys: Option<Box<[Option<House>; 2]>>,
    fields: Vec<Section>,
    /// STR-13: Nur der Stand. Freigaben sind ein Protokoll und bleiben stehen.
    tragwerk: Option<Box<[Option<crate::tragwerksstand::Fassung>; 2]>>,
    /// STR-13, STR-17: Übernommene Eingaben ohne Beleg.
    annahmen: Option<Box<[crate::agent::tragwerk::Tragwerksvorschlaege; 2]>>,
    feet: Vec<Entry<u32, crate::platte::boden::Foot>>,
    walls: Vec<Entry<u32, Spec>>,
    windows: Vec<Entry<u32, Spec>>,
    keys: Vec<Entry<String, String>>,
    sketches: Vec<Entry<String, crate::profil::Drawing>>,
    solids: Vec<Entry<String, crate::profilbau::Body>>,
    cuts: Vec<Entry<String, crate::profilbau::schnitt::Link>>,
    notes: Tail<Note>,
    profiles: Tail<crate::serie::Profile>,
    releases: Tail<crate::ausgabe::Change>,
}
impl Meta {
    pub fn new(a: &Book, b: &Book) -> Self {
        // Das unveränderte Buch bei einer isolierten Öffnungsänderung
        // muss weder kopiert noch über alle Zuordnungen verglichen werden.
        if std::ptr::eq(a, b) {
            return Self {
                storeys: None,
                fields: vec![],
                tragwerk: None,
                annahmen: None,
                feet: vec![],
                walls: vec![],
                windows: vec![],
                keys: vec![],
                sketches: vec![],
                solids: vec![],
                cuts: vec![],
                notes: Tail::new(&[], &[]),
                profiles: Tail::new(&[], &[]),
                releases: Tail::new(&[], &[]),
            };
        }
        let pair = [shell(a), shell(b)];
        Self {
            storeys: (pair[0] != pair[1]).then(|| Box::new(pair)),
            fields: Section::changes(a, b),
            tragwerk: {
                let (a, b) = (&a.tragwerksstand.stand, &b.tragwerksstand.stand);
                (a != b).then(|| Box::new([a.clone(), b.clone()]))
            },
            annahmen: {
                let (a, b) = (&a.tragwerksstand.annahmen, &b.tragwerksstand.annahmen);
                (a != b).then(|| Box::new([a.clone(), b.clone()]))
            },
            feet: Entry::changes(&a.feet, &b.feet),
            walls: Entry::changes(&a.walls, &b.walls),
            windows: Entry::changes(&a.windows, &b.windows),
            keys: Entry::changes(a.identity.slots(), b.identity.slots()),
            sketches: Entry::changes(&a.sketches.0, &b.sketches.0),
            solids: Entry::changes(&a.solids.0, &b.solids.0),
            cuts: Entry::changes(&a.cuts.0, &b.cuts.0),
            notes: Tail::new(&a.history, &b.history),
            profiles: Tail::new(&a.profiles, &b.profiles),
            releases: Tail::new(&a.releases, &b.releases),
        }
    }
    /// DET-01: Bei einer isolierten Öffnungsänderung bleibt das Buch
    /// unkopiert. Nur das Register der Detailaufträge kommt hinzu.
    pub(super) fn detailauftraege(
        &mut self,
        alt: crate::detailauftrag::Register,
        neu: crate::detailauftrag::Register,
    ) {
        if alt != neu {
            self.fields.push(Section::Detailauftraege(Box::new([alt, neu])))
        }
    }
    pub fn matches(&self, b: &Book, i: usize) -> bool {
        self.storeys.as_ref().is_none_or(|v| shell(b) == v[i])
            && self.fields.iter().all(|s| s.matches(b, i))
            && self.tragwerk.as_ref().is_none_or(|v| v[i] == b.tragwerksstand.stand)
            && self.annahmen.as_ref().is_none_or(|v| v[i] == b.tragwerksstand.annahmen)
            && Entry::matches(&self.feet, &b.feet, i)
            && Entry::matches(&self.walls, &b.walls, i)
            && Entry::matches(&self.windows, &b.windows, i)
            && Entry::matches(&self.keys, b.identity.slots(), i)
            && Entry::matches(&self.sketches, &b.sketches.0, i)
            && Entry::matches(&self.solids, &b.solids.0, i)
            && Entry::matches(&self.cuts, &b.cuts.0, i)
            && self.notes.matches(&b.history, i)
            && self.profiles.matches(&b.profiles, i)
            && self.releases.matches(&b.releases, i)
    }
    pub fn set(&self, d: &mut super::Doc, b: &mut Book, i: usize) {
        if let Some(pair) = &self.storeys {
            if let Some(h) = &mut b.house {
                h.switch(d, 0)
            }
            let mut next = pair[i].clone();
            if let (Some(a), Some(z)) = (&mut b.house, &mut next) {
                for (old, new) in a.levels.iter_mut().zip(&mut z.levels).skip(1) {
                    std::mem::swap(&mut old.plan, &mut new.plan)
                }
            }
            b.house = next;
        }
        for field in &self.fields {
            field.set(b, i)
        }
        if let Some(v) = &self.tragwerk {
            b.tragwerksstand.stand = v[i].clone()
        }
        if let Some(v) = &self.annahmen {
            b.tragwerksstand.annahmen = v[i].clone()
        }
        Entry::set(&self.feet, &mut b.feet, i);
        Entry::set(&self.walls, &mut b.walls, i);
        Entry::set(&self.sketches, &mut b.sketches.0, i);
        Entry::set(&self.solids, &mut b.solids.0, i);
        Entry::set(&self.cuts, &mut b.cuts.0, i);
        Entry::set(&self.windows, &mut b.windows, i);
        if !self.keys.is_empty() {
            Entry::set(&self.keys, b.identity.journal_slots(), i)
        }
        self.notes.set(&mut b.history, i);
        self.profiles.set(&mut b.profiles, i);
        self.releases.set(&mut b.releases, i)
    }
    /// KOD-02: Namen der geänderten Felder in `Book`.
    pub fn felder(&self) -> Vec<&'static str> {
        let mut out = self.fields.iter().map(|f| f.feld()).collect::<Vec<_>>();
        for (yes, name) in [
            (self.storeys.is_some(), "house"),
            (self.tragwerk.is_some() || self.annahmen.is_some(), "tragwerksstand"), // STR-13
            (!self.feet.is_empty(), "feet"),
            (!self.walls.is_empty(), "walls"),
            (!self.windows.is_empty(), "windows"),
            (!self.sketches.is_empty(), "sketches"),
            (!self.solids.is_empty(), "solids"),
            (!self.cuts.is_empty(), "cuts"),
            (self.notes.changed(), "history"),
            (self.profiles.changed(), "profiles"),
            (self.releases.changed(), "releases"),
        ] {
            if yes {
                out.push(name)
            }
        }
        out
    }
    pub fn labels(&self) -> Vec<&'static str> {
        let mut out = self.fields.iter().map(|f| f.label()).collect::<Vec<_>>();
        for (yes, name) in [
            (self.storeys.is_some(), "Geschosse und Platten"),
            (self.tragwerk.is_some(), "Tragwerksstand"), // STR-13
            (!self.feet.is_empty(), "Wandfüße"),
            (!self.walls.is_empty(), "Wandaufbauten"),
            (!self.windows.is_empty(), "Fensteranschlüsse"),
            (!self.keys.is_empty(), "Kennungen"),
            (!self.sketches.is_empty(), "Freie Profile"),
            (!self.solids.is_empty(), "Profilkörper"),
            (!self.cuts.is_empty(), "Verschneidungen"),
            (self.notes.changed(), "Detailverlauf"),
            (self.profiles.changed(), "Serien"),
            (self.releases.changed(), "Planstände"),
        ] {
            if yes {
                out.push(name)
            }
        }
        out
    }
}
