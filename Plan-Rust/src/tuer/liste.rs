//! Tür- und Fensterliste mit allen Öffnungen des Projekts, auch ohne
//! Ausstattung. Jede Zeile wird beim Lesen aus dem Modell gebildet und trägt
//! die dauerhafte Kennung der Öffnung. Rohbau- und Bestellmaße je Rahmen
//! stehen zusätzlich in der Bestellliste (BIM-14).
use super::{anschlagtext, pruefung, Angabenart};
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use crate::oeffnung::{kennung, mm, vorlage, wandform::masse_an};

/// Ohne Eintrag bleibt eine Angabe offen.
pub(crate) const OFFEN: &str = "offen";

/// Eine Zeile der Liste. Maße in m.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub ebene: usize,
    pub id: u32,
    pub kind: Kind,
    pub kennung: String,
    /// Dauerhafte Kennung im Projekt.
    pub schluessel: String,
    pub bauart: String,
    pub wand: u32,
    pub rohbau: [f64; 2],
    /// Offen, solange keine Bauart gewählt ist.
    pub licht: Option<[f64; 2]>,
    pub anschlag: String,
    pub angaben: Vec<(Angabenart, String, String)>,
    pub hinweise: Vec<String>,
}
impl Zeile {
    pub fn angabe(&self, art: Angabenart) -> &str {
        self.angaben.iter().find(|a| a.0 == art).map_or(OFFEN, |a| a.1.as_str())
    }
    /// Angaben mit Namen, etwa „Feuerschutz EI2 30-C5“.
    fn mit_namen(&self, arten: &[Angabenart]) -> String {
        let t: Vec<String> = arten
            .iter()
            .filter_map(|art| self.angaben.iter().find(|a| a.0 == *art))
            .map(|a| format!("{} {}", a.0.titel(), a.1))
            .collect();
        if t.is_empty() { OFFEN.into() } else { t.join(" · ") }
    }
}

pub(crate) fn zeilen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len().max(1));
    let mut out = Vec::new();
    for ebene in 0..ebenen {
        let plan = match &book.house {
            Some(h) if !h.levels.is_empty() => h.doc(doc, ebene),
            _ => doc,
        };
        for item in plan.items.iter().filter(|i| i.kind.is_opening()) {
            let Some(wand) = plan.items.iter().find(|w| w.id == item.host && w.kind == Kind::Wall) else { continue };
            let a = book.oeffnungen.zu(item.id);
            let einfach = if item.kind == Kind::Door { "Tür ohne Bauart" } else { "Fenster ohne Bauart" };
            let mut anschlag = a.map(|a| anschlagtext(item, wand, a));
            if anschlag.is_none() && item.kind == Kind::Door {
                // Bandseite und Richtung stehen auch ohne Bauart in der Zeichnung.
                let mut a = vorlage("tuer_innen").expect("Standardbauart").ausstattung();
                a.aussen = crate::oeffnung::aussenseite(plan, wand, (item.a + item.b) * 0.5);
                anschlag = Some(anschlagtext(item, wand, &a));
            }
            out.push(Zeile {
                ebene,
                id: item.id,
                kind: item.kind,
                kennung: kennung(item),
                schluessel: book.identity.part("item", item.id),
                bauart: a.map_or_else(
                    || einfach.into(),
                    |a| vorlage(&a.vorlage).map_or_else(|| a.vorlage.clone(), |v| v.titel.to_owned()),
                ),
                wand: wand.id,
                rohbau: [item.a.dist(item.b), item.height],
                licht: a.map(|a| masse_an(book, item, wand, a).licht),
                anschlag: anschlag.unwrap_or_else(|| OFFEN.into()),
                angaben: a
                    .map(|a| a.tuer.angaben.iter().map(|(art, x)| (*art, x.wert.clone(), x.quelle.clone())).collect())
                    .unwrap_or_default(),
                hinweise: pruefung::pruefe(doc, book, item.id).map(|b| b.hinweise).unwrap_or_default(),
            });
        }
    }
    out.sort_by_key(|z| (z.ebene, z.kind != Kind::Door, z.id));
    out
}

/// Tabelle für Mengenauszug und Ausgabe. `None` ohne Öffnung.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let liste = zeilen(doc, book);
    if liste.is_empty() {
        return None;
    }
    let paar = |v: [f64; 2]| format!("{} × {}", mm(v[0]), mm(v[1]));
    let rows = liste
        .iter()
        .map(|z| {
            let mut quellen: Vec<&str> = z.angaben.iter().map(|a| a.2.as_str()).collect();
            quellen.sort_unstable();
            quellen.dedup();
            let mut bemerkung = z.hinweise.join(" ");
            if !quellen.is_empty() {
                if !bemerkung.is_empty() {
                    bemerkung.push(' ');
                }
                bemerkung.push_str(&format!("Quelle: {}", quellen.join(", ")));
            }
            vec![
                book.level_label(z.ebene, m.lang, false),
                format!("{} · {}", z.kennung, z.bauart),
                format!("W-{:02}", z.wand),
                format!("{} · {}", paar(z.rohbau), z.licht.map_or(OFFEN.into(), paar)),
                z.anschlag.clone(),
                format!("{} · {}", z.angabe(Angabenart::Beschlag), z.angabe(Angabenart::Schliessung)),
                z.mit_namen(&[
                    Angabenart::Feuerschutz,
                    Angabenart::Rauchschutz,
                    Angabenart::Schallschutz,
                    Angabenart::Verglasung,
                    Angabenart::Antrieb,
                ]),
                bemerkung,
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Tür- und Fensterliste", "Elenco porte e finestre", "Door and window schedule", "Tableau des portes et fenêtres"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Position · Bauart", "Posizione · Tipo", "Item · Type", "Repère · Type"),
            s("Wand", "Parete", "Wall", "Mur"),
            s("Rohbau · Licht B × H mm", "Foro · Luce L × H mm", "Opening · Clear W × H mm", "Baie · Clair L × H mm"),
            s("Anschlag", "Apertura", "Handing", "Sens d'ouverture"),
            s("Beschlag · Schließung", "Ferramenta · Chiusura", "Hardware · Locking", "Quincaillerie · Fermeture"),
            s("Schutz · Verglasung · Antrieb", "Protezione · Vetro · Motore", "Ratings · Glazing · Operator", "Protection · Vitrage · Moteur"),
            s("Hinweis · Quelle", "Nota · Fonte", "Note · Source", "Remarque · Source"),
        ],
        rows,
        info: s(
            "Alle Türen und Fenster aus dem aktuellen Modell. Offene Angaben trägt niemand automatisch ein. DIN-Richtung bei Türen von der Öffnungsseite gesehen.",
            "Tutte le porte e finestre del modello attuale. Le indicazioni mancanti restano aperte.",
            "All doors and windows from the current model. Missing details stay open.",
            "Toutes les portes et fenêtres du modèle actuel. Les indications manquantes restent ouvertes.",
        ),
    })
}
