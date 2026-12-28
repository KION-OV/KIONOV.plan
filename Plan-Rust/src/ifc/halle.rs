//! BIM-42 · Hallenwände als IfcWall und das Hallendach als IfcRoof mit ihren
//! Platten, dazu Stellplätze und Fahrgassen als IfcSpace. Stützen und Binder
//! schreibt der Tragwerksteil.
use super::*;
use crate::erschliessung::Koerper;
use crate::halle::{lichte_hoehe, Aufbau, Bauflaeche, Garage, Halle};

const PANEEL: u32 = 0xd9dee1;
const BLECH: u32 = 0xb7c1c7;
const BETON: u32 = 0xb2b2ac;

impl File {
    pub(super) fn hallenbau(&mut self, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        for h in book.hallenbau.hallen.values().filter(|h| h.angabe.ebene == i) {
            let Ok(flaechen) = h.flaechen() else { continue };
            for f in flaechen.iter() {
                contained.push(self.hallenflaeche(level, h, f));
            }
        }
        for g in book.hallenbau.garagen.values().filter(|g| g.angabe.ebene == i) {
            self.garage(level, book, g);
        }
    }

    /// Eine Wandseite oder das Dach, zerlegt in seine Platten.
    fn hallenflaeche(&mut self, level: Location, h: &Halle, f: &Bauflaeche) -> Id {
        let a = &f.huelle.aufbau;
        let at = self.place(level.place, 0., 0., 0., None);
        let halle = h.bauteil().kennung();
        let tag = format!("{halle}-{}", f.art.kurz());
        let key = format!("hall/{tag}");
        let (kind, art) = if f.dach() { ("ROOF", "FLAT_ROOF") } else { ("WALL", "ELEMENTEDWALL") };
        let name = format!("{} {halle}", f.art.name());
        let ganz = self.root(kind, &key, &name, &format!("$,#{at},$,{},.{art}.", label(&tag)));
        self.properties(ganz, &key, &tag, &[
            ("Thickness", length(a.dicke())),
            ("NetArea", area(f.flaeche())),
            ("Pieces", format!("IFCINTEGER({})", f.stuecke.len())),
            ("JointLength", length(f.laengsfugen + f.stoesse)),
        ]);
        let farbe = match a {
            Aufbau::Sandwich { .. } => PANEEL,
            Aufbau::Trapezblech { .. } => BLECH,
            _ => BETON,
        };
        let (kind, art) = match a {
            Aufbau::Wandtafel { .. } => ("WALL", "SOLIDWALL"),
            Aufbau::Hohldiele { .. } => ("SLAB", "ROOF"),
            _ => ("PLATE", "SHEET"),
        };
        let mut teile = Vec::new();
        for s in &f.stuecke {
            let koerper: Vec<Koerper> = s
                .teile
                .iter()
                .map(|r| {
                    let (ecken, u, o) = f.quader(r);
                    Koerper { ecken, unten: [u; 4], oben: [o; 4] }
                })
                .collect();
            let shape = self.koerper(&koerper, 0., farbe);
            let at = self.place(at, 0., 0., 0., None);
            let tag = format!("{halle}-{}", f.kennung(s));
            let key = format!("hall/{tag}");
            let name = format!("{} · {}", a.name(), s.form.name());
            let obj = self.root(kind, &key, &name, &format!("$,#{at},#{shape},{},.{art}.", label(&tag)));
            self.properties(obj, &key, &tag, &[
                ("Length", length(s.laenge)),
                ("Width", length(s.breite)),
                ("Thickness", length(a.dicke())),
                ("NetArea", area(s.flaeche)),
            ]);
            teile.push(obj);
        }
        self.group(&key, ganz, &teile);
        ganz
    }

    /// Stellplätze und Fahrgassen sind Flächen des Geschosses, keine Räume mit
    /// eigenen Wänden.
    fn garage(&mut self, level: Location, book: &Book, g: &Garage) {
        let a = &g.angabe;
        let hoch = lichte_hoehe(book, a).licht.max(0.1);
        let kennung = g.bauteil().kennung();
        let mut flaechen = Vec::new();
        let plaetze = a.plaetze().into_iter().map(|p| (format!("P{}", p.nummer), format!("Stellplatz {}", p.nummer), p.feld, true));
        let gassen = a.gassen.iter().enumerate().map(|(i, g)| (format!("F{}", i + 1), format!("Fahrgasse {}", i + 1), g.feld(), false));
        for (kurz, name, feld, platz) in plaetze.chain(gassen) {
            let tag = format!("{kennung}-{kurz}");
            let key = format!("parking/{tag}");
            let profil = self.profile(&feld.kontur(), &[]);
            let shape = self.prism(profil, hoch, SPACE);
            let at = self.place(level.place, 0., 0., 0., None);
            let tail = if platz {
                format!("$,#{at},#{shape},{},.ELEMENT.,.PARKING.,$", label(&tag))
            } else {
                format!("{},#{at},#{shape},{},.ELEMENT.,.USERDEFINED.,$", label("Fahrgasse"), label(&tag))
            };
            let obj = self.root("SPACE", &key, &name, &tail);
            self.properties(obj, &key, &tag, &[
                ("Width", length(feld.breite)),
                ("Length", length(feld.laenge)),
                ("NetFloorArea", area(feld.flaeche())),
                ("ClearHeight", length(hoch)),
            ]);
            flaechen.push(obj);
        }
        self.group(&format!("parking/{kennung}"), level.obj, &flaechen);
    }
}
