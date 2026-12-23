//! KOD-02 · Getrennte Fachmodelle in einer .kplan-Datei.
//!
//! Die bisherigen Tabellen enthalten ausschließlich den freigegebenen Stand
//! aller Fachmodelle. Wer das Projekt öffnet, sieht genau diesen Stand. Der
//! Arbeitsstand eines Fachmodells steht als Abweichung in einer eigenen
//! Tabelle und wird nur für den Inhaber des Schreibrechts darübergelegt.
//! Erst die Veröffentlichung überträgt ihn in einer einzigen
//! SQLite-Transaktion in die Haupttabellen.
//!
//! Ein Projekt ohne eingerichtete Fachmodelle bleibt im Format 2 und läuft
//! weiter über [`super::speicher`].
use super::{
    abbild::Image,
    speicher::{connect, formatversion, groesse_pruefen, read_checked, sql, write_in, FACHVERSION},
    Book, BuildingModel, Doc, Result, Revision,
};
use crate::fachmodelle::Fachmodell;
use rusqlite::{Connection, TransactionBehavior};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
mod ablage;
mod lagebezug; // KOD-03
mod recht;
pub(crate) mod referenz; // KOD-03
mod teile;
#[cfg(test)]
mod tests;
pub(super) use ablage::SCHEMA;
use ablage::{Kopf, BESCHAEDIGT};
use recht::{Fehler, Schreibrecht, Sperre};
pub(super) use referenz::SCHEMA as REFERENZSCHEMA;
use teile::{
    entwurf_pruefwert, nur_ansicht, pruefwert, titel, Art, Eigner, Eintrag, Entwurf, Schluessel,
    Stand, Zuordnung,
};

const ABGELOEST: &str = "Das Schreibrecht wurde inzwischen neu vergeben. Dieser Stand kann nicht mehr gespeichert werden. Bitte eine Kopie sichern.";
const NICHT_EINGERICHTET: &str =
    "In diesem Projekt sind keine getrennten Fachmodelle eingerichtet.";

/// Der gemeinsame Speicherweg darf an den Schreibrechten nicht vorbeiführen.
pub(super) fn einzelmodell(db: &Connection) -> Result<()> {
    if formatversion(db)? == FACHVERSION {
        return Err("Dieses Projekt führt getrennte Fachmodelle. Übernimm unter Datei → Fachmodelle zuerst ein Schreibrecht oder sichere eine Kopie.".into());
    }
    Ok(())
}
fn getrennt(db: &Connection) -> Result<()> {
    if formatversion(db)? != FACHVERSION {
        return Err(NICHT_EINGERICHTET.into());
    }
    Ok(())
}
/// Schnelle Abfrage ohne Prüfung des Modellinhalts.
pub(crate) fn eingerichtet(path: &Path) -> bool {
    connect(path, false).is_ok_and(|db| getrennt(&db).is_ok())
}
pub(crate) fn feldtitel(feld: &str) -> String {
    titel(&(Art::Feld, feld.into()))
}
/// Leere Angabe bei einem Projekt ohne getrennte Fachmodelle.
pub(crate) fn uebersicht(path: &Path) -> Result<Option<Uebersicht>> {
    let mut db = connect(path, false)?;
    let tx = db.transaction().map_err(sql)?;
    let (projekt, _) = super::speicher::announced(&tx)?;
    if formatversion(&tx)? != FACHVERSION {
        return Ok(None);
    }
    let mut faecher = Vec::new();
    for fach in Fachmodell::ALLE {
        let k = ablage::kopf(&tx, fach)?;
        let f = ablage::letzte_freigabe(&tx, fach)?;
        faecher.push(Lage {
            fach,
            nummer: k.nummer,
            freigabe: f.nummer,
            freigabestand: f.stand,
            fingerabdruck: f.inhalt,
            projektstand: f.projektstand,
            offen: k.offen(),
            inhaber: (!k.inhaber.is_empty()).then_some(k.inhaber),
            aktiv: false,
            referenz: referenz::referenz(&tx, fach)?,
        });
    }
    let altbestand = ablage::zuordnung(&tx)?.0.into_keys().collect();
    let bezug = referenz::projektbezug(&tx)?;
    drop(tx);
    // Nur eingetragene Inhaber prüfen. Eine freie Sperre bedeutet, dass das
    // Programm des Inhabers nicht mehr läuft.
    for l in faecher.iter_mut().filter(|l| l.inhaber.is_some()) {
        l.aktiv = recht::sperren(path, l.fach).is_err();
    }
    Ok(Some(Uebersicht {
        projekt,
        faecher,
        altbestand,
        bezug,
    }))
}
#[derive(Clone, Debug)]
pub(crate) struct Lage {
    pub fach: Fachmodell,
    pub nummer: u64,
    pub freigabe: u64,
    /// Unveränderliche Kennung der letzten Veröffentlichung.
    pub freigabestand: String,
    /// Prüfwert des Inhalts in dieser Veröffentlichung.
    pub fingerabdruck: String,
    /// Dateirevision, in der diese Veröffentlichung steht.
    pub projektstand: u64,
    /// Es gibt gespeicherte, noch nicht veröffentlichte Änderungen.
    pub offen: bool,
    pub inhaber: Option<String>,
    pub aktiv: bool,
    pub referenz: Option<referenz::Referenzstand>,
}
#[derive(Clone, Debug)]
pub(crate) struct Uebersicht {
    pub projekt: Revision,
    pub faecher: Vec<Lage>,
    /// Fachdaten, die seit dem Einrichten noch bei der Architektur liegen.
    pub altbestand: Vec<String>,
    /// Freigegebener Vermessungsbezug des Projekts.
    pub bezug: Option<crate::vermessung::System>,
}

