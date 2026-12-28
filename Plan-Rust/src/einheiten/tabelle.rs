//! Nutzungseinheiten und Geschossflächen in den Mengentabellen. Ohne
//! angelegte Einheit bleibt die Mengenausgabe unverändert.
use super::rechnung::Geschosswert;
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::Doc;
use crate::mengen::Table;

pub(crate) fn tabellen(doc: &Doc, book: &Book, m: &Meta) -> Vec<Table> {
    if book.einheiten.liste.is_empty() {
        return Vec::new();
    }
    let s = super::rechnen(doc, book);
    let n = |v: f64| if m.lang == 2 { format!("{:.2}", v + 0.) } else { super::zahl(v, 2) };
    let offen = m.t("offen", "da definire", "open", "à préciser");
    let spalten = |c: [&str; 8]| c.map(str::to_owned).to_vec();
    let einheiten = s.einheiten.iter().map(|e| {
        let lage = match book.einheiten.liste.get(&e.id).filter(|x| !x.lage.is_empty()) {
            Some(x) => x.lage.clone(),
            None => e.ebenen.iter().map(|i| book.level_label(*i, m.lang, false).to_string()).collect::<Vec<_>>().join(", "),
        };
        vec![
            format!("NE-{:02}", e.id),
            e.titel.clone(),
            format!("{} · {lage}", e.nutzung.titel()),
            e.raeume.to_string(),
            n(e.nrf),
            n(e.frei),
            e.ergebnis.map_or_else(String::new, &n),
            if e.wohn.offen > 0.005 { n(e.wohn.offen) } else { String::new() },
        ]
    });
    let zeile = |g: &Geschosswert, name: String| {
        let wert = |v: Option<f64>| v.map_or_else(|| offen.to_owned(), &n);
        vec![name, wert(g.bgf), wert(g.kgf()), n(g.nrf), n(g.nuf), format!("{} / {}", n(g.tf), n(g.vf)), n(g.frei), wert(g.bri)]
    };
    let gesamt = s.gebaeude();
    vec![
        Table {
            title: m.t("Nutzungseinheiten", "Unità immobiliari", "Units", "Unités").into(),
            columns: spalten([
                m.t("Kennung", "Codice", "ID", "Repère"),
                m.t("Einheit", "Unità", "Unit", "Unité"),
                m.t("Nutzung · Lage", "Uso · Posizione", "Use · Location", "Usage · Situation"),
                m.t("Räume", "Vani", "Rooms", "Pièces"),
                m.t("Netto m²", "Netto m²", "Net m²", "Net m²"),
                m.t("Freifläche m²", "Spazi esterni m²", "Outdoor m²", "Extérieur m²"),
                &format!("{} m²", s.mass),
                m.t("Ohne Regel m²", "Senza regola m²", "Without rule m²", "Sans règle m²"),
            ]),
            rows: einheiten.collect(),
            info: format!("{}: {}. {}", s.mass, s.wohnquelle, stand(m)),
        },
        Table {
            title: m
                .t("Grundflächen und Rauminhalt", "Superfici e volume", "Floor areas and volume", "Surfaces et volume")
                .into(),
            columns: spalten([
                m.t("Geschoss", "Piano", "Storey", "Niveau"),
                m.t("Brutto m²", "Lorda m²", "Gross m²", "Brute m²"),
                m.t("Konstruktion m²", "Costruzione m²", "Construction m²", "Construction m²"),
                m.t("Netto m²", "Netta m²", "Net m²", "Nette m²"),
                m.t("Nutzung m²", "Utile m²", "Usable m²", "Utile m²"),
                m.t("Technik / Verkehr m²", "Impianti / Circolazione m²", "Technical / Circulation m²", "Technique / Circulation m²"),
                m.t("Freifläche m²", "Spazi esterni m²", "Outdoor m²", "Extérieur m²"),
                m.t("Rauminhalt m³", "Volume m³", "Volume m³", "Volume m³"),
            ]),
            rows: s
                .geschosse
                .iter()
                .map(|g| zeile(g, book.level_label(g.ebene, m.lang, false).to_string()))
                .chain([zeile(&gesamt, m.t("Gebäude", "Edificio", "Building", "Bâtiment").into())])
                .collect(),
            info: format!("{}. {}", s.grundquelle, stand(m)),
        },
    ]
}

fn stand(m: &Meta) -> &'static str {
    m.t(
        "Entwurf. Offene Regeln und Annahmen stehen im Fenster Nutzungseinheiten und Flächen.",
        "Progetto. Regole aperte e ipotesi sono indicate nella finestra delle unità.",
        "Draft. Open rules and assumptions are listed in the units window.",
        "Étude. Les règles ouvertes et hypothèses figurent dans la fenêtre des unités.",
    )
}
