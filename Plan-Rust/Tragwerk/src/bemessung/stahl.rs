//! STR-07: Walzprofile, Kaltprofile, Aluminium, Verbund und Stahlanschlüsse.
//!
//! Die vorhandene Fachangabe des Bauteils ist die Vorlage. Sie enthält
//! Werkstoff, Knicklängen, Beiwerte, Feuerwiderstand und Belege. Gesucht
//! werden nur Profil, Dübelzahl, Fußplatte, Anker, Anschlussblech und Naht.
//! Jeder Kandidat läuft durch den vorhandenen Nachweis des Fachmoduls. Die
//! Zugänge dazu stehen dort jeweils in `suche.rs`.
//!
//! Reihenfolge an einem Stab: zuerst das Profil. Ist es ausreichend, unverändert
//! und für diesen Lauf bestätigt, folgen Stützenfuß und Anschlüsse. Vorher
//! wären deren Maße hinfällig, sobald sich das Profil ändert.
use super::{Angabe, Auftrag, Vorschlag};
use crate::{
    aluminium,
    bilanz::Rolle,
    blech,
    fem::{self, Lauf, Netz},
    kaltprofil, stahlanschluss,
    stahlbau::{
        self,
        reihe::{self, Walzform},
    },
    stahlbrand, stuetzenfuss,
    system::{Körper, System, R},
    verbund,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) const STAHL: usize = 6;
pub(crate) const BRAND: usize = 12;
pub(crate) const VERBUND: usize = 14;
pub(crate) const ANSCHLUSS: usize = 16;
pub(crate) const ALUMINIUM: usize = 17;
pub(crate) const BLECH: usize = 22;
pub(crate) const FUSS: usize = 26;
pub(crate) const KALT: usize = 30;

const PROBE: &str =
    "Synthetische Eingaben. Nur für den Softwarevergleich, nicht zur Annahme bestimmt.";
const NEULAUF: &str = "Grundlage · Schnittgrößen des bestätigten Laufs. Ein neues Profil ändert Eigengewicht und Steifigkeit. Nach der Annahme das ganze Gebäude neu rechnen.";
const PROBELAUF: &str = "Grundlage · Für ein anderes Profil rechnet eine Kopie des Netzes mit dessen Steifigkeit neu. Das Eigengewicht stammt aus dem bestätigten Lauf und ändert sich erst nach der Annahme.";
const MODELLREIHE: &str = "Suchbereich · Profile gleicher Art und gleichen Werkstoffs, die im Modell schon vorkommen. Eine Lieferreihe mit Quelle ist dafür nicht hinterlegt.";

pub(crate) fn mm(x: f64) -> String {
    let s = format!("{x:.2}").replace('.', ",");
    s.trim_end_matches('0').trim_end_matches(',').to_owned()
}

/// Ergebnis eines Kandidaten aus einem oder mehreren Nachweisen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Befund {
    pub ausnutzung: f64,
    pub fall: String,
    pub nachweis: String,
    /// Nicht erfüllte Bedingungen ohne eigenen Ausnutzungsgrad.
    pub verletzt: BTreeSet<String>,
    /// Fehlende Angaben oder Nachweise. Damit ist nichts annehmbar.
    pub offen: BTreeSet<String>,
    /// Hinweise zum Umfang des Verfahrens, die bei jedem Ergebnis gelten.
    pub grenzen: BTreeSet<String>,
}
impl Befund {
    /// Merkt sich den höchsten Ausnutzungsgrad. Bei Gleichstand bleibt der
    /// zuerst genannte, damit das Ergebnis immer gleich ausfällt.
    pub fn merke(&mut self, eta: f64, fall: &str, nachweis: &str) {
        if !eta.is_finite() || eta < 0. {
            self.verletzt
                .insert(format!("{nachweis} · Kein gültiger Rechenwert in {fall}."));
        } else if self.fall.is_empty() || eta > self.ausnutzung {
            self.ausnutzung = eta;
            self.fall = fall.into();
            self.nachweis = nachweis.into();
        }
    }
    pub fn dazu(&mut self, b: Self) {
        if !b.fall.is_empty() {
            self.merke(b.ausnutzung, &b.fall, &b.nachweis);
        }
        self.verletzt.extend(b.verletzt);
        self.offen.extend(b.offen);
        self.grenzen.extend(b.grenzen);
    }
    pub fn reicht(&self) -> bool {
        !self.fall.is_empty() && self.ausnutzung <= 1. && self.verletzt.is_empty()
    }
}

