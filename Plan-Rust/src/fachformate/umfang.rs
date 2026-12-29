//! Wofür jedes Format taugt, was enthalten ist und was fehlt. Fenster,
//! KI-Agent und die Textdatei im Ordner zeigen dieselben Sätze.
use super::angaben::{Achsen, Angaben};
use super::{geschosse, Format, Liste};
use crate::{
    detail::Book,
    ifc_schema::{inhalt, Schema},
    kern::{Doc, Kind},
};

pub(crate) const DWG_SPERRE: &str =
    "DWG ist gesperrt. Dafür fehlt eine lizenzierte Schnittstelle. Als Weg in CAD-Programme gibt es DXF.";

/// Im IFC-Bericht genannte Punkte, die nur Eigenschaften betreffen. Für ein
/// Netz aus Dreiecken haben sie keine Bedeutung.
const NUR_EIGENSCHAFT: [&str; 6] = [
    "Horizontaler Kartenfaktor ungleich 1",
    "Wände mit abweichender Schichtsumme",
    "Bauteile mit Typ ohne Typobjekt",
    "Wände mit lokaler Abweichung vom Typ",
    "Raum- und Geschosstypen",
    "Häuser und Gebäudefugen",
];

/// Was im Projekt steht, einmal gezählt für alle Formate.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Zahlen {
    pub geschosse: usize,
    pub waende: usize,
    pub tueren: usize,
    pub fenster: usize,
    pub raeume: usize,
    pub achsen: usize,
    pub stuetzen: usize,
    pub traeger: usize,
    pub texte: usize,
    pub masse: usize,
    /// Im Projekt vorhanden, im Grundriss für DXF und SVG aber nicht enthalten.
    pub plan_fehlt: Vec<String>,
    /// Im räumlichen Modell vereinfacht oder ausgelassen.
    pub modell_fehlt: Vec<String>,
    /// Blattformat und Maßstab der Planblätter.
    pub blatt: String,
}

fn n(zahl: usize, eins: &str, viele: &str) -> String {
    format!("{zahl} {}", if zahl == 1 { eins } else { viele })
}

impl Zahlen {
    pub(crate) fn aus(doc: &Doc, book: &Book) -> Self {
        let mut z = Self {
            geschosse: geschosse(book),
            achsen: book.achsen.alle().count(),
            stuetzen: book.tragwerk.stuetzen.len(),
            traeger: book.tragwerk.traeger.len(),
            texte: book.texte.liste.len(),
            blatt: format!(
                "{} im Maßstab 1:{}",
                crate::ausgabe::SIZES.get(book.meta.format).copied().unwrap_or_default(),
                book.meta.scale
            ),
            ..Default::default()
        };
        for ix in 0..z.geschosse {
            let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
            for i in &plan.items {
                match i.kind {
                    Kind::Wall => z.waende += 1,
                    Kind::Door => z.tueren += 1,
                    Kind::Window => z.fenster += 1,
                    Kind::Dim => z.masse += 1,
                    _ => {}
                }
            }
            z.raeume += crate::raeume::im_projekt(plan, book, ix).len();
        }
        z.plan_fehlt = plan_fehlt(book);
        z.modell_fehlt = inhalt::auslassungen(doc, book, Schema::Ifc4)
            .into_iter()
            .filter(|a| !NUR_EIGENSCHAFT.contains(&a.titel))
            .map(|a| format!("{} ({})", a.titel, a.anzahl))
            .collect();
        z
    }
    fn plan(&self) -> String {
        let mut v = vec![
            n(self.waende, "Wand", "Wände"),
            n(self.tueren, "Tür", "Türen"),
            n(self.fenster, "Fenster", "Fenster"),
        ];
        for (zahl, eins, viele) in [
            (self.raeume, "Raum mit Nummer und Fläche", "Räume mit Nummer und Fläche"),
            (self.achsen, "Achse", "Achsen"),
            (self.stuetzen, "Stütze", "Stützen"),
            (self.traeger, "Träger", "Träger"),
            (self.masse, "Maß", "Maße"),
            (self.texte, "Text", "Texte"),
        ] {
            if zahl > 0 {
                v.push(n(zahl, eins, viele));
            }
        }
        v.join(", ")
    }
}

