//! Fachbegriffe stammen ausschließlich aus den erzeugten Vektoransichten.
//! Freie Texte und Projektnamen werden nie maschinell umgeschrieben.
use super::*;
pub(super) fn datum(t: &str, lang: usize) -> String {
    let mut p = t.split('-');
    let (Some(y), Some(m), Some(d), None) = (p.next(), p.next(), p.next(), p.next()) else {
        return t.into();
    };
    match lang {
        0 => format!("{d}.{m}.{y}"),
        1 | 3 => format!("{d}/{m}/{y}"),
        _ => t.into(),
    }
}
const TERMS: &[[&str; 4]] = &[
    // DET-05: Beschriftung der Detailstufen, längere Begriffe zuerst.
    ["UK Sturz außen fertig", "Intradosso est. finito", "Outer head finished", "Linteau ext. fini"],
    ["UK Sturz innen fertig", "Intradosso int. finito", "Inner head finished", "Linteau int. fini"],
    ["OK Außenbank am Rahmen", "Davanzale est. al telaio", "Outer sill at frame", "Appui ext. au cadre"],
    ["OK Außenbank vorn", "Davanzale est. bordo", "Outer sill at nose", "Appui ext. au nez"],
    ["OK Innenbank", "Davanzale int.", "Inner sill top", "Appui int."],
    ["Innenfensterbank", "Davanzale int.", "Interior sill", "Appui intérieur"],
    ["UK Sturz roh", "Intradosso grezzo", "Structural head", "Linteau brut"],
    ["Brüstung roh", "Parapetto grezzo", "Structural sill", "Allège brute"],
    ["OK Sturz", "Estradosso architrave", "Lintel top", "Dessus linteau"],
    ["Rohbau außen aufgeweitet", "Foro strombato all'esterno", "Opening splayed outside", "Baie évasée dehors"],
    ["nicht dargestellt", "non rappresentato", "not shown", "non représenté"],
    ["Rohbaukante", "Bordo grezzo", "Structural edge", "Bord brut"],
    ["Bezug für Fuge und Laibung", "Riferimento giunto", "Datum for joint", "Référence du joint"],
    ["Stockmaß", "Telaio esterno", "Frame size", "Dormant"],
    ["UK Stock", "Telaio sotto", "Frame bottom", "Bas du dormant"],
    ["OK Stock", "Telaio sopra", "Frame top", "Haut du dormant"],
    ["UK Kasten", "Cassonetto sotto", "Box bottom", "Bas du coffre"],
    ["OK Kasten", "Cassonetto sopra", "Box top", "Haut du coffre"],
    ["Aufsatzkasten", "Cassonetto", "Top box", "Coffre"],
    ["Äußere Laibung fertig", "Spalletta est. finita", "Outer reveal finished", "Tableau ext. fini"],
    ["Innere Laibung fertig", "Spalletta int. finita", "Inner reveal finished", "Tableau int. fini"],
    ["mm ab Rohbau", "mm dal grezzo", "mm from structure", "mm du brut"],
    ["Fuge seitlich", "Giunto laterale", "Side joint", "Joint latéral"],
    ["Fuge oben", "Giunto superiore", "Top joint", "Joint haut"],
    ["Fuge unten", "Giunto inferiore", "Bottom joint", "Joint bas"],
    ["Anschlag seitlich", "Battuta laterale", "Side overlap", "Recouvrement latéral"],
    ["Anschlag oben", "Battuta superiore", "Top overlap", "Recouvrement haut"],
    ["Einbautiefe", "Arretramento", "Setback", "Retrait"],
    ["Rahmentiefe", "Spessore telaio", "Frame depth", "Épaisseur du cadre"],
    ["Verlauf schematisch", "Schematico", "Schematic", "Schématique"],
    ["Eingabe", "Inserito", "Entered", "Saisi"],
    ["Fenstertyp", "Tipo finestra", "Window type", "Type de fenêtre"],
    ["Fensterdetail", "Dettaglio finestra", "Window detail", "Détail fenêtre"],
    ["Wandaufbau", "Stratigrafia", "Wall build-up", "Paroi"],
    ["Vorlage", "Modello base", "Template", "Modèle"],
    ["Annahme", "ipotesi", "assumed", "hypothèse"],
    ["Höhen ab OK Fertigboden", "Quote dal pavimento finito", "Levels from finished floor", "Niveaux depuis le sol fini"],
    ["Vor Ausführung klären", "Da chiarire prima dei lavori", "Resolve before construction", "À clarifier avant travaux"],
    ["offene Angaben", "dati mancanti", "open items", "données manquantes"],
    ["Konflikte", "Conflitti", "Conflicts", "Conflits"],
    [
        "Boden und Decke schematisch",
        "Solaio schematico",
        "Schematic floors",
        "Planchers schématiques",
    ],
    [
        "Maße und Höhen in m",
        "Quote in m",
        "Dimensions in m",
        "Cotes en m",
    ],
    ["Maße in mm", "Quote in mm", "Sizes in mm", "Cotes en mm"],
    ["Maße in m", "Quote in m", "Sizes in m", "Cotes en m"],
    ["Höhen in m", "Livelli in m", "Levels in m", "Niveaux en m"],
    [
        "Flächen in m²",
        "Aree in m²",
        "Areas in m²",
        "Surfaces en m²",
    ],
    [
        "Schlagregendichtes Band",
        "Nastro antipioggia",
        "Weather seal",
        "Bande pare-pluie",
    ],
    [
        "Außenfensterbank",
        "Davanzale est.",
        "Exterior sill",
        "Appui extérieur",
    ],
    [
        "Außen → innen",
        "Esterno → interno",
        "Outside → inside",
        "Extérieur → intérieur",
    ],
    [
        "Anschluss außen",
        "Nodo esterno",
        "Outer joint",
        "Joint extérieur",
    ],
    [
        "Anschluss innen",
        "Nodo interno",
        "Inner joint",
        "Joint intérieur",
    ],
    ["AUSSEN", "ESTERNO", "OUTSIDE", "EXTÉRIEUR"],
    ["INNEN", "INTERNO", "INSIDE", "INTÉRIEUR"],
    ["Außenputz", "Intonaco est.", "Render", "Enduit ext."],
    ["Innenputz", "Intonaco int.", "Plaster", "Enduit int."],
    [
        "Dämmung durchgehend",
        "Isolante continuo",
        "Continuous insulation",
        "Isolation continue",
    ],
    ["Perimeter", "Perimetrale", "Perimeter", "Périphérie"],
    [
        "Mineralwolle",
        "Lana minerale",
        "Mineral wool",
        "Laine minérale",
    ],
    ["Holzfaser", "Fibra di legno", "Wood fibre", "Fibre de bois"],
    ["Mauerwerk", "Muratura", "Masonry", "Maçonnerie"],
    ["Stahlbeton", "C. armato", "Reinf. concrete", "Béton armé"],
    ["Brettsperrholz", "X-Lam", "CLT", "CLT"],
    [
        "Holz-Beton-Verbund",
        "Legno-calcestruzzo",
        "Timber–concrete",
        "Bois-béton",
    ],
    [
        "Stahlständer",
        "Montanti d’acciaio",
        "Steel studs",
        "Montants d’acier",
    ],
    ["Abstandhalter", "Distanziatore", "Spacer", "Intercalaire"],
    ["Achsfläche", "Area assi", "Axis area", "Surface axiale"],
    [
        "Aktives Geschoss",
        "Piano attivo",
        "Active floor",
        "Niveau actif",
    ],
    ["Aluminium", "Alluminio", "Aluminium", "Aluminium"],
    [
        "Außendichtung",
        "Guarnizione est.",
        "Outer seal",
        "Joint extérieur",
    ],
    ["Band außen", "Nastro est.", "Outer tape", "Bande ext."],
    ["Bautiefe", "Profondità", "Frame depth", "Profondeur"],
    ["Blendrahmen", "Telaio fisso", "Fixed frame", "Dormant"],
    ["Bodenaufbau", "Pavimento", "Floor layers", "Plancher"],
    ["Bodenplatte", "Platea", "Base slab", "Radier"],
    ["Brüstung", "Parapetto", "Sill level", "Allège"],
    ["Dachplatte", "Copertura", "Roof slab", "Dalle toiture"],
    ["Überdämmung", "Risvolto", "Overlap", "Recouvrement"],
    ["Dämmung", "Isolante", "Insulation", "Isolation"],
    [
        "Deckenauflager",
        "Appoggio solaio",
        "Slab bearing",
        "Appui dalle",
    ],
    [
        "Deckenputz",
        "Intonaco soff.",
        "Ceiling plaster",
        "Enduit plafond",
    ],
    ["Dreifach", "Triplo", "Triple", "Triple"],
    [
        "Druckdämmung",
        "Isolante rigido",
        "Rigid insulation",
        "Isolant rigide",
    ],
    ["Einrückung", "Rientro", "Setback", "Retrait"],
    ["Estrich", "Massetto", "Screed", "Chape"],
    ["Falz am Flügel", "Battuta anta", "Sash rebate", "Feuillure"],
    ["Flügelprofil", "Profilo anta", "Sash profile", "Ouvrant"],
    [
        "Montagefuge",
        "Giunto posa",
        "Fitting joint",
        "Joint de pose",
    ],
    ["Fuge", "Fuga", "Gap", "Joint"],
    ["Gedämmt", "Isolato", "Insulated", "Isolé"],
    ["Gelände", "Terreno", "Ground", "Terrain"],
    [
        "Glasleiste innen",
        "Fermavetro int.",
        "Inside bead",
        "Parclose int.",
    ],
    ["Glasleiste", "Fermavetro", "Bead", "Parclose"],
    ["Glasrand", "Bordo vetro", "Glass edge", "Bord vitrage"],
    [
        "Isolierglas",
        "Vetro isolante",
        "Insulating glass",
        "Vitrage isolant",
    ],
    ["Kiesstreifen", "Ghiaia", "Gravel", "Gravier"],
    ["Laibung", "Spalletta", "Jamb", "Tableau"],
    [
        "Lichte Höhe",
        "Altezza netta",
        "Clear height",
        "Hauteur libre",
    ],
    [
        "Luftdichtes Band",
        "Nastro di tenuta",
        "Airtight tape",
        "Bande étanche",
    ],
    ["OK Dach", "Copertura", "Roof top", "Toiture"],
    [
        "OK Fertigboden",
        "Pav. finito",
        "Finished floor",
        "Sol fini",
    ],
    ["OK First", "Colmo", "Ridge", "Faîtage"],
    // PLN-05: Koten der Dächer in Schnitt und Ansicht.
    ["Traufe", "Gronda", "Eaves", "Égout"],
    ["Dachrand", "Bordo tetto", "Roof edge", "Rive"],
    ["Hochpunkt", "Punto alto", "High point", "Point haut"],
    ["OK Rohdecke", "Estradosso", "Slab top", "Haut dalle"],
    ["OK Wand", "Testa muro", "Wall top", "Haut mur"],
    ["Parkett", "Parquet", "Parquet", "Parquet"],
    ["Profilkammer", "Camera", "Profile cavity", "Chambre"],
    ["Randstreifen", "Fascia", "Edge strip", "Bande de rive"],
    ["Raumseitig", "Interno", "Room side", "Intérieur"],
    [
        "Rohbauöffnung",
        "Foro grezzo",
        "Rough opening",
        "Baie brute",
    ],
    [
        "Sockelabdichtung",
        "Guaina zoccolo",
        "Base seal",
        "Étanchéité basse",
    ],
    ["Sturzbereich", "Architrave", "Lintel", "Linteau"],
    ["Tragplatte", "Soletta", "Slab", "Dalle"],
    ["Tragschicht", "Struttura", "Core", "Structure"],
    ["Trittschall", "Anticalpestio", "Impact layer", "Acoustique"],
    ["Tropfkante", "Gocciolatoio", "Drip edge", "Larmier"],
    ["Überstand", "Sporgenza", "Projection", "Saillie"],
    ["UK Bodenplatte", "Intradosso", "Slab base", "Bas radier"],
    ["UK Decke", "Intradosso", "Soffit", "Sous-face"],
    ["UK Rohdecke", "Intradosso", "Slab base", "Sous-face"],
    ["UK Platte", "Intradosso", "Slab base", "Sous-face"],
    ["UK Schachtgrube", "Fondo fossa", "Pit base", "Fond de fosse"],
    ["UK Sturz", "Intradosso", "Head", "Sous linteau"],
    ["Steigungen", "alzate", "risers", "hauteurs"],
    ["FFB", "PF", "FFL", "SF"],
    ["EG", "PT", "GF", "RDC"],
    [". OG", "° P", " FL", "e étage"],
];
pub(super) fn label(t: &str, lang: usize, numbers: usize) -> String {
    let mut out = t.to_owned();
    if lang != 0 {
        for row in TERMS {
            if out.contains(row[0]) {
                out = out.replace(row[0], row[lang]);
            }
        }
    }
    let mut chars: Vec<_> = out.chars().collect();
    for i in 1..chars.len().saturating_sub(1) {
        if matches!(chars[i], '.' | ',')
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
        {
            chars[i] = if numbers == 2 { '.' } else { ',' };
        }
    }
    chars.into_iter().collect()
}
/// Sprache und Zahlenform für Zeichnungen, die ihre Texte selbst übersetzen,
/// damit Umbruch und Abstände zum fertigen Wortlaut passen (DET-03, DET-04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sprache {
    /// 0 Deutsch, 1 Italienisch, 2 Englisch, 3 Französisch.
    pub lang: usize,
    /// Wie `lang`, für das Dezimalzeichen.
    pub zahlen: usize,
}
impl Sprache {
    /// Dieselbe Sprache für Wörter und Zahlen.
    pub(crate) fn neu(lang: usize) -> Self {
        let lang = lang.min(LANG.len() - 1);
        Self { lang, zahlen: lang }
    }
    /// Fachbegriffe der erzeugten Zeichnungen, wie auf jedem anderen Blatt.
    pub(crate) fn begriff(self, t: &str) -> String {
        label(t, self.lang, self.zahlen)
    }
}
pub(super) fn settings(ui: &mut Ui, s: &mut Sheets, m: &Meta) {
    let mut ui_lang = m.clone();
    ui_lang.lang = s.ui;
    let u = |de, it, en, fr| ui_lang.t(de, it, en, fr);
    ui.collapsing(u("Sprachen und Druck","Lingue e stampa","Languages and print","Langues et impression"),|ui|{
        Grid::new("paper-langs").spacing(vec2(5.,4.)).show(ui,|ui|{
            ui.label(txt(u("Bedienung","Comandi","Interface","Interface")));
            ComboBox::from_id_salt("paper-ui").width(97.).selected_text(LANG[s.ui]).show_ui(ui,|ui|{
                for (i,&l) in LANG.iter().enumerate(){ui.selectable_value(&mut s.ui,i,l);}
            });
            ui.end_row();
            for (i,(title,lang)) in [
                (u("Begriffe","Termini","Terms","Termes"),&mut s.terms),
                (u("Datum","Data","Date","Date"),&mut s.dates),
                (u("Zahlen","Numeri","Numbers","Nombres"),&mut s.numbers),
                (u("Zweitsprache","Bilingue","Bilingual","Bilingue"),&mut s.secondary)
            ].into_iter().enumerate(){
                ui.label(txt(title));
                let none=if i==3{"–"}else{LANG[m.lang]};
                ComboBox::from_id_salt(("language",i)).width(97.).selected_text(lang.map_or(none,|j|LANG[j])).show_ui(ui,|ui|{
                    ui.selectable_value(lang,None,if i==3{"–"}else{u("Projekt","Progetto","Project","Projet")});
                    for (j,&l) in LANG.iter().enumerate(){ui.selectable_value(lang,Some(j),l);}
                });
                ui.end_row();
            }
        });
        ui.label(txt(u("Zweisprachige Ansichtstitel. Freitexte bleiben erhalten. Bei 100 % am Balken nachmessen.","Titoli bilingui. Testi liberi invariati. Controllare la scala al 100 %.","Bilingual view titles. User text is preserved. Measure the bar at 100%.","Titres bilingues. Textes libres conservés. Mesurer la barre à 100 %.")));
    });
}
