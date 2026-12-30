//! Verlegung im Modell: Kreise je Raum mit Rohr, Anbindung und Längen. Alle
//! Darstellungen, Mengen und Pläne lesen nur von hier.
use super::flaeche::{aufweiten, lesen, randstreifen, Boden};
use super::raster::{belegen, enthalten, geglaettet, laenge, richtung, Belegung, KLEINSTE};
use super::*;
use crate::ausbau::geometrie::{abziehen, aus_kontur, inhalt, raender, schneiden, strecken, Flaeche};
use crate::ausbau::{Art, Stoff};
use crate::wegsuche::{Feld, Netz, Ohne, Vorgaben as Wegvorgaben, Ziel};
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Stufe};
use std::cell::RefCell;

pub(crate) use super::flaeche::Einbau;

/// Gerades Rohrstück vor dem Verteiler in m.
const STICH: f64 = 0.05;
/// So viele Kreise mehr als rechnerisch nötig versucht die Teilung.
const VERSUCHE: usize = 6;
/// Halbe Breite, mit der eine Fuge die Fläche trennt, in m.
const FUGE: f64 = 0.00025;

/// Verteiler im Plan.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verteilerstand {
    pub id: u32,
    pub ebene: usize,
    pub titel: String,
    pub umriss: Vec<Pt>,
    pub anschluss: Pt,
    /// Angeschlossene Kreise.
    pub kreise: usize,
}
/// Schichten des Fußbodens, soweit sie für die Heizung zählen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bodenaufbau {
    pub typ: String,
    pub estrich: String,
    pub dicke: f64,
    /// Unterkante des Estrichs in absoluten Metern. Darauf liegt das Rohr.
    pub unten: f64,
    /// Schichten über dem Estrich mit Dicke in m.
    pub belag: Vec<(String, f64)>,
}
/// Ein Rohrkreis vom Verteiler durch das Feld und zurück.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kreis {
    /// Etwa „BH-01.2“, fest je Raum.
    pub kennung: String,
    /// Laufende Nummer am Verteiler, etwa „1.4“.
    pub nummer: Option<String>,
    pub zone: Zone,
    pub abstand: f64,
    /// Belegte Fläche in m².
    pub flaeche: f64,
    /// Beginnt und endet am Anschlusspunkt.
    pub rohr: Vec<Pt>,
    /// Zeichnung des gerundeten Feldwegs. Die Knickpunkte bleiben editierbar.
    pub feldweg: Option<Vec<Pt>>,
    pub bogenfehler: bool,
    /// Ein Weg vom Verteiler zum Anschlusspunkt. Vorlauf und Rücklauf liegen
    /// darin nebeneinander.
    pub anbindung: Option<Vec<Pt>>,
    /// Rohr im Raum in m.
    pub feldlaenge: f64,
    /// Samt Vorlauf und Rücklauf zum Verteiler. `None`: Anbindung offen.
    pub gesamtlaenge: Option<f64>,
    /// Von Hand geführt, der Raum hat sich seither geändert.
    pub veraltet: bool,
    pub von_hand: bool,
    /// Stelle für die Beschriftung.
    pub mitte: Pt,
}
/// Fußbodenheizung eines Raums im Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumstand {
    pub id: u32,
    pub ebene: usize,
    pub name: String,
    /// Etwa „BH-01“.
    pub kennung: String,
    pub raumflaeche: f64,
    /// Fläche, auf der Rohre liegen dürfen, in m².
    pub belegbar: f64,
    /// Tatsächlich belegt in m².
    pub belegt: f64,
    pub einbauten: Vec<Einbau>,
    pub fugen: Vec<[Pt; 2]>,
    pub kreise: Vec<Kreis>,
    pub rohr: Option<Rohr>,
    pub aufbau: Option<Bodenaufbau>,
    pub befunde: Vec<Befund>,
}
impl Raumstand {
    /// Rohr aller Kreise samt Anbindungen. `None`, solange eine fehlt.
    pub fn rohrlaenge(&self) -> Option<f64> {
        self.kreise.iter().map(|k| k.gesamtlaenge.filter(|_| !k.bogenfehler && !k.veraltet)).sum()
    }
    pub fn feldlaenge(&self) -> f64 {
        self.kreise.iter().map(|k| k.feldlaenge).sum()
    }
    pub fn veraltet(&self) -> bool {
        self.kreise.iter().any(|k| k.veraltet)
    }
    /// Belegte Fläche einer Zone. Null ohne Kreise darin.
    pub fn belegt_in(&self, z: Zone) -> f64 {
        self.kreise.iter().filter(|k| k.zone == z).map(|k| k.flaeche).sum()
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Verlegung {
    pub verteiler: Vec<Verteilerstand>,
    pub raeume: Vec<Raumstand>,
}
impl Verlegung {
    /// Alle Befunde, Mängel zuerst.
    pub fn befunde(&self) -> Vec<Befund> {
        let mut out: Vec<Befund> = self.raeume.iter().flat_map(|r| r.befunde.iter().cloned()).collect();
        out.sort_by_key(|b| b.stufe);
        out
    }
}

/// Wegsuche zu den Verteilern. Sie entsteht erst, wenn ein Raum sie braucht.
struct Wege<'a> {
    doc: &'a Doc,
    book: &'a Book,
    netz: Option<Option<Netz>>,
    felder: BTreeMap<u32, Feld>,
}
/// Anbindung eines Kreises: Abschnitt der Schleife, Anschlusspunkt darauf und
/// Weg vom Verteiler dorthin.
struct Anbindung {
    abschnitt: usize,
    weg: Vec<Pt>,
}
impl<'a> Wege<'a> {
    fn neu(doc: &'a Doc, book: &'a Book) -> Self {
        Self { doc, book, netz: None, felder: BTreeMap::new() }
    }
    /// Kürzester Weg durch Räume und Türen zu einem Abschnitt der Schleife.
    fn anbinden(&mut self, id: u32, v: &Verteiler, schleife: &[Pt]) -> Option<Anbindung> {
        if self.netz.is_none() {
            let vorgaben = Wegvorgaben { ohne_einbauten: true, ..Default::default() };
            self.netz = Some(Netz::neu(self.doc, self.book, &vorgaben).ok());
        }
        let netz = self.netz.as_ref()?.as_ref()?;
        let vor = v.anschluss() + v.vorn() * STICH;
        let feld: &Feld = self.felder.entry(id).or_insert_with(|| {
            netz.feld(&[Ziel { nummer: 0, ebene: v.ebene, ort: vor }], &Ohne::default())
        });
        let mitten: Vec<Pt> = schleife.windows(2).map(|w| (w[0] + w[1]) * 0.5).collect();
        let nah = |q: Pt| {
            let mut i: Vec<usize> = (0..mitten.len()).collect();
            i.sort_by(|a, b| mitten[*a].dist(q).total_cmp(&mitten[*b].dist(q)));
            i
        };
        let mut bester = nah(vor).into_iter().step_by(1 + mitten.len() / 12).find(|i| netz.laenge(feld, v.ebene, mitten[*i]).is_some())?;
        let mut kurz = netz.laenge(feld, v.ebene, mitten[bester])?;
        // Vom letzten Knick vor dem Kreis aus liegt der nächste Abschnitt auch
        // am Weg am nächsten. Zwei bis drei Runden genügen.
        for _ in 0..4 {
            let weg = netz.weg(feld, v.ebene, mitten[bester])?;
            let knick = weg.punkte.get(1).map_or(vor, |p| p.ort);
            let alt = kurz;
            for i in nah(knick).into_iter().take(16) {
                if let Some(l) = netz.laenge(feld, v.ebene, mitten[i]) {
                    if l < kurz - 1e-6 {
                        (bester, kurz) = (i, l);
                    }
                }
            }
            if kurz >= alt - 1e-6 {
                break;
            }
        }
        let weg = netz.weg(feld, v.ebene, mitten[bester])?;
        if weg.punkte.iter().any(|p| p.ebene != v.ebene) {
            return None;
        }
        let punkte = std::iter::once(v.anschluss()).chain(weg.punkte.iter().rev().map(|p| p.ort));
        Some(Anbindung { abschnitt: bester, weg: geglaettet(&punkte.collect::<Vec<_>>()) })
    }
}

thread_local! {
    /// Letzter Planstand mit seinem Ergebnis. Grundriss, Übersicht, 3D und
    /// Heizlast fragen nacheinander nach demselben Stand.
    static ZULETZT: RefCell<Option<(Doc, Book, Verlegung)>> = const { RefCell::new(None) };
}
/// Alle Räume und Verteiler des Projekts.
pub(crate) fn verlegung(doc: &Doc, book: &Book) -> Verlegung {
    if book.fussbodenheizung.raeume.is_empty() {
        return verlegen(doc, book);
    }
    let bekannt = ZULETZT.with(|z| {
        let z = z.borrow();
        let (d, b, v) = z.as_ref()?;
        (d == doc && b == book).then(|| v.clone())
    });
    bekannt.unwrap_or_else(|| {
        let v = verlegen(doc, book);
        ZULETZT.with(|z| *z.borrow_mut() = Some((doc.clone(), book.clone(), v.clone())));
        v
    })
}
fn verlegen(doc: &Doc, book: &Book) -> Verlegung {
    let f = &book.fussbodenheizung;
    let mut wege = Wege::neu(doc, book);
    let mut out = Verlegung::default();
    let mut zaehler: BTreeMap<u32, usize> = BTreeMap::new();
    for (id, r) in &f.raeume {
        let mut s = auswerten(doc, book, *id, r, &mut wege).0;
        if let Some(v) = r.verteiler {
            for k in s.kreise.iter_mut().filter(|k| k.anbindung.is_some()) {
                let n = zaehler.entry(v).or_default();
                *n += 1;
                k.nummer = Some(format!("{v}.{n}"));
            }
        }
        out.raeume.push(s);
    }
    out.verteiler = (f.verteiler.iter())
        .map(|(id, v)| Verteilerstand {
            id: *id,
            ebene: v.ebene,
            titel: v.titel(*id),
            umriss: v.umriss(),
            anschluss: v.anschluss(),
            kreise: zaehler.get(id).copied().unwrap_or(0),
        })
        .collect();
    out
}

/// Ein Raum mit seinem Stempel. Schlägt fehl, wenn der Raum fehlt.
pub(super) fn raum_verlegen(doc: &Doc, book: &Book, id: u32) -> R<(Raumstand, String)> {
    let r = book.fussbodenheizung.raeume.get(&id).ok_or("Der Raum fehlt.")?;
    let (s, stempel) = auswerten(doc, book, id, r, &mut Wege::neu(doc, book));
    Ok((s, stempel.map_err(|e| format!("{}: {e}.", r.titel(id)))?))
}

fn auswerten(doc: &Doc, book: &Book, id: u32, r: &Raumheizung, wege: &mut Wege) -> (Raumstand, R<String>) {
    let kennung = raumkennung(id);
    let mut s = Raumstand {
        id,
        ebene: r.ebene,
        name: raumname(doc, book, r),
        kennung: raumkennung(id),
        raumflaeche: 0.,
        belegbar: 0.,
        belegt: 0.,
        einbauten: Vec::new(),
        fugen: Vec::new(),
        kreise: Vec::new(),
        rohr: book.fussbodenheizung.vorgaben.rohr.clone(),
        aufbau: None,
        befunde: Vec::new(),
    };
    let boden = match lesen(doc, book, id, r) {
        Ok(b) => b,
        Err(e) => {
            // Festgehaltene Rohre bleiben sichtbar, gelten aber nicht mehr.
            if let Some(h) = &r.hand {
                s.kreise = h.kreise.iter().enumerate().map(|(i, k)| von_hand(&s.kennung, i, k, true)).collect();
            }
            let hilfe = "Den Raum schließen oder die Fußbodenheizung in einen anderen Raum setzen.";
            s.befunde.push(Befund::neu(Stufe::Fehler, kennung, e.as_str(), hilfe).bei(r.punkt));
            return (s, Err(e));
        }
    };
    let stempel = stempel(book, r, &boden);
    let mut m = Melder { kennung: &kennung, befunde: boden.befunde.clone() };
    s.raumflaeche = inhalt(&boden.flaeche);
    s.belegbar = inhalt(&boden.belegbar);
    s.einbauten = boden.einbauten.clone();
    s.fugen = fugen(book, r, &boden, &mut m);
    s.aufbau = aufbau(doc, book, r, &mut m);
    let verteiler = verteiler(book, r, &mut m);
    match &r.hand {
        Some(h) => {
            let alt = h.stempel != stempel;
            s.kreise = h.kreise.iter().enumerate().map(|(i, k)| von_hand(&s.kennung, i, k, alt)).collect();
            if alt {
                m.fehler(
                    "Raum, Einbauten oder Verteiler haben sich geändert. Die von Hand geführten Kreise sind veraltet und zählen nicht",
                    "„Automatisch verlegen“ bildet sie neu. „So festhalten“ übernimmt sie nach deiner Prüfung.",
                    r.punkt,
                );
            }
        }
        None => s.kreise = kreise(doc, book, r, &boden, &s.fugen, verteiler, wege, &s.kennung, &mut m),
    }
    if let Some(mm) = s.rohr.as_ref().and_then(|r| r.radius_mm) {
        for k in s.kreise.iter_mut().filter(|k| !k.veraltet) {
            match bogen::runden(&k.rohr, mm / 1000.) {
                Ok(v) => {
                    k.gesamtlaenge = k.gesamtlaenge.map(|l| l - k.feldlaenge + v.laenge);
                    k.feldlaenge = v.laenge;
                    k.feldweg = Some(v.punkte);
                }
                Err(eng) => {
                    k.bogenfehler = true;
                    m.fehler(
                        format!("{} · Biegeradius {} mm passt nicht. Hier sind höchstens {} mm möglich", k.kennung, zahl(mm, 2), zahl(eng.maximum * 1000., 2)),
                        "Knickpunkte weiter auseinanderziehen oder den Verlegeabstand ändern. Die eckige Hilfslinie bleibt sichtbar.",
                        eng.ort,
                    );
                }
            }
        }
    }
    if r.hand.is_some() || s.kreise.iter().any(|k| k.feldweg.is_some()) {
        hand_pruefen(&mut s, &boden, &mut m);
    }
    laengen_pruefen(book, &s, &mut m);
    if s.rohr.is_none() {
        m.offen("Das Heizrohr ist nicht festgelegt", "Durchmesser, Wanddicke und Wärmeleitfähigkeit unter „Vorgaben“ eintragen.");
    }
    s.belegt = s.kreise.iter().map(|k| k.flaeche).sum();
    s.befunde = m.befunde;
    (s, Ok(stempel))
}

/// Sammelt Befunde eines Raums.
struct Melder<'a> {
    kennung: &'a str,
    befunde: Vec<Befund>,
}
impl Melder<'_> {
    fn offen(&mut self, text: impl Into<String>, hilfe: &str) {
        self.befunde.push(Befund::neu(Stufe::Offen, self.kennung, text, hilfe));
    }
    fn hinweis(&mut self, text: impl Into<String>, hilfe: &str) {
        self.befunde.push(Befund::neu(Stufe::Hinweis, self.kennung, text, hilfe));
    }
    fn fehler(&mut self, text: impl Into<String>, hilfe: &str, ort: Pt) {
        self.befunde.push(Befund::neu(Stufe::Fehler, self.kennung, text, hilfe).bei(ort));
    }
}

