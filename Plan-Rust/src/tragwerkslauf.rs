//! STR-10, STR-14 · Probelauf mit der Bibliothek Tragwerk.
//!
//! PLAN übergibt den offenen Stand als Abbild an [`tragwerk`]. Die Bibliothek
//! leitet das Tragwerk ab, vernetzt es und rechnet linear. Das Ergebnis steht
//! am Bauteil und gilt genau für diesen Modellstand und diese Annahmen. Nach
//! jeder fachlich relevanten Änderung ist es veraltet und wird nicht mehr als Wert gezeigt.
//!
//! Das Ablegen im Projekt ist ein eigener, rücknehmbarer Schritt. Der Lauf ist
//! keine Bemessung und keine Freigabe.
use crate::detail::Book;
use crate::kern::Doc;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use tragwerk::{lauf, Plan as Gebaeude};

mod annahmen;
mod ansicht;
mod beleg;
mod fenster;
mod fundament;
mod modell;
#[cfg(test)]
pub(crate) mod tests; // STR-13: Referenzhaus auch für den Tragwerksstand

pub(crate) use annahmen::{Annahmen, Land};
pub(crate) use fenster::Fenster;
pub(crate) use tragwerk::lauf::Bauteilwert;

type R<T> = Result<T, String>;

/// Der synthetische Auftrag der Fensterprobe ist ausdrücklich vom
/// unvollständigen Entwurf einer Person zu unterscheiden.
pub(crate) enum Start {
    Pruefmodell,
    Manuell(Annahmen),
}
impl From<Annahmen> for Start {
    fn from(a: Annahmen) -> Self {
        Self::Manuell(a)
    }
}

/// Knotenindizes bezeichnen nur die Topologie innerhalb dieses Laufs.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Netz {
    punkte: Vec<[f64; 3]>,
    achsen: BTreeMap<String, [[f64; 3]; 3]>,
    elemente: BTreeMap<String, Vec<Vec<usize>>>,
    arme: Vec<(String, usize, usize)>,
    lager: Vec<usize>,
}
/// Ein Lastfall oder eine Kombination mit den Größtwerten je Bauteil.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Fall {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arbeit: Option<lauf::Arbeit>,
    pub werte: BTreeMap<String, Bauteilwert>,
    pub wege_mm: Vec<[f64; 3]>,
    /// Komponenten in lokalen Achsen am Elementmittelpunkt.
    pub schalen: BTreeMap<String, Vec<([f64; 3], [f64; 8])>>,
    pub verbindungen: Vec<(String, String, [f64; 3], [f64; 3], [f64; 6], [f64; 6])>,
    pub staebe: BTreeMap<String, Vec<[lauf::stab::Schnitt; 2]>>,
    pub auflager: Vec<([f64; 3], [f64; 6])>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub boden: BTreeMap<String, lauf::Sohldruck>,
    pub schub: BTreeMap<String, R<lauf::Schubvergleich>>,
    /// Lasten und Reaktionen, global jeweils Fx, Fy, Fz, Mx, My, Mz.
    pub resultierende: [[f64; 6]; 2],
    pub last: f64,
    pub reaktion: f64,
    pub vergleich: Option<lauf::Netzvergleich>,
    pub stabilitaet: Option<R<lauf::Stabilitaet>>,
    pub imperfektion: Option<R<lauf::Vergleich>>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Ergebnis {
    #[serde(skip)]
    pub annahmen: Annahmen,
    pub netz: Netz,
    pub bilanz: BTreeMap<String, lauf::flaechen::Bilanz>,
    pub protokoll: crate::rechnung::Lauf,
    pub stand: String,
    pub konvergenz: Option<lauf::Konvergenz>,
    pub faelle: Vec<Fall>,
    pub knoten: usize,
    pub elemente: usize,
    /// Größter relativer Restfehler aller Lastfälle.
    pub restfehler: f64,
    pub ungeklaert: Vec<String>,
    pub ecklager: Vec<[f64; 3]>,
    /// Dächer und Baukörper, deren Last und Steifigkeit fehlen.
    pub nicht_enthalten: Vec<String>,
    /// BIM-23: Begrünung, die zusätzlich zur Dachauflast angesetzt ist.
    pub begruenung: Vec<String>,
}

