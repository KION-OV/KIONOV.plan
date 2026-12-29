//! PLN-16 · Bausteine der Werkblätter: geschnittene Flächen, Überschriften,
//! Textfelder und Tabellen. Legende, Aufbauten und geschriebene Maße gehen als
//! Blattangaben (PLN-18) an das Planbuch, siehe [`Blatt::abschluss`].
use crate::ausbau::geometrie::{schneiden, Flaeche};
use crate::ausfuehrung::hoehe::{self, Angabe, Stand};
use crate::ausfuehrung::kennung;
use crate::ausfuehrung::mass::{klartext, lesen, mm, Geschrieben, Kette};
use crate::ausfuehrung::schraffur::{self, Baustoff};
use crate::ausfuehrung::stift::{self, Stift, Strichart, ANGABE, RAUMNAME, TINTE};
use crate::ausfuehrung::Stil;
use crate::gebaeude::Plate;
use crate::kern::Pt;
use crate::planbuch::blattangaben::{Aufbau, Blattangaben, Gruppe, Kette as Pruefkette, Legende, Mass, Messstelle, Schicht, Station, MUSTERFELD};
use crate::planbuch::blattarten::{Vorlage, Zeichnung};
use crate::planblatt::{width, Drawing};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeSet;

/// Zeilenhöhe in Textfeldern und Tabellen.
pub(super) const ZEILE: f32 = 4.2;

pub(super) struct Blatt {
    pub d: Drawing,
    pub stil: Stil,
    pub offen: Vec<String>,
    /// Alle geschriebenen Maßketten.
    pub ketten: Vec<Geschrieben>,
    stoffe: BTreeSet<Baustoff>,
    kuerzel: BTreeSet<Angabe>,
    /// Was das Planbuch für Legende, Aufbauten und Prüfung braucht.
    pub angaben: Blattangaben,
}
impl Blatt {
    pub fn neu(v: &Vorlage<'_>) -> Self {
        Self {
            d: Drawing::default(),
            stil: Stil::aus(v),
            offen: Vec::new(),
            ketten: Vec::new(),
            stoffe: BTreeSet::new(),
            kuerzel: BTreeSet::new(),
            angaben: Blattangaben::default(),
        }
    }
    pub fn stift(&self, s: Stift) -> f32 {
        s.mm(self.stil.massstab)
    }
    pub fn mm(&self, meter: f64) -> f32 {
        self.stil.mm(meter)
    }
    /// Maß in Worten, etwa `1,385 m`.
    pub fn mass(&self, meter: f64) -> String {
        klartext(mm(meter), &self.stil)
    }
    /// Breite mal Höhe.
    pub fn masse(&self, m: [f64; 2]) -> String {
        format!("{} × {}", self.mass(m[0]), self.mass(m[1]))
    }
    pub fn fehlt(&mut self, satz: impl Into<String>) {
        let satz = satz.into();
        if !self.offen.contains(&satz) {
            self.offen.push(satz);
        }
    }
    /// Zeile der Legende, jede nur einmal.
    fn erklaeren(&mut self, l: Legende) {
        if !self.angaben.legende.iter().any(|x| x.schluessel == l.schluessel) {
            self.angaben.legende.push(l);
        }
    }
    /// Erklärt eine Linienart, die auf dem Blatt vorkommt.
    pub fn linienart(&mut self, art: Strichart, s: Stift, key: &str, text: &str) {
        let mut d = Drawing::default();
        let y = MUSTERFELD[1] * 0.5;
        stift::strecke(&mut d, pos2(0., y), pos2(MUSTERFELD[0], y), art, self.stift(s), TINTE);
        self.erklaeren(Legende::muster(Gruppe::Linie, key, text, d));
    }
    /// Erklärt ein Zeichen. `bild` zeichnet es um die übergebene Mitte.
    pub fn symbol(&mut self, key: &str, text: &str, bild: impl FnOnce(&mut Drawing, &Stil, Pos2)) {
        let mut d = Drawing::default();
        bild(&mut d, &self.stil, pos2(MUSTERFELD[0] * 0.5, MUSTERFELD[1] * 0.5));
        self.erklaeren(Legende::muster(Gruppe::Zeichen, key, text, d));
    }
    /// Kürzel, das keine Höhenangabe ist.
    pub fn abkuerzung(&mut self, kurz: &str, text: &str) {
        self.erklaeren(Legende::kuerzel(kurz, text));
    }
    /// Dreieck an Höhenangaben, leer für fertig und voll für roh.
    pub fn hoehenzeichen(&mut self, stand: Stand) {
        let (key, text) = match stand {
            Stand::Fertig => ("hoehe-fertig", "Höhe fertig"),
            Stand::Roh => ("hoehe-roh", "Höhe roh"),
        };
        self.symbol(key, text, |d, stil, m| hoehe::dreieck(d, stil, m + vec2(0., 1.3), stand, true));
    }
    /// Aufbau, dessen Kürzel auf dem Blatt steht.
    pub fn aufbau(&mut self, a: &kennung::Aufbau) {
        if self.angaben.aufbauten.iter().any(|x| x.kuerzel == a.kuerzel) {
            return;
        }
        let schichten = a.schichten.iter().map(|s| Schicht { name: s.name.clone(), dicke: (s.mm > 0.).then_some(s.mm / 1000.) });
        let schichten = schichten.collect();
        self.angaben.aufbauten.push(Aufbau { kuerzel: a.kuerzel.clone(), name: a.titel.clone(), schichten });
    }

