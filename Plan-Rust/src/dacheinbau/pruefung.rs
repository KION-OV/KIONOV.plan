//! Lage im Dach, Öffnungsumriss, Prüfungen und Abstände.
//!
//! Geprüft wird immer gegen das aktuelle Dachmodell und in beide Richtungen:
//! Überschneiden sich zwei Einbauten, sind beide ungültig, gleich in welcher
//! Reihenfolge sie entstanden sind. Abstände gelten in der Dachebene.
use super::*;
use crate::baukoerper::dach::{bereinigen, daecher, innen, linien, signed, tonne, umschliesst, wand, Dach, Ebene, Flaeche, Linie, Linienart};
use crate::baukoerper::{Body, Cut};

/// So viel Dachfläche bleibt zwischen Öffnung und Kante der Fläche, Gaube oder
/// nächster Öffnung mindestens stehen, damit der Dachkörper baubar bleibt.
/// Kein fachlicher Mindestabstand.
pub(super) const STEG: f64 = 0.01;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Achsenkreuz in der Dachebene, Nullpunkt in der Mitte des Einbaus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lage {
    pub ort: Pt,
    pub ebene: Ebene,
    /// Waagerecht entlang der Traufe.
    u: Pt,
    /// Waagerechte Richtung bergauf.
    m: Pt,
    pub cos: f64,
    pub sin: f64,
}
impl Lage {
    fn neu(ort: Pt, ebene: Ebene) -> Self {
        let g = ebene.steigung();
        let s = g.dist(Pt::default());
        let m = if s > 1e-9 { g * (1. / s) } else { Pt::new(0., 1.) };
        let cos = 1. / (1. + s * s).sqrt();
        Self { ort, ebene, u: Pt::new(m.y, -m.x), m, cos, sin: s * cos }
    }
    /// Punkt über dem Bezugsgeschoss: `x` entlang der Traufe, `y` bergauf in
    /// der Dachebene, `h` senkrecht dazu.
    pub fn punkt(&self, x: f64, y: f64, h: f64) -> (Pt, f64) {
        let p = self.ort + self.u * x + self.m * (y * self.cos - h * self.sin);
        (p, self.ebene.at(self.ort) + y * self.sin + h * self.cos)
    }
    /// Waagerechter Versatz ab der Mitte.
    pub fn grund(&self, x: f64, y: f64) -> Pt {
        self.ort + self.u * x + self.m * y
    }
    /// Grundrisspunkt in wahren Längen der Dachebene.
    fn eben(&self, p: Pt) -> Pt {
        let d = p - self.ort;
        Pt::new(dot(d, self.u), dot(d, self.m) / self.cos)
    }
}

impl Einbau {
    /// Umriss um die Mitte, gegen den Uhrzeigersinn. Rund ist ein 24-Eck mit
    /// der Fläche des Kreises, damit die Mengen stimmen.
    pub(super) fn kontur(&self) -> Vec<(f64, f64)> {
        if self.rund {
            let schritt = std::f64::consts::TAU / ECKEN as f64;
            let r = self.breite * 0.5 * (schritt / schritt.sin()).sqrt();
            // Halber Schritt, damit das 24-Eck eine Kante zur Traufe dreht.
            return (0..ECKEN)
                .map(|i| ((i as f64 + 0.5) * schritt).sin_cos())
                .map(|(s, c)| (r * c, r * s))
                .collect();
        }
        let (b, l) = (self.breite * 0.5, self.laenge * 0.5);
        vec![(-b, -l), (b, -l), (b, l), (-b, l)]
    }
    fn umriss(&self, l: &Lage) -> Vec<Pt> {
        let cos = if self.art.lotrecht() { 1. } else { l.cos };
        self.kontur().into_iter().map(|(x, y)| l.grund(x, y * cos)).collect()
    }
}

/// Abstand zum nächsten Punkt eines Hindernisses, in der Dachebene.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Abstand {
    pub zu: String,
    pub meter: f64,
}