fn raumname(doc: &Doc, book: &Book, r: &Raumheizung) -> String {
    match r.name.trim() {
        "" => crate::ausbau::ansicht::raumname(doc, book, r.ebene, r.punkt),
        n => n.to_owned(),
    }
}

/// Prüfsumme über alles, was die Lage der Rohre bestimmt. Anfang und
/// Zwischenpunkte der Raumkontur spielen keine Rolle.
fn stempel(book: &Book, r: &Raumheizung, b: &Boden) -> String {
    let mm = |p: &Pt| [(p.x * 1000.).round() as i64, (p.y * 1000.).round() as i64];
    let ring = |k: &[Pt]| -> Vec<[i64; 2]> {
        let k: Vec<[i64; 2]> = k.iter().map(mm).collect();
        let n = k.len();
        let ecke = |i: &usize| {
            let (a, b, c) = (k[(i + n - 1) % n], k[*i], k[(i + 1) % n]);
            (b[0] - a[0]) * (c[1] - b[1]) != (b[1] - a[1]) * (c[0] - b[0])
        };
        let mut e: Vec<[i64; 2]> = (0..n).filter(ecke).map(|i| k[i]).collect();
        if let Some(i) = (0..e.len()).min_by_key(|i| e[*i]) {
            e.rotate_left(i);
        }
        e
    };
    let mut einbauten: Vec<_> = b.einbauten.iter().map(|e| ring(&e.umriss)).collect();
    einbauten.sort();
    let verteiler = r.verteiler.and_then(|v| book.fussbodenheizung.verteiler.get(&v));
    let verteiler = verteiler.map(|v| (v.ebene, mm(&v.anschluss())));
    let fugen: Vec<_> = r.fugen.iter().map(|f| f.map(|p| mm(&p))).collect();
    let schornstein = book.fussbodenheizung.vorgaben.schornstein.as_ref().map(|w| w.wert);
    let alles = (ring(&b.raum.kontur), einbauten, verteiler, fugen, r.abstand, r.randabstand, &r.randzone, schornstein);
    crate::rechnung::pruefsumme(&alles)[..16].to_owned()
}

