//! Lage an der Wand, Körper, Mengen und Prüfungen.
use super::*;
use crate::baukoerper::dach::signed;
use crate::dacheinbau::Farbe;

type Punkt = (Pt, f64);

/// Ab dieser Abweichung passt eine Wand nicht mehr zum Rechteck.
const GENAU: f64 = 1e-4;
/// Zugstangen greifen so weit hinter der Vorderkante an.
const STANGE: f64 = 0.10;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Achsenkreuz an der Außenseite der Bezugswand. `s` läuft entlang der
/// Wandachse von A nach B, `t` ab der Außenseite nach außen.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flucht {
    pub ebene: usize,
    pub a: Pt,
    pub u: Pt,
    pub n: Pt,
    pub laenge: f64,
    pub dicke: f64,
    pub hoehe: f64,
}
impl Flucht {
    pub fn neu(doc: &Doc, book: &Book, wand: u32, seite: Wandseite) -> Option<Self> {
        let (ebene, w) = bauteil(doc, book, wand)?;
        if w.kind != Kind::Wall {
            return None;
        }
        let laenge = w.a.dist(w.b);
        if laenge < 0.01 {
            return None;
        }
        let u = (w.b - w.a) * laenge.recip();
        let n = Pt::new(-u.y, u.x) * seite.vorzeichen();
        Some(Self { ebene, a: w.a, u, n, laenge, dicke: w.thick, hoehe: w.height })
    }
    pub fn punkt(&self, s: f64, t: f64) -> Pt {
        self.a + self.u * s + self.n * (self.dicke * 0.5 + t)
    }
    /// Weg entlang der Wand und Abstand von ihrer Außenseite.
    pub fn lage(&self, p: Pt) -> [f64; 2] {
        let d = p - self.a;
        [dot(d, self.u), dot(d, self.n) - self.dicke * 0.5]
    }
    /// Rechteck im Grundriss, gegen den Uhrzeigersinn.
    pub fn rechteck(&self, [s0, s1]: [f64; 2], [t0, t1]: [f64; 2]) -> Vec<Pt> {
        let mut r = vec![self.punkt(s0, t0), self.punkt(s1, t0), self.punkt(s1, t1), self.punkt(s0, t1)];
        if signed(&r) < 0. {
            r.reverse();
        }
        r
    }
}

/// Bauteil mit seinem Geschoss.
pub(super) fn bauteil<'a>(doc: &'a Doc, book: &'a Book, id: u32) -> Option<(usize, &'a Item)> {
    (0..book.house.as_ref().map_or(1, |h| h.levels.len())).find_map(|ix| {
        let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        plan.items.iter().find(|i| i.id == id).map(|i| (ix, i))
    })
}
pub(super) fn grundriss<'a>(doc: &'a Doc, book: &'a Book, ix: usize) -> &'a Doc {
    book.house.as_ref().map_or(doc, |h| h.doc(doc, ix))
}

/// Prisma entlang der Wand von `s0` bis `s1`. `figur` ist ein konvexes
/// Vieleck aus Abstand und Höhe. An jedem seiner Eckpunkte beginnt ein neues
/// lotrechtes Stück, so bleiben alle Stücke konvex.
pub(super) fn prisma(f: &Flucht, [s0, s1]: [f64; 2], figur: &[[f64; 2]], farbe: Farbe) -> Vec<Stueck> {
    let mut schritte: Vec<f64> = figur.iter().map(|p| p[0]).collect();
    schritte.sort_by(f64::total_cmp);
    schritte.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Unter- und Oberkante der Figur an der Stelle t.
    let spanne = |t: f64| {
        let mut z = [f64::INFINITY, f64::NEG_INFINITY];
        for (i, a) in figur.iter().enumerate() {
            let b = figur[(i + 1) % figur.len()];
            let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
            if t < lo - 1e-9 || t > hi + 1e-9 {
                continue;
            }
            let hoehen = if hi - lo < 1e-9 {
                [a[1], b[1]]
            } else {
                [a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]); 2]
            };
            for h in hoehen {
                z = [z[0].min(h), z[1].max(h)];
            }
        }
        z
    };
    schritte
        .windows(2)
        .map(|t| {
            let z = [spanne(t[0]), spanne(t[1])];
            let ring = |k: usize| -> Vec<Punkt> {
                [(s0, 0), (s1, 0), (s1, 1), (s0, 1)].map(|(s, i)| (f.punkt(s, t[i]), z[i][k])).to_vec()
            };
            Stueck::neu(ring(0), ring(1), farbe)
        })
        .collect()
}

