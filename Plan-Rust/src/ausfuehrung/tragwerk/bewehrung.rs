//! Bewehrungsplan eines Bauteils.
//!
//! Alle Stäbe der gezeigten Lage stehen als feine Linien an ihrem Ort. Je
//! Position ist ein Stab kräftig gezeichnet, quer dazu die Strecke, über die
//! sie verlegt ist. Daneben stehen Stückzahl, Durchmesser, Abstand und Länge.
//! Decken und Fundamente haben ein Blatt für die untere und eines für die
//! obere Lage.
use super::fachstand::{lesen, Lesung};
use super::schnitt;
use super::stahl::{self, bauteilname, durchmesser, je_durchmesser, kg, lagentitel, nummer, Zeile, OFFEN};
use super::tabelle::{tabelle, text, vermerk, zahl};
use super::{befunde, kette, strichlegende, ZEILEN};
use crate::{
    ausfuehrung::{
        mass::{klartext, mm, ordnen, Kette, KETTENABSTAND},
        stift::{schrift, umriss, Strichart, Stift, ANGABE, GRAU, RAUMNAME, TINTE},
        Stil,
    },
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Pt},
    planblatt::{width, Drawing},
    planbuch::{
        blattangaben::{self, Blattangaben, Grundriss, Legende},
        blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
    },
    stuetze::{Hoehen, Schraffur},
    text::schild::Abbildung,
};
use ::tragwerk::bewehrung::{angaben::Angaben, bild::Lage, Bereich, Koerper};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const NAME: &str = "bewehrungsplan";
pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "BW",
    massstaebe: &[20, 25, 50, 100],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: true,
};

/// Welche Lagen ein Blatt zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wahl {
    Unten,
    Oben,
    Alle,
}
impl Wahl {
    fn zeigt(self, l: Lage) -> bool {
        let unten = matches!(l, Lage::MinusX | Lage::MinusY);
        match self {
            Self::Unten => unten,
            Self::Oben => !unten,
            Self::Alle => true,
        }
    }
}
/// Kennung des Bauteils und Lage aus dem Objekt des Blatts.
fn gegenstand(objekt: &str) -> (&str, Wahl) {
    match objekt.rsplit_once('|') {
        Some((k, "unten")) => (k, Wahl::Unten),
        Some((k, "oben")) => (k, Wahl::Oben),
        _ => (objekt, Wahl::Alle),
    }
}

fn titel(m: &Meta, b: &Book, objekt: &str) -> String {
    let (key, wahl) = gegenstand(objekt);
    let art = m.t("Bewehrungsplan", "Pianta dell’armatura", "Reinforcement plan", "Plan de ferraillage");
    let lage = match wahl {
        Wahl::Unten => m.t(", untere Lage", ", strato inferiore", ", bottom layer", ", nappe inférieure"),
        Wahl::Oben => m.t(", obere Lage", ", strato superiore", ", top layer", ", nappe supérieure"),
        Wahl::Alle => "",
    };
    format!("{art} · {}{lage}", bauteilname(b, key))
}

/// Liegende Fläche mit unterer und oberer Lage.
fn liegt(a: &Angaben) -> bool {
    matches!(a.bereich, Bereich::Flaechen | Bereich::Fundamente) && !a.wand
}
fn massstab(k: Option<&Koerper>, bereich: Bereich) -> u32 {
    let Some(k) = k else { return 50 };
    let p = || k.umriss_mm.iter().flatten();
    let weite = |i: usize| {
        let (lo, hi) = p().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q[i]), b.max(q[i])));
        hi - lo
    };
    match bereich {
        Bereich::Traeger | Bereich::Stuetzen if k.bis_mm - k.von_mm <= 8000. => 25,
        Bereich::Traeger | Bereich::Stuetzen => 50,
        _ if weite(0).max(weite(1)) <= 3000. => 25,
        _ if weite(0).max(weite(1)) <= 20_000. => 50,
        _ => 100,
    }
}

fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    let l = lesen(doc, b);
    let mut out = Vec::new();
    let mut da = BTreeSet::new();
    let neu = |out: &mut Vec<Angebot>, key: &str, liegt: bool, massstab: u32, im_satz: bool| {
        let lagen: &[&str] = if liegt { &["|unten", "|oben"] } else { &[""] };
        out.extend(lagen.iter().map(|x| Angebot { objekt: format!("{key}{x}"), massstab, im_satz }));
    };
    if let Some(a) = &l.auszug {
        let staebe = a.bewehrung.as_ref().map_or(&[][..], |b| &b.staebe[..]);
        for g in &a.angaben {
            if da.insert(g.bauteil.clone()) {
                let stahl = staebe.iter().any(|s| s.bauteil == g.bauteil);
                neu(&mut out, &g.bauteil, liegt(g), massstab(g.koerper.as_ref(), g.bereich), stahl);
            }
        }
        // Pfahlköpfe, Zugbänder und Spannglieder nennen keinen Betonkörper.
        for s in staebe {
            if da.insert(s.bauteil.clone()) {
                neu(&mut out, &s.bauteil, false, 50, true);
            }
        }
    }
    for (key, bereich, k) in ohne_entwurf(b) {
        if da.insert(key.clone()) {
            neu(&mut out, &key, false, massstab(Some(&k), bereich), false);
        }
    }
    out
}

