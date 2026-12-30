//! IFC-09 · Modellinhalte, die der IFC-Export vereinfacht oder auslässt.
//! Jede Zeile zählt im aktuellen Modell. Der Export bleibt davon unberührt,
//! er verschweigt die Auslassung nur nicht mehr.
use super::{
    tabelle::Umfang::{self, Nein as N, Teil as T, Voll as V},
    Schema,
};
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind},
};

pub struct Inhalt {
    pub titel: &'static str,
    /// Spalte 0 ist IFC4, Spalte 1 ist IFC4.3.
    pub stand: [Umfang; 2],
    pub hinweis: &'static str,
    zaehlen: fn(&Doc, &Book) -> usize,
}

/// Ein im Modell vorhandener Inhalt, der nicht vollständig übertragen wird.
#[derive(Clone, Debug, PartialEq)]
pub struct Auslassung {
    pub titel: &'static str,
    pub anzahl: usize,
    pub stand: Umfang,
    pub hinweis: &'static str,
}
impl Auslassung {
    pub fn text(&self) -> String {
        let art = match self.stand {
            Umfang::Teil => "vereinfacht",
            _ => "nicht übertragen",
        };
        format!(
            "{} · {} · {art} · {}",
            self.titel, self.anzahl, self.hinweis
        )
    }
}

pub fn auslassungen(doc: &Doc, book: &Book, schema: Schema) -> Vec<Auslassung> {
    INHALTE
        .iter()
        .filter_map(|i| {
            let stand = i.stand[schema.spalte()];
            if stand == Umfang::Voll {
                return None;
            }
            let anzahl = (i.zaehlen)(doc, book);
            (anzahl > 0).then_some(Auslassung {
                titel: i.titel,
                anzahl,
                stand,
                hinweis: i.hinweis,
            })
        })
        .collect()
}

/// Alle Geschosspläne wie im Export. Ohne Gebäude zählt der offene Plan.
fn plaene<'a>(doc: &'a Doc, book: &'a Book) -> Vec<&'a Doc> {
    match &book.house {
        Some(h) => (0..h.levels.len()).map(|i| h.doc(doc, i)).collect(),
        None => vec![doc],
    }
}
fn bauteile(doc: &Doc, book: &Book, wahl: impl Fn(&Item) -> bool) -> usize {
    plaene(doc, book)
        .into_iter()
        .map(|d| d.items.iter().filter(|i| wahl(i)).count())
        .sum()
}
fn geschosse(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}