    pub fn linie(&mut self, a: Pos2, b: Pos2, art: Strichart, s: Stift) {
        let breite = self.stift(s);
        stift::strecke(&mut self.d, a, b, art, breite, TINTE);
    }
    pub fn zug(&mut self, p: &[Pos2], art: Strichart, s: Stift) {
        let breite = self.stift(s);
        stift::zug(&mut self.d, p, art, breite, TINTE);
    }
    pub fn ring(&mut self, p: &[Pos2], art: Strichart, s: Stift) {
        let breite = self.stift(s);
        stift::umriss(&mut self.d, p, art, breite, TINTE);
    }
    /// Geschnittene Fläche mit Schraffur und Kante. Koordinaten in Metern,
    /// `ort` bringt sie auf das Papier.
    pub fn flaeche(&mut self, f: &Flaeche, stoff: Option<Baustoff>, laengs: Vec2, ort: &dyn Fn([f64; 2]) -> Pos2) {
        self.stoffe.extend(stoff);
        let kante = if stoff.is_some_and(Baustoff::tragend) { Stift::Tragend } else { Stift::Schnitt };
        for teil in f {
            let ringe: Vec<Vec<Pos2>> = teil.iter().map(|r| r.iter().map(|p| ort(*p)).collect()).collect();
            schraffur::fuellen(&mut self.d, &self.stil, &ringe, stoff, laengs);
            for r in &ringe {
                self.ring(r, Strichart::Voll, kante);
            }
        }
    }
    pub fn kette(&mut self, k: &Kette) {
        self.kette_mit(k, &[]);
    }
    /// Maßkette mit den Bauteilen, deren Kante an einer Station liegt.
    pub fn kette_mit(&mut self, k: &Kette, teile: &[(f64, u32)]) {
        let Some(g) = k.zeichnen(&mut self.d, &self.stil) else { return };
        let st = k.stationen();
        let r = (k.ort(&self.stil, st[st.len() - 1]) - k.ort(&self.stil, st[0])).normalized();
        // Auf dem Papier zeigt y nach unten, Höhen zählen nach oben.
        let richtung = if r.y < -0.999 { Pt::new(0., 1.) } else { Pt::new(f64::from(r.x), f64::from(r.y)) };
        let hier = |bei: f64| teile.iter().filter(|t| (t.0 - bei).abs() < 0.001).map(|t| t.1).collect();
        let masse = g.zahlen.iter().zip(st.windows(2)).map(|(z, w)| {
            let wert = lesen(z, self.stil.schreibweise)? as f64 / 1000.;
            Some(Mass { wert, ort: k.ort(&self.stil, (w[0] + w[1]) * 0.5) })
        });
        let kette = Pruefkette {
            name: klarname(&g.schluessel),
            richtung,
            masse: masse.collect(),
            stationen: st.iter().map(|&bei| Station { bei, teile: hier(bei) }).collect(),
            gesamt: None,
        };
        self.angaben.ketten.push(kette);
        self.ketten.push(g);
    }
    /// Kante oder Achse, die in einer Kette stehen muss.
    pub fn zu_messen(&mut self, was: impl Into<String>, richtung: Pt, bei: f64, teil: u32, ort: Pos2) {
        self.angaben.zu_messen.push(Messstelle { was: was.into(), richtung, bei, teil, ort, ziel: None });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn kote(&mut self, spitze: Pos2, z: f64, stand: Stand, a: Option<Angabe>, von_oben: bool, rechts: bool, key: &str) {
        self.kuerzel.extend(a);
        self.hoehenzeichen(stand);
        hoehe::kote(&mut self.d, &self.stil, spitze, z, stand, a, von_oben, rechts, key);
    }
    /// Kürzel im Sprachraum des Projekts. Es kommt damit in die Legende.
    pub fn kuerzel(&mut self, a: Angabe) -> &'static str {
        self.kuerzel.insert(a);
        a.kuerzel(self.stil.sprachraum)
    }

