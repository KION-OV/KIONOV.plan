//! Spalten der Listen und ihre Ausgabe als Tabelle.
use super::{Art, Sicht, Zeile};
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::mengen::{number, Table};
use crate::mitrechnung::mengenliste::{Einheit, Zustand};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Spalte {
    Geschoss,
    Nummer,
    Name,
    Nutzung,
    Raumtyp,
    Einheit,
    Flaeche,
    Soll,
    Umfang,
    Hoehe,
    Volumen,
    Wandflaeche,
    Boden,
    Wand,
    Decke,
    Sockel,
    Tueren,
    Fenster,
    Ausstattung,
    Raumbezug,
    Bauart,
    WandNr,
    Rohbau,
    Licht,
    Bruestung,
    Anschlag,
    Beschlag,
    Schliessung,
    Schutz,
    Bauteilart,
    Bezeichnung,
    Baustoff,
    Dicke,
    Menge,
    Weitere,
    Zustand,
    Vorgang,
    Gegenstueck,
    Herleitung,
    Hinweis,
    Kennung,
}
impl Spalte {
    pub fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Geschoss => m.t("Ebene", "Piano", "Level", "Niveau"),
            Self::Nummer => m.t("Nr.", "N.", "No.", "N°"),
            Self::Name => m.t("Raum", "Vano", "Room", "Local"),
            Self::Nutzung => m.t("Nutzung", "Uso", "Use", "Usage"),
            Self::Raumtyp => m.t("Raumtyp", "Tipo vano", "Room type", "Type de local"),
            Self::Einheit => m.t("Einheit", "Unità", "Unit", "Unité"),
            Self::Flaeche => m.t("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            Self::Soll => m.t("Soll m²", "Prevista m²", "Target m²", "Prévue m²"),
            Self::Umfang => m.t("Umfang m", "Perimetro m", "Perimeter m", "Périmètre m"),
            Self::Hoehe => m.t("Höhe m", "Altezza m", "Height m", "Hauteur m"),
            Self::Volumen => m.t("Inhalt m³", "Volume m³", "Volume m³", "Volume m³"),
            Self::Wandflaeche => m.t("Wand m²", "Pareti m²", "Walls m²", "Murs m²"),
            Self::Boden => m.t("Boden", "Pavimento", "Floor", "Sol"),
            Self::Wand => m.t("Wände", "Pareti", "Walls", "Murs"),
            Self::Decke => m.t("Decke", "Soffitto", "Ceiling", "Plafond"),
            Self::Sockel => m.t("Sockel", "Battiscopa", "Skirting", "Plinthe"),
            Self::Tueren => m.t("Türen", "Porte", "Doors", "Portes"),
            Self::Fenster => m.t("Fenster", "Finestre", "Windows", "Fenêtres"),
            Self::Ausstattung => m.t("Ausstattung", "Arredi", "Equipment", "Équipement"),
            Self::Raumbezug => m.t("Zwischen", "Tra", "Between", "Entre"),
            Self::Bauart => m.t("Bauart", "Tipo", "Type", "Type"),
            Self::WandNr => m.t("Wand", "Parete", "Wall", "Mur"),
            Self::Rohbau => m.t("Rohbau mm", "Foro mm", "Opening mm", "Baie mm"),
            Self::Licht => m.t("Licht mm", "Luce mm", "Clear mm", "Clair mm"),
            Self::Bruestung => m.t("Brüstung mm", "Davanzale mm", "Sill mm", "Allège mm"),
            Self::Anschlag => m.t("Anschlag", "Apertura", "Handing", "Ouverture"),
            Self::Beschlag => m.t("Beschlag", "Ferramenta", "Hardware", "Quincaillerie"),
            Self::Schliessung => m.t("Schließung", "Chiusura", "Locking", "Fermeture"),
            Self::Schutz => m.t("Schutz, Glas, Antrieb", "Protezione, vetro, motore", "Ratings, glass, operator", "Protection, vitrage, moteur"),
            Self::Bauteilart => m.t("Art", "Categoria", "Category", "Catégorie"),
            Self::Bezeichnung => m.t("Bauteil", "Elemento", "Element", "Élément"),
            Self::Baustoff => m.t("Baustoff", "Materiale", "Material", "Matériau"),
            Self::Dicke => m.t("Dicke m", "Spessore m", "Thickness m", "Épaisseur m"),
            Self::Menge => m.t("Menge", "Quantità", "Quantity", "Quantité"),
            Self::Weitere => m.t("Auch", "Anche", "Also", "Aussi"),
            Self::Zustand => m.t("Bauzustand", "Stato", "State", "État"),
            Self::Vorgang => m.t("Umbau", "Intervento", "Change", "Intervention"),
            Self::Gegenstueck => m.t("Gehört zu", "Riferito a", "Relates to", "Lié à"),
            Self::Herleitung => m.t("Herleitung", "Calcolo", "Derivation", "Calcul"),
            Self::Hinweis => m.t("Hinweis", "Nota", "Note", "Remarque"),
            Self::Kennung => m.t("Kennung", "ID", "ID", "ID"),
        }
    }
    /// Zahlen stehen rechts.
    pub fn zahl(self) -> bool {
        use Spalte::*;
        matches!(self, Flaeche | Soll | Umfang | Hoehe | Volumen | Wandflaeche | Tueren | Fenster | Dicke | Menge)
    }
    /// Wofür „offen“ steht. Bei den übrigen Spalten heißt leer: gibt es nicht.
    fn erwartet(self) -> bool {
        use Spalte::*;
        !matches!(self, Raumtyp | Einheit | Soll | Ausstattung | Dicke | Weitere | Gegenstueck | Herleitung | Hinweis)
    }
    /// Spalten einer Liste mit ihrer Breite auf dem Planblatt in mm. Zusammen
    /// höchstens [`super::blatt::BREITE`].
    pub fn blatt(art: Art) -> &'static [(Self, f32)] {
        use Spalte::*;
        match art {
            Art::Raum => &[
                (Geschoss, 18.), (Nummer, 16.), (Name, 34.), (Nutzung, 24.), (Einheit, 24.), (Flaeche, 18.),
                (Umfang, 19.), (Hoehe, 15.), (Volumen, 18.), (Wandflaeche, 17.), (Boden, 46.), (Wand, 38.),
                (Decke, 38.), (Tueren, 13.), (Fenster, 14.), (Vorgang, 18.),
            ],
            Art::Tuer => &[
                (Geschoss, 18.), (Nummer, 14.), (Bauart, 42.), (Raumbezug, 56.), (WandNr, 14.), (Rohbau, 24.),
                (Licht, 24.), (Anschlag, 40.), (Beschlag, 38.), (Schliessung, 34.), (Schutz, 48.), (Vorgang, 18.),
            ],
            Art::Fenster => &[
                (Geschoss, 18.), (Nummer, 14.), (Bauart, 56.), (Raumbezug, 62.), (WandNr, 14.), (Rohbau, 26.),
                (Licht, 26.), (Bruestung, 20.), (Flaeche, 18.), (Anschlag, 40.), (Schutz, 58.), (Vorgang, 18.),
            ],
            Art::Bauteil => &[
                (Geschoss, 18.), (Bauteilart, 24.), (Bezeichnung, 100.), (Baustoff, 62.), (Dicke, 20.),
                (Menge, 30.), (Weitere, 60.), (Vorgang, 24.),
            ],
        }
    }
    /// Alle Spalten für die Datei.
    pub fn alle(art: Art) -> &'static [Self] {
        use Spalte::*;
        match art {
            Art::Raum => &[
                Geschoss, Nummer, Name, Nutzung, Raumtyp, Einheit, Flaeche, Soll, Umfang, Hoehe, Volumen,
                Wandflaeche, Boden, Wand, Decke, Sockel, Tueren, Fenster, Ausstattung, Zustand, Vorgang, Herleitung,
                Hinweis, Kennung,
            ],
            Art::Tuer => &[
                Geschoss, Nummer, Bauart, Raumbezug, WandNr, Rohbau, Licht, Flaeche, Anschlag, Beschlag, Schliessung,
                Schutz, Zustand, Vorgang, Gegenstueck, Hinweis, Kennung,
            ],
            Art::Fenster => &[
                Geschoss, Nummer, Bauart, Raumbezug, WandNr, Rohbau, Licht, Bruestung, Flaeche, Anschlag, Beschlag,
                Schutz, Zustand, Vorgang, Gegenstueck, Hinweis, Kennung,
            ],
            Art::Bauteil => &[
                Geschoss, Bauteilart, Bezeichnung, Baustoff, Dicke, Menge, Weitere, Zustand, Vorgang, Herleitung,
                Kennung,
            ],
        }
    }
    /// Wenige Spalten für das Fenster. Der Rest steht in den Einzelheiten.
    pub fn kurz(art: Art) -> &'static [(Self, f32)] {
        use Spalte::*;
        match art {
            Art::Raum => &[(Nummer, 62.), (Name, 136.), (Flaeche, 66.), (Hoehe, 56.), (Boden, 128.), (Vorgang, 64.)],
            Art::Tuer | Art::Fenster => &[(Nummer, 48.), (Bauart, 150.), (Raumbezug, 162.), (Rohbau, 88.), (Vorgang, 64.)],
            Art::Bauteil => &[(Bauteilart, 72.), (Bezeichnung, 256.), (Menge, 120.), (Vorgang, 64.)],
        }
    }
}

