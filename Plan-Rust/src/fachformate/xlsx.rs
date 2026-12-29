//! Kleiner Schreiber für XLSX nach ECMA-376. Jede Liste wird ein
//! Tabellenblatt mit denselben Zeilen wie in der CSV-Datei.
//!
//! Zellen enthalten nur Text oder Zahlen, nie eine Formel. Text, der wie eine
//! Formel beginnt, trägt zusätzlich das Kennzeichen „als Text eingegeben“,
//! damit ihn auch eine spätere Bearbeitung nicht zur Formel macht.
use crate::{ausgabe::Meta, mengen::Table};
use std::{collections::BTreeSet, fmt::Write as _, io::Write as _};

/// Grenzen eines Tabellenblatts.
const ZEILEN: usize = 1_048_576;
const SPALTEN: usize = 16_384;
const ZEICHEN: usize = 32_767;
const BLATTNAME: usize = 31;
/// Titel, Projekt, Verfasser und Hinweis stehen über den Spaltennamen.
const KOPF: usize = 4;

// Zellformate in der Reihenfolge von `cellXfs`.
const TEXT: usize = 0;
const FETT: usize = 1;
const GESCHUETZT: usize = 2;
/// Ab hier Zahlen mit 0 bis 6 Nachkommastellen.
const ZAHL: usize = 3;
const STELLEN: usize = 6;

pub(crate) fn schreiben(tabellen: &[&Table], m: &Meta) -> Result<Vec<u8>, String> {
    if tabellen.is_empty() {
        return Err("Für die Arbeitsmappe fehlt eine Liste.".into());
    }
    let namen = blattnamen(tabellen);
    let mut dateien = vec![
        ("[Content_Types].xml".to_owned(), inhaltstypen(tabellen.len())),
        ("_rels/.rels".into(), BEZUEGE.into()),
        ("docProps/core.xml".into(), eigenschaften(m)),
        ("xl/workbook.xml".into(), mappe(&namen)),
        ("xl/_rels/workbook.xml.rels".into(), mappenbezuege(tabellen.len())),
        ("xl/styles.xml".into(), formate()),
    ];
    for (i, t) in tabellen.iter().enumerate() {
        dateien.push((format!("xl/worksheets/sheet{}.xml", i + 1), blatt(t, m)?));
    }
    zip(&dateien)
}

const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const HAUPT: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const BEZUG: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const BEZUEGE: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>",
    "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>",
    "</Relationships>"
);

fn inhaltstypen(n: usize) -> String {
    let art = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let mut s = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"{art}.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"{art}.styles+xml\"/>"
    );
    for i in 1..=n {
        let _ = write!(s, "<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"{art}.worksheet+xml\"/>");
    }
    s + "</Types>"
}
fn eigenschaften(m: &Meta) -> String {
    format!(
        "{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>",
        xml(&format!("{} · {} · {}", m.project, m.code, m.revision)),
        xml(&m.author)
    )
}
fn mappe(namen: &[String]) -> String {
    let mut s = format!("{XML}<workbook xmlns=\"{HAUPT}\" xmlns:r=\"{BEZUG}\"><sheets>");
    for (i, n) in namen.iter().enumerate() {
        let i = i + 1;
        let _ = write!(s, "<sheet name=\"{}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>", xml(n));
    }
    s + "</sheets></workbook>"
}
fn mappenbezuege(n: usize) -> String {
    let mut s = format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for i in 1..=n {
        let _ = write!(s, "<Relationship Id=\"rId{i}\" Type=\"{BEZUG}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>");
    }
    let _ = write!(s, "<Relationship Id=\"rId{}\" Type=\"{BEZUG}/styles\" Target=\"styles.xml\"/>", n + 1);
    s + "</Relationships>"
}
fn formate() -> String {
    let mut s = format!("{XML}<styleSheet xmlns=\"{HAUPT}\"><numFmts count=\"{}\">", STELLEN + 1);
    for n in 0..=STELLEN {
        let nach = if n == 0 { String::new() } else { format!(".{}", "0".repeat(n)) };
        let _ = write!(s, "<numFmt numFmtId=\"{}\" formatCode=\"0{nach}\"/>", 164 + n);
    }
    let _ = write!(
        s,
        "</numFmts><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font>\
         <font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
         <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
         <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
         <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
         <cellXfs count=\"{}\">\
         <xf numFmtId=\"49\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>\
         <xf numFmtId=\"49\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\"/>\
         <xf numFmtId=\"49\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" quotePrefix=\"1\" applyNumberFormat=\"1\"/>",
        ZAHL + STELLEN + 1
    );
    for n in 0..=STELLEN {
        let _ = write!(s, "<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>", 164 + n);
    }
    s + "</cellXfs></styleSheet>"
}

