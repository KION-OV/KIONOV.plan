//! PLN-17 · Dachaufsicht: Flächen mit Aufbau und Neigung, Dachlinien mit Höhen,
//! Attika, Gefälledämmung, Entwässerung, Einbauten, Module, Begrünung und
//! Absturzsicherung.
//!
//! Die Aufsicht zeigt alle Dächer in ihrer Lage. Höhere Dächer decken tiefere
//! ab. Alle Werte stammen aus den Fachmodulen, hier wird nichts neu gerechnet.
use super::bodenplan::{ablaufzeichen, pfeil};
use super::geruest::*;
use super::hoehe::Angabe;
use super::kennung::Bauteil;
use super::mass::{Kette, KETTENABSTAND};
use super::stift::{lesbar, oben, schrift, Stift, Strichart, ANGABE, GRAU, PAPIER, TINTE};
use crate::ausbau::geometrie::{abziehen, aus_kontur, inhalt, raender, Flaeche};
use crate::baukoerper::dach::rand::{krone, laeufe, rohre, Lauf, Offen};
use crate::baukoerper::dach::{daecher, linien, wand, Dach, Ebene, Flaeche as Dachflaeche, Gaubenart, Linie, Linienart};
use crate::baukoerper::Kind;
use crate::detail::Book;
use crate::flachdach::{self, Ergebnis, Wegart};
use crate::gruendach::{self, Bereich};
use crate::kern::Pt;
use crate::planblatt::{width, Drawing};
use crate::planbuch::blattangaben::Gruppe;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::{dacheinbau, dachsicherheit, schornstein, solar};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

pub(crate) static BLATTART: Blattart = Blattart {
    name: "dachaufsicht",
    kuerzel: "DA",
    massstaebe: &[50, 100, 200],
    titel: |m, _, _| m.t("Dachaufsicht", "Pianta della copertura", "Roof plan", "Plan de toiture").into(),
    angebot: |_, b| {
        let da = !daecher(b).is_empty() || freie(b).next().is_some() || dachplatte(b).is_some();
        da.then(|| Angebot { objekt: String::new(), massstab: 50, im_satz: false }).into_iter().collect()
    },
    zeichnen,
    ausfuehrung: true,
};

/// Ein Dach mit seinen Flächen.
pub(super) struct Feld<'a> {
    pub name: String,
    /// Bezugsgeschoss über ±0,00.
    pub null: f64,
    pub flaechen: Vec<Dachflaeche>,
    /// `None` bei einem frei gezeichneten Dachkörper.
    pub dach: Option<&'a Dach>,
    /// Gefälledämmung, sobald sie geplant ist.
    pub keil: Option<Ergebnis>,
}
impl Feld<'_> {
    fn flach(&self) -> bool {
        self.flaechen.iter().all(|f| f.neigung <= 5.)
    }
    fn hoch(&self) -> f64 {
        self.flaechen.iter().flat_map(|f| f.ring.iter().map(|p| f.ebene.at(*p))).fold(f64::NEG_INFINITY, f64::max) + self.null
    }
    /// Tief- und Hochpunkt der Dachhaut, bei Gefälledämmung der Abdichtung.
    fn hoehen(&self) -> [f64; 2] {
        if let Some(k) = self.keil.as_ref().map(|e| &e.stand.keil) {
            return [k.kleinste, k.groesste].map(|d| self.null + k.abdichtung(d));
        }
        let z = self.flaechen.iter().flat_map(|f| f.ring.iter().map(|p| f.ebene.at(*p)));
        [z.fold(f64::INFINITY, f64::min) + self.null, self.hoch()]
    }
    /// Dachfläche im Grundriss, mit Attika bis zur Außenwandflucht.
    fn grund(&self) -> Flaeche {
        let mut f: Vec<Flaeche> = self.flaechen.iter().map(|f| aus_kontur(&f.ring)).collect();
        if let Some(d) = self.dach.filter(|d| d.attika.is_some()) {
            f.push(aus_kontur(&d.umriss));
        }
        zusammen(f.iter())
    }
    /// Innere Dachfläche ohne Attika.
    fn innen(&self) -> Flaeche {
        let f: Vec<Flaeche> = self.flaechen.iter().map(|f| aus_kontur(&f.ring)).collect();
        zusammen(f.iter())
    }
    /// Fläche in der Neigung. Am Tonnendach zählt der Bogen.
    fn geneigt(&self, x: &Dachflaeche) -> f64 {
        self.dach.map_or_else(|| x.dachflaeche(), |d| d.dachflaeche(x))
    }
    fn key(&self) -> &str {
        self.dach.map_or(self.name.as_str(), |d| d.id.as_str())
    }
}

/// Dachkörper ohne Dachteile aus dem Dachwerkzeug.
fn freie(b: &Book) -> impl Iterator<Item = &crate::baukoerper::Body> {
    b.volumes.bodies.iter().filter(move |k| {
        k.kind == Kind::Roof && !daecher(b).iter().any(|d| d.flaechen.contains(&k.id) || k.id.starts_with(&format!("{}-", d.id)))
    })
}
fn dachplatte(b: &Book) -> Option<&[Pt]> {
    b.house.as_ref().map(|h| h.roof.outline.as_slice()).filter(|r| r.len() > 2)
}