pub(crate) fn offen(m: &Meta) -> &'static str {
    m.t("offen", "da definire", "open", "ouvert")
}
pub(crate) fn zustand(z: Zustand, m: &Meta) -> &'static str {
    match z {
        Zustand::Neubau => Sicht::Neubau.titel(m),
        Zustand::Bestand => Sicht::Bestand.titel(m),
        Zustand::Rueckbau => Sicht::Rueckbau.titel(m),
        Zustand::Ungeklaert => m.t(Zustand::Ungeklaert.titel(), "Esistente o nuovo da definire", "Existing or new open", "Existant ou neuf ouvert"),
    }
}

impl Zeile {
    /// Text einer Zelle. `zahlen` bestimmt nur das Dezimalzeichen.
    pub fn text(&self, spalte: Spalte, book: &Book, m: &Meta, zahlen: &Meta) -> String {
        let wert = match spalte {
            Spalte::Geschoss => match self.geschoss {
                Some(ix) => book.level_label(ix, m.lang, false),
                None => m.t("entfallen", "eliminato", "removed", "supprimé").into(),
            },
            Spalte::Nummer => self.nummer.clone(),
            Spalte::Name => self.titel.clone(),
            Spalte::Zustand => zustand(self.zustand, m).into(),
            Spalte::Vorgang => self.vorgang.titel(m).into(),
            Spalte::Gegenstueck => self.gegenstueck.clone().unwrap_or_default(),
            Spalte::Kennung => self.schluessel.clone(),
            Spalte::Hinweis => self.hinweise.join(" "),
            Spalte::Herleitung => {
                let wege = self.mengen.iter().filter_map(|(s, _)| Some((s, self.rechenweg(*s, zahlen)?)));
                let wege: Vec<String> = wege.map(|(s, w)| format!("{}: {w}", s.titel(m))).collect();
                wege.join("; ")
            }
            _ => match (self.mengen.get(&spalte), self.angaben.get(&spalte)) {
                (Some(q), _) => match q.wert {
                    Some(v) if q.einheit == Einheit::Stueck => {
                        let zahl = number(zahlen, v, 0);
                        if spalte == Spalte::Menge { format!("{zahl} {}", q.einheit.kurz()) } else { zahl }
                    }
                    Some(v) if spalte == Spalte::Menge => format!("{} {}", number(zahlen, v, 3), q.einheit.kurz()),
                    Some(v) if spalte == Spalte::Dicke => number(zahlen, v, 4),
                    Some(v) => number(zahlen, v, 2),
                    None => offen(m).into(),
                },
                (None, Some(t)) => t.clone(),
                (None, None) => String::new(),
            },
        };
        if wert.is_empty() && spalte.erwartet() {
            offen(m).into()
        } else {
            wert
        }
    }

