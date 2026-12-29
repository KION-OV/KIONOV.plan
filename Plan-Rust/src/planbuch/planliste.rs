//! PLN-18 · Planliste mit Index und Datum aller Blätter. Sie liest das
//! Planbuch selbst und nicht das Modell. Eine Änderung am Modell macht sie
//! deshalb nie alt, ein neuer Index an einem anderen Blatt schon.
use super::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use super::*;
use crate::planblatt::width;

pub(super) const NAME: &str = "planliste";
pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "P",
    massstaebe: &[1],
    titel: |m, _, _| m.t("Planliste", "Elenco elaborati", "Drawing list", "Liste des plans").into(),
    angebot: |_, _| vec![Angebot { objekt: String::new(), massstab: 1, im_satz: false }],
    zeichnen: nur_im_planbuch,
    ausfuehrung: true,
};
/// Die Vorlage kennt keine Blätter. Das Planbuch ruft [`zeichnung`] auf.
fn nur_im_planbuch(_: &Vorlage<'_>) -> Result<Zeichnung, String> {
    Err("Die Planliste entsteht im Planbuch.".into())
}
pub(super) fn quelle() -> Source {
    Source::Fach(NAME.into(), String::new())
}
pub(super) fn ist(q: &Source) -> bool {
    matches!(q, Source::Fach(art, _) if art == NAME)
}
/// Tabellen haben keinen Maßstab.
pub(super) fn ohne_massstab(q: &Source) -> bool {
    let nur_liste = |art: &str| blattarten::finden(art).is_some_and(|a| a.massstaebe == [1]); // PLN-06
    matches!(q, Source::Liste(_)) || matches!(q, Source::Fach(art, _) if nur_liste(art))
}
/// Blatt, auf dem die Planliste steht.
pub(super) fn auf(p: &Sheet) -> bool {
    p.views.iter().any(|v| ist(&v.source))
}

const TINTE: u32 = 0x172b3b;
const GRAU: u32 = 0x526775;
const LINIE: u32 = 0x8fa3ad;
/// Nummer, Planinhalt, Maßstab, Format, Index, Datum, Freigabe.
const SPALTEN: [f32; 7] = [20., 66., 18., 20., 13., 21., 32.];
pub(super) const BREITE: f32 = 190.;
const KOPF: f32 = 7.;
const ZEILE: f32 = 6.;
/// So viele Zeilen stehen untereinander, damit auch A3 reicht.
pub(super) const ZEILEN: usize = 40;
const LUECKE: f32 = 6.;

/// Zeile der Planliste. Leere Texte heißen: Die Angabe gibt es noch nicht.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Zeile {
    pub nr: String,
    pub name: String,
    pub massstab: String,
    pub format: String,
    pub index: String,
    /// Tag der Ausgabe mit diesem Index.
    pub datum: Option<String>,
    pub freigabe: Freigabestand,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Freigabestand {
    Entwurf,
    NichtAusgegeben,
    Offen,
    Von(String),
}
pub(super) fn zeilen(s: &Sheets) -> Vec<Zeile> {
    let mut out: Vec<(bool, Zeile)> = s
        .pages
        .iter()
        .map(|p| {
            let mut m: Vec<u32> = p.views.iter().filter(|v| !ohne_massstab(&v.source)).map(|v| v.scale).collect();
            m.sort_unstable();
            m.dedup();
            let ausgabe = p.revisionen.last().filter(|r| r.index == p.index);
            let vermerk = p.ausfuehrung.as_ref().and_then(|a| a.freigabe.as_ref()).filter(|v| v.index == p.index);
            let freigabe = match (&p.ausfuehrung, vermerk, ausgabe) {
                (None, ..) => Freigabestand::Entwurf,
                (_, Some(v), _) => Freigabestand::Von(v.person.clone()),
                (_, _, None) => Freigabestand::NichtAusgegeben,
                _ => Freigabestand::Offen,
            };
            let zeile = Zeile {
                nr: p.nr.clone(),
                name: p.name.clone(),
                massstab: m.iter().map(|m| format!("1:{m}")).collect::<Vec<_>>().join(", "),
                format: p.formatname(),
                index: p.index.clone(),
                datum: ausgabe.map(|r| r.datum.clone()),
                freigabe,
            };
            (p.ausfuehrung.is_none(), zeile)
        })
        .collect();
    // Ausführungspläne zuerst, sonst die Reihenfolge des Planbuchs.
    out.sort_by_key(|z| z.0);
    out.into_iter().map(|z| z.1).collect()
}

