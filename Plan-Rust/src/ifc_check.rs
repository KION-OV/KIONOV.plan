//! Lesende IFC-Inventur. Kein geometrischer Import, keine Datenänderung.
use ifc_lite_core::{
    attribute_names_for_schema, declared_schema_bounded, entity_info_for_schema,
    is_subtype_of_for_schema, parse_entity, EntityScanner, Token,
};
use std::collections::{BTreeMap, HashMap, HashSet};
pub(crate) mod lesebericht;
pub(crate) mod referenz;

const MAX_ENTRIES: usize = 700_000;
const MAX_DEPTH: usize = 32;
#[derive(Clone, Debug)]
pub struct Inventory {
    pub schema: String,
    pub n: usize,
    pub objects: BTreeMap<String, String>,
    pub kinds: BTreeMap<String, usize>,
    pub warnings: Vec<String>,
    pub project: String,
}
/// Vergleicht nur Identität und Klasse. Eine abweichende Klasse zählt je
/// einmal auf beiden Seiten, unabhängig von der Anzahl der Geometrieänderungen.
pub fn compare(current: &Inventory, other: &Inventory) -> (usize, usize, usize) {
    let overlap = current
        .objects
        .iter()
        .filter(|(id, kind)| other.objects.get(*id) == Some(*kind))
        .count();
    (
        overlap,
        current.objects.len() - overlap,
        other.objects.len() - overlap,
    )
}
pub fn conflicts(a: &Inventory, b: &Inventory) -> usize {
    a.objects
        .iter()
        .filter(|(id, kind)| b.objects.get(*id).is_some_and(|k| k != *kind))
        .count()
}