    /// Text mit linkem Rand an `ort`, bleibt bei der Textanordnung stehen.
    pub fn text(&mut self, ort: Pos2, t: impl Into<String>, groesse: f32, fett: bool) {
        let von = self.d.marks.len();
        self.d.text(ort.x, ort.y, t, groesse, TINTE, fett, -1);
        self.d.feststellen(von);
    }
    /// Beschriftung mit ihrer Mitte an `ort`. Sie darf ausweichen.
    pub fn marke(&mut self, ort: Pos2, t: impl Into<String>, key: &str) {
        let von = self.d.marks.len();
        stift::schrift(&mut self.d, ort, t, ANGABE, false, 0.);
        crate::ausfuehrung::mass::benannt(&mut self.d, von, key, ort);
    }
    /// Kurzer Text mit seiner Mitte an `ort`, der stehen bleibt.
    pub fn fest(&mut self, ort: Pos2, t: impl Into<String>) {
        let von = self.d.marks.len();
        stift::schrift(&mut self.d, ort, t, ANGABE, false, 0.);
        self.d.feststellen(von);
    }
    pub fn ueberschrift(&mut self, ort: Pos2, t: &str, unter: &str) {
        self.text(ort, t, RAUMNAME, true);
        if !unter.is_empty() {
            self.text(ort + vec2(0., 4.4), unter, ANGABE, false);
        }
    }
    /// Zeilen aus Bezeichnung und Wert. Lange Werte brechen um. Liefert die
    /// belegte Fläche.
    pub fn felder(&mut self, ort: Pos2, titel: &str, zeilen: &[(String, String)], breite: f32) -> Rect {
        self.text(ort, titel, RAUMNAME, true);
        let links = zeilen.iter().map(|z| width(&z.0, ANGABE, true)).fold(0., f32::max) + 3.;
        let mut y = ort.y + 5.6;
        for (name, wert) in zeilen {
            self.text(pos2(ort.x, y), name.as_str(), ANGABE, true);
            for t in umbrechen(wert, breite - links) {
                self.text(pos2(ort.x + links, y), t, ANGABE, false);
                y += ZEILE;
            }
        }
        Rect::from_min_max(ort - vec2(0., 2.), pos2(ort.x + breite, y))
    }
    /// Tabelle mit Kopfzeile. Die Spalten richten sich nach dem Inhalt, breiter
    /// als `spalte` wird keine.
    pub fn tabelle(&mut self, ort: Pos2, titel: &str, kopf: &[&str], zeilen: &[Vec<String>], spalte: f32) -> Rect {
        self.text(ort, titel, RAUMNAME, true);
        let von = self.d.marks.len();
        let breiten: Vec<f32> = kopf
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let inhalt = zeilen.iter().filter_map(|z| z.get(i)).map(|t| width(t, ANGABE, false)).fold(0., f32::max);
                inhalt.min(spalte).max(width(k, ANGABE, true)) + 3.
            })
            .collect();
        let ganz: f32 = breiten.iter().sum();
        let fein = self.stift(Stift::Mass);
        let oben = ort.y + 3.4;
        let mut y = oben;
        let strich = |d: &mut Drawing, y: f32| d.line(pos2(ort.x, y), pos2(ort.x + ganz, y), fein, TINTE);
        strich(&mut self.d, y);
        let kopfzeile: Vec<Vec<String>> = kopf.iter().map(|k| vec![(*k).to_owned()]).collect();
        let inhalt = zeilen
            .iter()
            .map(|z| z.iter().zip(&breiten).map(|(t, b)| umbrechen(t, b - 3.)).collect::<Vec<_>>());
        for (i, zeile) in std::iter::once(kopfzeile).chain(inhalt).enumerate() {
            let hoch = zeile.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32 * ZEILE + 0.6;
            let mut x = ort.x;
            for (texte, b) in zeile.iter().zip(&breiten) {
                for (k, t) in texte.iter().enumerate() {
                    let ty = y + 0.3 + ZEILE * (k as f32 + 0.5);
                    self.d.text(x + 1.5, ty, t.as_str(), ANGABE, TINTE, i == 0, -1);
                }
                x += b;
            }
            y += hoch;
            strich(&mut self.d, y);
        }
        let mut x = ort.x;
        for b in std::iter::once(&0.).chain(&breiten) {
            x += b;
            self.d.line(pos2(x, oben), pos2(x, y), fein, TINTE);
        }
        self.d.feststellen(von);
        Rect::from_min_max(ort - vec2(0., 2.), pos2(ort.x + ganz, y))
    }

    /// Letzter Schritt jedes Werkblatts. Legende und Aufbauten setzt das
    /// Planbuch in die rechte Spalte.
    pub fn abschluss(mut self) -> Zeichnung {
        let mut legende: Vec<Legende> = self.stoffe.iter().map(|s| stoffmuster(&self.stil, *s)).collect();
        legende.append(&mut self.angaben.legende);
        let raum = self.stil.sprachraum;
        legende.extend(self.kuerzel.iter().map(|a| Legende::kuerzel(a.kuerzel(raum), a.erklaerung(raum))));
        legende.sort_by_key(|l| l.gruppe);
        self.angaben.legende = legende;
        gesamtmasse(&mut self.angaben.ketten);
        Zeichnung { bild: self.d, offen: self.offen, angaben: self.angaben, ..Default::default() }
    }
}