/// Abgeleitete Maße eines Wintergartens.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Masse {
    pub flucht: Flucht,
    /// Außenkante der ersten Seitenwand entlang der Bezugswand.
    pub s0: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub traufe: f64,
    /// Dicken der drei Wände.
    pub dicken: [f64; 3],
}
impl Masse {
    /// Neigung des Glasdachs als Höhe je Meter.
    pub fn gefaelle(&self, anschluss: f64) -> f64 {
        (anschluss - self.traufe) / self.tiefe
    }
    pub fn laenge(&self, anschluss: f64) -> f64 {
        self.tiefe.hypot(anschluss - self.traufe)
    }
    pub fn mitte(&self) -> f64 {
        self.s0 + self.breite * 0.5
    }
    pub fn umriss(&self) -> Vec<Pt> {
        self.flucht.rechteck([self.s0, self.s0 + self.breite], [0., self.tiefe])
    }
    /// Lichte Maße des Raums entlang der Bezugswand und davon weg.
    pub fn innen(&self) -> [f64; 2] {
        [self.breite - self.dicken[0] - self.dicken[2], self.tiefe - self.dicken[1]]
    }
}
impl Wintergarten {
    /// Liest Breite, Tiefe und Traufe aus den Wänden.
    pub(super) fn masse(&self, doc: &Doc, book: &Book) -> R<Masse> {
        let f = Flucht::neu(doc, book, self.wand, self.seite)
            .ok_or("Die Wand am Haus fehlt. Wintergarten an einer anderen Wand neu ansetzen.")?;
        let mut enden = [[[0.; 2]; 2]; 3];
        let mut dicken = [0.; 3];
        let mut hoehen = [0.; 3];
        for (i, id) in self.waende.iter().enumerate() {
            let (ix, w) = bauteil(doc, book, *id)
                .filter(|(_, w)| w.kind == Kind::Wall)
                .ok_or("Eine Wand fehlt. Den Schritt zurücknehmen oder den Wintergarten entfernen.")?;
            if ix != f.ebene {
                return Err("Eine Wand steht in einem anderen Geschoss.".into());
            }
            enden[i] = [f.lage(w.a), f.lage(w.b)];
            (dicken[i], hoehen[i]) = (w.thick, w.height);
        }
        let gleich = |a: f64, b: f64| (a - b).abs() < GENAU;
        let [links, vorn, rechts] = enden;
        let gerade = gleich(links[0][0], links[1][0])
            && gleich(rechts[0][0], rechts[1][0])
            && gleich(vorn[0][1], vorn[1][1]);
        let spitze = |w: [[f64; 2]; 2]| w[0][1].max(w[1][1]);
        let fuss = |w: [[f64; 2]; 2]| w[0][1].min(w[1][1]);
        let rand = |k: usize| if k == 0 { vorn[0][0].min(vorn[1][0]) } else { vorn[0][0].max(vorn[1][0]) };
        let zu = gleich(spitze(links), vorn[0][1])
            && gleich(spitze(rechts), vorn[0][1])
            && gleich(rand(0), links[0][0])
            && gleich(rand(1), rechts[0][0])
            && fuss(links) < GENAU
            && fuss(rechts) < GENAU;
        if !gerade || !zu {
            return Err("Der Grundriss ist kein geschlossenes Rechteck mehr. Glasdach und Platte folgen nur einem Rechteck. Wände wieder rechtwinklig verbinden.".into());
        }
        if !gleich(hoehen[0], hoehen[1]) || !gleich(hoehen[1], hoehen[2]) {
            return Err("Die drei Wände sind verschieden hoch. Das Glasdach braucht eine gleiche Traufe.".into());
        }
        let s0 = links[0][0] - dicken[0] * 0.5;
        let breite = rechts[0][0] + dicken[2] * 0.5 - s0;
        let tiefe = vorn[0][1] + dicken[1] * 0.5;
        if breite < 0.5 || tiefe < 0.5 {
            return Err("Der Wintergarten ist schmaler als 50 cm.".into());
        }
        Ok(Masse { flucht: f, s0, breite, tiefe, traufe: hoehen[0], dicken })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Vordach,
    Wintergarten,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Vordach => "Vordach",
            Self::Wintergarten => "Wintergarten",
        }
    }
}

