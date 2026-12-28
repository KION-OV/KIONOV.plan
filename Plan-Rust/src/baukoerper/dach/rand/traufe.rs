//! BIM-13 · Fußpfette und Traufbrett an den sichtbaren Traufen eines
//! Sparrendachs.
//!
//! Die Angaben gelten für alle Traufen eines Dachs. Aufsicht, 3D, Schnitt,
//! Mengen und IFC lesen dieselben Körper, die Wand endet unter der
//! Fußpfette. Kein Maß ist vorbelegt, was fehlt, bleibt offen.
//!
//! Festlegungen der Geometrie, keine Bemessung:
//! * Die Fußpfette steht lotrecht. Ihre äußere obere Kante greift um die
//!   Kerventiefe in den Sparren, rechtwinklig zu ihm gemessen.
//! * Das Traufbrett sitzt an den Sparrenköpfen, seine Außenseite liegt in der
//!   Dachkante. Seine Oberkante schließt außen an die Schicht über dem Sparren
//!   an. Die Rinne hängt davor.
//! * An Ecken laufen beide auf Gehrung.
//! * Kerve und Sparrenkopf werden vom Sparrenholz nicht abgezogen.
use super::*;
use crate::baukoerper::dach::wand::{eben, gegen, ohne, und, Kopf, REST};

const HOLZ: [u8; 3] = [196, 154, 104];

/// Maße in Millimetern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fusspfette {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Einschnitt im Sparren, rechtwinklig zu seiner Unterseite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerve: Option<f64>,
    /// Außenseite der Pfette ab der Außenwandflucht, positiv nach innen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstand: Option<f64>,
    /// Überstand über die Wandflucht am Giebel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auskragung: Option<f64>,
}
/// Maße in Millimetern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Traufbrett {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Traufholz {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfette: Option<Fusspfette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brett: Option<Traufbrett>,
}
impl Traufholz {
    pub fn leer(&self) -> bool {
        *self == Self::default()
    }
}

/// Dicke der Schichten über den Sparren und Höhe der Sparren in Metern,
/// rechtwinklig zum Dach.
pub(crate) fn sparren(t: &Dachtyp) -> Option<(f64, f64)> {
    let i = t.schichten.iter().position(|s| s.0.starts_with("Sparren"))?;
    let ueber: f64 = t.schichten[..i].iter().map(|s| s.1).sum();
    Some((ueber / 1000., t.schichten[i].1 / 1000.))
}