/// Ergänzt die Fachtabellen. Der Modellinhalt und seine Revision bleiben
/// dabei unverändert. Ältere Programmfassungen lesen die Datei danach nicht mehr.
pub(crate) fn einrichten(path: &Path, erwartet: &Revision) -> Result<()> {
    let mut db = connect(path, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    if formatversion(&tx)? == FACHVERSION {
        return Err("Die Fachmodelle sind bereits eingerichtet.".into());
    }
    let (bild, revision) = read_checked(&tx)?;
    if revision != *erwartet {
        return Err(super::speicher::CONFLICT.into());
    }
    let stand = Stand::aus(bild)?;
    let zuordnung = teile::altbestand(&stand)?;
    for ddl in SCHEMA {
        tx.execute_batch(ddl).map_err(sql)?;
    }
    tx.pragma_update(None, "user_version", FACHVERSION)
        .map_err(sql)?;
    for (feld, fach) in &zuordnung.0 {
        tx.execute(
            "INSERT INTO fachzuordnung(feld,fach) VALUES(?1,?2)",
            [feld.as_str(), fach.kennung()],
        )
        .map_err(sql)?;
    }
    for fach in Fachmodell::ALLE {
        let inhalt = stand.abschnitt(&zuordnung, fach)?;
        ablage::freigabe_anlegen(&tx, fach, 1, &inhalt, revision.number)?;
        ablage::kopf_schreiben(&tx, fach, &Kopf::erster(fach, inhalt))?;
    }
    let (bild, danach) = read_checked(&tx)?;
    if danach != revision {
        return Err(BESCHAEDIGT.into());
    }
    ablage::freigaben_pruefen(&tx, &Stand::aus(bild)?, &zuordnung)?;
    groesse_pruefen(&tx)?;
    tx.commit().map_err(sql)
}
/// Übergibt vorhandene Fachdaten von der Architektur an ihr Fachmodell. Beide
/// Schreibrechte müssen frei sein und keines darf offene Änderungen daran haben.
pub(crate) fn uebergeben(path: &Path, feld: &str) -> Result<Fachmodell> {
    let ziel = crate::fachmodelle::fuer_feld(feld);
    let faecher = [Fachmodell::Architektur, ziel];
    let mut sperren = Vec::new();
    for fach in faecher {
        sperren.push(sperre(path, fach)?);
    }
    let mut db = connect(path, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    getrennt(&tx)?;
    let (bild, revision) = read_checked(&tx)?;
    let stand = Stand::aus(bild)?;
    let mut zuordnung = ablage::zuordnung(&tx)?;
    ablage::freigaben_pruefen(&tx, &stand, &zuordnung)?;
    if ziel == Fachmodell::Architektur || zuordnung.0.remove(feld).is_none() {
        return Err("Diese Fachdaten liegen nicht mehr bei der Architektur.".into());
    }
    let schluessel = (Art::Feld, feld.to_string());
    for fach in faecher {
        let k = ablage::kopf(&tx, fach)?;
        if ablage::entwurf_geprueft(&tx, fach, &k)?.contains_key(&schluessel) {
            return Err(format!(
                "{} hat unveröffentlichte Änderungen an „{}“. Bitte zuerst veröffentlichen.",
                fach.titel(),
                titel(&schluessel)
            ));
        }
    }
    tx.execute("DELETE FROM fachzuordnung WHERE feld=?1", [feld])
        .map_err(sql)?;
    for fach in faecher {
        mitfuehren(&tx, fach, &stand, &zuordnung, revision.number)?;
    }
    ablage::freigaben_pruefen(&tx, &stand, &zuordnung)?;
    tx.commit().map_err(sql)?;
    Ok(ziel)
}
/// Neuer Kopf und neue Freigabe für ein Modell, dessen Inhalt sich ohne
/// eigenen Arbeitsschritt geändert hat. Sein Arbeitsstand bleibt liegen.
fn mitfuehren(
    db: &Connection,
    fach: Fachmodell,
    stand: &Stand,
    z: &Zuordnung,
    projektstand: u64,
) -> Result<()> {
    let inhalt = stand.abschnitt(z, fach)?;
    let mut k = ablage::kopf(db, fach)?.naechster(fach, inhalt.clone())?;
    k.freigabe = k.nummer;
    ablage::freigabe_anlegen(db, fach, k.nummer, &inhalt, projektstand)?;
    ablage::kopf_schreiben(db, fach, &k)
}
fn sperre(path: &Path, fach: Fachmodell) -> Result<Sperre> {
    recht::sperren(path, fach).map_err(|e| match e {
        Fehler::Sonst(text) => text,
        Fehler::Belegt => {
            let name = connect(path, false)
                .and_then(|db| ablage::kopf(&db, fach))
                .map(|k| k.inhaber)
                .unwrap_or_default();
            let wer = if name.is_empty() {
                String::new()
            } else {
                format!(" von {name}")
            };
            format!(
                "Zweiter Schreibzugriff abgewiesen. {} wird gerade{wer} bearbeitet. Der freigegebene Stand bleibt lesbar.",
                fach.titel()
            )
        }
    })
}

/// Ergebnis der Übernahme eines Schreibrechts.
#[derive(Debug, Default)]
pub(crate) struct Uebernahme {
    /// Der frühere Inhaber hat sich nicht abgemeldet, etwa nach einem Absturz.
    pub vorgaenger: Option<String>,
    /// Es gab bereits gespeicherte, unveröffentlichte Änderungen.
    pub fortgesetzt: bool,
    /// Mitgeführte Teile, die ein anderes Fachmodell inzwischen neu
    /// veröffentlicht hat.
    pub konflikte: Vec<String>,
}
#[derive(Debug)]
pub(crate) struct Gespeichert {
    pub nummer: u64,
    /// Teile fremder Fachmodelle, die sich als Folge mitgeändert haben.
    pub folgen: Vec<String>,
}
#[derive(Debug)]
pub(crate) struct Veroeffentlicht {
    pub nummer: u64,
    pub projekt: Revision,
    pub betroffen: Vec<Fachmodell>,
    /// Protokolle, die inzwischen anderswo weitergeführt wurden.
    pub zurueckgestellt: Vec<String>,
    /// Arbeitsstände, die nicht mehr zum neuen Stand passen.
    pub warnungen: Vec<String>,
}
/// Bearbeitung eines Fachmodells mit gültigem Schreibrecht.
pub(crate) struct Zugriff {
    recht: Schreibrecht,
    kopf: Kopf,
    projekt: Revision,
    /// Freigegebener Stand beim Öffnen in der Schreibweise dieser Fassung.
    basis: Stand,
    /// Prüfwerte der Teile, die in der Datei noch anders geschrieben sind.
    schreibweise: BTreeMap<Schluessel, String>,
    entwurf: Entwurf,
    zuordnung: Zuordnung,
}
type Geladen = (Zugriff, Doc, Book, Uebernahme);
/// Vergibt das Schreibrecht und legt den Arbeitsstand über den freigegebenen
/// Stand. Bei jedem Fehler bleibt das Recht frei und die Datei unverändert.
pub(crate) fn uebernehmen(path: &Path, fach: Fachmodell, inhaber: &str) -> Result<Geladen> {
    laden(path, fach, inhaber, false)
}
/// Wie [`uebernehmen`], übernimmt bei widersprüchlichen Folgeänderungen aber
/// den neu veröffentlichten Stand des anderen Fachmodells.
pub(crate) fn abgleichen(path: &Path, fach: Fachmodell, inhaber: &str) -> Result<Geladen> {
    let (mut z, doc, mut book, info) = laden(path, fach, inhaber, true)?;
    let mut netz = std::mem::take(&mut book.network);
    let ergebnis = netz.update(&doc, &book);
    book.network = netz;
    ergebnis?;
    z.speichern(&doc, &book)?;
    Ok((z, doc, book, info))
}
fn laden(path: &Path, fach: Fachmodell, inhaber: &str, abgleich: bool) -> Result<Geladen> {
    let inhaber: String = inhaber.trim().chars().take(80).collect();
    if inhaber.is_empty() {
        return Err("Für das Schreibrecht fehlt der Name des Arbeitsplatzes.".into());
    }
    let sperre = sperre(path, fach)?;
    let mut db = connect(path, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sql)?;
    getrennt(&tx)?;
    let (bild, projekt) = read_checked(&tx)?;
    let roh = Stand::aus(bild)?;
    let zuordnung = ablage::zuordnung(&tx)?;
    ablage::freigaben_pruefen(&tx, &roh, &zuordnung)?;
    let mut kopf = ablage::kopf(&tx, fach)?;
    let mut entwurf = ablage::entwurf_geprueft(&tx, fach, &kopf)?;
    let widerspruch = widersprueche(&roh, &entwurf)?;
    let mut info = Uebernahme {
        vorgaenger: (!kopf.inhaber.is_empty()).then(|| kopf.inhaber.clone()),
        fortgesetzt: !entwurf.is_empty(),
        konflikte: Vec::new(),
    };
    for k in widerspruch {
        if abgleich || matches!(zuordnung.eigner(&k), Eigner::Begleitend) {
            entwurf.remove(&k);
        } else {
            info.konflikte.push(titel(&k));
        }
    }
    let (doc, book) = roh.mit(&entwurf)?.modell().map_err(|e| {
        format!(
            "Der Arbeitsstand {} passt nicht mehr zu den freigegebenen Fachmodellen. Er bleibt in der Datei erhalten. {e}",
            fach.titel()
        )
    })?;
    let basis = kanonisch(roh.mit(&Entwurf::new())?)?;
    let mut schreibweise = BTreeMap::new();
    for (k, w) in basis.unterschiede(&roh)? {
        schreibweise.insert(k, pruefwert(w.as_deref()));
    }
    kopf.vergabe = kopf
        .vergabe
        .checked_add(1)
        .ok_or("Keine weitere Vergabe des Schreibrechts möglich.")?;
    kopf.inhaber = inhaber;
    ablage::kopf_schreiben(&tx, fach, &kopf)?;
    tx.commit().map_err(sql)?;
    let recht = Schreibrecht::neu(path, fach, kopf.vergabe, sperre);
    Ok((
        Zugriff {
            recht,
            kopf,
            projekt,
            basis,
            schreibweise,
            entwurf,
            zuordnung,
        },
        doc,
        book,
        info,
    ))
}
fn kanonisch(stand: Stand) -> Result<Stand> {
    let (doc, book) = stand.modell()?;
    Stand::aus(Image::from_model(&BuildingModel::index(doc, book)?)?)
}
/// Teile, deren freigegebener Wert sich seit der Bearbeitung geändert hat.
fn widersprueche(stand: &Stand, entwurf: &Entwurf) -> Result<Vec<Schluessel>> {
    let mut out = Vec::new();
    for (k, e) in entwurf {
        let jetzt = stand.wert(k)?;
        if jetzt != e.wert && pruefwert(jetzt.as_deref()) != e.basis {
            out.push(k.clone());
        }
    }
    Ok(out)
}
impl Zugriff {
    pub fn fach(&self) -> Fachmodell {
        self.recht.fach
    }
    /// Freigegebene Dateirevision, auf der die Ansicht beruht.
    pub fn projekt(&self) -> &Revision {
        &self.projekt
    }
    pub fn offen(&self) -> bool {
        !self.entwurf.is_empty()
    }
    fn pruefen(&self, db: &Connection) -> Result<Kopf> {
        let k = ablage::kopf(db, self.fach())?;
        if k.vergabe != self.recht.vergabe {
            return Err(ABGELOEST.into());
        }
        if k.stand != self.kopf.stand || k.entwurf != self.kopf.entwurf {
            return Err(super::speicher::CONFLICT.into());
        }
        Ok(k)
    }
    /// Nennt das fremde Fachmodell, wenn ein Schritt ausschließlich fremde
    /// Daten ändert. Folgen einer eigenen Änderung sind zulässig.
    pub fn fremder_schritt(&self, felder: &[&str], objekte: bool) -> Option<Fachmodell> {
        let architektur = self.fach() == Fachmodell::Architektur;
        let mut fremd = (objekte && !architektur).then_some(Fachmodell::Architektur);
        let mut eigen = objekte && architektur;
        for feld in felder {
            match self.zuordnung.feld(feld) {
                Eigner::Fach(f) if f == self.fach() => eigen = true,
                Eigner::Fach(f) => fremd = fremd.or(Some(f)),
                Eigner::Begleitend => {}
            }
        }
        fremd.filter(|_| !eigen)
    }
    /// Speichert den Arbeitsstand. Andere sehen davon noch nichts.
    pub fn speichern(&mut self, doc: &Doc, book: &Book) -> Result<Gespeichert> {
        let fach = self.fach();
        let modell = BuildingModel::index(doc.clone(), book.clone())?;
        let bild = Image::from_model(&modell)?;
        bild.verify(&modell)?;
        let mut neu = Stand::aus(bild)?;
        if fach != Fachmodell::Architektur {
            neu.ansicht_angleichen(&self.basis)?;
        }
        let mut entwurf = Entwurf::new();
        let mut eigen = false;
        let mut folgen = Vec::new();
        for (k, wert) in self.basis.unterschiede(&neu)? {
            let alt = self.basis.wert(&k)?;
            match self.zuordnung.eigner(&k) {
                Eigner::Fach(f) if f == fach => {
                    eigen |= !(k.0 == Art::Feld
                        && k.1 == "house"
                        && nur_ansicht(alt.as_deref(), wert.as_deref())?);
                }
                Eigner::Fach(f) => folgen.push(format!("{} ({})", titel(&k), f.titel())),
                Eigner::Begleitend => {}
            }
            // Eine bereits gespeicherte Änderung behält ihren Ausgangswert.
            // Sonst ginge ein Widerspruch beim erneuten Speichern verloren.
            let basis = match (self.entwurf.get(&k), self.schreibweise.get(&k)) {
                (Some(e), _) => e.basis.clone(),
                (None, Some(roh)) => roh.clone(),
                (None, None) => pruefwert(alt.as_deref()),
            };
            entwurf.insert(k, Eintrag { basis, wert });
        }
        if !eigen && !folgen.is_empty() {
            return Err(format!(
                "Nicht gespeichert. Mit dem Schreibrecht für {} lassen sich fremde Fachmodelle nicht ändern: {}.",
                fach.titel(),
                folgen.join(", ")
            ));
        }
        let inhalt = entwurf_pruefwert(&entwurf);
        let path = self.recht.projekt.clone();
        let mut db = connect(&path, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        let alt = self.pruefen(&tx)?;
        if inhalt == alt.entwurf {
            return Ok(Gespeichert {
                nummer: alt.nummer,
                folgen,
            });
        }
        let mut kopf = alt.naechster(fach, inhalt.clone())?;
        kopf.entwurf = inhalt;
        ablage::entwurf_schreiben(&tx, fach, &entwurf)?;
        ablage::kopf_schreiben(&tx, fach, &kopf)?;
        #[cfg(test)]
        if crate::dateien::simulated("voll", &path) {
            return Err("Testlauf · Speicherplatz erschöpft.".into());
        }
        ablage::entwurf_geprueft(&tx, fach, &kopf)?;
        groesse_pruefen(&tx)?;
        tx.commit().map_err(sql)?;
        self.kopf = kopf;
        self.entwurf = entwurf;
        Ok(Gespeichert {
            nummer: self.kopf.nummer,
            folgen,
        })
    }
    /// Überträgt den gespeicherten Arbeitsstand in den freigegebenen Stand.
    /// Betroffene fremde Fachmodelle müssen dafür frei sein.
    pub fn veroeffentlichen(&mut self) -> Result<Veroeffentlicht> {
        let fach = self.fach();
        let path = self.recht.projekt.clone();
        let mut db = connect(&path, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        let mut kopf = self.pruefen(&tx)?;
        let (bild, projekt) = read_checked(&tx)?;
        let alt = Stand::aus(bild)?;
        let zuordnung = ablage::zuordnung(&tx)?;
        ablage::freigaben_pruefen(&tx, &alt, &zuordnung)?;
        let mut entwurf = ablage::entwurf_geprueft(&tx, fach, &kopf)?;
        let mut zurueckgestellt = Vec::new();
        let mut konflikte = Vec::new();
        for k in widersprueche(&alt, &entwurf)? {
            if matches!(zuordnung.eigner(&k), Eigner::Begleitend) {
                entwurf.remove(&k);
                zurueckgestellt.push(titel(&k));
            } else {
                konflikte.push(titel(&k));
            }
        }
        if !konflikte.is_empty() {
            return Err(format!(
                "Nicht veröffentlicht. Inzwischen neu freigegeben: {}. Bitte zuerst abgleichen.",
                konflikte.join(", ")
            ));
        }
        if entwurf.is_empty() {
            return Err("Es gibt keine gespeicherten Änderungen zum Veröffentlichen.".into());
        }
        let betroffen: BTreeSet<Fachmodell> = entwurf
            .keys()
            .filter_map(|k| match zuordnung.eigner(k) {
                Eigner::Fach(f) if f != fach => Some(f),
                _ => None,
            })
            .collect();
        // Die Sperren gelten bis nach dem Abschluss der Transaktion.
        let mut sperren = Vec::new();
        for &f in &betroffen {
            sperren.push(sperre(&path, f).map_err(|e| {
                format!(
                    "Nicht veröffentlicht. Die Änderung wirkt auf {}. {e}",
                    f.titel()
                )
            })?);
            let k = ablage::kopf(&tx, f)?;
            let fremd = ablage::entwurf_geprueft(&tx, f, &k)?;
            if let Some(k) = entwurf.keys().find(|k| fremd.contains_key(*k)) {
                return Err(format!(
                    "Nicht veröffentlicht. {} hat unveröffentlichte Änderungen an „{}“.",
                    f.titel(),
                    titel(k)
                ));
            }
        }
        // Das zusammengesetzte Modell muss vollständig gültig sein, bevor es
        // jemand anderes zu sehen bekommt.
        let bild = alt.mit(&entwurf)?.bild()?;
        let (doc, book) = bild.restore()?;
        BuildingModel::index(doc, book)?;
        let revision = write_in(&tx, &path, &bild, Some(&projekt), None, None)?
            .report
            .revision;
        let stand = Stand::aus(bild)?;
        for &f in &betroffen {
            mitfuehren(&tx, f, &stand, &zuordnung, revision.number)?;
        }
        let inhalt = stand.abschnitt(&zuordnung, fach)?;
        // Nach einer mitgeführten Freigabe ist diese Nummer bereits belegt.
        if kopf.nummer <= kopf.freigabe {
            kopf = kopf.naechster(fach, inhalt.clone())?;
        }
        kopf.freigabe = kopf.nummer;
        kopf.entwurf = entwurf_pruefwert(&Entwurf::new());
        ablage::entwurf_schreiben(&tx, fach, &Entwurf::new())?;
        ablage::freigabe_anlegen(&tx, fach, kopf.nummer, &inhalt, revision.number)?;
        ablage::kopf_schreiben(&tx, fach, &kopf)?;
        ablage::freigaben_pruefen(&tx, &stand, &zuordnung)?;
        let mut warnungen = Vec::new();
        for f in Fachmodell::ALLE.into_iter().filter(|f| *f != fach) {
            let k = ablage::kopf(&tx, f)?;
            if !k.offen() {
                continue;
            }
            let e = ablage::entwurf_geprueft(&tx, f, &k)?;
            if let Err(grund) = stand.mit(&e).and_then(Stand::modell) {
                warnungen.push(format!("Arbeitsstand {}: {grund}", f.titel()));
            }
        }
        let basis = kanonisch(stand.mit(&Entwurf::new())?)?;
        let mut schreibweise = BTreeMap::new();
        for (k, w) in basis.unterschiede(&stand)? {
            schreibweise.insert(k, pruefwert(w.as_deref()));
        }
        #[cfg(test)]
        if crate::dateien::simulated("abbruch", &path) {
            std::process::exit(85)
        }
        tx.commit().map_err(sql)?;
        drop(sperren);
        self.kopf = kopf;
        self.projekt = revision.clone();
        self.basis = basis;
        self.schreibweise = schreibweise;
        self.entwurf = Entwurf::new();
        self.zuordnung = zuordnung;
        Ok(Veroeffentlicht {
            nummer: self.kopf.nummer,
            projekt: revision,
            betroffen: betroffen.into_iter().collect(),
            zurueckgestellt,
            warnungen,
        })
    }
    /// Entfernt den Arbeitsstand und liefert den freigegebenen Stand.
    pub fn verwerfen(&mut self) -> Result<()> {
        let fach = self.fach();
        let mut db = connect(&self.recht.projekt, true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        let leer = entwurf_pruefwert(&Entwurf::new());
        let mut kopf = self.pruefen(&tx)?.naechster(fach, leer.clone())?;
        kopf.entwurf = leer;
        ablage::entwurf_schreiben(&tx, fach, &Entwurf::new())?;
        ablage::kopf_schreiben(&tx, fach, &kopf)?;
        tx.commit().map_err(sql)?;
        self.kopf = kopf;
        self.entwurf = Entwurf::new();
        Ok(())
    }
}
