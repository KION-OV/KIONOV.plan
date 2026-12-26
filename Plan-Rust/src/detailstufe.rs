//! DET-05 · Fensteranschluss in sechs Maßstäben aus einer Quelle.
//!
//! [`zeichne`] liest Kanten, Höhen und Einbaumaße ausschließlich aus
//! [`Fensteranschluss`] (DET-02). Der Maßstab bestimmt nur, was gezeigt wird:
//! Jeder [`Inhalt`] erscheint ab einem Maßstab und bleibt in allen feineren.
//! Kein Maß hängt am Maßstab, deshalb können zwei Blätter nicht abweichen.
//!
//! 1:100 bis 1:20 zeigen den Schnitt durch das ganze Fenster, 1:10 bis 1:1 den
//! einzelnen Anschluss. Schrift und Strichstärken sind auf dem Papier überall
//! gleich groß.
use crate::{
    anschlusskante::{eigene, fensteranschluss, zahl, Befundart, Fensteranschluss, Hoehenart, Kantenart, Wert},
    detail::{Cut, Spec},
    detailauftrag::Anschluss,
    oeffnung::Seite,
    papier::{Bild, Mark},
};

mod anordnung; // DET-03, DET-04
#[cfg(test)]
mod anordnungstest; // DET-03, DET-04
mod knoten;
mod schnitt;
mod stift;
#[cfg(test)]
mod tests;
mod zusatz; // DET-03

pub(crate) use zusatz::{Fund, Linie, Zusatz};

/// Maßstabszahlen der sechs Detailstufen, feinste zuerst.
pub(crate) const MASSSTAEBE: [u32; 6] = [1, 5, 10, 20, 50, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stufe(u32);
impl Stufe {
    pub(crate) fn neu(massstab: u32) -> Option<Self> {
        MASSSTAEBE.contains(&massstab).then_some(Self(massstab))
    }
    pub(crate) fn zeigt(self, i: Inhalt) -> bool {
        self.0 <= i.ab()
    }
    /// Einzelner Anschluss statt Schnitt durch das ganze Fenster.
    fn knoten(self) -> bool {
        self.0 <= 10
    }
}

/// Was eine Zeichnung zeigen kann.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inhalt {
    /// Rohbauöffnung mit Brüstung und Sturz. Auf jedem Blatt gleich.
    Rohbau,
    Stockmass,
    Fensterbank,
    Kasten,
    Schichten,
    Laibung,
    Einbaumass,
    Baender,
    Kammern,
}
impl Inhalt {
    /// Gröbster Maßstab, der diesen Inhalt zeigt.
    fn ab(self) -> u32 {
        match self {
            Self::Rohbau => 100,
            Self::Stockmass | Self::Fensterbank | Self::Kasten => 50,
            Self::Schichten | Self::Laibung => 20,
            Self::Einbaumass => 10,
            Self::Baender => 5,
            Self::Kammern => 1,
        }
    }
}

/// Eine Zeile der Maßtafel unter der Zeichnung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mass {
    pub inhalt: Inhalt,
    pub name: String,
    pub wert: String,
}

/// Höhe über Fertigfußboden in Metern.
fn hoehe(mm: f64) -> String {
    if mm.abs() < 0.5 {
        "±0,000 m".into()
    } else {
        format!("{:+.3} m", mm / 1000.).replace('.', ",")
    }
}

/// Rohe Brüstung und Unterkante Sturz über Fertigfußboden.
fn rohbauhoehen(d: &Fensteranschluss) -> Result<[f64; 2], String> {
    let lies = |a: Anschluss, art: Hoehenart| d.schnitt(a).and_then(|t| t.hoehe(art));
    lies(Anschluss::Fensterbank, Hoehenart::BruestungRoh)
        .zip(lies(Anschluss::Sturz, Hoehenart::SturzRoh))
        .map(|(unten, oben)| [unten, oben])
        .ok_or_else(|| "Die Rohbauhöhen des Fensters fehlen.".into())
}

/// Maßtafel eines Anschlusses. Die Zeilen sind für jeden Maßstab dieselben,
/// die Stufe lässt nur aus, was sie nicht zeigt.
pub(crate) fn masse(d: &Fensteranschluss, a: Anschluss, stufe: Stufe) -> Result<Vec<Mass>, String> {
    let mut out = Vec::new();
    let mut zeile = |inhalt: Inhalt, name: &str, annahme: bool, wert: String| {
        if stufe.zeigt(inhalt) {
            let name = if annahme { format!("{name} (Annahme)") } else { name.to_owned() };
            out.push(Mass { inhalt, name, wert });
        }
    };
    let flaeche = |[b, h]: [f64; 2]| format!("{} × {} mm", zahl(b), zahl(h));
    let [unten, oben] = rohbauhoehen(d)?;
    zeile(Inhalt::Rohbau, "Rohbauöffnung", false, flaeche(d.rohbau));
    zeile(Inhalt::Rohbau, Hoehenart::BruestungRoh.titel(), false, hoehe(unten));
    zeile(Inhalt::Rohbau, Hoehenart::SturzRoh.titel(), false, hoehe(oben));
    zeile(Inhalt::Stockmass, "Stockmaß", false, flaeche(d.stock));
    let t = d.schnitt(a).ok_or("Der Anschluss hat keine Fachdaten.")?;
    for h in &t.hoehen {
        let inhalt = match h.art {
            Hoehenart::BruestungRoh | Hoehenart::SturzRoh => continue,
            Hoehenart::StockUnten | Hoehenart::StockOben => Inhalt::Stockmass,
            Hoehenart::KastenUnten | Hoehenart::KastenOben => Inhalt::Kasten,
            _ => Inhalt::Laibung,
        };
        zeile(inhalt, h.art.titel(), h.annahme, hoehe(h.mm));
    }
    // Links und rechts unterscheiden sich nur außen bei schräger Laibung.
    for k in t.kanten.iter().filter(|k| k.seite == Some(Seite::Links)) {
        if matches!(k.art, Kantenart::LaibungAussen | Kantenart::LaibungInnen) {
            zeile(Inhalt::Laibung, k.art.titel(), k.annahme, format!("{} mm ab Rohbau", zahl(k.bis[1])));
        }
    }
    let e = &d.einbau;
    let einbau = [("Einbautiefe", e.einbautiefe), ("Rahmentiefe", e.rahmentiefe)];
    for (name, w) in eigene(a, e).into_iter().chain(einbau) {
        let Wert { mm, herkunft } = w;
        zeile(Inhalt::Einbaumass, name, false, format!("{} mm · {}", zahl(mm), herkunft.titel()));
    }
    Ok(out)
}

