//! LAND-12 · Außenanlagenplan, Absteckplan und Geländeschnitte als
//! Zeichnungen in Papiermillimetern. Das Planbuch setzt sie auf Blätter, die
//! eigene PDF-Ausgabe legt je Zeichnung eine Seite an.
use super::lagebild::Lagebild;
use super::schnitt::{hoehe, Schnitt};
use super::*;
use crate::ausgabe::Meta;
use crate::aussenleitungen::Zustand;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::Zuege;
use crate::planblatt::{document, width, Drawing, Page, SIZES};
use crate::planbuch::blattarten::{self, Angebot, Blattart, Verweis, Vorlage, Zeichnung};
use crate::planbuch::Source;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

const INK: u32 = 0x172b3b;
const SUB: u32 = 0x536b79;
const FEIN: u32 = 0x9fb1b9;
const BESTAND: u32 = 0x9a7b4f;
const PLANUNG: u32 = 0x2f7d4f;
const HAUS: u32 = 0xdfe7ea;
const WEG: u32 = 0xf0ece2;
const PUNKT: u32 = 0xa35033;
const ABTRAG: u32 = 0xf3e2a9;
const AUFTRAG: u32 = 0xcfe3cf;

const SCHNITT: &str = "gelaendeschnitt";
/// Vor dem Namen eines Wegs in der Kennung der Zeichnung.
const LAENGS: &str = "weg/";
/// Mehr Zeilen passen neben keinen Plan.
const TABELLE: usize = 120;

pub(crate) static AUSSENANLAGEN: Blattart = Blattart {
    name: "aussenanlagen",
    kuerzel: "F",
    massstaebe: &[100, 200, 500, 1000],
    titel: |m, _, _| m.t("Außenanlagen und Höhen", "Sistemazioni esterne e quote", "External works and levels", "Aménagements extérieurs et niveaux").into(),
    angebot: |_, b| gelaende(b, String::new(), 200),
    zeichnen: |v| Ok(lage(&Feder::vorlage(v), &*holen(v)?, false)),
    ausfuehrung: false,
};
pub(crate) static ABSTECKPLAN: Blattart = Blattart {
    name: "absteckplan",
    kuerzel: "V",
    massstaebe: &[100, 200, 500, 1000],
    titel: |m, _, _| m.t("Absteckplan", "Piano di tracciamento", "Setting-out plan", "Plan d'implantation").into(),
    angebot: |_, b| gelaende(b, String::new(), 200),
    zeichnen: |v| {
        let l = holen(v)?;
        l.ausgabe_pruefen()?;
        Ok(lage(&Feder::vorlage(v), &l, true))
    },
    ausfuehrung: false,
};
pub(crate) static GELAENDESCHNITT: Blattart = Blattart {
    name: SCHNITT,
    kuerzel: "Q",
    massstaebe: &[50, 100, 200, 500],
    titel: |m, _, o| schnitttitel(m, o),
    angebot: |_, b| {
        if !b.site.hat_gelaende() {
            return vec![];
        }
        let eigene = b.site.lageplan.schnitte.iter().map(|s| s.name.clone());
        let mut out: Vec<Angebot> =
            schnitt::AUTOMATISCH.iter().map(|s| s.to_string()).chain(eigene).map(|objekt| Angebot { objekt, massstab: 100, im_satz: true }).collect();
        out.extend(b.site.wegnamen().into_iter().map(|n| Angebot { objekt: format!("{LAENGS}{n}"), massstab: 100, im_satz: false }));
        out
    },
    zeichnen: |v| {
        let l = holen(v)?;
        let f = Feder::vorlage(v);
        if let Some(n) = v.objekt.strip_prefix(LAENGS) {
            let i = l.wege.iter().position(|w| w.name == n).ok_or_else(|| format!("Der Weg „{n}“ ist nicht mehr vorhanden."))?;
            return Ok(laengsprofil(&f, &l, i));
        }
        let s = l.schnitte.iter().find(|s| s.name == v.objekt).ok_or_else(|| format!("Der Schnitt „{}“ ist nicht mehr vorhanden.", v.objekt))?;
        Ok(gelaendeschnitt(&f, &l, s))
    },
    ausfuehrung: false,
};

