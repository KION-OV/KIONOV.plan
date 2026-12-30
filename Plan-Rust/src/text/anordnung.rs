//! PLN-07 · Gemeinsame Anordnung aller Planbeschriftungen.
//!
//! Der Kern kennt keine Fachmodule. Er bekommt Textfelder und liefert Plätze
//! ohne Überlagerung. Ein Feld mit freier Ausgangslage bleibt stehen. Sonst
//! rückt es auf den nächsten freien Platz und erhält eine Hinweislinie zu
//! seinem Anker. Von Hand versetzte Felder haben Vorrang vor allen anderen.
//! Mit [`Regeln::meiden`] weicht ein Feld auch Linien aus, etwa auf
//! Ausführungsplänen: Eine Maßlinie wiegt schwer, eine Schraffur wenig.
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

/// Wohin eine Beschriftung ausweichen darf, wenn sie Linien meidet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Spielraum {
    /// Ringsum. Ab [`Regeln::linie_ab`] mit Hinweislinie.
    #[default]
    Frei,
    /// Entlang einer Richtung bis zu dieser Entfernung, etwa eine Maßzahl in
    /// ihrem Abschnitt.
    Schiene(Vec2, f32),
    /// Im Rechteck, ohne Hinweislinie, etwa ein Raumstempel im Raum.
    Raum(Rect),
    /// Am eigenen Zeichen, das stehen bleibt, etwa eine Höhe an ihrem Dreieck:
    /// hier, um diesen Vektor auf der anderen Seite oder von dort nach außen.
    Seiten(Vec2),
}

