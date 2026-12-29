//! KOD-04 · Bezeichnungen und Zuordnung von IFC-Klassen und Eigenschaften.
use super::super::modell::Value;
use crate::{detail::material::System, fachmodelle::Fachmodell};

pub(super) fn oder_leer(t: &str) -> String {
    if t.is_empty() {
        "ohne Angabe".into()
    } else {
        format!("„{t}“")
    }
}
pub(super) fn dezimal(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
/// Länge in m als mm, höchstens zwei Nachkommastellen.
pub(super) fn millimeter(v: f64, vorzeichen: bool) -> String {
    let mm = (v * 100_000.).round() / 100. + 0.;
    let t = if vorzeichen && mm != 0. {
        format!("{mm:+}")
    } else {
        format!("{mm}")
    };
    format!("{} mm", t.replace('.', ",").replace('-', "−"))
}
pub(super) fn wert(schluessel: &str, v: Option<&Value>) -> String {
    match v {
        None => "ohne Angabe".into(),
        Some(Value::Length(l)) => millimeter(*l, false),
        Some(Value::Number(n)) if schluessel.ends_with("Area") => format!("{} m²", dezimal(*n, 2)),
        Some(Value::Number(n)) if schluessel.ends_with("Volume") => format!("{} m³", dezimal(*n, 3)),
        Some(Value::Number(n)) => format!("{}", (n * 1e5).round() / 1e5).replace('.', ","),
        Some(Value::Text(t)) if t == "T" => "ja".into(),
        Some(Value::Text(t)) if t == "F" => "nein".into(),
        Some(Value::Text(t)) if t == "PlannedUnverified" => oder_leer("geplant, nicht nachgewiesen"),
        Some(Value::Text(t)) if schluessel == "KIONOV.CoreMaterial" => {
            let kern = System::ALL.iter().find(|s| s.code() == t);
            oder_leer(kern.map_or(t.as_str(), |s| s.name()))
        }
        Some(Value::Text(t)) => oder_leer(t),
    }
}
/// Abgeleitete Maße. Sie gehören zur Geometrie, sobald diese anders ist.
pub(super) fn ist_mass(schluessel: &str) -> bool {
    [
        "Area", "Volume", "Length", "Height", "Width", "Depth", "Thickness", "Perimeter", "Elevation", "Rotation",
    ]
    .iter()
    .any(|e| schluessel.ends_with(e))
}

/// Angaben aus dem eigenen Export, die den Aufbau und damit den Typ beschreiben.
pub(super) const TYPWERTE: [&str; 16] = [
    "KIONOV.ConstructionType",
    "KIONOV.ConstructionName",
    "KIONOV.AssemblyOverride",
    "KIONOV.CoreMaterial",
    "KIONOV.QuantityBasis",
    "KIONOV.Core",
    "KIONOV.Insulation",
    "KIONOV.InteriorFinish",
    "KIONOV.ExteriorFinish",
    "KIONOV.Screed",
    "KIONOV.ImpactInsulation",
    "KIONOV.Finish",
    "KIONOV.Profile",
    "KIONOV.Material",
    "KIONOV.WindowSeriesId",
    "KIONOV.CrossSectionArea",
];

/// Deutsche Bezeichnung einer Eigenschaft. Werte fremder Dateien behalten den
/// Namen ihres Satzes.
pub(super) fn wertname(schluessel: &str) -> String {
    let (satz, name) = schluessel.split_once('.').unwrap_or(("KIONOV", schluessel));
    let deutsch = match name {
        "ConstructionType" => "Wandtyp",
        "ConstructionName" => "Aufbau",
        "AssemblyOverride" => "Eigener Aufbau",
        "CoreMaterial" => "Kernbaustoff",
        "Core" => "Kern",
        "Insulation" => "Dämmung",
        "InteriorFinish" => "Innenputz",
        "ExteriorFinish" => "Außenputz",
        "Screed" => "Estrich",
        "ImpactInsulation" => "Trittschalldämmung",
        "Finish" => "Oberfläche",
        "Profile" => "Querschnitt",
        "Material" => "Baustoff",
        "CrossSectionArea" => "Querschnittsfläche",
        "Length" => "Länge",
        "Height" => "Höhe",
        "Width" => "Breite",
        "Depth" => "Tiefe",
        "Thickness" => "Dicke",
        "SillHeight" => "Brüstung",
        "ClearHeight" => "Lichte Höhe",
        "Elevation" => "Höhenlage",
        "NetSideArea" => "Wandfläche",
        "NetFloorArea" => "Raumfläche",
        "NetArea" => "Nettofläche",
        "GrossArea" => "Bruttofläche",
        "OpeningArea" => "Öffnungsfläche",
        "NetVolume" | "Volume" => "Rauminhalt",
        "RoomNumber" => "Raumnummer",
        "TargetArea" => "Sollfläche",
        "WallBaseSurface" => "Wandfuß",
        "BearingDesignIntent" => "Tragabsicht",
        "FireRating" => "Feuerwiderstand",
        "LoadBearing" => "Tragend",
        "IsExternal" => "Außenbauteil",
        "KIONOV-ID" => "Kennung",
        _ if satz == "KIONOV" => return name.into(),
        _ => return schluessel.into(),
    };
    if satz == "KIONOV" {
        deutsch.into()
    } else {
        format!("{deutsch} ({satz})")
    }
}

/// Bezeichnung einer IFC-Klasse. Unbekannte Klassen behalten ihren Namen.
pub(super) fn bauteil(klasse: &str) -> String {
    let t = match klasse {
        "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCWALLELEMENTEDCASE" => "Wand",
        "IFCWINDOW" => "Fenster",
        "IFCDOOR" => "Tür",
        "IFCOPENINGELEMENT" => "Öffnung",
        "IFCSLAB" => "Platte",
        "IFCROOF" => "Dach",
        "IFCCOVERING" => "Bekleidung",
        "IFCSTAIR" => "Treppe",
        "IFCSTAIRFLIGHT" => "Treppenlauf",
        "IFCRAILING" => "Geländer",
        "IFCFOOTING" => "Fundament",
        "IFCPILE" => "Pfahl",
        "IFCCOLUMN" => "Stütze",
        "IFCBEAM" => "Träger",
        "IFCMEMBER" => "Stab",
        "IFCPLATE" => "Tafel",
        "IFCCURTAINWALL" => "Vorhangfassade",
        "IFCRAMP" | "IFCRAMPFLIGHT" => "Rampe",
        "IFCFURNISHINGELEMENT" | "IFCFURNITURE" => "Möbel",
        "IFCSPACE" => "Raum",
        "IFCZONE" => "Nutzungseinheit",
        "IFCSITE" => "Grundstück",
        "IFCBUILDING" => "Gebäude",
        "IFCBUILDINGSTOREY" => "Geschoss",
        "IFCDUCTSEGMENT" => "Luftleitung",
        "IFCPIPESEGMENT" => "Rohr",
        "IFCCABLECARRIERSEGMENT" => "Kabelweg",
        "IFCAIRTERMINAL" => "Luftauslass",
        "IFCLIGHTFIXTURE" => "Leuchte",
        "IFCOUTLET" => "Steckdose",
        "IFCSANITARYTERMINAL" => "Sanitärobjekt",
        "IFCDISTRIBUTIONSYSTEM" | "IFCSYSTEM" => "Anlage",
        "IFCCHIMNEY" => "Schornstein",
        "IFCGEOGRAPHICELEMENT" => "Freianlage",
        "IFCTRANSPORTELEMENT" => "Aufzug",
        "IFCBUILDINGELEMENTPROXY" => "Körper",
        _ => klasse,
    };
    t.into()
}

const TRAGWERK: [&str; 7] = [
    "IFCCOLUMN", "IFCBEAM", "IFCFOOTING", "IFCPILE", "IFCMEMBER", "IFCREINFORCING", "IFCTENDON",
];
const ELEKTRO: [&str; 10] = [
    "IFCCABLE", "IFCOUTLET", "IFCLIGHTFIXTURE", "IFCLAMP", "IFCSWITCHINGDEVICE", "IFCELECTRIC", "IFCPROTECTIVEDEVICE",
    "IFCJUNCTIONBOX", "IFCTRANSFORMER", "IFCSOLARDEVICE",
];
const TECHNIK: [&str; 22] = [
    "IFCDUCT", "IFCPIPE", "IFCAIR", "IFCFAN", "IFCPUMP", "IFCVALVE", "IFCSANITARY", "IFCWASTE", "IFCTANK", "IFCBOILER",
    "IFCSPACEHEATER", "IFCUNITARY", "IFCCOIL", "IFCFILTER", "IFCHEAT", "IFCFLOW", "IFCDISTRIBUTION", "IFCCOMPRESSOR",
    "IFCDAMPER", "IFCCHILLER", "IFCSTACKTERMINAL", "IFCENERGYCONVERSION",
];
/// Thematische Zuordnung für den Filter. Sie sagt nichts über Schreibrechte.
pub(super) fn fach(klasse: &str) -> Fachmodell {
    let beginnt = |liste: &[&str]| liste.iter().any(|a| klasse.starts_with(a));
    if beginnt(&TRAGWERK) {
        Fachmodell::Tragwerk
    } else if beginnt(&ELEKTRO) {
        Fachmodell::Elektro
    } else if beginnt(&TECHNIK) {
        Fachmodell::Gebaeudetechnik
    } else {
        Fachmodell::Architektur
    }
}
