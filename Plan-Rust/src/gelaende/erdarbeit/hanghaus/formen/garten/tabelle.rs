//! LAND-09 · Tabellen im Mengenauszug: Außenanlagen, Pflanzliste und
//! Versiegelung. Jede Zeile trägt eine dauerhafte Kennung.
use super::{
    bilanz::{Feldart, Menge},
    *,
};
use crate::{ausgabe::Meta, detail::Book, mengen::Table};

fn zustand(m: &Meta, z: Zustand) -> String {
    match z {
        Zustand::Bestand => m.t("Bestand", "Esistente", "Existing", "Existant"),
        Zustand::Planung => m.t("Planung", "Progetto", "Planned", "Projet"),
        Zustand::Entfall => m.t("Entfällt", "Da rimuovere", "To be removed", "À supprimer"),
    }
    .into()
}
fn art(m: &Meta, a: Feldart) -> &'static str {
    match a {
        Feldart::Gebaeude => m.t("Gebäude", "Edificio", "Building", "Bâtiment"),
        Feldart::Stuetzmauer => m.t(
            "Stützmauer",
            "Muro di sostegno",
            "Retaining wall",
            "Mur de soutènement",
        ),
        Feldart::Mauer => m.t("Mauer", "Muro", "Wall", "Mur"),
        Feldart::Weg => m.t(
            "Weg oder Zufahrt",
            "Percorso o accesso",
            "Path or driveway",
            "Chemin ou accès",
        ),
        Feldart::Stellplatz => m.t("Stellplatz", "Posto auto", "Parking space", "Place de parking"),
        Feldart::Terrasse => m.t("Terrasse", "Terrazza", "Terrace", "Terrasse"),
        Feldart::Belag => m.t("Belag", "Pavimentazione", "Paving", "Revêtement"),
        Feldart::Pflanzflaeche => m.t("Pflanzfläche", "Aiuola", "Planting bed", "Plantation"),
        Feldart::Rasen => m.t("Rasen", "Prato", "Lawn", "Pelouse"),
    }
}
fn tabelle(titel: &str, spalten: [&str; 8], rows: Vec<Vec<String>>, info: &str) -> Table {
    Table {
        title: titel.into(),
        columns: spalten.map(str::to_owned).to_vec(),
        rows,
        info: info.into(),
    }
}