/// Betonkörper aus dem Modell für Bauteile ohne Bewehrungsentwurf. Wände
/// stehen nur auf einem Blatt, wenn sie einen Entwurf haben.
fn ohne_entwurf(b: &Book) -> Vec<(String, Bereich, Koerper)> {
    let mut out = Vec::new();
    let ring = |r: &[Pt], o: Pt| r.iter().map(|p| [(p.x - o.x) * 1000., (p.y - o.y) * 1000.]).collect::<Vec<_>>();
    let gerade = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    if let Some(h) = &b.house {
        let platten = h.levels.iter().enumerate().map(|(i, l)| (b.identity.key(&format!("slab/{i}")), &l.plate, Some(i)));
        for (key, p, ix) in platten.chain([(b.identity.key("roof-slab"), &h.roof, None)]) {
            let Some(&o) = p.outline.first().filter(|_| p.holz.is_none() && p.outline.len() > 2) else { continue };
            let mut umriss_mm = vec![ring(&p.outline, o)];
            if let Some(i) = ix {
                umriss_mm.extend(crate::platte::balken::im_geschoss(h, b, i).iter().map(|l| ring(l, o)));
            }
            let ursprung_m = [o.x, o.y, 0.];
            let k = Koerper { ursprung_m, achsen: gerade, umriss_mm, von_mm: -p.slab * 500., bis_mm: p.slab * 500. };
            out.push((key, Bereich::Flaechen, k));
        }
    }
    let beton = |s: &str| crate::stuetze::stoff(s).is_some_and(|s| s.schraffur == Schraffur::Beton);
    let h = Hoehen::aus(b);
    for s in b.tragwerk.stuetzen.values().filter(|s| beton(&s.stoff)) {
        let (sin, cos) = s.drehung.to_radians().sin_cos();
        let k = Koerper {
            ursprung_m: [s.fuss.x, s.fuss.y, s.z(&h).0],
            achsen: [[cos, sin, 0.], [-sin, cos, 0.], [0., 0., 1.]],
            umriss_mm: vec![s.querschnitt.kontur_lokal().iter().map(|p| [p.x * 1000., p.y * 1000.]).collect()],
            von_mm: 0.,
            bis_mm: s.laenge(&h) * 1000.,
        };
        out.push((format!("stuetze/{}", s.id), Bereich::Stuetzen, k));
    }
    for t in b.tragwerk.traeger.values().filter(|t| beton(&t.stoff) && t.laenge() > 1e-6) {
        let r = (t.b - t.a) * (1. / t.laenge());
        let (halb, hoch) = (t.querschnitt.breite() * 500., t.querschnitt.tiefe() * 1000.);
        let k = Koerper {
            ursprung_m: [t.a.x, t.a.y, t.z(&h).0],
            achsen: [[-r.y, r.x, 0.], [0., 0., 1.], [r.x, r.y, 0.]],
            umriss_mm: vec![vec![[-halb, 0.], [halb, 0.], [halb, hoch], [-halb, hoch]]],
            von_mm: 0.,
            bis_mm: t.laenge() * 1000.,
        };
        out.push((format!("traeger/{}", t.id), Bereich::Traeger, k));
    }
    out
}

/// Blickrichtung: Decken und Fundamente von oben mit Norden wie im Grundriss,
/// Wände, Träger und Stützen von der Seite.
struct Blick {
    ursprung: [f64; 3],
    rechts: [f64; 3],
    hoch: [f64; 3],
}
impl Blick {
    fn neu(bereich: Bereich, wand: bool, k: Option<&Koerper>, ersatz: [f64; 3]) -> Self {
        let grundriss = |ursprung| Self { ursprung, rechts: [1., 0., 0.], hoch: [0., 1., 0.] };
        let Some(k) = k else { return grundriss(ersatz) };
        let aufrecht = |a: [f64; 3]| if a[2] < -1e-9 { a.map(|x| -x) } else { a };
        let [x, y, z] = k.achsen;
        match bereich {
            Bereich::Stuetzen => Self { ursprung: k.ursprung_m, rechts: x, hoch: aufrecht(z) },
            Bereich::Traeger => Self { ursprung: k.ursprung_m, rechts: z, hoch: aufrecht(y) },
            _ if wand && x[2].abs() > y[2].abs() => Self { ursprung: k.ursprung_m, rechts: y, hoch: aufrecht(x) },
            _ if wand => Self { ursprung: k.ursprung_m, rechts: x, hoch: aufrecht(y) },
            _ => grundriss(k.ursprung_m),
        }
    }
    /// Punkt in Metern, y nach oben.
    fn flach(&self, p: [f64; 3]) -> [f64; 2] {
        [self.rechts, self.hoch].map(|a| (0..3).map(|i| (p[i] - self.ursprung[i]) * a[i]).sum())
    }
}