/// Ausgang einer Suche über eine feste Reihenfolge von Kandidaten.
pub(crate) struct Auswahl<K> {
    /// Kandidat, seine vollständige Eingabe und das Ergebnis.
    pub gewaehlt: Option<(K, Value, Befund)>,
    /// Kleinste Ausnutzung unter den Kandidaten, die nicht ausreichen.
    pub beste: Option<(String, Befund)>,
    pub geprueft: usize,
    /// Warum Kandidaten nicht rechenbar waren oder ausgeschieden sind.
    pub gruende: Vec<String>,
}
/// Nimmt den ersten Kandidaten, der ausreicht und keine offenen Punkte hat.
/// Gibt es keinen, gilt der erste ausreichende mit seinen offenen Punkten.
pub(crate) fn kleinster<K>(
    kandidaten: impl IntoIterator<Item = K>,
    name: impl Fn(&K) -> String,
    mut pruefen: impl FnMut(&K) -> R<(Value, Befund)>,
) -> Auswahl<K> {
    let mut a = Auswahl {
        gewaehlt: None,
        beste: None,
        geprueft: 0,
        gruende: vec![],
    };
    let mut gesehen = BTreeSet::new();
    for k in kandidaten {
        a.geprueft += 1;
        let (eingabe, b) = match pruefen(&k) {
            Ok(x) => x,
            Err(x) => {
                if gesehen.insert(x.clone()) {
                    a.gruende.push(format!("{} · {x}", name(&k)));
                }
                continue;
            }
        };
        if b.reicht() {
            if b.offen.is_empty() {
                a.gewaehlt = Some((k, eingabe, b));
                return a;
            }
            if a.gewaehlt.is_none() {
                a.gewaehlt = Some((k, eingabe, b));
            }
            continue;
        }
        for x in &b.verletzt {
            if gesehen.insert(x.clone()) {
                a.gruende.push(format!("{} · {x}", name(&k)));
            }
        }
        // Eine verletzte Bedingung zählt mehr als ein kleiner Zahlenwert.
        let rang = |b: &Befund| (!b.verletzt.is_empty(), b.ausnutzung);
        if a.beste.as_ref().is_none_or(|(_, x)| {
            let ((u, x), (v, y)) = (rang(&b), rang(x));
            u < v || u == v && x < y
        }) {
            a.beste = Some((name(&k), b));
        }
    }
    a
}
impl<K> Auswahl<K> {
    /// Trägt Ergebnis oder Misserfolg in den Vorschlag ein. Zurück kommt der
    /// gewählte Kandidat mit seiner Eingabe.
    pub fn eintragen(self, v: &mut Vorschlag, was: &str) -> Option<(K, Value)> {
        v.geprueft += self.geprueft;
        if let Some((k, eingabe, b)) = self.gewaehlt {
            v.uebernehmen(b);
            return Some((k, eingabe));
        }
        v.offen.push(match &self.beste {
            Some((name, b)) if b.ausnutzung > 1. => format!(
                "{was} · Kein Kandidat reicht aus. Am nächsten kommt {name} mit einer Ausnutzung von {}.",
                mm(b.ausnutzung)
            ),
            Some((name, _)) => format!(
                "{was} · Kein Kandidat reicht aus. Am nächsten kommt {name}, dort sind Bedingungen verletzt."
            ),
            None => format!("{was} · Kein Kandidat ließ sich rechnen."),
        });
        if let Some((_, b)) = self.beste {
            v.uebernehmen(b);
        }
        v.offen.extend(self.gruende.into_iter().take(8));
        None
    }
}
impl Vorschlag {
    /// Der höchste Ausnutzungsgrad aller Teile ist maßgebend.
    pub(crate) fn uebernehmen(&mut self, b: Befund) {
        if !b.fall.is_empty() && self.ausnutzung.is_none_or(|x| b.ausnutzung > x) {
            self.ausnutzung = Some(b.ausnutzung);
            self.massgebend = Some((b.fall, b.nachweis));
        }
        for x in b.offen {
            if !self.offen.contains(&x) {
                self.offen.push(x);
            }
        }
        for x in b.grenzen {
            let x = format!("Nicht enthalten · {x}");
            if !self.quellen.contains(&x) {
                self.quellen.push(x);
            }
        }
    }
}
pub(crate) fn angabe(
    name: impl Into<String>,
    vorher: String,
    nachher: String,
    einheit: &str,
    im_modell: bool,
) -> Angabe {
    Angabe {
        name: name.into(),
        vorher,
        nachher,
        einheit: einheit.into(),
        im_modell,
    }
}
/// Synthetische Eingaben sperren jede Annahme, die Suche läuft trotzdem.
pub(crate) fn probe_nennen(s: &System, v: &mut Vorschlag) {
    if s.norm.as_ref().is_some_and(|n| n.probe) {
        v.offen.push(PROBE.into());
    }
}
/// Gründe, aus denen ein Lauf nicht zur Bemessung taugt.
pub(crate) fn sperre(a: &Auftrag, t: &Körper) -> Option<&'static str> {
    if a.run.trim().is_empty() || a.run != a.stand.system.bestaetigt {
        Some("Der Lauf ist nicht bestätigt. Gebäude rechnen und Stand bestätigen.")
    } else if t.gesperrt {
        Some("Das Bauteil ist gesperrt. Offene Modellangaben klären.")
    } else {
        None
    }
}