/// Einbau am aktuellen Dach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stand {
    pub einbau: Einbau,
    pub dachname: String,
    /// Bezugsgeschoss des Dachs.
    pub ebene: Option<usize>,
    pub flaechenname: String,
    pub neigung: f64,
    /// Nummer des Dachflächenstücks, in dem die Mitte liegt.
    pub stueck: Option<usize>,
    pub lage: Option<Lage>,
    /// Dachdicke, lotrecht gemessen.
    pub dicke: f64,
    /// BIM-36: So viel tiefer als die Ebene des Einbaus liegt ein Tonnendach
    /// höchstens unter seinem Rand. Sonst null.
    pub tiefer: f64,
    /// Öffnung im Grundriss, gegen den Uhrzeigersinn.
    pub umriss: Vec<Pt>,
    /// Öffnungsfläche in der Dachebene.
    pub flaeche: f64,
    /// Durchbruch in der Dachplatte darunter, wenn der Aufbau darauf liegt.
    pub platte: Option<platte::Durchbruch>,
    /// Warum der Einbau nicht passt. Leer, wenn er gültig ist.
    pub gruende: Vec<String>,
    /// Der Größe nach.
    pub abstaende: Vec<Abstand>,
    pub offen: Vec<String>,
    /// BIM-37: Öffnung eines Schornsteins. Körper und Angaben gehören dem Zug.
    pub gefuehrt: bool,
}
impl Stand {
    /// BIM-38: Glas und Rahmen, sobald die Sprossenteilung feststeht.
    pub fn glas(&self) -> Option<crate::vorbau::glas::Glasmengen> {
        let e = &self.einbau;
        e.verglasung.as_ref().filter(|_| self.gueltig()).map(|v| v.mengen(e.breite, e.laenge))
    }
    pub fn gueltig(&self) -> bool {
        self.gruende.is_empty()
    }
    pub fn meldung(&self) -> Option<String> {
        (!self.gueltig()).then(|| format!("{} {}", self.einbau.name, self.gruende.join(", ")))
    }
    fn neu(e: &Einbau, d: Option<&Dach>) -> Self {
        let mut offen = Vec::new();
        if e.abstand.is_none() {
            offen.push("Mindestabstand".to_owned());
        }
        if !e.art.oeffnungen().is_empty() && e.oeffnung.is_none() {
            offen.push("Öffnungsart".to_owned());
        }
        if e.art.verglast() && e.verglasung.is_none() {
            offen.push("Sprossenteilung".to_owned());
        }
        if e.produkt.is_none() {
            offen.push("Hersteller und Kennwerte".to_owned());
        }
        Self {
            einbau: e.clone(),
            dachname: d.map_or(String::new(), |d| d.name.clone()),
            ebene: None,
            flaechenname: String::new(),
            neigung: 0.,
            stueck: None,
            lage: None,
            dicke: 0.,
            tiefer: 0.,
            umriss: Vec::new(),
            flaeche: 0.,
            platte: None,
            gruende: Vec::new(),
            abstaende: Vec::new(),
            offen,
            gefuehrt: false,
        }
    }
}

/// Abstand zweier Strecken, null bei Berührung.
fn strecken_abstand(a: Pt, b: Pt, c: Pt, d: Pt) -> f64 {
    let seite = |p: Pt, q: Pt, x: Pt| cross(q - p, x - p);
    if seite(a, b, c) * seite(a, b, d) < 0. && seite(c, d, a) * seite(c, d, b) < 0. {
        return 0.;
    }
    let punkt = |p: Pt, a: Pt, b: Pt| {
        let u = b - a;
        let l = dot(u, u);
        let t = if l > 0. { (dot(p - a, u) / l).clamp(0., 1.) } else { 0. };
        p.dist(a + u * t)
    };
    punkt(a, c, d).min(punkt(b, c, d)).min(punkt(c, a, b)).min(punkt(d, a, b))
}
/// Abstand eines geschlossenen Umrisses zu einem Punkt, einer Strecke oder
/// einem zweiten Umriss.
fn zug_abstand(umriss: &[Pt], q: &[Pt]) -> f64 {
    if q.is_empty() || innen(umriss, q[0]) || (q.len() > 2 && innen(q, umriss[0])) {
        return 0.;
    }
    let kanten = |p: &[Pt]| -> Vec<(Pt, Pt)> {
        match p {
            [a] => vec![(*a, *a)],
            [a, b] => vec![(*a, *b)],
            _ => (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect(),
        }
    };
    let zweite = kanten(q);
    kanten(umriss)
        .into_iter()
        .flat_map(|(a, b)| zweite.iter().map(move |&(c, d)| strecken_abstand(a, b, c, d)))
        .fold(f64::INFINITY, f64::min)
}

/// Abschnitte einer Dachlinie, die auf dem Rand der Fläche liegen.
fn am_rand(l: &Linie, ring: &[Pt]) -> Vec<[Pt; 2]> {
    let kante = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let laenge = a.dist(b);
        let u = (b - a) * (1. / laenge);
        if cross(u, l.a - a).abs() > 1e-6 || cross(u, l.b - a).abs() > 1e-6 {
            return None;
        }
        let (s, t) = (dot(l.a - a, u), dot(l.b - a, u));
        let (s, t) = (s.min(t).max(0.), s.max(t).min(laenge));
        (t - s > 1e-6).then(|| [a + u * s, a + u * t])
    };
    (0..ring.len()).filter_map(kante).collect()
}
/// Name einer Dachlinie. Am Flachdach zählt der Rand, nicht seine Rolle.
fn linienname(d: &Dach, f: &[Flaeche], l: &Linie, neigung: f64) -> &'static str {
    let mitte = (l.a + l.b) * 0.5;
    let u = (l.b - l.a) * (1e-3 / l.a.dist(l.b));
    let quer = Pt::new(-u.y, u.x);
    let belegt = |p: Pt| f.iter().any(|x| innen(&x.ring, p));
    let aussen = !(belegt(mitte + quer) && belegt(mitte - quer));
    match l.art {
        Linienart::Versatz => "Versatz",
        _ if aussen && d.attika.is_some() => "Attika",
        _ if aussen && neigung <= FLACH_BIS => "Dachrand",
        art => art.titel(),
    }
}
fn gleiche_ebene(a: &Flaeche, b: &Flaeche) -> bool {
    let (x, y) = (a.ebene, b.ebene);
    (x.gx - y.gx).abs() < 1e-7 && (x.gy - y.gy).abs() < 1e-7 && (x.c - y.c).abs() < 1e-6
}
fn aufzaehlung(t: &[&str]) -> String {
    match t {
        [] => String::new(),
        [a] => (*a).to_owned(),
        [vorn @ .., z] => format!("{} und {z}", vorn.join(", ")),
    }
}

