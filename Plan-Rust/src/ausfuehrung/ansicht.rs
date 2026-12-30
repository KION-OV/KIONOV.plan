//! PLN-14 · Ausführungsansichten 1:50 mit Höhenketten, Öffnungsnummern,
//! Oberflächen, Gelände, Entwässerung, Sockel und Dachrändern. Maße jeder
//! Öffnung kommen aus [`super::oeffnung`], also dieselben Werte wie im
//! Grundriss und im Schnitt.
use super::feder::{enthaelt, vereint, vieleck, Feder, Linie};
use super::hoehe::{Angabe, Stand};
use super::kennung::{Art, Bauteil, Verzeichnis};
use super::mass::{self, KETTENABSTAND};
use super::oeffnung::{self, Oeffnung};
use super::rohbau;
use super::schnitt::geschossteil;
use super::schnittdaten::{geschosse, hoehe_an, Gelaende, Geschoss};
use super::stift::{Stift, Strichart, ANGABE};
use super::Stil;
use crate::ausbau::geometrie::{abziehen, inhalt, schneiden, Flaeche};
use crate::baukoerper::dach::{daecher, rand};
use crate::baukoerper::wandform::schichtung::geformt;
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::Oberflaeche;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::planblatt::width;
use crate::planbuch::blattangaben::Bereich;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::planbuch::{dachbild, hoehen::dachhoehen};
use eframe::egui::{pos2, vec2, Rect};
use std::collections::BTreeMap;

pub(crate) const NAME: &str = "ausfuehrungsansicht";

pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "AA",
    massstaebe: &[50, 100],
    titel: |m, _, objekt| {
        let seite = match objekt {
            "0" => m.t("Süd", "Sud", "South", "Sud"),
            "1" => m.t("West", "Ovest", "West", "Ouest"),
            "2" => m.t("Nord", "Nord", "North", "Nord"),
            "3" => m.t("Ost", "Est", "East", "Est"),
            _ => "–",
        };
        format!("{}  ·  {seite}", m.t("Ausführungsansicht", "Prospetto esecutivo", "Construction elevation", "Façade d’exécution"))
    },
    angebot: |_, b| {
        let n = if b.house.is_some() { 4 } else { 0 };
        (0..n).map(|i| Angebot { objekt: i.to_string(), massstab: 50, im_satz: true }).collect()
    },
    zeichnen: |v: &Vorlage<'_>| {
        let dir = v.objekt.parse::<u8>().ok().filter(|d| *d < 4).ok_or("Diese Ansicht gibt es nicht.")?;
        let (f, daten) = blatt(v.doc, v.book, dir, Stil::aus(v))?;
        let angaben = f.angaben(&daten.verzeichnis, Bereich::Ansicht(dir));
        Ok(Zeichnung { bild: f.d, verweise: f.verweise, offen: daten.offen, angaben })
    },
    ausfuehrung: true,
};

/// Lage quer zum Blick und Nähe zum Betrachter.
fn ax(dir: u8, p: Pt) -> (f64, f64) {
    match dir {
        0 => (p.x, p.y),
        1 => (p.y, -p.x),
        2 => (-p.x, -p.y),
        _ => (-p.y, p.x),
    }
}
/// Umkehrung von [`ax`].
fn punkt(dir: u8, s: f64, nah: f64) -> Pt {
    match dir {
        0 => Pt::new(s, nah),
        1 => Pt::new(-nah, s),
        2 => Pt::new(-s, -nah),
        _ => Pt::new(nah, -s),
    }
}

/// Sichtbare Fläche in einer Ebene quer zum Blick.
pub(super) struct Feld {
    pub nah: f64,
    pub flaeche: Flaeche,
    /// Äußerste Schicht mit Kürzel. `None` bei Deckenrändern.
    pub oberflaeche: Option<String>,
    /// Unterkante des Außenputzes am Sockel.
    pub sockel: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ansichtsoeffnung {
    pub geschoss: usize,
    pub o: Oeffnung,
    pub s: [f64; 2],
    pub unten: f64,
    pub oben: f64,
    pub nah: f64,
    pub sichtbar: bool,
}

/// Rohr mit Lage und Höhen im Blick.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rohrzeile {
    pub text: String,
    pub s: f64,
    pub z: [f64; 2],
}

pub(crate) struct Ansichtsdaten {
    pub verzeichnis: Verzeichnis,
    pub geschosse: Vec<Geschoss>,
    pub(super) felder: Vec<Feld>,
    pub oeffnungen: Vec<Ansichtsoeffnung>,
    /// Name, Höhe und ob der Rand eine Attika ist.
    pub dachraender: Vec<(String, f64, bool)>,
    pub rohre: Vec<Rohrzeile>,
    pub gelaende: Option<Gelaende>,
    /// Außenkanten des Gebäudes quer zum Blick.
    pub breite: [f64; 2],
    pub offen: Vec<String>,
}