/// Prüft die Angaben am Dach.
pub(crate) fn pruefen(d: &Dach) -> R<()> {
    let grenzen = |bauteil: &str, werte: &[(Option<f64>, f64, f64, &str)]| -> R<()> {
        for &(wert, von, bis, was) in werte {
            if wert.is_some_and(|v| !(von..=bis).contains(&v)) {
                return Err(format!("{bauteil} · {was} zwischen {von} und {bis} mm eingeben.").replace('-', "−"));
            }
        }
        Ok(())
    };
    if let Some(p) = d.traufholz.pfette {
        grenzen("Fußpfette", &[
            (p.breite, 20., 500., "Breite"),
            (p.hoehe, 20., 600., "Höhe"),
            (p.kerve, 0., 150., "Kerventiefe"),
            (p.abstand, -3000., 1000., "Abstand von der Außenwandflucht"),
            (p.auskragung, 0., 3000., "Überstand am Giebel"),
        ])?;
        let rand = d.ueberstand * 1000. + 1e-6;
        if p.abstand.is_some_and(|a| -a > rand) {
            return Err("Die Fußpfette liegt außerhalb der Dachkante. Zuerst ihren Abstand ändern.".into());
        }
        if p.auskragung.is_some_and(|a| a > rand) {
            return Err("Die Fußpfette ragt am Giebel über das Dach hinaus. Zuerst ihren Überstand ändern.".into());
        }
    }
    if let Some(b) = d.traufholz.brett {
        grenzen("Traufbrett", &[(b.dicke, 5., 100., "Dicke"), (b.hoehe, 20., 600., "Höhe")])?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holzart {
    Pfette,
    Brett,
}
impl Holzart {
    /// Deutsch, Italienisch, Englisch, Französisch.
    pub fn titel(self, sprache: usize) -> &'static str {
        let namen = match self {
            Self::Pfette => ["Fußpfette", "Banchina", "Eaves purlin", "Panne sablière"],
            Self::Brett => ["Traufbrett", "Tavola di gronda", "Fascia board", "Planche de rive"],
        };
        namen[sprache.min(3)]
    }
}

/// Ein gerades Stück zwischen zwei Ecken oder Enden.
#[derive(Clone, Debug)]
pub(crate) struct Stueck {
    /// Außen am Anfang, außen am Ende, innen am Ende, innen am Anfang.
    pub grund: [Pt; 4],
    /// Unter- und Oberkante über dem Bezugsgeschoss.
    pub unten: f64,
    pub oben: f64,
    /// Länge in der Mitte des Querschnitts.
    pub laenge: f64,
    pub volumen: f64,
}
impl Stueck {
    pub fn koerper(&self, null: f64) -> Koerper {
        let mut k = Koerper::neu(HOLZ);
        k.saeule(&ccw(self.grund.to_vec()), &[self.oben + null; 4], &[self.unten + null; 4], |_| true);
        k
    }
}
/// Fußpfette oder Traufbrett eines Dachs.
#[derive(Clone, Debug)]
pub(crate) struct Holz {
    pub art: Holzart,
    pub ix: usize,
    /// Bezugsgeschoss über Projekt-Null.
    null: f64,
    /// Breite oder Dicke und Höhe in Millimetern.
    pub quer: (Option<f64>, Option<f64>),
    /// Nur mit vollständigem Querschnitt und vollständiger Höhenlage.
    pub stuecke: Vec<Stueck>,
    /// Gerade Stücke, auch ohne Querschnitt.
    pub anzahl: usize,
    pub laenge: Option<f64>,
    /// Waagerechte Auflagerbreite des Sparrens auf der Pfette in Metern.
    pub auflager: Option<f64>,
    pub offen: Vec<Offen>,
}
impl Holz {
    pub fn volumen(&self) -> Option<f64> {
        (self.laenge.is_some() && !self.stuecke.is_empty()).then(|| self.stuecke.iter().map(|s| s.volumen).sum())
    }
    /// Ein Körper je Stück, Höhen über Projekt-Null.
    pub fn koerper(&self) -> Vec<Koerper> {
        self.stuecke.iter().map(|s| s.koerper(self.null)).collect()
    }
}

/// Sichtbare Traufen, in gerader Flucht gleicher Höhe zusammengefasst.
fn gerade(d: &Dach, f: &[Flaeche]) -> Vec<Abschnitt> {
    let mut v = abschnitte(f);
    let neigung = |a: &Abschnitt| d.teile[a.teil].neigung;
    'neu: loop {
        for i in 0..v.len() {
            for j in 0..v.len() {
                let (p, q) = (v[i], v[j]);
                if i != j
                    && p.b.dist(q.a) < 1e-6
                    && cross(p.richtung(), q.richtung()).abs() < 1e-9
                    && dot(p.richtung(), q.richtung()) > 0.
                    && (p.z - q.z).abs() < 1e-4
                    && (neigung(&p) - neigung(&q)).abs() < 1e-9
                {
                    v[i].b = q.b;
                    v.remove(j);
                    continue 'neu;
                }
            }
        }
        return v;
    }
}

/// Fußpfette und Traufbrett eines Dachs, soweit eingetragen.
pub(crate) fn hoelzer(book: &Book, d: &Dach) -> Vec<Holz> {
    let mut out = Vec::new();
    let Some(ix) = wand::ebene_von(book, d).filter(|_| !d.traufholz.leer()) else { return out };
    let null = wand::hoehe_von(book, ix);
    let leer = |art, quer| Holz {
        art,
        ix,
        null,
        quer,
        stuecke: Vec::new(),
        anzahl: 0,
        laenge: None,
        auflager: None,
        offen: Vec::new(),
    };
    if let Some(p) = d.traufholz.pfette {
        out.push(leer(Holzart::Pfette, (p.breite, p.hoehe)));
    }
    if let Some(b) = d.traufholz.brett {
        out.push(leer(Holzart::Brett, (b.dicke, b.hoehe)));
    }
    let Some((ueber, hoch)) = sparren(d.dachtyp()).filter(|_| d.attika.is_none()) else {
        let grund = if d.attika.is_some() { Offen::HinterAttika } else { Offen::Sparren };
        out.iter_mut().for_each(|h| h.offen.push(grund));
        return out;
    };
    let traufen = d.flaechen().map(|f| gerade(d, &f)).unwrap_or_default();
    for h in &mut out {
        if traufen.is_empty() {
            h.offen.push(Offen::Traufe);
            continue;
        }
        h.anzahl = traufen.len();
        match h.art {
            Holzart::Pfette => pfette(h, d, &traufen, d.traufholz.pfette.unwrap_or_default(), ueber, hoch),
            Holzart::Brett => brett(h, d, &traufen, ueber),
        }
    }
    out
}