/// Feld der Legende für einen Baustoff.
fn stoffmuster(stil: &Stil, stoff: Baustoff) -> Legende {
    let [b, h] = MUSTERFELD;
    let ring = vec![pos2(0., 0.), pos2(b, 0.), pos2(b, h), pos2(0., h)];
    let mut d = Drawing::default();
    schraffur::fuellen(&mut d, stil, std::slice::from_ref(&ring), Some(stoff), vec2(1., 0.));
    let kante = if stoff.tragend() { Stift::Tragend } else { Stift::Schnitt };
    stift::umriss(&mut d, &ring, Strichart::Voll, kante.mm(stil.massstab), TINTE);
    Legende::muster(Gruppe::Schraffur, format!("{stoff:?}").to_lowercase(), stoff.titel(), d)
}
/// Trägt bei jeder Teilkette das Gesamtmaß ein, das als eigene Kette über
/// derselben Strecke steht.
fn gesamtmasse(ketten: &mut [Pruefkette]) {
    let bild = |k: &Pruefkette| k.name.rsplit_once(',').map_or(k.name.clone(), |n| n.0.to_owned());
    let enden = |k: &Pruefkette| Some([k.stationen.first()?.bei, k.stationen.last()?.bei]);
    let ganze: Vec<_> = ketten
        .iter()
        .filter(|k| k.masse.len() == 1)
        .filter_map(|k| Some((bild(k), k.richtung, enden(k)?, k.masse[0].clone()?)))
        .collect();
    for k in ketten.iter_mut().filter(|k| k.masse.len() > 1) {
        let (name, Some(e)) = (bild(k), enden(k)) else { continue };
        let passt = |g: &&(String, Pt, [f64; 2], Mass)| {
            g.0 == name && g.1.dist(k.richtung) < 1e-6 && (g.2[0] - e[0]).abs() < 0.0005 && (g.2[1] - e[1]).abs() < 0.0005
        };
        k.gesamt = ganze.iter().find(passt).map(|g| g.3.clone());
    }
}
/// Name einer Kette in Meldungen, aus ihrem Schlüssel: `wand:a:achsen` wird zu
/// „Wand a, Achsen“.
fn klarname(schluessel: &str) -> String {
    let wort = |t: &str| {
        let t = match t {
            "hoehe" | "hoehen" => "Höhen",
            "laenge" => "Länge",
            "grund" => "Grundriss",
            "bad" => "Grundriss Wand",
            "bruestung" => "Brüstung",
            "anschluesse" => "Anschlüsse",
            "gelaender" => "Geländer",
            "laeufe" => "Läufe",
            "laufhoehen" => "Laufhöhen",
            "geschosshoehe" => "Geschosshöhe",
            "0" => "1",
            "1" => "2",
            "2" => "3",
            "3" => "4",
            _ => t,
        };
        let mut c = t.chars();
        c.next().map_or_else(String::new, |a| if t.len() > 2 { a.to_uppercase().chain(c).collect() } else { t.to_owned() })
    };
    let mut teile: Vec<String> = schluessel.split(':').map(wort).collect();
    let letzter = teile.pop().unwrap_or_default();
    if teile.is_empty() { letzter } else { format!("{}, {letzter}", teile.join(" ")) }
}