/// Umrisse in der Ansicht in Metern.
fn umrisse(k: &Koerper, bereich: Bereich, blick: &Blick) -> Vec<Vec<[f64; 2]>> {
    if !matches!(bereich, Bereich::Traeger | Bereich::Stuetzen) {
        return k
            .umriss_mm
            .iter()
            .map(|r| r.iter().map(|p| blick.flach(k.ort([p[0], p[1], 0.]))).collect())
            .collect();
    }
    let ecken = k.umriss_mm.iter().flatten().flat_map(|p| [k.von_mm, k.bis_mm].map(|z| blick.flach(k.ort([p[0], p[1], z]))));
    let [mut lo, mut hi] = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for p in ecken {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    vec![vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]]]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Richtung {
    Waagrecht,
    Senkrecht,
    Punkt,
}
/// Ein Stab in der Ansicht in Papiermillimetern.
struct Strich {
    zuege: Vec<Vec<Pos2>>,
    feld: Rect,
    richtung: Richtung,
}
impl Strich {
    fn neu(zuege: Vec<Vec<Pos2>>) -> Option<Self> {
        let mut feld = Rect::NOTHING;
        zuege.iter().flatten().for_each(|p| feld.extend_with(*p));
        let g = feld.size();
        let richtung = match () {
            _ if !feld.is_finite() => return None,
            _ if g.x.max(g.y) < 0.8 => Richtung::Punkt,
            _ if g.x >= g.y => Richtung::Waagrecht,
            _ => Richtung::Senkrecht,
        };
        Some(Self { zuege, feld, richtung })
    }
    fn zeichnen(&self, d: &mut Drawing, breite: f32, farbe: u32) {
        if self.richtung == Richtung::Punkt {
            d.circle(self.feld.center(), breite.max(0.4), farbe, 0.);
            return;
        }
        for z in self.zuege.iter().filter(|z| z.len() > 1) {
            d.path(z.clone(), farbe, breite);
        }
    }
    fn quer(&self) -> f32 {
        let m = self.feld.center();
        if self.richtung == Richtung::Senkrecht { m.x } else { m.y }
    }
}

/// Angaben neben einer Position, zum Beispiel `28 Ø 10, Abstand 14,5 cm`.
fn stababstand(z: &Zeile<'_>, angaben: &[&Angaben], stil: &Stil) -> Option<String> {
    let lage = z.lage()?;
    let a = angaben.iter().find(|a| a.teil == z.position.teil);
    let verlegt = a.and_then(|a| a.abstand_mm.iter().find(|(l, _)| *l == lage)).map(|(_, s)| *s);
    let m = |s: f64| klartext(mm(s / 1000.), stil);
    if let Some(s) = verlegt {
        return Some(m(s));
    }
    if lage == Lage::Laengs {
        return None;
    }
    let (von, bis) = z.gemessener_abstand()?;
    Some(if bis - von < 1. { m(bis) } else { format!("{} bis {}", m(von), m(bis)) })
}
fn laenge(z: &Zeile<'_>, stil: &Stil) -> String {
    z.position.laenge_mm.map_or_else(|| OFFEN.into(), |l| klartext(mm(l / 1000.), stil))
}

