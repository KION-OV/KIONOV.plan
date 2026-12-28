//! LAND-08 · Gemeinsame Fachoperation für die Hand und den KI-Agenten.
use super::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(in super::super) enum Wegvorgang {
    /// Legt eine Strecke an oder ersetzt die gleichnamige.
    StreckeSetzen { strecke: Strecke },
    /// Einzelne Werte eines Knotens, gezählt ab 1.
    KnotenAendern {
        strecke: String,
        nummer: usize,
        #[serde(default)]
        ort: Option<[f64; 2]>,
        #[serde(default)]
        breite: Option<f64>,
        #[serde(default)]
        radius: Option<f64>,
        #[serde(default)]
        hoehe: Option<f64>,
        /// Keine eigene Höhe mehr, das Gefälle läuft gleichmäßig durch.
        #[serde(default)]
        gleichmaessig: bool,
        #[serde(default)]
        quer: Option<f64>,
    },
    StellplatzSetzen { stellplatz: Stellplatz },
    FlaecheSetzen { flaeche: Bewegungsflaeche },
    FahrzeugSetzen { fahrzeug: Fahrzeug },
    /// Strecke, Stellplatz oder Bewegungsfläche entfernen.
    Entfernen { name: String },
}
/// Ersetzt den gleichnamigen Eintrag oder hängt an.
fn setze<T>(v: &mut Vec<T>, neu: T, gleich: impl Fn(&T, &T) -> bool) -> &'static str {
    match v.iter().position(|a| gleich(a, &neu)) {
        Some(i) => {
            v[i] = neu;
            "geändert"
        }
        None => {
            v.push(neu);
            "angelegt"
        }
    }
}
impl Verkehr {
    fn vorgang(&mut self, e: &Wegvorgang) -> R<String> {
        Ok(match e {
            Wegvorgang::StreckeSetzen { strecke } => {
                let mut s = strecke.clone();
                s.name = s.name.trim().into();
                let text = format!("{} „{}“", s.nutzung.titel(), s.name);
                let was = setze(&mut self.strecken, s, |a, b| a.name == b.name);
                format!("{text} mit {} Knoten {was}", strecke.knoten.len())
            }
            Wegvorgang::KnotenAendern {
                strecke,
                nummer,
                ort,
                breite,
                radius,
                hoehe,
                gleichmaessig,
                quer,
            } => {
                let i = self.strecke(strecke)?;
                let v = &mut self.strecken[i].knoten;
                let n = v.len();
                let k = nummer
                    .checked_sub(1)
                    .and_then(|k| v.get_mut(k))
                    .ok_or_else(|| format!("„{strecke}“ hat die Knoten 1 bis {n}."))?;
                let alt = *k;
                if let Some([x, y]) = ort {
                    (k.x, k.y) = (*x, *y);
                }
                k.breite = breite.unwrap_or(k.breite);
                k.radius = radius.unwrap_or(k.radius);
                k.quer = quer.unwrap_or(k.quer);
                if *gleichmaessig {
                    if hoehe.is_some() {
                        return Err("Entweder eine Höhe oder gleichmäßiges Gefälle angeben.".into());
                    }
                    k.hoehe = None;
                } else if hoehe.is_some() {
                    k.hoehe = *hoehe;
                }
                if *k == alt {
                    return Err(format!("Am Knoten {nummer} von „{strecke}“ ändert sich nichts."));
                }
                format!("Knoten {nummer} von „{strecke}“ geändert")
            }
            Wegvorgang::StellplatzSetzen { stellplatz } => {
                let mut s = stellplatz.clone();
                s.name = s.name.trim().into();
                let text = format!("Stellplatz „{}“", s.name);
                let was = setze(&mut self.stellplaetze, s, |a, b| a.name == b.name);
                format!("{text} {was}")
            }
            Wegvorgang::FlaecheSetzen { flaeche } => {
                let mut s = flaeche.clone();
                s.name = s.name.trim().into();
                let text = format!("Bewegungsfläche „{}“ {}", s.name, s.form.text());
                let was = setze(&mut self.flaechen, s, |a, b| a.name == b.name);
                format!("{text} {was}")
            }
            Wegvorgang::FahrzeugSetzen { fahrzeug } => {
                self.fahrzeug = fahrzeug.clone();
                format!("Prüffahrzeug „{}“ eingesetzt", fahrzeug.name)
            }
            Wegvorgang::Entfernen { name } => {
                let vorher = self.namen().count();
                let n = name.trim();
                self.strecken.retain(|s| s.name != n);
                self.stellplaetze.retain(|s| s.name != n);
                self.flaechen.retain(|s| s.name != n);
                if self.namen().count() == vorher {
                    return Err(format!("„{name}“ gibt es unter den Verkehrsflächen nicht."));
                }
                format!("„{name}“ entfernt")
            }
        })
    }
}
impl Study {
    /// Führt Vorgänge aus und bildet das Gelände neu. Schlägt einer fehl,
    /// gilt keiner. Gemeinsamer Weg von Hand und Agent.
    pub(in super::super) fn wege_aendern(
        &self,
        base: &Site,
        forms: &Forms,
        alle: &[Wegvorgang],
    ) -> R<(Forms, Self, Vec<String>)> {
        if alle.is_empty() {
            return Err("Mindestens einen Vorgang angeben.".into());
        }
        let mut f = forms.clone();
        let mut v = f.verkehr.take().unwrap_or_default();
        let mut texte = vec![];
        for (i, e) in alle.iter().enumerate() {
            let text = v.vorgang(e).map_err(|m| {
                if alle.len() > 1 {
                    format!("Schritt {} · {m}", i + 1)
                } else {
                    m
                }
            })?;
            texte.push(text);
        }
        v.pruefen()?;
        f.verkehr = (*v != Verkehr::default()).then_some(v);
        let neu = Self::prepare(base, &f)?;
        netz::bewacht(self, &neu)?;
        Ok((f, neu, texte))
    }
}