/// Alle Dächer von unten nach oben. Fehler stehen als Satz daneben.
pub(super) fn felder(b: &Book) -> (Vec<Feld<'_>>, Vec<String>) {
    let (mut out, mut offen) = (Vec::new(), Vec::new());
    for d in daecher(b) {
        let Some(ix) = wand::ebene_von(b, d) else {
            offen.push(format!("{}: Das Bezugsgeschoss fehlt.", d.name));
            continue;
        };
        let flaechen = match d.flaechen() {
            Ok(f) if !f.is_empty() => f,
            Ok(_) => {
                offen.push(format!("{}: Das Dach hat keine Fläche.", d.name));
                continue;
            }
            Err(e) => {
                offen.push(format!("{}: {e}", d.name));
                continue;
            }
        };
        let keil = flachdach::finden(b, &d.id).and_then(|g| match flachdach::auswerten(b, g) {
            Ok(e) => Some(e),
            Err(e) => {
                offen.push(format!("{}: {e}", d.name));
                None
            }
        });
        out.push(Feld { name: d.name.clone(), null: wand::hoehe_von(b, ix), flaechen, dach: Some(d), keil });
    }
    for k in freie(b) {
        let flaechen: Vec<Dachflaeche> = k
            .dachebenen()
            .into_iter()
            .enumerate()
            .map(|(i, (ring, [gx, gy, c]))| Dachflaeche { teil: 0, kante: i, ebene: Ebene { gx, gy, c }, neigung: gx.hypot(gy).atan().to_degrees(), ring })
            .collect();
        if !flaechen.is_empty() {
            out.push(Feld { name: k.label.clone(), null: k.z(b), flaechen, dach: None, keil: None });
        }
    }
    out.sort_by(|x, y| x.hoch().total_cmp(&y.hoch()).then_with(|| x.key().cmp(y.key())));
    (out, offen)
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let (felder, meldungen) = felder(v.book);
    let platte = dachplatte(v.book);
    let alle: Vec<Flaeche> = felder.iter().map(Feld::grund).collect();
    let punkte = alle.iter().flat_map(|f| raender(f)).map(|k| k.0).chain(platte.into_iter().flatten().copied());
    let Some(rahmen) = kasten(punkte) else {
        return Err(meldungen.into_iter().next().unwrap_or_else(|| "Im Modell gibt es kein Dach.".into()));
    };
    let mut b = Blatt::neu(v, (rahmen[0] + rahmen[1]) * 0.5);
    b.grundriss(v.book.house.as_ref().map_or(0, |h| h.levels.len().saturating_sub(1)));
    for m in meldungen {
        b.offen(m);
    }
    offene_platte(&mut b, platte, &alle);
    // Von jedem Dach bleibt sichtbar, was kein höheres verdeckt.
    let frei: Vec<Flaeche> = (0..felder.len()).map(|i| zusammen(alle[i + 1..].iter())).collect();
    for (f, grund) in felder.iter().zip(&alle) {
        b.fuellen(grund, PAPIER);
        umriss(&mut b, f);
    }
    aussenmasse(&mut b, &felder, rahmen);
    for (f, ueber) in felder.iter().zip(&frei) {
        begruenung(&mut b, f);
        entwaesserung(&mut b, f);
        einbauten(&mut b, f);
        gauben(&mut b, f);
        module(&mut b, f);
        sicherung(&mut b, f);
        gefaelledaemmung(&mut b, f);
        dachlinien(&mut b, f, ueber);
        attika(&mut b, f);
        stempel(&mut b, f, ueber);
    }
    schornsteine(&mut b, &alle);
    tabellen(&mut b, &felder);
    let hinweise = [
        "Höhen auf Oberkante Dachhaut, bei Gefälledämmung auf Oberkante Abdichtung.",
        "Lagemaße waagerecht im Grundriss, ab Dachrand oder Innenseite der Attika.",
        "Dachflächen in der Neigung gemessen, ohne Abzug von Öffnungen.",
    ];
    Ok(b.fertig(&hinweise))
}

/// Dachplatte ohne Dachaufbau darüber.
fn offene_platte(b: &mut Blatt, platte: Option<&[Pt]>, daecher: &[Flaeche]) {
    let Some(p) = platte else { return };
    let rest = abziehen(&aus_kontur(p), &zusammen(daecher.iter()));
    let m2 = inhalt(&rest);
    if m2 < 0.05 {
        return;
    }
    b.rand(&rest, Strichart::Verdeckt, Stift::Schnitt, TINTE);
    b.erklaeren(Gruppe::Linie, "dach-offen", "Dachplatte ohne festgelegten Dachaufbau", linienmuster(Strichart::Verdeckt, Stift::Schnitt, TINTE));
    let hoehe = b.v.book.house.as_ref().map(|h| h.top());
    let mut z = vec![fett("Dachaufbau offen"), klein(b.m2(m2))];
    if let Some(h) = hoehe {
        z.push(klein(format!("OK Dachplatte {}", b.v.kote(h))));
    }
    let mitte = kasten(raender(&rest).into_iter().map(|k| k.0)).map_or(Pt::default(), |k| (k[0] + k[1]) * 0.5);
    let ort = b.stelle(&rest, mitte, vec2(36., 12.));
    b.fest(ort, &z);
    b.offen(format!("Dachplatte ohne Dachaufbau: {}.", b.m2(m2)));
}

fn umriss(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    if d.attika.is_some() {
        b.rand(&aus_kontur(&d.umriss), Strichart::Voll, Stift::Schnitt, TINTE);
    } else if d.ueberstand > 0.001 {
        b.rand(&aus_kontur(&d.umriss), Strichart::Verdeckt, Stift::Ansicht, GRAU);
        b.erklaeren(Gruppe::Linie, "wandflucht", "Außenwandflucht unter dem Dach", linienmuster(Strichart::Verdeckt, Stift::Ansicht, GRAU));
    }
}

/// Je Seite eine Kette mit Dachrand und Wandflucht und ein Gesamtmaß.
fn aussenmasse(b: &mut Blatt, felder: &[Feld], [lo, hi]: [Pt; 2]) {
    let mut punkte: Vec<Pt> = Vec::new();
    for f in felder {
        punkte.extend(raender(&f.grund()).into_iter().map(|k| k.0));
        if let Some(d) = f.dach {
            punkte.extend(&d.umriss);
        }
    }
    let (p, q) = (b.at(lo), b.at(hi));
    let abstand = 9.;
    for (key, null, r, werte, hilfe) in [
        ("unten", pos2(p.x, q.y), Pt::new(1., 0.), punkte.iter().map(|p| p.x - lo.x).collect::<Vec<f64>>(), vec2(0., -1.)),
        ("links", p, Pt::new(0., 1.), punkte.iter().map(|p| p.y - lo.y).collect(), vec2(1., 0.)),
    ] {
        let laenge = dot(hi - lo, r);
        let mut einzeln = werte;
        einzeln.extend([0., laenge]);
        // Die Hilfslinie endet am Rand der Zeichnung.
        let kette = |stationen: &[f64], i: usize| {
            let weit = abstand + KETTENABSTAND * i as f32;
            Kette::neu(null - hilfe * weit, vek(r), stationen, format!("dach:{key}:{i}")).hilfslinien(vec![hilfe * weit])
        };
        let fein = kette(&einzeln, 0);
        b.kette(&fein, r, format!("Dach {key}"), &[]);
        // Ohne Zwischenkante stünde das Gesamtmaß zweimal da.
        if fein.stationen().len() > 2 {
            b.gesamt(&kette(&[0., laenge], 1));
        }
    }
}

