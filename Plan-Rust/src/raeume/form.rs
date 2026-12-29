//! BIM-48 · Räume an gebogenen und geneigten Wänden.
//!
//! Erkannt wird ein Raum weiter an den Zeichenachsen. Nummer, Reihenfolge und
//! Stempel ändern sich dadurch nicht. Danach folgen die Raumkanten der
//! wirklichen Wandseite. Fläche und Umfang gelten am Wandfuß, der Inhalt rechnet
//! mit der Fläche in jeder Höhe.
use super::*;
use crate::{
    baukoerper::wandform::{
        flanke::{integral, Flanke, Lauf},
        schichtung::BILD,
    },
    detail::Book,
};
use std::sync::Arc;

/// Kante eines Raums auf den Wandachsen in Laufrichtung, Raum links.
pub(super) struct Achskante {
    pub ids: Vec<u32>,
    pub half: f64,
    pub a: Pt,
    pub b: Pt,
}
#[derive(Default)]
pub(super) struct Umlauf {
    /// Voller Umlauf um freie Wandstücke. Fehlt, wenn eine Wand ohne Anschluss
    /// im Raum steht.
    pub innen: Option<Vec<Achskante>>,
    pub achsen: Vec<Achskante>,
}

#[derive(Clone, Copy, Debug)]
struct Kante {
    wand: u32,
    zug: Flanke,
    /// Stationen der beiden Knoten in Laufrichtung.
    knoten: [f64; 2],
}
/// Raumkanten auf den Wandseiten.
#[derive(Clone, Debug)]
pub(crate) struct Kontur {
    kanten: Vec<Kante>,
    /// Kronen geneigter Wände. Darüber bleibt der Umriss gleich.
    kronen: Vec<f64>,
}

/// Aufeinanderfolgende Kanten derselben Wand in derselben Richtung.
struct Teil {
    wand: u32,
    hin: bool,
    a: Pt,
    b: Pt,
    half: f64,
}
impl Teil {
    fn setzt_fort(&self, n: &Self) -> bool {
        self.wand == n.wand && self.hin == n.hin && self.half == n.half
    }
}

