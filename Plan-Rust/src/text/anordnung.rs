//! PLN-07 · Gemeinsame Anordnung aller Planbeschriftungen.
//!
//! Der Kern kennt keine Fachmodule. Er bekommt Textfelder und liefert Plätze
//! ohne Überlagerung. Ein Feld mit freier Ausgangslage bleibt stehen. Sonst
//! rückt es auf den nächsten freien Platz und erhält eine Hinweislinie zu
//! seinem Anker. Von Hand versetzte Felder haben Vorrang vor allen anderen.
//! Einheit sind Bildpunkte oder Papiermillimeter, je nach Aufrufer.
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

/// Gedrehtes Rechteck um seine Mitte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Feld {
    pub mitte: Pos2,
    pub halb: Vec2,
    /// Drehung im Bogenmaß, im Uhrzeigersinn bei nach unten wachsendem y.
    pub winkel: f32,
}
impl Feld {
    pub fn neu(mitte: Pos2, halb: Vec2) -> Self {
        Self { mitte, halb, winkel: 0. }
    }
    fn achsen(&self) -> [Vec2; 2] {
        let u = Vec2::angled(self.winkel);
        [u, vec2(-u.y, u.x)]
    }
    pub fn ecken(&self) -> [Pos2; 4] {
        let [u, v] = self.achsen();
        let (a, b) = (u * self.halb.x, v * self.halb.y);
        [self.mitte - a - b, self.mitte + a - b, self.mitte + a + b, self.mitte - a + b]
    }
    pub fn rahmen(&self) -> Rect {
        let [u, v] = self.achsen();
        let (a, b) = (u * self.halb.x, v * self.halb.y);
        Rect::from_center_size(self.mitte, vec2(a.x.abs() + b.x.abs(), a.y.abs() + b.y.abs()) * 2.)
    }
    pub fn weiter(&self, um: f32) -> Self {
        Self { halb: self.halb + Vec2::splat(um), ..*self }
    }
    fn nach(&self, mitte: Pos2) -> Self {
        Self { mitte, ..*self }
    }
    /// Punkt im eigenen Achsenkreuz.
    fn lokal(&self, p: Pos2) -> Vec2 {
        let [u, v] = self.achsen();
        let d = p - self.mitte;
        vec2(d.dot(u), d.dot(v))
    }
    pub fn enthaelt(&self, p: Pos2) -> bool {
        let q = self.lokal(p);
        q.x.abs() <= self.halb.x && q.y.abs() <= self.halb.y
    }
    /// Nächster Punkt des Felds zu `p`.
    fn rand(&self, p: Pos2) -> Pos2 {
        let [u, v] = self.achsen();
        let q = self.lokal(p).clamp(-self.halb, self.halb);
        self.mitte + u * q.x + v * q.y
    }
    /// Zwei Felder überdecken sich. Eine gemeinsame Kante zählt nicht.
    pub fn trifft(&self, o: &Self) -> bool {
        const EPS: f32 = 1e-3;
        let d = o.mitte - self.mitte;
        let (a, b) = (self.achsen(), o.achsen());
        a.iter().chain(&b).all(|x| {
            let r = |n: &[Vec2; 2], h: Vec2| (n[0].dot(*x) * h.x).abs() + (n[1].dot(*x) * h.y).abs();
            d.dot(*x).abs() < r(&a, self.halb) + r(&b, o.halb) - EPS
        })
    }
    /// Anteil einer Strecke im Feld als Anfang und Ende zwischen 0 und 1.
    pub fn anteil(&self, [a, b]: [Pos2; 2]) -> Option<[f32; 2]> {
        let (p, q) = (self.lokal(a), self.lokal(b));
        let (mut von, mut bis) = (0f32, 1f32);
        for (p, q, h) in [(p.x, q.x, self.halb.x), (p.y, q.y, self.halb.y)] {
            let d = q - p;
            if d.abs() < 1e-6 {
                if p.abs() > h {
                    return None;
                }
            } else {
                let (s, t) = ((-h - p) / d, (h - p) / d);
                von = von.max(s.min(t));
                bis = bis.min(s.max(t));
            }
        }
        (bis > von).then_some([von, bis])
    }
}

