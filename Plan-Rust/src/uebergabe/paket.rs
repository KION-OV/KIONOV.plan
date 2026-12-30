//! Schreibt ein Übergabepaket als Ordner mit Verzeichnis.
//!
//! Pläne kommen aus der geprüften Ausgabe des Planbuchs, Mengen und Kosten aus
//! demselben Projektstand. Manifest.json nennt jede Datei mit Umfang und
//! SHA-256. Eine Projektkopie liegt bei, damit sich das Paket ohne das
//! Ursprungsprojekt öffnen lässt.
use super::pruefung::{self, Fachfreigabe};
use super::*;
use crate::{
    ausgabe::{self, Files},
    kostenfortschreibung::angaben::tag,
    leistungsverzeichnis::angaben::Stand,
    mengen::{csv, number, Table},
    mitrechnung::kosten::euro,
    planbuch::uebergabe::{person, Ausgabestand},
    referenzen::sha256,
    tragwerksstand::Bestaetigung,
};
use std::path::{Path, PathBuf};

pub(super) const MANIFEST: &str = "Manifest.json";
pub(super) const ART: &str = "kionov-uebergabepaket";
pub(super) const SCHEMA: u32 = 1;
/// Größte einzelne Datei eines Pakets.
pub(super) const MAX: usize = 96 * 1024 * 1024;
const PROJEKT: &str = "Projekt.kionov.json";

