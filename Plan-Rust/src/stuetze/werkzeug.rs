//! Stützenwerkzeug im Grundriss (Taste C). Drei Arten: einzelne Stütze,
//! Raster n × m und Träger von Punkt zu Punkt. Jeder Abschluss geht als
//! [`Auftrag`](super::Auftrag) über die gemeinsame Fachoperation.
use super::{Auftrag, Teil, Tragwerk, STANDARD_STUETZE, STANDARD_TRAEGER};
use crate::kern::Pt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Modus {
    /// Ein Klick setzt eine Stütze.
    #[default]
    Stuetze,
    /// Ein Klick setzt ein Raster ab der linken unteren Ecke.
    Raster,
    /// Zwei Klicks setzen einen Träger, bevorzugt von Stütze zu Stütze.
    Traeger,
}
impl Modus {
    pub(crate) const ALLE: [Self; 3] = [Self::Stuetze, Self::Raster, Self::Traeger];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Stuetze => "Stütze",
            Self::Raster => "Raster",
            Self::Traeger => "Träger",
        }
    }
    pub(crate) fn hinweis(self) -> &'static str {
        match self {
            Self::Stuetze => "Klick setzt eine Stütze. Fang an Wandecken, Achsschnitten und Raster. dx;dy tippen setzt relativ zur letzten.",
            Self::Raster => "Klick setzt das Raster ab der ersten Stütze. Anzahl und Abstand in der Infoleiste.",
            Self::Traeger => "Anfang und Ende setzen, am besten auf Stützen. Länge oder Länge<Winkel tippen.",
        }
    }
}

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Clone, Debug)]
pub(crate) struct Werkzeug {
    pub(crate) aktiv: bool,
    pub(crate) modus: Modus,
    pub(crate) typ_stuetze: String,
    pub(crate) typ_traeger: String,
    /// Drehung neuer Stützen und des Rasters in Grad.
    pub(crate) drehung: f64,
    pub(crate) nx: u32,
    pub(crate) ny: u32,
    pub(crate) dx: f64,
    pub(crate) dy: f64,
    pub(crate) unter_decke: f64,
    /// Anfang des laufenden Trägers.
    pub(crate) start: Option<Pt>,
    /// Zuletzt gesetzte Stütze als Bezug für getippte Maße.
    pub(crate) letzte: Option<Pt>,
    /// Getipptes Maß am Zeiger.
    pub(crate) eingabe: String,
    pub(crate) gewaehlt: Option<Teil>,
    /// Eigenschaften rechts offen.
    pub(crate) fenster: bool,
    /// Eingabe für „Kopieren in Reihe“: Anzahl, dx, dy.
    pub(crate) reihe: (u32, f64, f64),
}
impl Default for Werkzeug {
    fn default() -> Self {
        Self {
            aktiv: false,
            modus: Modus::Stuetze,
            typ_stuetze: STANDARD_STUETZE.into(),
            typ_traeger: STANDARD_TRAEGER.into(),
            drehung: 0.,
            nx: 3,
            ny: 2,
            dx: 5.,
            dy: 5.,
            unter_decke: 0.,
            start: None,
            letzte: None,
            eingabe: String::new(),
            gewaehlt: None,
            fenster: false,
            reihe: (3, 5., 0.),
        }
    }
}