/// Baustahl nach dem Materialnamen, etwa „S355JR“. „Stahlbeton“ und
/// „Betonstahl“ gehören nicht dazu.
fn baustahl(t: &Körper) -> bool {
    t.material
        .to_uppercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| {
            w == "BAUSTAHL"
                || ["S235", "S275", "S355", "S420", "S460"]
                    .iter()
                    .any(|x| w.starts_with(x))
        })
}
fn aluminiumname(t: &Körper) -> bool {
    let m = t.material.to_uppercase();
    m.contains("ALUMINIUM") || m.contains("EN AW")
}
fn verlangt(a: &Auftrag, t: &Körper, nachweis: usize) -> bool {
    a.stand
        .pruefplan
        .get(&t.id)
        .is_some_and(|v| v.verlangt(nachweis))
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Option<Vorschlag>> {
    let s = a.stand;
    if t.rolle != Rolle::Tragend || t.flaeche {
        return Ok(None);
    }
    let alu = s
        .aluminium
        .as_ref()
        .is_some_and(|e| aluminium::suche::hat(e, &t.id));
    let nr = if alu || aluminiumname(t) {
        ALUMINIUM
    } else if s
        .verbund
        .as_ref()
        .is_some_and(|e| verbund::suche::hat(e, &t.id))
    {
        VERBUND
    } else if t.kaltprofil.is_some() {
        KALT
    } else if t.stahlprofil.is_some() || s.stahlbau.contains_key(&t.id) || baustahl(t) {
        STAHL
    } else {
        return Ok(None);
    };
    if let Some(x) = sperre(a, t) {
        return Ok(Some(Vorschlag::offen(t, nr, x)));
    }
    let r = match nr {
        ALUMINIUM => leichtmetall(a, t),
        VERBUND => verbundtraeger(a, t),
        KALT => kaltgeformt(a, t),
        _ => stab(a, t),
    };
    // Fehlt eine Voraussetzung des Nachweises, ist das eine offene Angabe.
    let mut v = r.unwrap_or_else(|x| Vorschlag::offen(t, nr, x));
    probe_nennen(&s.system, &mut v);
    Ok(Some(v))
}

/// Querschnitt in der Form, die der Bemessungslauf einsetzt.
fn koerper(t: &Körper) -> Value {
    let mut k = json!({"b": t.b, "h": t.h});
    if let Some(p) = &t.stahlprofil {
        k["stahlprofil"] = json!(p);
    }
    if let Some(p) = &t.kaltprofil {
        k["kaltprofil"] = json!(p);
    }
    k
}
fn profilangaben(alt: (&str, &Körper), neu: (&str, &Körper)) -> Vec<Angabe> {
    let mut r = vec![angabe("Profil", alt.0.into(), neu.0.into(), "", true)];
    for (name, x, y) in [("Breite", alt.1.b, neu.1.b), ("Höhe", alt.1.h, neu.1.h)] {
        r.push(angabe(name, mm(x * 1000.), mm(y * 1000.), "mm", true));
    }
    r
}

/// Träger, Stütze oder Verband aus Baustahl.
fn stab(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let s = a.stand;
    let eingabe = s.stahlbau.get(&t.id).ok_or(
        "Stahlbau-Angaben fehlen. Stahlsorte, Knicklängen, Kippnachweis, Verformungsgrenzen und Belege ergänzen.",
    )?;
    let reihe = reihe::suchreihe(t, &s.system.teile)
        .ok_or("Am Bauteil fehlt ein gültiges Stahlprofil. Form und Maße unter Bauteile wählen.")?;
    let vorlage = stahlbau::suche::Vorlage::neu(eingabe, &s.system, t, a.run, a.netz, a.lauf)?;
    let brand = s
        .stahlbrand
        .get(&t.id)
        .map(|v| stahlbrand::suche::Vorlage::neu(v, &s.system, t, a.netz, a.lauf))
        .transpose()?;
    let blech = s.blech.as_ref().filter(|e| e.traeger.contains_key(&t.id));
    let mut v = Vorschlag {
        bauteil: t.id.clone(),
        nachweis: STAHL,
        quellen: reihe.quellen.clone(),
        ..Default::default()
    };
    v.quellen.push(NEULAUF.into());
    if brand.is_none() {
        if verlangt(a, t, BRAND) {
            v.offen.push(
                "Der Nachweisplan verlangt den Brandnachweis. Brandangaben für diesen Stab fehlen."
                    .into(),
            );
        } else {
            v.quellen.push("Nicht enthalten · Brand. Für dieses Bauteil liegt weder eine Brandangabe noch eine Prüfpflicht vor.".into());
        }
    }
    if blech.is_none() && verlangt(a, t, BLECH) {
        v.offen
            .push("Der Nachweisplan verlangt den Blechträgernachweis. Angaben dazu fehlen.".into());
    }
    let auswahl = kleinster(
        reihe.profile,
        |k: &Walzform| k.name.clone(),
        |k| {
            let neu = k.einsetzen(t);
            let (e, mut b) = vorlage.pruefen(&neu)?;
            if let Some(x) = &brand {
                b.dazu(x.pruefen(&neu)?);
            }
            if let Some(x) = blech {
                let liste = [(t.id.clone(), e.clone())].into();
                if gleiches_profil(t, &neu) {
                    b.dazu(blech::suche::pruefen(
                        x, &liste, &s.system, t, a.run, a.netz, a.lauf,
                    )?);
                } else if let Some(beleg) = x.traeger[&t.id].beleg(t, &neu, a.run) {
                    let p = probelauf(a, &neu)?;
                    let stab = stahlbau::suche::Vorlage::neu(
                        &e, &p.system, &neu, a.run, &p.netz, &p.lauf,
                    )?;
                    b.dazu(stab.pruefen(&neu)?.1);
                    b.dazu(blech::suche::pruefen(
                        x, &liste, &p.system, &neu, a.run, &p.netz, &p.lauf,
                    )?);
                    b.grenzen.insert(format!("Profil {} · Steifen, Lastplatten und Nähte mit neuer Steifigkeit und bisherigen Lasten im Probelauf geprüft. {}",k.name,beleg));
                } else {
                    b.offen.insert("Quersteifen, Lastplatten und Nähte des Blechträgers für das neue Profil festlegen und nachweisen.".into());
                }
            }
            let mut e = json!(e);
            e["koerper"] = koerper(&neu);
            Ok((e, b))
        },
    );
    let Some((k, eingabe_neu)) = auswahl.eintragen(&mut v, "Stahlprofil") else {
        if reihe.ohne_reihe {
            v.offen.push(MODELLREIHE.into());
        }
        return Ok(v);
    };
    let neu = k.einsetzen(t);
    v.angaben = profilangaben((&reihe.jetzt, t), (&k.name, &neu));
    v.eingabe = eingabe_neu;
    if k.name != reihe.jetzt || !eingabe.gilt(a.run, &t.id) {
        if verlangt(a, t, FUSS)
            || s.stuetzenfuss
                .as_ref()
                .is_some_and(|e| e.stuetzen.contains_key(&t.id))
        {
            v.quellen.push("Folgeprüfung am neuen Stand · Fußplatte, Kontakt, Anker und Nähte nach Profilbestätigung neu bemessen.".into());
        }
        if verlangt(a, t, ANSCHLUSS) {
            v.quellen.push("Folgeprüfung am neuen Stand · Anschlussbleche, Schrauben und Schweißnähte mit dem bestätigten Profil nachweisen.".into());
        }
    }
    if k.name != reihe.jetzt || !v.offen.is_empty() || !eingabe.gilt(a.run, &t.id) {
        return Ok(v);
    }
    anschluesse(a, t, v)
}

/// Stützenfuß und Anschlüsse eines Stabs, dessen Profil feststeht. Ohne
/// Änderung bleibt der Vorschlag des Stabs mit den geprüften Werten stehen.
fn anschluesse(a: &Auftrag, t: &Körper, mut stab: Vorschlag) -> R<Vorschlag> {
    let s = a.stand;
    let leer = |nachweis| Vorschlag {
        bauteil: t.id.clone(),
        nachweis,
        ..Default::default()
    };
    let fuss = match &s.stuetzenfuss {
        Some(e) => match stuetzenfuss::suche::suchen(e, &s.system, t, a.run, a.netz, a.lauf) {
            Ok(x) => x,
            Err(x) => return Ok(Vorschlag::offen(t, FUSS, x)),
        },
        None => None,
    };
    if fuss.is_none() && verlangt(a, t, FUSS) {
        return Ok(Vorschlag::offen(
            t,
            FUSS,
            "Der Nachweisplan verlangt den Stützenfuß. Platte, Anker, Beton und Belege ergänzen.",
        ));
    }
    if let Some(f) = fuss {
        let mut v = leer(FUSS);
        v.quellen = f.quellen;
        let k = f.auswahl.eintragen(&mut v, "Stützenfuß");
        if let Some((k, eingabe)) = k {
            v.angaben = vec![
                angabe("Fußplatte", mm(f.jetzt.t_mm()), mm(k.t_mm()), "mm", false),
                angabe(
                    "Ankerbolzen",
                    f.jetzt.anker().into(),
                    k.anker().into(),
                    "",
                    false,
                ),
            ];
            v.eingabe = eingabe;
        }
        if !v.offen.is_empty() || v.angaben.iter().any(|a| a.vorher != a.nachher) {
            return Ok(v);
        }
        geprueft(&mut stab, "Stützenfuß", v);
    }
    let gefunden =
        match stahlanschluss::suche::suchen(&s.stahlanschluss, &s.system, t, a.run, a.netz, a.lauf)
        {
            Ok(x) => x,
            Err(x) => return Ok(Vorschlag::offen(t, ANSCHLUSS, x)),
        };
    if gefunden.is_empty() {
        if verlangt(a, t, ANSCHLUSS) {
            return Ok(Vorschlag::offen(t, ANSCHLUSS, "Der Nachweisplan verlangt den Stahlanschluss. Bleche, Schrauben, Nähte und Belege ergänzen."));
        }
        return Ok(stab);
    }
    let mut v = leer(ANSCHLUSS);
    v.quellen = vec![stahlanschluss::suche::RASTER.into()];
    v.eingabe = json!({});
    for x in gefunden {
        let Some((k, eingabe)) = x
            .auswahl
            .eintragen(&mut v, &format!("Anschluss {}", x.name))
        else {
            continue;
        };
        v.angaben.push(angabe(
            format!("{} · Anschlussblech", x.name),
            mm(x.jetzt.blech_mm),
            mm(k.blech_mm),
            "mm",
            false,
        ));
        if let (Some(alt), Some(neu)) = (x.jetzt.naht_mm, k.naht_mm) {
            v.angaben.push(angabe(
                format!("{} · Kehlnaht a", x.name),
                mm(alt),
                mm(neu),
                "mm",
                false,
            ));
        }
        v.eingabe[&x.name] = eingabe;
    }
    if !v.offen.is_empty() || v.angaben.iter().any(|a| a.vorher != a.nachher) {
        return Ok(v);
    }
    geprueft(&mut stab, "Anschlüsse", v);
    Ok(stab)
}
fn geprueft(stab: &mut Vorschlag, was: &str, v: Vorschlag) {
    let Some(eta) = v.ausnutzung.filter(|x| x.is_finite() && *x >= 0.) else {
        stab.offen
            .push(format!("{was} · Belastbare Ausnutzung fehlt."));
        return;
    };
    stab.quellen
        .push(format!("{was} · Unveränderte Ausführung · η {:.3}", eta));
    stab.quellen.extend(v.quellen);
    if stab.ausnutzung.is_none_or(|x| eta > x) {
        stab.ausnutzung = Some(eta);
        stab.massgebend = v
            .massgebend
            .map(|(fall, ort)| (fall, format!("{was} · {ort}")));
    }
    stab.geprueft += v.geprueft;
}

/// Kopie von Modell, Netz und Lauf mit einem anderen Profil an einem Stab.
struct Probelauf {
    system: System,
    netz: Netz,
    lauf: Lauf,
}
fn probelauf(a: &Auftrag, neu: &Körper) -> R<Probelauf> {
    let mut system = a.stand.system.clone();
    *system
        .teile
        .iter_mut()
        .find(|t| t.id == neu.id)
        .ok_or("Bauteil fehlt im Modell.")? = neu.clone();
    let mut netz = a.netz.clone();
    *netz
        .querschnitte
        .get_mut(&neu.id)
        .ok_or("Querschnitt fehlt im Rechenlauf.")? = neu.stabwerte()?;
    // Der Nachweis vergleicht auch Breite und Höhe der Stabelemente.
    for (_, _, b, h, id) in &mut netz.staebe {
        if *id == neu.id {
            (*b, *h) = (neu.b, neu.h);
        }
    }
    let lauf = fem::rechnen(&netz, false).map_err(|x| x.to_string())?;
    Ok(Probelauf { system, netz, lauf })
}

/// Profile aus dem Modell, sortiert nach Fläche und Namen.
struct Modellprofil {
    name: String,
    teil: Körper,
}
fn modellprofile(
    a: &Auftrag,
    t: &Körper,
    gleichartig: impl Fn(&Körper) -> bool,
    name: impl Fn(&Körper) -> String,
) -> Vec<Modellprofil> {
    let mut r = vec![(t.stabwerte().map_or(0., |q| q[0]), t.clone())];
    for x in &a.stand.system.teile {
        if x.rolle != Rolle::Tragend || x.flaeche || x.material != t.material || !gleichartig(x) {
            continue;
        }
        let mut neu = t.clone();
        (neu.b, neu.h) = (x.b, x.h);
        neu.stahlprofil.clone_from(&x.stahlprofil);
        neu.kaltprofil.clone_from(&x.kaltprofil);
        let Ok(q) = neu.stabwerte() else { continue };
        if r.iter().any(|(_, y)| gleiches_profil(y, &neu)) {
            continue;
        }
        r.push((q[0], neu));
    }
    let mut r: Vec<_> = r
        .into_iter()
        .map(|(f, teil)| (f, name(&teil), teil))
        .collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    r.into_iter()
        .map(|(_, name, teil)| Modellprofil { name, teil })
        .collect()
}
fn gleiches_profil(a: &Körper, b: &Körper) -> bool {
    a.b == b.b && a.h == b.h && a.stahlprofil == b.stahlprofil && a.kaltprofil == b.kaltprofil
}
/// Gemeinsamer Ablauf für Aluminium und Kaltprofile.
fn aus_modell(
    a: &Auftrag,
    t: &Körper,
    nachweis: usize,
    was: &str,
    profile: Vec<Modellprofil>,
    pruefen: impl Fn(&Körper, &System, &Netz, &Lauf, bool) -> R<(Value, Befund)>,
) -> Vorschlag {
    let jetzt = profile
        .iter()
        .find(|p| gleiches_profil(&p.teil, t))
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let mut v = Vorschlag {
        bauteil: t.id.clone(),
        nachweis,
        quellen: vec![MODELLREIHE.into(), PROBELAUF.into()],
        ..Default::default()
    };
    if verlangt(a, t, BRAND) {
        v.offen.push("Der Nachweisplan verlangt den Brandnachweis. Für dieses Profil ist er gesondert zu führen.".into());
    } else {
        v.quellen
            .push("Nicht enthalten · Brand und Anschlüsse.".into());
    }
    let auswahl = kleinster(
        profile,
        |k| k.name.clone(),
        |k| {
            let (mut e, b) = if gleiches_profil(&k.teil, t) {
                pruefen(t, &a.stand.system, a.netz, a.lauf, false)?
            } else {
                let p = probelauf(a, &k.teil)?;
                pruefen(&k.teil, &p.system, &p.netz, &p.lauf, true)?
            };
            e["koerper"] = koerper(&k.teil);
            Ok((e, b))
        },
    );
    match auswahl.eintragen(&mut v, was) {
        Some((k, e)) => {
            v.angaben = profilangaben((&jetzt, t), (&k.name, &k.teil));
            v.eingabe = e;
        }
        None => v.offen.push(MODELLREIHE.into()),
    }
    v
}
fn leichtmetall(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let e = a
        .stand
        .aluminium
        .as_ref()
        .filter(|e| aluminium::suche::hat(e, &t.id))
        .ok_or("Aluminium-Angaben fehlen. Legierung, Zeugnis, Knicklängen, Verformungsgrenzen und Belege ergänzen.")?;
    let form = |x: &Körper| x.stahlprofil.as_ref().map(stahlbau::reihe::form);
    if t.stahlprofil.is_none() {
        return Err(
            "Am Aluminiumstab fehlt das Profil. Form und Maße unter Bauteile wählen.".into(),
        );
    }
    let profile = modellprofile(a, t, |x| form(x) == form(t), reihe::bezeichnung);
    Ok(aus_modell(
        a,
        t,
        ALUMINIUM,
        "Aluminiumprofil",
        profile,
        |x, s, m, l, neu| {
            aluminium::suche::pruefen(e, s, &x.id, a.run, m, l, neu).map(|(e, b)| (json!(e), b))
        },
    ))
}
fn kaltgeformt(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let e = a
        .stand
        .kaltprofil
        .as_ref()
        .filter(|e| e.staebe.contains_key(&t.id))
        .ok_or("Kaltprofil-Angaben fehlen. Werkstoff, Halterung, Lasteinleitung, Verformungsgrenzen und Belege ergänzen.")?;
    let name = |x: &Körper| {
        let mut n = format!("Kaltprofil {} × {}", mm(x.h * 1000.), mm(x.b * 1000.));
        if let Some(p) = &x.kaltprofil {
            if p.lippe_mm > 0. {
                n.push_str(&format!(" × {}", mm(p.lippe_mm)));
            }
            n.push_str(&format!(" × {}", mm(p.t_nom_mm)));
        }
        n
    };
    // U- und C-Form bleiben getrennt, weil sich die Anschlüsse unterscheiden.
    let lippe = |x: &Körper| {
        x.kaltprofil
            .as_ref()
            .map(|p| (p.lippe_mm > 0., p.gespiegelt))
    };
    let profile = modellprofile(a, t, |x| lippe(x) == lippe(t), name);
    Ok(aus_modell(
        a,
        t,
        KALT,
        "Kaltprofil",
        profile,
        |x, s, m, l, neu| {
            kaltprofil::suche::pruefen(e, s, x, a.run, m, l, neu).map(|(e, b)| (json!(e), b))
        },
    ))
}
fn verbundtraeger(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let e = a.stand.verbund.as_ref().ok_or("Verbundangaben fehlen.")?;
    let r = verbund::suche::suchen(e, &a.stand.system, &t.id, a.run, a.netz, a.lauf)?;
    let mut v = Vorschlag {
        bauteil: t.id.clone(),
        nachweis: VERBUND,
        quellen: vec![
            "Dübelzahl · ganze Zahlen bis zur vollen Verdübelung aus dem vorhandenen Nachweis."
                .into(),
            "Stahlprofil, Platte und Lastanteile bleiben unverändert. Sie bestimmen Eigengewicht und Bauzustand und brauchen bei einer Änderung einen neuen Gebäudelauf.".into(),
            "Nicht enthalten · Brand und Anschlüsse.".into(),
        ],
        ..Default::default()
    };
    if verlangt(a, t, BRAND) {
        v.offen.push("Der Nachweisplan verlangt den Brandnachweis. Für den Verbundträger ist er gesondert zu führen.".into());
    }
    let name = reihe::bezeichnung(t);
    match r.auswahl.eintragen(&mut v, "Dübelzahl") {
        Some((n, eingabe)) => {
            v.angaben = profilangaben((&name, t), (&name, t));
            v.angaben.push(angabe(
                "Dübel je Trägerhälfte",
                r.jetzt.to_string(),
                n.to_string(),
                "Stück",
                false,
            ));
            v.eingabe = eingabe;
        }
        None => v.offen.push(
            "Reicht die volle Verdübelung nicht aus, Profil, Platte oder Bauzustand im Modell ändern und neu rechnen.".into(),
        ),
    }
    Ok(v)
}

#[cfg(test)]
mod tests;