/// Bewegungsfugen im Raum: eigene oder gleiche Teilung nach den Vorgaben.
fn fugen(book: &Book, r: &Raumheizung, b: &Boden, m: &mut Melder) -> Vec<[Pt; 2]> {
    let v = &book.fussbodenheizung.vorgaben;
    let mut linien: Vec<[Pt; 2]> = r.fugen.clone();
    if linien.is_empty() {
        if v.feldlaenge.is_none() && v.feldflaeche.is_none() {
            m.offen(
                "Ob der Estrich Bewegungsfugen braucht, ist offen",
                "Die größte Seitenlänge oder Fläche eines Estrichfelds mit Quelle eintragen oder Fugen selbst setzen.",
            );
            return linien;
        }
        let u = laengste(b);
        let n = Pt::new(-u.y, u.x);
        let auf = |a: Pt| {
            let t = b.raum.kontur.iter().map(|p| p.x * a.x + p.y * a.y);
            t.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let (x, y) = (auf(u), auf(n));
        let (lx, ly) = (x.1 - x.0, y.1 - y.0);
        let seite = v.feldlaenge.as_ref().map_or(f64::MAX, |w| w.wert);
        let anzahl = |l: f64| ((l - 1e-6) / seite).ceil().max(1.);
        let (mut nx, mut ny) = (anzahl(lx), anzahl(ly));
        let hoechstens = v.feldflaeche.as_ref().map_or(f64::MAX, |w| w.wert) + 1e-6;
        while lx * ly / (nx * ny) > hoechstens && nx * ny < 400. {
            if lx / nx >= ly / ny { nx += 1. } else { ny += 1. }
        }
        let punkt = |a: f64, c: f64| u * a + n * c;
        for i in 1..nx as usize {
            let t = x.0 + lx * i as f64 / nx;
            linien.push([punkt(t, y.0), punkt(t, y.1)]);
        }
        for i in 1..ny as usize {
            let t = y.0 + ly * i as f64 / ny;
            linien.push([punkt(x.0, t), punkt(x.1, t)]);
        }
    }
    // Nur der Teil im Raum zählt.
    let im_raum = |[a, e]: [Pt; 2]| {
        let u = (e - a) * a.dist(e).max(1e-9).recip();
        strecken(&b.flaeche, a, e).into_iter().map(move |(s, t)| [a + u * s, a + u * t])
    };
    linien.into_iter().flat_map(im_raum).filter(|[a, e]| a.dist(*e) > 0.05).collect()
}
/// Richtung der längsten Raumkante, bei gleicher Länge die erste.
fn laengste(b: &Boden) -> Pt {
    let mut beste: Option<(f64, Pt)> = None;
    for k in &b.raum.kanten {
        let l = k.a.dist(k.b);
        if beste.is_none_or(|x| l > x.0 + 1e-6) {
            beste = Some((l, richtung(k.a, k.b)));
        }
    }
    beste.map_or(Pt::new(1., 0.), |x| x.1)
}

/// Schichten des Bodens am Raumpunkt.
fn aufbau(doc: &Doc, book: &Book, r: &Raumheizung, m: &mut Melder) -> Option<Bodenaufbau> {
    let lagen = if book.ausbau.is_empty() { Vec::new() } else { crate::ausbau::ansicht::ebene(doc, book, r.ebene) };
    let boden = lagen.into_iter().find_map(|(id, l)| {
        let l = l.ok()?;
        (l.art == Art::Boden && enthalten(&raender(&l.umriss), r.punkt)).then_some((id, l))
    });
    let Some((id, l)) = boden else {
        m.offen("Der Raum hat keinen Bodenaufbau", "Unter „Innenausbau“ einen Boden mit Heizestrich anlegen.");
        return None;
    };
    let mut schichten: Vec<_> = l.teile.iter().map(|t| (t.stoff, t.name.clone(), t.dicke, t.unten)).collect();
    schichten.sort_by(|a, b| a.3.total_cmp(&b.3));
    schichten.dedup_by(|a, b| a.1 == b.1 && (a.3 - b.3).abs() < 1e-6);
    let Some(i) = schichten.iter().rposition(|s| s.0 == Stoff::Estrich) else {
        m.offen(
            "Der Bodenaufbau hat keinen Estrich. Seine Wärmeleistung lässt sich nicht aus den Schichten rechnen",
            "Einen Boden mit Estrich wählen oder den Kennwert K_H des Herstellers eintragen.",
        );
        return None;
    };
    Some(Bodenaufbau {
        typ: book.ausbau.get(id).map_or(String::new(), |a| a.typ.id.clone()),
        estrich: schichten[i].1.clone(),
        dicke: schichten[i].2,
        unten: schichten[i].3,
        belag: schichten[i + 1..].iter().map(|s| (s.1.clone(), s.2)).collect(),
    })
}

fn verteiler<'a>(book: &'a Book, r: &Raumheizung, m: &mut Melder) -> Option<(u32, &'a Verteiler)> {
    let Some((id, v)) = r.verteiler.and_then(|id| Some((id, book.fussbodenheizung.verteiler.get(&id)?))) else {
        m.offen("Der Verteiler fehlt. Die Länge der Kreise ist deshalb nur im Raum bekannt", "Einen Verteiler setzen und beim Raum wählen.");
        return None;
    };
    if v.ebene != r.ebene {
        m.offen(
            format!("{} steht in einem anderen Geschoss. Die Anbindung ist offen", v.titel(id)),
            "Einen Verteiler auf demselben Geschoss wählen. Steigleitungen gehören zum Rohrnetz.",
        );
        return None;
    }
    Some((id, v))
}

