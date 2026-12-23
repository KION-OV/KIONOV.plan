//! IFC-08 · Getrennter Lesebericht für IFC-Referenzen, vor allem IFC2x3.
//! Einheiten, Platzierungen, Hierarchie, gebundene Öffnungen und nicht
//! unterstützte Formen stehen in eigenen Abschnitten. Der Bericht liest nur
//! die Struktur. Geometrische Ausfälle trägt die 3D-Auswertung nach.
use super::referenz::{Facts, Unit};
use crate::ifc_schema::austausch::Austausch;
use ifc_lite_core::{
    declared_schema_bounded, entity_info_for_schema, is_subtype_of_for_schema, parse_entity,
    EntityScanner, Token,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Mehr Zeilen je Abschnitt zeigt die Oberfläche nicht an.
pub const ZEILEN: usize = 14;

#[derive(Clone, Debug)]
pub struct Lesebericht {
    pub schema: String,
    pub laenge: Result<Unit, String>,
    pub einheiten: Vec<String>,
    pub platzierungen: Vec<String>,
    /// Anzahl der verketteten IfcLocalPlacement je Produkt.
    pub tiefe: BTreeMap<u32, usize>,
    pub hierarchie: Vec<String>,
    pub oeffnungen: Vec<String>,
    /// Bauteil, Öffnung und füllende Bauteile.
    pub gebunden: Vec<(u32, u32, Vec<u32>)>,
    pub nicht_unterstuetzt: Vec<String>,
    /// IFC-09: Georeferenz, Typbezüge, GlobalIds und Abdeckung je Schema.
    pub austausch: Austausch,
    formen: HashMap<u32, String>,
}

#[derive(Default)]
struct Produkt {
    class: &'static str,
    name: String,
    placement: Option<u32>,
    shape: Option<u32>,
}

pub(crate) fn reference(t: Option<&Token>) -> Option<u32> {
    match t {
        Some(Token::EntityRef(id)) => Some(*id),
        _ => None,
    }
}
pub(crate) fn references(t: Option<&Token>) -> Vec<u32> {
    match t {
        Some(Token::List(xs)) => xs.iter().filter_map(|x| reference(Some(x))).collect(),
        _ => Vec::new(),
    }
}
fn text(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(raw)) => {
            ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'"))
                .chars()
                .filter(|c| !c.is_control())
                .take(64)
                .collect()
        }
        Some(Token::Enum(raw)) => String::from_utf8_lossy(raw).into_owned(),
        _ => String::new(),
    }
}
pub(crate) fn number(t: Option<&Token>) -> Option<f64> {
    match t? {
        Token::Float(v) => Some(*v),
        Token::Integer(v) => Some(*v as f64),
        Token::TypedValue(_, inner) => number(inner.first()),
        _ => None,
    }
}
fn typ(kind: &str) -> String {
    match kind {
        "LENGTHUNIT" => "Länge".into(),
        "AREAUNIT" => "Fläche".into(),
        "VOLUMEUNIT" => "Volumen".into(),
        "PLANEANGLEUNIT" => "Winkel".into(),
        "TIMEUNIT" => "Zeit".into(),
        "MASSUNIT" => "Masse".into(),
        "THERMODYNAMICTEMPERATUREUNIT" => "Temperatur".into(),
        other => other.to_ascii_lowercase(),
    }
}
fn zahl(v: f64) -> String {
    let s = format!("{v}");
    s.replace('.', ",")
}