/// Textblock neben einem Bauteil. Er sucht sich ringsum eine freie Stelle und
/// weicht beim Setzen anderen Beschriftungen aus.
fn notiz(b: &mut Blatt, anker: Pos2, halb: Vec2, zeilen: &[String], key: &str) {
    const HOCH: f32 = 3.4;
    let breit = zeilen.iter().map(|z| width(z, ANGABE, false)).fold(0., f32::max) + 1.;
    let gr = vec2(breit, HOCH * zeilen.len() as f32);
    let (x, y) = (halb.x + gr.x * 0.5 + 1.2, halb.y + gr.y * 0.5 + 1.);
    let orte = [vec2(x, 0.), vec2(-x, 0.), vec2(0., y), vec2(0., -y), vec2(x, y), vec2(-x, y), vec2(x, -y), vec2(-x, -y)];
    let frei = |o: &Vec2| {
        let r = Rect::from_center_size(anker + *o, gr);
        !b.belegt.iter().any(|k| k.intersects(r))
    };
    let mitte = anker + orte.iter().copied().find(frei).unwrap_or(orte[0]);
    let von = b.bild.marks.len();
    for (i, z) in zeilen.iter().enumerate() {
        let ort = pos2(mitte.x, mitte.y - gr.y * 0.5 + HOCH * (i as f32 + 0.5));
        schrift(&mut b.bild, ort, z.as_str(), ANGABE, false, 0.);
    }
    b.bild.benennen(von, key, Some(anker));
    b.belegt.push(Rect::from_center_size(mitte, gr));
}
fn feld_von(b: &Blatt, ring: &[Pt]) -> Rect {
    Rect::from_points(&ring.iter().map(|p| b.at(*p)).collect::<Vec<_>>())
}
fn ringlinie(b: &mut Blatt, ring: &[Pt], art: Strichart, s: Stift, farbe: u32) {
    b.rand(&aus_kontur(ring), art, s, farbe);
}
/// Text knapp über einer Linie, mit fester Nähe zu ihrer Mitte.
fn an_strecke(b: &mut Blatt, p: Pt, q: Pt, t: String, key: &str) {
    let (a, e) = (b.at(p), b.at(q));
    if a.distance(e) < 1. {
        return;
    }
    let u = lesbar(e - a).normalized();
    let m = a + (e - a) * 0.5;
    let ort = m + oben(u) * 2.1;
    let von = b.bild.marks.len();
    let l = width(&t, ANGABE, false);
    schrift(&mut b.bild, ort, t, ANGABE, false, u.angle());
    b.bild.benennen(von, key, Some(m));
    let gr = vec2((u.x * l).abs() + (u.y * 3.).abs(), (u.y * l).abs() + (u.x * 3.).abs());
    b.belegt.push(Rect::from_center_size(ort, gr));
}

fn dachlinien(b: &mut Blatt, f: &Feld, ueber: &Flaeche) {
    let attika = f.dach.is_some_and(|d| d.attika.is_some());
    for (i, l) in linien(&f.flaechen).iter().enumerate() {
        let rand = matches!(l.art, Linienart::Traufe | Linienart::Ortgang);
        let (art, stift) = match l.art {
            Linienart::Kehle => (Strichart::Achse, Stift::Schnitt),
            Linienart::Grat | Linienart::Knick => (Strichart::Voll, Stift::Ansicht),
            _ if rand && attika => (Strichart::Voll, Stift::Ansicht),
            _ => (Strichart::Voll, Stift::Schnitt),
        };
        // Verdeckte Stücke unter einem höheren Dach entfallen.
        for (von, bis) in sichtbar(ueber, l) {
            b.linie(von, bis, art, stift, TINTE);
        }
        if rand && attika || f.keil.is_some() || !frei(ueber, (l.a + l.b) * 0.5) {
            continue;
        }
        let name = if f.flach() && l.art == Linienart::Traufe { "Dachrand" } else { l.art.titel() };
        let t = if (l.za - l.zb).abs() < 0.0005 { format!("{name} {}", b.v.kote(f.null + l.za)) } else { name.to_owned() };
        an_strecke(b, l.a, l.b, t, &format!("linie:{}:{i}", f.key()));
        if l.art == Linienart::Kehle {
            b.erklaeren(Gruppe::Linie, "dachkehle", "Kehle", linienmuster(Strichart::Achse, Stift::Schnitt, TINTE));
        }
    }
}
fn frei(ueber: &Flaeche, p: Pt) -> bool {
    ueber.is_empty() || !super::raumflaechen::enthaelt(ueber, p)
}
fn sichtbar(ueber: &Flaeche, l: &Linie) -> Vec<(Pt, Pt)> {
    let len = l.a.dist(l.b);
    if ueber.is_empty() || len < 1e-6 {
        return vec![(l.a, l.b)];
    }
    let u = richtung(l.a, l.b);
    let mut out = Vec::new();
    let mut von = 0.;
    for (a, e) in crate::ausbau::geometrie::strecken(ueber, l.a, l.b) {
        if a > von + 1e-4 {
            out.push((l.a + u * von, l.a + u * a));
        }
        von = e.max(von);
    }
    if len > von + 1e-4 {
        out.push((l.a + u * von, l.b));
    }
    out
}

fn attika(b: &mut Blatt, f: &Feld) {
    let Some((d, a)) = f.dach.and_then(|d| Some((d, d.attika?))) else { return };
    let krone = krone(b.v.doc, b.v.book, d);
    if let Some(k) = &krone {
        for r in &k.raender {
            ringlinie(b, r, Strichart::Voll, Stift::Fein, TINTE);
        }
    }
    let n = d.umriss.len();
    let Some(i) = (0..n).max_by(|&i, &j| {
        let l = |i: usize| d.umriss[i].dist(d.umriss[(i + 1) % n]);
        l(i).total_cmp(&l(j)).then(j.cmp(&i))
    }) else {
        return;
    };
    let s = b.stil.sprachraum;
    let mut t = format!("Attika {}", b.mass(a.breite));
    if let Some(z) = d.attika_oben() {
        t = format!("{t}, {} {}", Angabe::Dachrand.kuerzel(s), b.v.kote(f.null + z));
        b.kuerzel(Angabe::Dachrand.kuerzel(s), Angabe::Dachrand.erklaerung(s));
    }
    match a.abdeckung {
        Some(x) => t = format!("{t}, Abdeckung {}", x.art.titel()),
        None => b.offen(format!("{}: Die Abdeckung der Attika ist offen.", f.name)),
    }
    if let Some(k) = krone.filter(|_| a.abdeckung.is_some()) {
        fehlt(b, &format!("{} · Attika", f.name), &k.offen);
    }
    an_strecke(b, d.umriss[i], d.umriss[(i + 1) % n], t, &format!("attika:{}", d.id));
}
fn fehlt(b: &mut Blatt, was: &str, offen: &[Offen]) {
    if !offen.is_empty() {
        b.offen(format!("{was}: {} offen.", offen.iter().map(|o| o.text()).collect::<Vec<_>>().join(", ")));
    }
}