/// Verlegt die Kreise automatisch.
#[allow(clippy::too_many_arguments)]
fn kreise(
    doc: &Doc,
    book: &Book,
    r: &Raumheizung,
    b: &Boden,
    fugen: &[[Pt; 2]],
    verteiler: Option<(u32, &Verteiler)>,
    wege: &mut Wege,
    raum: &str,
    m: &mut Melder,
) -> Vec<Kreis> {
    let u = laengste(b);
    let mut trennung: Flaeche = Vec::new();
    for [a, e] in fugen {
        let l = a.dist(*e).max(1e-9);
        let t = (*e - *a) * (FUGE / l);
        let n = Pt::new(-t.y, t.x);
        trennung.extend(aus_kontur(&[*a - t - n, *e + t - n, *e + t + n, *a - t + n]));
    }
    let frei = abziehen(&b.belegbar, &trennung);
    let mut zonen: Vec<(Zone, f64, Flaeche)> = Vec::new();
    match &r.randzone {
        Some(z) => {
            let rand = randstreifen(doc, book, r, z, &b.raum);
            if rand.is_empty() {
                m.hinweis("Vor keiner Wand liegt eine Randzone", "Die Wände der Randzone wählen oder die Randzone entfernen.");
            }
            zonen.push((Zone::Rand, z.abstand, schneiden(&frei, &rand)));
            zonen.push((Zone::Aufenthalt, r.abstand, abziehen(&frei, &rand)));
        }
        None => zonen.push((Zone::Aufenthalt, r.abstand, frei)),
    }
    let mut belegt: Vec<(Zone, Belegung)> = Vec::new();
    for (zone, abstand, f) in &zonen {
        for teil in f {
            belegt.extend(belegen(teil, u, *abstand).into_iter().map(|x| (*zone, x)));
        }
    }
    let groesste = belegt.iter().map(|x| x.1.flaeche()).fold(0., f64::max);
    if belegt.is_empty() {
        m.fehler("Im Raum ist kein Platz für ein Heizrohr", "Randabstand oder Verlegeabstand verkleinern oder Einbauten prüfen.", r.punkt);
        return Vec::new();
    }
    let klein = |x: &Belegung| x.flaeche() < KLEINSTE && x.flaeche() < groesste;
    let rest: f64 = belegt.iter().filter(|x| klein(&x.1)).map(|x| x.1.flaeche()).sum();
    if rest > 0. {
        m.hinweis(
            format!("Kleine Restflächen mit zusammen {} m² bleiben ohne Rohr", zahl(rest, 2)),
            "Dort lohnt sich ein eigener Kreis meist nicht.",
        );
    }
    belegt.retain(|x| !klein(&x.1));
    let hoechstens = book.fussbodenheizung.vorgaben.kreislaenge.as_ref().map(|w| w.wert);
    let mut out: Vec<Kreis> = Vec::new();
    let mut ohne_weg = false;
    for (zone, x) in &belegt {
        let ab = hoechstens.map_or(1, |l| (x.laenge() / l - 1e-9).ceil().max(1.) as usize);
        let mut erster: Option<Vec<Kreis>> = None;
        let mut gut: Option<Vec<Kreis>> = None;
        for k in ab..=ab + VERSUCHE {
            let teile: Vec<Kreis> = x.teilen(k).iter().map(|t| kreis(*zone, t, verteiler, wege)).collect();
            ohne_weg |= verteiler.is_some() && teile.iter().any(|t| t.anbindung.is_none());
            let passt = |t: &Kreis| hoechstens.is_none_or(|l| t.gesamtlaenge.unwrap_or(t.feldlaenge) <= l + 1e-9);
            if teile.iter().all(passt) {
                gut = Some(teile);
                break;
            }
            erster.get_or_insert(teile);
        }
        // Hilft auch weiteres Teilen nicht, bleibt die einfachste Teilung und
        // die Prüfung der Längen nennt den Grund.
        out.extend(gut.or(erster).unwrap_or_default());
    }
    if ohne_weg {
        m.fehler(
            "Vom Verteiler führt kein Weg zu diesem Raum",
            "Der Verteiler muss mit der Vorderseite in einem Raum stehen, der über Türen erreichbar ist.",
            r.punkt,
        );
    }
    for (i, k) in out.iter_mut().enumerate() {
        k.kennung = format!("{raum}.{}", i + 1);
    }
    out
}