/// Zeichnungslinie mit ihrem Gewicht für [`Regeln::meiden`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Linie {
    pub strecke: [Pos2; 2],
    /// Umweg, den ein Text für diese Linie in Kauf nimmt.
    pub gewicht: f32,
}
impl From<[Pos2; 2]> for Linie {
    fn from(strecke: [Pos2; 2]) -> Self {
        Self { strecke, gewicht: 1. }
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
    pub spiel: Spielraum,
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
    /// Texte weichen auch Linien aus, höchstens so weit. Wer trotzdem auf einer
    /// Linie steht, bekommt einen hellen Grund.
    pub meiden: Option<f32>,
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
pub(super) struct Raster {
    min: Pos2,
    zelle: f32,
    n: [usize; 2],
    kopf: Vec<u32>,
    kette: Vec<(u32, u32)>,
}
const LEER: u32 = u32::MAX;
impl Raster {
    pub fn neu(r: Rect, zelle: f32) -> Self {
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
    pub fn eintragen(&mut self, r: Rect, id: u32) {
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
    pub fn suchen(&self, r: Rect, mut f: impl FnMut(u32) -> bool) -> bool {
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
    fn setzen(&mut self, f: Feld) -> usize {
        let f = f.weiter(self.spalt * 0.5);
        self.raster.eintragen(f.rahmen(), self.felder.len() as u32);
        self.felder.push(f);
        self.felder.len() - 1
    }
    /// Das Feld belegt keinen Platz mehr.
    fn entfernen(&mut self, nr: usize) {
        self.felder[nr] = Feld::neu(pos2(1e9, 1e9), Vec2::ZERO);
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

/// Leichte Linien wie Schraffuren und Stufen zählen zusammen höchstens so viel.
const LEICHT_HOECHSTENS: f32 = 4.;
/// Bis zu diesem Gewicht gilt eine Linie als leicht.
const LEICHT: f32 = 1.4;

struct Linien {
    alle: Vec<Linie>,
    raster: Raster,
}
impl Linien {
    fn neu(alle: Vec<Linie>, r: Rect, zelle: f32) -> Self {
        let mut raster = Raster::neu(r, zelle);
        for (i, Linie { strecke: [a, b], .. }) in alle.iter().enumerate() {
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
            if !da[..n].contains(&i) && f.anteil(self.alle[i as usize].strecke).is_some() {
                da[n] = i;
                n += 1;
            }
            n == 4
        });
        n
    }
    /// Gewicht aller Linien unter dem Feld. Eine Linie entlang der Schrift stört
    /// mehr als eine, die nur ein Zeichen kreuzt.
    fn last(&self, f: &Feld) -> f32 {
        // Ober- und Unterkante haben Luft, der erste und letzte Buchstabe nicht.
        let f = Feld { halb: f.halb + vec2(0.15, -0.1 * f.halb.y.min(2.)), ..*f };
        let mut da: Vec<u32> = Vec::new();
        self.raster.suchen(f.rahmen(), |i| {
            da.push(i);
            false
        });
        da.sort_unstable();
        da.dedup();
        let (mut leicht, mut schwer) = (0., 0.);
        for l in da.into_iter().map(|i| self.alle[i as usize]) {
            let Some([von, bis]) = f.anteil(l.strecke) else { continue };
            let lang = (bis - von) * l.strecke[0].distance(l.strecke[1]);
            let last = l.gewicht * (1. + 0.2 * lang);
            if l.gewicht <= LEICHT {
                leicht += last;
            } else {
                schwer += last;
            }
        }
        schwer + leicht.min(LEICHT_HOECHSTENS)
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
pub(crate) fn anordnen(schilder: &[Schild], r: &Regeln, linien: impl FnOnce() -> Vec<Linie>) -> Vec<Platz> {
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
    // Nummer des belegten Felds je Schild.
    let mut belegt: Vec<Option<usize>> = vec![None; schilder.len()];
    // Handlagen stehen fest. Nur wenn zwei aufeinander liegen, weicht die zweite.
    for (i, s) in schilder.iter().enumerate() {
        let Some(h) = s.hand else { continue };
        platz[i].mitte = hinein(h, &s.feld, r.grenze.filter(|_| r.hand_halten));
        platz[i].versetzt = true;
        let f = s.feld.nach(platz[i].mitte);
        if lage.frei(&f) {
            belegt[i] = Some(lage.setzen(f));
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
    for &i in &folge {
        let s = &schilder[i];
        let p = hinein(s.feld.mitte, &s.feld, r.grenze);
        let f = s.feld.nach(p);
        if !s.eng && lage.frei(&f) {
            platz[i].versetzt = p != s.feld.mitte;
            platz[i].mitte = p;
            belegt[i] = Some(lage.setzen(f));
        } else {
            offen.push(i);
        }
    }
    let hand = schilder.iter().any(|s| s.hand.is_some());
    if offen.is_empty() && !hand && r.meiden.is_none() {
        return platz;
    }
    let linien = Linien::neu(linien(), suchraum, zelle);
    for i in offen {
        let s = &schilder[i];
        let von = platz[i].mitte;
        let nah = r.meiden.filter(|_| s.hand.is_none()).and_then(|weit| ausweichen(s, von, &lage, &linien, r, weit));
        match nah.or_else(|| suchen(s, hinein(von, &s.feld, r.grenze), &lage, &linien, r)) {
            Some(p) => {
                platz[i].mitte = p;
                platz[i].versetzt = true;
                belegt[i] = Some(lage.setzen(s.feld.nach(p)));
            }
            None => platz[i].frei = false,
        }
    }
    // Danach suchen Texte auf störenden Linien in der Nähe eine freiere Stelle.
    if let Some(weit) = r.meiden {
        for i in folge {
            let (s, von) = (&schilder[i], platz[i].mitte);
            let Some(nr) = belegt[i].filter(|_| linien.last(&s.feld.nach(von)) > 0.) else { continue };
            lage.entfernen(nr);
            let neu = ausweichen(s, von, &lage, &linien, r, weit).unwrap_or(von);
            platz[i].versetzt |= neu != von;
            platz[i].mitte = neu;
            belegt[i] = Some(lage.setzen(s.feld.nach(neu)));
        }
    }
    for (i, s) in schilder.iter().enumerate() {
        let f = s.feld.nach(platz[i].mitte);
        platz[i].grund = match r.meiden {
            Some(_) => linien.last(&f) > 0.,
            None => platz[i].versetzt && platz[i].frei && linien.unter(&f) > 0,
        };
        if !platz[i].versetzt || !platz[i].frei {
            continue;
        }
        let ziel = s.anker.unwrap_or(s.feld.mitte);
        let weg = s.hand.map_or(f.mitte.distance(s.feld.mitte), |_| f.rand(ziel).distance(ziel));
        let daheim = r.meiden.is_some()
            && match s.spiel {
                Spielraum::Raum(raum) => raum.contains(f.mitte),
                Spielraum::Schiene(u, weit) => {
                    let um = f.mitte - s.feld.mitte;
                    (um - u * um.dot(u)).length() < 0.01 && um.length() <= weit + 0.01
                }
                Spielraum::Seiten(v) => {
                    let (um, u) = (f.mitte - s.feld.mitte, v.normalized());
                    (um - u * um.dot(u)).length() < 0.01 && um.length() <= v.length() + HINAUS + 0.01
                }
                Spielraum::Frei => false,
            };
        if weg <= r.linie_ab || f.enthaelt(ziel) || daheim {
            continue;
        }
        platz[i].linie = unterbrochen([f.rand(ziel), ziel], &f, &lage);
    }
    platz
}

/// Schrittweite beim Ausweichen vor Linien.
const NAH: f32 = 0.9;
/// So viel Umweg kostet es, den eigenen Abschnitt oder Raum zu verlassen.
const FREMD: f32 = 8.;
/// So weit rückt eine Höhe von ihrem Dreieck ab.
const HINAUS: f32 = 6.;

/// Bester freier Platz in der Nähe. Umweg und Linien unter dem Text zählen
/// zusammen. Die Ausgangslage und `jetzt` nehmen am Vergleich teil.
fn ausweichen(s: &Schild, jetzt: Pos2, lage: &Lage, linien: &Linien, r: &Regeln, weit: f32) -> Option<Pos2> {
    let start = s.feld.mitte;
    let anker = s.anker.unwrap_or(start);
    let mut best = None;
    let mut kosten = f32::INFINITY;
    let mut pruefen = |p: Pos2, umweg: f32| {
        if umweg >= kosten {
            return;
        }
        let f = s.feld.nach(p);
        let rahmen = f.rahmen();
        if r.grenze.is_some_and(|g| !g.expand(1e-3).contains_rect(rahmen)) || !lage.frei(&f) {
            return;
        }
        let mut c = umweg + linien.last(&f);
        if r.rand.is_some_and(|g| !g.expand(1e-3).contains_rect(rahmen)) {
            c += 12.;
        }
        if c < kosten && f.rand(anker).distance(anker) > r.linie_ab {
            c += 3. * lage.auf_linie([f.rand(anker), anker]) as f32;
        }
        if c < kosten {
            kosten = c;
            best = Some(p);
        }
    };
    let mut fremd = 0.;
    match s.spiel {
        _ if s.eng => {}
        Spielraum::Frei => pruefen(start, 0.),
        Spielraum::Schiene(u, bis) => {
            pruefen(start, 0.);
            for k in 1..=(bis / NAH) as usize {
                let um = k as f32 * NAH;
                pruefen(start + u * um, 0.3 * um);
                pruefen(start - u * um, 0.3 * um);
            }
            fremd = FREMD;
        }
        Spielraum::Seiten(v) => {
            let hinaus = v.normalized();
            for k in 0..=(HINAUS / NAH) as usize {
                let um = k as f32 * NAH;
                pruefen(start - hinaus * um, um);
                pruefen(start + v + hinaus * um, 1.5 + um);
            }
            fremd = FREMD;
        }
        Spielraum::Raum(raum) => {
            let frei = (raum.size() - s.feld.rahmen().size()) * 0.5;
            if frei.min_elem() >= 0. {
                // Höchstens 41 × 41 Stellen je Raum.
                let n = [frei.x, frei.y].map(|f| (f / NAH).floor().min(20.) as i32);
                let teil = |i: i32, n: i32, f: f32| if n == 0 { 0. } else { f * i as f32 / n as f32 };
                for y in -n[1]..=n[1] {
                    for x in -n[0]..=n[0] {
                        let p = raum.center() + vec2(teil(x, n[0], frei.x), teil(y, n[1], frei.y));
                        pruefen(p, 0.15 * p.distance(start));
                    }
                }
            }
            // Eine passende Ausgangslage zählt auch neben dem Suchgitter.
            let passt = raum.expand(1e-3).contains_rect(s.feld.rahmen());
            pruefen(start, if passt { 0. } else { FREMD });
            fremd = FREMD;
        }
    }
    if jetzt != start {
        pruefen(jetzt, jetzt.distance(start) + fremd);
    }
    let richtungen = RICHTUNGEN.map(|g| Vec2::angled(s.feld.winkel + g.to_radians()));
    for k in 1..=(weit / NAH) as usize {
        let weg = k as f32 * NAH;
        for d in richtungen {
            pruefen(start + d * weg, weg + fremd);
        }
    }
    best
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
        Schild { feld: Feld::neu(pos2(x, y), vec2(10., 2.)), anker: None, hand: None, rang: 2, fest: false, eng: false, spiel: Spielraum::Frei }
    }
    const R: Regeln = Regeln { spalt: 0.5, weite: 60., linie_ab: 4., grenze: None, rand: None, hand_halten: true, meiden: None };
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

    fn linie(a: Pos2, b: Pos2, gewicht: f32) -> Linie {
        Linie { strecke: [a, b], gewicht }
    }

    /// Feld 20 × 4. Für Linien gilt in der Höhe je Rand 0,2 weniger, also ±1,8,
    /// in der Breite je Rand 0,15 mehr, also ±10,15.
    /// Eine schwere Linie liegt längs bei y = 0,1. Nach oben ist der Text ab
    /// 1,7 frei, in Schritten von 0,9 also bei 1,8. Ohne `meiden` bleibt er
    /// stehen.
    #[test]
    fn text_rueckt_von_der_masslinie() {
        let l = || vec![linie(pos2(-40., 0.1), pos2(40., 0.1), 4.)];
        let r = Regeln { meiden: Some(12.), ..R };
        let p = anordnen(&[schild(0., 0.)], &r, l);
        assert!(nah(p[0].mitte, pos2(0., -1.8)) && p[0].versetzt, "{:?}", p[0]);
        assert!(!p[0].grund && p[0].linie.is_empty());
        let p = anordnen(&[schild(0., 0.)], &R, l);
        assert!(!p[0].versetzt && !p[0].grund);
    }

    /// Eine Schraffur mit neun Linien zu 0,1 quer durch den Text kostet je
    /// 0,1 · (1 + 0,2 · 3,6) = 0,172, zusammen 1,55. Ein freier Platz läge 12
    /// entfernt. Der Text bleibt und bekommt einen hellen Grund.
    #[test]
    fn text_bleibt_auf_leichter_schraffur_mit_grund() {
        let l = || (-4..=4).map(|i| linie(pos2(i as f32 * 2., -12.), pos2(i as f32 * 2., 12.), 0.1)).collect();
        let p = anordnen(&[schild(0., 0.)], &Regeln { meiden: Some(12.), ..R }, l);
        assert!(!p[0].versetzt && p[0].grund, "{:?}", p[0]);
    }

    /// Eine senkrechte Linie bei x = 2 kreuzt die Zahl. Auf der Schiene ist sie
    /// ab x − 10,15 ≥ 2 oder x + 10,15 ≤ 2 frei. Nach links reichen 8,15 und
    /// damit 10 · 0,9 = 9, das kostet 0,3 · 9 = 2,7. Bleiben kostet
    /// 4 · (1 + 0,2 · 3,6) = 6,88.
    #[test]
    fn masszahl_gleitet_in_ihrem_abschnitt() {
        let mut s = schild(0., 0.);
        s.spiel = Spielraum::Schiene(vec2(1., 0.), 10.);
        let l = || vec![linie(pos2(2., -40.), pos2(2., 40.), 4.)];
        let p = anordnen(&[s], &Regeln { meiden: Some(12.), linie_ab: 1., ..R }, l);
        assert!(nah(p[0].mitte, pos2(-9., 0.)) && p[0].linie.is_empty(), "{:?}", p[0]);
    }

    /// Raum 42 × 20 um den Nullpunkt mit einer schweren Linie bei x = 0. Der
    /// Stempel ist ab |x| = 10,15 frei und passt bis |x| = 21 − 10 = 11 in den
    /// Raum. Er rückt zur Seite und bleibt ohne Hinweislinie im Raum.
    #[test]
    fn stempel_bleibt_im_raum() {
        let raum = Rect::from_center_size(Pos2::ZERO, vec2(42., 20.));
        let mut s = schild(0., 0.);
        s.spiel = Spielraum::Raum(raum);
        let l = || vec![linie(pos2(0., -10.), pos2(0., 10.), 4.)];
        let p = anordnen(&[s], &Regeln { meiden: Some(12.), linie_ab: 1., ..R }, l);
        let f = Feld { mitte: p[0].mitte, ..s.feld };
        assert!(raum.contains_rect(f.rahmen()) && f.mitte.x.abs() >= 10.15, "{:?}", p[0]);
        assert!(p[0].linie.is_empty());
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