/// Höchstens 31 Zeichen, ohne die in Tabellenprogrammen gesperrten Zeichen
/// und jeder Name nur einmal, auch ohne Unterschied zwischen Groß und Klein.
fn blattnamen(tabellen: &[&Table]) -> Vec<String> {
    let mut belegt = BTreeSet::new();
    tabellen
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let rein: String = t
                .title
                .chars()
                .map(|c| if c.is_control() || "[]:*?/\\".contains(c) { ' ' } else { c })
                .collect();
            let rein = rein.trim().trim_matches('\'').trim();
            let rein = if rein.is_empty() { format!("Liste {}", i + 1) } else { rein.to_owned() };
            let mut nr = 1;
            loop {
                let zusatz = if nr == 1 { String::new() } else { format!(" ({nr})") };
                let mut name = String::new();
                // Tabellenprogramme zählen UTF-16-Einheiten.
                let platz = BLATTNAME - zusatz.len();
                for c in rein.chars() {
                    if name.encode_utf16().count() + c.len_utf16() > platz {
                        break;
                    }
                    name.push(c);
                }
                let name = format!("{}{zusatz}", name.trim_end().trim_end_matches('\''));
                if belegt.insert(name.to_lowercase()) {
                    break name;
                }
                nr += 1;
            }
        })
        .collect()
}

/// Zeichen für XML 1.0. Die Folge `_x0041_` wäre in XLSX ein Zeichencode,
/// deshalb steht ihr Unterstrich selbst als Code da.
fn xml(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for (i, c) in t.char_indices() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '_' if zeichencode(&t.as_bytes()[i..]) => out.push_str("_x005F_"),
            '\u{fffe}' | '\u{ffff}' => out.push(' '),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}
fn zeichencode(b: &[u8]) -> bool {
    b.len() >= 7 && b[1] == b'x' && b[6] == b'_' && b[2..6].iter().all(u8::is_ascii_hexdigit)
}

/// Zahl in der Schreibweise des Projekts als Wert und Nachkommastellen.
fn zahl(t: &str, komma: char) -> Option<(String, usize)> {
    let (vorzeichen, rest) = t.strip_prefix('-').map_or(("", t), |r| ("-", r));
    let (ganz, nach) = rest.split_once(komma).map_or((rest, None), |(g, n)| (g, Some(n)));
    let ziffern = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !ziffern(ganz) || nach.is_some_and(|n| !ziffern(n)) {
        return None;
    }
    let stellen = nach.map_or(0, str::len);
    // Nummern mit führender Null und sehr lange Kennungen bleiben Text.
    if (ganz.len() > 1 && ganz.starts_with('0')) || ganz.len() + stellen > 15 || stellen > STELLEN {
        return None;
    }
    Some((nach.map_or_else(|| format!("{vorzeichen}{ganz}"), |n| format!("{vorzeichen}{ganz}.{n}")), stellen))
}