fn kreis(zone: Zone, x: &Belegung, verteiler: Option<(u32, &Verteiler)>, wege: &mut Wege) -> Kreis {
    let schleife = x.schleife();
    let an = verteiler.and_then(|(id, v)| wege.anbinden(id, v, &schleife));
    let (rohr, anbindung) = match an {
        Some(a) => {
            // Die Schleife beginnt und endet am Anschlusspunkt.
            let n = schleife.len() - 1;
            let start = a.weg[a.weg.len() - 1];
            let rund = (1..=n).map(|i| schleife[(a.abschnitt + i) % n]);
            let punkte: Vec<Pt> = std::iter::once(start).chain(rund).chain([start]).collect();
            (geglaettet(&punkte), Some(a.weg))
        }
        None => (geglaettet(&schleife), None),
    };
    Kreis {
        kennung: String::new(),
        nummer: None,
        zone,
        abstand: x.abstand,
        flaeche: x.flaeche(),
        feldlaenge: x.laenge(),
        gesamtlaenge: anbindung.as_ref().map(|a| x.laenge() + 2. * laenge(a)),
        rohr,
        feldweg: None,
        bogenfehler: false,
        anbindung,
        veraltet: false,
        von_hand: false,
        mitte: x.mitte(),
    }
}

fn von_hand(raum: &str, i: usize, k: &Handkreis, veraltet: bool) -> Kreis {
    let feld = laenge(&k.rohr);
    let anbindung = (!k.anbindung.is_empty()).then(|| k.anbindung.clone());
    let n = k.rohr.len().max(1) as f64;
    let m = k.rohr.iter().fold(Pt::default(), |a, p| a + *p) * n.recip();
    // Auf dem Rohr selbst, damit die Nummer sicher zum Kreis gehört.
    let mitte = k.rohr.windows(2).map(|w| (w[0] + w[1]) * 0.5).min_by(|a, b| a.dist(m).total_cmp(&b.dist(m)));
    Kreis {
        kennung: format!("{raum}.{}", i + 1),
        nummer: None,
        zone: k.zone,
        abstand: k.abstand,
        flaeche: feld * k.abstand,
        rohr: k.rohr.clone(),
        feldweg: None,
        bogenfehler: false,
        feldlaenge: feld,
        gesamtlaenge: anbindung.as_ref().map(|a| feld + 2. * laenge(a)),
        anbindung,
        veraltet,
        von_hand: true,
        mitte: mitte.unwrap_or(m),
    }
}