enum Einheit {
    Si { kind: String, prefix: String, name: String },
    Umrechnung { kind: String, name: String, measure: Option<u32> },
    Andere { class: &'static str, kind: String },
}

impl Lesebericht {
    /// Liest den Bericht aus derselben STEP-Datei wie die Inventur. Ein
    /// unlesbarer Eintrag wird genannt, ohne die übrigen Abschnitte zu verwerfen.
    pub fn lesen(data: &[u8]) -> Self {
        let schema = declared_schema_bounded(data).unwrap_or_default();
        let mut bericht = Lesebericht {
            schema: schema.clone(),
            laenge: Err("Längeneinheit nicht gelesen.".into()),
            einheiten: Vec::new(),
            platzierungen: Vec::new(),
            tiefe: BTreeMap::new(),
            hierarchie: Vec::new(),
            oeffnungen: Vec::new(),
            gebunden: Vec::new(),
            nicht_unterstuetzt: Vec::new(),
            austausch: Austausch::lesen(data),
            formen: HashMap::new(),
        };
        let mut facts = Facts::default();
        let mut classes = HashMap::<u32, &'static str>::new();
        let mut produkte = BTreeMap::<u32, Produkt>::new();
        let mut lokal = HashMap::<u32, Option<u32>>::new();
        let mut raster = BTreeSet::<u32>::new();
        let mut shapes = HashMap::<u32, Vec<u32>>::new();
        let mut reps = HashMap::<u32, (String, String, Vec<u32>)>::new();
        let mut einheiten = HashMap::<u32, Einheit>::new();
        let mut masse = HashMap::<u32, (Option<f64>, Option<u32>)>::new();
        let mut zuordnung = Vec::<u32>::new();
        // Nur die vom Projekt referenzierte Zuordnung zählt.
        let mut zuweisungen = HashMap::<u32, Vec<u32>>::new();
        let mut projekt = None;
        let mut teile = Vec::<(u32, Vec<u32>)>::new();
        let mut enthalten = Vec::<(u32, Vec<u32>)>::new();
        let mut voids = Vec::<(u32, u32)>::new();
        let mut fills = Vec::<(u32, u32)>::new();
        let mut scanner = EntityScanner::new(data);
        while let Some((id, raw, a, b)) = scanner.next_entity() {
            let Some(info) = entity_info_for_schema(&schema, &raw.to_ascii_uppercase()) else {
                continue;
            };
            let class = info.name;
            classes.insert(id, class);
            let product = is_subtype_of_for_schema(&schema, class, "IfcProduct");
            let relevant = product
                || Facts::metadata(class)
                || matches!(
                    class,
                    "IFCLOCALPLACEMENT"
                        | "IFCGRIDPLACEMENT"
                        | "IFCPRODUCTDEFINITIONSHAPE"
                        | "IFCSHAPEREPRESENTATION"
                        | "IFCRELCONTAINEDINSPATIALSTRUCTURE"
                        | "IFCRELVOIDSELEMENT"
                        | "IFCRELFILLSELEMENT"
                        | "IFCDERIVEDUNIT"
                        | "IFCMONETARYUNIT"
                );
            if !relevant {
                continue;
            }
            let Ok((_, _, t)) = parse_entity(&data[a..b]) else {
                bericht
                    .nicht_unterstuetzt
                    .push(format!("#{id} {class} · STEP-Eintrag unlesbar"));
                continue;
            };
            if product || Facts::metadata(class) {
                facts.record(&schema, id, class, &t);
            }
            match class {
                "IFCPROJECT" => {
                    projekt = Some(id);
                    if let Some(units) = reference(t.get(8)) {
                        zuordnung.push(units);
                    }
                }
                "IFCUNITASSIGNMENT" => {
                    zuweisungen.insert(id, references(t.first()));
                }
                "IFCSIUNIT" => {
                    einheiten.insert(
                        id,
                        Einheit::Si {
                            kind: text(t.get(1)),
                            prefix: text(t.get(2)),
                            name: text(t.get(3)),
                        },
                    );
                }
                "IFCCONVERSIONBASEDUNIT" | "IFCCONVERSIONBASEDUNITWITHOFFSET" => {
                    einheiten.insert(
                        id,
                        Einheit::Umrechnung {
                            kind: text(t.get(1)),
                            name: text(t.get(2)),
                            measure: reference(t.get(3)),
                        },
                    );
                }
                "IFCCONTEXTDEPENDENTUNIT" | "IFCDERIVEDUNIT" | "IFCMONETARYUNIT" => {
                    let kind = match class {
                        "IFCDERIVEDUNIT" => text(t.get(1)),
                        "IFCMONETARYUNIT" => format!("Währung {}", text(t.first())),
                        _ => text(t.get(1)),
                    };
                    einheiten.insert(id, Einheit::Andere { class, kind });
                }
                "IFCMEASUREWITHUNIT" => {
                    masse.insert(id, (number(t.first()), reference(t.get(1))));
                }
                "IFCLOCALPLACEMENT" => {
                    lokal.insert(id, reference(t.first()));
                }
                "IFCGRIDPLACEMENT" => {
                    raster.insert(id);
                }
                "IFCPRODUCTDEFINITIONSHAPE" => {
                    shapes.insert(id, references(t.get(2)));
                }
                "IFCSHAPEREPRESENTATION" => {
                    reps.insert(id, (text(t.get(1)), text(t.get(2)), references(t.get(3))));
                }
                "IFCRELAGGREGATES" | "IFCRELNESTS" => {
                    if let Some(whole) = reference(t.get(4)) {
                        teile.push((whole, references(t.get(5))));
                    }
                }
                "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                    if let Some(structure) = reference(t.get(5)) {
                        enthalten.push((structure, references(t.get(4))));
                    }
                }
                "IFCRELVOIDSELEMENT" => {
                    if let (Some(host), Some(hole)) = (reference(t.get(4)), reference(t.get(5))) {
                        voids.push((host, hole));
                    } else {
                        bericht
                            .nicht_unterstuetzt
                            .push(format!("#{id} IFCRELVOIDSELEMENT · Bezug unvollständig"));
                    }
                }
                "IFCRELFILLSELEMENT" => {
                    if let (Some(hole), Some(fill)) = (reference(t.get(4)), reference(t.get(5))) {
                        fills.push((hole, fill));
                    } else {
                        bericht
                            .nicht_unterstuetzt
                            .push(format!("#{id} IFCRELFILLSELEMENT · Bezug unvollständig"));
                    }
                }
                _ if product => {
                    produkte.insert(
                        id,
                        Produkt {
                            class,
                            name: text(t.get(2)),
                            placement: reference(t.get(5)),
                            shape: reference(t.get(6)),
                        },
                    );
                }
                _ => {}
            }
        }
        bericht.laenge = facts.unit();

