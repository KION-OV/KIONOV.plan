//! BIM-16 · Rampen als IfcRamp mit Läufen, Podesten und Geländer,
//! Schachtwände je Geschoss, die Schachtgrube, die Kabine als
//! IfcTransportElement und die
//! geführten Öffnungen der Geschossplatten als IfcOpeningElement.
use super::*;
use crate::erschliessung::grube::{auf_ebene, Grube};
use crate::erschliessung::{dreiecke, gelaender, Gelaender, Koerper, Rampe, Schacht, Verlauf};
use crate::stuetze::Hoehen;

const STAHL: u32 = 0x606874;
const KABINE: u32 = 0xdce9ec;
const WAND: u32 = 0xb2b2ac;
/// So weit reicht der Öffnungskörper über beide Deckenseiten hinaus.
const UEBER: f64 = 0.01;

/// Bauart nach Richtung und Zahl der Läufe. Was IFC nicht kennt, bleibt offen.
fn bauart(v: &Verlauf) -> &'static str {
    let laeufe: Vec<Pt> = v.stuecke.iter().filter(|s| s.lauf).map(|s| (s.b - s.a) * s.laenge().recip()).collect();
    match laeufe.as_slice() {
        [_] => "STRAIGHT_RUN_RAMP",
        [a, b] => match a.x * b.x + a.y * b.y {
            c if c > 0.5 => "TWO_STRAIGHT_RUN_RAMP",
            c if c < -0.5 => "HALF_TURN_RAMP",
            _ => "QUARTER_TURN_RAMP",
        },
        _ => "NOTDEFINED",
    }
}

impl File {
    pub(super) fn koerper(&mut self, teile: &[Koerper], dz: f64, rgb: u32) -> Id {
        let mut faces = Vec::new();
        for k in teile {
            dreiecke(k, dz, |points| faces.push(crate::baukoerper::Face { points, color: [0; 3] }));
        }
        self.triangulated(&faces, rgb)
    }

    pub(super) fn erschliessung(&mut self, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        let h = Hoehen::aus(book);
        for r in book.erschliessung.rampen.values().filter(|r| r.angabe.von == i) {
            contained.extend(self.rampe(level, r, &h));
        }
        for s in book.erschliessung.schaechte.values() {
            self.schacht(level, book, s, i, &h, contained);
        }
    }

    fn rampe(&mut self, level: Location, r: &Rampe, h: &Hoehen) -> Option<Id> {
        let a = &r.angabe;
        let v = a.verlauf(h).ok()?;
        let at = self.place(level.place, 0., 0., 0., None);
        let (key, tag) = (format!("ramp/{}", r.id), r.bauteil().kennung());
        let rampe = self.root(
            "RAMP",
            &key,
            &format!("Rampe {}", r.titel()),
            &format!("$,#{at},$,{},.{}.", label(&tag), bauart(&v)),
        );
        self.properties(rampe, &key, &tag, &[
            ("Width", length(a.breite)),
            ("Rise", length(v.hoehe)),
            ("RunLength", length(v.lauflaenge)),
            ("Slope", measure("RATIO", v.steigung)),
            ("Landings", format!("IFCINTEGER({})", v.podeste)),
        ]);
        let mut teile = Vec::new();
        for (n, s) in v.stuecke.iter().enumerate() {
            let koerper = s.koerper(a.dicke);
            if koerper.is_empty() {
                continue;
            }
            let shape = self.koerper(&koerper, 0., WAND);
            let at = self.place(at, 0., 0., 0., None);
            let (kind, name, art) = if s.lauf {
                ("RAMPFLIGHT", "Rampenlauf", "STRAIGHT")
            } else {
                ("SLAB", "Rampenpodest", "LANDING")
            };
            let key = format!("ramp/{}/{}", r.id, n + 1);
            let tag = format!("{tag}-{}", n + 1);
            let obj = self.root(kind, &key, name, &format!("$,#{at},#{shape},{},.{art}.", label(&tag)));
            let menge: f64 = koerper.iter().map(Koerper::volumen).sum();
            self.properties(obj, &key, &tag, &[
                ("Length", length(s.laenge())),
                ("Width", length(a.breite)),
                ("NetVolume", volume(menge)),
            ]);
            teile.push(obj);
        }
        let stangen = gelaender(a, &v);
        if let Some(hoch) = a.gelaender.hoehe().filter(|_| !stangen.is_empty()) {
            let shape = self.koerper(&stangen, 0., STAHL);
            let at = self.place(at, 0., 0., 0., None);
            let (name, art) = match a.gelaender {
                Gelaender::Handlauf { .. } => ("Handlauf", "HANDRAIL"),
                _ => ("Geländer", "GUARDRAIL"),
            };
            let key = format!("ramp-rail/{}", r.id);
            let tag = format!("{tag}-G");
            let obj = self.root("RAILING", &key, name, &format!("$,#{at},#{shape},{},.{art}.", label(&tag)));
            self.properties(obj, &key, &tag, &[
                ("Height", length(hoch)),
                ("Length", length(v.seitenlaenge())),
            ]);
            teile.push(obj);
        }
        self.group(&key, rampe, &teile);
        Some(rampe)
    }

