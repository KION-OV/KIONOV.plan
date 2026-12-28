//! Zeichnung des Schemas. Die Anordnung entsteht einmal aus einfachen Formen.
//! Fenster und SVG-Datei zeichnen dieselben Formen, damit beide übereinstimmen.
//!
//! Die Geschosse stehen in ihrer Reihenfolge übereinander, jedes Netz in
//! eigenen Spalten. Höhen stehen als Zahl daran, die Zeichnung ist nicht
//! maßstäblich.
use super::ableitung::{Medium, Stelle, Strang, Teil, Zuordnung};
use super::*;
use crate::app::{sem, EDGE, INK, PAPER, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::gebaeude::elevation;
use crate::trinkwasser::inhalt::kurz;
use crate::trinkwasser::zahl;
use eframe::egui::*;
use std::fmt::Write as _;

const RAND: f32 = 20.;
/// Spalte mit den Geschossen.
const LINKS: f32 = 128.;
/// Platz links vom Strang für die Nennweite.
const VOR: f32 = 86.;
/// Platz rechts für die Entnahmestellen.
const NACH: f32 = 196.;
/// Seitlicher Versatz je Verzug.
const VERSATZ: f32 = 26.;
const KOPF: f32 = 74.;
const ZEILE: f32 = 36.;
/// Unterste Zeile im Geschoss. Darunter läuft die Leitung zur Übergabe.
const SOCKEL: f32 = 40.;
const BUS: f32 = 13.;
const PLATTE: f32 = 7.;
/// Platz unter der Zeichnung für die Legende.
const FUSS: f32 = 34.;
const SCHMUTZ: Color32 = Color32::from_rgb(120, 84, 40);

pub(super) fn farbe(m: Medium) -> Color32 {
    match m {
        Medium::Kalt => TEAL,
        Medium::Warm => RED,
        Medium::Offen => WARNUNG,
        Medium::Schmutz => SCHMUTZ,
    }
}

/// Was im Schema gewählt ist. Ein Strang zählt über seine kleinste Strecke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wahl {
    /// Trinkwassernetz mit dieser Nummer.
    Netz(u16),
    Strang(u32),
    Strecke(u32),
    Stelle(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Form {
    Linie {
        a: Pos2,
        b: Pos2,
        breite: f32,
        farbe: Color32,
        gestrichelt: bool,
    },
    Flaeche(Rect, Color32),
    Kreis {
        m: Pos2,
        r: f32,
        farbe: Color32,
        gefuellt: bool,
    },
    Text {
        m: Pos2,
        anker: Align,
        text: String,
        groesse: f32,
        fett: bool,
        farbe: Color32,
    },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Blatt {
    pub groesse: Vec2,
    pub(super) formen: Vec<Form>,
    /// Anklickbare Stellen. Die letzte passende gilt.
    pub(super) felder: Vec<(Rect, Wahl)>,
    /// Decken und Namen der Geschosse stehen am Anfang von `formen`.
    geschosse: usize,
}

/// Waagrechter Streifen eines Geschosses.
struct Reihe {
    oben: f32,
    unten: f32,
    /// Achshöhen am unteren und oberen Rand.
    von: f64,
    bis: f64,
}

/// Ein Eintrag am Strang, von unten nach oben.
#[derive(Clone, Copy, PartialEq)]
enum Platz {
    Stelle(usize),
    Verzug(usize),
}

struct Spalte<'a> {
    s: &'a Strang,
    x: f32,
    /// Teile von unten nach oben, als Nummer im Strang.
    teile: Vec<usize>,
    /// Einträge je Reihe.
    plaetze: BTreeMap<usize, Vec<Platz>>,
}
impl Spalte<'_> {
    fn x(&self, teil: usize) -> f32 {
        let platz = self.teile.iter().position(|t| *t == teil).unwrap_or(0);
        self.x + platz as f32 * VERSATZ
    }
    fn rechts(&self) -> f32 {
        self.x + (self.teile.len() - 1) as f32 * VERSATZ
    }
    fn y(&self, reihen: &[Reihe], p: Platz) -> Option<f32> {
        self.plaetze.iter().find_map(|(r, liste)| {
            let i = liste.iter().position(|x| *x == p)?;
            Some(zeile(&reihen[*r], i))
        })
    }
}
fn zeile(r: &Reihe, i: usize) -> f32 {
    r.unten - SOCKEL - i as f32 * ZEILE
}

struct Bau<'a> {
    s: &'a Schema,
    reihen: Vec<Reihe>,
    /// 1, wenn unter dem untersten Geschoss Leitungen liegen, sonst 0.
    grund: usize,
    out: Blatt,
}

