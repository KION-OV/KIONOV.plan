//! Eingabemaske aus einfachen Feldern. Zahlen bleiben Text, bis sie lesbar
//! sind. Leere wahlfreie Felder heißen „offen“, nicht null.
use crate::app::{bold, txt, SUB};
use crate::dacheinbau::{Beleg, Mindestabstand};
use crate::kern::Pt;
use eframe::egui::*;

type R<T> = Result<T, String>;

/// Zahl in deutscher Schreibweise mit fester Stellenzahl.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}").replace('.', ",");
    // Gerundete Nullen erscheinen ohne Vorzeichen.
    match t.strip_prefix('-') {
        Some(r) if !r.bytes().any(|c| (b'1'..=b'9').contains(&c)) => r.to_owned(),
        _ => t,
    }
}
/// Kürzeste Schreibweise, mindestens zwei Nachkommastellen.
pub(crate) fn komma(v: f64) -> String {
    let kurz = zahl(v, 6);
    let kurz = kurz.trim_end_matches('0');
    let stellen = kurz.split(',').nth(1).map_or(0, str::len).max(2);
    zahl(v, stellen)
}
/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
pub(crate) fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}

/// Wert innerhalb seiner Grenzen, in Metern.
pub(crate) fn mass(v: f64, min: f64, max: f64, name: &str) -> R<()> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{name} von {} bis {} m eingeben.", komma(min), komma(max)))
    }
}
/// Nicht leerer, einzeiliger Text.
pub(crate) fn satz(t: &str, max: usize, name: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{name} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{name} ist zu lang oder enthält Steuerzeichen."));
    }
    Ok(())
}
/// Wahlfreier Text.
pub(crate) fn wahlsatz(t: Option<&String>, max: usize, name: &str) -> R<()> {
    t.map_or(Ok(()), |t| satz(t, max, name))
}
pub(crate) fn beleg(b: &Beleg, name: &str) -> R<()> {
    satz(&b.quelle, 120, &format!("{name} · Quelle"))?;
    satz(&b.stand, 60, &format!("{name} · Stand der Quelle"))
}
/// Maß mit Quelle.
pub(crate) fn belegtes(m: Option<&Mindestabstand>, min: f64, max: f64, name: &str) -> R<()> {
    let Some(m) = m else { return Ok(()) };
    mass(m.meter, min, max, name)?;
    beleg(&m.beleg, name)
}

#[derive(Clone, Debug, PartialEq)]
enum Art {
    Text,
    Zahl,
    Wahl(Vec<(String, String)>),
    Schalter,
    Abschnitt,
}
#[derive(Clone, Debug, PartialEq)]
struct Feld {
    key: String,
    name: String,
    art: Art,
    wert: String,
    /// Nur sichtbar, wenn dieses Feld einen der Werte hat.
    wenn: Option<(String, Vec<String>)>,
}

/// Formular für genau eine Änderung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Maske {
    /// Wofür die Maske steht, zum Beispiel „lichtschacht“.
    pub art: &'static str,
    /// Kennung eines vorhandenen Bauteils.
    pub bauteil: Option<String>,
    pub titel: String,
    pub hinweis: String,
    felder: Vec<Feld>,
}
impl Maske {
    pub fn neu(art: &'static str, titel: impl Into<String>, hinweis: impl Into<String>) -> Self {
        Self { art, bauteil: None, titel: titel.into(), hinweis: hinweis.into(), felder: Vec::new() }
    }
    pub fn fuer(mut self, bauteil: impl Into<String>) -> Self {
        self.bauteil = Some(bauteil.into());
        self
    }
    fn mit(mut self, key: &str, name: &str, art: Art, wert: String) -> Self {
        self.felder.push(Feld { key: key.into(), name: name.into(), art, wert, wenn: None });
        self
    }
    pub fn abschnitt(self, name: &str) -> Self {
        self.mit("", name, Art::Abschnitt, String::new())
    }
    pub fn text(self, key: &str, name: &str, wert: &str) -> Self {
        self.mit(key, name, Art::Text, wert.into())
    }
    pub fn wahltext(self, key: &str, name: &str, wert: Option<&String>) -> Self {
        self.text(key, name, wert.map_or("", String::as_str))
    }
    pub fn zahl(self, key: &str, name: &str, wert: Option<f64>) -> Self {
        self.mit(key, name, Art::Zahl, wert.map_or(String::new(), komma))
    }
    pub fn wahl(self, key: &str, name: &str, liste: Vec<(String, String)>, wert: &str) -> Self {
        self.mit(key, name, Art::Wahl(liste), wert.into())
    }
    pub fn schalter(self, key: &str, name: &str, an: bool) -> Self {
        self.mit(key, name, Art::Schalter, if an { "ja" } else { "" }.into())
    }
    /// Maß mit Quelle. Alle drei Felder leer heißt offen.
    pub fn belegt(self, key: &str, name: &str, wert: Option<&Mindestabstand>) -> Self {
        self.zahl(key, name, wert.map(|w| w.meter)).beleg(key, wert.map(|w| &w.beleg))
    }
    pub fn beleg(self, key: &str, wert: Option<&Beleg>) -> Self {
        self.text(&format!("{key}_quelle"), "Quelle", wert.map_or("", |b| &b.quelle))
            .text(&format!("{key}_stand"), "Stand der Quelle", wert.map_or("", |b| &b.stand))
    }
    /// Die letzten `n` Felder erscheinen nur bei diesen Werten.
    pub fn wenn(mut self, n: usize, key: &str, werte: &[&str]) -> Self {
        let ab = self.felder.len().saturating_sub(n);
        for f in &mut self.felder[ab..] {
            f.wenn = Some((key.into(), werte.iter().map(|w| (*w).to_owned()).collect()));
        }
        self
    }

