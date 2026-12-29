//! Angaben, die jede Datei gleich trägt: Projekt, Modellstand, Einheit,
//! Achsen und Nullpunkt.
use crate::{
    ausgabe::Meta,
    detail::{self, Book},
    kern::Doc,
    mengen::Table,
};

/// Wohin die Achsen einer Datei zeigen. Der Nullpunkt ist immer derselbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Achsen {
    /// Grundriss wie in CAD, Y nach oben.
    Zeichnung,
    /// Grundriss wie in SVG, Y nach unten.
    Svg,
    /// Räumliches Modell, Z nach oben.
    Modell,
    /// glTF schreibt Y nach oben vor.
    Gltf,
    /// Tabellen und Planblätter ohne Koordinaten.
    Keine,
}
impl Achsen {
    fn text(self, m: &Meta) -> &'static str {
        match self {
            Self::Zeichnung => m.t(
                "X nach rechts, Y im Plan nach oben",
                "X verso destra, Y verso l'alto in pianta",
                "X to the right, Y up the plan",
                "X vers la droite, Y vers le haut du plan",
            ),
            Self::Svg => m.t(
                "X nach rechts, Y im Plan nach unten",
                "X verso destra, Y verso il basso in pianta",
                "X to the right, Y down the plan",
                "X vers la droite, Y vers le bas du plan",
            ),
            Self::Modell => m.t(
                "X nach rechts, Y im Plan nach oben, Z in die Höhe",
                "X verso destra, Y verso l'alto in pianta, Z in altezza",
                "X to the right, Y up the plan, Z upwards",
                "X vers la droite, Y vers le haut du plan, Z en hauteur",
            ),
            Self::Gltf => m.t(
                "X nach rechts, Y in die Höhe, Z im Plan nach unten",
                "X verso destra, Y in altezza, Z verso il basso in pianta",
                "X to the right, Y upwards, Z down the plan",
                "X vers la droite, Y en hauteur, Z vers le bas du plan",
            ),
            Self::Keine => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Angaben {
    pub meta: Meta,
    /// Kennung des Modellstands. Gleich, solange sich das Modell nicht ändert.
    pub stand: String,
    /// Bezug zur Karte. `None` heißt offen.
    pub karte: Option<String>,
}

/// Der Stand hängt weder vom offenen Geschoss noch von Sprache, Blattformat,
/// gespeicherten Ansichten, Planblättern, Gesprächen oder Kosten ab.
fn stand(doc: &Doc, book: &Book) -> String {
    let (mut d, mut b) = (doc.clone(), book.clone());
    if let Some(h) = &mut b.house {
        h.switch(&mut d, 0);
    }
    b.cameras = Default::default();
    b.sheets = Default::default();
    b.agent = Default::default();
    b.results = Default::default();
    b.costs = Default::default();
    b.history = Vec::new();
    b.releases = Vec::new();
    let fest = Meta::default();
    (b.meta.lang, b.meta.format, b.meta.scale) = (fest.lang, fest.format, fest.scale);
    crate::referenzen::sha256(detail::encode(&d, &b).as_bytes())[..12].to_owned()
}

impl Angaben {
    pub(crate) fn aus(doc: &Doc, book: &Book) -> Self {
        let m = book.meta.clone();
        let karte = book.coordinates.as_ref().map(|g| {
            let [e, n, h] = g.placement.map([0.; 3]);
            let z = |v: f64| crate::mengen::number(&m, v, 3);
            format!(
                "E {} · N {} · H {} m · {} · {} · {}: {}° · {}: {}",
                z(e),
                z(n),
                z(h),
                g.crs,
                g.height,
                m.t("Drehung", "Rotazione", "Rotation", "Rotation"),
                crate::mengen::number(&m, g.placement.angle, 6),
                m.t("Faktor", "Fattore", "Factor", "Facteur"),
                crate::mengen::number(&m, g.placement.scale, 9),
            )
        });
        Self { stand: stand(doc, book), karte, meta: m }
    }

    /// Name und Wert je Angabe, in der Sprache des Projekts.
    pub(crate) fn zeilen(&self, achsen: Achsen) -> Vec<(&'static str, String)> {
        let m = &self.meta;
        let mut v = vec![
            (m.t("Projekt", "Progetto", "Project", "Projet"), m.project.clone()),
            (m.t("Plan", "Tavola", "Drawing", "Plan"), format!("{} · {}", m.code, m.revision)),
            (m.t("Datum", "Data", "Date", "Date"), m.date.clone()),
            (m.t("Bearbeitung", "Autore", "Author", "Auteur"), m.author.clone()),
            (m.t("Projektkennung", "ID progetto", "Project ID", "ID du projet"), m.uid.clone()),
            (m.t("Modellstand", "Stato del modello", "Model state", "État du modèle"), self.stand.clone()),
        ];
        if achsen != Achsen::Keine {
            v.extend([
                (m.t("Einheit", "Unità", "Unit", "Unité"), m.t("Meter", "Metri", "Metres", "Mètres").to_owned()),
                (m.t("Achsen", "Assi", "Axes", "Axes"), achsen.text(m).to_owned()),
                (
                    m.t("Nullpunkt", "Origine", "Origin", "Origine"),
                    m.t(
                        "Nullpunkt der Zeichnung, Höhen ab Projektnull",
                        "Origine del disegno, quote dallo zero di progetto",
                        "Origin of the drawing, heights from project zero",
                        "Origine du dessin, hauteurs depuis le zéro du projet",
                    )
                    .to_owned(),
                ),
                (
                    m.t("Kartenbezug", "Georeferenziazione", "Map reference", "Géoréférencement"),
                    self.karte.clone().unwrap_or_else(|| m.t("offen", "aperto", "open", "ouvert").to_owned()),
                ),
            ]);
        }
        v.push((m.t("Programm", "Programma", "Software", "Logiciel"), format!("KIONOV.plan {}", env!("CARGO_PKG_VERSION"))));
        v
    }
    /// Zeilen wie „Einheit: Meter“ für Kommentare und Beschreibungen.
    pub(crate) fn kopf(&self, achsen: Achsen) -> Vec<String> {
        self.zeilen(achsen).into_iter().map(|(n, w)| format!("{n}: {}", super::klar(&w))).collect()
    }
    /// Kurzer Zusatz für den Hinweis einer Liste.
    pub(crate) fn kurz(&self) -> String {
        format!("{} {}", self.meta.t("Modellstand", "Stato del modello", "Model state", "État du modèle"), self.stand)
    }
    /// Eigenes Tabellenblatt vor den Listen.
    pub(crate) fn tabelle(&self) -> Table {
        let m = &self.meta;
        Table {
            title: m.t("Angaben", "Dati", "Details", "Indications").into(),
            columns: vec![
                m.t("Angabe", "Voce", "Item", "Indication").into(),
                m.t("Wert", "Valore", "Value", "Valeur").into(),
            ],
            rows: self.zeilen(Achsen::Keine).into_iter().map(|(n, w)| vec![n.to_owned(), w]).collect(),
            info: self.kurz(),
        }
    }
}