/// Eine Spalte enthält Zahlen, wenn jede gefüllte Zelle eine Zahl ist. Stehen
/// Nachkommastellen da, darf daneben auch Text wie „offen“ stehen. Ganze
/// Zahlen neben Text sind eher Nummern und bleiben Text.
fn zahlenspalte(t: &Table, i: usize, komma: char) -> bool {
    let (mut text, mut ganz, mut gebrochen, mut nummer) = (false, false, false, false);
    for z in t.rows.iter().filter_map(|r| r.get(i)).map(|z| z.trim()).filter(|z| !z.is_empty()) {
        match zahl(z, komma) {
            Some((_, 0)) => ganz = true,
            Some(_) => gebrochen = true,
            None => {
                text = true;
                nummer |= z.bytes().all(|b| b.is_ascii_digit());
            }
        }
    }
    !nummer && (gebrochen || (ganz && !text))
}

fn spalte(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.iter().rev().map(|&b| b as char).collect()
}
/// Beginnt der Text wie eine Formel?
fn formel(t: &str) -> bool {
    matches!(
        t.trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '\u{feff}' | '\u{200b}'..='\u{200d}' | '\u{2060}'))
            .chars()
            .next(),
        Some('=' | '+' | '-' | '@' | '＝' | '＋' | '－' | '＠')
    )
}

struct Blatt {
    out: String,
    zeile: usize,
    /// Breite je Spalte in Zeichen, aus Spaltennamen und Zeilen.
    breite: Vec<usize>,
}
impl Blatt {
    fn neue_zeile(&mut self) {
        self.zeile += 1;
        let _ = write!(self.out, "<row r=\"{}\">", self.zeile);
    }
    fn ende(&mut self) {
        self.out.push_str("</row>");
    }
    fn text(&mut self, i: usize, t: &str, format: usize) -> Result<(), String> {
        if t.is_empty() {
            return Ok(());
        }
        if t.encode_utf16().count() > ZEICHEN {
            return Err(format!("Zelle {}{} ist länger als {ZEICHEN} Zeichen.", spalte(i), self.zeile));
        }
        let format = if format == TEXT && formel(t) { GESCHUETZT } else { format };
        let _ = write!(
            self.out,
            "<c r=\"{}{}\" s=\"{format}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            spalte(i),
            self.zeile,
            xml(t)
        );
        Ok(())
    }
    fn zahl(&mut self, i: usize, wert: &str, stellen: usize) {
        let _ = write!(self.out, "<c r=\"{}{}\" s=\"{}\"><v>{wert}</v></c>", spalte(i), self.zeile, ZAHL + stellen);
    }
    fn messen(&mut self, i: usize, t: &str) {
        self.breite[i] = self.breite[i].max(t.chars().count()).min(60);
    }
}

fn blatt(t: &Table, m: &Meta) -> Result<String, String> {
    let n = t.rows.iter().map(Vec::len).chain([t.columns.len()]).max().unwrap_or(0);
    if n > SPALTEN || t.rows.len() + KOPF + 1 > ZEILEN {
        return Err(format!("Die Liste „{}“ ist für ein Tabellenblatt zu groß.", t.title));
    }
    let komma = if m.lang == 2 { '.' } else { ',' };
    let zahlen: Vec<bool> = (0..n).map(|i| zahlenspalte(t, i, komma)).collect();
    let mut b = Blatt { out: String::new(), zeile: 0, breite: vec![8; n] };
    let kopf: [Vec<(&str, usize)>; KOPF] = [
        vec![(t.title.as_str(), FETT)],
        vec![
            (m.t("Projekt", "Progetto", "Project", "Projet"), TEXT),
            (m.project.as_str(), TEXT),
            (m.t("Code", "Codice", "Code", "Code"), TEXT),
            (m.code.as_str(), TEXT),
            (m.t("Revision", "Revisione", "Revision", "Révision"), TEXT),
            (m.revision.as_str(), TEXT),
        ],
        vec![
            (m.t("Verfasser", "Autore", "Author", "Auteur"), TEXT),
            (m.author.as_str(), TEXT),
            (m.t("Datum", "Data", "Date", "Date"), TEXT),
            (m.date.as_str(), TEXT),
        ],
        vec![(m.t("Hinweis", "Nota", "Note", "Note"), TEXT), (t.info.as_str(), TEXT)],
    ];
    for zeile in kopf {
        b.neue_zeile();
        for (i, (text, format)) in zeile.into_iter().enumerate() {
            b.text(i, text, format)?;
        }
        b.ende();
    }
    b.neue_zeile();
    for (i, c) in t.columns.iter().enumerate() {
        b.messen(i, c);
        b.text(i, c, FETT)?;
    }
    b.ende();
    for r in &t.rows {
        b.neue_zeile();
        for (i, c) in r.iter().enumerate() {
            b.messen(i, c);
            match zahl(c.trim(), komma).filter(|_| zahlen[i]) {
                Some((wert, stellen)) => b.zahl(i, &wert, stellen),
                None => b.text(i, c, TEXT)?,
            }
        }
        b.ende();
    }
    let mut out = format!(
        "{XML}<worksheet xmlns=\"{HAUPT}\"><sheetViews><sheetView workbookViewId=\"0\">\
         <pane ySplit=\"{0}\" topLeftCell=\"A{1}\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>",
        KOPF + 1,
        KOPF + 2
    );
    if n > 0 {
        out.push_str("<cols>");
        for (i, w) in b.breite.iter().enumerate() {
            let _ = write!(out, "<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", i + 1, w + 2);
        }
        out.push_str("</cols>");
    }
    out.push_str("<sheetData>");
    out.push_str(&b.out);
    out.push_str("</sheetData></worksheet>");
    Ok(out)
}