fn decken(_: &Doc, b: &Book) -> usize {
    b.decken.liste.len()
}
fn holzdecken(_: &Doc, b: &Book) -> usize {
    b.house.as_ref().map_or(0, |h| {
        h.levels
            .iter()
            .map(|l| &l.plate)
            .chain([&h.roof])
            .filter(|p| p.holz.is_some())
            .count()
    })
}
fn wandformen(_: &Doc, b: &Book) -> usize {
    b.volumes.forms.0.len()
}
fn treppen(_: &Doc, b: &Book) -> usize {
    b.house.as_ref().map_or(0, |h| {
        h.stairs.iter().filter(|s| !s.art.is_default()).count()
    })
}
fn oeffnungen(_: &Doc, b: &Book) -> usize {
    b.oeffnungen.0.len()
}
fn teilgeschosse(_: &Doc, b: &Book) -> usize {
    b.teilebenen.teile.len() + b.teilebenen.bereiche.values().filter(|b| !b.art.gefuehrt()).count()
}
/// BIM-16: Rampen, Schächte und Aufzüge mit ihren geführten Öffnungen.
fn erschliessung(_: &Doc, b: &Book) -> usize {
    b.erschliessung.liste().len()
}
/// BIM-35: Vorkommen von Raum- und Geschosstypen.
fn raumtypen(_: &Doc, b: &Book) -> usize {
    b.raumtypen.vorkommen.len()
}
/// BIM-42: Hallen und Tiefgaragen.
fn hallenbau(_: &Doc, b: &Book) -> usize {
    b.hallenbau.liste().len()
}
/// BIM-32: Balkone, Loggien und Terrassen.
fn balkone(_: &Doc, b: &Book) -> usize {
    b.balkone.liste.len()
}
/// LAND-10: Leitungen und Schächte im Außenbereich.
fn aussenleitungen(_: &Doc, b: &Book) -> usize {
    b.aussenleitungen.liste().len()
}
/// KOD-05: Freizuhaltende Räume. Abstände und Ausnahmen sind Prüfangaben.
fn wartungsbereiche(_: &Doc, b: &Book) -> usize {
    b.kollisionen.bereiche.len()
}
/// KOD-06: Hergestellte Durchbrüche.
fn durchbrueche(_: &Doc, b: &Book) -> usize {
    b.durchbrueche.0.len()
}
/// BIM-37: Bauteile am Keller. Wassereinwirkung und Gelände sind Angaben.
fn keller(_: &Doc, b: &Book) -> usize {
    let k = &b.keller;
    let einzeln = usize::from(k.abdichtung.is_some()) + usize::from(k.drainage.is_some());
    einzeln + k.lichtschaechte.len() + k.durchdringungen.len()
}
/// BIM-37: Züge und Feuerstätten.
fn schornsteine(_: &Doc, b: &Book) -> usize {
    b.schornsteine.zuege.len() + b.schornsteine.feuerstaetten.len()
}
/// HEI-03: Beheizte Räume und Verteiler. Vorgaben sind Angaben.
fn fussbodenheizung(_: &Doc, b: &Book) -> usize {
    b.fussbodenheizung.raeume.len() + b.fussbodenheizung.verteiler.len()
}
fn ausbau(_: &Doc, b: &Book) -> usize {
    b.ausbau.liste.len()
}
/// Podeste, Dachausbau und Dachschichten. Die Dachflächen aus BIM-13 stehen
/// als freie Körper im Modell und werden übertragen.
fn ausbauteile(_: &Doc, b: &Book) -> usize {
    b.volumes.fit.as_ref().map_or(0, |f| {
        let mut rest = f.as_ref().clone();
        rest.daecher.clear();
        rest.gruendaecher.clear();
        rest.giebel.clear(); // BIM-13: Fenster im Giebel werden geschrieben.
        rest.innenwaende.clear();
        usize::from(rest != Default::default())
    })
}
/// BIM-23: Schichten der Begrünung.
fn gruendaecher(_: &Doc, b: &Book) -> usize {
    crate::gruendach::alle(b).len()
}
// BIM-25
fn flachdaecher(_: &Doc, b: &Book) -> usize {
    b.flachdach.daecher.len()
}
/// IFC-10
fn offene_bauteile(_: &Doc, b: &Book) -> usize {
    b.fachbauteile.offen.len()
}
/// Dächer mit Fußpfette oder Traufbrett.
fn traufhoelzer(_: &Doc, b: &Book) -> usize {
    crate::baukoerper::dach::daecher(b).iter().filter(|d| !d.traufholz.leer()).count()
}
/// Rinnen, Fallrohre und Abdeckungen mit eingetragenen Maßen.
fn dachraender(_: &Doc, b: &Book) -> usize {
    let e = &b.regenwasser;
    e.rinnen.iter().filter(|r| !r.masse.is_empty()).count()
        + e.fallrohre.iter().filter(|f| !f.masse.is_empty()).count()
        + crate::baukoerper::dach::daecher(b).iter().filter(|d| d.attika.is_some_and(|a| a.abdeckung.is_some())).count()
}
fn solaranlagen(_: &Doc, b: &Book) -> usize {
    b.solar.felder.len()
}
fn dacheinbauten(_: &Doc, b: &Book) -> usize {
    b.dacheinbauten.liste.len()
}
/// BIM-34
fn nutzungseinheiten(_: &Doc, b: &Book) -> usize {
    b.einheiten.liste.len()
}