    fn schacht(&mut self, level: Location, book: &Book, s: &Schacht, i: usize, h: &Hoehen, contained: &mut Vec<Id>) {
        let (a, tag) = (&s.angabe, s.bauteil().kennung());
        let waende = a.waende(i, h);
        if !waende.is_empty() {
            let shape = self.koerper(&waende, -h.z(i), WAND);
            let at = self.place(level.place, 0., 0., 0., None);
            // Die Kennung folgt dem Geschoss, nicht seiner Nummer.
            let key = format!("shaft/{}/{}", s.id, book.identity.part("storey", i));
            let obj = self.root(
                "WALL",
                &key,
                &format!("Schachtwände {}", s.titel()),
                &format!("$,#{at},#{shape},{},.SOLIDWALL.", label(&tag)),
            );
            self.properties(obj, &key, &tag, &[
                ("Thickness", length(a.wand)),
                ("ClearArea", area(platte::flaeche(&a.kontur))),
                ("NetVolume", volume(waende.iter().map(Koerper::volumen).sum())),
            ]);
            contained.push(obj);
        }
        if let Some(g) = a.grube(book, h).filter(|_| a.von == i) {
            self.grube(level, s, &g, -h.z(i), contained);
        }
        let (Some(x), Ok(Some(ecken))) = (a.aufzug.as_ref().filter(|_| a.von == i), a.kabine()) else { return };
        let kabine = Koerper { ecken, unten: [0.; 4], oben: [x.kabinenhoehe(); 4] };
        let shape = self.koerper(&[kabine], 0., KABINE);
        let at = self.place(level.place, 0., 0., 0., None);
        let key = format!("lift/{}", s.id);
        let obj = self.root(
            "TRANSPORTELEMENT",
            &key,
            &format!("Aufzug {}", s.titel()),
            &format!("$,#{at},#{shape},{},.ELEVATOR.", label(&tag)),
        );
        let halte: Vec<String> = x.halte.iter().map(|i| book.level_label(*i, 0, false)).collect();
        self.properties(obj, &key, &tag, &[
            ("CarWidth", length(x.kabine_breite)),
            ("CarDepth", length(x.kabine_tiefe)),
            ("DoorWidth", length(x.tuer_breite)),
            ("DoorHeight", length(x.tuer_hoehe)),
            ("Stops", format!("IFCTEXT({})", text(&halte.join(", ")))),
            ("PitDepth", length(x.grube)),
            ("Headroom", length(x.kopf)),
        ]);
        contained.push(obj);
    }

    /// Wände und Sohle der Schachtgrube. Was offen ist, fehlt in der Datei.
    fn grube(&mut self, level: Location, s: &Schacht, g: &Grube, dz: f64, contained: &mut Vec<Id>) {
        let tag = format!("{}-G", s.bauteil().kennung());
        for (teile, dicke, key, name, klasse, art) in [
            (&g.waende, g.wand, "pit-wall", "Grubenwände", "WALL", "SOLIDWALL"),
            (&g.sohle, g.dicke, "pit-slab", "Grubensohle", "SLAB", "BASESLAB"),
        ] {
            let Some(dicke) = dicke.filter(|_| !teile.is_empty()) else { continue };
            let shape = self.koerper(teile, dz, WAND);
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("{key}/{}", s.id);
            let titel = format!("{name} {}", s.titel());
            let obj = self.root(klasse, &key, &titel, &format!("$,#{at},#{shape},{},.{art}.", label(&tag)));
            self.properties(obj, &key, &tag, &[("Thickness", length(dicke)), ("NetVolume", volume(Grube::volumen(teile)))]);
            contained.push(obj);
        }
    }

