//! BIM-36 · Belegte Angaben zur Shedverglasung: Aufbau, U-Wert und g-Wert.
//!
//! Sie gelten für alle Glasflächen eines Sheddachs und tragen eine gemeinsame
//! Quelle mit Stand. Ohne Eingabe bleibt der Wert offen, PLAN schlägt keinen
//! vor. Geändert wird nur über die Fachoperation in `vorgang.rs`. Die
//! Raumhülle gibt Flächen und Werte an die Fachrechnungen weiter.
use super::*;
use crate::app::{txt, Plan, WARNUNG};
use crate::dacheinbau::{beleg, komma, text};
use eframe::egui::{Button, Grid, Id, TextEdit, Ui};

pub(crate) use crate::dacheinbau::Beleg;

/// Eine Quelle gilt für alle Werte.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angaben {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aufbau: Option<String>,
    /// Wärmedurchgangskoeffizient in W/(m²K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_wert: Option<f64>,
    /// Gesamtenergiedurchlassgrad, 0 bis 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_wert: Option<f64>,
    pub beleg: Beleg,
}
impl Angaben {
    fn pruefe(&self) -> R<()> {
        if self.aufbau.is_none() && self.u_wert.is_none() && self.g_wert.is_none() {
            return Err("Shedverglasung · Aufbau, U-Wert oder g-Wert eingeben.".into());
        }
        if let Some(t) = &self.aufbau {
            text(t, 80, "Shedverglasung · Aufbau")?;
        }
        for (v, min, max, name) in [(self.u_wert, 0.1, 10., "U-Wert"), (self.g_wert, 0., 1., "g-Wert")] {
            if v.is_some_and(|v| !(min..=max).contains(&v)) {
                return Err(format!("Shedverglasung · {name} von {} bis {} eingeben.", komma(min), komma(max)));
            }
        }
        beleg(&self.beleg, "Shedverglasung")
    }
    /// Titel und Wert je Angabe, mit Quelle.
    fn zeilen(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(t) = &self.aufbau {
            out.push(("Aufbau", t.clone()));
        }
        if let Some(u) = self.u_wert {
            out.push(("U-Wert", format!("{} W/(m²K)", komma(u))));
        }
        if let Some(g) = self.g_wert {
            out.push(("g-Wert", komma(g)));
        }
        out.push(("Quelle", self.beleg.text()));
        out
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shedglas {
    pub dach: String,
    pub angaben: Angaben,
}

pub(crate) fn angaben<'a>(b: &'a Book, dach: &str) -> Option<&'a Angaben> {
    b.volumes.fit.as_ref()?.shedglas.iter().find(|s| s.dach == dach).map(|s| &s.angaben)
}
/// Prüft die Angaben gegen die Dächer des Projekts.
pub(crate) fn pruefen(liste: &[Shedglas], daecher: &[Dach]) -> R<()> {
    for (i, s) in liste.iter().enumerate() {
        let d = daecher.iter().find(|d| d.id == s.dach).ok_or("Angaben zur Shedverglasung haben kein Dach.")?;
        if liste[..i].iter().any(|x| x.dach == s.dach) {
            return Err(format!("{} · Die Shedverglasung ist doppelt eingetragen.", d.name));
        }
        moeglich(d)?;
        s.angaben.pruefe().map_err(|e| format!("{} · {e}", d.name))?;
    }
    Ok(())
}
fn moeglich(d: &Dach) -> R<()> {
    if d.form == Form::Shed {
        return Ok(());
    }
    Err(format!("{} · Eine Shedverglasung gibt es nur am Sheddach. Zuerst die Dachform ändern.", d.name))
}

/// Setzt oder entfernt die Angaben eines Dachs. Teil der Fachoperation.
pub(super) fn setzen(b: &mut Book, dach: &str, neu: Option<Angaben>) -> R<String> {
    let d = daecher(b).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?;
    if neu.is_some() {
        moeglich(d)?;
    }
    let l = &mut b.volumes.fit.get_or_insert_with(Default::default).shedglas;
    let da = l.iter().position(|s| s.dach == dach);
    let Some(mut a) = neu else {
        l.remove(da.ok_or("Zur Shedverglasung dieses Dachs gibt es keine Angaben.")?);
        return Ok("Angaben zur Shedverglasung entfernt".into());
    };
    a.aufbau = a.aufbau.map(|t| t.trim().to_owned());
    a.beleg = Beleg { quelle: a.beleg.quelle.trim().into(), stand: a.beleg.stand.trim().into() };
    a.pruefe()?;
    let werte: Vec<String> = a.zeilen().iter().map(|(t, w)| format!("{t} {w}")).collect();
    match da {
        Some(i) if l[i].angaben == a => return Err("Die Angaben zur Shedverglasung sind unverändert.".into()),
        Some(i) => l[i].angaben = a,
        None => l.push(Shedglas { dach: dach.into(), angaben: a }),
    }
    Ok(format!("Shedverglasung · {}", werte.join(" · ")))
}
/// Wird aus dem Sheddach eine andere Form, gehen die Angaben mit dem Glas. Der
/// Bericht nennt das, die Rücknahme stellt beides wieder her.
pub(super) fn aufraeumen(b: &mut Book, dach: &str) -> &'static str {
    let shed = daecher(b).iter().any(|d| d.id == dach && d.form == Form::Shed);
    let Some(f) = b.volumes.fit.as_mut().filter(|_| !shed) else { return "" };
    let vorher = f.shedglas.len();
    f.shedglas.retain(|s| s.dach != dach);
    if f.shedglas.len() < vorher {
        " · Angaben zur Shedverglasung entfernt"
    } else {
        ""
    }
}