impl Ansichtsdaten {
    pub fn lesen(doc: &Doc, book: &Book, dir: u8) -> Result<Self, String> {
        let h = book.house.as_ref().ok_or("Die Ausführungsansicht braucht ein Gebäude mit Geschossen.")?;
        let verzeichnis = Verzeichnis::lesen(doc, book);
        let ax = |p: Pt| ax(dir, p);
        let mut offen: Vec<String> = Vec::new();
        let mut dazu = |t: String| {
            if !offen.contains(&t) {
                offen.push(t);
            }
        };
        let geschosse = geschosse(book);
        let giebel = crate::baukoerper::dach::giebel_ansicht(doc, book, ax);
        // Gleiche Ebene und gleiche Oberfläche ergeben eine Fläche ohne Fuge.
        let mut ebenen: BTreeMap<(i64, Option<String>), (Vec<Flaeche>, Option<f64>)> = BTreeMap::new();
        let mut oeffnungen = Vec::new();
        for g in &geschosse {
            let plan = h.doc(doc, g.ix);
            let aussen: Vec<&Item> = plan
                .items
                .iter()
                .filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 1e-3)
                .filter(|w| verzeichnis.wand(w.id).is_none_or(|a| a.art != Art::Innenwand))
                .collect();
            let alle = oeffnung::alle(plan, book, g.ix);
            for w in &aussen {
                let (mut s, nah) = lage(w, &ax);
                if !quer(w, &ax) {
                    // An der Ecke reicht die Fläche bis zur Außenkante.
                    let ecke = |v: &&&Item| {
                        let nahe = |p: Pt| [w.a, w.b].iter().any(|q| p.dist(*q) < w.thick * 0.6);
                        v.id != w.id && quer(v, &ax) && (nahe(v.a) || nahe(v.b))
                    };
                    for v in aussen.iter().filter(ecke) {
                        let (t, _) = lage(v, &ax);
                        s = [s[0].min(t[0]), s[1].max(t[1])];
                    }
                }
                // Der Putz deckt den Deckenrand über einer geschosshohen Wand.
                let krone = g.okff + w.height;
                let oben = if krone > g.ukd - 0.01 { krone.max(g.okrd_darueber()) } else { krone };
                let mut teile = Vec::new();
                let schnitte: Vec<&Item> = plan.items.iter().filter(|o| o.kind.is_opening() && o.host == w.id).collect();
                if let Some(form) = geformt(book, w, &schnitte).filter(|_| book.glaswaende.zu(w.id).is_none()) {
                    for f in form.ansicht(|p| ax(p).1).iter().filter(|f| f.oeffnung.is_none()) {
                        teile.extend(f.streifen.iter().map(|t| vieleck(&t.map(|(p, z)| [ax(p).0, g.okff + z]))));
                    }
                    teile.push(rechteck(s, [g.uk_platte, g.okff]));
                } else {
                    teile.push(rechteck(s, [g.uk_platte, oben]));
                }
                for t in giebel.iter().filter(|t| t.wand == (g.ix, w.id)) {
                    teile.extend(t.flaechen.iter().map(|f| vieleck(f)));
                }
                let teile = teile.into_iter().filter(|t| inhalt(t).abs() > 1e-6);
                let stoff = oberflaeche(doc, book, &verzeichnis, w, g.ix, h);
                if stoff.is_none() {
                    dazu(format!("{}: Die Oberfläche einer Außenwand ist nicht festgelegt.", g.name));
                }
                let feld = ebenen.entry(((nah * 1000.).round() as i64, stoff)).or_default();
                feld.0.extend(teile);
                // Mit Untergeschoss liegt dieser Abschluss unter der Erde.
                if g.ix == 0 && h.datum.ground == 0 {
                    feld.1 = feld.1.or(rohbau::aufbau(book, w).map(|s| g.okff - f64::from(s.ground) / 1000.));
                }
                for o in alle.iter().filter(|o| o.wand == w.id) {
                    let (p, q) = (ax(o.a).0, ax(o.b).0);
                    if (p - q).abs() < 0.02 {
                        continue;
                    }
                    oeffnungen.push(Ansichtsoeffnung {
                        geschoss: g.ix,
                        s: [p.min(q), p.max(q)],
                        unten: g.okff + o.bruestung,
                        oben: g.okff + o.sturz(),
                        nah,
                        sichtbar: true,
                        o: o.clone(),
                    });
                }
            }
            // Deckenränder vor den Wänden, etwa eine auskragende Platte.
            let umriss = &h.levels[g.ix].plate.outline;
            for (i, &p) in umriss.iter().enumerate() {
                let ((s, t), (u, v)) = (ax(p), ax(umriss[(i + 1) % umriss.len()]));
                if (s - u).abs() > 1e-3 {
                    let nah = ((t.min(v) * 1000.).round() as i64) - 1;
                    let teil = rechteck([s.min(u), s.max(u)], [g.uk_platte, g.okrd]);
                    ebenen.entry((nah, None)).or_default().0.push(teil);
                }
            }
        }
        let felder: Vec<Feld> = ebenen
            .into_iter()
            .map(|((nah, oberflaeche), (teile, sockel))| Feld {
                nah: nah as f64 / 1000.,
                flaeche: vereint(&teile),
                oberflaeche,
                sockel,
            })
            .collect();
        if oeffnungen.is_empty() && felder.is_empty() {
            return Err("Keine projizierbare Fassade.".into());
        }
        let verdeckt = |nah: f64, p: [f64; 2]| felder.iter().any(|f| f.nah > nah + 2e-3 && enthaelt(&f.flaeche, p));
        for o in &mut oeffnungen {
            let z = (o.unten + o.oben) * 0.5;
            o.sichtbar = [0.1, 0.5, 0.9].iter().any(|t| !verdeckt(o.nah, [o.s[0] + (o.s[1] - o.s[0]) * t, z]));
        }