/// Was eine Datei im Paket ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Rolle {
    Blatt,
    /// Manifest der Planbuch-Ausgabe, aus der die Blätter stammen.
    Planbuchausgabe,
    Aenderungen,
    Mengen,
    Kosten,
    Projekt,
    Uebersicht,
    Lizenz,
}
impl Rolle {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Blatt => "Blatt",
            Self::Planbuchausgabe => "Ausgabe des Planbuchs",
            Self::Aenderungen => "Änderungsbericht",
            Self::Mengen => "Mengen",
            Self::Kosten => "Kosten",
            Self::Projekt => "Projektkopie",
            Self::Uebersicht => "Übersicht",
            Self::Lizenz => "Schriftlizenz",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Projektangabe {
    pub uid: String,
    pub name: String,
    /// Nur bei mehreren Häusern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub haus: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Planausgabe {
    pub nummer: usize,
    pub datum: String,
    pub geprueft: String,
    pub manifest: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Blattangabe {
    pub nr: String,
    pub name: String,
    pub index: String,
    pub massstab: String,
    pub format: String,
    pub geprueft: String,
    pub datum: String,
    pub datei: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kostenangabe {
    pub stand: String,
    pub datum: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preisstand: Option<String>,
    pub waehrung: String,
    pub netto_cent: i64,
    /// Positionen ohne vollständigen Betrag.
    pub offen: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Datei {
    pub name: String,
    pub rolle: Rolle,
    pub bytes: usize,
    pub sha256: String,
}
/// Verzeichnis des Pakets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub schema: u32,
    pub art: String,
    pub zweck: Zweck,
    pub projekt: Projektangabe,
    pub ausgabe: Planausgabe,
    /// Tag, an dem das Paket geprüft und ausgegeben wurde, und durch wen.
    pub datum: String,
    pub geprueft: String,
    pub blaetter: Vec<Blattangabe>,
    pub kosten: Kostenangabe,
    pub freigaben: Vec<Fachfreigabe>,
    /// Fächer, die mit Begründung entfallen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entfallen: Vec<super::entfall::Angabe>,
    pub dateien: Vec<Datei>,
}

/// Name nur aus Buchstaben, Ziffern und Strichen. Er muss auf jedem Rechner
/// und in jedem Archiv gelten.
fn sicher(t: &str) -> String {
    let t: String = t.trim().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    if t.is_empty() {
        "ohne".into()
    } else {
        t
    }
}
pub(super) fn heute(book: &Book) -> String {
    let d = ausgabe::calendar();
    if ausgabe::date_ok(&d) {
        d
    } else {
        book.meta.date.clone()
    }
}

pub(super) fn offene(s: &Stand) -> usize {
    s.positionen.iter().filter(|p| p.teile.values().any(|t| t.cent.is_none())).count()
}
/// Kostenstand als Liste mit den Preisen seines Tages.
fn kostenliste(s: &Stand, book: &Book) -> R<String> {
    let k = s.kosten.as_ref().ok_or_else(|| format!("Der Kostenstand „{}“ enthält keine Beträge.", s.name))?;
    let mut m = book.meta.clone();
    m.lang = 0; // Die Texte der Positionen sind deutsch.
    let zahl = |v: Option<f64>, stellen: usize| v.map_or_else(|| "offen".into(), |v| number(&m, v, stellen));
    let zeile = |p: &crate::leistungsverzeichnis::angaben::Standposition| {
        let menge: Option<f64> = p.teile.values().map(|t| t.menge).sum();
        let offen = p.teile.values().filter(|t| t.cent.is_none()).count();
        let cent: i64 = p.teile.values().filter_map(|t| t.cent).sum();
        let betrag = (offen < p.teile.len()).then(|| euro(cent));
        vec![
            p.gewerk.titel().to_owned(),
            p.kurztext.clone(),
            zahl(menge, 3),
            p.einheit.kurz().to_owned(),
            zahl(p.preis, 2),
            zahl(betrag, 2),
            p.quelle.clone(),
            offen.to_string(),
        ]
    };
    let mut info = format!("Kostenstand „{}“ vom {}. Summe netto {} EUR.", s.name, tag(&s.datum), number(&m, euro(k.netto), 2));
    info.push_str(" Ohne Mehrwertsteuer. Offene Mengen und Beträge zählen nicht zur Summe.");
    if let Some(x) = &k.preisstand {
        info.push_str(&format!(" {}.", x.text()));
    }
    for (was, prozent) in [("Nebenkosten", k.nebenkosten), ("Mehrwertsteuer", k.mwst)] {
        if let Some(v) = prozent {
            info.push_str(&format!(" {was} im Projekt: {} %.", number(&m, v, 1)));
        }
    }
    let spalten = ["Gewerk", "Leistung", "Menge", "Einheit", "Einheitspreis EUR", "Betrag EUR", "Preisquelle", "Bauteile ohne Betrag"];
    let t = Table {
        title: "Kosten".into(),
        columns: spalten.map(str::to_owned).to_vec(),
        rows: s.positionen.iter().map(zeile).collect(),
        info,
    };
    Ok(csv(&t, &m))
}

/// Projektkopie mit der letzten Planausgabe und dem gewählten Kostenstand.
/// Gespräche mit dem KI-Agenten und das Budget bleiben im Ursprungsprojekt.
fn projektkopie(p: &Plan, zweck: Zweck, kostenstand: &str) -> R<Vec<u8>> {
    let mut b = p.book.clone();
    b.agent = Default::default();
    b.sheets.nur_letzte_fassung();
    b.costs.leistungen.staende.retain(|s| s.name == kostenstand);
    b.costs.fortschreibung.budget = None;
    b.uebergaben.pakete.retain(|z, _| *z == zweck);
    b.uebergaben.register.clear();
    let text = crate::detail::encode(&p.doc, &b);
    if text.len() > 64 * 1024 * 1024 {
        return Err("Die Projektkopie überschreitet die Ladegrenze von 64 MiB.".into());
    }
    crate::detail::decode(text.as_bytes()).map_err(|e| format!("Die Projektkopie lässt sich nicht erneut öffnen. {e}"))?;
    Ok(text.into_bytes())
}

/// Übersicht zum Lesen ohne PLAN.
fn uebersicht(m: &Manifest, hinweise: &[String]) -> String {
    let mut t = format!("Übergabepaket {}\n{}\n", m.zweck.titel(), m.projekt.name);
    if let Some(h) = &m.projekt.haus {
        t.push_str(&format!("Haus {h}\n"));
    }
    t.push_str(&format!("\nGeprüft und ausgegeben von {} am {}\n", m.geprueft, tag(&m.datum)));
    let a = &m.ausgabe;
    t.push_str(&format!("Pläne aus Ausgabe {:02} des Planbuchs vom {}, geprüft von {}\n", a.nummer, tag(&a.datum), a.geprueft));
    t.push_str("\nBlätter\n");
    for b in &m.blaetter {
        let teile = [format!("Index {}", b.index), b.massstab.clone(), b.format.clone(), format!("geprüft von {} am {}", b.geprueft, tag(&b.datum))];
        let teile: Vec<String> = teile.into_iter().filter(|x| !x.is_empty()).collect();
        t.push_str(&format!("{} · {} · {}\n", b.nr, b.name, teile.join(" · ")));
    }
    let k = &m.kosten;
    t.push_str(&format!("\nKosten\nStand „{}“ vom {} · {} netto\n", k.stand, tag(&k.datum), crate::mitrechnung::kosten::geld(k.netto_cent)));
    if let Some(p) = &k.preisstand {
        t.push_str(&format!("{p}\n"));
    }
    t.push_str("\nFreigaben\n");
    if m.freigaben.is_empty() {
        t.push_str("Keine\n");
    }
    for f in &m.freigaben {
        t.push_str(&format!("{} · {} · {} am {}\n", f.bereich, f.gegenstand, f.person, tag(&f.datum)));
    }
    if !m.entfallen.is_empty() {
        t.push_str("\nEntfallene Fächer\n");
        for x in &m.entfallen {
            t.push_str(&format!("{}\n", x.text()));
        }
    }
    if !hinweise.is_empty() {
        t.push_str(&format!("\nHinweise\n{}\n", hinweise.join("\n")));
    }
    t.push_str(
        "\nPaket prüfen\nIn KIONOV.plan „Übergabepakete …“ öffnen und „Paket öffnen und prüfen …“ wählen. \
         Manifest.json nennt jede Datei mit Umfang und SHA-256. Die Prüfsumme von Manifest.json selbst bitte mit dem Absender vergleichen. \
         Namen und Daten sind Angaben aus dem Projekt und keine elektronische Signatur. Originalaufnahmen liegen nicht bei.\n",
    );
    t
}

/// Stellt alle Dateien zusammen. `quelle` ist der Ordner der letzten Ausgabe.
pub(super) fn zusammensetzen(p: &Plan, zweck: Zweck, name: &str, quelle: &Path) -> R<(Files, Manifest)> {
    let book = &p.book;
    let z = book.uebergaben.pakete.get(&zweck).ok_or("Das Paket ist noch nicht zusammengestellt.")?.clone();
    let e = pruefung::pruefen(&p.doc, book, zweck)?;
    if !e.punkte.is_empty() {
        return Err(format!("Das Paket „{}“ lässt sich noch nicht ausgeben.\n{}", zweck.titel(), e.meldung()));
    }
    let Ausgabestand { nummer, datum, person: pruefer, manifest, blaetter } = e.ausgabe.ok_or("Das Planbuch ist noch nicht ausgegeben.")?;
    let planbuch = book.sheets.site_export(quelle).map_err(|t| format!("Der Ordner gehört nicht vollständig zu Ausgabe {nummer:02} des Planbuchs. {t}"))?;
    let aus = |name: &str| {
        let f = planbuch.iter().find(|f| f.0 == name);
        f.map(|f| f.1.clone()).ok_or_else(|| format!("{name} fehlt in der Ausgabe des Planbuchs."))
    };
    let mut files: Vec<(String, Rolle, Vec<u8>)> = Vec::new();
    let mut angaben = Vec::new();
    let pdfs = book.sheets.blatt_pdfs(&z.blaetter, &aus("Planbuch.pdf")?)?;
    for (b, (nr, pdf)) in blaetter.iter().zip(pdfs) {
        if b.nr != nr {
            return Err(format!("Das Blatt {nr} steht in der Ausgabe an anderer Stelle."));
        }
        let stamm = format!("Blatt-{}-Index-{}", sicher(&b.nr), sicher(&b.index));
        let belegt = |t: &str| files.iter().any(|f| f.0.eq_ignore_ascii_case(t));
        let mut datei = format!("{stamm}.pdf");
        let mut i = 2;
        while belegt(&datei) {
            datei = format!("{stamm}-{i}.pdf");
            i += 1;
        }
        angaben.push(Blattangabe {
            nr,
            name: b.name.clone(),
            index: b.index.clone(),
            massstab: b.massstab.clone(),
            format: b.format.clone(),
            geprueft: b.geprueft.clone(),
            datum: b.datum.clone(),
            datei: datei.clone(),
        });
        files.push((datei, Rolle::Blatt, pdf));
    }
    if angaben.len() != z.blaetter.len() {
        return Err("Nicht alle gewählten Blätter stehen in der Ausgabe des Planbuchs.".into());
    }
    files.push(("Planbuch-Manifest.json".into(), Rolle::Planbuchausgabe, aus(MANIFEST)?));
    files.push(("Aenderungen.txt".into(), Rolle::Aenderungen, aus("Aenderungen.txt")?));
    let listen = pruefung::mengenlisten(&p.doc, book, &book.meta);
    for ((_, inhalt), datei) in listen.into_iter().zip(["Raeume.csv", "Mengen.csv", "Oeffnungen.csv"]) {
        files.push((datei.into(), Rolle::Mengen, inhalt));
    }
    let stand = book.costs.leistungen.stand(&z.kostenstand).ok_or("Der Kostenstand fehlt.")?;
    let kopf = stand.kosten.as_ref().ok_or("Der Kostenstand enthält keine Beträge.")?;
    files.push(("Kosten.csv".into(), Rolle::Kosten, kostenliste(stand, book)?.into_bytes()));
    files.push((PROJEKT.into(), Rolle::Projekt, projektkopie(p, zweck, &z.kostenstand)?));
    files.push(("Inter-Lizenz.txt".into(), Rolle::Lizenz, aus("Inter-Lizenz.txt")?));
    let mut m = Manifest {
        schema: SCHEMA,
        art: ART.into(),
        zweck,
        projekt: Projektangabe {
            uid: book.meta.uid.clone(),
            name: book.meta.project.clone(),
            haus: crate::kostenfortschreibung::Kostenkopf::haus(book).map(|h| h.name),
        },
        ausgabe: Planausgabe { nummer, datum, geprueft: pruefer, manifest },
        datum: heute(book),
        geprueft: name.into(),
        blaetter: angaben,
        kosten: Kostenangabe {
            stand: stand.name.clone(),
            datum: stand.datum.clone(),
            preisstand: kopf.preisstand.as_ref().map(|x| x.text()),
            waehrung: kopf.waehrung.clone(),
            netto_cent: kopf.netto,
            offen: offene(stand),
        },
        freigaben: e.freigaben,
        entfallen: e.entfallen,
        dateien: Vec::new(),
    };
    files.push(("Uebersicht.txt".into(), Rolle::Uebersicht, uebersicht(&m, &e.hinweise).into_bytes()));
    if let Some(f) = files.iter().find(|f| f.2.len() > MAX) {
        return Err(format!("{} ist größer als 96 MiB.", f.0));
    }
    let datei = |(name, rolle, v): &(String, Rolle, Vec<u8>)| Datei { name: name.clone(), rolle: *rolle, bytes: v.len(), sha256: sha256(v) };
    m.dateien = files.iter().map(datei).collect();
    let roh = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
    let mut out: Files = files.into_iter().map(|(name, _, v)| (name, v)).collect();
    out.push((MANIFEST.into(), roh));
    Ok((out, m))
}

/// Prüft erneut, schreibt den Ordner, liest ihn zurück und trägt ihn im
/// Register ein. Das geht nur mit einem Klick einer Person.
pub(crate) fn ausgeben(p: &mut Plan, zweck: Zweck, name: &str, quelle: &Path, ziel: &Path, _: Bestaetigung) -> R<PathBuf> {
    p.export_ready()?;
    p.require_evidence()?;
    let name = person(name)?;
    if p.book.uebergaben.register.len() >= PAKETE {
        return Err(format!("Das Register enthält schon {PAKETE} Pakete."));
    }
    let (files, m) = zusammensetzen(p, zweck, &name, quelle)?;
    let summe = files.last().map(|f| sha256(&f.1)).ok_or("Das Paket ist leer.")?;
    let key = format!("{}-{}-{:02}", p.book.meta.stem(), zweck.kurz(), m.ausgabe.nummer);
    let pfad = ausgabe::save_folder(ziel, &key, files)?;
    let b = empfang::pruefen(&pfad)?;
    if b.summe != summe || !b.fehler.is_empty() {
        return Err(format!("Das geschriebene Paket in {} ist fehlerhaft. {}", pfad.display(), b.fehler.join(" ")));
    }
    let mut book = p.book.clone();
    book.uebergaben.register.push(Eintrag {
        nummer: book.uebergaben.register.len() as u32 + 1,
        zweck,
        ausgabe: m.ausgabe.nummer,
        datum: m.datum,
        person: name,
        blaetter: m.blaetter.into_iter().map(|b| (b.nr, b.index)).collect(),
        manifest: summe,
    });
    p.try_commit_all(p.doc.clone(), book, false)
        .map_err(|e| format!("Das Paket liegt in {}. Im Register des Projekts fehlt es noch. {e}", pfad.display()))?;
    Ok(pfad)
}