/// Enden eines Stücks: Lage an der Traufe und Längsversatz der Gehrung je
/// Meter Abstand davor.
struct Enden {
    t: [f64; 2],
    k: [f64; 2],
}
impl Enden {
    fn punkt(&self, a: &Abschnitt, ende: usize, s: f64) -> Pt {
        a.a + a.richtung() * (self.t[ende] + s * self.k[ende]) + a.normale() * s
    }
    /// Körper zwischen den Abständen `aussen` und `innen` vor der Traufe.
    /// Bleibt zwischen zwei Gehrungen keine Länge, entfällt er.
    fn stueck(&self, a: &Abschnitt, aussen: f64, innen: f64, unten: f64, oben: f64) -> Option<Stueck> {
        let u = a.richtung();
        let grund = [self.punkt(a, 0, aussen), self.punkt(a, 1, aussen), self.punkt(a, 1, innen), self.punkt(a, 0, innen)];
        if dot(grund[1] - grund[0], u) < 1e-6 || dot(grund[2] - grund[3], u) < 1e-6 {
            return None;
        }
        let mitte = (aussen + innen) * 0.5;
        let laenge = self.punkt(a, 0, mitte).dist(self.punkt(a, 1, mitte));
        Some(Stueck { grund, unten, oben, laenge, volumen: laenge * (aussen - innen) * (oben - unten) })
    }
}

fn brett(h: &mut Holz, d: &Dach, traufen: &[Abschnitt], ueber: f64) {
    for (wert, was) in [(h.quer.0, Offen::Dicke), (h.quer.1, Offen::Hoehe)] {
        if wert.is_none() {
            h.offen.push(was);
        }
    }
    h.laenge = Some(traufen.iter().map(Abschnitt::laenge).sum());
    let (Some(dicke), Some(hoehe)) = h.quer else { return };
    for a in traufen {
        let enden = Enden { t: [0., a.laenge()], k: [ecke(traufen, a, 0).1, ecke(traufen, a, 1).1] };
        let oben = a.z - ueber / d.teile[a.teil].neigung.to_radians().cos();
        h.stuecke.extend(enden.stueck(a, 0., -dicke / 1000., oben - hoehe / 1000., oben));
    }
}

fn pfette(h: &mut Holz, d: &Dach, traufen: &[Abschnitt], p: Fusspfette, ueber: f64, hoch: f64) {
    for (wert, was) in [
        (p.breite, Offen::Breite),
        (p.hoehe, Offen::Hoehe),
        (p.kerve, Offen::Kerve),
        (p.abstand, Offen::Abstand),
    ] {
        if wert.is_none() {
            h.offen.push(was);
        }
    }
    let (Some(breite), Some(abstand)) = (p.breite, p.abstand) else { return };
    // Abstand der Außenseite von der Traufe, nach innen negativ.
    let aussen = -(d.randmass() + abstand / 1000.);
    let innen = aussen - breite / 1000.;
    let mitte = (aussen + innen) * 0.5;
    let mut laenge = 0.;
    for a in traufen {
        let len = a.laenge();
        let e = [ecke(traufen, a, 0), ecke(traufen, a, 1)];
        let mut enden = Enden { t: [0., len], k: [e[0].1, e[1].1] };
        // Am Giebel endet die Pfette in der Wandflucht oder ragt darüber hinaus.
        let haus = crate::platte::strecken(&d.umriss, a.a + a.normale() * mitte, a.b + a.normale() * mitte);
        let lo = haus.iter().map(|s| s.0).fold(f64::MAX, f64::min);
        let hi = haus.iter().map(|s| s.1).fold(f64::MIN, f64::max);
        if lo > hi {
            continue;
        }
        let ragt = m(p.auskragung);
        for (i, frei) in [(0, lo > 1e-6), (1, hi < len - 1e-6)] {
            if e[i].0 == Ecke::Ende && frei {
                enden.t[i] = if i == 0 { (lo - ragt).max(0.) } else { (hi + ragt).min(len) };
                if p.auskragung.is_none() && !h.offen.contains(&Offen::Auskragung) {
                    h.offen.push(Offen::Auskragung);
                }
            }
        }
        laenge += enden.punkt(a, 0, mitte).dist(enden.punkt(a, 1, mitte));
        let (Some(hoehe), Some(kerve)) = (p.hoehe, p.kerve) else { continue };
        let neigung = d.teile[a.teil].neigung.to_radians();
        let oben = a.z - aussen * neigung.tan() - (ueber + hoch - kerve / 1000.) / neigung.cos();
        h.stuecke.extend(enden.stueck(a, aussen, innen, oben - hoehe / 1000., oben));
        let auf = (kerve / 1000. / neigung.sin()).min(breite / 1000.);
        h.auflager = Some(h.auflager.map_or(auf, |x: f64| x.min(auf)));
    }
    h.laenge = (!h.offen.contains(&Offen::Auskragung)).then_some(laenge);
}