/// Kehlen und Hochlinien der Gefälledämmung, Dicke und Höhe an jedem Knick.
fn gefaelledaemmung(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    let Some(e) = &f.keil else {
        if f.flach() && d.dachtyp().flach {
            b.offen(format!("{}: Gefälledämmung und Notentwässerung sind nicht festgelegt.", f.name));
        }
        return;
    };
    let k = &e.stand.keil;
    for (i, l) in k.linien.iter().enumerate() {
        let kehle = l.art == Linienart::Kehle;
        let art = if kehle { Strichart::Achse } else { Strichart::Voll };
        b.linie(l.a, l.b, art, Stift::Ansicht, TINTE);
        if kehle {
            b.erklaeren(Gruppe::Linie, "dachkehle", "Kehle", linienmuster(Strichart::Achse, Stift::Ansicht, TINTE));
        } else {
            b.erklaeren(Gruppe::Linie, "hochlinie", "Hochlinie der Gefälledämmung", linienmuster(Strichart::Voll, Stift::Ansicht, TINTE));
        }
        let len = l.a.dist(l.b);
        if len > 0.5 {
            let p = (l.za - l.zb).abs() / len * 100.;
            let name = if kehle { "Kehle" } else { "Hochlinie" };
            let t = if p < 0.05 { name.to_owned() } else { format!("{name} {} %", b.v.zahl(p, 1)) };
            an_strecke(b, l.a, l.b, t, &format!("keil:{}:{i}", d.id));
        }
    }
    // Dicke der Dämmung und Oberkante Abdichtung an den Ecken der Flächen.
    let mut ecken: Vec<(Pt, f64)> = Vec::new();
    for x in &k.flaechen {
        for p in &x.ring {
            let am_ablauf = d.ablaeufe.iter().any(|a| a.ort.dist(*p) < 0.02);
            if !am_ablauf && !ecken.iter().any(|q| q.0.dist(*p) < 0.02) {
                ecken.push((*p, x.ebene.at(*p)));
            }
        }
    }
    for (i, (p, dicke)) in ecken.into_iter().enumerate() {
        let o = b.at(p);
        b.bild.circle(o, 0.7, TINTE, 0.);
        let z = [format!("WD {} mm", b.v.zahl(dicke * 1000., 0)), b.v.kote(f.null + k.abdichtung(dicke))];
        notiz(b, o, Vec2::splat(0.7), &z, &format!("dicke:{}:{i}", d.id));
    }
    b.erklaeren(Gruppe::Zeichen, "daemmdicke", "Dicke der Gefälledämmung, darunter Oberkante Abdichtung", |d, _| d.circle(pos2(5., 2.5), 0.7, TINTE, 0.));
    for (i, x) in k.flaechen.iter().enumerate().filter(|(_, x)| x.grundflaeche() > 0.3) {
        let mitte = x.ring.iter().fold(Pt::default(), |s, p| s + *p) * (1. / x.ring.len() as f64);
        gefaellepfeil(b, b.at(mitte), x, &format!("fall:{}:{i}", d.id));
    }
    if let Some(h) = e.ueber_abdichtung {
        let zeile = [vec![f.name.clone(), b.v.zahl(h * 1000., 0)]];
        let t = tabelle("Attika über der Abdichtung am höchsten Randpunkt", &[links("Dach", 56.), rechts("mm", 26.)], &zeile, &b.stil);
        b.tabellen.push(t);
    }
}

/// Neigung in Grad, beim Flachdach in Prozent.
fn neigung(b: &Blatt, f: &Dachflaeche) -> String {
    if f.neigung <= 5. {
        format!("{} %", b.v.zahl(f.neigung.to_radians().tan() * 100., 1))
    } else {
        format!("{}°", b.v.zahl(f.neigung, usize::from((f.neigung - f.neigung.round()).abs() > 0.04)))
    }
}
/// Pfeil zum Tiefpunkt mit der Neigung darüber.
fn gefaellepfeil(b: &mut Blatt, m: Pos2, f: &Dachflaeche, key: &str) {
    let g = f.ebene.steigung();
    if g.dist(Pt::default()) < 1e-6 {
        return;
    }
    let u = vek(richtung(Pt::default(), g)) * -1.;
    let w = b.breite(Stift::Schnitt);
    pfeil(&mut b.bild, m - u * 6., m + u * 6., w);
    let r = lesbar(u);
    let von = b.bild.marks.len();
    let t = neigung(b, f);
    schrift(&mut b.bild, m + oben(r) * 2.2, t, ANGABE, true, r.angle());
    b.bild.benennen(von, key, Some(m));
    b.belegt.push(Rect::from_center_size(m, vec2(u.x.abs() * 12. + 6., u.y.abs() * 12. + 6.)));
    b.erklaeren(Gruppe::Zeichen, "dachgefaelle", "Gefälle, Pfeil zur tieferen Seite", |d, stil| pfeil(d, pos2(0., 2.5), pos2(10., 2.5), Stift::Schnitt.mm(stil.massstab)));
}

/// Name, Aufbau, Fläche und Neigung je Dachfläche.
fn stempel(b: &mut Blatt, f: &Feld, ueber: &Flaeche) {
    let aufbau = f.dach.and_then(|d| b.kennung.zu(&Bauteil::Dach(d.id.clone()))).cloned();
    if aufbau.is_none() {
        b.offen(format!("Dachaufbau offen: {}.", f.name));
    }
    let mut liste: Vec<(Flaeche, &Dachflaeche)> =
        f.flaechen.iter().map(|x| (abziehen(&aus_kontur(&x.ring), ueber), x)).filter(|x| inhalt(&x.0) > 0.3).collect();
    liste.sort_by(|x, y| f.geneigt(y.1).total_cmp(&f.geneigt(x.1)));
    for (i, (sicht, x)) in liste.into_iter().enumerate() {
        let mut z = Vec::new();
        if i == 0 {
            z.push(gross(f.name.clone()));
        }
        match &aufbau {
            Some(a) => {
                let k = b.aufbau(Some(a.clone()));
                // Mit Gefälledämmung wechselt die Dicke.
                z.push(fett(if f.keil.is_some() { k } else { format!("{k}  d = {}", b.mass(a.dicke() / 1000.)) }));
                if i == 0 {
                    z.push(klein(a.titel.clone()));
                }
            }
            None => z.push(fett("Aufbau offen")),
        }
        z.push(klein(b.m2(f.geneigt(x))));
        if let Some(e) = f.keil.as_ref().map(|e| &e.stand.keil) {
            z.push(klein(format!("Dämmung {} bis {} mm", b.v.zahl(e.kleinste * 1000., 0), b.v.zahl(e.groesste * 1000., 0))));
        }
        let text: f32 = z.iter().map(|z| z.groesse * 1.4).sum();
        let breit = z.iter().map(|z| width(&z.text, z.groesse, z.fett)).fold(18., f32::max);
        // Den Pfeil trägt bei einer Gefälledämmung jede Teilfläche selbst.
        let unten = if f.keil.is_some() { 0. } else { 14. };
        let mitte = kasten(raender(&sicht).into_iter().map(|k| k.0)).map_or(Pt::default(), |k| (k[0] + k[1]) * 0.5);
        let ort = b.stelle(&sicht, mitte, vec2(breit, text + unten));
        let oben = ort.y - (text + unten) * 0.5;
        b.fest(pos2(ort.x, oben + text * 0.5), &z);
        if unten > 0. {
            gefaellepfeil(b, pos2(ort.x, oben + text + unten * 0.5), x, &format!("neigung:{}:{i}", f.key()));
        }
    }
}