/// Prüft alle Einbauten eines Dachs, in der Reihenfolge der Liste.
fn pruefen(d: &Dach, liste: &[Einbau]) -> Vec<Stand> {
    let hier: Vec<&Einbau> = liste.iter().filter(|e| e.dach == d.id).collect();
    let mut out: Vec<Stand> = hier.iter().map(|e| Stand::neu(e, Some(d))).collect();
    if out.is_empty() {
        return out;
    }
    let f = d.flaechen().unwrap_or_default();
    let kanten = linien(&f);
    // Zuerst die Lage aller Einbauten, danach die Abstände untereinander.
    for s in &mut out {
        let e = &mut s.einbau;
        s.stueck = f.iter().position(|x| innen(&x.ring, e.ort));
        // Der Einbau folgt der Fläche an seiner Stelle, nicht ihrer Nummer.
        if let Some(x) = s.stueck.map(|i| &f[i]) {
            e.flaeche = Bezug { teil: x.teil, kante: x.kante };
        }
        let Bezug { teil, kante } = e.flaeche;
        let ebene = s.stueck.map(|i| f[i].ebene).or_else(|| {
            let t = d.teile.get(teil).filter(|t| t.dachkanten().contains(&kante))?;
            Some(t.ebene(kante, d.traufe))
        });
        // BIM-36: Am Tonnendach berührt der Einbau den Bogen in seiner Mitte.
        let tonne = s.stueck.is_some_and(|i| gebogen(d, &f[i]));
        let ebene = tonne.then(|| Some(tonne::bogen_an(d, e.ort)?.tangente(e.ort))).flatten().or(ebene);
        let lage = Lage::neu(e.ort, ebene.unwrap_or(Ebene { gx: 0., gy: 0., c: d.traufe }));
        s.neigung = (lage.sin / lage.cos).atan().to_degrees();
        s.flaechenname = d.teilname((teil, kante));
        s.dicke = d.dachtyp().dicke() / lage.cos;
        s.umriss = e.umriss(&lage);
        s.flaeche = signed(&s.umriss).abs() / lage.cos;
        s.lage = Some(lage);
        if tonne {
            s.flaeche = tonne::hautflaeche(d, &s.umriss).unwrap_or(s.flaeche);
            s.tiefer = tonne::woelbung(d, s.einbau.ort, &s.umriss);
        }
    }
    for i in 0..out.len() {
        let (gruende, abstaende) = einzeln(d, &f, &kanten, &out, i);
        out[i].gruende = gruende;
        out[i].abstaende = abstaende;
    }
    out
}