/// ENE-01, KUE-01
fn thermische_zonen(_: &Doc, b: &Book) -> usize {
    b.zonen.liste.len()
}
/// ENE-03
fn waermebruecken(_: &Doc, b: &Book) -> usize {
    b.waermebruecken.kennwerte.len() + usize::from(b.waermebruecken.pauschale.is_some())
}
/// BIM-38
fn vorbauten(_: &Doc, b: &Book) -> usize {
    b.vorbauten.vordaecher.len() + b.vorbauten.wintergaerten.len()
}
/// BIM-40
fn haeuser(_: &Doc, b: &Book) -> usize {
    b.hausgruppe.haeuser.len()
}
/// BIM-26
fn dachsicherheit(_: &Doc, b: &Book) -> usize {
    b.dachsicherheit.bauteile.len()
}
fn tuerprofile(_: &Doc, b: &Book) -> usize {
    b.thresholds.len()
}
fn schichten(d: &Doc, b: &Book) -> usize {
    bauteile(d, b, |i| {
        i.kind == Kind::Wall
            && b.walls
                .get(&i.id)
                .is_some_and(|s| (s.total() as f64 / 1000. - i.thick).abs() >= 0.00001)
    })
}
fn typen_ohne_objekt(d: &Doc, b: &Book) -> usize {
    bauteile(d, b, |i| {
        b.types.label(i.id).is_some()
            && b.types.typed_wall(i.id).is_none()
            && b.types.opening_family(i.id).is_none()
    })
}
fn typen_mit_abweichung(d: &Doc, b: &Book) -> usize {
    bauteile(d, b, |i| {
        b.types.typed_wall(i.id).is_some_and(|(_, _, lokal)| lokal)
    })
}
fn bestand(_: &Doc, b: &Book) -> usize {
    b.bestand.waende.len() + b.bestand.schaeden.len()
}
fn umbau(_: &Doc, b: &Book) -> usize {
    usize::from(!b.phases.is_empty() || b.renovation.is_some())
}
fn gelaende(_: &Doc, b: &Book) -> usize {
    usize::from(!b.site.is_empty())
}
fn garten(_: &Doc, b: &Book) -> usize {
    b.site.garten_anzahl()
}
fn gliederung(_: &Doc, b: &Book) -> usize {
    usize::from(!b.structure.is_empty())
}
/// BIM-33
fn achsbindungen(_: &Doc, b: &Book) -> usize {
    b.achsen.bindungen.len()
}
fn skizzen(_: &Doc, b: &Book) -> usize {
    b.sketches
        .0
        .keys()
        .filter(|k| !b.solids.0.values().any(|v| &v.sketch == *k))
        .count()
}
fn zeichnung(d: &Doc, b: &Book) -> usize {
    bauteile(d, b, |i| {
        matches!(i.kind, Kind::Line | Kind::Circle | Kind::Dim)
    })
}
fn texte(_: &Doc, b: &Book) -> usize {
    b.texte.liste.len()
}
fn alte_technik(_: &Doc, b: &Book) -> usize {
    usize::from(b.tech != Default::default())
}
fn kartenfaktor(_: &Doc, b: &Book) -> usize {
    usize::from(b.coordinates.as_ref().is_some_and(|g| !g.exact_ifc()))
}
/// Der Export überspringt Bauteile, deren Bezug sich nicht auflösen lässt.
fn ohne_bezug(_: &Doc, b: &Book) -> usize {
    let n = geschosse(b);
    let fundamente = b
        .volumes
        .footings
        .items
        .iter()
        .filter(|f| f.base.resolve(b).is_err())
        .count();
    let treppen = b
        .volumes
        .turns
        .iter()
        .filter(|t| t.layout(&b.volumes, b).is_err())
        .count();
    let giebel = b
        .volumes
        .bodies
        .iter()
        .filter(|v| v.gable(b).is_err())
        .count();
    let stuetzen = b.tragwerk.stuetzen.values().filter(|s| s.ebene >= n);
    let traeger = b.tragwerk.traeger.values().filter(|t| t.ebene >= n);
    fundamente + treppen + giebel + stuetzen.count() + traeger.count()
}
#[rustfmt::skip]
pub const INHALTE: &[Inhalt] = &[
    Inhalt { titel: "Horizontaler Kartenfaktor ungleich 1", stand: [T, V], zaehlen: kartenfaktor,
        hinweis: "IfcMapConversion erlaubt nur einen gemeinsamen Faktor; der Bezug steht im Eigenschaftssatz KIONOV, das Modell bleibt lokal" },
    Inhalt { titel: "Bauteile mit unauflösbarem Bezug", stand: [N, N], zaehlen: ohne_bezug,
        hinweis: "Fundament, Podesttreppe, Giebel, Stütze oder Träger ohne gültiges Geschoss; Bezug im Modell prüfen" },
    Inhalt { titel: "Lokale Wandformen", stand: [T, T], zaehlen: wandformen,
        hinweis: "Bogen, Neigung, Enddicke, Oberkante und schräge Laibung stehen im Körper; Wände mit veränderlicher Dicke ohne Schichtliste" },
    Inhalt { titel: "Wände mit abweichender Schichtsumme", stand: [T, T], zaehlen: schichten,
        hinweis: "Schichten und Wanddicke stimmen nicht überein; die Wand wird ohne Schichten geschrieben" },
    Inhalt { titel: "Bauteile mit Typ ohne Typobjekt", stand: [N, N], zaehlen: typen_ohne_objekt,
        hinweis: "Nur Wandtypen mit gemeinsamem Aufbau und Fensterfamilien ergeben ein IFC-Typobjekt; Maße bleiben am Bauteil" },
    Inhalt { titel: "Wände mit lokaler Abweichung vom Typ", stand: [T, T], zaehlen: typen_mit_abweichung,
        hinweis: "Der Typ steht als Eigenschaft an der Wand, nicht als Typbezug" },
    Inhalt { titel: "Ausstattung von Türen und Fenstern", stand: [N, N], zaehlen: oeffnungen,
        hinweis: "Teilung und Verschattung fehlen; Öffnung, Rahmen, Blatt, Torschienen sowie Beschlag, Schließung und Schutz mit Quelle werden geschrieben" }, // BIM-39
    Inhalt { titel: "Türübergänge und Schwellen", stand: [N, N], zaehlen: tuerprofile,
        hinweis: "Profile fehlen" },
    Inhalt { titel: "Mehrschichtige Decken", stand: [T, T], zaehlen: decken,
        hinweis: "Rohplatte und Bodenaufbau werden als je ein Körper geschrieben, ohne Schichten, Gefälle und Schichtränder" },
    Inhalt { titel: "Holzbalkendecken", stand: [T, T], zaehlen: holzdecken,
        hinweis: "Balken und Beplankung werden als eine Platte geschrieben" },
    Inhalt { titel: "Teilgeschosse, Lufträume und Rücksprünge", stand: [N, N], zaehlen: teilgeschosse,
        hinweis: "Die Geschossplatte bleibt ungeteilt" },
    Inhalt { titel: "Rampen, Schächte und Aufzüge", stand: [T, T], zaehlen: erschliessung,
        hinweis: "Rampe, Schachtwände, Schachtgrube, Kabine am untersten Halt und Öffnungen der Geschossplatten werden geschrieben; Aufzugtüren und Öffnungen mehrschichtiger Decken fehlen" }, // BIM-16
    Inhalt { titel: "Balkone, Loggien und Terrassen", stand: [T, T], zaehlen: balkone,
        hinweis: "Platte mit Gefälle, Abdichtung, Belag, thermische Trennung und Geländer werden geschrieben; Rinnen, Abläufe und Lagen ohne Dicke fehlen" }, // BIM-32
    Inhalt { titel: "Raum- und Geschosstypen", stand: [T, T], zaehlen: raumtypen,
        hinweis: "Typ und Vorkommen werden als Gruppen ihrer Bauteile geschrieben, Netzpunkte stehen nur in ihrer Anlage" }, // BIM-35
    Inhalt { titel: "Häuser und Gebäudefugen", stand: [V, V], zaehlen: haeuser,
        hinweis: "Je Haus ein IfcBuilding, je Fuge ein Körper am Grundstück" }, // BIM-40
    Inhalt { titel: "Hallen und Tiefgaragen", stand: [T, T], zaehlen: hallenbau,
        hinweis: "Wände, Dach und Platten, Stellplätze und Fahrgassen werden geschrieben; Profilform, Schichten und Fugenprofile fehlen" }, // BIM-42
    Inhalt { titel: "Leitungen und Schächte im Außenbereich", stand: [T, T], zaehlen: aussenleitungen,
        hinweis: "Leitungen mit Durchmesser und Höhe und vollständige Schächte werden als Körper geschrieben; Abschnitte ohne bekannte Tiefe, Ortungen und Vorgaben fehlen" }, // LAND-10
    Inhalt { titel: "Wartungsbereiche", stand: [N, N], zaehlen: wartungsbereiche,
        hinweis: "Freizuhaltende Räume, Mindestabstände und Ausnahmen der Kollisionsprüfung fehlen" }, // KOD-05
    Inhalt { titel: "Durchbrüche für Leitungen", stand: [N, N], zaehlen: durchbrueche,
        hinweis: "Öffnungen in Wänden, Geschossplatten und Trägern samt Anfrage und Zustimmung fehlen, das Bauteil ist dort geschlossen" }, // KOD-06
    Inhalt { titel: "Kellerabdichtung, Drainage und Lichtschächte", stand: [T, T], zaehlen: keller,
        hinweis: "Körper, Flächen und Angaben werden geschrieben; Überlappungen, Befestigung und die Eignung für die Wassereinwirkung fehlen" }, // BIM-37
    Inhalt { titel: "Schornsteine und Feuerstätten", stand: [T, T], zaehlen: schornsteine,
        hinweis: "Zug mit Schalen, Reinigungsöffnung, Rauchrohr und Öffnungen in Geschossplatten, Dachplatte und Dach werden geschrieben; Öffnungen mehrschichtiger Decken und Formstücke fehlen" }, // BIM-37
    Inhalt { titel: "Fußbodenheizung", stand: [T, T], zaehlen: fussbodenheizung,
        hinweis: "Verteilerschränke und aktuelle Feldrohre mit Rohrdaten, Biegeradius und Einbauhöhe. Anbindungen nur als Längen, ohne Anschlüsse und Armaturen." }, // HEI-03
    Inhalt { titel: "Treppenformen", stand: [T, T], zaehlen: treppen,
        hinweis: "Geschosstreppen mit eigener Form werden als gerader Lauf geschrieben" },
    Inhalt { titel: "Innenausbau", stand: [T, T], zaehlen: ausbau,
        hinweis: "Schichten als eigene Körper, Feldraster und Revisionsöffnungen als Anzahl, Fensterlaibungen fehlen" },
    Inhalt { titel: "Podeste, Dachausbau und Dachschichten", stand: [N, N], zaehlen: ausbauteile,
        hinweis: "Die Dachflächen selbst werden geschrieben" },
    Inhalt { titel: "Gründach", stand: [T, T], zaehlen: gruendaecher,
        hinweis: "Schichten, Kies und Randteile als eigene Körper, Durchdringungen und Quellen fehlen" },
    Inhalt { titel: "Dachrinnen, Fallrohre und Attikaabdeckung", stand: [N, N], zaehlen: dachraender,
        hinweis: "Rinne, Fallrohr und Attikakrone fehlen, Dach und Wände werden geschrieben" }, // BIM-13
    Inhalt { titel: "Fußpfette und Traufbrett", stand: [T, T], zaehlen: traufhoelzer,
        hinweis: "Je gerader Traufe ein Körper mit Querschnitt; die Kerve im Sparren und Hölzer ohne vollständige Maße fehlen" }, // BIM-13
    Inhalt { titel: "Solaranlagen", stand: [T, T], zaehlen: solaranlagen,
        hinweis: "Gültige Module mit Kennwerten; Unterkonstruktion und ungültige Module fehlen" }, // BIM-22
    Inhalt { titel: "Dachfenster, Lichtkuppeln und Durchdringungen", stand: [T, T], zaehlen: dacheinbauten,
        hinweis: "Öffnung, einfacher Körper und Angaben werden geschrieben; Flügel, Eindeckrahmen und ungültige Einbauten fehlen" }, // BIM-24
    Inhalt { titel: "Vordächer und Wintergärten", stand: [T, T], zaehlen: vorbauten,
        hinweis: "Dachkörper mit Sprossen und Angaben als Dach; Lüftungsflügel ohne Öffnung, Rinnen und Fallrohre nur als Angabe" }, // BIM-38
    Inhalt { titel: "Absturzsicherung und Schneefang", stand: [N, N], zaehlen: dachsicherheit,
        hinweis: "Anschlagpunkte, Seile, Geländer, Wege und Schneefänge fehlen" }, // BIM-26
    Inhalt { titel: "Offene Bauteile aus IFC", stand: [T, T], zaehlen: offene_bauteile,
        hinweis: "Unverändert mit Originalkörper, Kennung und externen Angaben; im Zielschema unbekannte Klassen als IFCBUILDINGELEMENTPROXY" }, // IFC-10
    Inhalt { titel: "Nutzungseinheiten", stand: [T, T], zaehlen: nutzungseinheiten,
        hinweis: "IfcZone mit innenliegenden Räumen und Flächen; Balkone als Summe, Einstufungen und eigene Rechenregeln fehlen" }, // BIM-34
    Inhalt { titel: "Thermische Zonen", stand: [N, N], zaehlen: thermische_zonen,
        hinweis: "Zonen, Sollwerte und innere Lasten fehlen, die Räume werden geschrieben" }, // ENE-01, KUE-01
    Inhalt { titel: "Wärmebrücken", stand: [N, N], zaehlen: waermebruecken,
        hinweis: "Kennwerte und pauschaler Zuschlag fehlen" }, // ENE-03
    Inhalt { titel: "Gefälledämmung und Notentwässerung", stand: [N, N], zaehlen: flachdaecher,
        hinweis: "Dachkörper mit gleichmäßiger Dicke, Notwege fehlen" }, // BIM-25
    Inhalt { titel: "Bestandsbefund und Schäden", stand: [N, N], zaehlen: bestand,
        hinweis: "Befundangaben fehlen, die Wände werden geschrieben" },
    Inhalt { titel: "Umbauphasen", stand: [N, N], zaehlen: umbau,
        hinweis: "Bestand, Abbruch und Neubau werden nicht unterschieden" },
    Inhalt { titel: "Gelände und Grundstück", stand: [N, N], zaehlen: gelaende,
        hinweis: "IfcSite bleibt ohne Form" },
    Inhalt { titel: "Freianlagen", stand: [T, T], zaehlen: garten,
        hinweis: "Beläge, Pflanzflächen, Mauern, Zäune, Tore, Bäume, Leuchten und Ausstattung als eigene Körper; Schichten nur als Eigenschaft, Entfallendes und Wege ohne Aufbau fehlen" }, // LAND-09
    Inhalt { titel: "Projektgliederung", stand: [N, N], zaehlen: gliederung,
        hinweis: "Eigene Gliederung und Zuordnungen fehlen" },
    Inhalt { titel: "Bindungen an Achsen", stand: [N, N], zaehlen: achsbindungen,
        hinweis: "Achsen und Bauteile werden geschrieben, ihre Verknüpfung nicht" },
    Inhalt { titel: "Profilskizzen ohne Körper", stand: [N, N], zaehlen: skizzen,
        hinweis: "Nur fertige Profilkörper werden geschrieben" },
    Inhalt { titel: "Technikstrecken im früheren Format", stand: [N, N], zaehlen: alte_technik,
        hinweis: "Nur das Leitungsnetz wird geschrieben" },
    Inhalt { titel: "Linien, Kreise und Maße", stand: [N, N], zaehlen: zeichnung,
        hinweis: "Zeichnungsinhalte stehen in den Plänen" },
    Inhalt { titel: "Texte", stand: [N, N], zaehlen: texte,
        hinweis: "Zeichnungsinhalte stehen in den Plänen" },
];