        let sichtbar = dachbild::koerper(doc, book, ax);
        let mut dachraender: Vec<(String, f64, bool)> = Vec::new();
        for d in dachhoehen(book).into_iter().filter(|d| sichtbar.iter().any(|k| !k.hinten && d.koerper.contains(&k.id))) {
            dachraender.push((if d.flach { "OK Dachhaut" } else { "Traufe" }.into(), d.traufe, false));
            if d.first > d.traufe + 0.0005 {
                dachraender.push((if d.flach { "Hochpunkt" } else { "OK First" }.into(), d.first, false));
            }
        }
        let mut rohre = Vec::new();
        for d in daecher(book) {
            let null = crate::baukoerper::dach::wand::ebene_von(book, d).map_or(0., |ix| h.z(ix));
            if let Some(z) = d.attika_oben() {
                dachraender.push((String::new(), null + z, true));
            }
            let laeufe = rand::laeufe(book, d);
            for l in &laeufe {
                for o in &l.offen {
                    dazu(format!("Dachrinne: {}", o.text()));
                }
            }
            for r in rand::rohre(book, d, &laeufe) {
                for o in &r.offen {
                    dazu(format!("{}: {}", r.rohr.name, o.text()));
                }
                let Some(k) = r.koerper() else { continue };
                let z = k.dreiecke.iter().flatten().map(|p| p.1).fold([f64::MAX, f64::MIN], |z, q| [z[0].min(q), z[1].max(q)]);
                let (s, nah) = ax(r.ort);
                if verdeckt(nah, [s, (z[0] + z[1]) * 0.5]) {
                    continue;
                }
                let d = r.rohr.masse.durchmesser.map(|d| format!(" Ø {d:.0} mm")).unwrap_or_default();
                let name = if r.rohr.name.trim().is_empty() { "Fallrohr" } else { r.rohr.name.trim() };
                rohre.push(Rohrzeile { text: format!("{name}{d}"), s, z });
            }
        }
        dachraender.sort_by(|a, b| a.1.total_cmp(&b.1));
        dachraender.dedup_by(|a, b| a.0 == b.0 && a.2 == b.2 && (a.1 - b.1).abs() < 0.0005);
        if book.regenwasser.rinnen.is_empty() && book.regenwasser.fallrohre.is_empty() {
            dazu("Dachentwässerung: Rinnen und Fallrohre sind nicht angelegt.".into());
        }
        if felder.iter().any(|f| f.sockel.is_some()) {
            dazu("Sockel: Die Oberfläche unter dem Außenputz ist nicht festgelegt.".into());
        } else {
            dazu("Sockel: Der untere Abschluss des Außenputzes ist nicht festgelegt.".into());
        }
        if !book.schornsteine.zuege.is_empty() || !book.dacheinbauten.liste.is_empty() {
            dazu("Schornsteine und Dacheinbauten sind in dieser Ansicht nicht gezeichnet.".into());
        }
        let breite = felder
            .iter()
            .flat_map(|f| f.flaeche.iter().flatten().flatten())
            .fold([f64::MAX, f64::MIN], |b, p| [b[0].min(p[0]), b[1].max(p[0])]);
        // Das Gelände steht in der Ebene der vordersten Außenwand.
        let vorn = felder.iter().filter(|f| f.oberflaeche.is_some()).map(|f| f.nah).fold(f64::MIN, f64::max);
        let mut gelaende = None;
        if !book.site.hat_gelaende() {
            dazu("Gelände: Es sind keine Geländehöhen aufgenommen.".into());
        } else if vorn > f64::MIN {
            match book.site.koordination() {
                Err(e) => dazu(format!("Gelände: {e}")),
                Ok(k) => {
                    let null = book.site.projektnull();
                    let s0 = breite[0] - 2.;
                    let zug = |o| {
                        let z = k.profil(o, punkt(dir, s0, vorn), punkt(dir, breite[1] + 2., vorn));
                        z.into_iter().map(|z| z.into_iter().map(|[x, h]| [s0 + x, h - null]).collect()).collect()
                    };
                    let planung = (book.site.gelaende_geplant() == Some(true)).then(|| zug(Oberflaeche::Planung));
                    if planung.is_none() {
                        dazu("Gelände: Eine Planung ist nicht festgelegt. Gezeichnet ist der Bestand.".into());
                    }
                    gelaende = Some(Gelaende { bestand: zug(Oberflaeche::Bestand), planung });
                }
            }
        }
        Ok(Self { verzeichnis, geschosse, felder, oeffnungen, dachraender, rohre, gelaende, breite, offen })
    }
}