/// BIM-36: Die Dachkörper eines Tonnendachs sind ebene Streifen, die ein Einbau
/// gemeinsam durchdringt.
fn gebogen(d: &Dach, f: &Flaeche) -> bool {
    d.teile.get(f.teil).is_some_and(|t| t.gebogen())
}
/// Dachflächen unter dem Einbau mit ihrem Anteil an der Öffnung.
fn stuecke(d: &Dach, f: &[Flaeche], s: &Stand) -> Vec<(usize, Vec<Pt>)> {
    let Some(hier) = s.stueck else { return Vec::new() };
    if !gebogen(d, &f[hier]) {
        return vec![(hier, s.umriss.clone())];
    }
    let gleich = f.iter().enumerate().filter(|(_, x)| x.teil == f[hier].teil);
    let anteil = gleich.map(|(i, x)| (i, bereinigen(wand::und(s.umriss.clone(), &x.ring), 1e-7)));
    anteil.filter(|(_, p)| p.len() > 2 && signed(p).abs() > 1e-4).collect()
}

fn einzeln(d: &Dach, f: &[Flaeche], kanten: &[Linie], alle: &[Stand], i: usize) -> (Vec<String>, Vec<Abstand>) {
    let s = &alle[i];
    let e = &s.einbau;
    let (mut gruende, mut abstaende) = (Vec::new(), Vec::<Abstand>::new());
    let (Some(stueck), Some(lage)) = (s.stueck, &s.lage) else {
        return (vec!["liegt außerhalb der Dachflächen".into()], abstaende);
    };
    let flaeche = &f[stueck];
    if !e.art.passt(s.neigung) {
        gruende.push(match e.art {
            Art::Dachfenster | Art::Glasdach => format!("braucht mehr als {}° Dachneigung", komma(FLACH_BIS)),
            _ => format!("braucht ein Flachdach bis {}°", komma(FLACH_BIS)),
        });
    }
    // Ganz in einer Fläche, mit einem schmalen Steg bis zu ihrem Rand.
    let tonne = gebogen(d, flaeche).then(|| d.teile[flaeche.teil].aussen(d.randmass()).ok()).flatten();
    let ring = tonne.as_ref().unwrap_or(&flaeche.ring);
    let verwandt = |x: &Flaeche| gleiche_ebene(x, flaeche) || (tonne.is_some() && x.teil == flaeche.teil);
    if !umschliesst(ring, &s.umriss) || zug_abstand_rand(&s.umriss, ring) < STEG {
        let mut namen: Vec<&str> = Vec::new();
        for l in kanten.iter().filter(|l| zug_abstand(&s.umriss, &[l.a, l.b]) < STEG) {
            let name = linienname(d, f, l, s.neigung);
            if !namen.contains(&name) {
                namen.push(name);
            }
        }
        gruende.push(if namen.is_empty() {
            "liegt auf der Trennlinie zweier Dachstücke".into()
        } else {
            format!("reicht über {}", aufzaehlung(&namen))
        });
    }
    if !e.art.lotrecht() && !umschliesst(&d.umriss, &s.umriss) {
        gruende.push("liegt im Dachüberstand statt über dem Gebäude".into());
    }
    if e.art.lotrecht() {
        let hang = s.umriss.iter().map(|p| lage.ebene.at(*p)).fold(f64::MIN, f64::max);
        if lage.ebene.at(e.ort) + e.hoehe < hang + STEG {
            gruende.push("endet unter der Dachfläche".into());
        }
    }
    // Am Tonnendach gelten Abstände auf dem abgewickelten Bogen.
    let bogen = tonne.as_ref().and_then(|_| tonne::bogen_an(d, e.ort));
    let eben = |p: Pt| {
        let q = lage.eben(p);
        bogen.map_or(q, |b| Pt::new(q.x, b.abwicklung(p) - b.abwicklung(e.ort)))
    };
    let eben = |p: &[Pt]| p.iter().map(|q| eben(*q)).collect::<Vec<_>>();
    let umriss = eben(&s.umriss);
    let mut merken = |zu: &str, meter: f64| match abstaende.iter_mut().find(|a| a.zu == zu) {
        Some(a) => a.meter = a.meter.min(meter),
        None => abstaende.push(Abstand { zu: zu.to_owned(), meter }),
    };
    let nachbarn: Vec<&Flaeche> = f.iter().filter(|x| verwandt(x)).collect();
    for l in kanten {
        for strecke in nachbarn.iter().flat_map(|x| am_rand(l, &x.ring)) {
            merken(linienname(d, f, l, s.neigung), zug_abstand(&umriss, &eben(&strecke)));
        }
    }
    for g in &d.gauben {
        let Ok(r) = g.rahmen(d) else { continue };
        let ecken = r.ecken();
        if zug_abstand(&s.umriss, &ecken) < STEG {
            gruende.push(format!("überschneidet die {}", g.art.titel()));
        }
        if (g.teil, g.kante) == (e.flaeche.teil, e.flaeche.kante) {
            merken(g.art.titel(), zug_abstand(&umriss, &eben(&ecken)));
        }
    }
    for a in &d.ablaeufe {
        if !nachbarn.iter().any(|x| innen(&x.ring, a.ort)) {
            continue;
        }
        let name = if a.name.starts_with("Ablauf") { a.name.clone() } else { format!("Ablauf {}", a.name) };
        if zug_abstand(&s.umriss, &[a.ort]) < STEG {
            gruende.push(format!("liegt auf {name}"));
        }
        merken(&name, zug_abstand(&umriss, &eben(&[a.ort])));
    }
    for (_, x) in alle.iter().enumerate().filter(|(j, _)| *j != i) {
        if zug_abstand(&s.umriss, &x.umriss) < STEG {
            gruende.push(format!("überschneidet {}", x.einbau.name));
        }
        if x.stueck.is_some_and(|j| verwandt(&f[j])) {
            merken(&x.einbau.name, zug_abstand(&umriss, &eben(&x.umriss)));
        }
    }
    abstaende.sort_by(|a, b| a.meter.total_cmp(&b.meter));
    if let Some(m) = &e.abstand {
        for a in abstaende.iter().filter(|a| a.meter + 1e-6 < m.meter) {
            // Eine Überschneidung ist schon genannt.
            if a.meter > 0. {
                gruende.push(format!(
                    "hält zu {} {} m statt {} m",
                    a.zu,
                    zahl(a.meter, 2),
                    zahl(m.meter, 2)
                ));
            }
        }
    }
    (gruende, abstaende)
}
/// Abstand des Umrisses zum Rand der Fläche, in der er liegt.
fn zug_abstand_rand(umriss: &[Pt], ring: &[Pt]) -> f64 {
    let n = ring.len();
    (0..n).map(|i| zug_abstand(umriss, &[ring[i], ring[(i + 1) % n]])).fold(f64::INFINITY, f64::min)
}