impl Kontur {
    /// `quer` ist 1 auf der linken Wandseite in Laufrichtung, 0,5 auf der Achse
    /// und 0 rechts.
    fn neu(kette: &[Achskante], quer: f64, items: &HashMap<u32, &Item>, book: &Book) -> Option<Self> {
        let mut teile: Vec<Teil> = Vec::with_capacity(kette.len());
        for k in kette {
            // Deckungsgleiche Wände: Die geformte gibt die Seite vor. Zwei davon
            // lassen sich nicht zu einer Raumkante vereinen.
            let mut eigen = k.ids.iter().filter(|id| book.volumes.forms.0.contains_key(id));
            let wand = eigen.next().or_else(|| k.ids.first()).copied()?;
            if eigen.next().is_some() {
                return None;
            }
            let w = items.get(&wand)?;
            let neu = Teil { wand, hin: dot(k.b - k.a, w.b - w.a) > 0., a: k.a, b: k.b, half: k.half };
            match teile.last_mut() {
                Some(t) if t.setzt_fort(&neu) => t.b = neu.b,
                _ => teile.push(neu),
            }
        }
        // Der Umlauf beginnt an einem beliebigen Knoten der ersten Wand.
        if teile.len() > 1 && teile[teile.len() - 1].setzt_fort(&teile[0]) {
            let letzter = teile.pop()?;
            teile[0].a = letzter.a;
        }
        if teile.len() < 2 {
            return None;
        }
        let mut kronen = Vec::new();
        let mut kanten = Vec::with_capacity(teile.len());
        for t in teile {
            let w = items.get(&t.wand)?;
            let lauf = Lauf::eigen(book, w).unwrap_or_else(|| Lauf::gerade(w.a, w.b, 2. * t.half));
            if lauf.neigung() != 0. {
                kronen.push(lauf.hoehe());
            }
            let seite = if t.hin { quer } else { 1. - quer };
            let knoten = [lauf.station(t.a), lauf.station(t.b)];
            kanten.push(Kante { wand: t.wand, zug: lauf.seite(seite), knoten });
        }
        kronen.sort_by(f64::total_cmp);
        kronen.dedup();
        let k = Self { kanten, kronen };
        // Am Fuß und an jeder Krone muss der Umriss ein einfacher Zug sein.
        let gut = |z: f64| k.ring(z).is_some_and(|r| einfach(&r));
        (gut(0.) && k.kronen.iter().all(|z| gut(*z))).then_some(k)
    }
    /// Anfang und Ende jeder Kante in der Höhe `z`. Laufen zwei Kanten gerade
    /// ineinander weiter, bleibt dazwischen eine Stufe.
    fn ecken(&self, z: f64) -> Option<Vec<[f64; 2]>> {
        let n = self.kanten.len();
        let mut out: Vec<[f64; 2]> = self.kanten.iter().map(|k| k.knoten).collect();
        for i in 0..n {
            let j = (i + n - 1) % n;
            let (a, b) = (&self.kanten[j], &self.kanten[i]);
            match a.zug.schnitt(a.knoten[1], &b.zug, b.knoten[0], z) {
                Some([s, t]) => {
                    out[j][1] = s;
                    out[i][0] = t;
                }
                None if a.zug.fluchtet(a.knoten[1], &b.zug, b.knoten[0], z) => {}
                None => return None,
            }
        }
        // Eine umgekehrte Kante weist auf einen kollabierten Raum hin.
        let richtig = |(k, e): (&Kante, &[f64; 2])| (e[1] - e[0]) * (k.knoten[1] - k.knoten[0]).signum() > EPS;
        let gut = self.kanten.iter().zip(&out).all(richtig);
        gut.then_some(out)
    }
    fn gebogen(&self) -> bool {
        self.kanten.iter().any(|k| k.zug.lauf.gebogen())
    }
    /// Umriss in der Höhe `z` über dem Wandfuß. Der Sehnenzug eines Bogens
    /// umschließt genau dessen Fläche.
    fn ring(&self, z: f64) -> Option<Vec<Pt>> {
        let mut out: Vec<Pt> = Vec::new();
        for (k, [von, bis]) in self.kanten.iter().zip(self.ecken(z)?) {
            for p in k.zug.punkte(von, bis, z, BILD) {
                if out.last().is_none_or(|q| q.dist(p) > EPS) {
                    out.push(p);
                }
            }
        }
        while out.len() > 1 && out[0].dist(out[out.len() - 1]) <= EPS {
            out.pop();
        }
        (out.len() >= 3).then_some(out)
    }
    /// Summe über alle Kanten in der Höhe `z`, dazu die Stufen.
    fn summe(&self, z: f64, wert: impl Fn(&Flanke, f64, f64) -> f64) -> Option<f64> {
        let ecken = self.ecken(z)?;
        let n = ecken.len();
        let mut out = 0.;
        for i in 0..n {
            let j = (i + 1) % n;
            let zug = &self.kanten[i].zug;
            out += wert(zug, ecken[i][0], ecken[i][1]);
            let stufe = zug.ort(ecken[i][1], z).dist(self.kanten[j].zug.ort(ecken[j][0], z));
            if stufe > EPS {
                out += stufe;
            }
        }
        Some(out)
    }
    /// Teilt eine Höhe an den Kronen und summiert darüber. `None`, sobald ein
    /// Wert fehlt.
    fn hoch(&self, von: f64, bis: f64, wert: impl Fn(f64) -> Option<f64>) -> Option<f64> {
        let mut z = vec![von];
        z.extend(self.kronen.iter().copied().filter(|k| *k > von + EPS && *k < bis - EPS));
        z.push(bis);
        let summe: f64 = z.windows(2).map(|w| integral(w[0], w[1], |z| wert(z).unwrap_or(f64::NAN))).sum();
        summe.is_finite().then_some(summe)
    }
}
fn einfach(ring: &[Pt]) -> bool {
    let size = area(ring);
    if !size.is_finite() || size <= EPS * EPS {
        return false;
    }
    let n = ring.len();
    pairs(ring).enumerate().all(|(i, (a, b))| {
        pairs(ring).enumerate().skip(i + 2).all(|(j, (c, d))| (i == 0 && j + 1 == n) || !intersects(a, b, c, d))
    })
}