/// Offene Befunde des Anschlusses, damit kein Blatt fertiger wirkt als es ist.
fn hinweis(d: &Fensteranschluss, a: Anschluss) -> Option<String> {
    let t = d.schnitt(a)?;
    let anzahl = |art: Befundart| t.befunde.iter().filter(|b| b.art == art).count();
    let (konflikte, offen) = (anzahl(Befundart::Konflikt), anzahl(Befundart::Ungeklaert));
    let teile: Vec<String> = [(konflikte, "Konflikte"), (offen, "offene Angaben")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, name)| format!("{name}: {n}"))
        .collect();
    (!teile.is_empty()).then(|| format!("Vor Ausführung klären · {}", teile.join(" · ")))
}

/// Zeichnung eines Fensteranschlusses im gewählten Maßstab. `s` liefert nur
/// Material und Glas, alle Maße stammen aus `d`.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn zeichne(d: &Fensteranschluss, s: &Spec, cut: Cut, stufe: Stufe) -> Result<Bild, String> {
    zeichne_mit(d, s, cut, stufe, None)
}

/// Wie [`zeichne`] mit dem Verlauf der Ebenen und den Fundstellen aus DET-03
/// und DET-04.
pub(crate) fn zeichne_mit(
    d: &Fensteranschluss,
    s: &Spec,
    cut: Cut,
    stufe: Stufe,
    zusatz: Option<&Zusatz>,
) -> Result<Bild, String> {
    let a = fensteranschluss(cut).ok_or("Detailstufen gibt es für Sohlbank, Laibung und Sturz.")?;
    let mut tafel = masse(d, a, stufe)?;
    let (s, _) = d.einbau.einsetzen(s, a);
    let k = stift::E / stufe.0 as f32;
    let mut b = Bild::default();
    b.units_per_mm = k;
    let mut marken = if stufe.knoten() {
        knoten::zeichne(&mut b, d, &s, cut, stufe, k)?
    } else {
        schnitt::zeichne(&mut b, d, &s, cut == Cut::Jamb, stufe, k)?;
        Vec::new()
    };
    let vorab = hinweis(d, a);
    let Some(z) = zusatz else {
        stift::seiten(&mut b, cut == Cut::Jamb);
        stift::beschriften(&mut b, marken);
        stift::tafel(&mut b, &tafel, vorab);
        return Ok(b);
    };

    // Ab hier steht jeder Text in der Sprache des Blatts, damit Umbruch und
    // Abstände zum fertigen Wortlaut passen.
    let s = z.sprache;
    // Der abgeleitete Verlauf ersetzt den Hinweis auf die schematischen Bänder.
    if z.ebenen {
        marken.retain(|m| m.zusatz != knoten::SCHEMATISCH);
    }
    for m in &mut b.marks {
        if let Mark::Text(_, t, ..) = m {
            *t = s.begriff(t);
        }
    }
    for m in &mut marken {
        m.name = s.begriff(&m.name);
        m.zusatz = s.begriff(&m.zusatz);
    }
    for m in &mut tafel {
        m.name = s.begriff(&m.name);
        m.wert = s.begriff(&m.wert);
    }
    let nummern = z.zeichne(&mut b, d, cut, stufe, k, &mut marken)?;
    anordnung::seiten(&mut b, cut == Cut::Jamb, s);
    anordnung::beschriften(&mut b, marken, &nummern);
    let mut hinweise: Vec<(String, u32)> = Vec::new();
    // Im Schnitt durch das ganze Fenster ist neben den Nummern kein Platz für
    // Textspalten. Ihre Bedeutung steht deshalb unter der Maßtafel.
    if stufe.zeigt(Inhalt::Schichten) && !stufe.knoten() {
        hinweise.extend(z.funde.iter().map(|f| (f.legende(), stift::INK)));
    }
    let schluss = z.schluss.split(" · ").filter(|t| !t.is_empty()).map(str::to_owned);
    hinweise.extend(vorab.map(|t| s.begriff(&t)).into_iter().chain(schluss).map(|t| (t, zusatz::FUND)));
    anordnung::tafel(&mut b, &tafel, &hinweise, s);
    b.fest = true;
    Ok(b)
}