fn gelaende(b: &Book, objekt: String, massstab: u32) -> Vec<Angebot> {
    if b.site.hat_gelaende() {
        vec![Angebot { objekt, massstab, im_satz: true }]
    } else {
        vec![]
    }
}
fn schnitttitel(m: &Meta, o: &str) -> String {
    match o.strip_prefix(LAENGS) {
        Some(n) => format!("{} · {n}", m.t("Längsprofil", "Profilo longitudinale", "Longitudinal profile", "Profil en long")),
        None => format!("{} {o}", m.t("Geländeschnitt", "Sezione del terreno", "Site section", "Coupe de terrain")),
    }
}
fn holen(v: &Vorlage<'_>) -> R<std::rc::Rc<Lagebild>> {
    let l = lagebild(v.doc, v.book)?;
    if l.bestand.is_none() {
        return Err("Für diesen Plan fehlt die Geländeaufnahme.".into());
    }
    Ok(l)
}

/// Maßstab, Zahlen und Sprache einer Zeichnung.
struct Feder<'a> {
    massstab: u32,
    zahlen: usize,
    meta: &'a Meta,
}
impl<'a> Feder<'a> {
    fn vorlage(v: &Vorlage<'a>) -> Self {
        Self { massstab: v.massstab, zahlen: v.zahlen, meta: v.meta }
    }
    fn mm(&self, m: f64) -> f32 {
        (m * 1000. / f64::from(self.massstab)) as f32
    }
    fn zahl(&self, v: f64, stellen: usize) -> String {
        blattarten::zahl(v, stellen, self.zahlen)
    }
    fn hoehe(&self, z: Option<f64>, stellen: usize) -> String {
        z.map_or(self.t("offen", "da definire", "open", "à définir").into(), |z| self.zahl(z, stellen))
    }
    fn t(&self, de: &'static str, it: &'static str, en: &'static str, fr: &'static str) -> &'static str {
        self.meta.t(de, it, en, fr)
    }
}

