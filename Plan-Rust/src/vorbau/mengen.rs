//! Mengen je Bauteil mit dauerhafter Kennung, Einheit und Baustoff, dazu Lage
//! und Last für das Tragwerk. Preise und Bemessung entstehen nicht hier.
use super::*;
use crate::ausgabe::Meta;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Position {
    Dachflaeche,
    Glas,
    Rahmen,
    Sprossen,
    Randprofil,
    Lueftung,
    Sonnenschutz,
    Zugstangen,
    Rinne,
    Fallrohr,
    Regenflaeche,
    Giebelglas,
    Giebelrahmen,
    Wandglas,
    Wandrahmen,
    Platte,
    Plattenbeton,
    Raumflaeche,
    Luftvolumen,
}
impl Position {
    fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Dachflaeche => m.t("Dachfläche", "Superficie di copertura", "Roof area", "Surface de toiture"),
            Self::Glas => m.t("Glas im Dach", "Vetro in copertura", "Roof glazing", "Vitrage de toiture"),
            Self::Rahmen => {
                m.t("Rahmen und Sprossen", "Telaio e traversi", "Frame and glazing bars", "Cadre et petits bois")
            }
            Self::Sprossen => m.t("Sprossen, Länge", "Traversi, lunghezza", "Glazing bars, length", "Petits bois, longueur"),
            Self::Randprofil => m.t("Randprofil", "Profilo perimetrale", "Edge profile", "Profil de rive"),
            Self::Lueftung => m.t("Lüftungsflügel", "Ante di ventilazione", "Vent sashes", "Ouvrants de ventilation"),
            Self::Sonnenschutz => m.t("Sonnenschutz", "Schermatura solare", "Solar shading", "Protection solaire"),
            Self::Zugstangen => m.t("Zugstangen", "Tiranti", "Tie rods", "Tirants"),
            Self::Rinne => m.t("Rinne", "Grondaia", "Gutter", "Gouttière"),
            Self::Fallrohr => m.t("Fallrohr", "Pluviale", "Downpipe", "Descente pluviale"),
            Self::Regenflaeche => m.t("Regenfläche", "Superficie piovana", "Rainfall area", "Surface pluviale"),
            Self::Giebelglas => m.t("Glas in den Giebeln", "Vetro nei timpani", "Gable glazing", "Vitrage des pignons"),
            Self::Giebelrahmen => m.t("Rahmen der Giebel", "Telaio dei timpani", "Gable frames", "Cadres des pignons"),
            Self::Wandglas => m.t("Glas in den Wänden", "Vetro nelle pareti", "Wall glazing", "Vitrage des murs"),
            Self::Wandrahmen => m.t("Rahmen der Wände", "Telaio delle pareti", "Wall frames", "Cadres des murs"),
            Self::Platte => m.t("Bodenplatte", "Platea", "Floor slab", "Dalle"),
            Self::Plattenbeton => m.t("Bodenplatte, Volumen", "Platea, volume", "Floor slab, volume", "Dalle, volume"),
            Self::Raumflaeche => m.t("Raumfläche", "Superficie del locale", "Room area", "Surface de la pièce"),
            Self::Luftvolumen => m.t("Raumvolumen", "Volume del locale", "Room volume", "Volume de la pièce"),
        }
    }
    pub fn einheit(self) -> &'static str {
        match self {
            Self::Sprossen | Self::Randprofil | Self::Rinne | Self::Fallrohr => "m",
            Self::Lueftung | Self::Zugstangen => "Stk",
            Self::Plattenbeton | Self::Luftvolumen => "m³",
            _ => "m²",
        }
    }
}

/// Baustoff einer Position. Was nicht festgelegt ist, bleibt offen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stoff {
    Bekannt(Eindeckung),
    Offen,
    /// Rechengröße ohne Baustoff.
    Ohne,
}
impl Stoff {
    fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Bekannt(Eindeckung::Glas) => m.t("Glas", "Vetro", "Glass", "Verre"),
            Self::Bekannt(Eindeckung::Blech) => m.t("Blech", "Lamiera", "Sheet metal", "Tôle"),
            Self::Bekannt(Eindeckung::Holz) => m.t("Holz", "Legno", "Timber", "Bois"),
            Self::Bekannt(Eindeckung::Beton) => m.t("Beton", "Calcestruzzo", "Concrete", "Béton"),
            Self::Offen => m.t("offen", "da definire", "open", "à définir"),
            Self::Ohne => "–",
        }
    }
}