    /// Rechenweg einer Menge mit Abzügen, oder warum sie offen ist.
    pub fn rechenweg(&self, spalte: Spalte, zahlen: &Meta) -> Option<String> {
        let q = self.mengen.get(&spalte)?;
        if let Some(grund) = &q.offen {
            return Some(format!("offen, {grund}"));
        }
        if q.herleitung.is_empty() && q.abzuege.is_empty() {
            return None;
        }
        let mut t = q.herleitung.clone();
        let einheit = q.einheit.kurz();
        if let Some(b) = q.brutto {
            t.push_str(&format!(" = {} {einheit}", number(zahlen, b, 3)));
            for a in &q.abzuege {
                t.push_str(&format!(" − {} ({} {einheit})", a.text, number(zahlen, a.wert, 3)));
            }
            t.push_str(&format!(" = {} {einheit}", number(zahlen, q.wert.unwrap_or(0.), 3)));
        } else if !q.abzuege.is_empty() {
            let namen: Vec<&str> = q.abzuege.iter().map(|a| a.text.as_str()).collect();
            t.push_str(&format!(". Schon abgezogen: {}", namen.join(", ")));
        }
        Some(t)
    }
}

/// Vollständige Tabelle für die Datei, in der Sprache des Projekts.
pub(crate) fn tabelle(zeilen: &[&Zeile], book: &Book, m: &Meta, art: Art, sicht: Sicht) -> Table {
    let spalten = Spalte::alle(art);
    let titel = if book.phases.is_empty() {
        art.titel(m).to_owned()
    } else {
        format!("{} · {}", art.titel(m), sicht.titel(m))
    };
    Table {
        title: titel,
        columns: spalten.iter().map(|s| s.titel(m).to_owned()).collect(),
        rows: zeilen.iter().map(|z| spalten.iter().map(|s| z.text(*s, book, m, m)).collect()).collect(),
        info: m
            .t(
                "Aus dem aktuellen Modell. „offen“ heißt, dass eine Angabe fehlt.",
                "Dal modello attuale. «da definire» indica un dato mancante.",
                "From the current model. “open” marks a missing detail.",
                "Issu du modèle actuel. « ouvert » signale une indication manquante.",
            )
            .to_owned(),
    }
}