/// Setzt Beschriftungen nebeneinander statt übereinander.
#[derive(Default)]
struct Schilder {
    belegt: Vec<Rect>,
}
impl Schilder {
    fn sperren(&mut self, r: Rect) {
        self.belegt.push(r);
    }
    /// Sucht rund um den Ort einen freien Platz. Gibt es keinen, steht der Text
    /// am weitesten Platz mit einer Hinweislinie. Er fällt nie weg.
    fn setzen(&mut self, d: &mut Drawing, p: Pos2, t: &str, size: f32, c: u32, fett: bool) {
        let g = vec2(width(t, size, fett) + 0.6, size * 1.25);
        let mut letzter = None;
        for weit in [1.2, 3.5, 6., 9., 13.] {
            for r in [vec2(1., -1.), vec2(1., 1.), vec2(-1., -1.), vec2(-1., 1.), vec2(0., -1.6), vec2(0., 1.6)] {
                let m = p + vec2(r.x * (g.x / 2. + weit), r.y * (g.y / 2. + weit * 0.6));
                let feld = Rect::from_center_size(m, g);
                letzter = Some((feld, weit));
                if self.belegt.iter().all(|b| !b.intersects(feld)) {
                    return self.schreiben(d, p, feld, weit, t, size, c, fett);
                }
            }
        }
        if let Some((feld, weit)) = letzter {
            self.schreiben(d, p, feld, weit, t, size, c, fett);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn schreiben(&mut self, d: &mut Drawing, p: Pos2, feld: Rect, weit: f32, t: &str, size: f32, c: u32, fett: bool) {
        if weit > 3. {
            d.line(p, feld.clamp(p), 0.1, FEIN);
        }
        let m = feld.center();
        d.text(m.x, m.y, t, size, c, fett, 0);
        self.belegt.push(feld);
    }
}
fn ring(d: &mut Drawing, r: &[Pos2], fuellung: Option<u32>, w: f32, c: u32) {
    if let Some(f) = fuellung {
        d.path(r, f, 0.);
    }
    let mut r = r.to_vec();
    r.extend(r.first().copied());
    d.path(r, c, w);
}
fn pt(p: [f64; 3]) -> Pt {
    Pt::new(p[0], p[1])
}
fn kreuz(d: &mut Drawing, p: Pos2, c: u32) {
    d.line(p - vec2(1., 0.), p + vec2(1., 0.), 0.18, c);
    d.line(p - vec2(0., 1.), p + vec2(0., 1.), 0.18, c);
}
fn nordpfeil(d: &mut Drawing, m: Pos2, r: Vec2) {
    let (u, v) = (r.normalized(), r.normalized().rot90());
    let q = |x: f32, y: f32| m + v * x + u * y;
    d.circle(m, 6., SUB, 0.18);
    d.path([q(0., 6.), q(2.2, -3.), q(0., -1.4)], INK, 0.);
    d.path([q(0., 6.), q(-2.2, -3.), q(0., -1.4), q(0., 6.)], INK, 0.18);
    let n = q(0., 8.4);
    d.text(n.x, n.y, "N", 3., INK, true, 0);
}

/// Höhenlinien mit einer Zahl je Höhe.
fn hoehenlinien(f: &Feder<'_>, z: &mut Zeichnung, s: &mut Schilder, n: &Netz, at: &impl Fn(Pt) -> Pos2, c: u32, w: f32) {
    let abstand = if f.massstab <= 200 { 0.25 } else { 1. };
    let Ok(linien) = n.hoehenlinien(abstand) else {
        z.offen.push("Höhenlinien sind für dieses Gelände nicht möglich.".into());
        return;
    };
    // Je Höhe trägt das längste Stück die Zahl.
    let mut laengste: BTreeMap<i64, (f64, [Pt; 2], f64)> = BTreeMap::new();
    for (h, [a, b]) in linien {
        z.bild.line(at(a), at(b), w, c);
        let e = laengste.entry((h * 1000.).round() as i64).or_insert((-1., [a, b], h));
        if a.dist(b) > e.0 {
            *e = (a.dist(b), [a, b], h);
        }
    }
    for (_, [a, b], h) in laengste.into_values() {
        s.setzen(&mut z.bild, at((a + b) * 0.5), &f.zahl(h, 2), 1.8, c, false);
    }
}

/// Lageplan der Außenanlagen oder Absteckplan.
fn lage(f: &Feder<'_>, l: &Lagebild, abstecken: bool) -> Zeichnung {
    let mut z = Zeichnung::default();
    let mitte = l.grenze.iter().fold(Pt::default(), |m, p| m + *p) * (1. / l.grenze.len().max(1) as f64);
    let at = |p: Pt| pos2(f.mm(p.x - mitte.x), f.mm(p.y - mitte.y));
    let ringe = |r: &[Pt]| r.iter().map(|p| at(*p)).collect::<Vec<_>>();
    let mut s = Schilder::default();
    for w in &l.wege {
        ring(&mut z.bild, &ringe(&w.ring), Some(WEG), 0.2, SUB);
    }
    for q in &l.stellflaechen {
        ring(&mut z.bild, &ringe(&q.ecken.map(pt)), Some(WEG), 0.2, SUB);
    }
    for g in &l.gebaeude {
        s.sperren(Rect::from_points(&ringe(&g.ring)).shrink(2.));
    }
    if !abstecken {
        if let Some(n) = &l.bestand {
            hoehenlinien(f, &mut z, &mut s, n, &at, BESTAND, 0.1);
        }
        if let Some(n) = &l.planung {
            hoehenlinien(f, &mut z, &mut s, n, &at, PLANUNG, 0.18);
        }
    }
    ring(&mut z.bild, &ringe(&l.grenze), None, 0.25, FEIN);
    for g in &l.gebaeude {
        let r = ringe(&g.ring);
        ring(&mut z.bild, &r, Some(HAUS), 0.35, INK);
        let m = Rect::from_points(&r).center();
        z.bild.text(m.x, m.y, g.kennung.clone(), 3., INK, true, 0);
        if let Some(h) = g.fussboden {
            z.bild.text(m.x, m.y + 4., format!("FFB EG {} m", f.zahl(h, 3)), 2.2, INK, false, 0);
        }
    }
    for w in &l.leitungen {
        let r: Vec<Pos2> = w.punkte.iter().map(|p| at(p.0)).collect();
        let stark = if w.zustand == Zustand::Geplant { 0.4 } else { 0.2 };
        z.bild.path(r.clone(), w.farbe, stark);
        if let Some([a, b]) = r.windows(2).max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1]))).map(|w| [w[0], w[1]]) {
            s.setzen(&mut z.bild, a + (b - a) * 0.5, &w.kennung, 2., w.farbe, false);
        }
    }
    for w in &l.schaechte {
        z.bild.circle(at(w.ort), 1.2, INK, 0.25);
        if !abstecken {
            let t = format!("{} · D {} · S {}", w.kennung, f.hoehe(w.deckel, 2), f.hoehe(w.sohle, 2));
            s.setzen(&mut z.bild, at(w.ort), &t, 1.9, INK, false);
        }
    }
    for w in &l.wege {
        let r: Vec<Pos2> = w.querschnitte.iter().map(|q| at(pt(q.achse))).collect();
        z.bild.path(r, SUB, 0.13);
    }
    if abstecken {
        for p in &l.punkte {
            let c = if p.hoehe.is_some() { PUNKT } else { SUB };
            kreuz(&mut z.bild, at(p.ort), c);
            s.sperren(Rect::from_center_size(at(p.ort), Vec2::splat(1.6)));
        }
        for p in &l.punkte {
            s.setzen(&mut z.bild, at(p.ort), &p.nummer, 1.9, PUNKT, true);
        }
    } else {
        koten(f, l, &at, &mut z, &mut s);
        // Schnittlinien verweisen auf ihr eigenes Blatt.
        for q in &l.schnitte {
            let (a, b) = (at(q.von), at(q.bis));
            let u = (b - a).normalized();
            for (p, r) in [(a, u), (b, -u)] {
                z.bild.line(p, p + r * 6., 0.5, PUNKT);
            }
            let ziel = Source::Fach(SCHNITT.into(), q.name.clone());
            z.verweise.push(Verweis { ort: a - u * 5., ziel, marke: q.name.chars().next().map(String::from) });
        }
    }
    legende(f, l, abstecken, &at, &mut z);
    z.offen.extend(l.offen.iter().cloned());
    z
}

