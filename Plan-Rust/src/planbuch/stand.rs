//! PLN-05 · Festgehaltene Modellstände. Ein abgeleitetes Blatt zeichnet immer
//! aus dem Stand, der zu ihm gehört. Weicht die Zeichnung aus dem laufenden
//! Modell davon ab, ist das Blatt veraltet. Blätter ohne Stand folgen wie
//! bisher laufend dem Modell.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::Arc;

/// Ladegrenze eines entpackten Stands, wie bei der Ausgabe eines Planpakets.
const GROESSE: usize = 64 * 1024 * 1024;
/// Alle Stände zusammen, gepackt.
const GESAMT: usize = 32 * 1024 * 1024;

/// Gepackter Projektstand. Kopien des Planbuchs teilen sich die Daten.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(super) struct Paket(Arc<str>);
impl From<String> for Paket {
    fn from(t: String) -> Self {
        Self(t.into())
    }
}
impl From<Paket> for String {
    fn from(p: Paket) -> Self {
        p.0.to_string()
    }
}
impl std::fmt::Debug for Paket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Paket({} Bytes)", self.0.len())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Modellstand {
    pub nr: u32,
    /// Tag des Festhaltens als JJJJ-MM-TT. Leer, wenn keiner bekannt ist.
    pub datum: String,
    /// Prüfsumme des entpackten Projektstands.
    pub sha256: String,
    daten: Paket,
}

type Modell = Rc<(Doc, Book)>;
thread_local! {
    /// Zuletzt gelesene Stände nach Prüfsumme.
    static GELESEN: RefCell<Vec<(String, Modell)>> = const { RefCell::new(Vec::new()) };
}
fn merken(sha: &str, m: Modell) {
    GELESEN.with_borrow_mut(|v| {
        v.retain(|(s, _)| s != sha);
        v.insert(0, (sha.to_owned(), m));
        v.truncate(6);
    });
}

/// Nur was eine Zeichnung braucht. Planblätter, Gespräche, Protokolle und
/// Kosten bleiben außen vor.
fn schlank(b: &Book) -> Book {
    let mut b = b.clone();
    b.sheets = Default::default();
    b.agent = Default::default();
    b.results = Default::default();
    b.costs = Default::default();
    b.uebergaben = Default::default(); // PLN-12, KOD-07
    b.history = Vec::new();
    b.releases = Vec::new();
    b
}
fn packen(text: &str) -> Result<Paket, String> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(STANDARD.encode(z.finish().map_err(|e| e.to_string())?).into())
}
fn entpacken(s: &Modellstand) -> Result<(Doc, Book), String> {
    let fehler = || format!("Der Modellstand {:02} ist beschädigt. Das Blatt neu ableiten.", s.nr);
    let roh = STANDARD.decode(s.daten.0.as_bytes()).map_err(|_| fehler())?;
    let mut text = Vec::new();
    flate2::read::ZlibDecoder::new(roh.as_slice())
        .take(GROESSE as u64 + 1)
        .read_to_end(&mut text)
        .map_err(|_| fehler())?;
    if text.len() > GROESSE || crate::referenzen::sha256(&text) != s.sha256 {
        return Err(fehler());
    }
    crate::detail::decode(&text).map_err(|e| format!("{} {e}", fehler()))
}