/// Was eine Freigabe der Planliste umfasst. Datum und Freigabe der Blätter
/// ändern sich mit jeder Ausgabe und gehören nicht dazu.
pub(super) fn inhalt(s: &Sheets) -> String {
    let z: Vec<_> = zeilen(s).into_iter().map(|z| (z.nr, z.name, z.massstab, z.format, z.index)).collect();
    super::revision::digest(&z)
}

pub(super) fn zeichnung(s: &Sheets, m: &Meta, datum: usize) -> Drawing {
    let mut d = Drawing::default();
    let zeilen = zeilen(s);
    for (i, teil) in zeilen.chunks(ZEILEN).enumerate() {
        tabelle(&mut d, i as f32 * (BREITE + LUECKE), teil, m, datum);
    }
    d
}
fn tabelle(d: &mut Drawing, x0: f32, zeilen: &[Zeile], m: &Meta, datum: usize) {
    let kanten: Vec<f32> = SPALTEN
        .iter()
        .scan(x0, |x, b| {
            let da = *x;
            *x += b;
            Some(da)
        })
        .collect();
    let unten = KOPF + ZEILE * zeilen.len() as f32;
    d.border(Rect::from_min_max(pos2(x0, 0.), pos2(x0 + BREITE, unten)), TINTE, 0.35);
    for x in &kanten[1..] {
        d.line(pos2(*x, 0.), pos2(*x, unten), 0.13, LINIE);
    }
    let mut schreiben = |i: usize, y: f32, t: &str, farbe: u32, fett: bool| {
        let platz = SPALTEN[i] - 3.;
        if width(t, 2.5, fett) * 1.08 > platz {
            d.field(kanten[i] + 1.5, y, t, 2.5, platz / 1.08, fett);
        } else {
            d.text(kanten[i] + 1.5, y, t, 2.5, farbe, fett, -1);
        }
    };
    let kopf = [
        m.t("Nummer", "Numero", "Number", "Numéro"),
        m.t("Planinhalt", "Contenuto", "Title", "Contenu"),
        m.t("Maßstab", "Scala", "Scale", "Échelle"),
        m.t("Format", "Formato", "Size", "Format"),
        m.t("Index", "Indice", "Rev.", "Indice"),
        m.t("Datum", "Data", "Date", "Date"),
        m.t("Freigegeben von", "Approvato da", "Approved by", "Approuvé par"),
    ];
    for (i, t) in kopf.into_iter().enumerate() {
        schreiben(i, KOPF * 0.5, t, GRAU, true);
    }
    for (n, z) in zeilen.iter().enumerate() {
        let y = KOPF + ZEILE * (n as f32 + 0.5);
        let tag = z.datum.as_ref().map_or_else(|| "–".to_owned(), |t| super::sprache::datum(t, datum));
        let freigabe = match &z.freigabe {
            Freigabestand::Entwurf => m.t("Entwurf", "Bozza", "Draft", "Étude"),
            Freigabestand::NichtAusgegeben => m.t("nicht ausgegeben", "non emesso", "not issued", "non émis"),
            Freigabestand::Offen => m.t("nicht freigegeben", "non approvato", "not approved", "non approuvé"),
            Freigabestand::Von(p) => p,
        };
        let texte = [z.nr.as_str(), z.name.as_str(), if z.massstab.is_empty() { "–" } else { z.massstab.as_str() }, z.format.as_str(), z.index.as_str(), tag.as_str(), freigabe];
        for (i, t) in texte.into_iter().enumerate() {
            let farbe = if i == 6 && !matches!(z.freigabe, Freigabestand::Von(_)) { GRAU } else { TINTE };
            schreiben(i, y, t, farbe, i == 0 || i == 4);
        }
    }
    for n in 0..zeilen.len() {
        let y = KOPF + ZEILE * n as f32;
        let (breite, farbe) = if n == 0 { (0.35, TINTE) } else { (0.13, LINIE) };
        d.line(pos2(x0, y), pos2(x0 + BREITE, y), breite, farbe);
    }
}