/// Körper unter der Fußpfette enden an ihrer Unterkante. Was darüber noch bis
/// zur Dachunterseite reichte, entfällt.
pub(crate) fn unter_pfetten(koepfe: Vec<Kopf>, stuecke: &[Stueck]) -> Vec<Kopf> {
    let mut v = koepfe;
    for s in stuecke {
        let ring = ccw(s.grund.to_vec());
        v = v.into_iter().flat_map(|k| unter(k, &ring, s)).collect();
    }
    v
}
fn unter(k: Kopf, ring: &[Pt], s: &Stueck) -> Vec<Kopf> {
    let innen = und(k.ring.clone(), ring);
    let hoch = innen.iter().map(|&p| k.oben.at(p)).fold(f64::MIN, f64::max);
    if innen.is_empty() || s.oben <= k.unten + 1e-6 || s.unten >= hoch - 1e-6 {
        return vec![k];
    }
    let mut out = Vec::new();
    let mut dazu = |ring: Vec<Pt>, oben: Ebene| {
        if signed(&ring).abs() > REST && ring.iter().any(|&p| oben.at(p) > k.unten + 1e-6) {
            out.push(Kopf { lage: k.lage, ring: ccw(ring), unten: k.unten, oben });
        }
    };
    for p in ohne(k.ring.clone(), ring) {
        dazu(p, k.oben);
    }
    // Wo das Dach höher liegt als die Unterkante der Pfette.
    let hoeher = Ebene { gx: -k.oben.gx, gy: -k.oben.gy, c: s.unten - k.oben.c };
    dazu(clip(&innen, hoeher), eben(s.unten));
    dazu(clip(&innen, gegen(hoeher)), k.oben);
    out
}
/// Stücke der Fußpfette für den Wandanschluss.
pub(crate) fn pfettenstuecke(book: &Book, d: &Dach) -> Vec<Stueck> {
    hoelzer(book, d).into_iter().filter(|h| h.art == Holzart::Pfette).flat_map(|h| h.stuecke).collect()
}