/// Zeile für den Bericht am Dach.
pub(super) fn bericht(b: &Book, d: &Dach) -> String {
    let Some(a) = angaben(b, &d.id) else { return String::new() };
    let werte: Vec<String> = a.zeilen().iter().map(|(t, w)| format!("{t} {w}")).collect();
    format!("Shedverglasung, hinterlegt · {}\n", werte.join(" · "))
}
/// Zeilen für die Vorschau des Fachauftrags.
pub(super) fn eintraege(b: &Book, d: &Dach) -> Vec<(String, String)> {
    let zeilen = angaben(b, &d.id).map(Angaben::zeilen).unwrap_or_default();
    zeilen.into_iter().map(|(t, w)| (format!("Shedverglasung · {t}"), w)).collect()
}
/// Angaben und Glasflächen für den KI-Agenten, nur am Sheddach.
pub(super) fn auszug(b: &Book, d: &Dach) -> Option<serde_json::Value> {
    use crate::agent::fachauftraege::rund;
    let flaechen: Vec<_> =
        d.glasbaender().iter().map(|g| serde_json::json!({"id": g.id, "flaeche": rund(g.flaeche)})).collect();
    (d.form == Form::Shed).then(|| serde_json::json!({"angaben": angaben(b, &d.id), "flaechen": flaechen}))
}

const FELDER: [(&str, &str); 5] = [
    ("Aufbau", "offen"),
    ("U-Wert in W/(m²K)", "offen"),
    ("g-Wert, 0 bis 1", "offen"),
    ("Quelle", "Datenblatt oder Festlegung"),
    ("Stand der Quelle", "Ausgabe oder Datum"),
];

/// Text der Eingabefelder. Leer heißt offen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Eingabe(pub [String; 5]);
impl Eingabe {
    pub fn neu(a: Option<&Angaben>) -> Self {
        let Some(a) = a else { return Self::default() };
        let zahl = |v: Option<f64>| v.map(komma).unwrap_or_default();
        Self([
            a.aufbau.clone().unwrap_or_default(),
            zahl(a.u_wert),
            zahl(a.g_wert),
            a.beleg.quelle.clone(),
            a.beleg.stand.clone(),
        ])
    }
    pub fn lesen(&self) -> R<Angaben> {
        let [aufbau, u, g, quelle, stand] = &self.0;
        // Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2 gelesen würde.
        let zahl = |t: &str, name: &str| -> R<Option<f64>> {
            let t = t.trim();
            if t.is_empty() {
                return Ok(None);
            }
            let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
            v.filter(|v| v.is_finite()).map(Some).ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, etwa 0,5."))
        };
        let a = Angaben {
            aufbau: Some(aufbau.trim().to_owned()).filter(|t| !t.is_empty()),
            u_wert: zahl(u, "U-Wert")?,
            g_wert: zahl(g, "g-Wert")?,
            beleg: Beleg { quelle: quelle.trim().into(), stand: stand.trim().into() },
        };
        a.pruefe()?;
        Ok(a)
    }
}

impl Plan {
    /// Angaben zur Shedverglasung im Rechtsklickmenü eines Sheddachs.
    pub(super) fn kontext_shedglas(&mut self, ui: &mut Ui, d: &Dach) {
        if d.form != Form::Shed {
            return;
        }
        let alt = angaben(&self.book, &d.id).cloned();
        ui.menu_button("Shedverglasung", |ui| {
            // Die Eingabe bleibt im Menü, bis sie übernommen wird.
            let id = Id::new(("Shedverglasung", &d.id));
            let start = Eingabe::neu(alt.as_ref());
            let stand = ui.data(|x| x.get_temp::<(Eingabe, Eingabe)>(id));
            let mut e = stand.filter(|s| s.0 == start).map_or_else(|| start.clone(), |s| s.1);
            Grid::new(id).num_columns(2).spacing([12., 6.]).show(ui, |ui| {
                for ((titel, hinweis), wert) in FELDER.into_iter().zip(&mut e.0) {
                    ui.label(txt(titel));
                    ui.add(TextEdit::singleline(wert).id_salt(("Shedverglasung", titel)).hint_text(hinweis).desired_width(200.));
                    ui.end_row();
                }
            });
            let geaendert = e != start;
            let gelesen = e.lesen();
            if let Err(t) = gelesen.as_ref().map(|_| ()) {
                if geaendert {
                    ui.label(txt(t).color(WARNUNG));
                }
            }
            ui.data_mut(|x| x.insert_temp(id, (start, e)));
            ui.horizontal(|ui| {
                let mut neu = None;
                if ui.add_enabled(geaendert && gelesen.is_ok(), Button::new("Übernehmen")).clicked() {
                    neu = gelesen.ok().map(Some);
                }
                if ui.add_enabled(alt.is_some(), Button::new("Entfernen")).clicked() {
                    neu = Some(None);
                }
                if let Some(angaben) = neu {
                    let r = self.dach_setzen(Aenderung::Shedglas { dach: d.id.clone(), angaben });
                    self.dach_melden(r);
                    ui.data_mut(|x| x.remove::<(Eingabe, Eingabe)>(id));
                    ui.close_menu();
                }
            });
        });
    }
}

#[cfg(test)]
pub(crate) mod tests;
