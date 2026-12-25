//! Einwirkung aus einer strukturierten Vorgabe. Katalog, Faktoren und Prüfungen
//! bleiben die der Eingabemaske, hier entsteht kein eigener Kennwert.
use super::*;

/// Belegte Projektfaktoren. In AT für jede Einwirkung nötig, in DE ohne Wirkung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Faktor {
    pub klasse: String,
    pub abschnitt: String,
    pub hinweis: String,
    pub gamma: [Option<f64>; 2],
    pub psi: [Option<f64>; 3],
    pub xi: Option<f64>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rahmen<'a> {
    pub land: &'a str,
    pub region: &'a str,
    pub basis: &'a str,
    pub rc: u8,
    pub datum: &'a str,
    pub regel: &'a str,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Vorgabe<'a> {
    pub code: &'a str,
    pub klasse: &'a str,
    pub punkt: bool,
    pub wert: Option<f64>,
    pub hoehe: Option<f64>,
    pub flaeche: Option<f64>,
    /// Leichte Trennwand in kN/m für den pauschalen Zuschlag.
    pub wand: Option<f64>,
    pub einheit: &'a str,
    pub beleg: &'a str,
    pub faktor: Option<&'a Faktor>,
}
pub(crate) struct Ansatz {
    pub aktion: Aktion,
    /// Charakteristischer Wert samt Trennwandzuschlag.
    pub wert: f64,
}
fn feld(x: Option<f64>) -> String {
    x.map(|v| v.to_string()).unwrap_or_default()
}
/// Die Freigabe der Anwendungsgrenzen erteilt der Mensch mit der Bestätigung
/// des Lastansatzes. Vorher lässt `System::netz` keinen Lauf zu.
pub(crate) fn ansetzen(id: &str, r: &Rahmen, v: &Vorgabe, alt: &Aktion) -> R<Ansatz> {
    let mut w = Wahl {
        code: v.code.into(),
        klasse: v.klasse.into(),
        rc: r.rc,
        punkt: v.punkt,
        wert: feld(v.wert),
        hoehe: feld(v.hoehe),
        flaeche: feld(v.flaeche),
        wand: feld(v.wand),
        bezug: v.einheit.into(),
        beleg: v.beleg.into(),
        datum: r.datum.into(),
        regel: r.regel.into(),
        pruefung: true,
        ..Default::default()
    };
    if r.land != "DE" {
        let f = v
            .faktor
            .ok_or_else(|| format!("{} · γ und ψ mit Abschnitt der ÖNORM ergänzen", v.code))?;
        if w.klasse.is_empty() {
            w.klasse = f.klasse.clone();
        }
        w.abschnitt = f.abschnitt.clone();
        w.hinweis = f.hinweis.clone();
        w.gamma = f.gamma.map(feld);
        w.psi = f.psi.map(feld);
        w.xi = feld(f.xi);
        w.alpha = "1".into();
    }
    let x = w.vorbereiten(id, r.land, r.region, r.basis, alt)?;
    let mut aktion = x.aktion;
    aktion.nutzlast = katalog::nutzlast(v.code);
    Ok(Ansatz { aktion, wert: x.k })
}