/// Ausführung in Worten: Querschnitt, Höhenlage und Auflager.
fn ausfuehrung(h: &Holz, sprache: usize) -> String {
    let s = |t: [&'static str; 4]| t[sprache.min(3)];
    let mut text = Vec::new();
    if let (Some(b), Some(hoehe)) = h.quer {
        text.push(format!("{} × {} mm", mm(b), mm(hoehe)));
    }
    if let Some(z) = h.stuecke.iter().map(|x| x.unten).reduce(f64::min) {
        text.push(format!("{} {z:.3} m", s(["UK über FFB", "intradosso su pavimento", "underside above floor", "sous-face sur sol fini"])));
    }
    if let Some(a) = h.auflager {
        text.push(format!("{} {} mm", s(["Auflager Sparren", "appoggio puntone", "rafter bearing", "appui du chevron"]), mm(a * 1000.)));
    }
    let t = text.join(" · ");
    if sprache == 2 { t } else { t.replace('.', ",") }
}

/// Tabelle der Mengenliste. Ohne Fußpfette und Traufbrett entfällt sie.
pub(crate) fn tabelle(book: &Book, meta: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let sprache = meta.lang as usize;
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| meta.t(a, b, c, d).to_owned();
    let offen = s("offen", "da definire", "open", "à définir");
    let zahl = |v: Option<f64>, n: usize| match v {
        None => offen.clone(),
        Some(v) if sprache == 2 => format!("{v:.n$}"),
        Some(v) => format!("{v:.n$}").replace('.', ","),
    };
    let mut rows = Vec::new();
    for d in daecher(book) {
        for h in hoelzer(book, d) {
            let text = ausfuehrung(&h, sprache);
            rows.push(vec![
                book.level_label(h.ix, meta.lang, false),
                d.name.clone(),
                h.art.titel(sprache).to_owned(),
                if text.is_empty() { offen.clone() } else { text },
                h.anzahl.to_string(),
                zahl(h.laenge, 2),
                zahl(h.volumen(), 3),
                if h.offen.is_empty() {
                    "–".to_string()
                } else {
                    h.offen.iter().map(|o| o.texte()[sprache.min(3)]).collect::<Vec<_>>().join(", ")
                },
            ]);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(crate::mengen::Table {
        title: s("Fußpfette und Traufbrett", "Banchina e tavola di gronda", "Eaves purlin and fascia board", "Panne sablière et planche de rive"),
        columns: vec![
            s("Ebene", "Piano", "Storey", "Niveau"),
            s("Dach", "Copertura", "Roof", "Toiture"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Ausführung", "Esecuzione", "Type", "Exécution"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            s("Offen", "Da definire", "Open", "À définir"),
        ],
        rows,
        info: s(
            "Fußpfette in ihrer Achse, Traufbrett an der Dachkante gemessen. Ein Stück je gerader Traufe. Kerve und Sparrenkopf sind vom Sparren nicht abgezogen. Entwurf ohne Bemessung.",
            "Banchina misurata in asse, tavola di gronda lungo il bordo del tetto. Un pezzo per gronda rettilinea. L'intaglio e la testa non sono detratti dal puntone. Progetto senza dimensionamento.",
            "Purlin measured on its axis, fascia board along the roof edge. One piece per straight eaves. Birdsmouth and rafter head are not deducted from the rafter. Design without sizing.",
            "Panne mesurée à l'axe, planche de rive au bord du toit. Une pièce par égout droit. L'entaille et la tête ne sont pas déduites du chevron. Projet sans dimensionnement.",
        ),
    })
}

/// Eine Zeile je Bauteil für Mengenanzeige und Arbeitsbereich.
pub(crate) fn zeile(h: &Holz) -> String {
    let wert = |v: Option<f64>, n: usize, einheit: &str| {
        v.map_or("offen".to_string(), |v| format!("{v:.n$} {einheit}").replace('.', ","))
    };
    let text = ausfuehrung(h, 0);
    let menge = format!("Länge {} · Volumen {}", wert(h.laenge, 2, "m"), wert(h.volumen(), 3, "m³"));
    if text.is_empty() { menge } else { format!("{text} · {menge}") }
}
pub(crate) fn offen(h: &Holz) -> String {
    h.offen.iter().map(|o| o.text()).collect::<Vec<_>>().join(", ")
}
pub(super) fn bericht(book: &Book, d: &Dach) -> String {
    let mut s = String::new();
    for h in hoelzer(book, d) {
        s += &format!("{} · {}", h.art.titel(0), zeile(&h));
        if !h.offen.is_empty() {
            s += &format!(" · offen: {}", offen(&h));
        }
        s.push('\n');
    }
    s
}

/// Aufsicht: Das Traufbrett liegt an der Dachkante. Die Fußpfette ist vom
/// Dach verdeckt und deshalb gestrichelt.
pub(super) fn zeichnen(p: &Painter, book: &Book, d: &Dach, map: impl Fn(Pt) -> Pos2) {
    let strich = Stroke::new(1_f32, Color32::from_rgb(150, 104, 56));
    for h in hoelzer(book, d) {
        for s in &h.stuecke {
            let q = s.grund.map(&map);
            for i in 0..4 {
                let kante = [q[i], q[(i + 1) % 4]];
                if h.art == Holzart::Pfette {
                    p.add(Shape::dashed_line(&kante, strich, 5., 3.));
                } else {
                    p.line_segment(kante, strich);
                }
            }
        }
    }
}