fn rechteck(s: [f64; 2], z: [f64; 2]) -> Flaeche {
    vieleck(&[[s[0], z[0]], [s[1], z[0]], [s[1], z[1]], [s[0], z[1]]])
}
/// Läuft die Wand in Blickrichtung?
fn quer(w: &Item, ax: &impl Fn(Pt) -> (f64, f64)) -> bool {
    (ax(w.a).0 - ax(w.b).0).abs() < 1e-3
}
/// Ausdehnung quer zum Blick und Nähe der vordersten Kante.
fn lage(w: &Item, ax: &impl Fn(Pt) -> (f64, f64)) -> ([f64; 2], f64) {
    let e = (w.b - w.a) * w.a.dist(w.b).max(1e-9).recip();
    let n = Pt::new(-e.y, e.x) * (w.thick * 0.5);
    let ecken = [w.a + n, w.b + n, w.b - n, w.a - n].map(ax);
    ecken.iter().fold(([f64::MAX, f64::MIN], f64::MIN), |(s, t), p| ([s[0].min(p.0), s[1].max(p.0)], t.max(p.1)))
}
/// Fassadenbekleidung, sonst die äußerste Schicht des Wandaufbaus.
fn oberflaeche(doc: &Doc, book: &Book, v: &Verzeichnis, w: &Item, ix: usize, h: &crate::gebaeude::House) -> Option<String> {
    let bekleidet = book.fassaden.liste.values().find(|f| {
        f.wand == w.id || {
            // Eine Fassade läuft über mehrere Geschosse ab ihrer Bezugswand.
            (0..h.levels.len()).any(|von| {
                let bezug = h.doc(doc, von).items.iter().find(|i| i.id == f.wand);
                let gleich = bezug.is_some_and(|b| {
                    let nah = |p: Pt, q: Pt| p.dist(q) < 0.01;
                    nah(b.a, w.a) && nah(b.b, w.b) || nah(b.a, w.b) && nah(b.b, w.a)
                });
                gleich && (von..von + f.geschosse).contains(&ix)
            })
        }
    });
    if let Some(f) = bekleidet {
        return Some(f.typ.name.clone());
    }
    let a = v.wand(w.id)?;
    match a.art {
        Art::Glaswand => Some(format!("{} · {}", a.titel, a.kuerzel)),
        _ => a.schichten.first().map(|s| format!("{} · {}", s.name, a.kuerzel)),
    }
}