        // Einheiten
        match &bericht.laenge {
            Ok(u) => bericht.einheiten.push(format!(
                "Länge für 3D: {} · 1 {} = {} m",
                u.label,
                u.label,
                zahl(u.metres)
            )),
            Err(e) => bericht.einheiten.push(format!("Länge für 3D: {e}")),
        }
        let projektliste: Vec<u32> = zuordnung
            .iter()
            .filter_map(|z| zuweisungen.get(z))
            .flatten()
            .copied()
            .collect();
        for u in &projektliste {
            let line = match einheiten.get(u) {
                Some(Einheit::Si { kind, prefix, name }) => {
                    format!("{}: {}{} (#{u} SI)", typ(kind), prefix, name)
                }
                Some(Einheit::Umrechnung {
                    kind,
                    name,
                    measure,
                }) => {
                    let factor = measure.and_then(|m| masse.get(&m)).map_or_else(
                        || "ohne lesbaren Faktor".to_string(),
                        |(value, base)| {
                            let base = match base.and_then(|b| einheiten.get(&b)) {
                                Some(Einheit::Si { prefix, name, .. }) => format!("{prefix}{name}"),
                                _ => "unbekannte Basis".into(),
                            };
                            match value {
                                Some(v) => format!("= {} {base}", zahl(*v)),
                                None => format!("ohne lesbaren Wert in {base}"),
                            }
                        },
                    );
                    format!("{}: {name} {factor} (#{u} Umrechnung)", typ(kind))
                }
                Some(Einheit::Andere { class, kind }) => {
                    format!("{}: {class} (#{u})", typ(kind))
                }
                None => format!("#{u} · Einheit fehlt oder ist unbekannt"),
            };
            bericht.einheiten.push(line);
        }
        if projekt.is_none() {
            bericht.einheiten.push("Kein IfcProject gefunden.".into());
        }

