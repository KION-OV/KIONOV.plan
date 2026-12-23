//! Tragteile aus dem Gebäudemodell. Höhen sind absolut in Metern. Jedes
//! Bauteil bringt Grundfläche, Unter- und Oberkante und den Höhenbereich mit,
//! in dem es aufliegen kann.
use super::geometrie::{richtung, standflaeche, streifen, RAND};
use super::{wandschluessel, Angabe};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::platte::boden::Foot;
use crate::stuetze::{Hoehen, Traeger};

mod dach;
mod platten;

/// Tiefe der Zone hinter Traufe und Pultfirst, in der ein Auflager zählt.
/// Festlegung des Programms, kein Konstruktionsmaß.
pub(super) const DACHZONE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Dachkante,
    Decke,
    Balken,
    Wechsel,
    Traeger,
    Wand,
    Stuetze,
    Bodenplatte,
    Fundament,
}
impl Art {
    /// Stäbe liegen an Punkten auf, Wände und Dachkanten auf ganzer Länge.
    pub fn stab(self) -> bool {
        matches!(self, Self::Balken | Self::Wechsel | Self::Traeger)
    }
    pub fn gruendung(self) -> bool {
        matches!(self, Self::Bodenplatte | Self::Fundament)
    }
}

/// Was der Sprung zum Bauteil auswählt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ziel {
    Wand(u32),
    Stuetze(u32),
    Traeger(u32),
    /// Nur die Stelle zeigen.
    Ort,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    Linie {
        a: Pt,
        b: Pt,
        breite: f64,
    },
    Punkt(Pt),
    /// Schwerpunkt und Nettofläche.
    Flaeche {
        mitte: Pt,
        inhalt: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauteil {
    pub key: String,
    pub titel: String,
    pub art: Art,
    pub ziel: Ziel,
    /// Geschoss, in dem der Grundriss das Bauteil zeigt.
    pub ebene: usize,
    pub form: Form,
    /// Grundfläche, bei Auflagern um [`RAND`] größer.
    pub kontur: Vec<Pt>,
    pub unten: f64,
    pub oben: f64,
    /// Höhenbereich, in dem das Bauteil aufliegen kann.
    pub fuss: (f64, f64),
    /// `false` nur bei Wänden ohne Angabe zur Tragfunktion.
    pub geklaert: bool,
    /// Quelle und Stand der Angabe, nur bei Wänden.
    pub quelle: Option<String>,
    /// Dachkörper, an die Wand oder Dachkante anschließen.
    pub dachkoerper: Vec<String>,
    /// Platte, zu der Balken, Wechsel und Decke gehören.
    pub platte: Option<usize>,
    /// Türen und Fenster als Stationen auf der Wandachse.
    pub oeffnungen: Vec<(u32, f64, f64)>,
}
impl Bauteil {
    pub fn laenge(&self) -> f64 {
        match self.form {
            Form::Linie { a, b, .. } => a.dist(b),
            _ => 0.,
        }
    }
    /// Punkt an einer Station der Achse, sonst die Mitte.
    pub fn punkt(&self, station: f64) -> Pt {
        match self.form {
            Form::Linie { a, b, .. } => a + richtung(a, b) * station,
            Form::Punkt(p) => p,
            Form::Flaeche { mitte, .. } => mitte,
        }
    }
    pub fn mitte(&self) -> Pt {
        self.punkt(self.laenge() * 0.5)
    }
}

/// Zusammenhängendes Stück einer Platte.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plattenteil {
    /// Außenring zuerst, danach Löcher.
    pub ringe: Vec<Vec<Pt>>,
    /// Tragteil dazu. Holzbalkendecken tragen über ihre Balken.
    pub bauteil: Option<usize>,
}

/// Platte als Zwischenlage: Was darauf steht, braucht darunter ein Auflager.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Platte {
    pub titel: String,
    pub unten: f64,
    pub oben: f64,
    /// Als Bodenplatte der Gründung zugeordnet.
    pub gruendung: bool,
    pub teile: Vec<Plattenteil>,
}