struct Schild {
    /// Stelle am Stab, an der die Bezugslinie beginnt.
    anker: Pos2,
    nr: String,
    zeilen: [String; 2],
}
/// Setzt Schilder in einer Reihe rechts (`Waagrecht`) oder über dem Bauteil.
fn schilder(d: &mut Drawing, stil: &Stil, r: Rect, mut liste: Vec<Schild>, richtung: Richtung) {
    const REIHE: f32 = 9.;
    let rechts = richtung != Richtung::Senkrecht;
    let ort = |p: Pos2| if rechts { p.y } else { p.x };
    liste.sort_by(|a, b| ort(a.anker).total_cmp(&ort(b.anker)));
    let mut reihe = f32::NEG_INFINITY;
    let mut orte = Vec::new();
    for s in &liste {
        reihe = ort(s.anker).max(reihe + REIHE);
        orte.push(reihe);
    }
    // Rutscht die Reihe über das Ende hinaus, rückt sie als Ganzes zurück.
    let ende = if rechts { r.bottom() } else { r.right() };
    let ueber = (reihe - ende).max(0.) * 0.5;
    let fein = Stift::Mass.mm(stil.massstab);
    for (s, o) in liste.into_iter().zip(orte) {
        let von = d.marks.len();
        let o = o - ueber;
        // `u` läuft vom Bauteil weg, `winkel` ist die Schreibrichtung.
        let (fuss, u, winkel) = if rechts {
            (pos2(r.right() + 10., o), vec2(1., 0.), 0.)
        } else {
            (pos2(o, r.top() - 10.), vec2(0., -1.), -std::f32::consts::FRAC_PI_2)
        };
        let rand = if rechts { pos2(r.right() + 3., s.anker.y) } else { pos2(s.anker.x, r.top() - 3.) };
        d.path(vec![s.anker, rand, fuss], TINTE, fein);
        let halb = (width(&s.nr, ANGABE, true) * 0.5 + 1.2).max(2.8);
        let mitte = fuss + u * halb;
        if halb <= 2.8 {
            d.circle(mitte, halb, TINTE, Stift::Ansicht.mm(stil.massstab));
        } else {
            let g = if rechts { vec2(halb, 2.8) } else { vec2(2.8, halb) };
            d.border(Rect::from_center_size(mitte, g * 2.), TINTE, Stift::Ansicht.mm(stil.massstab));
        }
        schrift(d, mitte, s.nr, ANGABE, true, winkel);
        let quer = if rechts { vec2(0., 1.) } else { vec2(1., 0.) };
        for (i, t) in s.zeilen.into_iter().enumerate() {
            let m = fuss + u * (2. * halb + 1.5 + width(&t, ANGABE, false) * 0.5) + quer * (i as f32 * 3.4 - 1.7);
            schrift(d, m, t, ANGABE, false, winkel);
        }
        d.feststellen(von);
    }
}