// Vor dem rekursiven STEP-Parser prüfen. Jede öffnende Klammer zählt,
// auch bei typisierten Werten. Klammern im Text und in Kommentaren zählen nicht.
fn check_nesting(row: &[u8], id: u32) -> Result<(), String> {
    let mut i = 0;
    let mut depth = 0usize;
    let malformed = || format!("STEP-Eintrag #{id} ist unvollständig oder fehlerhaft geklammert.");
    while i < row.len() {
        match row[i] {
            quote @ (b'\'' | b'"') => {
                i += 1;
                loop {
                    if i >= row.len() {
                        return Err(malformed());
                    }
                    let c = row[i];
                    i += 1;
                    if c == quote {
                        if quote == b'\'' && row.get(i) == Some(&quote) {
                            i += 1;
                        } else {
                            break;
                        }
                    }
                }
            }
            b'/' if row.get(i + 1) == Some(&b'*') => {
                i += 2;
                let end = row[i..]
                    .windows(2)
                    .position(|w| w == b"*/")
                    .ok_or_else(malformed)?;
                i += end + 2;
            }
            b'(' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(format!("STEP-Eintrag #{id} ist zu tief verschachtelt. Maximal {MAX_DEPTH} Ebenen sind möglich."));
                }
                i += 1;
            }
            b')' => {
                depth = depth.checked_sub(1).ok_or_else(malformed)?;
                i += 1;
            }
            _ => i += 1,
        }
    }
    if depth != 0 {
        return Err(malformed());
    }
    Ok(())
}
fn scan(v: &[Token], refs: &mut HashSet<u32>) -> Result<(), String> {
    for t in v {
        match t {
            Token::EntityRef(id) => {
                refs.insert(*id);
                if refs.len() > MAX_ENTRIES {
                    return Err(
                        "Zu viele unterschiedliche STEP-Verweise für die lokale Inventur.".into(),
                    );
                }
            }
            Token::List(xs) | Token::TypedValue(_, xs) => scan(xs, refs)?,
            Token::UnrepresentableReal(_) => {
                return Err("Nicht darstellbare IFC-Koordinate.".into())
            }
            _ => {}
        }
    }
    Ok(())
}
fn text(v: Option<&Token>) -> String {
    if let Some(Token::String(raw)) = v {
        ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'"))
            .chars()
            .take(144)
            .collect()
    } else {
        String::new()
    }
}
pub fn read(data: &[u8]) -> Result<Inventory, String> {
    if data.len() > 64 * 1024 * 1024 {
        return Err("Die Inventur unterstützt IFC-Dateien bis 64 MiB.".into());
    }
    let schema = declared_schema_bounded(data).ok_or("Kein IFC-STEP-Dateikopf gefunden.")?;
    if ifc_lite_core::SchemaVersion::from_file_schema(&schema).is_none() {
        return Err(format!("Schema {schema} wird nicht unterstützt."));
    }
    if !data
        .windows(16)
        .rev()
        .take(4096)
        .any(|p| p.eq_ignore_ascii_case(b"END-ISO-10303-21"))
    {
        return Err("IFC-Dateiende fehlt.".into());
    }
    let mut inv = Inventory {
        schema: schema.clone(),
        n: 0,
        objects: BTreeMap::new(),
        kinds: BTreeMap::new(),
        warnings: vec![],
        project: String::new(),
    };
    let mut ids = HashSet::new();
    let mut guids = HashMap::new();
    let mut refs = HashSet::new();
    let mut it = EntityScanner::new(data);
    let mut projects = 0;
    let mut facts = referenz::Facts::default();
    while let Some((id, raw, a, b)) = it.next_entity() {
        if !ids.insert(id) {
            return Err(format!("Doppelte STEP-Kennung #{id}."));
        }
        if b - a > 4_000_000 || ids.len() > MAX_ENTRIES {
            return Err("Modell für die lokale Inventur zu groß.".into());
        }
        check_nesting(&data[a..b], id)?;
        let (nr, _, attrs) = parse_entity(&data[a..b])
            .map_err(|_| format!("STEP-Eintrag #{id} konnte nicht gelesen werden."))?;
        if nr != id {
            return Err("STEP-Kennung widersprüchlich.".into());
        }
        scan(&attrs, &mut refs)?;
        let ty = raw.to_ascii_uppercase();
        let k = entity_info_for_schema(&schema, &ty)
            .map(|p| p.name)
            .unwrap_or(&ty);
        let product = is_subtype_of_for_schema(&schema, k, "IfcProduct");
        if product || referenz::Facts::metadata(&ty) {
            facts.record(&schema, id, &ty, &attrs);
        }
        if inv.warnings.len() < 10 {
            match attribute_names_for_schema(&schema, k) {
                Some(arr) if arr.len() != attrs.len() => inv.warnings.push(format!(
                    "#{id} {k} · {} statt {} Attribute",
                    attrs.len(),
                    arr.len()
                )),
                None => inv
                    .warnings
                    .push(format!("#{id} · {k} ist in {schema} unbekannt.")),
                _ => {}
            }
        }
        if ty == "IFCPROJECT" {
            projects += 1;
            inv.project = text(attrs.get(2));
        }
        if is_subtype_of_for_schema(&schema, k, "IfcRoot") {
            let guid = text(attrs.first());
            let ok = guid.len() == 22
                && matches!(guid.as_bytes()[0], b'0'..=b'3')
                && guid
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c));
            if !ok {
                return Err(format!("STEP-Eintrag #{id} ({k}) hat keine gültige GlobalId. Erwartet werden 22 IFC-Zeichen mit 0 bis 3 am Anfang."));
            }
            if let Some(first) = guids.insert(guid.clone(), id) {
                return Err(format!("Doppelte GlobalId {guid} in den STEP-Einträgen #{first} und #{id}. Der Vergleich wäre mehrdeutig."));
            }
            if product {
                inv.objects.insert(guid, k.into());
            }
        }
        if product || ty == "IFCRELVOIDSELEMENT" || ty == "IFCRELFILLSELEMENT" {
            *inv.kinds.entry(ty).or_default() += 1;
        }
    }
    if projects != 1 {
        return Err(format!(
            "{projects} Projekte erkannt. Für den Vergleich wird genau eines erwartet."
        ));
    }
    if let Some(id) = refs.difference(&ids).next() {
        return Err(format!("IFC-Referenz #{id} fehlt."));
    }
    if let Err(msg) = facts.unit() {
        inv.warnings
            .insert(0, format!("{msg} Die 3D-Ansicht bleibt gesperrt."));
    }
    let missing = facts.missing().count();
    if let Some((id, class)) = facts.missing().next() {
        inv.warnings.push(if missing == 1 {
            format!("#{id} ({class}) hat keine Geometrie und wird nur in der Liste gezählt.")
        } else {
            format!("{missing} Bauteile ohne Geometrie werden nur in der Liste gezählt, darunter #{id} ({class}).")
        });
    }
    inv.n = ids.len();
    Ok(inv)
}
pub fn checked(
    doc: &crate::kern::Doc,
    book: &crate::detail::Book,
    meta: &crate::ausgabe::Meta,
) -> Result<(String, Inventory), String> {
    checked_schema(doc, book, meta, crate::ifc_schema::Schema::Ifc4)
}
/// IFC-09: schreibt im gewählten Schema und liest die Datei sofort zurück.
pub fn checked_schema(
    doc: &crate::kern::Doc,
    book: &crate::detail::Book,
    meta: &crate::ausgabe::Meta,
    schema: crate::ifc_schema::Schema,
) -> Result<(String, Inventory), String> {
    let s = crate::ifc::write_schema(doc, book, meta, schema)?;
    let inv = read(s.as_bytes())?;
    if !inv.warnings.is_empty() {
        return Err(inv.warnings.join(" · "));
    }
    if inv.objects.is_empty() {
        return Err("Keine IFC-Produkte mit eindeutiger GlobalId gefunden.".into());
    }
    Ok((s, inv))
}
#[cfg(test)]
mod tests {
    use super::*;
    const WALL: &str = "#2=IFCWALL('0000000000000000000002',$,'A',$,$,$,$,$,.NOTDEFINED.);";
    fn inventory(rows: &str) -> Result<Inventory, String> {
        let data = format!(
            "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('Test'),'2;1');
FILE_NAME('Test.ifc','2026-01-01T12:00:00',('Test'),('Test'),'Test','Test','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCPROJECT('0000000000000000000001',$,'Test',$,$,$,$,$,$);
{rows}
ENDSEC;
END-ISO-10303-21;"
        );
        read(data.as_bytes())
    }

    #[test]
    fn same_id_different_class_is_a_conflict() {
        let a = inventory(WALL).unwrap();
        let b = inventory(&WALL.replace("IFCWALL", "IFCSLAB")).unwrap();
        let c = inventory(&WALL.replace("0002'", "0003'")).unwrap();
        assert_eq!(compare(&a, &a), (1, 0, 0));
        assert_eq!(compare(&a, &b), (0, 1, 1));
        assert_eq!(conflicts(&a, &b), 1);
        assert_eq!(conflicts(&b, &a), 1);
        assert_eq!(compare(&a, &c), (0, 1, 1));
        assert_eq!(conflicts(&a, &c), 0);
    }

    #[test]
    fn ambiguous_and_invalid_global_ids_are_rejected() {
        let duplicate = inventory(&format!("{WALL}\n{}", WALL.replace("#2=", "#3="))).unwrap_err();
        assert!(
            duplicate.contains("Doppelte GlobalId")
                && duplicate.contains("#2")
                && duplicate.contains("#3")
        );
        for bad in [
            "$",
            "'kurz'",
            "'4000000000000000000002'",
            "'000000000000000000000!'",
        ] {
            let err = inventory(&WALL.replace("'0000000000000000000002'", bad)).unwrap_err();
            assert!(err.contains("GlobalId") && err.contains("#2"), "{err}");
        }
    }

    #[test]
    fn limit_nested_values_before_parsing() {
        let opens = "(".repeat(MAX_DEPTH + 1);
        let closes = ")".repeat(MAX_DEPTH + 1);
        let row = format!("#2=IFCCARTESIANPOINT({opens}0.{closes});");
        assert!(check_nesting(row.as_bytes(), 2)
            .unwrap_err()
            .contains("verschachtelt"));
        let quoted = format!("#2=TEST('L''espace {opens}',/* {closes} */(1.,2.));");
        check_nesting(quoted.as_bytes(), 2).unwrap();
        assert!(check_nesting(b"#2=TEST((1.);", 2).is_err());
        assert!(check_nesting(b"#2=TEST(/*", 2).is_err());
    }

    #[test]
    fn inventory_round_trip() {
        let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
        p.sample_stair();
        let (s, a) = checked(&p.doc, &p.book, &p.book.meta).unwrap();
        assert_eq!(a.schema, "IFC4");
        assert_eq!(a.kinds.get("IFCWALL"), Some(&23), "{:?}", a.kinds);
        assert_eq!(a.kinds["IFCBUILDINGSTOREY"], 2);
        assert_eq!(a.kinds["IFCDOOR"] + a.kinds["IFCWINDOW"], 23);
        assert!(a.kinds["IFCRELVOIDSELEMENT"] >= 23);
        assert_eq!(a.kinds["IFCRELFILLSELEMENT"], 23);
        assert!(read(&s.as_bytes()[..s.len() / 2]).is_err());
        p.switch_floor(1);
        let mut m = p.book.meta.clone();
        m.revision = "B".into();
        m.lang = 1;
        let (_, b) = checked(&p.doc, &p.book, &m).unwrap();
        assert_eq!(compare(&a, &b), (a.objects.len(), 0, 0));
    }
}