/// Wand für die Liste der Angaben, auch wenn sie nicht trägt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandeintrag {
    pub id: u32,
    pub ebene: usize,
    pub laenge: f64,
    pub dicke: f64,
    pub mitte: Pt,
    pub angabe: Option<Angabe>,
    /// Wandfuß ist im Modell als „tragend geplant“ markiert. Das ist eine
    /// Planungsabsicht ohne Quelle und ersetzt keine Angabe.
    pub absicht: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hinweis {
    pub text: String,
    pub ebene: usize,
    pub ort: Option<Pt>,
    pub ziel: Ziel,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Modell {
    pub teile: Vec<Bauteil>,
    pub platten: Vec<Platte>,
    pub waende: Vec<Wandeintrag>,
    pub hinweise: Vec<Hinweis>,
}
impl Modell {
    pub fn hinweis(&mut self, text: String, ebene: usize, ort: Option<Pt>, ziel: Ziel) {
        self.hinweise.push(Hinweis {
            text,
            ebene,
            ort,
            ziel,
        });
    }
}

pub(crate) fn ableiten(doc: &Doc, book: &Book) -> Modell {
    let h = Hoehen::aus(book);
    let mut m = Modell::default();
    dach::dachkanten(book, &h, &mut m);
    platten::geschossplatten(book, &h, &mut m);
    platten::freie_platten(book, &h, &mut m);
    for ebene in 0..h.anzahl() {
        let d = book.house.as_ref().map_or(doc, |x| x.doc(doc, ebene));
        for w in &d.items {
            if w.kind == Kind::Wall && w.a.dist(w.b) > RAND {
                wand(w, d, book, ebene, h.z(ebene), &mut m);
            }
        }
    }
    traeger(book, &h, &mut m);
    stuetzen(book, &h, &mut m);
    fundamente(book, &mut m);
    m
}

fn wand(w: &Item, d: &Doc, book: &Book, ebene: usize, z: f64, m: &mut Modell) {
    let key = wandschluessel(book, w.id);
    let angabe = book.lastpfade.angaben.get(&key).cloned();
    let fuss = book.feet.get(&w.id).copied();
    let absicht = fuss == Some(Foot::Tragabsicht);
    let mitte = (w.a + w.b) * 0.5;
    m.waende.push(Wandeintrag {
        id: w.id,
        ebene,
        laenge: w.a.dist(w.b),
        dicke: w.thick,
        mitte,
        angabe: angabe.clone(),
        absicht,
    });
    let tragend = angabe.as_ref().map(|a| a.tragend);
    if absicht && tragend == Some(false) {
        m.hinweis(
            format!(
                "Wand {} ist am Wandfuß tragend geplant, die Angabe mit Quelle sagt nicht tragend.",
                w.id
            ),
            ebene,
            Some(mitte),
            Ziel::Wand(w.id),
        );
    }
    if tragend == Some(false) {
        return;
    }
    if tragend == Some(true) && fuss == Some(Foot::Estrich) {
        m.hinweis(
            format!(
                "Wand {} trägt laut Angabe, steht im Modell aber auf dem Estrich.",
                w.id
            ),
            ebene,
            Some(mitte),
            Ziel::Wand(w.id),
        );
    }
    let profil = book.volumes.forms.0.get(&w.id);
    if tragend == Some(true) && profil.is_some_and(|p| !p.straight() || p.lean.abs() > 1e-9) {
        m.hinweis(
            format!(
                "Wand {} ist gebogen oder geneigt. Die Auflager folgen ihrer geraden Achse am Wandfuß.",
                w.id
            ),
            ebene,
            Some(mitte),
            Ziel::Wand(w.id),
        );
    }
    let hoehe = profil
        .and_then(|p| p.end_height)
        .map_or(w.height, |e| e.min(w.height));
    let u = richtung(w.a, w.b);
    let station = |p: Pt| super::geometrie::dot(p - w.a, u);
    let oeffnungen = d
        .items
        .iter()
        .filter(|o| o.host == w.id && o.kind.is_opening())
        .map(|o| {
            let (s, e) = (station(o.a), station(o.b));
            (o.id, s.min(e), s.max(e))
        })
        .collect();
    m.teile.push(Bauteil {
        key,
        titel: format!("Wand {}", w.id),
        art: Art::Wand,
        ziel: Ziel::Wand(w.id),
        ebene,
        form: Form::Linie {
            a: w.a,
            b: w.b,
            breite: w.thick,
        },
        kontur: streifen(w.a, w.b, w.thick, RAND),
        unten: z,
        oben: z + hoehe,
        fuss: (z, z),
        geklaert: tragend.is_some(),
        quelle: angabe.map(|a| a.herkunft()),
        dachkoerper: profil
            .and_then(|p| p.head.as_ref())
            .map(|k| k.roof.clone())
            .into_iter()
            .collect(),
        platte: None,
        oeffnungen,
    });
}

/// Bauteil ohne Besonderheiten. Der Aufrufer ergänzt den Rest.
fn schlicht(key: String, titel: String, art: Art, ebene: usize, form: Form) -> Bauteil {
    Bauteil {
        key,
        titel,
        art,
        ziel: Ziel::Ort,
        ebene,
        form,
        kontur: Vec::new(),
        unten: 0.,
        oben: 0.,
        fuss: (0., 0.),
        geklaert: true,
        quelle: None,
        dachkoerper: Vec::new(),
        platte: None,
        oeffnungen: Vec::new(),
    }
}

fn traeger(book: &Book, h: &Hoehen, m: &mut Modell) {
    for t in book.tragwerk.traeger.values() {
        let (unten, oben) = t.z(h);
        let breite = t.querschnitt.breite();
        let form = traegerform(t, breite);
        m.teile.push(Bauteil {
            ziel: Ziel::Traeger(t.id),
            kontur: streifen(t.a, t.b, breite, RAND),
            unten,
            oben,
            fuss: (unten, oben),
            ..schlicht(
                format!("traeger/{}", t.id),
                format!("Träger {}", t.kennung()),
                Art::Traeger,
                t.ebene,
                form,
            )
        });
    }
}
fn traegerform(t: &Traeger, breite: f64) -> Form {
    Form::Linie {
        a: t.a,
        b: t.b,
        breite,
    }
}

fn stuetzen(book: &Book, h: &Hoehen, m: &mut Modell) {
    for s in book.tragwerk.stuetzen.values() {
        let (unten, oben) = s.z(h);
        m.teile.push(Bauteil {
            ziel: Ziel::Stuetze(s.id),
            kontur: standflaeche(&s.kontur()),
            unten,
            oben,
            fuss: (unten, unten),
            ..schlicht(
                format!("stuetze/{}", s.id),
                format!("Stütze {}", s.kennung()),
                Art::Stuetze,
                s.ebene,
                Form::Punkt(s.fuss),
            )
        });
    }
}

fn fundamente(book: &Book, m: &mut Modell) {
    for f in &book.volumes.footings.items {
        let bezug = f.base.resolve(book);
        let (Ok(oben), Ok(bezug)) = (f.top(book), bezug) else {
            m.hinweis(
                format!(
                    "{} hat keinen gültigen Höhenbezug und zählt nicht.",
                    f.label
                ),
                0,
                Some(f.center()),
                Ziel::Ort,
            );
            continue;
        };
        m.teile.push(Bauteil {
            kontur: streifen(f.a, f.b, f.width, RAND),
            unten: oben - f.depth,
            oben,
            fuss: (oben - f.depth, oben - f.depth),
            ..schlicht(
                format!("fundament/{}", f.id),
                f.label.clone(),
                Art::Fundament,
                bezug.level,
                Form::Linie {
                    a: f.a,
                    b: f.b,
                    breite: f.width,
                },
            )
        });
    }
}
