//! STR-13 · Eingaben auf ein geändertes PLAN-Modell fortführen und benennen,
//! was weiter gilt. Lasten, Lager und Bauteile führt `System::fortschreiben`
//! fort. Hier kommen die übrigen Fächer, die Vorfassungen und der Bericht dazu.
use super::{
    faecher::{self, kurz, Eintrag, SYSTEM},
    *,
};
use crate::{
    module::{Vorfassung, WERK},
    system::{Körper, System},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Lage {
    /// Gilt weiter wie eingegeben.
    Unveraendert,
    /// Neu im Modell, noch ohne eigene Eingaben.
    Neu,
    /// Modell oder Grundlage geändert. Eingaben erhalten, Nachweis überholt.
    Veraltet,
    /// Eingaben vorhanden, das Bauteil fehlt im Modell.
    Fehlt,
}
impl Lage {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Unveraendert => "Unverändert",
            Self::Neu => "Neu",
            Self::Veraltet => "Veraltet",
            Self::Fehlt => "Fehlt im Modell",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bauteillage {
    pub id: String,
    pub titel: String,
    pub lage: Lage,
    /// Fächer mit Eingaben zu diesem Bauteil.
    pub faecher: Vec<String>,
    pub grund: String,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fachlage {
    pub gruppe: String,
    pub name: String,
    pub lage: Lage,
    /// Bauteile dieses Fachs, die sich geändert haben oder fehlen.
    pub betroffen: Vec<String>,
    pub grund: String,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Abgleich {
    /// Die Änderung in PLAN betrifft das Tragwerk nicht. Bestätigung und
    /// Freigaben bleiben gültig.
    pub modell_gleich: bool,
    pub revisionen: [String; 2],
    pub bauteile: Vec<Bauteillage>,
    pub faecher: Vec<Fachlage>,
    pub hinweise: Vec<String>,
}
impl Abgleich {
    pub fn anzahl(&self, lage: Lage) -> usize {
        self.bauteile.iter().filter(|b| b.lage == lage).count()
    }
    pub fn bauteil(&self, id: &str) -> Option<&Bauteillage> {
        self.bauteile.iter().find(|b| b.id == id)
    }
    pub fn zusammenfassung(&self) -> String {
        if self.modell_gleich {
            return "Das Tragwerk ist von der Änderung in PLAN nicht betroffen.".into();
        }
        format!(
            "Modell abgeglichen · {} Bauteile unverändert, {} veraltet, {} fehlen, {} neu. Eingaben prüfen und das Gesamtsystem neu bestätigen.",
            self.anzahl(Lage::Unveraendert),
            self.anzahl(Lage::Veraltet),
            self.anzahl(Lage::Fehlt),
            self.anzahl(Lage::Neu)
        )
    }
}

fn index(s: &System) -> BTreeMap<&str, &Körper> {
    s.teile.iter().map(|t| (t.id.as_str(), t)).collect()
}
/// Gleicher Körper. Ein umbenanntes Geschoss ändert das Bauteil nicht.
fn gleicher_koerper(a: &Körper, b: &Körper) -> bool {
    a.geschoss == b.geschoss && a == b || {
        let mut a = a.clone();
        a.geschoss.clone_from(&b.geschoss);
        a == *b
    }
}
fn merken(v: &mut Vec<Vorfassung>, neu: Vorfassung) {
    v.retain(|x| x.koerper.id != neu.koerper.id);
    v.push(neu)
}
/// Eigene Angaben, die `System::fortschreiben` bei geänderter Geometrie durch
/// den neuen Vorschlag ersetzt. Eine Angabe ist eigen, wenn sie weder der
/// alten PLAN-Quelle noch dem alten Vorschlag entspricht. Liefert `true`,
/// wenn danach eigene Maße oder Lagen übrig bleiben, die nicht passen.
fn eigene_angaben(k: &Körper, quelle: &Körper, vorschlag: &Körper, neu: &mut Körper) -> bool {
    macro_rules! eigen {
        ($feld:ident) => {
            k.$feld != quelle.$feld && k.$feld != vorschlag.$feld
        };
    }
    macro_rules! halten {
        ($($feld:ident),*) => {$(if eigen!($feld) { neu.$feld.clone_from(&k.$feld) })*};
    }
    halten!(
        rolle,
        ersatz,
        g_gpa,
        stahlprofil,
        bettung,
        gelenke,
        versatz,
        planpunkt
    );
    eigen!(punkte)
        || eigen!(kontur)
        || eigen!(aussparungen)
        || eigen!(loecher)
        || eigen!(bogen)
        || eigen!(b)
        || eigen!(h)
}

/// Neuer Stand und Bericht. `neu` behält bei gleichem Tragwerk den bisherigen
/// Bezug, damit Rechenläufe und Freigaben gültig bleiben. Der wirklich
/// gelesene Stand steht dann in `Plan::gelesen`.
pub(super) fn fortschreiben(alt: &Plan, s: &Stand, neu: &mut Plan) -> R<(Stand, Abgleich)> {
    let revisionen = [alt.bezug.revision.clone(), neu.bezug.revision.clone()];
    let umfang = Umfang::aus(s, alt);
    if alt.bezug == neu.bezug || umfang.wert(alt) == umfang.wert(neu) {
        let mut hinweise = Vec::new();
        if alt.bezug != neu.bezug {
            neu.gelesen = Some(std::mem::replace(&mut neu.bezug, alt.bezug.clone()));
            if revisionen[0] != revisionen[1] {
                hinweise.push(format!(
                    "Das Tragwerk ist seit „{}“ unverändert. Die Nachweise bleiben diesem Stand zugeordnet.",
                    revisionen[0]
                ));
            }
        }
        entwurf::pruefen(neu, s)?;
        let a = bericht(alt, s, neu, s, true, revisionen, hinweise);
        return Ok((s.clone(), a));
    }
    let mut hinweise = Vec::new();
    let (mut basis, mut system) = (alt.clone(), s.system.clone());
    let mut vorfassungen = Vec::new();
    for v in &s.vorfassungen {
        let id = &v.koerper.id;
        let ebene = basis.ebenen.iter().position(|e| *e == v.ebene);
        let zurueck = v.entfallen
            && neu.index(id).is_some()
            && basis.index(id).is_none()
            && !system.teile.iter().any(|t| t.id == *id);
        match ebene.filter(|_| zurueck) {
            // Das Bauteil ist wieder da. Seine Eingaben laufen als
            // gewöhnliches Bauteil durch die Fortschreibung.
            Some(g) => {
                let mut t = v.teil.clone();
                t.geschoss = g;
                basis.teile.push(t);
                system.teile.push(v.koerper.clone());
                hinweise.push(format!(
                    "{id} · Wieder im Modell. Frühere Eingaben übernommen."
                ));
            }
            None => vorfassungen.push(v.clone()),
        }
    }
    let mut stand = s.clone();
    stand.system = system.fortschreiben(&basis, neu);
    let quelle = System::quelle(&basis);
    let mut vorschlag = quelle.clone();
    vorschlag.hoehen = system.hoehen.clone();
    vorschlag.regeln(&basis);
    let mut gleich = BTreeSet::new();
    let plaetze: BTreeMap<String, usize> = stand
        .system
        .teile
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id.clone(), i))
        .collect();
    for k in &system.teile {
        // `quelle` folgt der Reihenfolge von `basis.teile`.
        let i = basis.index(&k.id);
        let vorfassung = |entfallen, i: usize| Vorfassung {
            revision: alt.bezug.revision.clone(),
            entfallen,
            ebene: basis.ebenen[basis.teile[i].geschoss].clone(),
            teil: basis.teile[i].clone(),
            koerper: k.clone(),
        };
        match (i, plaetze.get(&k.id)) {
            (_, Some(&j)) if gleicher_koerper(k, &stand.system.teile[j]) => {
                gleich.insert(k.id.clone());
            }
            (Some(i), Some(&j)) if !k.gesperrt => {
                if eigene_angaben(
                    k,
                    &quelle.teile[i],
                    &vorschlag.teile[i],
                    &mut stand.system.teile[j],
                ) {
                    merken(&mut vorfassungen, vorfassung(false, i));
                    hinweise.push(format!(
                        "{} · Eigene Maße liegen als Vorfassung vor. Neue Geometrie aus PLAN prüfen.",
                        k.id
                    ));
                }
            }
            (Some(i), None)
                if !zeichnung(&basis.teile[i]) || umfang.zeichnungen.contains(&k.id) =>
            {
                merken(&mut vorfassungen, vorfassung(true, i));
            }
            _ => {}
        }
    }
    if stand.system.modellkennung.is_empty() {
        stand.system.modellkennung = system.modellkennung.clone();
    }
    // Offene Hinweise früherer Abgleiche bleiben bis zur Bestätigung stehen.
    for a in &system.aenderungen {
        if !stand.system.aenderungen.contains(a) {
            stand.system.aenderungen.push(a.clone());
        }
    }
    stand.vorfassungen = vorfassungen;
    zuruecksetzen(&mut stand, neu);
    if !s.system.bestaetigt.is_empty() {
        hinweise.push(format!(
            "Die Bestätigung des Gesamtsystems gilt nicht mehr · bisher {}.",
            s.system.pruefer.trim()
        ));
    }
    hinweise.extend(crate::module::akten(&mut stand, &s.system, neu, &gleich));
    entwurf::pruefen(neu, &stand)?;
    let a = bericht(alt, s, neu, &stand, false, revisionen, hinweise);
    Ok((stand, a))
}
/// Bestätigungen, die an den alten Rechenstand gebunden sind.
pub(super) fn zuruecksetzen(s: &mut Stand, p: &Plan) {
    s.system.bestaetigt.clear();
    s.pruefplan = crate::nachweisplan::vorrevision(&s.pruefplan);
    s.felder = crate::bauwerkslauf::bemessung::fortschreiben(&s.felder);
    s.sohllinien.iter_mut().for_each(|l| l.neu_bewerten());
    s.vorschlag = None;
    if s.markierung
        .as_ref()
        .is_some_and(|k| p.index(k).is_none() && !s.system.teile.iter().any(|t| t.id == *k))
    {
        s.markierung = None;
    }
}

fn titel(p: &Plan, id: &str) -> Option<String> {
    p.index(id).map(|i| p.teile[i].label())
}
/// Vergleicht den Stand vor und nach der Fortschreibung.
pub(super) fn bericht(
    alt: &Plan,
    vorher: &Stand,
    neu: &Plan,
    nachher: &Stand,
    modell_gleich: bool,
    revisionen: [String; 2],
    hinweise: Vec<String>,
) -> Abgleich {
    let aktiv = faecher::aktive(vorher, &faecher::eingaben(vorher));
    let nach = index(&nachher.system);
    let vor = index(&vorher.system);
    let mut lagen: BTreeMap<String, (Lage, String)> = BTreeMap::new();
    let neue: BTreeMap<&str, &Bauteil> = neu.teile.iter().map(|t| (t.token.as_str(), t)).collect();
    let alte: BTreeMap<&str, &Bauteil> = alt.teile.iter().map(|t| (t.token.as_str(), t)).collect();
    let relevant = |id: &str, t: Option<&&Bauteil>| {
        t.is_none_or(|t| !zeichnung(t)) || aktiv.iter().any(|e| e.bauteile.contains(id))
    };
    for (id, k) in &vor {
        let (a, n) = (alte.get(id), neue.get(id));
        if !relevant(id, a.or(n)) {
            continue;
        }
        let lage = match (a, n, nach.get(id)) {
            (Some(_), None, _) => (
                Lage::Fehlt,
                "Im Modell entfernt. Eingaben als Vorfassung erhalten.",
            ),
            (_, _, Some(x)) if gleicher_koerper(k, x) => (Lage::Unveraendert, ""),
            (None, Some(_), _) => (
                Lage::Veraltet,
                "Die Kennung war lokal vergeben und steht jetzt für ein PLAN-Bauteil.",
            ),
            _ => (
                Lage::Veraltet,
                "In PLAN geändert. Geometrie, Lasten und Anschluss abgleichen.",
            ),
        };
        lagen.insert((*id).into(), (lage.0, lage.1.into()));
    }
    for v in &nachher.vorfassungen {
        if v.entfallen && !neue.contains_key(v.koerper.id.as_str()) {
            lagen.entry(v.koerper.id.clone()).or_insert((
                Lage::Fehlt,
                format!("Fehlt seit einem Stand nach „{}“.", v.revision),
            ));
        }
    }
    for (id, t) in &neue {
        if !lagen.contains_key(*id) && !zeichnung(t) {
            lagen.insert(
                (*id).into(),
                (Lage::Neu, "Rolle, Lasten und Lager zuordnen.".into()),
            );
        }
    }
    let faecher = aktiv
        .iter()
        .map(|e| fachlage(e, &lagen, modell_gleich, nachher))
        .collect();
    let bauteile = lagen
        .into_iter()
        .map(|(id, (lage, grund))| Bauteillage {
            titel: titel(neu, &id)
                .or_else(|| titel(alt, &id))
                .or_else(|| {
                    let v = nachher.vorfassungen.iter().find(|v| v.koerper.id == id)?;
                    Some(v.teil.label())
                })
                .unwrap_or_else(|| format!("Eigenes Bauteil · {id}")),
            faecher: aktiv
                .iter()
                .filter(|e| e.id != SYSTEM && e.bauteile.contains(&id))
                .map(|e| e.name.to_owned())
                .collect(),
            id,
            lage,
            grund,
        })
        .collect();
    Abgleich {
        modell_gleich,
        revisionen,
        bauteile,
        faecher,
        hinweise,
    }
}
fn fachlage(
    e: &Eintrag,
    lagen: &BTreeMap<String, (Lage, String)>,
    modell_gleich: bool,
    nachher: &Stand,
) -> Fachlage {
    let mit = |lage: Lage| -> Vec<String> {
        e.bauteile
            .iter()
            .filter(|id| lagen.get(*id).is_some_and(|l| l.0 == lage))
            .cloned()
            .collect()
    };
    let (fehlt, veraltet) = (mit(Lage::Fehlt), mit(Lage::Veraltet));
    // Die Werkplanung hängt an ihren Bauteilen, nicht am globalen Lauf.
    let werk = e.id == WERK
        && nachher
            .holzwerk
            .as_ref()
            .is_some_and(|h| h.konflikte(&nachher.system).is_empty());
    let (lage, grund) = if !fehlt.is_empty() && !modell_gleich {
        let ids: Vec<_> = fehlt.iter().map(String::as_str).collect();
        (
            Lage::Fehlt,
            format!("Eingaben erhalten. Im Modell fehlen {}.", kurz(&ids)),
        )
    } else if modell_gleich || werk && veraltet.is_empty() {
        (Lage::Unveraendert, String::new())
    } else if veraltet.is_empty() {
        (
            Lage::Veraltet,
            "Eigene Bauteile unverändert. Die Schnittgrößen gehören zum bisherigen Gesamtmodell."
                .into(),
        )
    } else {
        let ids: Vec<_> = veraltet.iter().map(String::as_str).collect();
        (
            Lage::Veraltet,
            format!("Eingaben erhalten. Geändert sind {}.", kurz(&ids)),
        )
    };
    Fachlage {
        gruppe: e.gruppe.into(),
        name: e.name.into(),
        lage,
        betroffen: fehlt.into_iter().chain(veraltet).collect(),
        grund,
    }
}