/// Hält das Modell fest und liefert die Nummer des Stands. Ein unverändertes
/// Modell erhält keinen zweiten Stand.
pub(super) fn festhalten(s: &mut Sheets, doc: &Doc, b: &Book) -> Result<u32, String> {
    let text = crate::detail::encode(doc, &schlank(b));
    if text.len() > GROESSE {
        return Err("Der Projektstand überschreitet die Ladegrenze von 64 MiB.".into());
    }
    let sha256 = crate::referenzen::sha256(text.as_bytes());
    if let Some(alt) = s.staende.iter().find(|x| x.sha256 == sha256) {
        return Ok(alt.nr);
    }
    let nr = s.staende.iter().map(|x| x.nr).max().unwrap_or(0) + 1;
    let heute = crate::ausgabe::calendar();
    let datum = if crate::ausgabe::date_ok(&heute) { heute } else { String::new() };
    let neu = Modellstand { nr, datum, sha256, daten: packen(&text)? };
    // Der Stand muss sich wieder öffnen lassen, bevor ein Blatt auf ihm beruht.
    merken(&neu.sha256, Rc::new(entpacken(&neu)?));
    s.staende.push(neu);
    Ok(nr)
}
/// Festgehaltenes Modell eines Blatts, mit den heutigen Projektangaben für
/// Sprache und Schriftfeld. `None` für ein laufend folgendes Blatt.
pub(super) fn modell(s: &Sheets, blatt: &Sheet, b: &Book) -> Result<Option<Modell>, String> {
    let Some(nr) = blatt.stand else { return Ok(None) };
    modell_nr(s, nr, b).map(|m| Some(m.1)).map_err(|e| format!("{} · {e}", blatt.nr))
}
fn finden(s: &Sheets, nr: u32) -> Result<&Modellstand, String> {
    s.staende.iter().find(|x| x.nr == nr).ok_or_else(|| format!("Der Modellstand {nr:02} fehlt."))
}
/// PLN-11: Ein Stand genau so, wie er festgehalten wurde.
pub(super) fn lesen(s: &Sheets, nr: u32) -> Result<(Doc, Book), String> {
    entpacken(finden(s, nr)?)
}
/// Prüfsumme und Modell eines Stands, mit den heutigen Projektangaben.
pub(super) fn modell_nr(s: &Sheets, nr: u32, b: &Book) -> Result<(String, Modell), String> {
    let stand = finden(s, nr)?;
    // PLN-07: Eine versetzte Beschriftung ist keine Modelländerung. Ihr Platz
    // gilt sofort, der Inhalt bleibt beim festgehaltenen Stand.
    let heutig = |x: &Book| x.meta == b.meta && x.texte.lagen == b.texte.lagen;
    let da = GELESEN.with_borrow(|v| v.iter().find(|(sha, _)| *sha == stand.sha256).map(|(_, m)| m.clone()));
    let da = match da {
        Some(m) if heutig(&m.1) => return Ok((stand.sha256.clone(), m)),
        Some(m) => m,
        None => Rc::new(entpacken(stand)?),
    };
    let m = if heutig(&da.1) {
        da
    } else {
        let (d, mut alt) = (*da).clone();
        alt.meta = b.meta.clone();
        alt.texte.lagen = b.texte.lagen.clone();
        Rc::new((d, alt))
    };
    merken(&stand.sha256, m.clone());
    Ok((stand.sha256.clone(), m))
}
/// Dieselbe Ansicht in einem anderen Stand. Die Geschossnummer folgt der
/// dauerhaften Kennung, falls inzwischen ein Geschoss dazugekommen ist.
pub(super) fn ansicht(v: &View, b: &Book) -> View {
    let mut v = v.clone();
    if let Source::Plan(ix) | Source::Section(ix) = &mut v.source {
        let n = b.house.as_ref().map_or(1, |h| h.levels.len());
        if let Some(da) = (0..n).find(|i| b.identity.part("storey", i) == v.token) {
            *ix = da;
        }
    }
    v
}
/// Verweisziel aus einem Stand, mit der heutigen Geschossnummer.
pub(super) fn ziel(q: &Source, stand: &Book, heute: &Book) -> Source {
    ansicht(&View::new(q.clone(), stand, 0., 0., 100), heute).source
}
impl Sheets {
    /// Entfernt Stände, auf denen weder ein Blatt noch eine Ausgabe beruht.
    pub(super) fn aufraeumen(&mut self) {
        let mut benutzt: BTreeSet<u32> = self.pages.iter().filter_map(|p| p.stand).collect();
        benutzt.extend(self.log.iter().filter_map(|e| e.fassung.as_ref()).flat_map(|f| f.staende())); // PLN-11
        self.staende.retain(|s| benutzt.contains(&s.nr));
    }
}
/// Passen alle Stände in das Projekt?
pub(super) fn passt(s: &Sheets) -> bool {
    s.staende.len() <= 512 && s.staende.iter().map(|x| x.daten.0.len()).sum::<usize>() <= GESAMT
}
pub(super) fn pruefen(s: &Sheets) -> Result<(), String> {
    let mut nummern = BTreeSet::new();
    let gut = passt(s)
        && s.staende.iter().all(|x| {
            x.nr > 0
                && nummern.insert(x.nr)
                && (x.datum.is_empty() || crate::ausgabe::date_ok(&x.datum))
                && super::revision::hex(&x.sha256)
        });
    if !gut {
        return Err("Die Modellstände des Planbuchs sind ungültig oder zu groß.".into());
    }
    if let Some(p) = s.pages.iter().find(|p| p.stand.is_some_and(|nr| !nummern.contains(&nr))) {
        return Err(format!("{} · Der Modellstand des Blatts fehlt.", p.nr));
    }
    Ok(())
}