        // Platzierungen
        let mut tiefste = 0;
        let mut absolut = Vec::new();
        for (&id, p) in &produkte {
            let Some(start) = p.placement else { continue };
            if raster.contains(&start) {
                bericht.nicht_unterstuetzt.push(format!(
                    "#{id} {} · IfcGridPlacement #{start} wird nicht ausgewertet",
                    p.class
                ));
                continue;
            }
            let mut chain = vec![start];
            let mut seen = HashSet::from([start]);
            let mut fehler = None;
            let mut current = start;
            loop {
                match lokal.get(&current) {
                    Some(Some(parent)) => {
                        if !seen.insert(*parent) {
                            fehler = Some(format!("Kreisbezug bei #{parent}"));
                            break;
                        }
                        if raster.contains(parent) {
                            fehler = Some(format!("Rasterbezug #{parent}"));
                            break;
                        }
                        chain.push(*parent);
                        current = *parent;
                    }
                    Some(None) => break,
                    None => {
                        fehler = Some(format!("Platzierung #{current} fehlt"));
                        break;
                    }
                }
            }
            if let Some(f) = fehler {
                bericht
                    .nicht_unterstuetzt
                    .push(format!("#{id} {} · {f}", p.class));
                continue;
            }
            tiefste = tiefste.max(chain.len());
            bericht.tiefe.insert(id, chain.len());
            if chain.len() == 1 && !is_subtype_of_for_schema(&schema, p.class, "IfcSite") {
                absolut.push(id);
            }
        }
        bericht.platzierungen.push(format!(
            "{} lokale Platzierungen · {} Produkte · größte Verschachtelung {} Ebenen",
            lokal.len(),
            bericht.tiefe.len(),
            tiefste
        ));
        // Erwarteter Bezug: Behälter, Ganzes, Wirtsbauteil oder Öffnung.
        let mut erlaubt = HashMap::<u32, Vec<u32>>::new();
        let place = |id: &u32| produkte.get(id).and_then(|p| p.placement);
        for (whole, parts) in &teile {
            for part in parts {
                erlaubt.entry(*part).or_default().extend(place(whole));
            }
        }
        for (structure, elements) in &enthalten {
            for e in elements {
                erlaubt.entry(*e).or_default().extend(place(structure));
            }
        }
        for (host, hole) in &voids {
            erlaubt.entry(*hole).or_default().extend(place(host));
        }
        for (hole, fill) in &fills {
            erlaubt.entry(*fill).or_default().extend(place(hole));
        }
        for (&id, depth) in &bericht.tiefe {
            let p = &produkte[&id];
            let parent = p.placement.and_then(|pl| lokal.get(&pl).copied().flatten());
            let chain = {
                let mut v = vec![p.placement.unwrap_or_default()];
                while let Some(Some(next)) = v.last().and_then(|c| lokal.get(c)) {
                    v.push(*next);
                }
                v.iter()
                    .map(|c| format!("#{c}"))
                    .collect::<Vec<_>>()
                    .join(" → ")
            };
            let mut line = format!("#{id} {} {} · {depth} Ebenen {chain}", p.class, p.name);
            if let (Some(parent), Some(ok)) = (parent, erlaubt.get(&id)) {
                if !ok.is_empty() && !ok.contains(&parent) {
                    line.push_str(&format!(
                        " · Bezug #{parent} weicht von der Struktur ab (#{})",
                        ok[0]
                    ));
                }
            }
            bericht.platzierungen.push(line);
        }
        for id in absolut {
            bericht.platzierungen.push(format!(
                "#{id} {} ist absolut platziert, nicht relativ zur Raumstruktur",
                produkte[&id].class
            ));
        }

        // Hierarchie
        let mut kinder = BTreeMap::<u32, Vec<(u32, bool)>>::new();
        for (whole, parts) in &teile {
            kinder
                .entry(*whole)
                .or_default()
                .extend(parts.iter().map(|p| (*p, false)));
        }
        for (structure, elements) in &enthalten {
            kinder
                .entry(*structure)
                .or_default()
                .extend(elements.iter().map(|e| (*e, true)));
        }
        let mut erreicht = HashSet::new();
        if let Some(root) = projekt {
            let mut stack = vec![(root, 0usize, false)];
            while let Some((id, depth, contained)) = stack.pop() {
                if !erreicht.insert(id) {
                    bericht
                        .hierarchie
                        .push(format!("{}#{id} mehrfach zugeordnet", "  ".repeat(depth)));
                    continue;
                }
                let class = classes.get(&id).copied().unwrap_or("unbekannt");
                let name = produkte.get(&id).map(|p| p.name.as_str()).unwrap_or("");
                let mark = if contained { "enthält " } else { "" };
                bericht.hierarchie.push(format!(
                    "{}{mark}#{id} {class} {name}",
                    "  ".repeat(depth)
                ));
                if let Some(list) = kinder.get(&id) {
                    for &(child, c) in list.iter().rev() {
                        stack.push((child, depth + 1, c));
                    }
                }
            }
        }
        let hole_ids: HashSet<u32> = voids.iter().map(|v| v.1).collect();
        for (&id, p) in &produkte {
            if erreicht.contains(&id) || hole_ids.contains(&id) {
                continue;
            }
            if is_subtype_of_for_schema(&schema, p.class, "IfcFeatureElementSubtraction") {
                continue;
            }
            bericht.hierarchie.push(format!(
                "Ohne Zuordnung zum Projekt: #{id} {} {}",
                p.class, p.name
            ));
        }

