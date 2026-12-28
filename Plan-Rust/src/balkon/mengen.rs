//! Mengentabelle der Balkone und die Angaben für das Tragwerk.
use super::anschluss::strecken;
use super::koerper::alle;
use super::*;
use crate::ausgabe::Meta;
use crate::kern::Doc;

/// Die vorhandenen Lastangaben ohne Quelle.
pub(super) fn lasttext(l: &Lasten) -> Vec<String> {
    [
        (l.nutzlast, "Nutzlast", "kN/m²"),
        (l.ausbaulast, "Ausbaulast", "kN/m²"),
        (l.holmlast, "Holmlast", "kN/m"),
    ]
    .into_iter()
    .filter_map(|(v, was, einheit)| v.map(|v| format!("{was} {} {einheit}", zahl(v, 2))))
    .collect()
}

/// Lage und Lastangaben je Balkon zum Ablesen vor der Übergabe an das
/// Tragwerk. Die Eigenlast des Betons folgt dort aus dem Volumen.
pub(crate) fn lastzeilen(book: &Book) -> Vec<String> {
    let h = Hoehen::aus(book);
    book.balkone
        .liste
        .values()
        .map(|b| {
            let a = &b.angabe;
            let lasten = match &a.lasten {
                Some(l) => format!("{} · Quelle: {} · {}", lasttext(l).join(" · "), l.quelle, l.stand),
                None => "Lasten offen".into(),
            };
            format!(
                "{} · {} · {} m² · Beton {} m³ · {} · {lasten}",
                b.titel(),
                crate::erschliessung::geschoss(book, a.ebene),
                zahl(a.flaeche(), 2),
                zahl(a.schichten(&h)[0].volumen(), 3),
                a.lagerung.map_or("Lagerung offen", Lagerung::titel)
            )
        })
        .collect()
}

/// Mengentabelle. `None` ohne Balkone.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    if book.balkone.is_empty() {
        return None;
    }
    let n = |v: f64, stellen: usize| {
        if m.lang == 2 {
            format!("{v:.stellen$}")
        } else {
            zahl(v, stellen)
        }
    };
    let leer = String::new;
    let offen = || m.t("Dicke offen", "Spessore da definire", "Thickness open", "Épaisseur à définir").to_owned();
    let dick = |d: f64| format!("{} {} m", m.t("Dicke", "Spessore", "Thickness", "Épaisseur"), n(d, 3));
    let mut rows = Vec::new();
    for (b, koerper) in alle(doc, book) {
        let a = &b.angabe;
        let an = strecken(doc, book, a);
        let (kennung, ort) = (b.kennung().text(), book.level_label(a.ebene, m.lang, false));
        let volumen = |t: Teil| koerper.iter().filter(|k| k.teil == t).map(Koerper::volumen).sum::<f64>();
        let mut zeile = |was: String, masse: String, stueck: usize, laenge: Option<f64>, flaeche: Option<f64>, volumen: Option<f64>| {
            let zelle = |v: Option<f64>, stellen: usize| v.map_or(leer(), |v| n(v, stellen));
            rows.push(vec![
                ort.clone(),
                was,
                masse,
                if stueck > 0 { stueck.to_string() } else { leer() },
                zelle(laenge, 2),
                zelle(flaeche, 2),
                zelle(volumen, 3),
                leer(),
            ]);
        };
        let art = match a.art {
            Art::Balkon => m.t("Balkon", "Balcone", "Balcony", "Balcon"),
            Art::Loggia => m.t("Loggia", "Loggia", "Loggia", "Loggia"),
            Art::Terrasse => m.t("Terrasse", "Terrazza", "Terrace", "Terrasse"),
        };
        let mut masse = dick(a.dicke);
        if let Some(g) = a.gefaelle {
            masse += &format!(" · {} {} %", m.t("Gefälle", "Pendenza", "Fall", "Pente"), n(g.prozent, 1));
        }
        zeile(format!("{art} {}", b.titel()), masse, 1, None, Some(a.flaeche()), Some(volumen(Teil::Platte)));
        let lagen = [
            (&a.abdichtung, Teil::Abdichtung, m.t("Abdichtung", "Impermeabilizzazione", "Waterproofing", "Étanchéité")),
            (&a.belag, Teil::Belag, m.t("Belag", "Pavimentazione", "Finish", "Revêtement")),
        ];
        for (lage, teil, was) in lagen {
            if let Some(Lage::Schicht { stoff, dicke }) = lage {
                let v = dicke.map(|_| volumen(teil));
                zeile(format!("{was} {kennung}"), format!("{stoff} · {}", dicke.map_or_else(offen, dick)), 0, None, Some(a.flaeche()), v);
            }
        }
        let laenge = a.gelaenderlaenge(&an);
        if let Some(hoch) = a.gelaender.as_ref().and_then(Gelaender::hoehe).filter(|_| laenge > 0.) {
            let was = m.t("Geländer", "Parapetto", "Railing", "Garde-corps");
            zeile(format!("{was} {kennung}"), format!("{} {} m", m.t("Höhe", "Altezza", "Height", "Hauteur"), n(hoch, 2)), 0, Some(laenge), None, None);
        }
        let wand = a.anschlusslaenge(&an);
        if wand > 0. {
            let was = m.t("Wandanschluss", "Attacco alla parete", "Wall connection", "Raccord au mur");
            let v = volumen(Teil::Anschluss);
            let masse = a.trennung.map_or(leer(), |t| {
                format!("{} {} m", m.t("Thermische Trennung", "Taglio termico", "Thermal break", "Rupture thermique"), n(t, 3))
            });
            zeile(format!("{was} {kennung}"), masse, 0, Some(wand), None, (v > 0.).then_some(v));
        }
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Balkone, Loggien und Terrassen", "Balconi, logge e terrazze", "Balconies, loggias and terraces", "Balcons, loggias et terrasses"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Maße", "Misure", "Dimensions", "Dimensions"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            String::new(),
        ],
        rows,
        info: s(
            "Flächen im Grundriss. Dicke der Betonplatte an der höchsten Stelle, das Volumen berücksichtigt das Gefälle. Geländer entlang der Plattenkante, ohne Kanten an Wänden. Volumen am Wandanschluss ist der Beton zwischen Wandaußenseite und Rohdecke, Randdämmung und Randputz sind dort abgezogen.",
            "Superfici in pianta. Spessore della soletta nel punto più alto, il volume tiene conto della pendenza. Parapetto lungo il bordo, senza i lati a parete. Il volume dell'attacco è il calcestruzzo tra facciata e solaio, isolamento e intonaco del bordo sono detratti.",
            "Plan areas. Slab thickness at the highest point, the volume accounts for the fall. Railing along the slab edge, without edges at walls. The connection volume is the concrete between facade and floor slab, edge insulation and render are deducted there.",
            "Surfaces en plan. Épaisseur de la dalle au point le plus haut, le volume tient compte de la pente. Garde-corps le long du bord, sans les côtés au mur. Le volume du raccord est le béton entre façade et plancher, l'isolation et l'enduit de rive y sont déduits.",
        ),
    })
}