fn entwaesserung(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    let innen = raender(&f.innen());
    let laeufe = laeufe(b.v.book, d);
    let rohre = rohre(b.v.book, d, &laeufe);
    for l in &laeufe {
        rinne(b, f, l);
    }
    let achse = laengsrichtung(&f.innen());
    let quer = Pt::new(-achse.y, achse.x);
    for a in &d.ablaeufe {
        if laeufe.iter().any(|l| l.auslaeufe.iter().any(|x| x.ablauf == a.id)) {
            continue;
        }
        for (n, u) in [achse, quer].into_iter().enumerate() {
            b.abstand(&innen, a.ort, u, &format!("ablauf:{}:mass{n}", a.id), &a.name, None);
        }
        let p = b.at(a.ort);
        let w = b.breite(Stift::Schnitt);
        ablaufzeichen(&mut b.bild, p, w);
        b.erklaeren(Gruppe::Zeichen, "dachablauf", "Dachablauf", |d, stil| ablaufzeichen(d, pos2(5., 2.5), Stift::Schnitt.mm(stil.massstab)));
        b.bild.freihalten(Rect::from_center_size(p, Vec2::splat(3.6)));
        b.belegt.push(Rect::from_center_size(p, Vec2::splat(4.)));
        let mut z = vec![a.name.clone()];
        match a.durchmesser {
            Some(x) => z.push(format!("Ø {} mm", b.v.zahl(x, 0))),
            None => {
                z.push("Ø offen".into());
                b.offen(format!("{} · {}: Der Durchmesser fehlt.", f.name, a.name));
            }
        }
        if let Some(e) = &f.keil {
            let k = &e.stand.keil;
            if let Some(g) = flachdach::finden(b.v.book, &d.id) {
                z.push(format!("WD {} mm", b.v.zahl(g.mindestdicke, 0)));
                z.push(format!("Abdichtung {}", b.v.kote(f.null + k.abdichtung(g.mindestdicke / 1000.))));
            }
        }
        notiz(b, p, Vec2::splat(1.8), &z, &format!("ablauf:{}", a.id));
    }
    for r in &rohre {
        let p = b.at(r.ort);
        let halb = r.rohr.masse.durchmesser.map_or(1., |x| (b.stil.mm(x / 2000.)).max(0.8));
        let w = b.breite(Stift::Schnitt);
        b.bild.circle(p, halb, PAPIER, 0.);
        b.bild.circle(p, halb, TINTE, w);
        b.bild.line(p - vec2(halb, 0.), p + vec2(halb, 0.), w * 0.6, TINTE);
        b.bild.line(p - vec2(0., halb), p + vec2(0., halb), w * 0.6, TINTE);
        b.erklaeren(Gruppe::Zeichen, "fallrohr", "Fallrohr", |d, stil| {
            let w = Stift::Schnitt.mm(stil.massstab);
            d.circle(pos2(5., 2.5), 1.2, TINTE, w);
            d.line(pos2(3.8, 2.5), pos2(6.2, 2.5), w * 0.6, TINTE);
            d.line(pos2(5., 1.3), pos2(5., 3.7), w * 0.6, TINTE);
        });
        b.belegt.push(Rect::from_center_size(p, Vec2::splat(halb * 2. + 0.6)));
        let t = r.rohr.masse.durchmesser.map_or("Ø offen".to_owned(), |x| format!("Ø {} mm", b.v.zahl(x, 0)));
        notiz(b, p, Vec2::splat(halb), &[format!("{} {t}", r.rohr.name)], &format!("rohr:{}", r.rohr.id));
        fehlt(b, &r.rohr.name, &r.offen);
    }
    if d.ablaeufe.is_empty() && laeufe.is_empty() {
        b.offen(format!("{}: Rinnen und Abläufe fehlen.", f.name));
    } else if rohre.is_empty() {
        b.offen(format!("{}: Fallrohre fehlen.", f.name));
    }
    notwege(b, f, &innen);
}
fn rinne(b: &mut Blatt, f: &Feld, l: &Lauf) {
    let m = &l.rinne.masse;
    // Ohne Breite steht nur eine Linie neben der Traufe.
    let weit = m.breite.map_or_else(|| 1.4 * f64::from(b.stil.massstab) / 1000., |x| x / 1000.);
    for s in &l.stuecke {
        let n = s.ab.normale();
        let (p, q) = (s.ab.a + n * weit, s.ab.b + n * weit);
        b.linie(p, q, Strichart::Voll, Stift::Ansicht, TINTE);
        if m.breite.is_some() {
            b.linie(s.ab.a, p, Strichart::Voll, Stift::Ansicht, TINTE);
            b.linie(s.ab.b, q, Strichart::Voll, Stift::Ansicht, TINTE);
        }
    }
    b.erklaeren(Gruppe::Linie, "dachrinne", "Dachrinne vor der Traufe", |d, stil| {
        d.line(pos2(0., 1.8), pos2(10., 1.8), Stift::Schnitt.mm(stil.massstab), TINTE);
        d.line(pos2(0., 3.2), pos2(10., 3.2), Stift::Ansicht.mm(stil.massstab), TINTE);
    });
    let lang = l.stuecke.iter().max_by(|x, y| x.ab.laenge().total_cmp(&y.ab.laenge()));
    if let Some(s) = lang {
        let art = m.bauform.map_or("Rinne", |x| x.titel());
        let mut t = format!("{} · {art}", l.rinne.name);
        if let Some(x) = m.zuschnitt {
            t = format!("{t} {}", b.v.zahl(x, 0));
        }
        if let Some(g) = m.gefaelle {
            t = format!("{t}, Gefälle {} mm/m", b.v.zahl(g, usize::from(g.fract() > 0.04)));
        }
        let m = (s.ab.a + s.ab.b) * 0.5;
        let aussen = m + s.ab.normale() * weit;
        let halb = Vec2::splat(0.8);
        notiz(b, b.at(aussen), halb, &[t], &format!("rinne:{}", l.rinne.id));
    }
    fehlt(b, &format!("{} · {}", f.name, l.rinne.name), &l.offen);
}
fn notwege(b: &mut Blatt, f: &Feld, innen: &[(Pt, Pt)]) {
    let (Some(d), Some(e)) = (f.dach, &f.keil) else { return };
    let Some(g) = flachdach::finden(b.v.book, &d.id) else { return };
    if g.notwege.is_empty() {
        b.offen(format!("{}: Notüberläufe fehlen.", f.name));
    }
    let k = &e.stand.keil;
    for (w, lage) in g.notwege.iter().zip(&e.stand.stau.wege) {
        if let Some(t) = &lage.fehler {
            b.offen(format!("{}: {t}", f.name));
            continue;
        }
        let uk = format!("UK Einlauf {}", b.v.kote(f.null + k.abdichtung(lage.spiegel)));
        let (halb, mass) = if w.art == Wegart::Ueberlauf {
            let aus = lage.aussen;
            let u = Pt::new(-aus.y, aus.x);
            let tief = d.attika.map_or(0.25, |a| a.breite);
            let h = u * (w.breite / 2000.);
            let ring = [w.ort - h, w.ort + h, w.ort + h + aus * tief, w.ort - h + aus * tief];
            b.fuellen(&aus_kontur(&ring), PAPIER);
            ringlinie(b, &ring, Strichart::Voll, Stift::Schnitt, TINTE);
            let (s, z) = (b.at(w.ort - aus * 0.1), b.at(w.ort + aus * (tief + 0.15)));
            let breite = b.breite(Stift::Ansicht);
            pfeil(&mut b.bild, s, z, breite);
            // Etwas nach innen, damit der Strahl die nächste Ecke trifft.
            b.abstand(innen, w.ort - aus * 0.02, u, &format!("not:{}:mass", w.id), &w.name, None);
            (feld_von(b, &ring).size() * 0.5, format!("{} × {} mm", b.v.zahl(w.breite, 0), b.v.zahl(w.hoehe, 0)))
        } else {
            let p = b.at(w.ort);
            let s = b.breite(Stift::Schnitt);
            ablaufzeichen(&mut b.bild, p, s);
            b.bild.circle(p, 2.6, TINTE, s);
            for (n, u) in [Pt::new(1., 0.), Pt::new(0., 1.)].into_iter().enumerate() {
                b.abstand(innen, w.ort, u, &format!("not:{}:mass{n}", w.id), &w.name, None);
            }
            (Vec2::splat(2.6), format!("Ø {} mm", b.v.zahl(w.breite, 0)))
        };
        let p = b.at(w.ort);
        b.belegt.push(Rect::from_center_size(p, halb * 2.));
        notiz(b, p, halb, &[format!("{} · {}", w.name, w.art.name()), mass, uk], &format!("not:{}", w.id));
    }
}