impl Blatt {
    pub fn neu(s: &Schema) -> Self {
        let mut b = Bau {
            s,
            reihen: vec![],
            grund: 0,
            out: Blatt::default(),
        };
        if !s.netze.is_empty() && !s.ebenen.is_empty() {
            b.zeichne();
        }
        b.out
    }

    /// Oberstes Feld an dieser Stelle.
    pub fn treffer(&self, p: Pos2) -> Option<Wahl> {
        let mut felder = self.felder.iter().rev();
        felder.find(|(r, _)| r.contains(p)).map(|(_, w)| *w)
    }

    /// Felder einer Auswahl. Ohne eigenes Feld zeigt eine Strecke auf ihre
    /// Entnahmestelle oder ihren Strang.
    pub fn orte(&self, s: &Schema, w: Wahl) -> Vec<Rect> {
        let strang = |i: usize| Wahl::Strang(s.straenge[i].anker());
        let felder = |w: Wahl| -> Vec<Rect> {
            let passt = self.felder.iter().filter(|f| f.1 == w);
            passt.map(|f| f.0).collect()
        };
        let w = match w {
            Wahl::Strang(id) => s.teil(id).map_or(w, |(i, _)| strang(i)),
            Wahl::Strecke(id) if felder(w).is_empty() => {
                let stelle = s.stellen.iter().find(|p| p.anschluss == Some(id));
                let i = s.leitungen.get(&id).and_then(|l| l.strang);
                let stelle = stelle.map(|p| Wahl::Stelle(p.id));
                stelle.or(i.map(strang)).unwrap_or(w)
            }
            w => w,
        };
        felder(w)
    }

    pub fn zeichnen(&self, p: &Painter, o: Pos2, k: f32) {
        Self::malen(&self.formen, p, o, k);
    }