/// Bricht einen Text an Leerzeichen um. Ein einzelnes langes Wort bleibt ganz.
pub(super) fn umbrechen(t: &str, breite: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for wort in t.split(' ') {
        let zeile = out.last_mut().expect("mindestens eine Zeile");
        let neu = if zeile.is_empty() { wort.to_owned() } else { format!("{zeile} {wort}") };
        if zeile.is_empty() || width(&neu, ANGABE, false) <= breite {
            *zeile = neu;
        } else {
            out.push(wort.to_owned());
        }
    }
    out
}

/// Schichten des Fußbodens nach Geschossplatte ab `oben` abwärts, dazu der
/// Baustoff der Rohdecke darunter.
pub(super) fn boden(p: &Plate, oben: f64) -> (Vec<([f64; 2], Baustoff)>, Baustoff) {
    let mut z = oben;
    let mut out = Vec::new();
    for (dicke, stoff) in
        [(p.top, Baustoff::Belag), (p.screed, Baustoff::Estrich), (p.finish - p.top - p.screed, Baustoff::DaemmungWeich)]
    {
        if dicke > 1e-6 {
            out.push(([z - dicke, z], stoff));
            z -= dicke;
        }
    }
    (out, if p.holz.is_some() { Baustoff::HolzQuer } else { Baustoff::Stahlbeton })
}

/// Rechteck als Fläche, Ecken in beliebiger Reihenfolge.
pub(super) fn feld(a: [f64; 2], b: [f64; 2]) -> Flaeche {
    let (x, y) = ([a[0].min(b[0]), a[0].max(b[0])], [a[1].min(b[1]), a[1].max(b[1])]);
    if x[1] - x[0] < 1e-6 || y[1] - y[0] < 1e-6 {
        return Vec::new();
    }
    vec![vec![vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]]]
}
pub(super) fn ausschnitt(f: &Flaeche, a: [f64; 2], b: [f64; 2]) -> Flaeche {
    if f.is_empty() {
        return Vec::new();
    }
    schneiden(f, &feld(a, b))
}
