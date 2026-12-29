//! IFC-09 · Abdeckung je IFC-Klasse als Datentabelle. Bericht, Leseprüfung
//! und Tests verwenden dieselben Zeilen.
//!
//! Schreiben: „vollständig“ heißt Kennung, Zuordnung und Maße wie im Modell,
//! „teilweise“ eine vereinfachte Form oder fehlende Einzelangaben.
//! Lesen: „vollständig“ heißt für Zuordnung, Lage und Maße ausgewertet,
//! „teilweise“ nur die im Hinweis genannten Angaben.
use Umfang::{Fehlt as F, Nein as N, Teil as T, Voll as V};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Umfang {
    Voll,
    Teil,
    Nein,
    /// Das Schema kennt die Klasse nicht.
    Fehlt,
}
impl Umfang {
    pub fn text(self) -> &'static str {
        match self {
            Self::Voll => "vollständig",
            Self::Teil => "teilweise",
            Self::Nein => "nicht",
            Self::Fehlt => "nicht im Schema",
        }
    }
}

/// Spalte 0 ist IFC4, Spalte 1 ist IFC4.3 (`Schema::spalte`).
#[derive(Clone, Copy, Debug)]
pub struct Zeile {
    pub klasse: &'static str,
    pub gruppe: &'static str,
    pub schreiben: [Umfang; 2],
    pub lesen: [Umfang; 2],
    pub hinweis: &'static str,
}

const fn z(
    gruppe: &'static str,
    klasse: &'static str,
    schreiben: [Umfang; 2],
    lesen: [Umfang; 2],
    hinweis: &'static str,
) -> Zeile {
    Zeile {
        klasse,
        gruppe,
        schreiben,
        lesen,
        hinweis,
    }
}

pub fn zeile(klasse: &str) -> Option<&'static Zeile> {
    ABDECKUNG
        .iter()
        .find(|z| z.klasse.eq_ignore_ascii_case(klasse))
}

const RAUM: &str = "Projekt und Raumstruktur";
const BAU: &str = "Bauteile";
const TECHNIK: &str = "Technik";
const TYP: &str = "Typen";
const BEZUG: &str = "Beziehungen";
const DATEN: &str = "Eigenschaften und Baustoffe";
const GEO: &str = "Georeferenz";
const EINHEIT: &str = "Einheiten";
const FORM: &str = "Lage und Form";
const BILD: &str = "Darstellung und Verwaltung";

const FREMD: &str =
    "Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall";
/// BIM-36
const BOGEN: &str = "Querschnitt des Tonnendachs mit Kreisbögen; Form über die Geometriebibliothek";
const BIB: &str = "Form über die Geometriebibliothek; kein eigener Prüffall";
const LISTE: &str = "Nur in der Raumstruktur gelistet";
const PORTE: &str = "Körper, Anlage und Eigenschaften; Anschlüsse (Ports) fehlen";
const SYMBOL: &str = "Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen";
const ALT: &str = "Nur in Fremddateien; kein eigener Prüffall";
const STOFF: &str = "Lesen beim Übernehmen einzelner Bauteile; Unbekanntes bleibt extern oder offen";
const FARBE: &str = "Die Referenzansicht färbt nach Bauteilklasse, nicht nach der Datei";
const TYPREST: &str = "Typbezug und Name gelesen; Typgeometrie und Typeigenschaften nicht";