/// Zeichnung mit ihren Werten.
pub(super) fn blatt(doc: &Doc, book: &Book, dir: u8, stil: Stil) -> Result<(Feder, Ansichtsdaten), String> {
    let a = Ansichtsdaten::lesen(doc, book, dir)?;
    let mut f = Feder::neu(stil);
    let ax = |p: Pt| ax(dir, p);
    let daecher = dachbild::koerper(doc, book, ax);
    let erde = erdreich(&a);
    dach(&mut f, &daecher, true);
    // Von hinten nach vorn, damit die vordere Fläche verdeckt.
    for (i, feld) in a.felder.iter().enumerate() {
        f.decken(&feld.flaeche);
        let sichtbar = abziehen(&feld.flaeche, &erde);
        f.rand(&sichtbar, Stift::Ansicht);
        if let Some(z) = feld.sockel {
            sockellinie(&mut f, feld, &sichtbar, z);
        }
        let bis = a.felder.get(i + 1).map_or(f64::INFINITY, |n| n.nah);
        for o in a.oeffnungen.iter().filter(|o| o.nah >= feld.nah - 1e-3 && o.nah < bis - 1e-3) {
            if (o.nah - feld.nah).abs() < 1.1e-3 && feld.oberflaeche.is_some() {
                oeffnung_zeichnen(&mut f, doc, book, o);
            }
        }
    }
    dach(&mut f, &daecher, false);
    vorgesetzt(&mut f, doc, book, dir, &a);
    // Teile unter Gelände bleiben als verdeckte Kanten sichtbar.
    let haus = vereint(&a.felder.iter().map(|f| f.flaeche.clone()).collect::<Vec<_>>());
    for ring in schneiden(&haus, &erde).iter().flatten() {
        let mut ring = ring.clone();
        ring.extend(ring.first().copied());
        f.linienzug(&ring, Linie::Verdeckt, Stift::Ansicht);
    }
    gelaende(&mut f, &a);
    let r = f.d.bounds();
    if !r.is_finite() {
        return Err("Keine projizierbare Fassade.".into());
    }
    f.achsen(book, ax);
    beschriften(&mut f, book, &a, &daecher);
    hoehen(&mut f, &a, r);
    f.fusszeilen(&["Öffnungen mit Rohbaumaß Breite / Höhe, Brüstung ab Oberkante Fertigfußboden.".to_owned()]);
    Ok((f, a))
}

fn dach(f: &mut Feder, daecher: &[dachbild::Dachkoerper], hinten: bool) {
    for k in daecher.iter().filter(|k| k.hinten == hinten) {
        for (t, _) in &k.dreiecke {
            f.decken(&vieleck(t));
        }
        for &[p, q] in &k.kanten {
            f.strecke(p, q, Strichart::Voll, Stift::Ansicht);
        }
    }
}

fn sockellinie(f: &mut Feder, feld: &Feld, sichtbar: &Flaeche, z: f64) {
    let punkte = feld.flaeche.iter().flatten().flatten();
    let [l, r] = punkte.fold([f64::MAX, f64::MIN], |b, p| [b[0].min(p[0]), b[1].max(p[0])]);
    let n = ((r - l) / 0.05).ceil().max(1.) as usize;
    let mut zug = Vec::new();
    for i in 0..=n {
        let p = [l + (r - l) * i as f64 / n as f64, z];
        let innen = [p[0].clamp(l + 1e-4, r - 1e-4), z];
        if enthaelt(sichtbar, innen) {
            zug.push(p);
        } else {
            f.zug(&zug, Strichart::Voll, Stift::Mass);
            zug.clear();
        }
    }
    f.zug(&zug, Strichart::Voll, Stift::Mass);
}

fn oeffnung_zeichnen(f: &mut Feder, doc: &Doc, book: &Book, o: &Ansichtsoeffnung) {
    let kasten = |s: [f64; 2], z: [f64; 2]| [[s[0], z[0]], [s[1], z[0]], [s[1], z[1]], [s[0], z[1]], [s[0], z[0]]];
    let aussen = kasten(o.s, [o.unten, o.oben]);
    f.decken(&vieleck(&aussen[..4]));
    f.zug(&aussen, Strichart::Voll, Stift::Ansicht);
    let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, o.geschoss));
    let teil = |id: u32| plan.items.iter().find(|i| i.id == id);
    let rahmen = teil(o.o.id).zip(teil(o.o.wand)).and_then(|(i, w)| crate::schichten::rahmen_an(w, book, i));
    let Some(r) = rahmen else { return };
    let (s, z) = ([o.s[0] + r.fuge, o.s[1] - r.fuge], [o.unten + r.unten, o.oben - r.oben]);
    if s[1] - s[0] < 0.1 || z[1] - z[0] < 0.1 {
        return;
    }
    f.zug(&kasten(s, z), Strichart::Voll, Stift::Mass);
    let innen = |s: [f64; 2], b: f64| [s[0] + b, s[1] - b];
    match r.division {
        // Zweiflügelig nur, wenn die Fensterfamilie es so festlegt.
        Some(d) if d.right > 1e-6 => {
            let m = s[0] + d.rim + d.left;
            f.zug(&kasten([s[0] + d.rim, m], innen(z, d.rim)), Strichart::Voll, Stift::Mass);
            f.zug(&kasten([m + d.post, s[1] - d.rim], innen(z, d.rim)), Strichart::Voll, Stift::Mass);
        }
        _ => f.zug(&kasten(innen(s, 0.065), innen(z, 0.065)), Strichart::Voll, Stift::Mass),
    }
}