/// Dachfenster, Lichtkuppeln, Ausstiege, Lüfter und Kamine.
fn einbauten(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    let innen = raender(&f.innen());
    // Öffnungen eines Schornsteins zeichnet der Zug.
    for s in dacheinbau::auswerten(b.v.book).into_iter().filter(|s| s.einbau.dach == d.id && !s.gefuehrt) {
        let e = &s.einbau;
        if s.umriss.len() < 3 {
            b.offen(format!("{} · {}: Die Lage ist nicht bestimmt.", f.name, e.name));
            continue;
        }
        b.fuellen(&aus_kontur(&s.umriss), PAPIER);
        ringlinie(b, &s.umriss, Strichart::Voll, Stift::Schnitt, TINTE);
        if let [p, _, q, _] = s.umriss[..] {
            b.linie(p, q, Strichart::Voll, Stift::Fein, TINTE);
        }
        b.erklaeren(Gruppe::Zeichen, "dacheinbau", "Öffnung oder Einbau im Dach", |d, stil| {
            let r = Rect::from_min_size(pos2(1.5, 0.), vec2(7., 5.));
            d.border(r, TINTE, Stift::Schnitt.mm(stil.massstab));
            d.line(r.left_top(), r.right_bottom(), Stift::Fein.mm(stil.massstab), TINTE);
        });
        let r = feld_von(b, &s.umriss);
        b.belegt.push(r.expand(0.6));
        let quer = s.lage.as_ref().map_or(Pt::new(1., 0.), |_| {
            let g = f.flaechen.get(s.stueck.unwrap_or(usize::MAX)).map_or(Pt::default(), |x| x.ebene.steigung());
            if g.dist(Pt::default()) > 1e-6 { richtung(Pt::default(), Pt::new(-g.y, g.x)) } else { Pt::new(1., 0.) }
        });
        for (n, u) in [quer, Pt::new(-quer.y, quer.x)].into_iter().enumerate() {
            b.abstand(&innen, e.ort, u, &format!("einbau:{}:mass{n}", e.id), &e.name, None);
        }
        let mut z = vec![format!("{} · {}", e.name, e.art.titel()), e.masstext()];
        let was = if e.art.lotrecht() { "über Dach" } else { "Kranz" };
        z.push(format!("{was} {}", b.mass(e.hoehe)));
        notiz(b, r.center(), r.size() * 0.5, &z, &format!("einbau:{}", e.id));
        for g in &s.gruende {
            b.offen(format!("{} · {}: {g}.", f.name, e.name));
        }
        if !s.offen.is_empty() {
            b.offen(format!("{} · {}: {} offen.", f.name, e.name, s.offen.join(", ")));
        }
    }
}
fn schornsteine(b: &mut Blatt, daecher: &[Flaeche]) {
    if b.v.book.schornsteine.zuege.is_empty() {
        return;
    }
    let stand = match schornstein::auswerten(b.v.doc, b.v.book) {
        Ok(s) => s,
        Err(e) => return b.offen(format!("Schornstein: {e}")),
    };
    let alle = zusammen(daecher.iter());
    let kanten = raender(&alle);
    for z in &stand.zuege {
        let zug = &z.angabe;
        let name = if zug.name.trim().is_empty() { "Schornstein".to_owned() } else { zug.name.clone() };
        if !super::raumflaechen::enthaelt(&alle, zug.ort) {
            continue;
        }
        let aussen = zug.umriss(zug.wandung());
        b.fuellen(&aus_kontur(&aussen), PAPIER);
        ringlinie(b, &aussen, Strichart::Voll, Stift::Tragend, TINTE);
        ringlinie(b, &zug.umriss(0.), Strichart::Voll, Stift::Ansicht, TINTE);
        let r = feld_von(b, &aussen);
        b.belegt.push(r.expand(0.6));
        for (n, u) in [Pt::new(1., 0.), Pt::new(0., 1.)].into_iter().enumerate() {
            b.abstand(&kanten, zug.ort, u, &format!("zug:{}:mass{n}", z.id), &name, None);
        }
        let (x, y) = zug.aussen();
        let mass = if zug.rund { format!("außen Ø {}", b.mass(x)) } else { format!("außen {} × {}", b.mass(x), b.mass(y)) };
        let t = [name, mass, format!("OK {}", b.v.kote(z.oben))];
        notiz(b, r.center(), r.size() * 0.5, &t, &format!("zug:{}", z.id));
    }
}