fn kreuzt(a: Pt, b: Pt, [c, d]: [Pt; 2]) -> bool {
    let seite = |p: Pt, q: Pt, r: Pt| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    seite(a, b, c) * seite(a, b, d) < -1e-12 && seite(c, d, a) * seite(c, d, b) < -1e-12
}

/// Von Hand geführte Rohre müssen auf der belegbaren Fläche bleiben und dürfen
/// keine Bewegungsfuge queren.
fn hand_pruefen(s: &mut Raumstand, b: &Boden, m: &mut Melder) {
    // Zwei Millimeter Spiel für Rohre genau am Rand.
    let erlaubt = aufweiten(&b.belegbar, 0.002);
    for k in &mut s.kreise {
        let weg = k.feldweg.as_ref().unwrap_or(&k.rohr);
        let ausserhalb = weg.windows(2).find(|w| {
            let drin: f64 = strecken(&erlaubt, w[0], w[1]).iter().map(|(a, b)| b - a).sum();
            drin < w[0].dist(w[1]) - 0.001
        });
        if let Some(w) = ausserhalb {
            k.bogenfehler |= k.feldweg.is_some();
            m.fehler(
                format!("{} verlässt die belegbare Fläche", k.kennung),
                "Das Rohr neben Einbauten und Randstreifen führen.",
                (w[0] + w[1]) * 0.5,
            );
        }
        if let Some(w) = weg.windows(2).find(|w| s.fugen.iter().any(|f| kreuzt(w[0], w[1], *f))) {
            k.bogenfehler |= k.feldweg.is_some();
            m.fehler(
                format!("{} quert im Feld eine Bewegungsfuge", k.kennung),
                "Je Estrichfeld eigene Kreise bilden. Nur Anbindungen dürfen eine Fuge queren.",
                (w[0] + w[1]) * 0.5,
            );
        }
    }
}