/// Alles, was das Blatt zu einem Bauteil weiß.
struct Inhalt<'a> {
    bereich: Bereich,
    wand: bool,
    koerper: Option<Koerper>,
    angaben: Vec<&'a Angaben>,
    zeilen: Vec<Zeile<'a>>,
}
fn inhalt<'a>(l: &'a Lesung, b: &Book, bauteil: &str) -> Option<Inhalt<'a>> {
    let a = l.auszug.as_ref();
    let angaben: Vec<&Angaben> = a.map_or(&[][..], |a| &a.angaben[..]).iter().filter(|g| g.bauteil == bauteil).collect();
    let zeilen = a.and_then(|a| a.bewehrung.as_ref()).map_or_else(Vec::new, |b| stahl::zeilen(b, bauteil));
    if let Some(g) = angaben.first() {
        let (bereich, wand, koerper) = (g.bereich, g.wand, g.koerper.clone());
        return Some(Inhalt { bereich, wand, koerper, angaben, zeilen });
    }
    let modell = ohne_entwurf(b).into_iter().find(|(k, ..)| k == bauteil);
    if let Some((_, bereich, k)) = modell {
        return Some(Inhalt { bereich, wand: false, koerper: Some(k), angaben, zeilen });
    }
    let bereich = zeilen.first()?.position.bereich;
    Some(Inhalt { bereich, wand: false, koerper: None, angaben, zeilen })
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let stil = Stil::aus(v);
    let (bauteil, wahl) = gegenstand(v.objekt);
    let l = lesen(v.doc, v.book);
    let sperre = l.ohne_bewehrung(bauteil);
    let Some(i) = inhalt(&l, v.book, bauteil) else {
        return Err(sperre.into_iter().next().unwrap_or_else(|| "Dieses Bauteil gibt es im Modell nicht mehr.".into()));
    };
    let gezeigt: Vec<&Zeile> = i.zeilen.iter().filter(|z| z.lage().is_some_and(|l| wahl.zeigt(l))).collect();
    let mut z = Zeichnung::default();
    let mut offen = BTreeSet::new();
    let (d, a) = (&mut z.bild, &mut z.angaben);
    a.legende = legende(&stil, !gezeigt.is_empty());

    // Ansicht mit Beton und Stäben.
    let erster = i.zeilen.iter().flat_map(|z| &z.staebe).flat_map(|s| s.achsen_m.iter().flatten()).next();
    let blick = Blick::neu(i.bereich, i.wand, i.koerper.as_ref(), erster.copied().unwrap_or_default());
    let papier = |p: [f64; 2]| pos2(stil.mm(p[0]), -stil.mm(p[1]));
    let beton = i.koerper.as_ref().map(|k| umrisse(k, i.bereich, &blick)).unwrap_or_default();
    let mut feld = Rect::NOTHING;
    for ring in &beton {
        let p: Vec<Pos2> = ring.iter().map(|p| papier(*p)).collect();
        p.iter().for_each(|p| feld.extend_with(*p));
        umriss(d, &p, Strichart::Voll, Stift::Schnitt.mm(stil.massstab), TINTE);
    }
    let striche: Vec<(&Zeile, Vec<Strich>)> = gezeigt
        .iter()
        .map(|z| {
            let bild = |s: &&::tragwerk::bewehrung::schnittstelle::Stab| {
                Strich::neu(s.achsen_m.iter().map(|zug| zug.iter().map(|p| papier(blick.flach(*p))).collect()).collect())
            };
            (*z, z.staebe.iter().filter_map(bild).collect())
        })
        .collect();
    for s in striche.iter().flat_map(|(_, s)| s) {
        feld = feld.union(s.feld);
        s.zeichnen(d, Stift::Fein.mm(stil.massstab), GRAU);
    }
    if !feld.is_finite() {
        return Err("Zu diesem Bauteil fehlen Umriss und Stablage.".into());
    }
    let (rechts, oben) = positionen(d, &stil, &striche, &i, &mut offen);
    schilder(d, &stil, feld, rechts, Richtung::Waagrecht);
    schilder(d, &stil, feld, oben, Richtung::Senkrecht);
    masse(d, a, &stil, feld, &beton, &striche);
    if let Some((ebene, ring)) = decke(v.book, bauteil) {
        // Der Blick liegt genordet über dem Grundriss, um `ursprung` versetzt.
        let o = blick.ursprung;
        let abbildung = Abbildung { null: pos2(-stil.mm(o[0]), stil.mm(o[1])), je_m: vec2(stil.mm(1.), -stil.mm(1.)) };
        a.grundriss = Some(Grundriss { ebene, abbildung, raeume: false });
        a.bereich = Some(blattangaben::Bereich::Flaeche { ebene, ring });
    }

    // Rechts daneben Vermerk, Schnitt, Angaben und Liste.
    let mut ort = pos2(d.bounds().right() + 14., d.bounds().top());
    let spalte = 118.;
    if !sperre.is_empty() {
        befunde(a, &sperre, feld.center());
        let mut saetze = sperre.clone();
        saetze.push("Das Blatt zeigt nur den Beton. Überschlägige Werte ersetzen keine Bewehrung.".into());
        ort.y = vermerk(d, ort, spalte, "Kein Bewehrungsplan", &saetze).bottom() + 8.;
    } else {
        let vorbehalt = vorbehalte(&l, bauteil, &i.zeilen);
        if !vorbehalt.is_empty() {
            befunde(a, &vorbehalt, feld.center());
            ort.y = vermerk(d, ort, spalte, "Vorabzug, nicht für die Baustelle", &vorbehalt).bottom() + 8.;
        }
    }
    if let (Some(k), false) = (&i.koerper, i.zeilen.is_empty()) {
        let stab = matches!(i.bereich, Bereich::Traeger | Bereich::Stuetzen);
        let e = if stab { schnitt::quer_zum_stab(k) } else { schnitt::quer_zur_flaeche(k) };
        if let Some(e) = e {
            schnittlinie(d, &stil, k, &e, &blick, feld);
            let mut bild = Drawing::default();
            schnitt::zeichnen(&mut bild, a, &stil, Pos2::ZERO, k, &e, &i.zeilen, "1");
            let r = bild.bounds();
            anfuegen(d, bild, ort - r.min);
            ort.y += r.height() + 10.;
        }
    }
    let mut hinweise = BTreeSet::new();
    if gezeigt.len() > ZEILEN {
        hinweise.insert(format!("Die Liste hat {} Positionen und steht auf den Blättern der Biegeliste.", gezeigt.len()));
    }
    if wahl == Wahl::Unten && i.zeilen.iter().any(|z| z.lage().is_some_and(|l| matches!(l, Lage::Rand | Lage::Buegel))) {
        hinweise.insert("Randstäbe und Bügel stehen auf dem Blatt der oberen Lage.".into());
    }
    if let Some(b) = l.auszug.as_ref().and_then(|a| a.bewehrung.as_ref()) {
        let fremd: BTreeSet<&str> = b
            .staebe
            .iter()
            .filter(|s| s.partner.as_deref() == Some(bauteil) && s.bauteil != bauteil)
            .map(|s| s.bauteil.as_str())
            .collect();
        for f in fremd {
            hinweise.insert(format!("Anschlussstäbe stehen und zählen auf dem Blatt „{}“.", bauteilname(v.book, f)));
        }
    }
    ort.y = angabentabelle(d, ort, &i, &stil, hinweise, &mut offen).bottom() + 8.;
    if !gezeigt.is_empty() {
        stahlliste(d, ort, &gezeigt, &i, &stil, wahl);
    }
    z.offen = offen.into_iter().collect();
    Ok(z)
}