/// Eine Menge eines Bauteils.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Posten {
    /// Dauerhafte Kennung des Bauteils.
    pub id: String,
    pub bauteil: String,
    pub position: Position,
    pub menge: f64,
    pub stoff: Stoff,
}

fn glasposten(g: &Glasmengen) -> Vec<(Position, f64, Stoff)> {
    let mut out = vec![
        (Position::Glas, g.glas, Stoff::Bekannt(Eindeckung::Glas)),
        (Position::Rahmen, g.rahmen, Stoff::Offen),
        (Position::Sprossen, g.sprossen, Stoff::Offen),
        (Position::Randprofil, g.randprofil, Stoff::Offen),
        (Position::Lueftung, g.fluegel as f64, Stoff::Offen),
        (Position::Sonnenschutz, g.behang, Stoff::Offen),
    ];
    out.retain(|p| p.1 > 0.);
    out
}

/// Alle Mengen der gültigen Vorbauten, dazu Glasdächer und Lichtbänder im
/// Dach. Wände, Fenster und Stützen stehen wie bisher auch in ihren eigenen
/// Listen.
pub(crate) fn posten(doc: &Doc, book: &Book) -> Vec<Posten> {
    let mut out = Vec::new();
    let mut dazu = |id: &str, name: &str, liste: Vec<(Position, f64, Stoff)>| {
        out.extend(liste.into_iter().map(|(position, menge, stoff)| Posten {
            id: id.into(),
            bauteil: name.into(),
            position,
            menge,
            stoff,
        }));
    };
    let stand = if book.vorbauten.is_empty() { Vec::new() } else { auswerten(doc, book) };
    for s in stand.iter().filter(|s| s.gueltig()) {
        let Some(w) = s.werte else { continue };
        let (stoff, entwaesserung) = match s.art {
            Art::Vordach => {
                let Some(v) = book.vorbauten.vordach(&s.id) else { continue };
                (v.eindeckung, v.entwaesserung)
            }
            Art::Wintergarten => {
                let Some(v) = book.vorbauten.wintergarten(&s.id) else { continue };
                (Eindeckung::Glas, v.entwaesserung)
            }
        };
        let mut liste = vec![(Position::Dachflaeche, w.dach, Stoff::Bekannt(stoff))];
        liste.extend(w.glas.iter().flat_map(glasposten));
        if let Some(Tragart::Abgehaengt { stangen, .. }) = book.vorbauten.vordach(&s.id).map(|v| &v.tragart) {
            liste.push((Position::Zugstangen, *stangen as f64, Stoff::Offen));
        }
        if let Some(e) = entwaesserung.filter(|e| e.art == Traufart::Rinne) {
            liste.push((Position::Rinne, w.breite, Stoff::Offen));
            if e.fallrohr.is_some() {
                liste.push((Position::Fallrohr, w.vorn, Stoff::Offen));
            }
        }
        liste.push((Position::Regenflaeche, w.regen, Stoff::Ohne));
        if let Some(r) = w.raum {
            let glas = Stoff::Bekannt(Eindeckung::Glas);
            let beton = Stoff::Bekannt(Eindeckung::Beton);
            let platte = book.vorbauten.wintergarten(&s.id).map(|x| x.platte.as_str());
            let dicke = book.volumes.bodies.iter().find(|b| Some(b.id.as_str()) == platte).map_or(0., |b| b.depth);
            liste.extend([
                (Position::Giebelglas, 2. * r.giebelglas, glas),
                (Position::Giebelrahmen, 2. * (r.giebel - r.giebelglas), Stoff::Offen),
                (Position::Wandglas, r.wandglas, glas),
                (Position::Wandrahmen, r.wandrahmen, Stoff::Offen),
                (Position::Platte, r.platte, beton),
                (Position::Plattenbeton, r.platte * dicke, beton),
                (Position::Raumflaeche, r.flaeche, Stoff::Ohne),
                (Position::Luftvolumen, r.volumen, Stoff::Ohne),
            ]);
        }
        dazu(&s.id, &s.name, liste);
    }
    if book.dacheinbauten.liste.iter().any(|e| e.verglasung.is_some()) {
        for s in crate::dacheinbau::auswerten(book) {
            if let Some(g) = s.glas() {
                let mut liste = vec![(Position::Dachflaeche, g.flaeche, Stoff::Bekannt(Eindeckung::Glas))];
                liste.extend(glasposten(&g));
                dazu(&s.einbau.id, &s.einbau.name, liste);
            }
        }
    }
    out
}

