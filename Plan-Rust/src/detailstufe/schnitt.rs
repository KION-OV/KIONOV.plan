//! Schnitt durch das ganze Fenster für 1:100, 1:50 und 1:20.
use super::{
    stift::{grenzen, masslinie, DICK, E, FEIN, INK, MITTEL, P},
    Inhalt, Stufe,
};
use crate::{
    anschlusskante::{zahl, Fensteranschluss, Kante, Kantenart, Schnitt},
    detail::Spec,
    detailauftrag::Anschluss,
    oeffnung::Seite,
    papier::Bild,
};

/// Gezeigte Wand neben der Öffnung in mm.
pub(super) const STREIFEN: f64 = 300.;
/// Ansichtsbreiten von Blendrahmen und Flügel der Detailstudie in `blatt.rs`.
const RAHMEN: f64 = 42.;
const FALZ: f64 = 47.;
const FLUEGEL: f64 = 88.;

const WAND: u32 = 0xa9b6bd;
const PUTZ: u32 = 0xeeeae4;
const PROFIL: u32 = 0xe0e8ec;
const GLAS: u32 = 0xb8e0e9;
const FUGE: u32 = 0xf7edd6;
const KASTEN: u32 = 0xcfd9de;

/// Ein Rand der Öffnung mit seiner Abbildung `[tiefe, quer]` auf die Zeichnung.
pub(super) struct Rand<'a> {
    pub t: &'a Schnitt,
    pub seite: Option<Seite>,
    /// Vorzeichen von `quer` in die Öffnung hinein.
    pub dir: f64,
    pub bild: &'a dyn Fn([f64; 2]) -> P,
}
impl Rand<'_> {
    fn kante(&self, art: Kantenart) -> Result<&Kante, String> {
        self.t.kante(art, self.seite).ok_or_else(|| format!("{} fehlt im Anschluss.", art.titel()))
    }
    fn poly(&self, b: &mut Bild, punkte: &[[f64; 2]], fuellung: u32, w: f32) {
        let v: Vec<P> = punkte.iter().map(|p| (self.bild)(*p)).collect();
        b.poly(&v, fuellung, INK, w);
    }
    /// Rohbaukante in einer Wandtiefe, auch bei schräger Laibung.
    fn rohbau(&self, tiefe: f64) -> Result<f64, String> {
        let k = self.kante(Kantenart::Rohbau)?;
        let weite = k.bis[0] - k.von[0];
        let u = if weite > 0. { ((tiefe - k.von[0]) / weite).clamp(0., 1.) } else { 1. };
        Ok(k.von[1] + u * (k.bis[1] - k.von[1]))
    }
    /// Rahmentiefe von und bis sowie Stockkante.
    fn stock(&self) -> Result<[f64; 3], String> {
        let k = self.kante(Kantenart::Stock)?;
        Ok([k.von[0], k.bis[0], k.von[1]])
    }

    fn wand(&self, b: &mut Bild, d: &Fensteranschluss, s: &Spec, stufe: Stufe, streifen: f64) -> Result<(), String> {
        let ende = self.rohbau(d.wanddicke)? - self.dir * streifen;
        let mut flaeche = |von: f64, bis: f64, farbe: u32, w: f32| -> Result<(), String> {
            let ring = [[von, self.rohbau(von)?], [bis, self.rohbau(bis)?], [bis, ende], [von, ende]];
            self.poly(b, &ring, farbe, w);
            Ok(())
        };
        if !stufe.zeigt(Inhalt::Schichten) {
            return flaeche(0., d.wanddicke, WAND, DICK);
        }
        for l in &d.schichten {
            let (farbe, w) = match l.schluessel {
                "EXTERIOR_RENDER" | "INTERIOR_PLASTER" => (PUTZ, FEIN),
                "MINERAL_WOOL" => (0xfaf0d5, FEIN),
                "WOOD_FIBRE" => (0xf6e6c9, FEIN),
                _ => (s.material().color(), MITTEL),
            };
            flaeche(l.von, l.bis, farbe, w)?;
        }
        if let Some(k) = self.t.kante(Kantenart::SturzOben, None) {
            if (k.von[1] - self.rohbau(k.von[0])?).abs() < streifen {
                b.line((self.bild)(k.von), (self.bild)(k.bis), MITTEL, INK);
            }
        }
        Ok(())
    }

    /// Fuge zwischen Rohbau und Stock oder Kasten.
    pub(super) fn fuge(&self, b: &mut Bild) -> Result<(), String> {
        let (aussen, innen) = (self.kante(Kantenart::FugeAussen)?, self.kante(Kantenart::FugeInnen)?);
        if (aussen.bis[1] - aussen.von[1]).abs() > 0. {
            self.poly(b, &[aussen.von, aussen.bis, innen.bis, innen.von], FUGE, FEIN);
        }
        Ok(())
    }
    /// Aufsatzkasten zwischen Fuge und Stock. Seine Tiefe ist nicht erfasst,
    /// gezeichnet wird er in Rahmentiefe.
    pub(super) fn kasten(&self, b: &mut Bild) -> Result<(), String> {
        let (aussen, innen) = (self.kante(Kantenart::FugeAussen)?, self.kante(Kantenart::FugeInnen)?);
        let [r, f, q] = self.stock()?;
        if (aussen.bis[1] - q).abs() > 0.05 {
            self.poly(b, &[aussen.bis, innen.bis, [f, q], [r, q]], KASTEN, FEIN);
        }
        Ok(())
    }
    fn laibung(&self, b: &mut Bild) -> Result<(), String> {
        for art in [Kantenart::LaibungAussen, Kantenart::LaibungInnen] {
            // An der Sohlbank liegen dort die Fensterbänke.
            let Some(k) = self.t.kante(art, self.seite) else { continue };
            let ring = [k.von, k.bis, [k.bis[0], self.rohbau(k.bis[0])?], [k.von[0], self.rohbau(k.von[0])?]];
            self.poly(b, &ring, PUTZ, FEIN);
        }
        Ok(())
    }
    fn baenke(&self, b: &mut Bild) {
        for art in [Kantenart::BankAussen, Kantenart::BankInnen] {
            if let Some(k) = self.t.kante(art, None) {
                b.line((self.bild)(k.von), (self.bild)(k.bis), DICK * 1.4, INK);
            }
        }
    }
    /// Rahmen in vereinfachter Form. `platz` ist die Hälfte des Stocks.
    fn rahmen(&self, b: &mut Bild, s: &Spec, stufe: Stufe, platz: f64) -> Result<(), String> {
        let [r, f, q] = self.stock()?;
        let u = (platz / FLUEGEL).min(1.) * self.dir;
        let mut rechteck = |x: f64, y: f64, von: f64, bis: f64| {
            let (von, bis) = (q + von * u, q + bis * u);
            self.poly(b, &[[x, von], [y, von], [y, bis], [x, bis]], PROFIL, MITTEL);
        };
        if stufe.zeigt(Inhalt::Schichten) {
            let (von, bis, _, _) = crate::blatt::wings(s);
            rechteck(r, f, 0., RAHMEN);
            rechteck(von as f64, bis as f64, FALZ, FLUEGEL);
        } else {
            rechteck(r, f, 0., FLUEGEL);
        }
        Ok(())
    }
    /// Alles außer Wand und Glas.
    pub(super) fn einbau(&self, b: &mut Bild, s: &Spec, stufe: Stufe, platz: f64) -> Result<(), String> {
        if stufe.zeigt(Inhalt::Laibung) {
            self.fuge(b)?;
            self.laibung(b)?;
        }
        if stufe.zeigt(Inhalt::Kasten) {
            self.kasten(b)?;
        }
        self.rahmen(b, s, stufe, platz)?;
        if stufe.zeigt(Inhalt::Fensterbank) {
            self.baenke(b);
        }
        Ok(())
    }
    /// Beginn der Verglasung in `quer`.
    fn glas(&self) -> Result<f64, String> {
        Ok(self.stock()?[2] + self.dir * FLUEGEL)
    }
}