impl Werkzeug {
    /// Bricht den laufenden Schritt ab. Liefert, ob etwas lief.
    pub(crate) fn abbrechen(&mut self) -> bool {
        let lief = self.start.is_some() || !self.eingabe.is_empty();
        self.start = None;
        self.eingabe.clear();
        lief
    }
    pub(crate) fn beenden(&mut self) {
        self.abbrechen();
        self.aktiv = false;
    }
    /// Nimmt getippte Zeichen an. Gibt `true` zurück, wenn sie verbraucht sind.
    pub(crate) fn tippen(&mut self, s: &str) -> bool {
        if s.is_empty()
            || (self.eingabe.is_empty() && !s.chars().any(|c| c.is_ascii_digit() || "=+-.,;".contains(c)))
            || !s.chars().all(|c| "0123456789.,-;+<=° cCmM".contains(c))
            || self.eingabe.len() + s.len() > 64
        {
            return false;
        }
        self.eingabe.push_str(s);
        true
    }
    /// Bezugspunkt für getippte Maße.
    fn bezug(&self) -> Option<Pt> {
        match self.modus {
            Modus::Traeger => self.start,
            _ => self.letzte,
        }
    }
    /// Punkt aus der Eingabe oder dem Zeiger.
    pub(crate) fn punkt(&self, zeiger: Pt) -> Result<Pt, String> {
        if self.eingabe.trim().is_empty() {
            return Ok(zeiger);
        }
        crate::flaeche::measure(&self.eingabe, self.bezug(), zeiger)
    }
    /// Verarbeitet einen gesetzten Punkt. Liefert den Auftrag, sobald er
    /// vollständig ist.
    pub(crate) fn setzen(&mut self, p: Pt, ebene: usize) -> Option<Auftrag> {
        self.eingabe.clear();
        match self.modus {
            Modus::Stuetze => {
                self.letzte = Some(p);
                Some(Auftrag::Stuetzen {
                    ebene,
                    typ: self.typ_stuetze.clone(),
                    punkte: vec![p],
                    drehung: self.drehung,
                })
            }
            Modus::Raster => {
                self.letzte = Some(p);
                Some(Auftrag::Raster {
                    ebene,
                    typ: self.typ_stuetze.clone(),
                    ursprung: p,
                    nx: self.nx,
                    ny: self.ny,
                    dx: self.dx,
                    dy: self.dy,
                    drehung: self.drehung,
                })
            }
            Modus::Traeger => match self.start.take() {
                None => {
                    self.start = Some(p);
                    None
                }
                Some(a) if a.dist(p) < 1e-6 => {
                    self.start = Some(a);
                    None
                }
                Some(a) => {
                    // Kettenzeichnen: das Ende beginnt den nächsten Träger.
                    self.start = Some(p);
                    Some(Auftrag::Traeger {
                        ebene,
                        typ: self.typ_traeger.clone(),
                        a,
                        b: p,
                        unter_decke: self.unter_decke,
                    })
                }
            },
        }
    }
    /// Vorschau: Fußpunkte der nächsten Stützen.
    pub(crate) fn vorschau(&self, p: Pt) -> Vec<Pt> {
        match self.modus {
            Modus::Stuetze => vec![p],
            Modus::Raster => super::auftrag::raster(p, self.nx.min(50), self.ny.min(50), self.dx, self.dy, self.drehung),
            Modus::Traeger => vec![],
        }
    }
}

/// Fang für Stützen und Träger: Stützenmitten haben Vorrang vor dem
/// allgemeinen Fang der Zeichenfläche (Wandecken, Achsschnitte, Raster).
pub(crate) fn fang(t: &Tragwerk, ebene: usize, roh: Pt, allgemein: (Pt, &'static str), toleranz: f64) -> (Pt, &'static str) {
    if let Some(s) = t.stuetze_an(ebene, roh, toleranz) {
        return (s.fuss, "Stütze");
    }
    allgemein
}

/// Punkt im Polygon (gerade-ungerade Regel).
pub(crate) fn innen(k: &[Pt], p: Pt) -> bool {
    let mut drin = false;
    let n = k.len();
    for i in 0..n {
        let (a, b) = (k[i], k[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            drin = !drin;
        }
    }
    drin
}

fn abstand_strecke(a: Pt, b: Pt, p: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-18 { 0. } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0., 1.) };
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}

/// Bauteil unter dem Punkt. Stützen liegen über Trägern.
pub(crate) fn treffer(t: &Tragwerk, ebene: usize, p: Pt, toleranz: f64) -> Option<Teil> {
    let s = t
        .stuetzen
        .values()
        .filter(|s| s.ebene == ebene)
        .find(|s| innen(&s.kontur(), p) || s.fuss.dist(p) <= toleranz)
        .map(|s| Teil::Stuetze(s.id));
    s.or_else(|| {
        t.traeger
            .values()
            .filter(|r| r.ebene == ebene)
            .find(|r| innen(&r.kontur(), p) || abstand_strecke(r.a, r.b, p) <= toleranz)
            .map(|r| Teil::Traeger(r.id))
    })
}

/// Schraffurlinien in einem konvexen Polygon unter dem Winkel (Grad) im
/// Abstand `abstand`. Für die Darstellung des geschnittenen Querschnitts.
pub(crate) fn schraffur(k: &[Pt], winkel: f64, abstand: f64) -> Vec<(Pt, Pt)> {
    if k.len() < 3 || abstand <= 0. {
        return vec![];
    }
    let (s, c) = winkel.to_radians().sin_cos();
    // Richtung der Linien d, Normale n.
    let n = Pt::new(-s, c);
    let proj = |p: Pt| p.x * n.x + p.y * n.y;
    let (lo, hi) = k.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(proj(*p)), b.max(proj(*p))));
    let mut out = Vec::new();
    let mut h = (lo / abstand).floor() * abstand + abstand;
    while h < hi - 1e-12 {
        // Schnitt der Geraden proj(p) = h mit den Kanten.
        let mut hits = Vec::new();
        for i in 0..k.len() {
            let (a, b) = (k[i], k[(i + 1) % k.len()]);
            let (pa, pb) = (proj(a) - h, proj(b) - h);
            if (pa > 0.) != (pb > 0.) {
                let t = pa / (pa - pb);
                hits.push(Pt::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)));
            }
        }
        if hits.len() >= 2 {
            out.push((hits[0], hits[1]));
        }
        h += abstand;
    }
    out
}