/// Bauteile vor der Wand: Bekleidung, Vorbauten, Hallen, Balkone, Dachrand.
fn vorgesetzt(f: &mut Feder, doc: &Doc, book: &Book, dir: u8, a: &Ansichtsdaten) {
    let ax = |p: Pt| ax(dir, p);
    for t in crate::fassade::ansicht::ansicht(doc, book, ax) {
        for [p, q] in t.kanten {
            f.strecke(p, q, Strichart::Voll, Stift::Mass);
        }
    }
    for (mut umriss, _) in crate::vorbau::ansicht(doc, book, ax) {
        f.decken(&vieleck(&umriss));
        umriss.extend(umriss.first().copied());
        f.zug(&umriss, Strichart::Voll, Stift::Ansicht);
    }
    for t in crate::halle::ansicht(book, ax) {
        for d in &t.dreiecke {
            f.decken(&vieleck(d));
        }
        for [p, q] in t.kanten {
            f.strecke(p, q, Strichart::Voll, Stift::Mass);
        }
    }
    for t in crate::balkon::ansicht(doc, book, ax) {
        let r = rechteck(t.s, t.z);
        f.decken(&r);
        f.rand(&r, Stift::Ansicht);
    }
    for (_, k) in rand::koerper(doc, book) {
        let punkte = || k.dreiecke.iter().flatten();
        let nah = punkte().map(|p| ax(p.0).1).fold(f64::MIN, f64::max);
        let n = punkte().count().max(1) as f64;
        let m = punkte().fold([0., 0.], |m, p| [m[0] + ax(p.0).0 / n, m[1] + p.1 / n]);
        if a.felder.iter().any(|f| f.nah > nah + 2e-3 && enthaelt(&f.flaeche, m)) {
            continue;
        }
        let teile: Vec<_> = k
            .dreiecke
            .iter()
            .map(|t| vieleck(&t.map(|(p, z)| [ax(p).0, z])))
            .filter(|t| inhalt(t).abs() > 1e-7)
            .collect();
        let umriss = vereint(&teile);
        f.decken(&umriss);
        f.rand(&umriss, Stift::Mass);
    }
}

/// Alles unter dem maßgebenden Gelände.
fn erdreich(a: &Ansichtsdaten) -> Flaeche {
    let Some(g) = &a.gelaende else { return Vec::new() };
    let teile: Vec<_> = g
        .massgebend()
        .iter()
        .filter(|z| z.len() > 1)
        .map(|z| {
            let mut ring = z.clone();
            ring.extend([[z[z.len() - 1][0], -100.], [z[0][0], -100.]]);
            vieleck(&ring)
        })
        .collect();
    vereint(&teile)
}

fn gelaende(f: &mut Feder, a: &Ansichtsdaten) {
    let Some(g) = &a.gelaende else { return };
    let mut zeigen = |zuege: &Vec<Vec<[f64; 2]>>, linie: Linie, stift, name: &str, key: &str| {
        for z in zuege {
            f.linienzug(z, linie, stift);
        }
        if let Some(z) = hoehe_an(zuege, a.breite[1] + 1.) {
            let p = f.at([a.breite[1] + 1., z]);
            f.text(p + vec2(0., 3.2), name, ANGABE, false, 0., key, p);
        }
    };
    if let Some(p) = &g.planung {
        zeigen(&g.bestand, Linie::Bestand, Stift::Ansicht, "Gelände Bestand", "gelaende:bestand");
        zeigen(p, Linie::Planung, Stift::Tragend, "Gelände Planung", "gelaende:planung");
    } else {
        zeigen(&g.bestand, Linie::Bestand, Stift::Tragend, "Gelände Bestand", "gelaende:bestand");
    }
    for (i, seite) in [(0, -1_f32), (1, 1.)] {
        if let Some(z) = hoehe_an(g.massgebend(), a.breite[i]) {
            let p = f.at([a.breite[i], z]) + vec2(seite * 5., 0.);
            f.kote(p, z, Stand::Fertig, Some(Angabe::Gelaende), "", true, seite > 0., &format!("gelaende:{i}"));
        }
    }
}