/// Kennwerte des Raums und der Wände eines Wintergartens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Raumwerte {
    pub traufe: f64,
    /// Fläche und Glas eines Giebeldreiecks.
    pub giebel: f64,
    pub giebelglas: f64,
    pub flaeche: f64,
    pub hoehe: f64,
    pub volumen: f64,
    pub platte: f64,
    pub wandglas: f64,
    pub wandrahmen: f64,
}
/// Mengen in Metern und Quadratmetern.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Werte {
    pub breite: f64,
    /// Ausladung oder Tiefe im Grundriss.
    pub tiefe: f64,
    /// Länge in der Dachfläche.
    pub laenge: f64,
    pub neigung: f64,
    pub anschluss: f64,
    /// Unterkante des Dachs an der tiefen Kante.
    pub vorn: f64,
    pub dach: f64,
    /// Grundfläche, auf die Regen fällt.
    pub regen: f64,
    pub glas: Option<Glasmengen>,
    pub raum: Option<Raumwerte>,
}

/// Ein Vorbau, geprüft gegen den aktuellen Plan.
#[derive(Clone, Debug)]
pub(crate) struct Stand {
    pub id: String,
    pub name: String,
    pub art: Art,
    pub wand: u32,
    pub ebene: Option<usize>,
    /// Dach im Grundriss, gegen den Uhrzeigersinn.
    pub umriss: Vec<Pt>,
    /// Sprossen im Grundriss.
    pub teilung: Vec<Vec<Pt>>,
    /// Pfeil im Gefälle vom Anschluss zur Traufe.
    pub pfeil: Option<[Pt; 2]>,
    /// Höhen über dem Fußboden des Geschosses.
    pub koerper: Vec<Stueck>,
    pub werte: Option<Werte>,
    /// Warum der Vorbau nicht passt, mit Abhilfe. Leer, wenn er gültig ist.
    pub gruende: Vec<String>,
    pub offen: Vec<String>,
    /// BIM-47: Was zu prüfen ist, ohne dass der Vorbau ungültig wird.
    pub hinweise: Vec<String>,
}
impl Stand {
    pub fn gueltig(&self) -> bool {
        self.gruende.is_empty()
    }
    pub fn meldung(&self) -> Option<String> {
        (!self.gueltig()).then(|| format!("{} · {}", self.name, self.gruende.join(" ")))
    }
    fn leer(id: &str, name: &str, art: Art, wand: u32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            art,
            wand,
            ebene: None,
            umriss: Vec::new(),
            teilung: Vec::new(),
            pfeil: None,
            koerper: Vec::new(),
            werte: None,
            gruende: Vec::new(),
            offen: Vec::new(),
            hinweise: Vec::new(),
        }
    }
}

/// Alle Vorbauten, zuerst die Vordächer.
pub(crate) fn auswerten(doc: &Doc, book: &Book) -> Vec<Stand> {
    let v = &book.vorbauten;
    let mut out: Vec<Stand> = v.vordaecher.iter().map(|x| vordach(doc, book, x)).collect();
    out.extend(v.wintergaerten.iter().map(|x| wintergarten(doc, book, x)));
    ueberschneidungen(doc, book, &mut out);
    for s in out.iter_mut().filter(|s| !s.gueltig()) {
        for k in &mut s.koerper {
            k.farbe = Farbe::Ungueltig;
        }
    }
    out
}