/// Eigene Einbauten, danach die Durchführungen der Schornsteine aus BIM-37.
fn liste(b: &Book) -> Vec<Einbau> {
    let mut l = b.dacheinbauten.liste.clone();
    l.extend(crate::schornstein::durchfuehrungen(b));
    l
}
/// Prüft eigene und geführte Einbauten eines Dachs zusammen.
fn pruefen_im(b: &Book, d: &Dach, liste: &[Einbau]) -> Vec<Stand> {
    let mut out = pruefen(d, liste);
    for s in out.iter_mut().filter(|s| b.dacheinbauten.einbau(&s.einbau.id).is_none()) {
        s.gefuehrt = true;
        s.offen.clear();
    }
    out
}
/// Weder Einbauten noch Schornsteine im Projekt.
pub(crate) fn leer(b: &Book) -> bool {
    b.dacheinbauten.is_empty() && b.schornsteine.zuege.is_empty()
}

/// Alle Einbauten am aktuellen Dach, in der Reihenfolge der Liste, danach die
/// geführten.
pub(crate) fn auswerten(b: &Book) -> Vec<Stand> {
    if leer(b) {
        return Vec::new();
    }
    let liste = &liste(b);
    let mut out: Vec<Stand> = Vec::new();
    for d in daecher(b) {
        let ebene = wand::ebene_von(b, d);
        for mut s in pruefen_im(b, d, liste) {
            s.ebene = ebene;
            s.platte = platte::unter(b, &s);
            out.push(s);
        }
    }
    for e in liste.iter().filter(|e| !daecher(b).iter().any(|d| d.id == e.dach)) {
        out.push(Stand { gruende: vec!["hat kein Dach mehr".into()], ..Stand::neu(e, None) });
    }
    let platz = |s: &Stand| liste.iter().position(|e| e.id == s.einbau.id);
    out.sort_by_key(platz);
    out
}