/// Mengentabelle in der Sprache des Blatts.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let liste = posten(doc, book);
    let ungueltig: Vec<String> = if book.vorbauten.is_empty() {
        Vec::new()
    } else {
        auswerten(doc, book).into_iter().filter(|s| !s.gueltig()).map(|s| s.name).collect()
    };
    if liste.is_empty() && ungueltig.is_empty() {
        return None;
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let punkt = |t: String| if m.lang == 2 { t.replace(',', ".") } else { t };
    let mut rows: Vec<Vec<String>> = liste
        .iter()
        .map(|p| {
            let stellen = if p.position.einheit() == "Stk" { 0 } else { 3 };
            vec![
                p.id.clone(),
                p.bauteil.clone(),
                p.position.titel(m).into(),
                punkt(zahl(p.menge, stellen)),
                if p.position.einheit() == "Stk" { s("Stk", "pz", "pcs", "pce") } else { p.position.einheit().into() },
                p.stoff.titel(m).into(),
                String::new(),
            ]
        })
        .collect();
    let hinweis = s(
        "passt nicht zum Plan, ohne Mengen",
        "non corrisponde alla pianta, senza quantità",
        "does not fit the plan, no quantities",
        "ne correspond pas au plan, sans quantités",
    );
    rows.extend(ungueltig.into_iter().map(|name| {
        let mut zeile = vec!["–".to_owned(); 7];
        zeile[1] = name;
        zeile[6] = hinweis.clone();
        zeile
    }));
    Some(crate::mengen::Table {
        title: s(
            "Vordächer, Wintergärten und Glasdächer",
            "Pensiline, giardini d’inverno e coperture vetrate",
            "Canopies, conservatories and glazed roofs",
            "Auvents, vérandas et toitures vitrées",
        ),
        columns: vec![
            s("Kennung", "Codice", "Identifier", "Identifiant"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Position", "Voce", "Item", "Poste"),
            s("Menge", "Quantità", "Quantity", "Quantité"),
            s("Einheit", "Unità", "Unit", "Unité"),
            s("Baustoff", "Materiale", "Material", "Matériau"),
            s("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: s(
            "Dachflächen in der Neigung gemessen. Wände, Fenster und Stützen stehen zusätzlich in ihren eigenen Listen. Kein Nachweis.",
            "Superfici di copertura misurate in pendenza. Pareti, finestre e pilastri figurano anche nei rispettivi elenchi. Nessuna verifica.",
            "Roof areas measured along the slope. Walls, windows and columns also appear in their own lists. No verification.",
            "Surfaces de toiture mesurées selon la pente. Murs, fenêtres et poteaux figurent aussi dans leurs propres listes. Aucune vérification.",
        ),
    })
}

/// Lage und Last für den Tragwerkslauf. Er rechnet diese Bauteile noch nicht
/// mit und nennt sie deshalb mit allem, was für den Ansatz nötig ist.
pub(crate) fn lasten(doc: &Doc, book: &Book) -> Vec<String> {
    if book.vorbauten.is_empty() {
        return Vec::new();
    }
    auswerten(doc, book)
        .iter()
        .map(|s| {
            let Some(w) = s.werte.filter(|_| s.gueltig()) else {
                return format!("{} passt nicht zum Plan. Unter „Vordächer und Wintergärten“ berichtigen.", s.name);
            };
            let v = &book.vorbauten;
            let last = match s.art {
                Art::Vordach => v.vordach(&s.id).and_then(|x| x.eigenlast.as_ref()),
                Art::Wintergarten => v.wintergarten(&s.id).and_then(|x| x.eigenlast.as_ref()),
            };
            let last = match last {
                Some(l) => format!(
                    "Eigenlast {} kN/m² auf {} m² Dachfläche, zusammen {} kN (Quelle: {})",
                    komma(l.wert),
                    zahl(w.dach, 2),
                    zahl(l.wert * w.dach, 2),
                    l.beleg.text()
                ),
                None => "Eigenlast noch offen".into(),
            };
            let halt = v.vordach(&s.id).map_or("Glasdach auf Hauswand und Vorderwand".into(), |x| x.tragart.titel());
            format!(
                "{} an Wand {}, Anschluss {} m über dem Fußboden, {} × {} m im Grundriss. {halt}. {last}.",
                s.name,
                s.wand,
                zahl(w.anschluss, 2),
                zahl(w.breite, 2),
                zahl(w.tiefe, 2)
            )
        })
        .collect()
}