/// REG-04: Regenfläche eines Vorbaus für die Entwässerung des Grundstücks.
#[derive(Clone, Debug)]
pub(crate) struct Regenflaeche {
    pub id: String,
    pub name: String,
    pub entwaesserung: Option<Entwaesserung>,
    /// Lage des Fallrohrs, wenn eines eingetragen ist.
    pub ort: Option<Pt>,
    /// Grundfläche in m² oder der Grund, warum es keine gibt.
    pub m2: R<f64>,
}
pub(crate) fn regenflaechen(doc: &Doc, book: &Book) -> Vec<Regenflaeche> {
    let v = &book.vorbauten;
    let zeile = |s: Stand| {
        let (entwaesserung, lage) = match s.art {
            Art::Vordach => v.vordach(&s.id).map(|x| {
                let f = Flucht::neu(doc, book, x.wand, x.seite);
                let s0 = x.mitte - x.breite * 0.5;
                (x.entwaesserung, f.map(|f| (f, [s0, s0 + x.breite], x.ausladung)))
            })?,
            Art::Wintergarten => v.wintergarten(&s.id).map(|x| {
                let m = x.masse(doc, book).ok();
                (x.entwaesserung, m.map(|m| (m.flucht, [m.s0, m.s0 + m.breite], m.tiefe)))
            })?,
        };
        let ende = entwaesserung.filter(|e| e.art == Traufart::Rinne).and_then(|e| e.fallrohr);
        let ort = ende.zip(lage).map(|(ende, (f, [s0, s1], tiefe))| match ende {
            Ende::Anfang => f.punkt(s0, tiefe),
            Ende::Ende => f.punkt(s1, tiefe),
        });
        let m2 = match (s.gueltig(), s.werte) {
            (true, Some(w)) => Ok(w.regen),
            _ => Err(s.gruende.join(" ")),
        };
        Some(Regenflaeche { id: s.id, name: s.name, entwaesserung, ort, m2 })
    };
    auswerten(doc, book).into_iter().filter_map(zeile).collect()
}

/// Belegter Bereich an der Wand: entlang der Achse und in der Höhe.
fn belegung(s: &Stand, book: &Book, doc: &Doc) -> Option<(usize, u32, Wandseite, [f64; 2], [f64; 2])> {
    let w = s.werte?;
    let v = &book.vorbauten;
    let (seite, mitte, von, dicke) = match s.art {
        Art::Vordach => v.vordach(&s.id).map(|x| (x.seite, x.mitte, w.vorn, x.dicke))?,
        Art::Wintergarten => {
            let x = v.wintergarten(&s.id)?;
            (x.seite, x.masse(doc, book).ok()?.mitte(), 0., x.dicke)
        }
    };
    let breite = [mitte - w.breite * 0.5, mitte + w.breite * 0.5];
    Some((s.ebene?, s.wand, seite, breite, [von, w.anschluss + dicke]))
}
fn ueberschneidungen(doc: &Doc, book: &Book, liste: &mut [Stand]) {
    let belegt: Vec<_> = liste.iter().map(|s| belegung(s, book, doc)).collect();
    let trifft = |a: [f64; 2], b: [f64; 2]| a[0] < b[1] - GENAU && b[0] < a[1] - GENAU;
    for i in 0..liste.len() {
        for j in 0..liste.len() {
            let (Some(a), Some(b)) = (&belegt[i], &belegt[j]) else { continue };
            if i != j && (a.0, a.1, a.2) == (b.0, b.1, b.2) && trifft(a.3, b.3) && trifft(a.4, b.4) {
                let name = liste[j].name.clone();
                liste[i].gruende.push(format!("Er überschneidet „{name}“. Lage, Breite oder Höhe ändern."));
            }
        }
    }
}