/// ZIP mit gepackten Einträgen. Der Schreiber für BCF-Pakete packt nicht und
/// endet bei 32 MiB, das reicht für lange Listen nicht.
fn zip(dateien: &[(String, String)]) -> Result<Vec<u8>, String> {
    let (mut out, mut verzeichnis) = (Vec::new(), Vec::new());
    let kurz = |b: &mut Vec<u8>, n: u16| b.extend_from_slice(&n.to_le_bytes());
    let lang = |b: &mut Vec<u8>, n: u32| b.extend_from_slice(&n.to_le_bytes());
    let zu_gross = |_| "Die Arbeitsmappe ist zu groß.".to_owned();
    for (name, daten) in dateien {
        let mut p = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        p.write_all(daten.as_bytes()).map_err(|e| e.to_string())?;
        let gepackt = p.finish().map_err(|e| e.to_string())?;
        let ort = u32::try_from(out.len()).map_err(zu_gross)?;
        // Version 2.0, UTF-8-Namen, Deflate, Zeit 0 und Datum 1.1.1980.
        let mut k = Vec::new();
        for n in [20, 0x800, 8, 0, 33] {
            kurz(&mut k, n);
        }
        lang(&mut k, crc32fast::hash(daten.as_bytes()));
        lang(&mut k, u32::try_from(gepackt.len()).map_err(zu_gross)?);
        lang(&mut k, u32::try_from(daten.len()).map_err(zu_gross)?);
        kurz(&mut k, name.len() as u16);
        kurz(&mut k, 0);
        lang(&mut out, 0x0403_4b50);
        out.extend_from_slice(&k);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&gepackt);
        lang(&mut verzeichnis, 0x0201_4b50);
        kurz(&mut verzeichnis, 20);
        verzeichnis.extend_from_slice(&k);
        verzeichnis.extend_from_slice(&[0; 10]);
        lang(&mut verzeichnis, ort);
        verzeichnis.extend_from_slice(name.as_bytes());
    }
    let ort = u32::try_from(out.len()).map_err(zu_gross)?;
    let laenge = u32::try_from(verzeichnis.len()).map_err(zu_gross)?;
    let anzahl = u16::try_from(dateien.len()).map_err(zu_gross)?;
    out.extend_from_slice(&verzeichnis);
    lang(&mut out, 0x0605_4b50);
    lang(&mut out, 0);
    kurz(&mut out, anzahl);
    kurz(&mut out, anzahl);
    lang(&mut out, laenge);
    lang(&mut out, ort);
    kurz(&mut out, 0);
    Ok(out)
}