/// Leer, solange es keine Freianlagen gibt.
pub(crate) fn tabellen(book: &Book, m: &Meta) -> Vec<Table> {
    let Some((g, b)) = bilanz::auswertung(book) else {
        return vec![];
    };
    let n = |x: f64, stellen: usize| {
        let t = format!("{x:.stellen$}");
        if m.lang == 2 {
            t
        } else {
            t.replace('.', ",")
        }
    };
    let offen = || m.t("offen", "da definire", "open", "à définir").to_owned();
    let kennung = m.t("Kennung", "Codice", "ID", "Repère");
    let stand = m.t("Zustand", "Stato", "Status", "État");

    let zeile = |q: Menge| {
        let (menge, stellen) = match q.einheit {
            "m²" => (q.flaeche, 2),
            "m³" => (q.volumen, 3),
            "m" => (q.laenge, 2),
            _ => (q.stueck.map(f64::from), 0),
        };
        let mehr = match q.einheit {
            "m³" | "Stück" => q.laenge.map(|l| format!("{} m", n(l, 2))),
            _ => None,
        };
        let einheit = match q.einheit {
            "Stück" => m.t("Stück", "pz.", "pcs", "pce"),
            e => e,
        };
        // Bei Flächen steht hier die Art, sonst der eingetragene Baustoff.
        let feld = b.felder.iter().find(|f| f.kennung == q.kennung);
        let stoff = feld
            .filter(|f| f.art.titel() == q.stoff)
            .map_or(q.stoff.clone(), |f| art(m, f.art).into());
        vec![
            q.kennung,
            q.name,
            zustand(m, q.zustand),
            stoff,
            q.dicke.map_or(String::new(), |d| n(d, 3)),
            menge.map_or_else(offen, |x| n(x, stellen)),
            einheit.into(),
            mehr.unwrap_or_default(),
        ]
    };
    let rows = b.mengen(&g).into_iter().map(zeile).collect::<Vec<_>>();
    let mut out = vec![];
    if !rows.is_empty() {
        out.push(tabelle(
            m.t("Außenanlagen", "Sistemazioni esterne", "External works", "Aménagements extérieurs"),
            [
                kennung,
                m.t("Bauteil", "Elemento", "Element", "Élément"),
                stand,
                m.t("Baustoff oder Art", "Materiale o tipo", "Material or type", "Matériau ou type"),
                m.t("Dicke m", "Spessore m", "Thickness m", "Épaisseur m"),
                m.t("Menge", "Quantità", "Quantity", "Quantité"),
                m.t("Einheit", "Unità", "Unit", "Unité"),
                m.t("Länge", "Lunghezza", "Length", "Longueur"),
            ],
            rows,
            m.t(
                "Flächen im Grundriss, jede Stelle einmal. Schichten lotrecht unter der fertigen Oberfläche. Mauern und Zäune ohne Tore. Aushub für den Aufbau ist nicht enthalten.",
                "Superfici in pianta, ogni punto una sola volta. Strati in verticale sotto la superficie finita. Muri e recinzioni senza cancelli. Scavo per la stratigrafia escluso.",
                "Areas in plan, each spot counted once. Layers measured vertically below the finished surface. Walls and fences without gates. Excavation for the build-up is not included.",
                "Surfaces en plan, chaque point compté une fois. Couches à la verticale sous la surface finie. Murs et clôtures sans portails. Terrassement de la structure non compris.",
            ),
        ));
    }
    let rows = b
        .pflanzliste(&g)
        .into_iter()
        .map(|p| {
            let feld = b.felder.iter().find(|f| f.kennung == p.kennung);
            let name = match feld {
                Some(f) => art(m, f.art).to_owned(),
                None => p.art,
            };
            // Eine Fläche ohne Pflanzen hat keine offene Stückzahl.
            let stueck = p.stueck.map(|k| k.to_string());
            let stueck = stueck.unwrap_or_else(|| feld.map_or_else(offen, |_| String::new()));
            let mehr = [p.pflegeart, p.quelle];
            let mehr = mehr.iter().filter(|t| !t.is_empty()).cloned();
            vec![
                p.kennung,
                name,
                p.groesse,
                zustand(m, p.zustand),
                p.ort,
                stueck,
                p.pflege.map_or(String::new(), |x| n(x, 2)),
                mehr.collect::<Vec<_>>().join(" · "),
            ]
        })
        .collect::<Vec<_>>();
    if !rows.is_empty() {
        out.push(tabelle(
            m.t("Pflanzliste", "Elenco piante", "Planting schedule", "Liste des plantations"),
            [
                kennung,
                m.t("Art", "Specie", "Species", "Espèce"),
                m.t("Größe", "Dimensione", "Size", "Taille"),
                stand,
                m.t("Ort", "Posizione", "Location", "Emplacement"),
                m.t("Stück", "Pezzi", "Pieces", "Pièces"),
                m.t("Pflegefläche m²", "Area di manutenzione m²", "Maintenance area m²", "Surface d’entretien m²"),
                m.t("Pflege und Quelle", "Manutenzione e fonte", "Maintenance and source", "Entretien et source"),
            ],
            rows,
            m.t(
                "Die Pflegefläche steht in der ersten Zeile je Fläche und ist so in der Summe nur einmal enthalten.",
                "L’area di manutenzione compare solo nella prima riga di ogni superficie.",
                "The maintenance area appears in the first row of each bed only, so the sum counts it once.",
                "La surface d’entretien figure uniquement à la première ligne de chaque surface.",
            ),
        ));
    }
    let mut rows = b
        .aussen()
        .map(|f| {
            let grad = f.versiegelung.as_ref();
            vec![
                f.kennung.clone(),
                f.name.clone(),
                art(m, f.art).into(),
                zustand(m, f.zustand),
                n(f.m2, 2),
                grad.map_or_else(offen, |a| n(a.wert, 1)),
                f.versiegelt().map_or_else(offen, |x| n(x, 2)),
                grad.map_or(String::new(), |a| a.quelle.clone()),
            ]
        })
        .collect::<Vec<_>>();
    let rest = |name: &str, m2: f64, summe: String| {
        vec![
            String::new(),
            name.to_owned(),
            String::new(),
            String::new(),
            n(m2, 2),
            String::new(),
            summe,
            String::new(),
        ]
    };
    if b.ohne > 0.005 {
        rows.push(rest(
            m.t("Ohne Angabe", "Senza indicazione", "Not specified", "Sans indication"),
            b.ohne,
            offen(),
        ));
    }
    rows.push(rest(
        m.t("Summe, soweit angegeben", "Totale, se indicato", "Total, as far as specified", "Total, si indiqué"),
        b.aussen().map(|f| f.m2).sum::<f64>() + b.ohne,
        n(b.versiegelt(), 2),
    ));
    out.push(tabelle(
        m.t("Versiegelung", "Impermeabilizzazione", "Sealed surfaces", "Imperméabilisation"),
        [
            kennung,
            m.t("Fläche", "Superficie", "Area", "Surface"),
            m.t("Art", "Tipo", "Type", "Type"),
            stand,
            "m²",
            m.t("Grad %", "Grado %", "Degree %", "Degré %"),
            m.t("Versiegelt m²", "Impermeabile m²", "Sealed m²", "Imperméable m²"),
            m.t("Quelle", "Fonte", "Source", "Source"),
        ],
        rows,
        m.t(
            "Außenflächen ohne Gebäude und Stützmauern. Offene Flächen gelten nicht als unversiegelt.",
            "Superfici esterne senza edifici e muri di sostegno. Le superfici senza dato non valgono come permeabili.",
            "External areas without buildings and retaining walls. Open areas do not count as unsealed.",
            "Surfaces extérieures hors bâtiments et murs de soutènement. Les surfaces sans indication ne comptent pas comme perméables.",
        ),
    ));
    out
}