/// Rechnet den Stand. Läuft im Hintergrund und greift auf keine Datei zu.
#[cfg(test)]
fn rechnen(doc: &Doc, book: &Book, a: &Annahmen, stop: &AtomicBool) -> R<Ergebnis> {
    mit_revision(doc, book, a, stop, None)
}
fn mit_revision(
    doc: &Doc,
    book: &Book,
    a: &Annahmen,
    stop: &AtomicBool,
    revision: Option<u64>,
) -> R<Ergebnis> {
    if a.ergebnis.is_some() {
        let mut neu = a.clone();
        neu.ergebnis = None;
        return mit_revision(doc, book, &neu, stop, revision);
    }
    let mut p = modell::lesen(doc, book, a, stop)?;
    if let Some(n) = revision {
        p.bezug.revision = format!("{} · PLAN-Revision {n}", book.meta.revision);
    }
    for key in a.flaechen.keys().chain(a.staebe.keys()) {
        if p.index(key).is_none_or(|i| {
            let t = &p.teile[i];
            a.flaechen.contains_key(key) != t.frei()
                || a.staebe.contains_key(key)
                    != matches!(
                        t.art.as_str(),
                        "Träger" | "Stütze" | "Dachstab" | lauf::streifen::ART
                    )
        }) {
            return Err(format!("{key} · Ansatz ohne passendes Bauteil. In der Bilanz entfernen oder Zuordnung prüfen."));
        }
    }
    let mut nicht_enthalten = abgleich(doc, book, &p)?;
    for v in crate::tragangaben::bauteile(doc, book) {
        if p.teile_zu(&v.key).any(|t| {
            a.flaechen
                .get(&t.token)
                .is_some_and(|d| d.funktion == lauf::flaechen::Funktion::Ausschluss)
        }) {
            nicht_enthalten.push(v.titel);
        }
    }
    // BIM-23: Eigenlast der Begrünung auf der Dachplatte. Eine fehlende
    // Dachauflast bleibt eine Lücke.
    let gruen = crate::gruendach::dachlast(book);
    let mut mit = a.clone();
    let mut begruenung = Vec::new();
    let mut offen = gruen.fehlt;
    offen.extend(crate::vorbau::lasten(doc, book)); // BIM-38
    if !a.dach_mit_gruen {
        offen.extend(gruen.offen);
        if a.dach > 0. {
            mit.dach += gruen.flaechenlast;
            begruenung = gruen.enthalten;
        }
    }
    if !offen.is_empty() {
        return Err(format!(
            "Lastzuordnung am Bauteil klären · {}",
            offen.join(" · ")
        ));
    }
    let t = annahmen::ableiten(&p, &mit, &book.tragangaben)?;
    let r = lauf::rechnen(&t.system, &p, stop)?;
    if a.kontrollnetz
        && r.faelle()
            .iter()
            .any(|name| r.netzvergleich(name).is_none())
    {
        return Err("Kontrollnetz fehlt für mindestens einen Lastfall.".into());
    }
    if r.weitere()
        .iter()
        .any(|&fach| fach != "Netzvergleich" || !a.kontrollnetz)
    {
        return Err(format!(
            "Der Probelauf zeigt diese Auswertungen noch nicht: {}.",
            r.weitere().join(", ")
        ));
    }
    if a.knickfall
        .as_ref()
        .is_some_and(|fall| !r.faelle().contains(fall))
    {
        return Err("Der Bezugsfall für die Stabilität fehlt. Lastfall erneut wählen.".into());
    }
    r.anschluesse(&a.staebe)?;
    let bilanz = lauf::flaechen::bilanz(&t.system, &p, r.netz(), &a.flaechen)?;
    let mut konvergenz = r.konvergenz();
    if a.folge.is_some() != konvergenz.is_some() {
        return Err("Auftrag und Ergebnis der Netzfolge stimmen nicht überein.".into());
    }
    if r.faelle().is_empty()
        || r.faelle().len() != r.lauf().faelle.len()
        || r.lauf().faelle.iter().any(|v| {
            v.u.len() != r.netz().punkte.len()
                || v.mitte.len() != r.netz().schalen.len()
                || v.enden.len() != r.netz().staebe.len()
                || v.lager.len() != r.netz().lager.len()
                || v.armkraefte.len() != r.netz().arme.len()
        })
    {
        return Err("Lastfälle, Schnittgrößen oder Auflagerreaktionen unvollständig.".into());
    }
    let faelle = r.faelle().iter().enumerate().map(|(i, name)| {
        let zustand = &r.lauf().faelle[i];
        let (last, reaktion) = (zustand.last[2], zustand.reaktion[2]);
        let m = r.netz();
        let mut schalen = BTreeMap::<String, Vec<_>>::new();
        for ((q, _, id), v) in m.schalen.iter().zip(&zustand.mitte) {
            let ort = std::array::from_fn(|j| {
                q.iter().map(|&k| m.punkte[k][j]).sum::<f64>() / q.len() as f64
            });
            schalen.entry(id.clone()).or_default().push((ort, *v));
        }
        let verbindungen = m
            .arme
            .iter()
            .zip(m.anschlusskraefte(zustand))
            .map(|(a, (ende, bezug))| {
                (
                    a.id.clone(),
                    a.ziel.clone(),
                    m.punkte[a.ende],
                    m.punkte[a.bezug],
                    ende,
                    bezug,
                )
            })
            .collect();
        let stabilitaet = (a.knickfall.as_ref() == Some(name)).then(|| r.stabilitaet(name, stop));
        let imperfektion = match (&stabilitaet, &a.imperfektion) {
            (Some(Ok(s)), Some(i)) => Some(s.vergleichen(i)),
            _ => None,
        };
        Fall {
            arbeit: zustand.arbeit.clone(),
            boden: r.boden(i),
            schub: r.schub(i),
            resultierende: [zustand.last, zustand.reaktion],
            wege_mm: zustand.u.clone(),
            schalen,
            verbindungen,
            staebe: r.schnittgroessen(i),
            auflager: r.auflager(i),
            name: name.clone(),
            werte: r
                .bauteile(i)
                .into_iter()
                .map(|(id, w)| (id.to_owned(), w))
                .collect(),
            last,
            reaktion,
            vergleich: r.netzvergleich(name),
            stabilitaet,
            imperfektion,
        }
    });
    let faelle: Vec<_> = faelle.collect();
    if let Some(k) = &mut konvergenz {
        k.moden_abgleichen(
            faelle
                .iter()
                .find_map(|f| f.stabilitaet.as_ref()?.as_ref().ok()),
        );
    }
    for (fall, f) in faelle.iter().zip(&r.lauf().faelle) {
        if f.last
            .iter()
            .zip(f.reaktion)
            .any(|(x, y)| !(x + y).is_finite() || (x + y).abs() > 1e-6 * (1. + x.abs()))
        {
            return Err(format!(
                "{} · Kräfte oder Momente nicht im Gleichgewicht.",
                fall.name
            ));
        }
    }
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Tragwerkslauf abgebrochen.".into());
    }
    let m = r.netz();
    let mut netz = Netz {
        punkte: m.punkte.clone(),
        arme: m
            .arme
            .iter()
            .map(|x| (x.id.clone(), x.ende, x.bezug))
            .collect(),
        lager: m.lager.iter().copied().collect(),
        ..Default::default()
    };
    for (i, (_, _, _, _, id)) in m.staebe.iter().enumerate() {
        netz.achsen
            .entry(id.clone())
            .or_insert_with(|| m.stabachsen(i));
    }
    for (i, (q, _, id)) in m.schalen.iter().enumerate() {
        let basis = m
            .basis(i, id)
            .ok_or_else(|| format!("{id} · Schalenachsen fehlen."))?;
        netz.achsen.entry(id.clone()).or_insert(*basis);
        netz.elemente.entry(id.clone()).or_default().push(q.clone());
    }
    for (i, j, _, _, id) in &m.staebe {
        netz.elemente
            .entry(id.clone())
            .or_default()
            .push(vec![*i, *j]);
    }
    let protokoll = beleg::lauf(
        &p,
        a,
        book,
        doc,
        &faelle,
        &bilanz,
        &netz,
        &konvergenz,
        beleg::AnnahmenImLauf {
            ausgeschlossen: &nicht_enthalten,
            wanddicke: &t.ungeklaert,
            ecklager: &t.ecklager,
        },
    )?;
    Ok(Ergebnis {
        netz,
        bilanz,
        protokoll,
        stand: r.stand.clone(),
        konvergenz,
        annahmen: a.clone(),
        faelle,
        knoten: r.netz().punkte.len(),
        elemente: r.netz().schalen.len() + r.netz().staebe.len(),
        restfehler: (0..r.faelle().len())
            .filter_map(|i| r.bilanz(i))
            .fold(0., |m, b| b.2.max(m)),
        ungeklaert: t.ungeklaert,
        ecklager: t.ecklager,
        nicht_enthalten,
        begruenung,
    })
}