impl Raum {
    /// Raum zwischen geraden Wänden für Prüfungen.
    #[cfg(test)]
    pub(crate) fn gerade(punkte: Vec<Pt>, waende: Vec<u32>, mitte: Pt, flaeche: f64) -> Self {
        Self { achsen: punkte.clone(), mitte, flaeche, innen: true, punkte, waende, kontur: None, bogen: None }
    }
    fn schraeg(&self) -> Option<&Kontur> {
        self.kontur.as_deref().filter(|k| !k.kronen.is_empty())
    }
    /// Verändert eine geneigte Wand den Raum mit der Höhe?
    pub(crate) fn geneigt(&self) -> bool {
        self.schraeg().is_some()
    }
    /// Umriss auf den Wandachsen, bei einer Bogenwand entlang des Bogens.
    pub(crate) fn achszug(&self) -> &[Pt] {
        self.bogen.as_deref().map_or(&self.achsen, |b| b)
    }
    /// Umfang am Wandfuß, Türen nicht abgezogen.
    pub(crate) fn umfang(&self) -> f64 {
        self.kontur
            .as_deref()
            .and_then(|k| k.summe(0., |f, a, b| f.strecke(a, b, 0.)))
            .unwrap_or_else(|| pairs(&self.punkte).map(|(a, b)| a.dist(b)).sum())
    }
    /// Umrisse von unten nach oben mit ihrer Höhe über dem Wandfuß, jeder mit
    /// gleich vielen Punkten. Dazwischen verlaufen die Wandseiten gerade.
    /// `None` bei einem lotrechten Raum oder wenn die Umrisse nicht zueinander
    /// passen.
    pub(crate) fn schraege_umrisse(&self, bis: f64) -> Option<Vec<(f64, Vec<Pt>)>> {
        let k = self.schraeg()?;
        let mut z = vec![0.];
        z.extend(k.kronen.iter().copied().filter(|k| *k > EPS && *k < bis - EPS));
        z.push(bis);
        let ringe: Vec<_> = z.into_iter().map(|z| k.ring(z).map(|r| (z, r))).collect::<Option<_>>()?;
        ringe.iter().all(|(_, r)| r.len() == ringe[0].1.len()).then_some(ringe)
    }
    /// Rauminhalt zwischen zwei Höhen über dem Wandfuß. `netto` ist die
    /// Bodenfläche ohne Öffnungen und Schächte. Diese laufen lotrecht durch.
    /// `None`, wenn sich der Umriss in einer Höhe nicht schließt.
    pub(crate) fn inhalt(&self, netto: f64, von: f64, bis: f64) -> Option<f64> {
        let Some(k) = self.schraeg() else { return Some(netto * (bis - von)) };
        let flaeche = |z: f64| k.ring(z).map(|r| area(&r));
        Some(k.hoch(von, bis, flaeche)? - (flaeche(0.)? - netto) * (bis - von))
    }
    /// Fläche der Wandseiten zwischen zwei Höhen, in der Neigung gemessen.
    pub(crate) fn wandflaeche(&self, von: f64, bis: f64) -> Option<f64> {
        let Some(k) = self.schraeg() else { return Some(self.umfang() * (bis - von)) };
        k.hoch(von, bis, |z| k.summe(z, |f, a, b| f.mantel(a, b, z)))
    }
    /// Fläche einer Öffnung auf der Wandseite des Raums. Auf einem Bogen ist sie
    /// innen und außen verschieden breit. `nr` zählt die Seiten eines freien
    /// Wandstücks.
    pub(crate) fn oeffnung(&self, wand: u32, nr: usize, breit: f64, von: f64, hoch: f64) -> f64 {
        let seiten = || self.kontur.iter().flat_map(|k| &k.kanten).filter(|k| k.wand == wand);
        let zug = seiten().nth(nr).or_else(|| seiten().next());
        zug.map_or(breit * hoch, |k| breit * hoch * k.zug.dehnung(von + 0.5 * hoch))
    }
}