/// Prüft die Lage an der Bezugswand.
fn anschluss_pruefen(f: &Flucht, [s0, s1]: [f64; 2], anschluss: f64) -> Vec<String> {
    let mut out = Vec::new();
    // Bis zur Außenecke darf der Vorbau reichen, die Achse endet vorher.
    let rand = f.dicke * 0.5 + GENAU;
    if s0 < -rand || s1 > f.laenge + rand {
        out.push("Er ragt über das Ende der Wand hinaus. Schmaler machen oder versetzen.".into());
    }
    if anschluss > f.hoehe + GENAU {
        out.push(format!(
            "Der Anschluss liegt über der Wandkrone bei {} m. Anschluss tiefer legen.",
            zahl(f.hoehe, 2)
        ));
    }
    out
}

fn vordach(doc: &Doc, book: &Book, v: &Vordach) -> Stand {
    let mut s = Stand::leer(&v.id, &v.name, Art::Vordach, v.wand);
    let Some(f) = Flucht::neu(doc, book, v.wand, v.seite) else {
        s.gruende.push("Die Bezugswand fehlt. Vordach an einer anderen Wand neu ansetzen oder entfernen.".into());
        return s;
    };
    s.ebene = Some(f.ebene);
    let s0 = v.mitte - v.breite * 0.5;
    let spanne = [s0, s0 + v.breite];
    s.gruende = anschluss_pruefen(&f, spanne, v.anschluss);
    let (sin, cos) = v.neigung.to_radians().sin_cos();
    let laenge = v.laenge();
    let vorn = v.anschluss - laenge * sin;
    let punkt = |x: f64, y: f64, h: f64| -> Punkt {
        (f.punkt(s0 + x, y * cos + h * sin), v.anschluss - y * sin + h * cos)
    };
    if vorn < 1.8 {
        s.gruende.push(format!("Unter der Vorderkante bleiben nur {} m. Anschluss höher legen.", zahl(vorn, 2)));
    }
    for i in grundriss(doc, book, f.ebene).items.iter().filter(|i| i.host == v.wand && i.kind.is_opening()) {
        let (a, b) = (f.lage(i.a)[0], f.lage(i.b)[0]);
        let quer = a.min(b) < spanne[1] - GENAU && spanne[0] < a.max(b) - GENAU;
        if quer && i.sill < v.anschluss + v.dicke - GENAU && v.anschluss + GENAU < i.sill + i.height {
            s.gruende.push(format!(
                "Der Anschluss trifft eine Öffnung mit Oberkante {} m. Anschluss darüber legen.",
                zahl(i.sill + i.height, 2)
            ));
        }
    }
    s.umriss = f.rechteck(spanne, [0., v.ausladung]);
    s.pfeil = (v.neigung > 0.).then(|| [f.punkt(v.mitte, v.ausladung * 0.25), f.punkt(v.mitte, v.ausladung * 0.8)]);
    let glas = v.verglasung.as_ref().map(|g| g.mengen(v.breite, laenge));
    match &v.verglasung {
        Some(g) => {
            s.koerper = g.koerper([v.breite, laenge], [0., 0., v.dicke], punkt);
            let teile = g.sprossen(v.breite, laenge).into_iter().chain(g.fluegel(v.breite, laenge));
            s.teilung = teile.map(|r| f.rechteck([s0 + r[0], s0 + r[1]], [r[2] * cos, r[3] * cos])).collect();
        }
        None => {
            let ring = |h: f64| [(0., 0.), (v.breite, 0.), (v.breite, laenge), (0., laenge)].map(|(x, y)| punkt(x, y, h));
            let farbe = match v.eindeckung {
                Eindeckung::Glas => Farbe::Glas,
                Eindeckung::Blech => Farbe::Metall,
                Eindeckung::Holz => Farbe::Holz,
                Eindeckung::Beton => Farbe::Beton,
            };
            s.koerper.push(Stueck::neu(ring(0.).to_vec(), ring(v.dicke).to_vec(), farbe));
            if v.eindeckung == Eindeckung::Glas {
                s.offen.push("Sprossenteilung".into());
            }
        }
    }
    if let Tragart::Abgehaengt { stangen, hoehe } = &v.tragart {
        if *hoehe > f.hoehe + 1.5 {
            s.gruende.push("Die Zugstangen setzen weit über der Wandkrone an. Befestigung tiefer legen.".into());
        }
        let y = (v.ausladung - STANGE).max(v.ausladung * 0.5);
        let z = v.anschluss - y * sin / cos + v.dicke / cos;
        for i in 0..*stangen {
            let m = s0 + v.breite * (i as f64 + 0.5) / *stangen as f64;
            let figur = [[0., *hoehe - 0.012], [y, z - 0.012], [y, z + 0.012], [0., *hoehe + 0.012]];
            s.koerper.extend(prisma(&f, [m - 0.01, m + 0.01], &figur, Farbe::Metall));
        }
    }
    if let Tragart::Stuetzen { ids, .. } = &v.tragart {
        if ids.iter().any(|id| !book.tragwerk.stuetzen.contains_key(id)) {
            s.gruende.push("Eine Stütze fehlt. Vordach erneut übernehmen, dann stehen alle Stützen wieder.".into());
        }
    }
    match &v.entwaesserung {
        Some(e) => s.koerper.extend(entwaesserung(&f, spanne, v.ausladung, vorn, v.anschluss, *e, &v.tragart)),
        None => s.offen.push("Entwässerung".into()),
    }
    if v.eigenlast.is_none() {
        s.offen.push("Eigenlast für das Tragwerk".into());
    }
    s.werte = Some(Werte {
        breite: v.breite,
        tiefe: v.ausladung,
        laenge,
        neigung: v.neigung,
        anschluss: v.anschluss,
        vorn,
        dach: v.breite * laenge,
        regen: v.breite * v.ausladung,
        glas,
        raum: None,
    });
    s
}