/// Ein fehlender Import darf nicht als Ausschluss durchgehen.
fn abgleich(doc: &Doc, book: &Book, p: &Gebaeude) -> R<Vec<String>> {
    let mut fehlt = Vec::new();
    // BIM-23 ohne eigene Tragfläche. Die Last des Aufbaus wird auf der
    // tatsächlich vorhandenen obersten Dachplatte erfasst.
    let aufbau = crate::baukoerper::dach::daecher(book)
        .iter()
        .filter(|d| {
            d.typ == "gruendach-platte"
                && d.flaechen.is_empty()
                && d.gauben.is_empty()
                && book.house.as_ref().is_some_and(|h| {
                    crate::baukoerper::dach::wand::ebene_von(book, d)
                        .is_some_and(|i| i + 1 == h.levels.len())
                })
                && p.teile.iter().any(|t| t.art == "Dach")
                && !book
                    .tragangaben
                    .zu(&format!("dach/{}", d.id))
                    .is_some_and(|a| a.tragend)
        })
        .map(|d| format!("dach/{}", d.id))
        .collect::<std::collections::BTreeSet<_>>();
    for t in crate::tragangaben::bauteile(doc, book) {
        if p.teile_zu(&t.key).next().is_none() && !aufbau.contains(&t.key) {
            fehlt.push(format!("{} · {}", t.key, t.titel));
        }
    }
    for k in &book.volumes.bodies {
        let id = format!("koerper/{}", k.id);
        if !p
            .teile
            .iter()
            .any(|t| t.token == id || t.token.starts_with(&format!("{id}/")))
        {
            fehlt.push(format!("{id} · {}", k.label));
        }
    }
    fehlt.extend(
        p.meldungen
            .iter()
            .filter(|m| {
                !(aufbau.contains(&m.kennung)
                    && m.grund == "Dachflächen fehlen ganz oder teilweise im Modell")
            })
            .map(|m| format!("{} · {} · {}", m.kennung, m.titel, m.grund)),
    );
    let eigen = book.teilebenen.bereiche.values().any(|b| !b.art.gefuehrt());
    if eigen || !book.teilebenen.teile.is_empty() {
        fehlt.push("Galerien und Zwischenebenen".into());
    }
    if !book.erschliessung.is_empty() {
        fehlt.push("Rampen, Schächte und Aufzüge mit ihren Deckenöffnungen".into());
        // BIM-16
    }
    if fehlt.is_empty() {
        Ok(vec![])
    } else {
        Err(format!(
            "Der Rechenkern übernimmt diese Bauteile noch nicht: {}.",
            fehlt.join(", ")
        ))
    }
}

/// Bezeichnung eines Lastfalls in der Oberfläche.
pub(crate) fn falltitel(name: &str) -> String {
    let art = match name.rsplit_once('-').map_or(name, |(a, _)| a) {
        "G" => "ständige Lasten",
        "Q" => "Nutzlasten",
        "SLS_CHAR" => "Gebrauch, charakteristisch",
        "SLS_FREQ" => "Gebrauch, häufig",
        "SLS_QP" => "Gebrauch, quasi-ständig",
        "ULS_STR" => "Tragfähigkeit",
        _ => return name.into(),
    };
    format!("{art} · {name}")
}