fn laengen_pruefen(book: &Book, s: &Raumstand, m: &mut Melder) {
    match &book.fussbodenheizung.vorgaben.kreislaenge {
        None => m.offen(
            "Die höchste Kreislänge ist nicht festgelegt. Der Raum ist deshalb nicht nach Länge geteilt",
            "Den Wert aus der Planung oder vom Hersteller mit Quelle unter „Vorgaben“ eintragen.",
        ),
        Some(w) => {
            for k in &s.kreise {
                let l = k.gesamtlaenge.unwrap_or(k.feldlaenge);
                if l > w.wert + 1e-9 {
                    m.fehler(
                        format!("{} ist {} m lang, erlaubt sind {} m", k.kennung, zahl(l, 1), zahl(w.wert, 1)),
                        "Den Verteiler näher setzen, weiter verlegen oder das Rohr kürzen.",
                        k.mitte,
                    );
                }
            }
        }
    }
    let quert = |k: &&Kreis| {
        let mut wege = k.anbindung.iter().flat_map(|a| a.windows(2));
        wege.any(|w| s.fugen.iter().any(|f| kreuzt(w[0], w[1], *f)))
    };
    let namen: Vec<&str> = s.kreise.iter().filter(quert).map(|k| k.kennung.as_str()).collect();
    if !namen.is_empty() {
        m.hinweis(
            format!("Die Anbindung quert eine Bewegungsfuge: {}", namen.join(", ")),
            "Dort ein Schutzrohr über die Fuge vorsehen.",
        );
    }
}