/// Setzt die Öffnungen der gültigen Einbauten in frisch erzeugte Dachkörper
/// und führt den Flächenbezug nach. `neu` steht in der Reihenfolge der Flächen.
pub(crate) fn oeffnen(b: &mut Book, d: &Dach, neu: &mut [Body]) -> R<()> {
    let flaechen = d.flaechen()?;
    for s in pruefen_im(b, d, &liste(b)) {
        if let Some(e) = b.dacheinbauten.liste.iter_mut().find(|e| e.id == s.einbau.id) {
            e.flaeche = s.einbau.flaeche;
        }
        if !s.gueltig() {
            continue;
        }
        let teile = stuecke(d, &flaechen, &s);
        let tonne = s.stueck.is_some_and(|i| gebogen(d, &flaechen[i]));
        for (n, (i, umriss)) in teile.into_iter().enumerate() {
            let Some(v) = neu.get_mut(i) else { continue };
            // Die Öffnung in der Fläche unter der Mitte trägt die Kennung des
            // Einbaus, die Anteile der Nachbarstreifen eine Nummer.
            let id = s.einbau.oeffnung_id();
            let id = if Some(i) == s.stueck { id } else { format!("{id}-{n}") };
            let mut c = Cut::aus_umriss(id, umriss.clone());
            if tonne {
                // Ein Anteil darf bis an den Rand seines Streifens reichen.
                c.form = umriss;
            }
            v.cuts.push(c);
        }
    }
    Ok(())
}

/// Öffnungsfläche der gültigen Einbauten eines Dachs, in der Dachebene.
pub(crate) fn abzug(b: &Book, dach: &str) -> f64 {
    let d = daecher(b).iter().find(|d| d.id == dach);
    let stand = d.map_or(Vec::new(), |d| pruefen_im(b, d, &liste(b)));
    stand.iter().filter(|s| s.gueltig()).map(|s| s.flaeche).sum()
}

/// Umriss eines Einbaus als Hindernis für andere Belegungen der Dachfläche.
/// Solaranlage, Gründach und Dachsicherheit halten ihn frei.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Umriss {
    pub id: String,
    pub name: String,
    pub art: Art,
    pub flaeche: Bezug,
    /// Im Grundriss, konvex und gegen den Uhrzeigersinn.
    pub ring: Vec<Pt>,
    /// Oberkante über dem Bezugsgeschoss des Dachs.
    pub oben: f64,
    /// Ungültige Einbauten schneiden keine Öffnung, belegen aber weiter ihren
    /// Platz, bis sie versetzt oder entfernt sind.
    pub gueltig: bool,
}
/// Umrisse aller Einbauten eines Dachs, für die anderen Fachteile am Dach.
pub(crate) fn umrisse(b: &Book, dach: &str) -> Vec<Umriss> {
    let Some(d) = daecher(b).iter().find(|d| d.id == dach) else { return Vec::new() };
    let umriss = |s: Stand| {
        let hoehen = koerper(&s).into_iter().flat_map(|k| k.oben).map(|p| p.1);
        // Der Zug endet waagerecht, seinen Körper kennt nur BIM-37.
        let zug = s.lage.filter(|_| s.gefuehrt).map(|l| l.ebene.at(l.ort) + s.einbau.hoehe);
        Umriss {
            oben: hoehen.chain(zug).fold(f64::MIN, f64::max),
            gueltig: s.gueltig(),
            id: s.einbau.id,
            name: s.einbau.name,
            art: s.einbau.art,
            flaeche: s.einbau.flaeche,
            ring: s.umriss,
        }
    };
    pruefen_im(b, d, &liste(b)).into_iter().map(umriss).collect()
}

/// Was eine Dachänderung an den Einbauten bewirkt, für die Meldung am Dach.
pub(crate) fn pruefhinweis(alt: &Book, neu: &Book) -> String {
    let vorher = auswerten(alt);
    let mut t = String::new();
    let weg = vorher.iter().filter(|s| !s.gefuehrt && neu.dacheinbauten.einbau(&s.einbau.id).is_none()).count();
    if weg > 0 {
        t += &match weg {
            1 => " · 1 Dacheinbau mit entfernt".to_owned(),
            n => format!(" · {n} Dacheinbauten mit entfernt"),
        };
    }
    for s in auswerten(neu) {
        let v = vorher.iter().find(|v| v.einbau.id == s.einbau.id);
        if let Some(m) = s.meldung().filter(|_| v.is_none_or(|v| v.gruende != s.gruende)) {
            t += &format!(" · Dacheinbau prüfen: {m}");
        } else if v.is_some_and(|v| s.gueltig() && v.einbau.flaeche != s.einbau.flaeche && v.flaechenname != s.flaechenname) {
            t += &format!(" · {} liegt jetzt in {}", s.einbau.name, s.flaechenname);
        }
    }
    t
}