fn legende(stil: &Stil, staebe: bool) -> Vec<Legende> {
    let strich = |k: &str, t: &str, s: Stift, farbe| strichlegende(k, t, s.mm(stil.massstab), farbe, Strichart::Voll);
    let mut out = vec![strich("betonkante", "Betonkante", Stift::Schnitt, TINTE)];
    if staebe {
        out.push(strich("stab", "Verlegter Stab", Stift::Fein, GRAU));
        out.push(strich("position", "Stab der Position, quer dazu die Verlegung", Stift::Tragend, TINTE));
    }
    out
}
/// Geschoss unter der Platte und ihr Umriss, wenn das Bauteil eine Platte ist.
fn decke(b: &Book, key: &str) -> Option<(usize, Vec<Pt>)> {
    let h = b.house.as_ref()?;
    if b.identity.key("roof-slab") == key {
        return Some((h.levels.len().checked_sub(1)?, h.roof.outline.clone()));
    }
    let i = (0..h.levels.len()).find(|i| b.identity.key(&format!("slab/{i}")) == key)?;
    Some((i.saturating_sub(1), h.levels[i].plate.outline.clone()))
}

/// Hängt eine fertige Zeichnung um `weg` verschoben an.
pub(super) fn anfuegen(d: &mut Drawing, mut teil: Drawing, weg: Vec2) {
    teil.translate(weg);
    let n = d.marks.len();
    d.marks.append(&mut teil.marks);
    d.namen.extend(teil.namen.into_iter().map(|mut x| {
        x.von += n;
        x.bis += n;
        x.faden = x.faden.map(|f| f + n);
        x
    }));
}