        // Öffnungen
        let mut fuellung = BTreeMap::<u32, Vec<u32>>::new();
        for (hole, fill) in &fills {
            fuellung.entry(*hole).or_default().push(*fill);
        }
        let name = |id: &u32| {
            produkte.get(id).map_or_else(
                || format!("#{id} fehlt"),
                |p| format!("#{id} {} {}", p.class, p.name),
            )
        };
        for (host, hole) in &voids {
            let filler = fuellung.get(hole).cloned().unwrap_or_default();
            let tail = if filler.is_empty() {
                "ohne Füllung".to_string()
            } else {
                format!(
                    "gefüllt mit {}",
                    filler.iter().map(&name).collect::<Vec<_>>().join(", ")
                )
            };
            bericht
                .oeffnungen
                .push(format!("{} ← Öffnung {} · {tail}", name(host), name(hole)));
            bericht.gebunden.push((*host, *hole, filler));
        }
        for (hole, list) in &fuellung {
            if !hole_ids.contains(hole) {
                for f in list {
                    bericht.oeffnungen.push(format!(
                        "{} füllt Öffnung #{hole} ohne Wirtsbauteil",
                        name(f)
                    ));
                }
            }
        }
        for (&id, p) in &produkte {
            if is_subtype_of_for_schema(&schema, p.class, "IfcFeatureElementSubtraction")
                && !hole_ids.contains(&id)
            {
                bericht
                    .oeffnungen
                    .push(format!("Öffnung {} ohne Wirtsbauteil", name(&id)));
            }
        }
        if bericht.oeffnungen.is_empty() {
            bericht.oeffnungen.push("Keine Öffnungsbezüge.".into());
        }

        // Formen je Produkt für die spätere Zuordnung geometrischer Ausfälle.
        for (&id, p) in &produkte {
            let Some(shape) = p.shape else { continue };
            let forms: Vec<String> = shapes
                .get(&shape)
                .into_iter()
                .flatten()
                .filter_map(|r| reps.get(r))
                .filter(|(ident, _, _)| ident.eq_ignore_ascii_case("Body") || ident.is_empty())
                .map(|(_, kind, items)| {
                    let items: Vec<&str> = items
                        .iter()
                        .map(|i| classes.get(i).copied().unwrap_or("unbekannt"))
                        .collect();
                    format!("{} ({kind})", items.join(", "))
                })
                .collect();
            if !forms.is_empty() {
                bericht.formen.insert(id, forms.join("; "));
            }
        }
        bericht
    }

    /// Von der Geometrieauswertung gemeldeter Ausfall eines Produkts.
    pub fn nicht_darstellbar(&mut self, step: u32, class: &str, grund: &str) {
        let form = self
            .formen
            .get(&step)
            .map(|f| format!(" · Form {f}"))
            .unwrap_or_default();
        self.nicht_unterstuetzt
            .push(format!("#{step} {class}{form} · {grund}"));
    }

    pub fn abschnitte(&self) -> [(&'static str, &[String]); 5] {
        [
            ("Einheiten", &self.einheiten),
            ("Platzierungen", &self.platzierungen),
            ("Hierarchie", &self.hierarchie),
            ("Öffnungen", &self.oeffnungen),
            ("Nicht unterstützt", &self.nicht_unterstuetzt),
        ]
    }
}