fn beschriften(f: &mut Feder, book: &Book, a: &Ansichtsdaten, sichtbare: &[dachbild::Dachkoerper]) {
    let daecher_vorn: Vec<Flaeche> =
        sichtbare.iter().filter(|k| !k.hinten).flat_map(|k| k.dreiecke.iter().map(|(t, _)| vieleck(t))).collect();
    for o in a.oeffnungen.iter().filter(|o| o.sichtbar) {
        let p = f.at([(o.s[0] + o.s[1]) * 0.5, (o.unten + o.oben) * 0.5]);
        let key = |t: &str| format!("oeffnung:{}:{t}", o.o.id);
        f.text(p + vec2(0., -3.9), &o.o.nummer, ANGABE, true, 0., &key("nummer"), p);
        let stil = f.stil;
        let [breite, hoehe] = [o.o.breite, o.o.hoehe].map(|m| mass::klartext(mass::mm(m), &stil));
        let mut gross = format!("{breite} / {hoehe}");
        // In einer schmalen Öffnung steht die gemeinsame Einheit einmal.
        if width(&gross, ANGABE, false) + 4. > stil.mm(o.s[1] - o.s[0]) {
            if let (Some((zahl, e)), Some((_, einheit))) = (breite.rsplit_once(' '), hoehe.rsplit_once(' ')) {
                if e == einheit {
                    gross = format!("{zahl} / {hoehe}");
                }
            }
        }
        f.text(p, &gross, ANGABE, false, 0., &key("masse"), p);
        if !o.o.bodentief() {
            f.kuerzel.insert(Angabe::Bruestung);
            oeffnung::bruestung(&mut f.d, &stil, &o.o, false, p + vec2(0., 3.9), 0., p);
        }
    }
    let mut sockel: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    // Eine Oberfläche steht einmal je Fläche, neben den Öffnungen.
    for (i, feld) in a.felder.iter().enumerate() {
        let Some(t) = &feld.oberflaeche else { continue };
        let vorn = |p: [f64; 2]| {
            !a.felder[i + 1..].iter().any(|g| enthaelt(&g.flaeche, p))
                && !daecher_vorn.iter().any(|t| enthaelt(t, p))
        };
        for (n, teil) in feld.flaeche.iter().enumerate() {
            let Some(p) = freie_stelle(teil, a, &vorn) else { continue };
            let q = f.at(p);
            f.text(q, t, ANGABE, false, 0., &format!("oberflaeche:{i}:{n}"), q);
        }
        if let Some(z) = feld.sockel {
            let punkte = feld.flaeche.iter().flatten().flatten();
            let r = punkte.fold(f64::MIN, |r, p| r.max(p[0]));
            let ueber = a.gelaende.as_ref().and_then(|g| hoehe_an(g.massgebend(), r - 0.6)).is_none_or(|h| z > h);
            if ueber && vorn([r - 0.6, z]) {
                let ort = sockel.entry(mass::mm(z)).or_insert((r, i));
                if r > ort.0 {
                    *ort = (r, i);
                }
            }
        }
    }
    // Gleiche Höhe an mehreren Wandflächen steht einmal, am weitesten rechts.
    for (z, (r, i)) in sockel {
        let z = z as f64 / 1000.;
        f.kote(f.at([r - 0.6, z]), z, Stand::Fertig, None, "UK Außenputz, Sockel", true, false, &format!("sockel:{i}"));
    }
    for d in daecher(book) {
        let sichtbar = sichtbare.iter().filter(|k| !k.hinten && d.flaechen.contains(&k.id));
        let groesste = sichtbar.max_by(|p, q| flaeche(p).total_cmp(&flaeche(q))).filter(|k| flaeche(k) > 0.5);
        let Some(k) = groesste else { continue };
        let Some(s) = d.dachtyp().schichten.first() else { continue };
        let punkte: Vec<_> = k.dreiecke.iter().flat_map(|t| t.0).collect();
        let n = punkte.len().max(1) as f64;
        let m = punkte.iter().fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
        let kuerzel = a.verzeichnis.zu(&Bauteil::Dach(d.id.clone())).map(|a| format!(" · {}", a.kuerzel)).unwrap_or_default();
        // Auf einer schmalen Dachfläche steht der Name darüber.
        let auf_dach = |p: [f64; 2]| k.dreiecke.iter().any(|(t, _)| enthaelt(&vieleck(t), p));
        let mut m = m;
        let passt = [-0.9, 0., 0.9].iter().all(|d| [-0.13, 0.13].iter().all(|h| auf_dach([m[0] + d, m[1] + h])));
        if !passt {
            let oben = |x: f64| (0..400).map(|i| m[1] + 0.02 * f64::from(i)).filter(|z| auf_dach([x, *z])).fold(m[1], f64::max);
            m[1] = [-0.9, 0., 0.9].iter().map(|d| oben(m[0] + d)).fold(m[1], f64::max) + 0.18;
        }
        let p = f.at(m);
        f.text(p, &format!("{}{kuerzel}", s.0), ANGABE, false, 0., &format!("dach:{}:oberflaeche", d.id), p);
    }
    for (i, r) in a.rohre.iter().enumerate() {
        let p = f.at([r.s, r.z[0] + (r.z[1] - r.z[0]) * 0.35]);
        f.text(p + vec2(3.2, 0.), &r.text, ANGABE, false, -std::f32::consts::FRAC_PI_2, &format!("fallrohr:{i}"), p);
    }
}
fn flaeche(k: &dachbild::Dachkoerper) -> f64 {
    k.dreiecke.iter().map(|(t, _)| inhalt(&vieleck(t)).abs()).sum()
}
/// Stelle ohne Öffnung und ohne Wand davor. Gesucht wird auf einem Raster von
/// oben links.
fn freie_stelle(teil: &[Vec<[f64; 2]>], a: &Ansichtsdaten, vorn: &impl Fn([f64; 2]) -> bool) -> Option<[f64; 2]> {
    let flaeche: Flaeche = vec![teil.to_vec()];
    let b = teil.iter().flatten().fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |b, p| {
        [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])]
    });
    if b[1] - b[0] < 1.5 {
        return None;
    }
    let frei = |s: f64, z: f64| {
        a.oeffnungen.iter().all(|o| s + 1. < o.s[0] || s - 1. > o.s[1] || z + 0.2 < o.unten || z - 0.2 > o.oben)
    };
    let geht = |s: f64, z: f64| {
        // Auch über und unter der Schrift bleibt Platz zur nächsten Kante.
        let stellen = [-0.9, 0., 0.9].iter().flat_map(|d| [-0.16, 0., 0.16].map(|h| [s + d, z + h]));
        stellen.into_iter().all(|p| enthaelt(&flaeche, p) && vorn(p)) && frei(s, z)
    };
    for i in 1..20 {
        let z = b[3] - (b[3] - b[2]) * f64::from(i) / 20.;
        for j in 1..20 {
            let s = b[0] + (b[1] - b[0]) * f64::from(j) / 20.;
            if geht(s, z) {
                return Some([s, z]);
            }
        }
    }
    None
}