/// Rinne vor der tiefen Kante und Fallrohr. Bei Stützen steht das Rohr vorn,
/// sonst läuft es unter der Seite zurück zur Wand. Querschnitte sind nur
/// Darstellung.
fn entwaesserung(
    f: &Flucht,
    [s0, s1]: [f64; 2],
    tiefe: f64,
    vorn: f64,
    hinten: f64,
    e: Entwaesserung,
    tragart: &Tragart,
) -> Vec<Stueck> {
    const RINNE: f64 = 0.10;
    const ROHR: f64 = 0.08;
    if e.art == Traufart::Tropfkante {
        return Vec::new();
    }
    let kasten = |t: [f64; 2], z: [f64; 2]| [[t[0], z[0]], [t[1], z[0]], [t[1], z[1]], [t[0], z[1]]];
    let mut out = prisma(f, [s0, s1], &kasten([tiefe, tiefe + RINNE], [vorn - RINNE, vorn]), Farbe::Metall);
    let Some(ende) = e.fallrohr else { return out };
    let rohr = match ende {
        Ende::Anfang => [s0, s0 + ROHR],
        Ende::Ende => [s1 - ROHR, s1],
    };
    let unten = vorn - RINNE;
    if matches!(tragart, Tragart::Stuetzen { .. }) {
        out.extend(prisma(f, rohr, &kasten([tiefe, tiefe + ROHR], [0., unten]), Farbe::Metall));
    } else {
        // Der Bogen zur Wand fällt um zwei Zentimeter je Meter.
        let z = (unten - 0.02 * tiefe).min(hinten);
        let bogen = [[0.02, z - ROHR], [tiefe + ROHR, unten - ROHR], [tiefe + ROHR, unten], [0.02, z]];
        out.extend(prisma(f, rohr, &bogen, Farbe::Metall));
        out.extend(prisma(f, rohr, &kasten([0.02, 0.02 + ROHR], [0., z - ROHR]), Farbe::Metall));
    }
    out
}