#[rustfmt::skip]
pub const ABDECKUNG: &[Zeile] = &[
    z(RAUM, "IFCPROJECT", [V, V], [V, V], "OwnerHistory bleibt leer, sie ist in beiden Schemata freigestellt"),
    z(RAUM, "IFCSITE", [T, T], [T, T], "Breite, Länge und Höhe werden beim Lesen angezeigt, aber nicht geschrieben; Gelände fehlt"),
    z(RAUM, "IFCBUILDING", [T, T], [T, T], "Adresse und Höhenbezug des Gebäudes fehlen"),
    z(RAUM, "IFCBUILDINGSTOREY", [V, V], [V, V], "Höhe als Elevation und Platzierung"),
    z(RAUM, "IFCSPACE", [V, V], [V, V], "Innenliegende Räume, Stellplätze und Fahrgassen; Raumgrenzen siehe IFCRELSPACEBOUNDARY"),
    z(RAUM, "IFCSPATIALZONE", [N, N], [T, T], LISTE),
    z(RAUM, "IFCZONE", [T, T], [N, N], "Nutzungseinheit mit ihren Räumen und Flächen; Freiflächen als Summe, Rechenregel als Name"),
    z(RAUM, "IFCFACILITY", [F, N], [F, T], LISTE),
    z(RAUM, "IFCFACILITYPART", [F, N], [F, T], LISTE),
    z(RAUM, "IFCBRIDGE", [F, N], [F, T], LISTE),
    z(RAUM, "IFCROAD", [F, N], [F, T], LISTE),
    z(RAUM, "IFCRAILWAY", [F, N], [F, T], LISTE),

    z(BAU, "IFCWALL", [V, V], [V, V], "Körper mit Öffnungen; lokale Wandformen als Flächenmodell, siehe Modellinhalte"),
    z(BAU, "IFCWALLSTANDARDCASE", [N, N], [T, T], ALT),
    z(BAU, "IFCWALLELEMENTEDCASE", [N, F], [T, F], ALT),
    z(BAU, "IFCOPENINGELEMENT", [V, V], [V, V], "Mit Bezug auf Wand, Dach oder Geschossplatte, Füllung in Wand und Dach"),
    z(BAU, "IFCWINDOW", [T, T], [V, V], "Rahmen und Glas als einfache Körper"),
    z(BAU, "IFCDOOR", [T, T], [V, V], "Rahmen und Blatt als einfache Körper"),
    z(BAU, "IFCSLAB", [V, V], [V, V], "Rohplatte, Dachplatte, Balkone und freie Platten"),
    z(BAU, "IFCROOF", [V, V], [V, V], "Flachdach als Zusammenstellung, geneigtes Dach mit eigenem Körper"),
    z(BAU, "IFCCOVERING", [T, T], [V, V], "Bodenaufbau als ein Körper, Schichtdicken als Eigenschaft; Innenausbau, Gründach und Balkon je Schicht; Kellerabdichtung und Schutzschicht"),
    z(BAU, "IFCSTAIR", [T, T], [V, V], "Gerade Läufe und Podesttreppen; andere Formen siehe Modellinhalte"),
    z(BAU, "IFCSTAIRFLIGHT", [T, T], [V, V], "Gerader Lauf mit Stufen und Wangen"),
    z(BAU, "IFCRAILING", [V, V], [V, V], "Geländer der Podesttreppen, Rampen und Balkone"),
    z(BAU, "IFCFOOTING", [V, V], [V, V], "Streifen- und Einzelfundament mit Abtreppung"),
    z(BAU, "IFCCOLUMN", [V, V], [V, V], "Trianguliert mit Querschnitt als Eigenschaft; aus IFC übernommene als gezogenes Profil"),
    z(BAU, "IFCBEAM", [V, V], [V, V], "Trianguliert mit Querschnitt als Eigenschaft; aus IFC übernommene als gezogenes Profil"),
    z(BAU, "IFCBUILDINGELEMENTPROXY", [V, V], [V, V], "Freie Profilkörper, Netzpunkte, Lichtschächte und Durchdringungen ohne eigene Klasse"),
    z(BAU, "IFCFURNISHINGELEMENT", [T, T], [V, V], "Möbel ohne die genauere Klasse IFCFURNITURE"),
    z(BAU, "IFCFURNITURE", [N, N], [T, T], FREMD),
    z(BAU, "IFCCURTAINWALL", [N, N], [T, T], FREMD),
    z(BAU, "IFCMEMBER", [V, V], [T, T], "Fußpfette und Traufbrett trianguliert, Querschnitt als Eigenschaft; beim Lesen kein eigener Prüffall"), // BIM-13
    z(BAU, "IFCPLATE", [T, T], [T, T], "Bekleidung einer Halle, je Platte ein Bauteil; Profilform und Schichten fehlen"),
    z(BAU, "IFCPILE", [N, N], [T, T], FREMD),
    z(BAU, "IFCRAMP", [T, T], [T, T], "Zusammenstellung aus Läufen, Podesten und Geländer; Bauart nur bei höchstens zwei Läufen"),
    z(BAU, "IFCRAMPFLIGHT", [T, T], [T, T], "Trianguliert, je Lauf ein Bauteil"),
    z(BAU, "IFCTRANSPORTELEMENT", [T, T], [T, T], "Aufzugkabine am untersten Halt; Türen, Antrieb und Schienen fehlen"),
    z(BAU, "IFCCHIMNEY", [T, T], [T, T], "Schornstein als durchgehender Körper je Schale, Kamin ohne Zug als einfacher Körper ab Dachunterseite; Formstücke und Abdeckung fehlen"), // BIM-24
    z(BAU, "IFCGEOGRAPHICELEMENT", [T, T], [T, T], "Pflanzfläche, Rasen und Baum mit ObjectType; das Gelände steht in der eigenen Ausgabe des Lageplans"), // LAND-09, LAND-12
    z(BAU, "IFCREINFORCINGBAR", [N, N], [T, T], FREMD),
    z(BAU, "IFCELEMENTASSEMBLY", [N, N], [T, T], FREMD),
    z(BAU, "IFCBUILTELEMENT", [F, N], [F, T], FREMD),
    z(BAU, "IFCCOURSE", [F, N], [F, T], FREMD),
    z(BAU, "IFCPAVEMENT", [F, N], [F, T], FREMD),
    z(BAU, "IFCEARTHWORKSFILL", [F, N], [F, T], FREMD),

    z(TECHNIK, "IFCDISTRIBUTIONSYSTEM", [V, V], [V, V], "Anlage je Strang mit ihren Bauteilen"),
    z(TECHNIK, "IFCDUCTSEGMENT", [T, T], [V, V], PORTE),
    z(TECHNIK, "IFCPIPESEGMENT", [T, T], [V, V], PORTE),
    z(TECHNIK, "IFCCABLECARRIERSEGMENT", [T, T], [V, V], PORTE),
    z(TECHNIK, "IFCCABLESEGMENT", [T, T], [T, T], "Leitung im Außenbereich, trianguliert; Anschlüsse (Ports) fehlen"), // LAND-10
    z(TECHNIK, "IFCDISTRIBUTIONCHAMBERELEMENT", [T, T], [T, T], "Schacht im Außenbereich als einfacher Körper; Gerinne und Abdeckung fehlen"), // LAND-10
    z(TECHNIK, "IFCDUCTFITTING", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCPIPEFITTING", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCCABLECARRIERFITTING", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCAIRTERMINAL", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCLIGHTFIXTURE", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCSOLARDEVICE", [T, T], [V, V], "Modul oder Kollektor in Lage und Größe; Anschlüsse (Ports) fehlen"),
    z(TECHNIK, "IFCOUTLET", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCSWITCHINGDEVICE", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCELECTRICDISTRIBUTIONBOARD", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCSANITARYTERMINAL", [T, T], [V, V], SYMBOL),
    z(TECHNIK, "IFCDISTRIBUTIONPORT", [N, N], [N, N], "Strecken nennen ihre Netzpunkte nur als Eigenschaft"),

    z(TYP, "IFCWALLTYPE", [T, T], [V, V], "Nur Typen mit gemeinsamem Wandaufbau und Wände ohne lokale Abweichung"),
    z(TYP, "IFCWINDOWTYPE", [T, T], [V, V], "Nur Fenster aus einer Fensterfamilie"),
    z(TYP, "IFCDOORTYPE", [N, N], [T, T], TYPREST),
    z(TYP, "IFCCOLUMNTYPE", [T, T], [T, T], "Extern an übernommenen Bauteilen ohne Typgeometrie"),
    z(TYP, "IFCBEAMTYPE", [T, T], [T, T], "Extern an übernommenen Bauteilen ohne Typgeometrie"),
    z(TYP, "IFCPIPESEGMENTTYPE", [T, T], [T, T], "Extern an übernommenen Bauteilen ohne Typgeometrie"),
    z(TYP, "IFCDUCTSEGMENTTYPE", [T, T], [T, T], "Extern an übernommenen Bauteilen ohne Typgeometrie"),
    z(TYP, "IFCSLABTYPE", [N, N], [T, T], TYPREST),
    z(TYP, "IFCWINDOWSTYLE", [N, F], [T, F], TYPREST),
    z(TYP, "IFCDOORSTYLE", [N, F], [T, F], TYPREST),

    z(BEZUG, "IFCRELAGGREGATES", [V, V], [V, V], "Projekt, Gebäude, Geschosse, Räume, Dach und Treppe"),
    z(BEZUG, "IFCRELNESTS", [N, N], [V, V], "Wie eine Zusammenstellung gelesen"),
    z(BEZUG, "IFCRELCONTAINEDINSPATIALSTRUCTURE", [V, V], [V, V], "Geschosszuordnung"),
    z(BEZUG, "IFCRELREFERENCEDINSPATIALSTRUCTURE", [N, N], [N, N], "Weitere Geschossbezüge mehrgeschossiger Bauteile fehlen"),
    z(BEZUG, "IFCRELVOIDSELEMENT", [V, V], [V, V], "Bauteil und Öffnung"),
    z(BEZUG, "IFCRELFILLSELEMENT", [V, V], [V, V], "Öffnung und Fenster oder Tür"),
    z(BEZUG, "IFCRELDEFINESBYTYPE", [V, V], [V, V], "Bauteile und Typ über ihre GlobalIds"),
    z(BEZUG, "IFCRELDEFINESBYPROPERTIES", [V, V], [T, T], "Lesen im Modellvergleich und beim Übernehmen einzelner Bauteile"),
    z(BEZUG, "IFCRELASSIGNSTOGROUP", [V, V], [V, V], "Anlagenzuordnung, Raum- und Geschosstypen"),
    z(BEZUG, "IFCGROUP", [V, V], [N, N], "Raum- und Geschosstypen mit ihren Vorkommen, beim Lesen nicht als Typ übernommen"),
    z(BEZUG, "IFCRELASSOCIATESMATERIAL", [V, V], [T, T], "Lesen beim Übernehmen einzelner Bauteile"),
    z(BEZUG, "IFCRELASSOCIATESCLASSIFICATION", [T, T], [T, T], "Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen"),
    z(BEZUG, "IFCRELASSOCIATESDOCUMENT", [T, T], [T, T], "Extern an übernommenen Bauteilen; eigene Dokumentverweise fehlen"),
    z(BEZUG, "IFCRELSPACEBOUNDARY", [T, T], [N, N], "Raum und Wand ohne Grenzfläche"),
    z(BEZUG, "IFCRELCONNECTSPATHELEMENTS", [N, N], [N, N], "Wandanschlüsse fehlen"),
    z(BEZUG, "IFCRELCONNECTSPORTS", [N, N], [N, N], "Siehe IFCDISTRIBUTIONPORT"),
    z(BEZUG, "IFCRELSERVICESBUILDINGS", [N, N], [N, N], "Versorgungsbereich einer Anlage fehlt"),
    z(BEZUG, "IFCRELDECLARES", [N, N], [N, N], "Projektdeklarationen werden nur gezählt"),

    z(DATEN, "IFCPROPERTYSET", [V, V], [T, T], "Eigenschaftssatz KIONOV, fremde Sätze extern an übernommenen Bauteilen; Lesen im Modellvergleich und beim Übernehmen"),
    z(DATEN, "IFCPROPERTYSINGLEVALUE", [V, V], [T, T], "Lesen im Modellvergleich, beim Übernehmen von Bauteilen und für den KIONOV-Kartenbezug"),
    z(DATEN, "IFCPROPERTYENUMERATEDVALUE", [T, T], [T, T], "Nur extern an übernommenen Bauteilen"),
    z(DATEN, "IFCPROPERTYBOUNDEDVALUE", [T, T], [T, T], "Nur extern an übernommenen Bauteilen"),
    z(DATEN, "IFCPROPERTYLISTVALUE", [T, T], [T, T], "Nur extern an übernommenen Bauteilen"),
    z(DATEN, "IFCELEMENTQUANTITY", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen; eigene Mengen stehen im Satz KIONOV"),
    z(DATEN, "IFCQUANTITYLENGTH", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen"),
    z(DATEN, "IFCQUANTITYAREA", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen"),
    z(DATEN, "IFCQUANTITYVOLUME", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen"),
    z(DATEN, "IFCQUANTITYCOUNT", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen"),
    z(DATEN, "IFCQUANTITYWEIGHT", [T, T], [T, T], "Extern an übernommenen Bauteilen mit unveränderten Maßen"),
    z(DATEN, "IFCMATERIAL", [V, V], [T, T], STOFF),
    z(DATEN, "IFCMATERIALLAYER", [V, V], [T, T], STOFF),
    z(DATEN, "IFCMATERIALLAYERSET", [V, V], [T, T], STOFF),
    z(DATEN, "IFCMATERIALLAYERSETUSAGE", [V, V], [T, T], STOFF),
    z(DATEN, "IFCMATERIALCONSTITUENTSET", [T, T], [T, T], "Nur extern an übernommenen Bauteilen"),
    z(DATEN, "IFCMATERIALPROFILESET", [T, T], [T, T], "Extern an übernommenen Stäben mit unverändertem Querschnitt"),
    z(DATEN, "IFCMATERIALPROFILE", [T, T], [T, T], "Extern an übernommenen Stäben mit unverändertem Querschnitt"),
    z(DATEN, "IFCMATERIALPROPERTIES", [N, N], [N, N], "Stoffkennwerte werden nicht ausgetauscht"),
    z(DATEN, "IFCCLASSIFICATIONREFERENCE", [T, T], [T, T], "Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen"),
    z(DATEN, "IFCCLASSIFICATION", [T, T], [T, T], "Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen"),

    z(GEO, "IFCGEOMETRICREPRESENTATIONCONTEXT", [V, V], [V, V], "Geografischer Norden als TrueNorth, sofern die Nordabweichung bekannt ist"),
    z(GEO, "IFCGEOMETRICREPRESENTATIONSUBCONTEXT", [V, V], [T, T], "Beim Lesen zählt nur die Darstellung Body"),
    z(GEO, "IFCPROJECTEDCRS", [T, T], [V, V], "Geschrieben werden Name, Höhenbezug und Einheit; Datum, Abbildung und Zone bleiben leer"),
    z(GEO, "IFCMAPCONVERSION", [V, V], [V, V], "Bei horizontalem Faktor 1; andere Faktoren siehe IFCMAPCONVERSIONSCALED"),
    z(GEO, "IFCMAPCONVERSIONSCALED", [F, V], [F, V], "Horizontaler Faktor ungleich 1; in IFC4 steht der Bezug nur im Satz KIONOV"),
    z(GEO, "IFCRIGIDOPERATION", [F, N], [F, V], "Verschiebung ohne Drehung und Faktor"),
    z(GEO, "IFCGEOGRAPHICCRS", [F, N], [F, T], "Name und Bezug angezeigt, keine Umrechnung von Winkelkoordinaten"),
    z(GEO, "IFCWELLKNOWNTEXT", [F, N], [F, N], "WKT-Beschreibung des Bezugssystems wird nicht ausgewertet"),
    z(GEO, "IFCALIGNMENT", [F, N], [F, T], FREMD),

    z(EINHEIT, "IFCUNITASSIGNMENT", [V, V], [V, V], "Einheiten des Projekts"),
    z(EINHEIT, "IFCSIUNIT", [V, V], [V, V], "Schreiben in m, m², m³ und rad"),
    z(EINHEIT, "IFCCONVERSIONBASEDUNIT", [N, N], [V, V], "Längen in Fuß, Zoll und Yard, Prüffall in IFC-08"),
    z(EINHEIT, "IFCMEASUREWITHUNIT", [N, N], [V, V], "Umrechnungsfaktor"),
    z(EINHEIT, "IFCDIMENSIONALEXPONENTS", [N, N], [N, N], "Für Längen nicht nötig"),
    z(EINHEIT, "IFCDERIVEDUNIT", [N, N], [T, T], "Nur gelistet"),
    z(EINHEIT, "IFCMONETARYUNIT", [N, N], [T, T], "Nur gelistet"),

    z(FORM, "IFCLOCALPLACEMENT", [V, V], [V, V], "Lage relativ zu Geschoss, Wand oder Öffnung"),
    z(FORM, "IFCGRIDPLACEMENT", [N, N], [N, N], "Wird je Bauteil als nicht unterstützt genannt"),
    z(FORM, "IFCLINEARPLACEMENT", [F, N], [F, N], "Wird je Bauteil als nicht unterstützt genannt"),
    z(FORM, "IFCAXIS2PLACEMENT3D", [V, V], [V, V], "Ursprung und Achsen"),
    z(FORM, "IFCAXIS2PLACEMENT2D", [T, T], [T, T], "Nur im Originalkörper übernommener Bauteile; Form über die Geometriebibliothek"),
    z(FORM, "IFCCARTESIANPOINT", [V, V], [V, V], "Koordinaten in Metern"),
    z(FORM, "IFCDIRECTION", [V, V], [V, V], "Richtungen"),
    z(FORM, "IFCPOLYLINE", [V, V], [V, V], "Umrisse, Wandachse und Achslinien"),
    z(FORM, "IFCINDEXEDPOLYCURVE", [V, V], [T, T], BOGEN),
    z(FORM, "IFCCARTESIANPOINTLIST2D", [V, V], [T, T], BOGEN),
    z(FORM, "IFCGEOMETRICCURVESET", [V, V], [N, N], "Achslinien des Achsrasters"),
    z(FORM, "IFCPRODUCTDEFINITIONSHAPE", [V, V], [V, V], "Darstellungen eines Bauteils"),
    z(FORM, "IFCSHAPEREPRESENTATION", [V, V], [T, T], "Body wird ausgewertet, Axis und weitere Darstellungen nicht"),
    z(FORM, "IFCEXTRUDEDAREASOLID", [V, V], [V, V], "Gerade Körper"),
    z(FORM, "IFCRECTANGLEPROFILEDEF", [V, V], [V, V], "Rechteck"),
    z(FORM, "IFCARBITRARYCLOSEDPROFILEDEF", [V, V], [V, V], "Freier Umriss"),
    z(FORM, "IFCARBITRARYPROFILEDEFWITHVOIDS", [V, V], [V, V], "Freier Umriss mit Aussparung"),
    z(FORM, "IFCTRIANGULATEDFACESET", [V, V], [V, V], "Dreiecksnetz"),
    z(FORM, "IFCCARTESIANPOINTLIST3D", [V, V], [V, V], "In IFC4.3 mit dem zusätzlichen, freigestellten Attribut TagList"),
    z(FORM, "IFCCIRCLEPROFILEDEF", [T, T], [T, T], "Runde Stäbe und Leitungen aus IFC; Form über die Geometriebibliothek"),
    z(FORM, "IFCCIRCLEHOLLOWPROFILEDEF", [T, T], [T, T], "Rohre aus IFC mit unverändertem Durchmesser; Form über die Geometriebibliothek"),
    z(FORM, "IFCISHAPEPROFILEDEF", [T, T], [T, T], "I-Profile aus IFC; Form über die Geometriebibliothek"),
    z(FORM, "IFCMAPPEDITEM", [T, T], [T, T], "Originalkörper übernommener Geräte und offener Bauteile; Form über die Geometriebibliothek"),
    z(FORM, "IFCREPRESENTATIONMAP", [T, T], [T, T], "Originalkörper übernommener Geräte und offener Bauteile; Form über die Geometriebibliothek"),
    z(FORM, "IFCCARTESIANTRANSFORMATIONOPERATOR3D", [T, T], [T, T], "Maßstab eines Originalkörpers in Metern; Form über die Geometriebibliothek"),
    z(FORM, "IFCPOLYGONALFACESET", [N, N], [T, T], BIB),
    z(FORM, "IFCFACETEDBREP", [N, N], [T, T], BIB),
    z(FORM, "IFCADVANCEDBREP", [N, N], [T, T], BIB),
    z(FORM, "IFCBOOLEANRESULT", [N, N], [T, T], BIB),
    z(FORM, "IFCBOOLEANCLIPPINGRESULT", [N, N], [T, T], BIB),
    z(FORM, "IFCREVOLVEDAREASOLID", [N, N], [T, T], BIB),
    z(FORM, "IFCSWEPTDISKSOLID", [N, N], [T, T], BIB),

    z(BILD, "IFCSTYLEDITEM", [V, V], [N, N], FARBE),
    z(BILD, "IFCSURFACESTYLE", [V, V], [N, N], FARBE),
    z(BILD, "IFCSURFACESTYLESHADING", [V, V], [N, N], FARBE),
    z(BILD, "IFCCOLOURRGB", [V, V], [N, N], FARBE),
    z(BILD, "IFCPRESENTATIONLAYERASSIGNMENT", [N, N], [N, N], "Layer werden nicht ausgetauscht"),
    z(BILD, "IFCANNOTATION", [T, T], [T, T], "Absteckpunkte in der eigenen Ausgabe des Lageplans; beim Lesen nur gelistet, Texte und Maße gehören zu den Plänen"), // LAND-12
    z(BILD, "IFCGRID", [V, V], [T, T], "Achsraster am Gebäude mit Namen, Lage und Länge der Achsen; beim Lesen nur gerade, rechtwinklige Raster"),
    z(BILD, "IFCGRIDAXIS", [V, V], [T, T], "Achse mit Bezeichnung; beim Lesen nur gerade"),
    z(BILD, "IFCOWNERHISTORY", [N, N], [N, N], "Autor und Datum stehen im Dateikopf und im Satz KIONOV"),
];