    /// Geführte Öffnungen in Rohplatte oder Bodenaufbau von Geschoss `i`,
    /// dazu der Ausschnitt für eine Schachtgrube.
    pub(super) fn deckenoeffnungen(&mut self, book: &Book, i: usize, host: Location, dicke: f64, teil: &str) {
        let gefuehrt = book.teilebenen.bereiche.values().filter(|b| b.art.gefuehrt() && b.offen_auf(i));
        let mut liste: Vec<(String, String, String, Vec<Pt>)> = gefuehrt
            .map(|b| {
                let key = format!("{teil}-cut/{}/{}", b.id, book.identity.part("storey", i));
                (key, b.kennung(), b.oeffnung(), b.kontur.clone())
            })
            .collect();
        for (s, g) in auf_ebene(book, i) {
            let kennung = s.bauteil().kennung();
            let name = format!("Ausschnitt für Schachtgrube {kennung}");
            liste.push((format!("{teil}-pit/{}", s.id), format!("{kennung}-A"), name, g.kontur));
        }
        for (key, tag, name, kontur) in liste {
            let at = self.place(host.place, 0., 0., -UEBER, None);
            let profil = self.profile(&kontur, &[]);
            let shape = self.prism(profil, dicke + 2. * UEBER, 0);
            let cut =
                self.root("OPENINGELEMENT", &key, &name, &format!("$,#{at},#{shape},{},.OPENING.", label(&tag)));
            self.root("RELVOIDSELEMENT", &key, "", &format!("#{},#{cut}", host.obj));
            self.properties(cut, &key, &tag, &[("Area", area(platte::flaeche(&kontur)))]);
        }
        self.zugoeffnungen(book, i, host, dicke, teil);
    }
    /// BIM-37: Öffnungen der Schornsteine. Die Zahl der Geschosse steht für
    /// die Dachplatte.
    pub(super) fn zugoeffnungen(&mut self, book: &Book, i: usize, host: Location, dicke: f64, teil: &str) {
        for (id, kontur) in crate::schornstein::oeffnung::je_zug(book, i) {
            let at = self.place(host.place, 0., 0., -UEBER, None);
            let profil = self.profile(&kontur, &[]);
            let shape = self.prism(profil, dicke + 2. * UEBER, 0);
            let tag = crate::schornstein::zugkennung(id);
            // Dauerhaft auch nach einer neuen Geschossordnung.
            let ort = match &book.house {
                Some(h) if i < h.levels.len() => book.identity.part("storey", i),
                _ => "roof".into(),
            };
            let key = format!("{teil}-flue/{tag}/{ort}");
            let name = crate::schornstein::oeffnung::deckenname(id);
            let cut = self.root("OPENINGELEMENT", &key, &name, &format!("$,#{at},#{shape},{},.OPENING.", label(&tag)));
            self.root("RELVOIDSELEMENT", &key, "", &format!("#{},#{cut}", host.obj));
            self.properties(cut, &key, &tag, &[("Area", area(crate::platte::flaeche(&kontur)))]);
        }
    }
}

/// Fläche der geführten Öffnungen in der Platte von Geschoss `i`, ohne den
/// Teil in den Treppenöffnungen.
pub(super) fn offene_flaeche(book: &Book, i: usize, umriss: &[Pt], loecher: &[(Pt, Pt)]) -> f64 {
    use crate::teilgeschoss::schnittflaeche;
    let treppen = |k: &[Pt]| -> f64 {
        loecher.iter().map(|&(a, b)| schnittflaeche(k, &[a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)])).sum()
    };
    book.teilebenen
        .bereiche
        .values()
        .filter(|b| b.art.gefuehrt() && b.offen_auf(i))
        .map(|b| b.kontur.clone())
        .chain(crate::erschliessung::grube::loecher(book, i))
        .chain(crate::schornstein::oeffnungen(book, i)) // BIM-37
        .map(|k| schnittflaeche(&k, umriss) - treppen(&k))
        .sum()
}