/// Fläche und Umfang eines Dreiecks.
fn dreieck(e: [[f64; 2]; 3]) -> (f64, f64) {
    let [a, b, c] = e;
    let l = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let f = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() * 0.5;
    (f, l(a, b) + l(b, c) + l(c, a))
}
/// Glasdreieck innerhalb eines ringsum gleich breiten Rahmens. Es ist dem
/// Giebel ähnlich und liegt um denselben Inkreismittelpunkt.
fn glasdreieck(e: [[f64; 2]; 3], rand: f64) -> Option<[[f64; 2]; 3]> {
    let (f, umfang) = dreieck(e);
    let radius = 2. * f / umfang;
    if radius <= rand {
        return None;
    }
    let seite = |i: usize| {
        let (p, q) = (e[(i + 1) % 3], e[(i + 2) % 3]);
        (p[0] - q[0]).hypot(p[1] - q[1])
    };
    let mitte = [0, 1].map(|k| (0..3).map(|i| seite(i) * e[i][k]).sum::<f64>() / umfang);
    let faktor = 1. - rand / radius;
    Some(e.map(|p| [0, 1].map(|k| mitte[k] + (p[k] - mitte[k]) * faktor)))
}

/// Rohbaufläche und Glas der Fenster in den drei Wänden.
fn wandglas(doc: &Doc, book: &Book, w: &Wintergarten, ix: usize) -> (f64, bool) {
    let mut glas = 0.;
    let mut offen = false;
    for i in grundriss(doc, book, ix).items.iter().filter(|i| i.kind == Kind::Window && w.waende.contains(&i.host)) {
        match book.oeffnungen.zu(i.id) {
            Some(a) => {
                let m = crate::oeffnung::masse(i, a);
                glas += m.fluegel.iter().map(|f| f.1).sum::<f64>() * m.licht[1];
            }
            None => offen = true,
        }
    }
    (glas, offen)
}