/// Geländehöhen an den Gebäudeecken und Höhen der Wege.
fn koten(f: &Feder<'_>, l: &Lagebild, at: &impl Fn(Pt) -> Pos2, z: &mut Zeichnung, s: &mut Schilder) {
    let kote = |z: &mut Zeichnung, s: &mut Schilder, p: Pt, t: String| {
        z.bild.circle(at(p), 0.35, INK, 0.2);
        s.setzen(&mut z.bild, at(p), &t, 1.9, INK, false);
    };
    let bestand = |p: Pt| l.bestand.as_ref().and_then(|n| n.hoehe(p));
    for g in &l.gebaeude {
        for &p in &g.ring {
            let t = match l.planung.as_ref().map(|n| n.hoehe(p)) {
                Some(neu) => format!("{} ({})", f.hoehe(neu, 2), f.hoehe(bestand(p), 2)),
                None => f.hoehe(bestand(p), 2),
            };
            kote(z, s, p, t);
        }
    }
    for w in &l.wege {
        for q in [w.querschnitte.first(), w.querschnitte.last()].into_iter().flatten() {
            kote(z, s, pt(q.achse), f.zahl(q.achse[2], 2));
        }
        // Gefälle je Abschnitt der Gradiente.
        for g in w.gradiente.windows(2) {
            let lang = g[1][0] - g[0][0];
            let mitte = (g[0][0] + g[1][0]) / 2.;
            let ort = w.querschnitte.windows(2).find(|q| q[0].station <= mitte && mitte <= q[1].station);
            if let (Some(q), true) = (ort, lang > 1.) {
                let p = (pt(q[0].achse) + pt(q[1].achse)) * 0.5;
                s.setzen(&mut z.bild, at(p), &format!("{} %", f.zahl((g[1][1] - g[0][1]) / lang * 100., 1)), 1.9, SUB, false);
            }
        }
    }
}