/// Wie [`erkennen`], an gebogenen, geneigten und verjüngten Wänden entlang der
/// wirklichen Wandseite. Ohne solche Wände ist das Ergebnis dasselbe.
pub(crate) fn im_modell(doc: &Doc, book: &Book) -> Vec<Raum> {
    if book.volumes.forms.is_empty() {
        return erkennen(doc);
    }
    let items: HashMap<u32, &Item> = doc.items.iter().filter(|i| i.kind == Kind::Wall).map(|i| (i.id, i)).collect();
    let eigen = |id: &u32| items.get(id).is_some_and(|w| Lauf::eigen(book, w).is_some());
    if !book.volumes.forms.0.keys().any(eigen) {
        return erkennen(doc);
    }
    suchen(doc, true)
        .into_iter()
        .map(|(mut r, u)| {
            if !u.innen.as_ref().unwrap_or(&u.achsen).iter().flat_map(|k| &k.ids).any(eigen) {
                return r;
            }
            let innen = u.innen.as_ref().and_then(|k| Kontur::neu(k, 1., &items, book));
            r.innen = innen.is_some();
            let achsen = Kontur::neu(&u.achsen, 0.5, &items, book);
            r.bogen = achsen.as_ref().filter(|k| k.gebogen()).and_then(|k| k.ring(0.)).map(Arc::new);
            let kontur = innen.or(achsen);
            let ring = kontur.as_ref().and_then(|k| k.ring(0.)).unwrap_or_else(|| r.achsen.clone());
            r.flaeche = area(&ring);
            if let Some(m) = label(&ring, &[]) {
                r.mitte = m;
            }
            r.punkte = ring;
            r.kontur = kontur.map(Arc::new);
            r
        })
        .collect()
}

/// Außenflucht am Wandfuß zu einer Hülle auf den geraden Wandachsen. `None`,
/// wenn keine ihrer Wände eine eigene Form hat. `Some(None)`, wenn sich die
/// Flucht nicht schließen lässt.
pub(crate) fn aussenflucht(doc: &Doc, book: &Book, achse: &[Pt]) -> Option<Option<Vec<Pt>>> {
    if book.volumes.forms.is_empty() {
        return None;
    }
    let mut huelle = achse.to_vec();
    if pairs(&huelle).map(|(a, b)| a.x * b.y - a.y * b.x).sum::<f64>() < 0. {
        huelle.reverse();
    }
    let mut kette = Vec::new();
    let mut eigen = false;
    let mut luecke = false;
    for (a, b) in pairs(&huelle) {
        let (len, u) = (a.dist(b), (b - a) * a.dist(b).recip());
        let quer = |p: Pt| dot(p - a, normal(u)).abs();
        let flucht: Vec<&Item> =
            doc.items.iter().filter(|w| w.kind == Kind::Wall && quer(w.a) < 1e-3 && quer(w.b) < 1e-3).collect();
        // Wie an einer geraden Hülle gibt die dickste Wand der Flucht den Abstand vor.
        let half = 0.5 * flucht.iter().map(|w| w.thick).fold(0., f64::max);
        let mut stuecke: Vec<(f64, f64, &Item)> = flucht
            .into_iter()
            .map(|w| (dot(w.a - a, u), dot(w.b - a, u), w))
            .map(|(s, t, w)| (s.min(t), s.max(t), w))
            .filter(|(s, t, _)| *s < len - 1e-3 && *t > 1e-3)
            .collect();
        stuecke.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut bis = 0.;
        for (s, t, w) in stuecke {
            let form = Lauf::eigen(book, w).is_some();
            eigen |= form;
            luecke |= (s - bis).abs() > 1e-3 || t > len + 1e-3;
            bis = t;
            kette.push(Achskante { ids: vec![w.id], half, a: a + u * s, b: a + u * t });
        }
        luecke |= (bis - len).abs() > 1e-3;
    }
    if !eigen {
        return None;
    }
    let items: HashMap<u32, &Item> = doc.items.iter().filter(|i| i.kind == Kind::Wall).map(|i| (i.id, i)).collect();
    Some((!luecke).then(|| Kontur::neu(&kette, 0., &items, book)?.ring(0.)).flatten())
}

/// Punkte 5 cm vor beiden Seiten einer Öffnung, auf einem Bogen neben ihm.
/// `None` bei einer geraden Wand.
pub(crate) fn vor_oeffnung(book: &Book, wand: &Item, o: &Item) -> Option<[Pt; 2]> {
    let l = Lauf::eigen(book, wand)?;
    let s = l.station((o.a + o.b) * 0.5);
    let v = normal(l.richtung(s));
    Some([l.seite(1.).ort(s, 0.) + v * 0.05, l.seite(0.).ort(s, 0.) - v * 0.05])
}