fn hoehen(f: &mut Feder, a: &Ansichtsdaten, r: Rect) {
    let (Some(unten), Some(oben)) = (a.geschosse.first(), a.geschosse.last()) else { return };
    let ende = a.dachraender.iter().map(|d| d.1).fold(oben.okrd_darueber(), f64::max);
    for links in [true, false] {
        let mut z = vec![oben.okrd_darueber()];
        for g in &a.geschosse {
            z.push(g.okff);
            let sichtbar = a.oeffnungen.iter().filter(|o| o.sichtbar && o.geschoss == g.ix);
            let rand = if links {
                sichtbar.min_by(|p, q| p.s[0].total_cmp(&q.s[0]))
            } else {
                sichtbar.max_by(|p, q| p.s[1].total_cmp(&q.s[1]))
            };
            z.extend(rand.iter().flat_map(|o| [o.unten, o.oben]));
        }
        let (x, bis, key) = if links { (r.left() - 9., 8., "hoehen:links") } else { (r.right() + 9., -8., "hoehen:rechts") };
        f.hoehenkette(x, &z, bis, key);
    }
    let x = r.left() - 9. - KETTENABSTAND;
    let mut geschoss: Vec<f64> = a.geschosse.iter().map(|g| g.okff).collect();
    geschoss.push(oben.okff + oben.hoehe);
    f.hoehenkette(x, &geschoss, 5., "hoehen:geschoss");
    f.misst("hoehen:geschoss", a.geschosse.iter().map(|g| (g.okff, geschossteil(g.ix))));
    let x = x - KETTENABSTAND;
    f.hoehenkette(x, &[unten.okff, ende], 5., "hoehen:gesamt");
    f.misst("hoehen:gesamt", [(ende, geschossteil(oben.ix))]);
    for g in &a.geschosse {
        f.soll(format!("{}: OK Fertigfußboden", g.name), true, [a.breite[0], g.okff], geschossteil(g.ix), None);
    }
    f.soll("Oberkante des Gebäudes".into(), true, [a.breite[0], ende], geschossteil(oben.ix), None);
    let mut spalten = super::feder::Kotenspalten::default();
    let mut kote = |z: f64, stand, angabe, name: &str, key: String| {
        let y = f.at([0., z]).y;
        let versatz = spalten.versatz(y, true);
        let p = pos2(x - 16. - versatz, y);
        let w = f.breite(Stift::Mass);
        // In der zweiten Spalte liefe die Linie durch den Text der ersten.
        let bis = if versatz > 0. { p.x + 3. } else { x - 2. };
        f.d.line(p + vec2(-3., 0.), pos2(bis, p.y), w, super::stift::GRAU);
        f.kote(p, z, stand, angabe, name, true, false, &key);
    };
    for g in &a.geschosse {
        kote(g.okff, Stand::Fertig, Some(Angabe::Fertigboden), &g.name, format!("kote:{}:okff", g.ix));
    }
    for (i, (name, z, attika)) in a.dachraender.iter().enumerate() {
        kote(*z, Stand::Fertig, attika.then_some(Angabe::Dachrand), name, format!("kote:dach:{i}"));
    }
}