fn legende(f: &Feder<'_>, l: &Lagebild, abstecken: bool, at: &impl Fn(Pt) -> Pos2, z: &mut Zeichnung) {
    let r = z.bild.bounds();
    let (x, mut y) = (r.right() + 8., r.top() + 9.);
    let ra = &l.rahmen;
    if ra.lokal {
        y -= 9.;
    } else {
        // Gitternord in der Zeichnung.
        let o = ra.lokal([ra.gitter(Pt::default())[0], ra.gitter(Pt::default())[1] + 100.]);
        nordpfeil(&mut z.bild, pos2(x + 8., y), at(o) - at(Pt::default()));
        y += 13.;
    }
    let mut zeile = |d: &mut Drawing, t: String, c: u32, fett: bool| {
        d.text(x, y, t, 2.2, c, fett, -1);
        y += 3.8;
    };
    let d = &mut z.bild;
    zeile(d, format!("{}: {}", f.t("Lagebezug", "Sistema di riferimento", "Grid", "Système de référence"), ra.lage), INK, false);
    zeile(d, format!("{}: {}", f.t("Höhenbezug", "Riferimento altimetrico", "Height datum", "Référence altimétrique"), ra.hoehenname()), INK, false);
    zeile(d, format!("{}: {}", f.t("Planstand", "Stato del piano", "Plan state", "État du plan"), stand::kurz(l)), INK, false);
    if !abstecken {
        if l.planung.is_some() {
            zeile(d, f.t("Höhen: Planung (Bestand)", "Quote: progetto (stato)", "Levels: proposed (existing)", "Niveaux: projet (existant)").into(), INK, false);
            zeile(d, f.t("Höhenlinien Planung", "Curve di livello di progetto", "Proposed contours", "Courbes de niveau projetées").into(), PLANUNG, false);
        }
        zeile(d, f.t("Höhenlinien Bestand", "Curve di livello esistenti", "Existing contours", "Courbes de niveau existantes").into(), BESTAND, false);
        for m in l.mengen.iter().filter(|m| m.teil == stand::GELAENDE) {
            let t = m.menge.map_or(f.hoehe(None, 1), |v| format!("{} {}", f.zahl(v, 1), m.einheit));
            zeile(d, format!("{}: {t}", m.name), INK, false);
        }
        return;
    }
    let hoehe_gilt = f.t("Höhen der Gebäude: Fußboden EG", "Quote edifici: pavimento PT", "Building levels: ground floor", "Niveaux bâtiments: plancher RDC");
    zeile(d, hoehe_gilt.into(), INK, false);
    // Koordinaten neben dem Plan, in Spalten so hoch wie er selbst.
    let oben = y + 3.;
    let je = (((r.bottom() - oben) / 3.2) as usize).max(20);
    for (i, p) in l.punkte.iter().take(TABELLE).enumerate() {
        let x = x + (i / je) as f32 * 72.;
        if i % je == 0 {
            for (dx, t, a) in [
                (0., f.t("Punkt", "Punto", "Point", "Point"), -1),
                (36., f.t("Ost", "Est", "East", "Est"), 1),
                (55., f.t("Nord", "Nord", "North", "Nord"), 1),
                (68., f.t("Höhe", "Quota", "Level", "Niveau"), 1),
            ] {
                z.bild.text(x + dx, oben, t, 2., SUB, true, a);
            }
        }
        let yy = oben + 3.6 + (i % je) as f32 * 3.2;
        let [e, n] = ra.gitter(p.ort);
        for (dx, t, a) in [(0., p.nummer.clone(), -1), (36., f.zahl(e, 3), 1), (55., f.zahl(n, 3), 1), (68., f.hoehe(p.hoehe, 3), 1)] {
            z.bild.text(x + dx, yy, t, 2., INK, false, a);
        }
    }
    if l.punkte.len() > TABELLE {
        z.offen.push(format!("Weitere {} Punkte stehen in der Punktliste.", l.punkte.len() - TABELLE));
    }
}

/// Stationen für die Tabelle unter einem Profil: Knicke mit Abstand auf dem
/// Papier, Anfang und Ende immer.
fn marken(f: &Feder<'_>, zuege: &[&Zuege], lang: f64) -> Vec<f64> {
    const WEIT: f32 = 11.;
    let mut alle: Vec<f64> = zuege.iter().flat_map(|z| z.iter().flatten().map(|p| p[0])).filter(|s| *s > 0. && *s < lang).collect();
    alle.sort_by(f64::total_cmp);
    let mut out = vec![0.];
    for s in alle {
        if f.mm(s - out[out.len() - 1]) >= WEIT && f.mm(lang - s) >= WEIT {
            out.push(s);
        }
    }
    out.push(lang);
    out
}
struct Profilbild {
    sohle: f64,
}
impl Profilbild {
    fn neu(hoehen: impl Iterator<Item = f64>) -> Self {
        let tief = hoehen.fold(f64::INFINITY, f64::min);
        Self { sohle: if tief.is_finite() { (tief - 1.).floor() } else { 0. } }
    }
    fn at(&self, f: &Feder<'_>, s: f64, z: f64) -> Pos2 {
        pos2(f.mm(s), -f.mm(z - self.sohle))
    }
    fn zug(&self, f: &Feder<'_>, d: &mut Drawing, z: &Zuege, c: u32, w: f32) {
        for z in z {
            d.path(z.iter().map(|p| self.at(f, p[0], p[1])).collect::<Vec<_>>(), c, w);
        }
    }
    /// Zeilen mit Werten je Station unter dem Profil.
    fn band(&self, f: &Feder<'_>, d: &mut Drawing, marken: &[f64], zeilen: &[(&str, u32, &dyn Fn(f64) -> String)]) {
        let (links, rechts) = (-34., f.mm(marken[marken.len() - 1]));
        d.line(pos2(0., 0.), pos2(rechts, 0.), 0.2, INK);
        d.text(links, 0., format!("{} m", f.zahl(self.sohle, 2)), 2.2, INK, true, -1);
        for (i, (titel, c, wert)) in zeilen.iter().enumerate() {
            let y = 5. + i as f32 * 4.4;
            d.text(links, y, *titel, 2.1, *c, false, -1);
            for &s in marken {
                d.text(f.mm(s), y, wert(s), 1.9, *c, false, 0);
            }
            d.line(pos2(links, y + 2.2), pos2(rechts + 5., y + 2.2), 0.08, FEIN);
        }
        for &s in marken {
            d.line(pos2(f.mm(s), 0.), pos2(f.mm(s), 2.2), 0.13, SUB);
        }
    }
}

