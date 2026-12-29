//! KOS-04 · Preis aus der Ausgabe des Vorjahres. Nennt das Land für eine
//! Position noch keinen Preis, lässt das Rundschreiben Nr. 2 der AOV vom
//! 9. Juli 2026 vorläufig den Preis der Vorausgabe mit einem Zuschlag zu.
//! Voraussetzung ist, dass auch die Vorausgabe geladen ist.
use super::{bestand, Katalog, Position};
use crate::mitrechnung::mengenliste::Einheit;

/// Land, Jahr der Ausgabe ohne Preis und Zuschlag im Hochbau in Prozent.
const ZUSCHLAG: [(&str, u16, f64); 1] = [("BOL", 2026, 1.75)];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ersatzpreis {
    /// EUR je gewünschter Einheit, Zuschlag enthalten.
    pub euro: f64,
    /// Etwa „2025/1 zuzüglich 1,75 %“.
    pub quelle: String,
    /// Der amtliche Text der Position lautete in der Vorausgabe anders.
    pub hinweis: Option<(&'static str, &'static str)>,
}

/// Ersatz für eine Position ohne Preis aus der geladenen Vorausgabe.
pub(crate) fn ersatz(k: &Katalog, p: &Position, ziel: Einheit, dicke: Option<f64>) -> Option<Ersatzpreis> {
    let a = &k.kopf.ausgabe;
    let prozent = ZUSCHLAG.iter().find(|z| z.0 == a.land && z.1 == a.jahr)?.2;
    let alt = bestand::alle().into_iter().rfind(|x| {
        let b = &x.kopf.ausgabe;
        b.land == a.land && b.jahr + 1 == a.jahr
    })?;
    aus(&alt, k, p, (ziel, dicke), prozent)
}

/// Dieselbe Position in `alt`, bei gleicher Einheit. Der Zuschlag wird wie der
/// Richtpreis auf Cent gerundet.
pub(super) fn aus(
    alt: &Katalog,
    k: &Katalog,
    p: &Position,
    (ziel, dicke): (Einheit, Option<f64>),
    prozent: f64,
) -> Option<Ersatzpreis> {
    let a = alt.aufloesen(&k.bezug(p));
    let (hinweis, q) = (a.hinweis(), a.position()?);
    let e = alt.preis(q, ziel, dicke).ok()?;
    let amtlich = (e.euro / e.faktor * (100. + prozent)).round() / 100.;
    Some(Ersatzpreis {
        euro: amtlich * e.faktor,
        quelle: format!("{} zuzüglich {} %", alt.kopf.ausgabe.text(), format!("{prozent:.2}").replace('.', ",")),
        hinweis,
    })
}