    /// Streifen am linken Rand des Ausschnitts, sobald die Namen der Geschosse
    /// seitlich hinausgerollt sind.
    pub fn leiste(&self, sicht: Rect, o: Pos2, k: f32) -> Option<Rect> {
        let oben = o.y + (RAND + KOPF) * k;
        let unten = o.y + (self.groesse.y - FUSS) * k;
        let r = Rect::from_min_max(
            pos2(sicht.left(), oben),
            pos2(sicht.left() + (LINKS + RAND / 2.) * k, unten),
        );
        (sicht.left() > o.x + RAND * k).then_some(r)
    }
    /// Namen und Höhen der Geschosse noch einmal in der Leiste.
    pub fn leiste_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, k: f32) {
        let p = p.with_clip_rect(p.clip_rect().intersect(r));
        p.rect_filled(r, 0, WHITE);
        let o = pos2(r.left() - RAND / 2. * k, o.y);
        Self::malen(&self.formen[..self.geschosse], &p, o, k);
        p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(2_f32, EDGE));
    }

    fn malen(formen: &[Form], p: &Painter, o: Pos2, k: f32) {
        let map = |q: Pos2| o + q.to_vec2() * k;
        for f in formen {
            match f {
                Form::Linie {
                    a,
                    b,
                    breite,
                    farbe,
                    gestrichelt,
                } => {
                    let strich = Stroke::new((breite * k).max(1.), *farbe);
                    let linie = [map(*a), map(*b)];
                    if *gestrichelt {
                        p.extend(Shape::dashed_line(&linie, strich, 6. * k, 4. * k));
                    } else {
                        p.line_segment(linie, strich);
                    }
                }
                Form::Flaeche(r, farbe) => {
                    p.rect_filled(Rect::from_min_max(map(r.min), map(r.max)), 0, *farbe);
                }
                Form::Kreis {
                    m,
                    r,
                    farbe,
                    gefuellt,
                } => {
                    let innen = if *gefuellt { *farbe } else { WHITE };
                    p.circle(map(*m), r * k, innen, Stroke::new(1.6 * k, *farbe));
                }
                Form::Text {
                    m,
                    anker,
                    text,
                    groesse,
                    fett,
                    farbe,
                } => {
                    let schrift = if *fett {
                        sem(groesse * k)
                    } else {
                        FontId::proportional(groesse * k)
                    };
                    let g = p.layout_no_wrap(text.clone(), schrift, *farbe);
                    let r = Align2([*anker, Align::Center]).anchor_size(map(*m), g.size());
                    p.galley(r.min, g, *farbe);
                }
            }
        }
    }

    /// Eigenständige Datei mit Titel, Stand und Legende.
    pub fn svg(&self, titel: &str, stand: &str, veraltet: bool) -> String {
        let (w, h) = (self.groesse.x.max(760.), self.groesse.y + 78.);
        let mut t = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Inter,Segoe UI,sans-serif\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>"
        );
        let farbe = if veraltet { RED } else { SUB };
        for (y, groesse, farbe, text) in [
            (22., 16., INK, titel),
            (42., 12., farbe, stand),
            (h - 12., 11., SUB, super::bericht::HINWEIS),
        ] {
            let _ = write!(
                t,
                "<text x=\"{RAND}\" y=\"{y}\" font-size=\"{groesse}\" fill=\"{}\">{}</text>",
                hex(farbe),
                xml(text)
            );
        }
        t.push_str("<g transform=\"translate(0 50)\">");
        for f in &self.formen {
            let _ = match f {
                Form::Linie {
                    a,
                    b,
                    breite,
                    farbe,
                    gestrichelt,
                } => write!(
                    t,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{breite}\"{}/>",
                    a.x,
                    a.y,
                    b.x,
                    b.y,
                    hex(*farbe),
                    if *gestrichelt { " stroke-dasharray=\"6 4\"" } else { "" }
                ),
                Form::Flaeche(r, farbe) => write!(
                    t,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
                    r.min.x,
                    r.min.y,
                    r.width(),
                    r.height(),
                    hex(*farbe)
                ),
                Form::Kreis {
                    m,
                    r,
                    farbe,
                    gefuellt,
                } => write!(
                    t,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\" stroke=\"{}\" stroke-width=\"1.6\" fill=\"{}\"/>",
                    m.x,
                    m.y,
                    hex(*farbe),
                    if *gefuellt { hex(*farbe) } else { "#ffffff".into() }
                ),
                Form::Text {
                    m,
                    anker,
                    text,
                    groesse,
                    fett,
                    farbe,
                } => write!(
                    t,
                    "<text x=\"{}\" y=\"{}\" font-size=\"{groesse}\"{} text-anchor=\"{}\" fill=\"{}\">{}</text>",
                    m.x,
                    m.y + groesse * 0.36,
                    if *fett { " font-weight=\"600\"" } else { "" },
                    match anker {
                        Align::Min => "start",
                        Align::Center => "middle",
                        Align::Max => "end",
                    },
                    hex(*farbe),
                    xml(text)
                ),
            };
        }
        t.push_str("</g></svg>");
        t
    }

    fn linie(&mut self, a: Pos2, b: Pos2, breite: f32, farbe: Color32, gestrichelt: bool) {
        self.formen.push(Form::Linie {
            a,
            b,
            breite,
            farbe,
            gestrichelt,
        });
    }
    fn text(&mut self, m: Pos2, anker: Align, text: String, groesse: f32, farbe: Color32) {
        self.formen.push(Form::Text {
            m,
            anker,
            text,
            groesse,
            fett: groesse >= 11.5,
            farbe,
        });
    }
}
fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
fn xml(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl<'a> Bau<'a> {
    /// Reihe zu einer Achshöhe. Eine Leitung in der Platte zählt zum Geschoss
    /// darüber.
    fn reihe(&self, z: f64) -> usize {
        let e = self.s.ebenen.iter().rposition(|e| z >= e.decke - 0.001);
        e.map_or(0, |i| i + self.grund)
    }
    fn y(&self, z: f64) -> f32 {
        let r = &self.reihen[self.reihe(z)];
        let t = ((z - r.von) / (r.bis - r.von).max(0.01)).clamp(0., 1.) as f32;
        r.unten - BUS - t * (r.unten - r.oben - 2. * BUS)
    }
    /// Höhe der Leitung zur Übergabe in einer Reihe.
    fn bus(&self, reihe: usize, aufwaerts: bool) -> f32 {
        let r = &self.reihen[reihe];
        if aufwaerts {
            r.unten - BUS
        } else {
            r.oben + BUS
        }
    }

    fn zeichne(&mut self) {
        let s = self.s;
        let hoehen = || s.leitungen.values().flat_map(|l| l.hoehen);
        let tief = hoehen().fold(f64::INFINITY, f64::min);
        let hoch = hoehen().fold(f64::NEG_INFINITY, f64::max);
        self.grund = usize::from(tief < s.ebenen[0].decke - 0.001);
        let anzahl = s.ebenen.len() + self.grund;

        // Spalten je Netz: Übergabe, Stränge und nicht zugeordnete Stellen.
        let mut x = RAND + LINKS;
        let mut netze = Vec::new();
        let mut belegt = vec![0; anzahl];
        for (i, n) in s.netze.iter().enumerate() {
            let start = x;
            let sammeln = |f: &dyn Fn(&Zuordnung) -> bool| {
                let mut liste: BTreeMap<usize, Vec<&'a Stelle>> = BTreeMap::new();
                for p in s.stellen.iter().filter(|p| p.netz == i && f(&p.zuordnung)) {
                    liste.entry(p.geschoss + self.grund).or_default().push(p);
                }
                liste
            };
            let direkt = sammeln(&|z| *z == Zuordnung::Direkt);
            let offen = sammeln(&|z| matches!(z, Zuordnung::Offen(_)));
            let xu = x + 26.;
            x += NACH + 10.;
            if let Some(u) = &n.uebergabe {
                let r = self.reihe(u.2);
                belegt[r] = belegt[r].max(1);
            }
            let spalten: Vec<Spalte<'a>> = s
                .straenge
                .iter()
                .filter(|t| t.netz == i)
                .map(|t| {
                    let sp = self.spalte(t, x + VOR);
                    x = sp.rechts() + NACH;
                    sp
                })
                .collect();
            let xo = x + 26.;
            if !offen.is_empty() {
                x += NACH + 26.;
            }
            // Die Übergabe belegt in ihrer Reihe den untersten Platz.
            let u_reihe = n.uebergabe.as_ref().map(|u| self.reihe(u.2));
            for (r, l) in &direkt {
                belegt[*r] = belegt[*r].max(l.len() + usize::from(u_reihe == Some(*r)));
            }
            for (r, l) in &offen {
                belegt[*r] = belegt[*r].max(l.len());
            }
            for (r, l) in spalten.iter().flat_map(|sp| &sp.plaetze) {
                belegt[*r] = belegt[*r].max(l.len());
            }
            netze.push((i, start, x, xu, xo, direkt, offen, spalten));
            x += 16.;
        }
        let breite = x + RAND;

        // Reihen von oben nach unten anlegen, danach von unten zählen.
        let mut y = RAND + KOPF;
        let mut reihen: Vec<Reihe> = (0..anzahl)
            .rev()
            .map(|r| {
                let oben = y;
                y += (SOCKEL + belegt[r] as f32 * ZEILE + 8.).max(104.);
                let e = r.checked_sub(self.grund);
                let von = e.map_or(tief, |e| s.ebenen[e].oben);
                let bis = match s.ebenen.get(e.map_or(0, |e| e + 1)) {
                    Some(e) => e.oben,
                    None => hoch.max(von + 2.5),
                };
                let unten = y;
                y += PLATTE;
                Reihe {
                    oben,
                    unten,
                    von,
                    bis,
                }
            })
            .collect();
        reihen.reverse();
        self.reihen = reihen;
        self.geschosse(breite);
        self.out.geschosse = self.out.formen.len();
        for (i, start, ende, xu, xo, direkt, offen, spalten) in &netze {
            self.kopf(*i, *start, *ende);
            self.uebergabe(*i, *xu, direkt, spalten);
            for sp in spalten {
                self.strang(sp);
            }
            if !offen.is_empty() {
                let m = pos2(xo - 6., RAND + 44.);
                self.out
                    .text(m, Align::Min, "Nicht zugeordnet".into(), 12.5, RED);
                for (r, liste) in offen {
                    for (k, p) in liste.iter().enumerate() {
                        let m = pos2(*xo, zeile(&self.reihen[*r], k));
                        self.stelle(p, m, RED);
                    }
                }
            }
        }
        self.out.groesse = vec2(breite, y + FUSS);
        self.legende(y + 18.);
    }

    /// Strang mit der Reihenfolge seiner Entnahmestellen und Verzüge.
    fn spalte(&self, s: &'a Strang, x: f32) -> Spalte<'a> {
        let nr = self.s.straenge.iter().position(|t| std::ptr::eq(t, s));
        let mut teile: Vec<usize> = (0..s.teile.len()).collect();
        teile.sort_by(|a, b| s.teile[*a].unten.total_cmp(&s.teile[*b].unten));
        let mut plaetze: BTreeMap<usize, Vec<Platz>> = BTreeMap::new();
        for (k, &t) in teile.iter().enumerate() {
            let mut hier: Vec<(usize, &Stelle)> = self
                .s
                .stellen
                .iter()
                .enumerate()
                .filter(|(_, p)| match p.zuordnung {
                    Zuordnung::Strang(i, teil) => Some(i) == nr && teil == t,
                    _ => false,
                })
                .collect();
            hier.sort_by(|a, b| a.1.hoehe.total_cmp(&b.1.hoehe));
            for (i, p) in hier {
                let r = p.geschoss + self.grund;
                plaetze.entry(r).or_default().push(Platz::Stelle(i));
            }
            if let Some(&u) = teile.get(k + 1) {
                // Verzug i liegt zwischen den Teilen i und i + 1.
                let v = t.min(u);
                let r = self.reihe(s.verzuege[v].hoehe);
                plaetze.entry(r).or_default().push(Platz::Verzug(v));
            }
        }
        Spalte {
            s,
            x,
            teile,
            plaetze,
        }
    }

    fn geschosse(&mut self, breite: f32) {
        for r in 0..self.reihen.len() {
            let (oben, unten) = (self.reihen[r].oben, self.reihen[r].unten);
            if r >= self.grund {
                let e = &self.s.ebenen[r - self.grund];
                let platte =
                    Rect::from_min_max(pos2(RAND, unten), pos2(breite - RAND, unten + PLATTE));
                self.out.formen.push(Form::Flaeche(platte, EDGE));
                let m = pos2(RAND + 2., unten - 32.);
                self.out.text(m, Align::Min, kurz(&e.name, 16), 14., INK);
                let m = pos2(RAND + 2., unten - 14.);
                self.out.text(m, Align::Min, elevation(e.oben), 11., SUB);
            } else {
                let r = Rect::from_min_max(pos2(RAND, oben), pos2(breite - RAND, unten));
                self.out.formen.push(Form::Flaeche(r, PAPER));
                let m = pos2(RAND + 2., unten - 14.);
                self.out
                    .text(m, Align::Min, "Unter dem Gebäude".into(), 11., SUB);
            }
        }
    }

    fn kopf(&mut self, i: usize, von: f32, bis: f32) {
        let n = &self.s.netze[i];
        let f = farbe(n.medium);
        let y = RAND + 8.;
        let titel = format!("{} · {}", n.medium.name(), n.name);
        self.out.text(pos2(von, y), Align::Min, titel, 13.5, f);
        let y = y + 13.;
        self.out
            .linie(pos2(von, y), pos2(bis - 12., y), 1.5, f, false);
        if n.medium != Medium::Schmutz {
            let feld = Rect::from_min_max(pos2(von - 4., y - 24.), pos2(bis - 12., y));
            self.out.felder.push((feld, Wahl::Netz(n.nr)));
        }
    }

    fn uebergabe(
        &mut self,
        i: usize,
        x: f32,
        direkt: &BTreeMap<usize, Vec<&'a Stelle>>,
        spalten: &[Spalte<'a>],
    ) {
        let n = &self.s.netze[i];
        let f = farbe(n.medium);
        let Some((id, name, z)) = &n.uebergabe else {
            let m = pos2(x - 6., RAND + 44.);
            self.out
                .text(m, Align::Min, "Übergabe offen".into(), 12.5, WARNUNG);
            return;
        };
        let reihe = self.reihe(*z);
        let y = self.bus(reihe, true);
        // Lotrechte Verbindung an der Übergabe zu allen Anschlüssen.
        let mut enden = vec![y];
        for (r, liste) in direkt {
            for (k, p) in liste.iter().enumerate() {
                let m = pos2(
                    x + 30.,
                    zeile(&self.reihen[*r], k + usize::from(*r == reihe)),
                );
                self.out.linie(pos2(x, m.y), m, 1.5, f, false);
                self.stelle(p, m, f);
                enden.push(m.y);
            }
        }
        let mut gezeigt = BTreeSet::new();
        for sp in spalten {
            let t = &sp.s.teile[0];
            let am_oberen = t.ende.is_some() && !t.aufwaerts;
            let yb = self.bus(self.reihe(t.hoehe), !am_oberen);
            let von = match sp.s.ueber {
                Some(u) => {
                    let davor = spalten
                        .iter()
                        .find(|q| std::ptr::eq(q.s, &self.s.straenge[u]));
                    davor.map_or(x, Spalte::rechts)
                }
                None => {
                    enden.push(yb);
                    x
                }
            };
            let nach = sp.x(0);
            self.out.linie(pos2(von, yb), pos2(nach, yb), 1.5, f, false);
            // Von der Übergabe her zählt nur das eigene Stück, der Rest gehört
            // mehreren Strängen. Zwischen zwei Strängen ist alles eigen.
            let weg = &sp.s.zuleitung;
            let eigen = if sp.s.ueber.is_some() {
                weg.len()
            } else {
                weg.len().min(1)
            };
            gezeigt.extend(&weg[..eigen]);
            self.zuleitung(pos2(nach - 12., yb - 8.), Align::Max, &weg[..eigen]);
            if self.zirkuliert(t) {
                self.out
                    .linie(pos2(von, yb + 5.), pos2(nach, yb + 5.), 1.2, f, true);
            }
        }
        let alle: BTreeSet<u32> = spalten
            .iter()
            .flat_map(|q| q.s.zuleitung.iter().copied())
            .collect();
        let rest: Vec<u32> = alle.difference(&gezeigt).copied().collect();
        self.zuleitung(pos2(x + 14., y - 8.), Align::Min, &rest);
        let (min, max) = enden
            .iter()
            .fold((y, y), |(a, b), y| (a.min(*y), b.max(*y)));
        self.out.linie(pos2(x, min), pos2(x, max), 1.5, f, false);
        let r = Rect::from_center_size(pos2(x, y), vec2(11., 11.));
        self.out.formen.push(Form::Flaeche(r, f));
        let m = pos2(x + 12., zeile(&self.reihen[reihe], 0) - 7.);
        let text = kurz(&format!("{id} · {name}"), 27);
        self.out.text(m, Align::Min, text, 11.5, INK);
        let m = m + vec2(0., 14.);
        self.out.text(
            m,
            Align::Min,
            format!("Übergabe · {}", elevation(*z)),
            10.5,
            SUB,
        );
    }

    /// Nennweiten liegender Leitungen, gleiche nur einmal.
    fn zuleitung(&mut self, m: Pos2, anker: Align, ids: &[u32]) {
        if ids.is_empty() {
            return;
        }
        let mut texte: Vec<String> = Vec::new();
        let mut offen = false;
        for id in ids {
            let l = &self.s.leitungen[id];
            let rueck = l.ruecklauf.as_ref();
            offen |= l.mass.dn.is_none() || rueck.is_some_and(|r| r.dn.is_none());
            let beide = [
                Some(l.mass.kurz()),
                rueck.map(|r| format!("Z {}", r.kurz())),
            ];
            for t in beide.into_iter().flatten() {
                if !texte.contains(&t) {
                    texte.push(t);
                }
            }
        }
        let farbe = if offen { WARNUNG } else { INK };
        let text = texte.join(" · ");
        let breite = text.chars().count() as f32 * 6.;
        self.out.text(m, anker, text, 10.5, farbe);
        let links = if anker == Align::Max {
            m.x - breite
        } else {
            m.x
        };
        let feld = Rect::from_min_size(pos2(links, m.y - 7.), vec2(breite, 14.));
        // Ein Klick trifft das zuletzt abgelegte Feld, also die erste Strecke.
        for id in ids.iter().rev() {
            self.out.felder.push((feld, Wahl::Strecke(*id)));
        }
    }

    fn zirkuliert(&self, t: &Teil) -> bool {
        let l = &self.s.leitungen;
        t.strecken.iter().any(|s| l[s].ruecklauf.is_some())
    }

    /// Unteres und oberes Ende eines Teils in der Zeichnung.
    fn grenzen(&self, sp: &Spalte<'_>, t: usize) -> (f32, f32) {
        let teil = &sp.s.teile[t];
        let k = sp.teile.iter().position(|x| *x == t).unwrap_or(0);
        let verzug = |a: usize, b: usize| sp.y(&self.reihen, Platz::Verzug(a.min(b)));
        // An einem freien Ende reicht der Strang bis zu seinen Einträgen dort.
        let bis = |z: f64, anfang: f32, f: fn(f32, f32) -> f32| {
            let liste = sp.plaetze.get(&self.reihe(z)).into_iter().flatten();
            let eigene = liste.filter(|p| match p {
                Platz::Stelle(i) => self.s.stellen[*i].zuordnung_teil() == Some(t),
                Platz::Verzug(_) => false,
            });
            eigene
                .filter_map(|p| sp.y(&self.reihen, *p))
                .fold(anfang, f)
        };
        let unten = match k.checked_sub(1) {
            Some(d) => verzug(sp.teile[d], t),
            None => None,
        };
        let unten = unten.unwrap_or_else(|| {
            let mut y = bis(teil.unten, self.y(teil.unten), f32::max);
            // Bis zur Leitung, die dort ankommt.
            if teil.aufwaerts || teil.ende.is_none() {
                y = y.max(self.bus(self.reihe(teil.unten), true));
            }
            y
        });
        let oben = sp.teile.get(k + 1).and_then(|d| verzug(*d, t));
        let oben = oben.unwrap_or_else(|| {
            let mut y = bis(teil.oben, self.y(teil.oben), f32::min);
            if teil.ende.is_some() && !teil.aufwaerts {
                y = y.min(self.bus(self.reihe(teil.oben), false));
            }
            y.min(unten - 12.)
        });
        (unten, oben)
    }

    fn strang(&mut self, sp: &Spalte<'a>) {
        let s = sp.s;
        let f = farbe(self.s.netze[s.netz].medium);
        let wahl = Wahl::Strang(s.anker());
        let m = pos2(sp.x, RAND + 40.);
        self.out
            .text(m, Align::Center, s.kennzeichen.clone(), 14., f);
        let art = if s.fest { "" } else { "vorläufig" };
        let m2 = pos2(sp.x, RAND + 56.);
        self.out.text(m2, Align::Center, art.into(), 10.5, SUB);
        let titel = Rect::from_center_size(m + vec2(0., 6.), vec2(110., 32.));
        self.out.felder.push((titel, wahl));
        for t in 0..s.teile.len() {
            let x = sp.x(t);
            let (unten, oben) = self.grenzen(sp, t);
            self.out.linie(pos2(x, unten), pos2(x, oben), 3.2, f, false);
            let feld = Rect::from_min_max(pos2(x - 6., oben), pos2(x + 6., unten));
            self.out.felder.push((feld, wahl));
            let rueck = self.zirkuliert(&s.teile[t]);
            if rueck {
                let ende = self.rueckende(sp, t, unten, oben);
                self.out
                    .linie(pos2(x - 7., unten), pos2(x - 7., ende), 1.4, f, true);
            }
            self.nennweiten(&s.teile[t], x, (unten, oben), rueck);
        }
        for (v, verzug) in s.verzuege.iter().enumerate() {
            let Some(y) = sp.y(&self.reihen, Platz::Verzug(v)) else {
                continue;
            };
            let (a, b) = (sp.x(v), sp.x(v + 1));
            self.out.linie(pos2(a, y), pos2(b, y), 3.2, f, false);
            let text = format!("Verzug {} m", zahl(verzug.laenge, 2));
            let m = pos2(a.max(b) + 8., y);
            self.out.text(m, Align::Min, text, 10.5, SUB);
            if let Some(&erste) = verzug.strecken.first() {
                let r = Rect::from_min_max(pos2(a.min(b), y - 7.), pos2(m.x + 90., y + 7.));
                self.out.felder.push((r, Wahl::Strecke(erste)));
            }
        }
        if s.lueftung {
            let oben = sp.teile.last().map(|t| (sp.x(*t), self.grenzen(sp, *t).1));
            if let Some((x, y)) = oben {
                let m = pos2(x + 8., y + 2.);
                self.out.text(m, Align::Min, "Lüftung".into(), 10.5, SUB);
            }
        }
        for (i, p) in self.s.stellen.iter().enumerate() {
            let Some(t) = p.zuordnung_teil() else {
                continue;
            };
            let Some(y) = sp.y(&self.reihen, Platz::Stelle(i)) else {
                continue;
            };
            let m = pos2(sp.rechts() + 34., y);
            let (unten, oben) = self.grenzen(sp, t);
            let x = sp.x(t);
            if (oben - 0.5..=unten + 0.5).contains(&y) {
                self.out.linie(pos2(x, y), m, 1.5, f, false);
            } else {
                // Der Abzweig liegt am Teil unter oder über dem Verzug.
                let an = if y < oben { oben + 7. } else { unten - 7. };
                let knick = sp.rechts() + 18.;
                self.out.linie(pos2(x, an), pos2(knick, an), 1.5, f, false);
                self.out
                    .linie(pos2(knick, an), pos2(knick, y), 1.5, f, false);
                self.out.linie(pos2(knick, y), m, 1.5, f, false);
            }
            self.stelle(p, m, f);
        }
    }

    /// Ende der Zirkulation. Läuft sie nicht bis oben, endet sie an der Höhe
    /// ihrer letzten Strecke.
    fn rueckende(&self, sp: &Spalte<'_>, t: usize, unten: f32, oben: f32) -> f32 {
        let teil = &sp.s.teile[t];
        let l = &self.s.leitungen;
        if teil.strecken.iter().all(|s| l[s].ruecklauf.is_some()) {
            return oben;
        }
        let um = teil.strecken.iter().filter(|s| l[*s].ruecklauf.is_some());
        let hoch = um
            .flat_map(|s| l[s].hoehen)
            .fold(f64::NEG_INFINITY, f64::max);
        self.y(hoch).clamp(oben, unten)
    }

    /// Nennweiten neben dem Strang, je Geschoss einmal.
    fn nennweiten(&mut self, t: &Teil, x: f32, (unten, oben): (f32, f32), rueck: bool) {
        for r in 0..self.reihen.len() {
            let (von, bis) = (self.reihen[r].von, self.reihen[r].bis);
            let mut gruppen: Vec<(String, bool, u32)> = Vec::new();
            for id in &t.strecken {
                let l = &self.s.leitungen[id];
                let (a, b) = (l.hoehen[0].min(l.hoehen[1]), l.hoehen[0].max(l.hoehen[1]));
                let hier = b.min(bis) - a.max(von);
                if hier < 0.4 && self.reihe((a + b) / 2.) != r {
                    continue;
                }
                let mut merke = |text: String, offen: bool| {
                    if !gruppen.iter().any(|g| g.0 == text) {
                        gruppen.push((text, offen, *id));
                    }
                };
                merke(l.mass.kurz(), l.mass.dn.is_none());
                if let Some(m) = &l.ruecklauf {
                    merke(format!("Z {}", m.kurz()), m.dn.is_none());
                }
            }
            let (a, b) = (
                oben.max(self.reihen[r].oben),
                unten.min(self.reihen[r].unten),
            );
            if b <= a {
                continue;
            }
            let mitte = (a + b) / 2. - (gruppen.len() as f32 - 1.) * 7.;
            for (i, (text, offen, id)) in gruppen.into_iter().enumerate() {
                let m = pos2(x - if rueck { 13. } else { 8. }, mitte + i as f32 * 14.);
                let farbe = if offen { WARNUNG } else { INK };
                self.out.text(m, Align::Max, text, 10.5, farbe);
                let feld = Rect::from_min_max(m - vec2(62., 7.), m + vec2(0., 7.));
                self.out.felder.push((feld, Wahl::Strecke(id)));
            }
        }
    }

    fn stelle(&mut self, p: &Stelle, m: Pos2, farbe: Color32) {
        let offen = matches!(p.zuordnung, Zuordnung::Offen(_));
        self.out.formen.push(Form::Kreis {
            m,
            r: 4.,
            farbe,
            gefuellt: !offen,
        });
        let text = kurz(&format!("{} · {}", p.id, p.name), 25);
        self.out
            .text(m + vec2(9., -7.), Align::Min, text, 11.5, INK);
        let leitung = p.anschluss.and_then(|s| self.s.leitungen.get(&s));
        let (text, farbe) = match (&p.zuordnung, leitung) {
            (Zuordnung::Offen(grund), _) => (kurz(grund, 33), RED),
            (_, Some(l)) => {
                let farbe = if l.mass.dn.is_none() { WARNUNG } else { SUB };
                (format!("{} · {}", l.mass.kurz(), elevation(p.hoehe)), farbe)
            }
            _ => (elevation(p.hoehe), SUB),
        };
        self.out
            .text(m + vec2(9., 7.), Align::Min, text, 10.5, farbe);
        let feld = Rect::from_min_max(m - vec2(7., 15.), m + vec2(NACH - 46., 15.));
        self.out.felder.push((feld, Wahl::Stelle(p.id)));
    }

    fn legende(&mut self, y: f32) {
        let mut x = RAND + 2.;
        for m in [Medium::Kalt, Medium::Warm, Medium::Offen, Medium::Schmutz] {
            if !self.s.netze.iter().any(|n| n.medium == m) {
                continue;
            }
            self.out
                .linie(pos2(x, y), pos2(x + 24., y), 3.2, farbe(m), false);
            let name = m.name();
            self.out
                .text(pos2(x + 30., y), Align::Min, name.into(), 11., INK);
            x += 46. + name.chars().count() as f32 * 6.2;
        }
        if self.s.leitungen.values().any(|l| l.ruecklauf.is_some()) {
            self.out.linie(pos2(x, y), pos2(x + 24., y), 1.4, RED, true);
            let text = "Zirkulation, Z an der Nennweite";
            self.out
                .text(pos2(x + 30., y), Align::Min, text.into(), 11., INK);
        }
    }
}
impl Stelle {
    fn zuordnung_teil(&self) -> Option<usize> {
        match self.zuordnung {
            Zuordnung::Strang(_, t) => Some(t),
            _ => None,
        }
    }
}