/// Fläche zwischen zwei Profilen, nach Abtrag und Auftrag getrennt.
fn fuellen(f: &Feder<'_>, b: &Profilbild, d: &mut Drawing, alt: &Zuege, neu: &Zuege) {
    let mut s: Vec<f64> = alt.iter().chain(neu).flatten().map(|p| p[0]).collect();
    s.sort_by(f64::total_cmp);
    s.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    for w in s.windows(2) {
        let lang = w[1] - w[0];
        let an = |u: f64| hoehe(alt, w[0] + lang * u).zip(hoehe(neu, w[0] + lang * u));
        let (Some(p), Some(q)) = (an(0.25), an(0.75)) else { continue };
        let ende = |x: f64, y: f64| [1.5 * x - 0.5 * y, 1.5 * y - 0.5 * x];
        let ([a0, a1], [n0, n1]) = (ende(p.0, q.0), ende(p.1, q.1));
        let (u, v) = (n0 - a0, n1 - a1);
        let mut teile = vec![];
        if u * v < 0. {
            let t = u / (u - v);
            let (x, h) = (w[0] + lang * t, a0 + (a1 - a0) * t);
            teile.push((vec![(w[0], a0), (x, h), (w[0], n0)], u));
            teile.push((vec![(x, h), (w[1], a1), (w[1], n1)], v));
        } else if u.abs().max(v.abs()) > 1e-6 {
            teile.push((vec![(w[0], a0), (w[1], a1), (w[1], n1), (w[0], n0)], u + v));
        }
        for (r, art) in teile {
            let r: Vec<Pos2> = r.into_iter().map(|(s, z)| b.at(f, s, z)).collect();
            d.path(r, if art < 0. { ABTRAG } else { AUFTRAG }, 0.);
        }
    }
}

fn gelaendeschnitt(f: &Feder<'_>, l: &Lagebild, s: &Schnitt) -> Zeichnung {
    let mut z = Zeichnung::default();
    let leer = Zuege::new();
    let planung = s.planung.as_ref().unwrap_or(&leer);
    let koten = s.querungen.iter().filter_map(|q| q.kote.map(|k| k.z));
    let b = Profilbild::neu(s.bestand.iter().chain(planung).flatten().map(|p| p[1]).chain(koten));
    let d = &mut z.bild;
    fuellen(f, &b, d, &s.bestand, planung);
    // Das Gebäude steht als Umriss auf seinem Fußboden, die Höhe ist abgebrochen.
    for ([von, bis], k) in &s.gebaeude {
        let Some(h) = l.gebaeude.iter().find(|g| g.kennung == *k).and_then(|g| g.fussboden) else { continue };
        let (p, q) = (b.at(f, *von, h), b.at(f, *bis, h));
        let auf = vec2(0., -f.mm(2.5));
        d.path([p + auf, p, q, q + auf], INK, 0.35);
        d.text((p.x + q.x) / 2., p.y - 3., format!("{k} · FFB EG {} m", f.zahl(h, 3)), 2.2, INK, true, 0);
    }
    b.zug(f, d, &s.bestand, BESTAND, 0.25);
    b.zug(f, d, planung, PLANUNG, 0.45);
    for q in &s.querungen {
        match q.kote {
            Some(k) => {
                let p = b.at(f, q.station, k.z);
                d.circle(p, 0.9, q.farbe, 0.3);
                d.text(p.x + 2., p.y, format!("{} · {} {}", q.kennung, k.bezug, f.zahl(k.z, 2)), 1.9, q.farbe, false, -1);
            }
            None => z.offen.push(format!("{} quert bei {} m, ihre Höhe ist offen.", q.kennung, f.zahl(q.station, 2))),
        }
    }
    let m = marken(f, &[&s.bestand, planung], s.laenge());
    let station = |s: f64| f.zahl(s, 2);
    let alt = |x: f64| f.hoehe(hoehe(&s.bestand, x), 2);
    let neu = |x: f64| f.hoehe(hoehe(planung, x), 2);
    let diff = |x: f64| f.hoehe(hoehe(planung, x).zip(hoehe(&s.bestand, x)).map(|(n, a)| n - a), 2);
    let mut zeilen: Vec<(&str, u32, &dyn Fn(f64) -> String)> = vec![
        (f.t("Station m", "Progressiva m", "Chainage m", "Abscisse m"), INK, &station),
        (f.t("Bestand", "Stato di fatto", "Existing", "Existant"), BESTAND, &alt),
    ];
    if s.planung.is_some() {
        zeilen.push((f.t("Planung", "Progetto", "Proposed", "Projet"), PLANUNG, &neu));
        zeilen.push((f.t("Unterschied", "Differenza", "Difference", "Différence"), INK, &diff));
    }
    b.band(f, d, &m, &zeilen);
    if let Some([ab, auf]) = s.flaechen {
        let y = 5. + zeilen.len() as f32 * 4.4 + 2.;
        let t = format!(
            "{} {} m²  ·  {} {} m²",
            f.t("Abtrag", "Sterro", "Cut", "Déblai"),
            f.zahl(ab, 2),
            f.t("Auftrag", "Riporto", "Fill", "Remblai"),
            f.zahl(auf, 2)
        );
        d.text(-34., y, t, 2.4, INK, true, -1);
    } else {
        z.offen.push("Eine Geländeplanung fehlt. Der Schnitt zeigt den Bestand.".into());
    }
    if s.luecken {
        z.offen.push("Das Gelände ist nicht auf der ganzen Schnittlänge aufgenommen.".into());
    }
    z
}