fn plan_fehlt(b: &Book) -> Vec<String> {
    [
        ("Dächer und freie Körper", b.volumes.bodies.len()),
        ("Podesttreppen", b.volumes.turns.len()),
        ("Fundamente", b.volumes.footings.items.len()),
        ("Balkone, Loggien und Terrassen", b.balkone.liste.len()),
        ("Rampen, Schächte und Aufzüge", b.erschliessung.liste().len()),
        ("Hallen und Tiefgaragen", b.hallenbau.liste().len()),
        ("Fassadenteilung", b.fassaden.liste.len()),
        ("Teilung von Glastrennwänden", b.glaswaende.0.len()),
        ("Leitungen und Schächte im Außenbereich", b.aussenleitungen.liste().len()),
        ("Lichtschächte", b.keller.lichtschaechte.len()),
        ("Schornsteine", b.schornsteine.zuege.len()),
        ("Innenausbau", b.ausbau.liste.len()),
        ("Bogen und Neigung von Wänden, sie stehen als gerade Wand", b.volumes.forms.0.len()),
    ]
    .into_iter()
    .filter(|(_, zahl)| *zahl > 0)
    .map(|(name, zahl)| format!("{name} ({zahl})"))
    .chain((!b.network.is_empty()).then(|| "Leitungsnetze der Haustechnik".to_owned()))
    .collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Umfang {
    pub wofuer: &'static str,
    pub enthalten: String,
    pub fehlt: Vec<String>,
    pub hinweise: Vec<&'static str>,
    /// Grund, warum es dieses Format hier nicht gibt.
    pub gesperrt: Option<&'static str>,
}

impl Format {
    pub(crate) fn umfang(self, z: &Zahlen) -> Umfang {
        let fest = |v: &[&str]| v.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        let geschosse = n(z.geschosse, "Geschoss", "Geschosse");
        let mut u = Umfang::default();
        match self {
            Self::Pdf => {
                u.wofuer = "Zum Lesen, Drucken und Weitergeben. Die Darstellung ist überall gleich.";
                u.enthalten = format!("{} als Planblatt {} mit Plankopf und Index.", geschosse, z.blatt);
                u.fehlt = fest(&["Eigene Blätter aus dem Planbuch", "Listen", "Ebenen zum Ein- und Ausschalten", "3D-Modell"]);
                u.hinweise = vec!["Das Planbuch hat eine eigene PDF-Ausgabe."];
            }
            Self::Dxf | Self::Svg => {
                u.wofuer = if self == Self::Dxf {
                    "Zum Weiterzeichnen in CAD-Programmen."
                } else {
                    "Für Webseiten, Präsentationen und Grafikprogramme."
                };
                u.enthalten = format!("Grundriss eines Geschosses im Maßstab 1:1. Im Projekt: {geschosse}, {}.", z.plan());
                u.fehlt = fest(&["Höhen, Wandschichten und Eigenschaften", "Füllungen und Schraffuren", "Plankopf"]);
                u.fehlt.extend(z.plan_fehlt.iter().cloned());
                u.hinweise = vec![if self == Self::Dxf {
                    "Eine Einheit ist ein Meter. Y zeigt im Plan nach oben. Wände, Türen, Achsen und Texte liegen auf eigenen Layern."
                } else {
                    "Eine Einheit ist ein Meter. Y zeigt im Plan nach unten, wie in SVG üblich."
                }];
                u.hinweise.push("Texte sind für den Maßstab des Projekts bemessen.");
            }
            Self::Xlsx | Self::Csv => {
                let mappe = self == Self::Xlsx;
                u.wofuer = if mappe {
                    "Zum Rechnen und Sortieren in Tabellenprogrammen."
                } else {
                    "Zum Einlesen in andere Programme, eine Liste je Datei."
                };
                let listen: Vec<&str> = Liste::ALLE.iter().map(|l| l.titel()).collect();
                u.enthalten = format!("{}{} über alle Geschosse.", if mappe { "Je ein Blatt für " } else { "Eine Liste aus " }, listen.join(", "));
                u.fehlt = fest(&["Zeichnungen und Koordinaten", "Kosten", "Formeln, alle Werte sind fertig gerechnet"]);
                u.hinweise = vec![
                    "Fehlende Angaben stehen als „offen“ oder bleiben leer, nie als null.",
                    if mappe {
                        "Texte aus dem Projekt bleiben Text, auch wenn sie wie eine Formel beginnen."
                    } else {
                        "Vor Texten, die wie eine Formel beginnen, steht ein Hochkomma."
                    },
                ];
            }
            Self::Gltf | Self::Obj => {
                let gltf = self == Self::Gltf;
                u.wofuer = if gltf {
                    "Zum Ansehen im Browser, auf dem Handy und in Visualisierungen."
                } else {
                    "Für 3D-Programme, die nur einfache Netze lesen."
                };
                u.enthalten = format!("Alle Bauteile des Gebäudes als Dreiecksnetz in Metern, {geschosse}, mit Name und IFC-Kennung.");
                u.fehlt = fest(&["Räume als Körper", "Schichten und Eigenschaften", "Achsen, Maße und Texte", "Gelände"]);
                if !gltf {
                    u.fehlt.push("Farben".into());
                }
                u.fehlt.extend(z.modell_fehlt.iter().cloned());
                u.hinweise = vec![if gltf {
                    "Y zeigt in die Höhe, wie es glTF vorschreibt. Die Farben stehen für die Art des Bauteils."
                } else {
                    "Z zeigt in die Höhe. Beim Einlesen Z als Hochachse wählen."
                }];
                u.hinweise.push("Für den Austausch mit Bauteildaten ist IFC der richtige Weg.");
            }
            Self::Dwg => {
                u.wofuer = "Dateiformat von AutoCAD.";
                u.enthalten = "Nichts, die Ausgabe ist gesperrt.".into();
                u.gesperrt = Some(DWG_SPERRE);
            }
        }
        u
    }
}

/// Begleittext für den Ordner mit allen Formaten.
pub(super) fn text(a: &Angaben, z: &Zahlen) -> String {
    let mut out = String::from("Umfang der ausgegebenen Dateien\r\n\r\n");
    for k in a.kopf(Achsen::Keine) {
        out.push_str(&k);
        out.push_str("\r\n");
    }
    for f in Format::ALLE {
        let u = f.umfang(z);
        out.push_str(&format!("\r\n{}\r\nWofür: {}\r\n", f.name(), u.wofuer));
        if let Some(g) = u.gesperrt {
            out.push_str(&format!("Gesperrt: {g}\r\n"));
            continue;
        }
        out.push_str(&format!("Enthalten: {}\r\nFehlt: {}\r\n", u.enthalten, u.fehlt.join("; ")));
        for h in u.hinweise {
            out.push_str(&format!("Hinweis: {h}\r\n"));
        }
    }
    out
}