/// Eine Beschriftung vor der Anordnung.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Schild {
    pub feld: Feld,
    /// Ziel der Hinweislinie. Ohne Angabe die Ausgangslage.
    pub anker: Option<Pos2>,
    /// Von Hand gewählte Mitte.
    pub hand: Option<Pos2>,
    /// Kleiner Rang sucht zuerst: 0 Maße und Koten, 1 Raumstempel, 2 übrige.
    pub rang: u8,
    /// Bleibt stehen, die anderen weichen aus, etwa Achsnamen in ihrer Blase.
    pub fest: bool,
    /// Die Ausgangslage ist zu eng, etwa ein Schacht. Das Schild rückt immer
    /// heraus.
    pub eng: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Regeln {
    /// Mindestabstand zweier Felder.
    pub spalt: f32,
    /// Größte Entfernung von der Ausgangslage.
    pub weite: f32,
    /// Ab diesem Abstand steht eine Hinweislinie.
    pub linie_ab: f32,
    /// Kein Feld ragt hinaus, etwa über den Bildausschnitt.
    pub grenze: Option<Rect>,
    /// Lieber innerhalb bleiben, etwa im Umriss der Zeichnung.
    pub rand: Option<Rect>,
    /// Die Grenze gilt auch für Handlagen, etwa am Blattrand. Auf der
    /// Zeichenfläche wandern sie dagegen mit dem Plan aus dem Bild.
    pub hand_halten: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Platz {
    pub mitte: Pos2,
    pub versetzt: bool,
    /// `false`, wenn im erlaubten Umkreis kein Platz frei ist.
    pub frei: bool,
    /// Das Feld liegt auf Zeichnungslinien und braucht einen hellen Grund.
    pub grund: bool,
    /// Hinweislinie, an fremden Texten unterbrochen.
    pub linie: Vec<[Pos2; 2]>,
}

/// Gleichmäßiges Suchgitter mit verketteten Listen je Zelle.
struct Raster {
    min: Pos2,
    zelle: f32,
    n: [usize; 2],
    kopf: Vec<u32>,
    kette: Vec<(u32, u32)>,
}
const LEER: u32 = u32::MAX;
impl Raster {
    fn neu(r: Rect, zelle: f32) -> Self {
        let zelle = zelle.max(r.width().max(r.height()) / 200.).max(1e-3);
        let n = [r.width(), r.height()].map(|l| (l / zelle).ceil().clamp(1., 201.) as usize);
        Self { min: r.min, zelle, n, kopf: vec![LEER; n[0] * n[1]], kette: Vec::new() }
    }
    fn bereich(&self, r: Rect) -> [std::ops::RangeInclusive<usize>; 2] {
        let k = |v: f32, n: usize| (v / self.zelle).floor().clamp(0., n as f32 - 1.) as usize;
        [
            k(r.min.x - self.min.x, self.n[0])..=k(r.max.x - self.min.x, self.n[0]),
            k(r.min.y - self.min.y, self.n[1])..=k(r.max.y - self.min.y, self.n[1]),
        ]
    }
    fn eintragen(&mut self, r: Rect, id: u32) {
        let [xs, ys] = self.bereich(r);
        for y in ys {
            for x in xs.clone() {
                let z = y * self.n[0] + x;
                self.kette.push((id, self.kopf[z]));
                self.kopf[z] = self.kette.len() as u32 - 1;
            }
        }
    }
    /// Einträge im Bereich, einzelne auch mehrfach. `f` beendet mit `true`.
    fn suchen(&self, r: Rect, mut f: impl FnMut(u32) -> bool) -> bool {
        let [xs, ys] = self.bereich(r);
        for y in ys {
            for x in xs.clone() {
                let mut k = self.kopf[y * self.n[0] + x];
                while k != LEER {
                    let (id, weiter) = self.kette[k as usize];
                    if f(id) {
                        return true;
                    }
                    k = weiter;
                }
            }
        }
        false
    }
}

struct Lage {
    felder: Vec<Feld>,
    raster: Raster,
    spalt: f32,
}
impl Lage {
    fn setzen(&mut self, f: Feld) {
        let f = f.weiter(self.spalt * 0.5);
        self.raster.eintragen(f.rahmen(), self.felder.len() as u32);
        self.felder.push(f);
    }
    fn frei(&self, f: &Feld) -> bool {
        let f = f.weiter(self.spalt * 0.5);
        !self.raster.suchen(f.rahmen(), |i| self.felder[i as usize].trifft(&f))
    }
    /// Wie viele Felder kreuzt die Strecke? Höchstens drei zählen.
    fn auf_linie(&self, s: [Pos2; 2]) -> usize {
        let mut da = [LEER; 3];
        let mut n = 0;
        self.raster.suchen(Rect::from_two_pos(s[0], s[1]), |i| {
            if !da[..n].contains(&i) && self.felder[i as usize].anteil(s).is_some() {
                da[n] = i;
                n += 1;
            }
            n == 3
        });
        n
    }
}

struct Linien {
    alle: Vec<[Pos2; 2]>,
    raster: Raster,
}
impl Linien {
    fn neu(alle: Vec<[Pos2; 2]>, r: Rect, zelle: f32) -> Self {
        let mut raster = Raster::neu(r, zelle);
        for (i, [a, b]) in alle.iter().enumerate() {
            if !Rect::from_two_pos(*a, *b).expand(0.01).intersects(r) {
                continue;
            }
            // Schräge Linien in Stücken, sonst belegen sie ihr ganzes Rechteck.
            let d = *b - *a;
            let gerade = d.x.abs().min(d.y.abs()) < raster.zelle;
            let n = if gerade { 1 } else { (d.length() / raster.zelle).ceil().clamp(1., 400.) as usize };
            for k in 0..n {
                let (s, t) = (*a + d * (k as f32 / n as f32), *a + d * ((k + 1) as f32 / n as f32));
                let stueck = Rect::from_two_pos(s, t);
                if stueck.expand(0.01).intersects(r) {
                    raster.eintragen(stueck, i as u32);
                }
            }
        }
        Self { alle, raster }
    }
    /// Zahl der Linien unter dem Feld, höchstens vier.
    fn unter(&self, f: &Feld) -> usize {
        let mut da = [LEER; 4];
        let mut n = 0;
        self.raster.suchen(f.rahmen(), |i| {
            if !da[..n].contains(&i) && f.anteil(self.alle[i as usize]).is_some() {
                da[n] = i;
                n += 1;
            }
            n == 4
        });
        n
    }
}

/// Suchrichtungen in Grad, bezogen auf die Leserichtung. Zuerst über und
/// unter der Zeile, dann seitlich, dann schräg.
const RICHTUNGEN: [f32; 16] = [
    -90., 90., 0., 180., -45., -135., 45., 135., -67.5, -112.5, 67.5, 112.5, -22.5, -157.5, 22.5, 157.5,
];
/// Schrittweite der Ringe als Vielfaches der halben Zeilenhöhe.
const SCHRITT: f32 = 0.7;

fn hinein(p: Pos2, f: &Feld, grenze: Option<Rect>) -> Pos2 {
    let Some(g) = grenze else { return p };
    let h = f.rahmen().size() * 0.5;
    if h.x * 2. > g.width() || h.y * 2. > g.height() {
        return p;
    }
    pos2(p.x.clamp(g.min.x + h.x, g.max.x - h.x), p.y.clamp(g.min.y + h.y, g.max.y - h.y))
}

/// Ordnet alle Schilder an. Das Ergebnis steht in der Reihenfolge der Eingabe.
/// `linien` wird nur gelesen, wenn ein Schild weichen muss oder von Hand
/// versetzt ist.
pub(crate) fn anordnen(schilder: &[Schild], r: &Regeln, linien: impl FnOnce() -> Vec<[Pos2; 2]>) -> Vec<Platz> {
    if schilder.is_empty() {
        return Vec::new();
    }
    let mut alles = Rect::NOTHING;
    let mut hoehe = 0.;
    for s in schilder {
        alles = alles.union(s.feld.rahmen());
        if let Some(h) = s.hand {
            alles = alles.union(s.feld.nach(h).rahmen());
        }
        hoehe += s.feld.halb.y;
    }
    let hoehe = hoehe / schilder.len() as f32;
    let suchraum = alles.expand(r.weite.min(alles.width().max(alles.height()) * 0.5 + 20. * hoehe));
    let zelle = (hoehe * 5.).max(1e-3);
    let mut lage = Lage { felder: Vec::new(), raster: Raster::neu(suchraum, zelle), spalt: r.spalt };
    let mut platz: Vec<Platz> = schilder
        .iter()
        .map(|s| Platz { mitte: s.feld.mitte, versetzt: false, frei: true, grund: false, linie: Vec::new() })
        .collect();
    let mut offen = Vec::new();
    // Handlagen stehen fest. Nur wenn zwei aufeinander liegen, weicht die zweite.
    for (i, s) in schilder.iter().enumerate() {
        let Some(h) = s.hand else { continue };
        platz[i].mitte = hinein(h, &s.feld, r.grenze.filter(|_| r.hand_halten));
        platz[i].versetzt = true;
        let f = s.feld.nach(platz[i].mitte);
        if lage.frei(&f) {
            lage.setzen(f);
        } else {
            offen.push(i);
        }
    }
    for s in schilder.iter().filter(|s| s.fest && s.hand.is_none()) {
        lage.setzen(s.feld);
    }
    let mut folge: Vec<usize> = (0..schilder.len()).filter(|&i| !schilder[i].fest && schilder[i].hand.is_none()).collect();
    folge.sort_by_key(|&i| schilder[i].rang);
    // Zuerst bleibt stehen, was stehen kann. So wandern möglichst wenige.
    for i in folge {
        let s = &schilder[i];
        let p = hinein(s.feld.mitte, &s.feld, r.grenze);
        let f = s.feld.nach(p);
        if !s.eng && lage.frei(&f) {
            platz[i].versetzt = p != s.feld.mitte;
            platz[i].mitte = p;
            lage.setzen(f);
        } else {
            offen.push(i);
        }
    }
    let hand = schilder.iter().any(|s| s.hand.is_some());
    if offen.is_empty() && !hand {
        return platz;
    }
    let linien = Linien::neu(linien(), suchraum, zelle);
    for i in offen {
        let s = &schilder[i];
        let von = platz[i].mitte;
        match suchen(s, hinein(von, &s.feld, r.grenze), &lage, &linien, r) {
            Some(p) => {
                platz[i].mitte = p;
                platz[i].versetzt = true;
                lage.setzen(s.feld.nach(p));
            }
            None => platz[i].frei = false,
        }
    }
    for (i, s) in schilder.iter().enumerate() {
        if !platz[i].versetzt || !platz[i].frei {
            continue;
        }
        let f = s.feld.nach(platz[i].mitte);
        platz[i].grund = linien.unter(&f) > 0;
        let ziel = s.anker.unwrap_or(s.feld.mitte);
        let weg = s.hand.map_or(f.mitte.distance(s.feld.mitte), |_| f.rand(ziel).distance(ziel));
        if weg <= r.linie_ab || f.enthaelt(ziel) {
            continue;
        }
        platz[i].linie = unterbrochen([f.rand(ziel), ziel], &f, &lage);
    }
    platz
}

fn suchen(s: &Schild, von: Pos2, lage: &Lage, linien: &Linien, r: &Regeln) -> Option<Pos2> {
    let h = s.feld.halb.x.min(s.feld.halb.y).max(1e-3);
    let anker = s.anker.unwrap_or(s.feld.mitte);
    let richtungen = RICHTUNGEN.map(|g| Vec2::angled(s.feld.winkel + g.to_radians()));
    let mut best = None;
    let mut kosten = f32::INFINITY;
    let mut k = 1;
    loop {
        let weg = SCHRITT * h * k as f32;
        // Weiter außen wird es nie billiger als die reine Entfernung.
        if weg > r.weite || weg >= kosten {
            return best;
        }
        for d in richtungen {
            let f = s.feld.nach(von + d * weg);
            let rahmen = f.rahmen();
            if r.grenze.is_some_and(|g| !g.expand(1e-3).contains_rect(rahmen)) || !lage.frei(&f) {
                continue;
            }
            let mut c = weg;
            if r.rand.is_some_and(|g| !g.expand(1e-3).contains_rect(rahmen)) {
                c += 12. * h;
            }
            if c < kosten {
                c += 0.6 * h * linien.unter(&f) as f32;
            }
            if c < kosten {
                c += 3. * h * lage.auf_linie([f.rand(anker), anker]) as f32;
            }
            if c < kosten {
                kosten = c;
                best = Some(f.mitte);
            }
        }
        k += 1;
    }
}

/// Teile der Strecke außerhalb fremder Textfelder.
fn unterbrochen(s: [Pos2; 2], eigen: &Feld, lage: &Lage) -> Vec<[Pos2; 2]> {
    let mut weg: Vec<[f32; 2]> = Vec::new();
    lage.raster.suchen(Rect::from_two_pos(s[0], s[1]), |i| {
        let f = &lage.felder[i as usize];
        if f.mitte != eigen.mitte {
            weg.extend(f.anteil(s));
        }
        false
    });
    weg.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let d = s[1] - s[0];
    let mut out = Vec::new();
    let mut von = 0f32;
    for [a, b] in weg.into_iter().chain([[1., 1.]]) {
        if (a - von) * d.length() > 1e-3 {
            out.push([s[0] + d * von, s[0] + d * a]);
        }
        von = von.max(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schild(x: f32, y: f32) -> Schild {
        Schild { feld: Feld::neu(pos2(x, y), vec2(10., 2.)), anker: None, hand: None, rang: 2, fest: false, eng: false }
    }
    const R: Regeln = Regeln { spalt: 0.5, weite: 60., linie_ab: 4., grenze: None, rand: None, hand_halten: true };
    fn nah(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 0.01
    }

    /// Zwei Felder 20 × 4 am selben Ort, Spalt 0,5. Nötig sind 2 + 2 + 0,5 =
    /// 4,5 Abstand. Die Ringe liegen bei 1,4 · k, also 5,6 im vierten Ring.
    /// Der erste Platz liegt über der Zeile. Die Hinweislinie beginnt an der
    /// Unterkante bei −5,6 + 2 = −3,6 und endet am Feld des Nachbarn, das mit
    /// halbem Spalt bis −2,25 reicht.
    #[test]
    fn zweites_feld_rueckt_mit_hinweislinie_aus() {
        let p = anordnen(&[schild(0., 0.), schild(0., 0.)], &R, Vec::new);
        assert!(!p[0].versetzt && nah(p[0].mitte, pos2(0., 0.)));
        assert!(p[1].versetzt && p[1].frei && nah(p[1].mitte, pos2(0., -5.6)), "{:?}", p[1]);
        assert_eq!(p[1].linie.len(), 1);
        assert!(nah(p[1].linie[0][0], pos2(0., -3.6)) && nah(p[1].linie[0][1], pos2(0., -2.25)), "{:?}", p[1].linie);
    }

    /// Freie Felder rühren sich nicht, auch wenn sie sich fast berühren:
    /// 4,5 Abstand reicht genau.
    #[test]
    fn freie_felder_bleiben_stehen() {
        let p = anordnen(&[schild(0., 0.), schild(0., 4.5), schild(21., 0.)], &R, || panic!("Linien nicht nötig"));
        assert!(p.iter().all(|p| !p.versetzt && p.linie.is_empty()));
    }

    #[test]
    fn handlage_bleibt_und_die_andere_weicht() {
        let mut a = schild(0., 30.);
        a.hand = Some(pos2(0., 1.));
        let p = anordnen(&[schild(0., 0.), a], &R, Vec::new);
        assert!(nah(p[1].mitte, pos2(0., 1.)));
        assert!(p[0].versetzt, "Das automatische Schild macht Platz");
        // Von der Unterkante bei 3 bis zum Anker bei 30.
        assert!(nah(p[1].linie.last().unwrap()[1], pos2(0., 30.)));
    }

    #[test]
    fn unverrueckbares_bleibt_und_rang_entscheidet() {
        let mut blase = schild(0., 0.);
        blase.fest = true;
        let mut mass = schild(0., 0.);
        mass.rang = 0;
        let p = anordnen(&[schild(0., 6.), blase, mass], &R, Vec::new);
        assert!(!p[1].versetzt && p[2].versetzt && !p[0].versetzt);
        // Oben ist frei, unten steht das Schild bei 6.
        assert!(nah(p[2].mitte, pos2(0., -5.6)));
    }

    /// Rahmen 40 × 20: Ein Feld bei x = 18 ragt um 18 + 10 − 20 = 8 hinaus.
    #[test]
    fn text_bleibt_im_ausschnitt() {
        let g = Rect::from_center_size(Pos2::ZERO, vec2(40., 20.));
        let r = Regeln { grenze: Some(g), ..R };
        let p = anordnen(&[schild(18., 0.)], &r, Vec::new);
        assert!(nah(p[0].mitte, pos2(10., 0.)) && p[0].versetzt);
        // Fünf Zeilen à 4,5 passen nicht in 20 Höhe, jede ist 20 breit.
        let viele = vec![schild(-10., 0.); 12];
        let p = anordnen(&viele, &r, Vec::new);
        assert!(p.iter().any(|p| !p.frei));
        assert!(p.iter().filter(|p| p.frei).all(|p| g.expand(0.01).contains(p.mitte)));
    }

    #[test]
    fn gedrehte_felder() {
        // Um 90° gedreht reicht das Feld nur 2 nach rechts, sein Nachbar 10
        // nach links: 12 trennt genau.
        let steil = Feld { mitte: Pos2::ZERO, halb: vec2(10., 2.), winkel: std::f32::consts::FRAC_PI_2 };
        assert!(!steil.trifft(&Feld::neu(pos2(12., 0.), vec2(10., 2.))));
        assert!(steil.trifft(&Feld::neu(pos2(11.9, 0.), vec2(10., 2.))));
        // Bei 45° liegen die umschließenden Rechtecke übereinander, die Felder nicht.
        let schraeg = Feld { winkel: std::f32::consts::FRAC_PI_4, ..steil };
        let neben = Feld { mitte: pos2(5., -5.), ..schraeg };
        assert!(schraeg.rahmen().intersects(neben.rahmen()) && !schraeg.trifft(&neben));
    }

    #[test]
    fn dichtes_feld_ohne_ueberlagerung() {
        // 15 × 15 Texte im Abstand 8 × 3, jeder 20 × 4.
        let v: Vec<Schild> = (0..225).map(|i| schild((i % 15) as f32 * 8., (i / 15) as f32 * 3.)).collect();
        let r = Regeln { weite: 200., ..R };
        let p = anordnen(&v, &r, Vec::new);
        let felder: Vec<Feld> = p.iter().map(|p| Feld::neu(p.mitte, vec2(10., 2.))).collect();
        assert!(p.iter().all(|p| p.frei));
        for (i, a) in felder.iter().enumerate() {
            assert!(!felder[..i].iter().any(|b| b.trifft(a)), "{i}");
        }
    }
}