fn laengsprofil(f: &Feder<'_>, l: &Lagebild, i: usize) -> Zeichnung {
    let mut z = Zeichnung::default();
    let w = &l.wege[i];
    let achse: Zuege = vec![w.gradiente.clone()];
    let leer = Zuege::new();
    let bestand = l.wegbestand.get(i).unwrap_or(&leer);
    let b = Profilbild::neu(bestand.iter().chain(&achse).flatten().map(|p| p[1]));
    let d = &mut z.bild;
    b.zug(f, d, bestand, BESTAND, 0.25);
    b.zug(f, d, &achse, PLANUNG, 0.45);
    for g in w.gradiente.windows(2) {
        let lang = g[1][0] - g[0][0];
        if f.mm(lang) > 14. {
            let p = b.at(f, (g[0][0] + g[1][0]) / 2., (g[0][1] + g[1][1]) / 2.);
            d.text(p.x, p.y - 3., format!("{} %", f.zahl((g[1][1] - g[0][1]) / lang * 100., 2)), 2.1, PLANUNG, true, 0);
        }
    }
    let m = marken(f, &[bestand, &achse], w.laenge);
    // Ränder zwischen zwei Querschnitten geradlinig.
    let rand = |x: f64, links: bool| {
        let v: Zuege = vec![w.querschnitte.iter().map(|q| [q.station, if links { q.links[2] } else { q.rechts[2] }]).collect()];
        f.hoehe(hoehe(&v, x), 2)
    };
    let station = |s: f64| f.zahl(s, 2);
    let alt = |x: f64| f.hoehe(hoehe(bestand, x), 2);
    let neu = |x: f64| f.hoehe(hoehe(&achse, x), 2);
    let (li, re) = (|x: f64| rand(x, true), |x: f64| rand(x, false));
    b.band(
        f,
        d,
        &m,
        &[
            (f.t("Station m", "Progressiva m", "Chainage m", "Abscisse m"), INK, &station),
            (f.t("Bestand Achse", "Stato asse", "Existing axis", "Existant axe"), BESTAND, &alt),
            (f.t("Achse", "Asse", "Centre line", "Axe"), PLANUNG, &neu),
            (f.t("Rand links", "Bordo sinistro", "Left edge", "Bord gauche"), INK, &li),
            (f.t("Rand rechts", "Bordo destro", "Right edge", "Bord droit"), INK, &re),
        ],
    );
    z
}

