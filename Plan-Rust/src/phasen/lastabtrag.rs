//! STR-09 · Bestand aus den Bauphasen als vollständiges Modell für den
//! Lastabtrag. Gerechnet wird hier nichts.
use super::*;

type R<T> = Result<T, String>;
pub(crate) type Strecke = [[f64; 2]; 2];

/// Bestand vor dem Umbau und was von seinen Wänden stehen bleibt.
pub(crate) struct Bestand {
    pub doc: Doc,
    pub book: Book,
    /// Kennung der veränderten Wand zu den Strecken, die stehen bleiben.
    pub reste: BTreeMap<String, Vec<Strecke>>,
    /// Neue Durchbrüche: Geschoss und Nummer der Wand von heute.
    pub durchbrueche: BTreeSet<(usize, u32)>,
    /// Die Umbauakte nennt auch Decken, Träger und Aufbauten des Bestands.
    pub vollstaendig: bool,
}

/// `Ok(None)`, solange kein Bestand festgehalten ist.
pub(crate) fn bestand(d: &Doc, b: &Book) -> R<Option<Bestand>> {
    if b.phases.is_empty() {
        return Ok(None);
    }
    let heute = Baseline::read(d, b);
    let akte = b.renovation.as_deref().and_then(|r| {
        let stand = r
            .states
            .iter()
            .rev()
            .filter(|s| s.vollstaendig())
            .find(|s| s.base().is_ok_and(|x| gleicher_bestand(&x, &b.phases)))?;
        stand.im_projekt(b).ok()
    });
    let vollstaendig = akte.is_some();
    let (doc, book) = match akte {
        Some(m) => m,
        None => aus_ausschnitt(d, b)?,
    };
    let durchbrueche = Report::compare(&b.phases, &heute)
        .rows
        .iter()
        .filter(|r| r.cut && r.stage == Removed)
        .map(|r| (r.ix, r.host))
        .collect();
    Ok(Some(Bestand { doc, book, reste: reste(&b.phases, &heute), durchbrueche, vollstaendig }))
}

/// Derselbe Bestand, auch wenn die Quelle anders heißt.
fn gleicher_bestand(a: &Baseline, b: &Baseline) -> bool {
    a.0.len() == b.0.len()
        && a.0.iter().zip(&b.0).all(|(f, g)| {
            f.uid == g.uid && (f.z - g.z).abs() < 1e-7 && f.doc == g.doc && f.keys == g.keys
        })
}

/// Ohne passenden Stand in der Umbauakte sind nur Wände und Öffnungen
/// bekannt. Alles andere kommt aus dem heutigen Entwurf.
fn aus_ausschnitt(d: &Doc, b: &Book) -> R<(Doc, Book)> {
    let (mut doc, mut book) = (d.clone(), b.clone());
    let n = b.house.as_ref().map_or(1, |h| h.levels.len());
    if b.phases.0.len() != n {
        return Err("Seit dem festgehaltenen Bestand hat sich die Zahl der Geschosse geändert.".into());
    }
    let aktiv = b.index();
    for (ix, f) in b.phases.0.iter().enumerate() {
        if b.identity.key(&format!("storey/{ix}")) != f.uid {
            return Err("Die Geschosse passen nicht mehr zum festgehaltenen Bestand.".into());
        }
        let ziel = match &mut book.house {
            Some(h) if ix != aktiv => &mut h.levels[ix].plan,
            _ => &mut doc,
        };
        ziel.items.retain(|v| !matches!(v.kind, Kind::Wall | Kind::Door | Kind::Window | Kind::Air | Kind::Light));
        if ziel.items.iter().any(|v| f.keys.contains_key(&v.id)) {
            return Err("Nummern aus dem Bestand sind heute anders vergeben.".into());
        }
        ziel.items.extend(f.doc.items.iter().cloned());
    }
    for f in &b.phases.0 {
        for (id, key) in &f.keys {
            book.identity.journal_slots().insert(format!("item/{id}"), key.clone());
        }
    }
    book.sync(&doc);
    Ok((doc, book))
}

/// Ein Teilabbruch lässt links die alte Kennung und rechts eine neue Wand
/// zurück. Beide gelten als Rest, wenn Achse, Dicke und Höhe gleich sind.
fn reste(alt: &Baseline, neu: &Baseline) -> BTreeMap<String, Vec<Strecke>> {
    let mut aus = BTreeMap::new();
    for f in &alt.0 {
        let g = neu.0.iter().find(|g| g.uid == f.uid);
        let bekannt: BTreeSet<&String> = f.keys.values().collect();
        for w in f.doc.items.iter().filter(|v| v.kind == Kind::Wall) {
            let l = width(w);
            if l < 1e-6 {
                continue;
            }
            let dir = (w.b - w.a) * (1. / l);
            let auf = |p: Pt| {
                let v = p - w.a;
                (v.x * dir.x + v.y * dir.y, (v.x * dir.y - v.y * dir.x).abs())
            };
            // Strecke einer heutigen Wand auf der alten Achse.
            let strecke = |v: &Item| {
                let ((s, x), (t, y)) = (auf(v.a), auf(v.b));
                let passt = x < 1e-3
                    && y < 1e-3
                    && (v.thick - w.thick).abs() < 1e-3
                    && (v.height - w.height).abs() < 1e-3;
                let (von, bis) = (s.min(t).max(0.), s.max(t).min(l));
                (passt && bis - von > 1e-3).then_some([von, bis])
            };
            let key = &f.keys[&w.id];
            let waende = || {
                g.into_iter().flat_map(|g| {
                    let nur = g.doc.items.iter().filter(|v| v.kind == Kind::Wall);
                    nur.map(|v| (&g.keys[&v.id], v))
                })
            };
            let links = waende().find(|(k, _)| *k == key).and_then(|(_, v)| strecke(v));
            let mut teile: Vec<[f64; 2]> = links.into_iter().collect();
            if let Some([von, bis]) = links.filter(|s| s[1] - s[0] < l - 1e-3) {
                // Schließt eine neue Wand unmittelbar an, ist sie ein Neubau.
                let rechts = waende()
                    .filter(|(k, _)| !bekannt.contains(k))
                    .filter_map(|(_, v)| strecke(v))
                    .filter(|s| s[0] > bis + 1e-3 || s[1] < von - 1e-3);
                teile.extend(rechts);
            }
            if teile.first().is_some_and(|s| s[1] - s[0] >= l - 1e-3) {
                continue;
            }
            let punkt = |t: f64| {
                let p = w.a + dir * t;
                [p.x, p.y]
            };
            aus.insert(key.clone(), teile.into_iter().map(|s| s.map(punkt)).collect());
        }
    }
    aus
}