    fn feld(&self, key: &str) -> Option<&Feld> {
        self.felder.iter().find(|f| f.key == key)
    }
    fn name(&self, key: &str) -> String {
        self.feld(key).map_or(key, |f| f.name.as_str()).to_owned()
    }
    pub fn roh(&self, key: &str) -> &str {
        self.feld(key).map_or("", |f| f.wert.trim())
    }
    pub fn setzen(&mut self, key: &str, wert: impl Into<String>) {
        if let Some(f) = self.felder.iter_mut().find(|f| f.key == key) {
            f.wert = wert.into();
        }
    }
    pub fn hat(&self, key: &str) -> bool {
        self.feld(key).is_some()
    }
    pub fn an(&self, key: &str) -> bool {
        !self.roh(key).is_empty()
    }
    pub fn z(&self, key: &str) -> R<f64> {
        zahl_lesen(self.roh(key), &self.name(key))
    }
    pub fn zo(&self, key: &str) -> R<Option<f64>> {
        if self.an(key) {
            self.z(key).map(Some)
        } else {
            Ok(None)
        }
    }
    /// Kennzahl aus einer Auswahl.
    pub fn n(&self, key: &str) -> R<usize> {
        self.roh(key).parse().map_err(|_| format!("{} wählen.", self.name(key)))
    }
    pub fn to(&self, key: &str) -> Option<String> {
        self.an(key).then(|| self.roh(key).to_owned())
    }
    pub fn beleg_lesen(&self, key: &str) -> Beleg {
        Beleg {
            quelle: self.roh(&format!("{key}_quelle")).into(),
            stand: self.roh(&format!("{key}_stand")).into(),
        }
    }
    pub fn belegt_lesen(&self, key: &str) -> R<Option<Mindestabstand>> {
        let beleg = self.beleg_lesen(key);
        if !self.an(key) && beleg.quelle.is_empty() && beleg.stand.is_empty() {
            return Ok(None);
        }
        Ok(Some(Mindestabstand { meter: self.z(key)?, beleg }))
    }
    /// Lage aus einem Klick, im Raster von 5 cm.
    pub fn ort(&mut self, p: Pt) {
        let r = |v: f64| komma((v / 0.05).round() * 0.05);
        self.setzen("x", r(p.x));
        self.setzen("y", r(p.y));
    }
    pub fn ort_lesen(&self) -> R<Pt> {
        Ok(Pt::new(self.z("x")?, self.z("y")?))
    }

    pub fn zeigen(&mut self, ui: &mut Ui) {
        ui.label(bold(self.titel.as_str(), 18.));
        if !self.hinweis.is_empty() {
            ui.label(txt(self.hinweis.as_str()).color(SUB));
        }
        for i in 0..self.felder.len() {
            let da = match &self.felder[i].wenn {
                Some((key, werte)) => werte.iter().any(|w| w == self.roh(key)),
                None => true,
            };
            if da {
                self.felder[i].zeigen(ui, (self.art, i));
            }
        }
    }
}
impl Feld {
    fn zeigen(&mut self, ui: &mut Ui, salz: (&'static str, usize)) {
        match &self.art {
            Art::Abschnitt => {
                ui.add_space(10.);
                ui.label(bold(self.name.as_str(), 15.));
            }
            Art::Text | Art::Zahl => {
                let l = ui.label(bold(self.name.as_str(), 13.));
                let hinweis = if self.art == Art::Zahl { "Zahl mit Komma, leer heißt offen" } else { "Leer heißt offen" };
                let feld = TextEdit::singleline(&mut self.wert).hint_text(hinweis).desired_width(300.);
                ui.add(feld).labelled_by(l.id);
            }
            Art::Wahl(liste) => {
                ui.label(bold(self.name.as_str(), 13.));
                let jetzt = liste.iter().find(|w| w.0 == self.wert).map_or("Bitte wählen", |w| w.1.as_str());
                ComboBox::from_id_salt(salz).selected_text(jetzt).width(300.).show_ui(ui, |ui| {
                    for (wert, name) in liste {
                        ui.selectable_value(&mut self.wert, wert.clone(), name.as_str());
                    }
                });
            }
            Art::Schalter => {
                let mut an = !self.wert.is_empty();
                if ui.checkbox(&mut an, self.name.as_str()).changed() {
                    self.wert = if an { "ja" } else { "" }.into();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leere_felder_bleiben_offen() {
        let mut m = Maske::neu("probe", "Probe", "").zahl("a", "Breite in m", None).belegt("s", "Sockelhöhe in m", None);
        assert_eq!(m.zo("a"), Ok(None));
        assert_eq!(m.belegt_lesen("s"), Ok(None));
        m.setzen("a", "1.200");
        assert!(m.z("a").unwrap_err().starts_with("Breite in m"));
        m.setzen("a", "1,2");
        assert_eq!(m.z("a"), Ok(1.2));
        // Ein Maß ohne Quelle bleibt sichtbar unvollständig.
        m.setzen("s", "0,3");
        let s = m.belegt_lesen("s").unwrap().unwrap();
        assert!(belegtes(Some(&s), 0., 1., "Sockelhöhe").unwrap_err().contains("Quelle fehlt"));
    }
    #[test]
    fn schreibweise() {
        assert_eq!([zahl(-0.0001, 2), zahl(-0.3, 2), komma(1.5), komma(0.125)], ["0,00", "-0,30", "1,50", "0,125"]);
    }
}