fn wintergarten(doc: &Doc, book: &Book, w: &Wintergarten) -> Stand {
    let mut s = Stand::leer(&w.id, &w.name, Art::Wintergarten, w.wand);
    let m = match w.masse(doc, book) {
        Ok(m) => m,
        Err(e) => {
            s.ebene = bauteil(doc, book, w.wand).map(|x| x.0);
            s.gruende.push(e);
            return s;
        }
    };
    let f = &m.flucht;
    s.ebene = Some(f.ebene);
    let spanne = [m.s0, m.s0 + m.breite];
    s.gruende = anschluss_pruefen(f, spanne, w.anschluss);
    let (g, laenge) = (m.gefaelle(w.anschluss), m.laenge(w.anschluss));
    if g <= 0. {
        s.gruende.push("Das Glasdach fällt nicht nach außen. Anschluss höher oder Wände niedriger wählen.".into());
    }
    for i in grundriss(doc, book, f.ebene).items.iter().filter(|i| i.host == w.wand && i.kind.is_opening()) {
        let (a, b) = (f.lage(i.a)[0], f.lage(i.b)[0]);
        let (a, b) = (a.min(b), a.max(b));
        let innen = [spanne[0] + m.dicken[0], spanne[1] - m.dicken[2]];
        if b < spanne[0] + GENAU || a > spanne[1] - GENAU {
            continue;
        }
        if a < innen[0] - GENAU || b > innen[1] + GENAU {
            s.gruende.push("Eine Seitenwand trifft eine Öffnung der Hauswand. Wintergarten breiter machen oder versetzen.".into());
        }
        if i.sill + i.height > w.anschluss + GENAU {
            s.gruende.push(format!(
                "Eine Öffnung der Hauswand reicht bis {} m und damit über den Dachanschluss. Anschluss höher legen.",
                zahl(i.sill + i.height, 2)
            ));
        }
    }
    if let Err(e) = w.dach.pruefe(m.breite, laenge) {
        s.gruende.push(e);
    }
    s.umriss = m.umriss();
    s.hinweise = super::dachlage::hinweise(doc, book, w);
    s.pfeil = Some([f.punkt(m.mitte(), m.tiefe * 0.25), f.punkt(m.mitte(), m.tiefe * 0.8)]);
    let platte = book.volumes.bodies.iter().find(|b| b.id == w.platte);
    if platte.is_none() {
        s.gruende.push("Die Bodenplatte fehlt. Wintergarten erneut übernehmen, dann entsteht sie neu.".into());
    }
    if g <= 0. {
        return s;
    }
    let (sin, cos) = g.atan().sin_cos();
    let punkt = |x: f64, y: f64, h: f64| -> Punkt {
        (f.punkt(m.s0 + x, y * cos + h * sin), w.anschluss - y * sin + h * cos)
    };
    let gueltig = w.dach.pruefe(m.breite, laenge).is_ok();
    if gueltig {
        s.koerper = w.dach.koerper([m.breite, laenge], [0., 0., w.dicke], punkt);
        let teile = w.dach.sprossen(m.breite, laenge).into_iter().chain(w.dach.fluegel(m.breite, laenge));
        s.teilung = teile.map(|r| f.rechteck([m.s0 + r[0], m.s0 + r[1]], [r[2] * cos, r[3] * cos])).collect();
    }
    // Giebeldreiecke auf den Seitenwänden bis unter das Glasdach.
    let giebel = [[0., m.traufe], [m.tiefe, m.traufe], [0., w.anschluss]];
    let innen = glasdreieck(giebel, w.giebelrand);
    for (von, dicke) in [(spanne[0], m.dicken[0]), (spanne[1] - m.dicken[2], m.dicken[2])] {
        let tief = [von, von + dicke];
        let Some(k) = innen else {
            s.koerper.extend(prisma(f, tief, &giebel, Farbe::Rahmen));
            continue;
        };
        for i in 0..3 {
            let j = (i + 1) % 3;
            s.koerper.extend(prisma(f, tief, &[giebel[i], giebel[j], k[j], k[i]], Farbe::Rahmen));
        }
        let mitte = von + dicke * 0.5;
        let d = (dicke * 0.5).min(0.015);
        s.koerper.extend(prisma(f, [mitte - d, mitte + d], &k, Farbe::Glas));
    }
    match &w.entwaesserung {
        Some(e) => {
            // Das Fallrohr steht vor der Vorderwand.
            let vorn = Tragart::Stuetzen { anzahl: 0, typ: String::new(), ids: Vec::new() };
            s.koerper.extend(entwaesserung(f, spanne, m.tiefe, m.traufe, w.anschluss, *e, &vorn));
        }
        None => s.offen.push("Entwässerung".into()),
    }
    if w.beheizt.is_none() {
        s.offen.push("Beheizt oder unbeheizt".into());
    }
    if w.produkt.as_ref().and_then(|p| p.u_wert).is_none() {
        s.offen.push("U-Wert des Glasdachs mit Quelle".into());
    }
    if w.eigenlast.is_none() {
        s.offen.push("Eigenlast des Glasdachs für das Tragwerk".into());
    }
    let (glas, ohne) = wandglas(doc, book, w, f.ebene);
    if ohne {
        s.offen.push("Rahmen und Flügel einzelner Fenster".into());
    }
    let [ib, it] = m.innen();
    let hoehe = w.anschluss - g * it * 0.5;
    let flaeche = ib * it;
    s.werte = Some(Werte {
        breite: m.breite,
        tiefe: m.tiefe,
        laenge,
        neigung: g.atan().to_degrees(),
        anschluss: w.anschluss,
        vorn: m.traufe,
        dach: m.breite * laenge,
        regen: m.breite * m.tiefe,
        glas: gueltig.then(|| w.dach.mengen(m.breite, laenge)),
        raum: Some(Raumwerte {
            traufe: m.traufe,
            giebel: dreieck(giebel).0,
            giebelglas: innen.map_or(0., |k| dreieck(k).0),
            flaeche,
            hoehe,
            volumen: flaeche * hoehe,
            platte: platte.map_or(0., |b| b.net()),
            wandglas: glas,
            wandrahmen: (m.breite + 2. * m.tiefe) * m.traufe - glas,
        }),
    });
    s
}