/// Verglasung zwischen zwei Stellen in `quer`.
pub(super) fn glas(b: &mut Bild, s: &Spec, bild: &dyn Fn([f64; 2]) -> P, von: f64, bis: f64) {
    if bis > von {
        let (_, _, ga, gb) = crate::blatt::wings(s);
        let (ga, gb) = (ga as f64, gb as f64);
        let v = [[ga, von], [gb, von], [gb, bis], [ga, bis]].map(bild);
        b.poly(&v, GLAS, INK, FEIN);
    }
}

pub(super) fn zeichne(
    b: &mut Bild,
    d: &Fensteranschluss,
    s: &Spec,
    liegend: bool,
    stufe: Stufe,
    k: f32,
) -> Result<(), String> {
    let lies = |a| d.schnitt(a).ok_or("Der Anschluss hat keine Fachdaten.");
    if liegend {
        // Außen oben: Von innen gesehen links liegt dann auch hier links.
        let breite = d.rohbau[0];
        let links = |[t, q]: [f64; 2]| [q as f32 * k, t as f32 * k];
        let rechts = |[t, q]: [f64; 2]| [(breite - q) as f32 * k, t as f32 * k];
        let t = lies(Anschluss::Laibung)?;
        let raender = [
            Rand { t, seite: Some(Seite::Links), dir: 1., bild: &links },
            Rand { t, seite: Some(Seite::Rechts), dir: 1., bild: &rechts },
        ];
        for r in &raender {
            r.wand(b, d, s, stufe, STREIFEN)?;
        }
        glas(b, s, &links, raender[0].glas()?, breite - raender[1].glas()?);
        for r in &raender {
            r.einbau(b, s, stufe, d.stock[0] * 0.5)?;
        }
        let y = grenzen(b)[3];
        let mut mass = |name: &str, y: f32, rand: f64, wert: f64| {
            masslinie(b, name, [rand as f32 * k, y], [(breite - rand) as f32 * k, y], &zahl(wert));
        };
        mass("rohbau", y + 12. * E, 0., breite);
        if stufe.zeigt(Inhalt::Stockmass) {
            mass("stock", y + 6. * E, raender[0].stock()?[2], d.stock[0]);
        }
        return Ok(());
    }
    let hoehe = |[t, q]: [f64; 2]| [t as f32 * k, -q as f32 * k];
    let unten = Rand { t: lies(Anschluss::Fensterbank)?, seite: None, dir: 1., bild: &hoehe };
    let oben = Rand { t: lies(Anschluss::Sturz)?, seite: None, dir: -1., bild: &hoehe };
    let [bruestung, sturz] = super::rohbauhoehen(d)?;
    if bruestung > 0. {
        unten.wand(b, d, s, stufe, STREIFEN.min(bruestung))?;
    } else {
        // Bodentief: Unter der Öffnung liegt keine Brüstung.
        b.line(hoehe([0., bruestung]), hoehe([d.wanddicke, bruestung]), DICK, INK);
    }
    oben.wand(b, d, s, stufe, STREIFEN)?;
    glas(b, s, &hoehe, unten.glas()?, oben.glas()?);
    for r in [&unten, &oben] {
        r.einbau(b, s, stufe, d.stock[1] * 0.5)?;
    }
    let x = grenzen(b)[2];
    let mut mass = |name: &str, x: f32, von: f64, bis: f64, wert: f64| {
        masslinie(b, name, [x, -bis as f32 * k], [x, -von as f32 * k], &zahl(wert));
    };
    mass("rohbau", x + 5. * E, bruestung, sturz, d.rohbau[1]);
    if stufe.zeigt(Inhalt::Stockmass) {
        mass("stock", x + 18. * E, unten.stock()?[2], oben.stock()?[2], d.stock[1]);
    }
    Ok(())
}