fn gauben(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    let innen = raender(&f.innen());
    for g in &d.gauben {
        let r = match g.rahmen(d) {
            Ok(r) => r,
            Err(e) => {
                b.offen(format!("{} · {}: {e}", f.name, g.art.titel()));
                continue;
            }
        };
        let m = (r.s0 + r.s1) * 0.5;
        let ring = if g.art == Gaubenart::Sattel {
            vec![r.punkt(r.s0, r.t0), r.punkt(r.s1, r.t0), r.punkt(r.s1, r.te), r.punkt(m, r.t1), r.punkt(r.s0, r.te)]
        } else {
            r.ecken().to_vec()
        };
        b.fuellen(&aus_kontur(&ring), PAPIER);
        ringlinie(b, &ring, Strichart::Voll, Stift::Schnitt, TINTE);
        let mut z = vec![
            format!("{} {}°", g.art.titel(), b.v.zahl(g.neigung, usize::from(g.neigung.fract() > 0.04))),
            format!("b {}, Front h {}", b.mass(g.breite), b.mass(g.hoehe)),
        ];
        if g.art == Gaubenart::Sattel {
            b.linie(r.punkt(m, r.t0), r.punkt(m, r.t1), Strichart::Voll, Stift::Schnitt, TINTE);
            z.push(format!("First {}", b.v.kote(f.null + r.r)));
        }
        z.push(format!("Traufe {}", b.v.kote(f.null + r.e)));
        let front = r.punkt(m, r.t0);
        let u = richtung(r.punkt(r.s0, r.t0), r.punkt(r.s1, r.t0));
        b.abstand(&innen, front, u, &format!("gaube:{}:mass0", g.id), g.art.titel(), None);
        b.abstand(&innen, front, Pt::new(-u.y, u.x), &format!("gaube:{}:mass1", g.id), g.art.titel(), None);
        let k = feld_von(b, &ring);
        b.belegt.push(k);
        notiz(b, k.center(), k.size() * 0.5, &z, &format!("gaube:{}", g.id));
    }
}

fn module(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    if b.v.book.solar.felder.is_empty() {
        return;
    }
    let innen = raender(&f.innen());
    for x in solar::auswerten(b.v.book).felder.into_iter().filter(|x| x.dach == d.id) {
        if let Some(e) = &x.fehler {
            b.offen(format!("{}: {e}", x.name));
            continue;
        }
        for p in x.plaetze.iter() {
            // Ein Modul, das hier nicht liegen darf, bleibt gestrichelt.
            let art = if p.grund.is_some() { Strichart::Verdeckt } else { Strichart::Voll };
            ringlinie(b, &p.ecken, art, Stift::Ansicht, TINTE);
            if p.grund.is_none() {
                b.linie(p.ecken[0], p.ecken[2], Strichart::Voll, Stift::Fein, GRAU);
            }
        }
        b.erklaeren(Gruppe::Zeichen, "solarmodul", "Solarmodul", |d, stil| {
            let r = Rect::from_min_size(pos2(1., 0.), vec2(8., 5.));
            d.border(r, TINTE, Stift::Ansicht.mm(stil.massstab));
            d.line(r.left_bottom(), r.right_top(), Stift::Fein.mm(stil.massstab), GRAU);
        });
        for (g, n) in x.gruende() {
            b.offen(format!("{}: {n} Module passen nicht, {g}.", x.name));
        }
        if !x.offen.is_empty() {
            b.offen(format!("{}: {} offen.", x.name, x.offen.join(", ")));
        }
        let Some(p) = x.plaetze.first() else { continue };
        let u = richtung(p.ecken[0], p.ecken[1]);
        for (n, u) in [u, richtung(p.ecken[1], p.ecken[2])].into_iter().enumerate() {
            b.abstand(&innen, p.ecken[0], u, &format!("feld:{}:mass{n}", x.id), &x.name, None);
        }
        let alle: Vec<Pt> = x.plaetze.iter().flat_map(|p| p.ecken).collect();
        let r = feld_von(b, &alle);
        b.belegt.push(r);
        let z = [format!("{} · {}", x.name, x.art.titel()), format!("{} × {}", x.anzahl, x.modul), format!("Modulneigung {}°", b.v.zahl(x.neigung, 0))];
        notiz(b, r.center(), r.size() * 0.5, &z, &format!("feld:{}", x.id));
    }
}

fn begruenung(b: &mut Blatt, f: &Feld) {
    let Some((d, g)) = f.dach.and_then(|d| Some((d, gruendach::finden(b.v.book, &d.id)?))) else { return };
    let e = match gruendach::auswerten(b.v.book, g) {
        Ok(e) => e,
        Err(t) => return b.offen(format!("{}: {t}", f.name)),
    };
    let bereich = |ist: &dyn Fn(Bereich) -> bool| {
        let r: Vec<Flaeche> = e.aufteilung.stuecke.iter().filter(|s| ist(s.bereich)).map(|s| aus_kontur(&s.ring)).collect();
        zusammen(r.iter())
    };
    let mut zeilen = Vec::new();
    for (i, x) in g.felder.iter().enumerate() {
        let gruen = bereich(&|b| b == Bereich::Feld(i));
        if inhalt(&gruen) < 0.01 {
            continue;
        }
        b.rand(&gruen, Strichart::Voll, Stift::Ansicht, TINTE);
        let mitte = kasten(raender(&gruen).into_iter().map(|k| k.0)).map_or(Pt::default(), |k| (k[0] + k[1]) * 0.5);
        let z = [fett(format!("{} · {}", x.name, x.art.name())), klein(format!("Begrünung d = {}", b.mass(x.schichten.dicke())))];
        let ort = b.stelle(&gruen, mitte, vec2(44., 8.));
        b.fest(ort, &z);
        zeilen.push(vec![x.name.clone(), x.art.name().to_owned(), b.v.zahl(inhalt(&gruen), 2)]);
        for (name, mm) in x.schichten.geplant() {
            zeilen.push(vec![String::new(), format!("{name} {} mm", dicke(mm, &b.stil)), String::new()]);
        }
    }
    let kies = bereich(&|b| b == Bereich::Kies);
    if inhalt(&kies) > 0.01 {
        b.rand(&kies, Strichart::Voll, Stift::Fein, TINTE);
        let t = if g.kies > 0. { format!("Kies {} mm", b.v.zahl(g.kies, 0)) } else { "Kies, Dicke offen".to_owned() };
        zeilen.push(vec!["Kiesstreifen".into(), t, b.v.zahl(inhalt(&kies), 2)]);
    }
    for x in &g.durchdringungen {
        let ring = x.ring(0.);
        ringlinie(b, &ring, Strichart::Voll, Stift::Schnitt, TINTE);
        let r = feld_von(b, &ring);
        b.belegt.push(r);
        let z = [x.name.clone(), format!("{} × {}", b.mass(x.breite), b.mass(x.tiefe))];
        notiz(b, r.center(), r.size() * 0.5, &z, &format!("durch:{}", x.id));
    }
    let spalten = [links("Fläche", 26.), links("Aufbau über der Abdichtung", 40.), rechts("m²", 16.)];
    let t = tabelle(&format!("Begrünung · {}", d.name), &spalten, &zeilen, &b.stil);
    b.tabellen.push(t);
}

