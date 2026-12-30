//! LIVE-04 · Schmaler Zugang zu den Varianten der Umbauakte. Eine Variante ist
//! ein Stand mit der Rolle „Variante“. Es gibt dafür keinen zweiten Speicher.
use super::{
    staende::{Role, R},
    *,
};

/// Anfang des Namens, den die Umbauakte einer Sicherung vor dem Laden gibt.
const SICHERUNG: &str = "Sicherung vor R";

macro_rules! teile {
    ($($feld:ident: $art:ty,)*) => {
        /// Bauteile, die ein Stand neben Zeichnung, Haus und Aufbauten braucht,
        /// damit er vollständig zurückkommt. Preise, Klima, Annahmen und
        /// Projektdaten gelten für das ganze Projekt und gehören nicht dazu.
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub(super) struct Teile {
            $($feld: $art,)*
        }
        impl Teile {
            pub fn aus(b: &Book) -> Self {
                Self { $($feld: b.$feld.clone(),)* }
            }
            pub fn setzen(&self, b: &mut Book) {
                $(b.$feld = self.$feld.clone();)*
            }
        }
    };
}
teile! {
    physics: Option<crate::library::components::Bindings>,
    types: crate::typen::TypeBook,
    constraints: crate::bindungen::Constraints,
    thresholds: BTreeMap<u32, crate::platte::boden::schwelle::Record>,
    decken: crate::platte::decke::Decken,
    tragwerk: crate::stuetze::Tragwerk,
    oeffnungen: crate::oeffnung::Oeffnungen,
    teilebenen: crate::teilgeschoss::Teilebenen,
    ausbau: crate::ausbau::Innenausbau,
    fassaden: crate::fassade::Fassaden,
    freiraeume: crate::anschlusskante::Freiraeume,
    anschlussdetails: crate::anschlussdetail::Anschlussdetails,
    solar: crate::solar::Solaranlage,
    dacheinbauten: crate::dacheinbau::Dacheinbauten,
    dachsicherheit: crate::dachsicherheit::Dachsicherheit,
    flachdach: crate::flachdach::Flachdaecher,
    erschliessung: crate::erschliessung::Erschliessung,
    abfangungen: crate::tragwerksumbau::Abfangungen,
    stabmodell: crate::stabmodell::Angaben,
}

/// Eintrag der Variantenliste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Variante {
    pub nummer: u32,
    pub name: String,
    /// Von der Umbauakte vor dem Laden eines anderen Stands angelegt.
    pub sicherung: bool,
    /// Ältere Stände nennen nur Wände, Öffnungen, Haus und Gelände.
    pub vollstaendig: bool,
}

impl Register {
    pub(crate) fn varianten(&self) -> Vec<Variante> {
        self.states
            .iter()
            .filter(|s| s.role == Role::Variant)
            .map(|s| Variante {
                nummer: s.revision,
                name: s.source.clone(),
                sicherung: s.source.starts_with(SICHERUNG),
                vollstaendig: s.vollstaendig(),
            })
            .collect()
    }
}

fn akte(b: &Book) -> R<&Register> {
    b.renovation
        .as_deref()
        .ok_or_else(|| "Im Projekt ist noch keine Variante gemerkt.".into())
}
/// Alle gemerkten Varianten des Projekts.
pub(crate) fn liste(b: &Book) -> Vec<Variante> {
    b.renovation.as_deref().map(Register::varianten).unwrap_or_default()
}
pub(crate) fn variante(b: &Book, nummer: u32) -> R<Variante> {
    akte(b)?
        .varianten()
        .into_iter()
        .find(|v| v.nummer == nummer)
        .ok_or_else(|| format!("Variante R{nummer} fehlt im Projekt."))
}
/// Modell einer Variante mit den heutigen Projektdaten, noch ungeprüft.
pub(crate) fn modell(b: &Book, nummer: u32) -> R<(Doc, Book)> {
    variante(b, nummer)?;
    akte(b)?.state(nummer)?.im_projekt(b)
}
/// Dieselbe Prüfung wie beim Übernehmen. Läuft auch außerhalb der Oberfläche.
pub(crate) fn pruefen(projekt: (&Doc, &Book), d: &Doc, b: Book) -> R<Book> {
    let b = Plan::checked_identified(projekt.0, projekt.1, d, b)?;
    crate::detail::validate_geometry_edit(d, &b)?;
    Ok(b)
}
/// KI-08: Fremdes Modell mit den heutigen Projektdaten, wie bei einer Variante.
pub(crate) fn einsetzen(projekt: &Book, d: &Doc, b: &Book) -> R<(Doc, Book)> {
    super::staende::Snapshot::capture(d, b, Role::Variant, "Einsetzen", 1)?.im_projekt(projekt)
}
/// Name, unter dem der Entwurf gemerkt werden kann.
pub(crate) fn name_pruefen(b: &Book, name: &str) -> R<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 96 || name.chars().any(char::is_control) {
        return Err("Der Variante einen Namen mit 1 bis 96 Zeichen geben.".into());
    }
    if name.starts_with(SICHERUNG) || liste(b).iter().any(|v| v.name == name) {
        return Err(format!("Den Namen „{name}“ gibt es schon. Bitte einen anderen wählen."));
    }
    Ok(name.into())
}

impl Plan {
    /// Legt den aktuellen Entwurf als Variante ab. Ein Schritt im Verlauf.
    pub(crate) fn variante_merken(&mut self, name: &str) -> R<u32> {
        let name = name_pruefen(&self.book, name)?;
        self.save_state(Role::Variant, &name, None)
    }
    /// KI-08: Legt fertige Modelle als Varianten ab. Ein Schritt im Verlauf, der
    /// Entwurf bleibt unverändert.
    pub(crate) fn varianten_ablegen(&mut self, neue: &[(String, &Doc, &Book)]) -> R<Vec<u32>> {
        self.floor_change_ready()?;
        let mut book = self.book.clone();
        let a = book.renovation.get_or_insert_with(Default::default);
        let mut nummern = Vec::new();
        for (name, d, b) in neue {
            let nummer = a.states.len() as u32 + 1;
            a.states.push(super::staende::Snapshot::capture(d, b, Role::Variant, name, nummer)?);
            nummern.push(nummer);
        }
        a.validate()?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(nummern)
    }
    /// Ersetzt den Entwurf durch die Variante. Der bisherige Entwurf bleibt als
    /// Sicherung in der Liste. Ein Schritt im Verlauf.
    pub(crate) fn variante_uebernehmen(&mut self, nummer: u32) -> R<String> {
        let v = variante(&self.book, nummer)?;
        self.restore_state(nummer)?;
        Ok(v.name)
    }
}
