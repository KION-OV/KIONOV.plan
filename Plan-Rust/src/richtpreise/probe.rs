//! Kleiner erfundener Prüfkatalog im Aufbau der amtlichen Dateien. Texte,
//! Kodexe und Preise sind frei erfunden und stammen aus keinem Verzeichnis.
use super::{
    bestand,
    einlesen::{self, Datei, Fortschritt},
    Katalog, R,
};
use std::{
    fmt::Write as _,
    io::Write as _,
    sync::{Arc, Once},
};

/// Eine erfundene Position, Texte jeweils Deutsch und Italienisch.
#[derive(Clone)]
pub(crate) struct Zeile {
    pub stamm: &'static str,
    pub gruppe: [&'static str; 2],
    pub haupt: [&'static str; 2],
    pub kurz: [&'static str; 2],
    pub lang: [&'static str; 2],
    pub einheit: [&'static str; 2],
    /// 0 steht wie im Original für einen fehlenden Preis.
    pub cent: i64,
    pub umweltkriterien: bool,
    /// Lohn in Cent, Lohnanteil und Sicherheit.
    pub analyse: Option<(&'static str, &'static str, &'static str)>,
}
#[allow(clippy::too_many_arguments)]
fn zeile(
    stamm: &'static str,
    gruppe: [&'static str; 2],
    haupt: [&'static str; 2],
    kurz: [&'static str; 2],
    lang: [&'static str; 2],
    einheit: [&'static str; 2],
    cent: i64,
) -> Zeile {
    Zeile { stamm, gruppe, haupt, kurz, lang, einheit, cent, umweltkriterien: false, analyse: None }
}
pub(crate) fn zeilen() -> Vec<Zeile> {
    const BETON: [&str; 2] = ["Beton", "Calcestruzzo"];
    const DAEMMUNG: [&str; 2] = ["Dämmung", "Isolamento"];
    const STAHL: [&str; 2] = ["Stahl", "Acciaio"];
    const FENSTER: [&str; 2] = ["Fenster", "Finestre"];
    const M3: [&str; 2] = ["m3", "m3"];
    const M2: [&str; 2] = ["m2", "m2"];
    let mut z = vec![
        zeile("01.01.01.01.A", ["Löhne", "Paghe"], ["Musterlohn", "Paga di prova"], ["Fachkraft", "Operaio"], ["Erfundene Fachkraft je Stunde", "Operaio inventato all'ora"], ["h", "h"], 4000),
        zeile("02.01.01.01.A", BETON, ["Musterwand", "Muro di prova"], ["Festigkeit eins", "Resistenza uno"], ["Erfundene Wand mit Festigkeit eins", "Muro inventato, resistenza uno"], M3, 20000),
        zeile("02.01.01.01.B", BETON, ["Musterwand", "Muro di prova"], ["Festigkeit zwei", "Resistenza due"], ["Erfundene Wand mit Festigkeit zwei", "Muro inventato, resistenza due"], M3, 0),
        zeile("02.01.02.01.A", ["Schalung", "Casseri"], ["Musterschalung", "Cassero di prova"], ["glatt", "liscio"], ["Erfundene glatte Schalung", "Cassero liscio inventato"], M2, 3550),
        zeile("02.02.01.01.A", DAEMMUNG, ["Musterplatte", "Pannello di prova"], ["Platte je Zentimeter", "Pannello al centimetro"], ["Erfundene Platte gegen Kälte", "Pannello inventato contro l'umidità"], ["m2/cm", "m2/cm"], 125),
        zeile("02.02.01.01.B", DAEMMUNG, ["Musterplatte", "Pannello di prova"], ["Vlies", "Tessuto"], ["Erfundenes Vlies", "Tessuto inventato"], M2, 410),
        zeile("02.03.01.01.A", STAHL, ["Musterstahl", "Acciaio di prova"], ["Stab", "Barra"], ["Erfundener Stab", "Barra inventata"], ["kg", "kg"], 180),
        zeile("02.03.01.01.B", STAHL, ["Musterstahl", "Acciaio di prova"], ["Matte", "Rete"], ["Erfundene Matte", "Rete inventata"], ["t", "t"], 150_000),
        zeile("03.01.01.01.A", FENSTER, ["Musterfenster", "Finestra di prova"], ["einflügelig", "un'anta"], ["Erfundenes Fenster mit einem Flügel", "Finestra inventata a un'anta"], ["St", "cad"], 62_000),
        zeile("03.01.01.01.B", FENSTER, ["Musterfenster", "Finestra di prova"], ["Zuschlag Farbe", "Sovrapprezzo colore"], ["Erfundener Zuschlag", "Sovrapprezzo inventato"], ["%", "%"], 1680),
        zeile("03.02.01.01.A", ["Rohre", "Tubi"], ["Musterrohr", "Tubo di prova"], ["dünn", "sottile"], ["Erfundenes dünnes Rohr", "Tubo sottile inventato"], ["m", "m"], 1200),
        zeile("03.03.01.01.A", ["Einrichtung", "Allestimento"], ["Musterplatz", "Cantiere di prova"], ["pauschal", "a corpo"], ["Erfundene Pauschale", "Importo inventato a corpo"], ["psch", "a c"], 90_000),
    ];
    z[1].analyse = Some(("64.00", "32.00", "3.47"));
    z[4].umweltkriterien = true;
    z
}

fn euro(cent: i64) -> String {
    format!("{}.{:02}", cent / 100, cent % 100)
}
/// Eine Sprachfassung, 0 für Deutsch und 1 für Italienisch.
pub(crate) fn xml(jahr: u16, sprache: usize, zeilen: &[Zeile]) -> String {
    let kapitel = [
        ["Musterlöhne", "Musterbau", "Musterausbau"],
        ["Paghe di prova", "Opere di prova", "Finiture di prova"],
    ];
    let mut x = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<EASY:Prezzario xmlns:EASY="https://prezzario.provincia.bz.it/prezzario.xsd">
<EASY:intestazione autore="Erfundenes Prüfamt" versione="0.2">
<EASY:dettaglio anno="{jahr}" versione="0" area="Prüfung"/>
<EASY:copyright tipo="CC BY 3.0" descrizione="Creative commons: CC BY"/>
</EASY:intestazione><EASY:Contenuto>"#
    );
    for z in zeilen {
        // Andere Fächer prüfen auch mit Kodexen aus weiteren Kapiteln.
        let nr = z.stamm[..2].parse::<usize>().unwrap();
        let k = kapitel[sprache].get(nr - 1).copied().unwrap_or(["Musterarbeiten", "Lavori di prova"][sprache]);
        let cam = u8::from(z.umweltkriterien);
        let _ = write!(x, r#"<EASY:Articolo cam="{cam}" codice="TST{}_{}">"#, jahr % 100, z.stamm);
        for (i, (kurz, lang)) in [
            (k, format!("{k} mit Vorbemerkung")),
            (z.gruppe[sprache], z.gruppe[sprache].into()),
            (z.gruppe[sprache], z.gruppe[sprache].into()),
            (z.haupt[sprache], z.haupt[sprache].into()),
            (z.kurz[sprache], z.lang[sprache].into()),
        ]
        .into_iter()
        .enumerate()
        {
            let n = i + 1;
            let _ = write!(x, r#"<EASY:livello{n} descrizionebreve="{kurz}"><![CDATA[{lang}]]></EASY:livello{n}>"#);
        }
        let netto = (z.cent * 1000 + 632) / 1265;
        let spesen = (netto * 15 + 50) / 100;
        let _ = write!(
            x,
            "<EASY:um><![CDATA[{}]]></EASY:um><EASY:prezzo>{}</EASY:prezzo><EASY:prezzosenzasgutil>{}</EASY:prezzosenzasgutil><EASY:spesegenerali>{}</EASY:spesegenerali><EASY:utilidiimpresa>{}</EASY:utilidiimpresa>",
            z.einheit[sprache], euro(z.cent), euro(netto), euro(spesen), euro(z.cent - netto - spesen)
        );
        if let Some((lohn, anteil, sicherheit)) = z.analyse {
            let _ = write!(
                x,
                r#"<EASY:Analisi><EASY:prezzo>999.99</EASY:prezzo><EASY:incidenzamanodopera valore="{lohn}" percentuale="{anteil}"/><EASY:onerisicurezza valore="{sicherheit}" percentuale="5.06"/></EASY:Analisi>"#
            );
        }
        x.push_str("</EASY:Articolo>\n");
    }
    x.push_str("</EASY:Contenuto></EASY:Prezzario>");
    x
}
/// ZIP-Archiv mit einer Datei, wie es das Land anbietet.
pub(crate) fn zip(name: &str, inhalt: &[u8]) -> Vec<u8> {
    let mut d = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    d.write_all(inhalt).unwrap();
    let gepackt = d.finish().unwrap();
    let crc = crc32fast::hash(inhalt);
    let gemeinsam = |aus: &mut Vec<u8>| {
        for v in [20u16, 0, 8, 0, 0] {
            aus.extend(v.to_le_bytes());
        }
        for v in [crc, gepackt.len() as u32, inhalt.len() as u32] {
            aus.extend(v.to_le_bytes());
        }
        aus.extend((name.len() as u16).to_le_bytes());
        aus.extend(0u16.to_le_bytes());
    };
    let mut aus = b"PK\x03\x04".to_vec();
    gemeinsam(&mut aus);
    aus.extend(name.as_bytes());
    aus.extend(&gepackt);
    let verzeichnis = aus.len() as u32;
    aus.extend(b"PK\x01\x02\x14\x00");
    gemeinsam(&mut aus);
    aus.extend([0; 14]);
    aus.extend(name.as_bytes());
    let laenge = aus.len() as u32 - verzeichnis;
    aus.extend(b"PK\x05\x06\x00\x00\x00\x00\x01\x00\x01\x00");
    aus.extend(laenge.to_le_bytes());
    aus.extend(verzeichnis.to_le_bytes());
    aus.extend([0; 2]);
    aus
}
pub(crate) fn datei(name: &str, bytes: impl Into<Vec<u8>>) -> Datei {
    Datei { name: name.into(), bytes: bytes.into() }
}
pub(crate) fn bauen(jahr: u16, zeilen: &[Zeile]) -> R<Katalog> {
    einlesen::katalog(
        &[
            datei("pruef-de.xml", xml(jahr, 0, zeilen)),
            datei("pruef-it.xml", xml(jahr, 1, zeilen)),
        ],
        &Fortschritt::default(),
    )
}
/// Der Prüfkatalog 2026, für alle Tests im gemeinsamen Bestand geladen.
pub(crate) fn geladen() -> Arc<Katalog> {
    static EINMAL: Once = Once::new();
    EINMAL.call_once(|| bestand::aufnehmen(Arc::new(bauen(2026, &zeilen()).unwrap())));
    bestand::neueste().unwrap()
}