fn sicherung(b: &mut Blatt, f: &Feld) {
    let Some(d) = f.dach else { return };
    let stand = dachsicherheit::auswerten(b.v.doc, b.v.book).daecher.into_iter().find(|s| s.id == d.id);
    let Some(s) = stand else {
        b.offen(format!("{}: Die Absturzsicherung ist nicht geplant.", f.name));
        return;
    };
    if let Some(e) = &s.fehler {
        b.offen(format!("{}: {e}", f.name));
        return;
    }
    let innen = raender(&f.innen());
    for x in &s.wege {
        for r in &x.baender {
            ringlinie(b, r, Strichart::Voll, Stift::Fein, TINTE);
        }
        if let Some(r) = x.baender.first() {
            let o = feld_von(b, r);
            notiz(b, o.center(), Vec2::splat(1.), &[format!("{} b {}", x.name, b.mass(x.breite))], &format!("weg:{}", x.id));
        }
    }
    for x in &s.seile {
        for w in x.ecken.windows(2) {
            b.linie(w[0], w[1], Strichart::Achse, Stift::Schnitt, TINTE);
        }
        b.erklaeren(Gruppe::Linie, "seilsystem", "Seilsystem", linienmuster(Strichart::Achse, Stift::Schnitt, TINTE));
    }
    for x in &s.gelaender {
        for w in &x.strecken {
            b.linie(w.von, w.bis, Strichart::Voll, Stift::Tragend, TINTE);
        }
        b.erklaeren(Gruppe::Linie, "dachgelaender", "Geländer am Dachrand", linienmuster(Strichart::Voll, Stift::Tragend, TINTE));
        if let Some(w) = x.strecken.first() {
            let m = b.at((w.von + w.bis) * 0.5);
            notiz(b, m, Vec2::splat(1.), &[format!("{} h {}", x.name, b.mass(x.hoehe))], &format!("gel:{}", x.id));
        }
    }
    for x in &s.faenge {
        b.linie(x.von, x.bis, Strichart::Verdeckt, Stift::Tragend, TINTE);
        b.erklaeren(Gruppe::Linie, "schneefang", "Schneefang", linienmuster(Strichart::Verdeckt, Stift::Tragend, TINTE));
        an_strecke(b, x.von, x.bis, format!("{} {}", x.name, b.mass(x.von.dist(x.bis))), &format!("fang:{}", x.id));
    }
    for x in &s.punkte {
        let p = b.at(x.ort);
        let w = b.breite(Stift::Schnitt);
        anschlag(&mut b.bild, p, w);
        b.erklaeren(Gruppe::Zeichen, "anschlagpunkt", "Anschlagpunkt", |d, stil| anschlag(d, pos2(5., 2.5), Stift::Schnitt.mm(stil.massstab)));
        b.belegt.push(Rect::from_center_size(p, Vec2::splat(3.4)));
        for (n, u) in [Pt::new(1., 0.), Pt::new(0., 1.)].into_iter().enumerate() {
            b.abstand(&innen, x.ort, u, &format!("anschlag:{}:mass{n}", x.id), &x.name, None);
        }
        notiz(b, p, Vec2::splat(1.6), &[x.name.clone()], &format!("anschlag:{}", x.id));
    }
    if !s.sichert {
        b.offen(format!("{}: Keine Sicherung gegen Absturz im Modell.", f.name));
    }
    for x in &s.befunde {
        if x.stufe != dachsicherheit::Stufe::Hinweis {
            b.offen(format!("{}: {}", f.name, x.text));
        }
    }
    b.offen(dachsicherheit::KEIN_NACHWEIS);
}
fn anschlag(d: &mut Drawing, p: Pos2, w: f32) {
    d.circle(p, 1.5, PAPIER, 0.);
    d.circle(p, 1.5, TINTE, w);
    d.circle(p, 0.6, TINTE, 0.);
}

/// Flächen, Hoch- und Tiefpunkte und Dachlinien.
fn tabellen(b: &mut Blatt, felder: &[Feld]) {
    let mut zeilen = Vec::new();
    for f in felder {
        let k = f.dach.and_then(|d| b.kennung.zu(&Bauteil::Dach(d.id.clone()))).map_or("offen".to_owned(), |a| a.kuerzel.clone());
        let (grund, dach) = f.flaechen.iter().fold((0., 0.), |s, x| (s.0 + x.grundflaeche(), s.1 + f.geneigt(x)));
        zeilen.push(vec![k, f.name.clone(), b.v.zahl(grund, 2), b.v.zahl(dach, 2)]);
    }
    if !zeilen.is_empty() {
        let spalten = [links("Aufbau", 15.), links("Dach", 31.), rechts("Grund m²", 18.), rechts("Dach m²", 18.)];
        let t = tabelle("Dachflächen", &spalten, &zeilen, &b.stil);
        b.tabellen.push(t);
        // Auch wenn ein höheres Dach den Rand verdeckt, steht seine Höhe hier.
        let zeilen: Vec<Vec<String>> = felder
            .iter()
            .map(|f| {
                let [tief, hoch] = f.hoehen();
                vec![f.name.clone(), b.v.kote(tief), b.v.kote(hoch)]
            })
            .collect();
        let spalten = [links("Dach", 38.), rechts("Tiefpunkt", 22.), rechts("Hochpunkt", 22.)];
        let t = tabelle("Höhen der Dachflächen", &spalten, &zeilen, &b.stil);
        b.tabellen.push(t);
    }
    let mut zeilen = Vec::new();
    for f in felder {
        let mut je = std::collections::BTreeMap::<Linienart, f64>::new();
        for l in linien(&f.flaechen) {
            *je.entry(l.art).or_default() += l.laenge();
        }
        let attika = f.dach.is_some_and(|d| d.attika.is_some());
        for (art, m) in je {
            let name = match art {
                Linienart::Traufe | Linienart::Ortgang if attika => format!("{} an der Attika", art.titel()),
                _ => art.titel().to_owned(),
            };
            zeilen.push(vec![f.name.clone(), name, b.v.zahl(m, 2)]);
        }
    }
    if !zeilen.is_empty() {
        let t = tabelle("Dachlinien, wahre Länge", &[links("Dach", 31.), links("Linie", 33.), rechts("m", 18.)], &zeilen, &b.stil);
        b.tabellen.push(t);
    }
}

/// Fläche der Dachplatte ohne Dach darüber.
#[cfg(test)]
pub(super) fn ohne_dach(b: &Book) -> f64 {
    let alle: Vec<Flaeche> = felder(b).0.iter().map(Feld::grund).collect();
    dachplatte(b).map_or(0., |p| inhalt(&abziehen(&aus_kontur(p), &zusammen(alle.iter()))))
}