fn vorbehalte(l: &Lesung, bauteil: &str, zeilen: &[Zeile<'_>]) -> Vec<String> {
    let mut out = Vec::new();
    if zeilen.iter().any(|z| !z.position.bestaetigt) {
        out.push("Die Eingaben zu dieser Bewehrung sind im Tragwerk nicht bestätigt.".to_owned());
    }
    if let Some(b) = l.auszug.as_ref().and_then(|a| a.bewehrung.as_ref()) {
        out.extend(b.hinweise_zu(bauteil).map(str::to_owned));
    }
    out.dedup();
    out
}

/// Zeichnet je Position den kräftigen Stab und die Verlegestrecke. Liefert die
/// Schilder rechts und über dem Bauteil.
fn positionen(
    d: &mut Drawing,
    stil: &Stil,
    striche: &[(&Zeile<'_>, Vec<Strich>)],
    i: &Inhalt<'_>,
    offen: &mut BTreeSet<String>,
) -> (Vec<Schild>, Vec<Schild>) {
    let (mut rechts, mut oben) = (Vec::new(), Vec::new());
    for (nr, (z, staebe)) in striche.iter().enumerate() {
        let mut folge: Vec<&Strich> = staebe.iter().collect();
        folge.sort_by(|a, b| a.quer().total_cmp(&b.quer()));
        // Ungerade Bruchteile halten die Bezugslinien der Lagen auseinander.
        let Some(s) = folge.get(folge.len() * (3 + nr % 3) / 8) else {
            offen.insert(format!("Stablage der Position {}", nummer(&z.position, &i.zeilen)));
            continue;
        };
        s.zeichnen(d, Stift::Tragend.mm(stil.massstab), TINTE);
        if folge.len() > 1 && s.richtung != Richtung::Punkt {
            let anteil = 0.24 + 0.09 * (nr % 5) as f32;
            let (von, bis) = (folge[0].quer(), folge[folge.len() - 1].quer());
            let stelle = |q: f32| match s.richtung {
                Richtung::Senkrecht => pos2(q, s.feld.top() + s.feld.height() * anteil),
                _ => pos2(s.feld.left() + s.feld.width() * anteil, q),
            };
            let u = if s.richtung == Richtung::Senkrecht { vec2(1., 0.) } else { vec2(0., 1.) };
            let (a, b) = (stelle(von), stelle(bis));
            let strich = Stift::Ansicht.mm(stil.massstab);
            d.line(a, b, strich, TINTE);
            for (p, u) in [(a, u), (b, -u)] {
                let n = vec2(-u.y, u.x);
                d.path(vec![p, p + u * 2.2 + n * 0.7, p + u * 2.2 - n * 0.7], TINTE, 0.);
            }
            d.circle(stelle(s.quer()), 0.8, TINTE, 0.);
        }
        let p = &z.position;
        let abstand = stababstand(z, &i.angaben, stil).map_or_else(String::new, |a| format!(", Abstand {a}"));
        let schild = Schild {
            anker: match s.richtung {
                Richtung::Senkrecht => s.feld.center_top(),
                _ => s.feld.right_center(),
            },
            nr: nummer(p, &i.zeilen),
            zeilen: [
                format!("{} {}{abstand}", p.anzahl, durchmesser(p.d_mm, stil.zahlen)),
                format!("Länge {}, {}", laenge(z, stil), lagentitel(s_lage(z), i.wand)),
            ],
        };
        if s.richtung == Richtung::Senkrecht { oben.push(schild) } else { rechts.push(schild) }
    }
    (rechts, oben)
}
fn s_lage(z: &Zeile<'_>) -> Lage {
    z.lage().unwrap_or(Lage::Laengs)
}

/// Maßketten unten und links: erst die Stabenden der Verlegung, dann der Beton.
fn masse(
    d: &mut Drawing,
    a: &mut Blattangaben,
    stil: &Stil,
    feld: Rect,
    beton: &[Vec<[f64; 2]>],
    striche: &[(&Zeile<'_>, Vec<Strich>)],
) {
    if beton.is_empty() {
        return;
    }
    let meter = |p: f32| f64::from(p) * f64::from(stil.massstab) / 1000.;
    for achse in 0..2 {
        let kanten = ordnen(beton.iter().flatten().map(|p| p[achse]).collect());
        let (Some(&lo), Some(&hi)) = (kanten.first(), kanten.last()) else { continue };
        let richtung = if achse == 0 { Richtung::Senkrecht } else { Richtung::Waagrecht };
        // Die Position mit den meisten Stäben gibt die Verlegung vor.
        let haupt = striche
            .iter()
            .filter(|(_, s)| s.len() > 1 && s.iter().all(|s| s.richtung == richtung))
            .max_by_key(|(_, s)| s.len());
        let mut ketten: Vec<(&str, Vec<f64>)> = Vec::new();
        if let Some((_, s)) = haupt {
            let q = || s.iter().map(|s| if achse == 0 { meter(s.quer()) } else { -meter(s.quer()) });
            let (von, bis) = (q().fold(f64::INFINITY, f64::min), q().fold(f64::NEG_INFINITY, f64::max));
            if von > lo && bis < hi {
                ketten.push(("verlegung", vec![lo, von, bis, hi]));
            }
        }
        if (3..=14).contains(&kanten.len()) {
            ketten.push(("beton", kanten.clone()));
        }
        ketten.push(("gesamt", vec![lo, hi]));
        for (i, (name, orte)) in ketten.into_iter().enumerate() {
            let ab = KETTENABSTAND * (i + 1) as f32;
            let (null, u, hilfe) = if achse == 0 {
                (pos2(stil.mm(lo), feld.bottom() + ab), vec2(1., 0.), vec2(0., -ab))
            } else {
                (pos2(feld.left() - ab, -stil.mm(lo)), vec2(0., -1.), vec2(ab, 0.))
            };
            let orte: Vec<f64> = orte.into_iter().map(|o| o - lo).collect();
            let k = Kette::neu(null, u, &orte, format!("{name}:{achse}")).hilfslinien(vec![hilfe]);
            let richtung = if achse == 0 { Pt::new(1., 0.) } else { Pt::new(0., 1.) };
            let titel = format!("Bewehrung, {name} {}", ["waagrecht", "senkrecht"][achse]);
            kette(d, a, stil, k, &titel, richtung, lo);
        }
    }
}

/// Schnittlinie im Plan mit ihrer Marke an beiden Enden.
fn schnittlinie(d: &mut Drawing, stil: &Stil, k: &Koerper, e: &schnitt::Ebene, blick: &Blick, feld: Rect) {
    let punkt = |q: f64| {
        let mut p = [0.; 3];
        p[e.n] = e.stelle;
        p[e.q] = q;
        let p = blick.flach(k.ort(p));
        pos2(stil.mm(p[0]), -stil.mm(p[1]))
    };
    let (mut a, mut b) = (punkt(e.von), punkt(e.bis));
    if a.distance(b) < 1. {
        // Seitenansicht eines Trägers oder einer Stütze: quer zur Achse.
        let laengs = blick.flach(k.ort([0., 0., 1000.]));
        let null = blick.flach(k.ort([0.; 3]));
        if (laengs[0] - null[0]).abs() > (laengs[1] - null[1]).abs() {
            (a, b) = (pos2(a.x, feld.top()), pos2(a.x, feld.bottom()));
        } else {
            (a, b) = (pos2(feld.left(), a.y), pos2(feld.right(), a.y));
        }
    }
    let u = (b - a).normalized();
    let von = d.marks.len();
    let breite = Stift::Tragend.mm(stil.massstab);
    for (p, u) in [(a, -u), (b, u)] {
        d.line(p + u, p + u * 5., breite, TINTE);
        schrift(d, p + u * 7.5, "1", RAUMNAME, true, 0.);
    }
    d.feststellen(von);
}

fn angabentabelle(
    d: &mut Drawing,
    ort: Pos2,
    i: &Inhalt<'_>,
    stil: &Stil,
    hinweise: BTreeSet<String>,
    offen: &mut BTreeSet<String>,
) -> Rect {
    let sammeln = |f: &dyn Fn(&Angaben) -> &str| -> String {
        let s: BTreeSet<&str> = i.angaben.iter().map(|a| f(a)).filter(|t| !t.trim().is_empty()).collect();
        s.into_iter().collect::<Vec<_>>().join(", ")
    };
    let oder = |t: String| if t.is_empty() { OFFEN.to_owned() } else { t };
    let stahl: BTreeSet<&str> = i.zeilen.iter().map(|z| z.position.stahl.trim()).filter(|t| !t.is_empty()).collect();
    let mut zeilen = Vec::new();
    let mut zeile = |a: &str, b: String| zeilen.push((vec![a.to_owned(), b], false));
    zeile("Beton", oder(sammeln(&|a| a.beton.as_str())));
    zeile("Expositionsklasse", oder(sammeln(&|a| a.exposition.as_str())));
    zeile("Betonstahl", oder(stahl.into_iter().collect::<Vec<_>>().join(", ")));
    let mut deckung: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
    for (seite, c) in i.angaben.iter().flat_map(|a| &a.deckung_mm) {
        let orte = deckung.entry(mm(c / 1000.)).or_default();
        if !orte.contains(&seite.as_str()) {
            orte.push(seite);
        }
    }
    let deckung: Vec<String> = deckung.iter().map(|(c, o)| format!("{} {}", o.join(", "), klartext(*c, stil))).collect();
    zeile("Betondeckung", oder(deckung.join("; ")));
    let stoesse: BTreeSet<String> = i
        .angaben
        .iter()
        .flat_map(|a| &a.uebergreifung)
        .map(|u| format!("{} {}", u.ort, klartext(mm(u.laenge_mm / 1000.), stil)))
        .collect();
    let geplant = !stoesse.is_empty();
    let stoss = match (geplant, i.angaben.is_empty()) {
        (true, _) => stoesse.into_iter().collect::<Vec<_>>().join("; "),
        (false, false) => "keine geplant".into(),
        // Ohne Entwurf ist darüber nichts bekannt.
        (false, true) => OFFEN.into(),
    };
    zeile("Übergreifung", stoss);
    for h in hinweise {
        zeile("Hinweis", h);
    }
    let zu_lang = i.zeilen.iter().any(|z| z.position.laenge_mm.is_some_and(|l| l > 12_000.));
    if zu_lang && !geplant {
        offen.insert("Stäbe über 12 m Länge brauchen eine Stoßplanung.".into());
    }
    offen.extend(i.angaben.iter().flat_map(|a| a.offen.iter().cloned()));
    tabelle(d, ort, "Angaben", &[text("", 32.), text("", 86.)], &zeilen)
}

fn stahlliste(
    d: &mut Drawing,
    ort: Pos2,
    gezeigt: &[&Zeile<'_>],
    i: &Inhalt<'_>,
    stil: &Stil,
    wahl: Wahl,
) {
    let spalten = [
        text("Pos.", 14.),
        zahl("Stück", 13.),
        zahl("Ø mm", 13.),
        zahl("Abstand", 19.),
        zahl("Länge", 19.),
        text("Lage", 24.),
        zahl("Masse kg", 16.),
    ];
    let mut zeilen: Vec<(Vec<String>, bool)> = Vec::new();
    if gezeigt.len() <= ZEILEN {
        for z in gezeigt {
            let p = &z.position;
            let zellen = vec![
                nummer(p, &i.zeilen),
                p.anzahl.to_string(),
                durchmesser(p.d_mm, stil.zahlen).trim_start_matches("Ø ").to_owned(),
                stababstand(z, &i.angaben, stil).unwrap_or_else(|| "–".into()),
                laenge(z, stil),
                lagentitel(s_lage(z), i.wand).to_owned(),
                kg(p.masse_kg, stil.zahlen),
            ];
            zeilen.push((zellen, false));
        }
    }
    let mengen = je_durchmesser(gezeigt.iter().map(|z| &z.position));
    let summe: Option<f64> = mengen.iter().map(|m| m.masse_kg).sum();
    for m in &mengen {
        let leer = String::new;
        let laenge = m.laenge_m.map_or_else(|| OFFEN.into(), |l| klartext(mm(l), stil));
        let d = durchmesser(m.d_mm, stil.zahlen);
        zeilen.push((vec![leer(), m.stueck.to_string(), d, leer(), laenge, leer(), kg(m.masse_kg, stil.zahlen)], true));
    }
    let mut ende = vec![String::new(); 7];
    ende[5] = "Summe".into();
    ende[6] = kg(summe, stil.zahlen);
    zeilen.push((ende, true));
    let titel = match wahl {
        Wahl::Unten => "Stahlliste der unteren Lage",
        Wahl::Oben => "Stahlliste der oberen Lage",
        Wahl::Alle => "Stahlliste",
    };
    tabelle(d, ort, titel, &spalten, &zeilen);
}