/// Setzt eine Zeichnung mit Titel auf das kleinste Blatt, auf das sie im
/// größten passenden Maßstab geht.
fn seite(meta: &Meta, l: &Lagebild, titel: &str, massstaebe: &[u32], zeichnen: impl Fn(&Feder<'_>) -> Zeichnung) -> R<Page> {
    const RAND: f32 = 12.;
    const FUSS: f32 = 30.;
    for &(w, h) in &SIZES {
        for &massstab in massstaebe {
            let z = zeichnen(&Feder { massstab, zahlen: meta.lang, meta });
            let r = z.bild.bounds();
            let platz = vec2(w - 2. * RAND, h - 2. * RAND - FUSS);
            if r.width() > platz.x || r.height() > platz.y {
                continue;
            }
            let mut d = z.bild;
            d.translate(pos2(w / 2., RAND + platz.y / 2.) - r.center());
            // Marken der Schnitte. Im Planbuch setzt sie das Verweiszeichen.
            for v in &z.verweise {
                let p = v.ort + (pos2(w / 2., RAND + platz.y / 2.) - r.center());
                if let Some(m) = &v.marke {
                    d.text(p.x, p.y, m.clone(), 3.2, PUNKT, true, 0);
                }
            }
            d.border(Rect::from_min_max(pos2(RAND / 2., RAND / 2.), pos2(w - RAND / 2., h - RAND / 2.)), INK, 0.25);
            let y = h - RAND - FUSS + 6.;
            d.line(pos2(RAND / 2., y - 4.), pos2(w - RAND / 2., y - 4.), 0.25, INK);
            d.field(RAND, y + 1., titel, 4.2, w * 0.45, true);
            d.field(RAND, y + 7., &format!("{} · 1:{massstab} · {}", meta.project, meta.date), 2.8, w * 0.45, false);
            let bezug = format!("{} · {} · {}", l.rahmen.lage, l.rahmen.hoehenname(), stand::kurz(l));
            d.field(RAND, y + 12., &bezug, 2.6, w * 0.45, false);
            // Offenes steht auf jedem Blatt, auch gekürzt noch mit der Anzahl.
            let platz = 6;
            for (i, t) in z.offen.iter().take(platz).enumerate() {
                d.field(w * 0.5, y + i as f32 * 3.6, t, 2.5, w * 0.5 - RAND, false);
            }
            if z.offen.len() > platz {
                d.field(w * 0.5, y + platz as f32 * 3.6, &format!("Und {} weitere offene Punkte.", z.offen.len() - platz), 2.5, w * 0.4, false);
            }
            return Ok(Page { w, h, d });
        }
    }
    Err(format!("„{titel}“ passt auch auf A1 in keinen Maßstab. Im Planbuch einen Ausschnitt anlegen."))
}
/// Eine Seite der eigenen Ausgabe, zugleich die Vorschau im Fenster.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Ansicht {
    #[default]
    Aussen,
    Abstecken,
    /// Geländeschnitt nach Namen, ein Weg mit seinem Längsprofil.
    Schnitt(String),
}
impl Ansicht {
    pub(crate) fn alle(l: &Lagebild) -> Vec<Self> {
        let schnitte = l.schnitte.iter().map(|s| Self::Schnitt(s.name.clone()));
        let wege = l.wege.iter().map(|w| Self::Schnitt(format!("{LAENGS}{}", w.name)));
        [Self::Aussen, Self::Abstecken].into_iter().chain(schnitte).chain(wege).collect()
    }
    fn art(&self) -> (&'static Blattart, &str) {
        match self {
            Self::Aussen => (&AUSSENANLAGEN, ""),
            Self::Abstecken => (&ABSTECKPLAN, ""),
            Self::Schnitt(o) => (&GELAENDESCHNITT, o),
        }
    }
    pub(crate) fn titel(&self, meta: &Meta) -> String {
        let (art, objekt) = self.art();
        (art.titel)(meta, &Book::default(), objekt)
    }
    pub(crate) fn seite(&self, meta: &Meta, l: &Lagebild) -> R<Page> {
        if l.bestand.is_none() {
            return Err("Für die Pläne fehlt die Geländeaufnahme.".into());
        }
        let (art, objekt) = self.art();
        let titel = self.titel(meta);
        match self {
            Self::Aussen => seite(meta, l, &titel, art.massstaebe, |f| lage(f, l, false)),
            Self::Abstecken => {
                l.ausgabe_pruefen()?;
                seite(meta, l, &titel, art.massstaebe, |f| lage(f, l, true))
            }
            Self::Schnitt(_) => {
                if let Some(n) = objekt.strip_prefix(LAENGS) {
                    let i = l.wege.iter().position(|w| w.name == n).ok_or_else(|| format!("Der Weg „{n}“ ist nicht mehr vorhanden."))?;
                    return seite(meta, l, &titel, art.massstaebe, |f| laengsprofil(f, l, i));
                }
                let s = l.schnitte.iter().find(|s| s.name == objekt).ok_or_else(|| format!("Der Schnitt „{objekt}“ ist nicht mehr vorhanden."))?;
                seite(meta, l, &titel, art.massstaebe, |f| gelaendeschnitt(f, l, s))
            }
        }
    }
}
/// Außenanlagen, Absteckplan, alle Geländeschnitte und Längsprofile.
pub(super) fn pdf(meta: &Meta, l: &Lagebild) -> R<Vec<u8>> {
    l.ausgabe_pruefen()?;
    document(Ansicht::alle(l).iter().map(|a| a.seite(meta, l)).collect::<R<Vec<_>>>()?)
}
