//! STR-18 · Bemessungslauf über alle tragenden Bauteile. Der Lauf fragt je
//! Bauteil alle Fächer, setzt annehmbare Vorschläge in einer Kopie ein und
//! rechnet das Gebäude neu, bis sich kein Maß mehr ändert. Modell und
//! Fachstand bleiben dabei unverändert.
use super::{
    annahme, fachbuch,
    fachbuch::Fachbuch,
    gruendung::lage,
    verlauf::{Schritt, Verlauf, Wechsel},
    Angabe, Auftrag, Fach, Suche, Vorschlag,
};
use crate::{
    bilanz::Rolle,
    entwurf::Stand,
    fem::{Lauf, Netz},
    plan::Plan,
    system::{Körper, R},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, Receiver},
        Arc,
    },
};

/// Rechengrenze, damit der Lauf immer endet. Kein Wert aus einer Norm.
pub(crate) const MAX_DURCHLAEUFE: usize = 8;
pub(super) const ABBRUCH: &str = "Bemessungslauf abgebrochen.";

pub(crate) type Faecher = &'static [(Fach, Suche)];
type Rechnung = (Arc<Netz>, Arc<Lauf>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lage {
    /// Vom Menschen gesperrt. Kein Fach hat dafür etwas gesucht.
    Gesperrt,
    /// Kein zuständiges Fach oder fehlende Angaben.
    Offen,
    /// Kein geprüfter Kandidat reicht aus.
    Ueberschritten,
    Vorschlag,
    /// Maße und Eingaben gelten schon.
    Unveraendert,
}
impl Lage {
    pub fn text(self) -> &'static str {
        match self {
            Self::Gesperrt => "Gesperrt",
            Self::Offen => "Offen",
            Self::Ueberschritten => "Überschritten",
            Self::Vorschlag => "Vorschlag",
            Self::Unveraendert => "Unverändert",
        }
    }
    fn blockiert(self) -> bool {
        matches!(self, Self::Gesperrt | Self::Offen | Self::Ueberschritten)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eintrag {
    /// `None`, wenn kein Fach zuständig ist.
    pub fach: Option<Fach>,
    pub lage: Lage,
    /// Durchlauf, falls ein späterer diesen Nachweis nicht mehr nennt.
    pub aus: Option<usize>,
    pub vorschlag: Vorschlag,
}
impl Eintrag {
    fn offen(t: &Körper, fach: Option<Fach>, nr: usize, grund: impl Into<String>) -> Self {
        Self {
            fach,
            lage: Lage::Offen,
            aus: None,
            vorschlag: Vorschlag::offen(t, nr, grund),
        }
    }
    fn sperren(&mut self, grund: String) {
        if self.lage != Lage::Ueberschritten {
            self.lage = Lage::Offen;
        }
        self.vorschlag.offen.push(grund);
    }
}
type Teile = BTreeMap<String, Vec<Eintrag>>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ausgang {
    /// Kein Maß ändert sich mehr.
    Ruhe,
    /// Die Maße kehren zu einem früheren Stand zurück.
    Schwingt(Vec<Wechsel>),
    /// Nach der letzten zulässigen Runde ändern sich diese Bauteile noch.
    Obergrenze(BTreeSet<String>),
    /// Mit den neuen Maßen ließ sich das Gebäude nicht rechnen. Es gelten die
    /// Vorschläge aus dem bestätigten Lauf.
    Rechenfehler(String),
}
#[derive(Clone, Debug)]
pub(crate) struct Bericht {
    /// Fachstand, für den das Ergebnis gilt.
    pub basis: String,
    pub pruefplan: String,
    pub run: String,
    pub durchlaeufe: usize,
    pub ausgang: Ausgang,
    pub teile: Teile,
    /// Was der Lauf außerhalb der Vorschläge angepasst hat oder nicht konnte.
    pub hinweise: Vec<String>,
    pub(super) verlauf: Verlauf,
}
impl Bericht {
    pub fn meldung(&self) -> String {
        let n = match self.durchlaeufe {
            1 => "1 Durchlauf".to_owned(),
            n => format!("{n} Durchläufen"),
        };
        match &self.ausgang {
            Ausgang::Ruhe => format!("Nach {n} ändert sich kein Maß mehr."),
            Ausgang::Schwingt(w) => format!(
                "Die Maße kommen nicht zur Ruhe. {} Ein Maß festlegen oder das Bauteil sperren und den Lauf wiederholen.",
                w.iter().map(Wechsel::text).collect::<Vec<_>>().join(" ")
            ),
            Ausgang::Obergrenze(ids) => format!(
                "Nach {n} ändern sich noch Maße an {}. Der Lauf endet hier. Maße prüfen und den Lauf wiederholen.",
                ids.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
            Ausgang::Rechenfehler(x) if self.durchlaeufe==0 => format!("Bemessung vor dem ersten Durchlauf angehalten. {x}"),
            Ausgang::Rechenfehler(x) => format!(
                "Mit den vorgeschlagenen Maßen ließ sich das Gebäude noch nicht rechnen. {x} Die Vorschläge gelten für den bestätigten Lauf und sind nach der Annahme neu zu prüfen."
            ),
        }
    }
    pub fn ruhig(&self) -> bool {
        self.ausgang == Ausgang::Ruhe
    }
    pub fn hat(&self, id: &str, lage: Lage) -> bool {
        self.teile
            .get(id)
            .is_some_and(|v| v.iter().any(|e| e.lage == lage))
    }
    /// Warum sich für dieses Bauteil nichts annehmen lässt.
    pub fn sperre(&self, id: &str) -> Option<&'static str> {
        let Some(v) = self.teile.get(id) else {
            return Some("Das Bauteil gehört nicht zu diesem Lauf.");
        };
        for (lage, text) in [
            (Lage::Gesperrt, "Das Bauteil ist gesperrt."),
            (Lage::Ueberschritten, "Kein geprüfter Kandidat reicht aus."),
            (Lage::Offen, "Es fehlen noch Angaben."),
        ] {
            if v.iter().any(|e| e.lage == lage) {
                return Some(text);
            }
        }
        if matches!(self.ausgang, Ausgang::Schwingt(_) | Ausgang::Obergrenze(_)) {
            return Some("Die Maße sind noch vorläufig.");
        }
        let mut neu = v.iter().filter(|e| e.lage == Lage::Vorschlag).peekable();
        if neu.peek().is_none() {
            return Some("Maße und Eingaben gelten schon.");
        }
        neu.all(|e| {
            !fachbuch::bekannt(e.vorschlag.nachweis)
                && !e
                    .vorschlag
                    .angaben
                    .iter()
                    .any(|a| a.im_modell && a.geaendert())
        })
        .then_some("Die Angaben im Fachbereich von Hand eintragen.")
    }
}

/// Stand des laufenden Durchlaufs für die Anzeige.
#[derive(Default)]
pub(crate) struct Fortschritt {
    durchlauf: AtomicUsize,
    fertig: AtomicUsize,
    gesamt: AtomicUsize,
}
impl Fortschritt {
    /// Durchlauf, geprüfte Bauteile, alle Bauteile.
    pub fn werte(&self) -> [usize; 3] {
        [&self.durchlauf, &self.fertig, &self.gesamt].map(|x| x.load(Ordering::Relaxed))
    }
}

fn unveraendert(s: &Stand, v: &Vorschlag, buch: &mut Fachbuch) -> R<bool> {
    Ok(!v.angaben.iter().any(|a| a.geaendert())
        && (!fachbuch::bekannt(v.nachweis) || buch.enthaelt(s, v)?))
}
fn einordnen(
    a: &Auftrag,
    t: &Körper,
    fach: Fach,
    mut v: Vorschlag,
    buch: &mut Fachbuch,
) -> Eintrag {
    if v.bauteil != t.id {
        return Eintrag::offen(
            t,
            Some(fach),
            v.nachweis,
            format!("Die Suche nennt ein anderes Bauteil ({}).", v.bauteil),
        );
    }
    let lage = if v.ausnutzung.is_some_and(|x| x.is_finite() && x > 1.) {
        Lage::Ueberschritten
    } else if !v.annehmbar() {
        if v.offen.is_empty() {
            v.offen.push(
                if v.angaben.is_empty() {
                    "Die Suche nennt weder Maße noch Bewehrung."
                } else {
                    "Eine gültige Ausnutzung fehlt."
                }
                .into(),
            );
        }
        Lage::Offen
    } else {
        // Nur zeigen, was sich später auch einsetzen lässt.
        let probe = annahme::masse_pruefen(&a.stand.system, t, &v)
            .and_then(|()| buch.pruefen(a.stand, &v))
            .and_then(|()| unveraendert(a.stand, &v, buch));
        match probe {
            Ok(true) => Lage::Unveraendert,
            Ok(false) => Lage::Vorschlag,
            Err(x) => {
                v.offen.push(x);
                Lage::Offen
            }
        }
    };
    Eintrag {
        fach: Some(fach),
        lage,
        aus: None,
        vorschlag: v,
    }
}
const UNGEPRUEFT: &str = "Der STRUCT-Lauf ist als ungeprüft gekennzeichnet.";
/// Zwischenläufe sind immer ungeprüft. Bei einer Fläche, die der Lauf selbst
/// erneuert hat, ist das eine Grenze und keine fehlende Angabe. Hat ein Mensch
/// die Fläche übernommen, bleibt der Hinweis offen.
pub(crate) fn zwischenlauf(start: &Stand, kopie: &Stand, v: &mut Vorschlag) {
    let lauf = |s: &Stand| {
        let b = s.bewehrung.as_ref()?;
        b.daten.flaechenlauf(&v.bauteil).map(str::to_owned)
    };
    let neu = lauf(kopie);
    if neu.is_none() || neu == lauf(start) {
        return;
    }
    let vorher = v.offen.len();
    v.offen.retain(|x| x != UNGEPRUEFT);
    if v.offen.len() < vorher {
        v.quellen.push(
            "Grenze des Nachweises · Schnittgrößen aus einem ungeprüften Zwischenlauf. Nach der Annahme neu rechnen und die Fläche neu zuordnen."
                .into(),
        );
    }
}
/// Zwei Fächer dürfen für dasselbe Maß nicht Verschiedenes vorschlagen.
fn widerspruch(v: &mut [Eintrag]) {
    let mut werte: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for a in v
        .iter()
        .filter(|e| !e.lage.blockiert())
        .flat_map(|e| &e.vorschlag.angaben)
        .filter(|a| a.im_modell)
    {
        werte
            .entry(a.name.clone())
            .or_default()
            .insert(a.neu_text());
    }
    for (name, w) in werte.into_iter().filter(|(_, w)| w.len() > 1) {
        let w = w.into_iter().collect::<Vec<_>>().join(" und ");
        for e in v.iter_mut().filter(|e| {
            e.vorschlag
                .angaben
                .iter()
                .any(|a| a.im_modell && a.name == name)
        }) {
            e.sperren(format!("{name} · Die Fächer schlagen {w} vor."));
        }
    }
}
/// Überschneidungen neuer Fundamente zeigen sich erst über alle Vorschläge.
/// Beide Bauteile bleiben offen. Die Grundstücksgrenze kennt der Lauf nicht.
fn fundamentlage(teile: &mut Teile) {
    let mut v: Vec<_> = teile
        .values()
        .flatten()
        .map(|e| e.vorschlag.clone())
        .collect();
    if lage::lagepruefung(&mut v, None).is_empty() {
        return;
    }
    for (e, neu) in teile.values_mut().flatten().zip(v) {
        let bisher = e.vorschlag.offen.len();
        for text in neu.offen.into_iter().skip(bisher) {
            e.sperren(text);
        }
    }
}
/// Vergleicht die Lasten an den Fundamentsohlen mit den Auflagerkräften.
/// Unvollständige Lastpfade sperren die Übernahme der beteiligten Fundamente.
fn fundamentbilanz(a: &Auftrag, teile: &mut Teile) -> Vec<String> {
    let v: Vec<_> = teile
        .values()
        .flatten()
        .map(|e| e.vorschlag.clone())
        .collect();
    let kn = |x: f64| format!("{x:.1}").replace('.', ",");
    let mut paare = vec![];
    let b = lage::mit_stoessen(a, &v, &mut paare);
    if !paare.is_empty() {
        let mut eintraege: Vec<_> = teile.values_mut().flatten().collect();
        for (i, j, text) in paare {
            for index in [i, j] {
                let e = &mut eintraege[index];
                e.vorschlag.quellen.push(text.clone());
                if !e
                    .vorschlag
                    .offen
                    .iter()
                    .any(|q| q.contains("Gemeinsames Fundament"))
                {
                    e.sperren("Gemeinsames Fundament nachweisen.".into());
                }
            }
        }
    }
    let mut aus = vec![];
    if !v.iter().any(|q| q.nachweis == 9 && !q.angaben.is_empty()) {
        return aus;
    }
    let vorhanden: BTreeSet<_> = b.iter().map(|q| q.fall.as_str()).collect();
    let fehlt: Vec<_> = a
        .netz
        .design
        .iter()
        .filter(|q| {
            matches!(q.kind, "ULS_STR" | "SLS_CHAR" | "SLS_QP" | "ULS_EQU")
                && !vorhanden.contains(q.case.as_str())
        })
        .collect();
    if let Some(q) = fehlt.first() {
        aus.push(format!("Gründung · Lastpfad für {} Kombinationen ab {} nicht vollständig bilanziert. Jede Lagerreaktion genau einmal zuordnen.",fehlt.len(),q.case));
    }
    let relativ =
        |q: &lage::Bilanz| (q.auflager_kn - q.fundamente_kn).abs() / q.auflager_kn.abs().max(1.);
    if let Some(x) = b
        .iter()
        .max_by(|a, b| relativ(a).total_cmp(&relativ(b)))
        .filter(|x| !relativ(x).is_finite() || relativ(x) > 0.001)
    {
        aus.push(format!(
            "Gründung · {} · Auflagerkräfte {} kN, Fundamente {} kN.",
            x.fall,
            kn(x.auflager_kn),
            kn(x.fundamente_kn)
        ));
    }
    for (i, titel) in ["Hx [kN]", "Hy [kN]", "Mz um den Ursprung [kNm]"]
        .iter()
        .enumerate()
    {
        let abweichung = |q: &lage::Bilanz| {
            (q.lager_xy_mz[i] - q.sohlen_xy_mz[i]).abs() / q.lager_xy_mz[i].abs().max(1.)
        };
        if let Some(q) = b
            .iter()
            .max_by(|a, b| abweichung(a).total_cmp(&abweichung(b)))
            .filter(|q| !abweichung(q).is_finite() || abweichung(q) > 0.001)
        {
            aus.push(format!(
                "Gründung · {} · {titel} · Lager {:.5}, Sohlen {:.5}. Lastpfad abgleichen.",
                q.fall, q.lager_xy_mz[i], q.sohlen_xy_mz[i]
            ));
        }
    }
    if let Some(x) = b.iter().find(|q| !q.seitlich.is_empty()) {
        aus.push(format!("Gründung · {} · Seitliche Lager {:?} mit H oder Mz ohne vertikale Halterung. Weiterleitung bis zur Gründung separat nachweisen.",x.fall,x.seitlich));
    }
    if let Some(x) = b.first() {
        for (knoten, text) in [
            (&x.ohne, "ohne vorgeschlagenes Fundament"),
            (&x.mehrfach, "unter mehreren Fundamenten"),
        ] {
            if !knoten.is_empty() {
                aus.push(format!("Gründung · Lagerknoten {knoten:?} {text}."));
            }
        }
    }
    if !aus.is_empty() {
        for e in teile
            .values_mut()
            .flatten()
            .filter(|e| e.vorschlag.nachweis == 9)
        {
            for hinweis in &aus {
                e.sperren(hinweis.clone());
            }
        }
    }
    aus
}
// Die Fachmodule behandeln reguläre STR-Fälle. Eine Erdbeben- oder
// Ermüdungskombination darf dabei nicht als mitgeprüft erscheinen.
fn einwirkungen(a: &Auftrag) -> Vec<String> {
    let s = &a.stand.system;
    let mut gründe = vec![];
    if let Some(l) = &s.lastansatz {
        gründe.extend(
            l.ungeklaert()
                .iter()
                .map(|o| format!("Lastansatz · {} · {}", o.kennung, o.text)),
        );
    }
    if let Some(n) = &s.norm {
        let wind = crate::lastmodelle::wetter::gebaeude::vorlage(true);
        let mut gedeckt = BTreeSet::new();
        for d in a.netz.design.iter().filter(|d| d.kind == "ULS_STR") {
            for (name, k) in &d.factors {
                if k.is_finite() && *k != 0. {
                    gedeckt.insert(name);
                }
            }
        }
        for (name, q) in &n.aktionen {
            if q.gruppe != wind && !q.nutzlast {
                continue;
            }
            let art = if q.gruppe == wind { "Wind" } else { "Nutzlast" };
            if q.quelle.trim().is_empty() || q.kategorie.trim().is_empty() {
                gründe.push(format!(
                    "{art} · {name} · Kategorie und Quelle der Einwirkung ergänzen."
                ));
            }
            if !gedeckt.contains(name) {
                gründe.push(format!(
                    "{art} · {name} · Keine reguläre STR-Kombination mit wirksamem Faktor."
                ));
            }
        }
    }
    for (art, bezeichnung) in [("ULS_SEIS", "Erdbeben"), ("ULS_FAT", "Ermüdung")] {
        let faelle: Vec<_> = a.netz.design.iter().filter(|d| d.kind == art).collect();
        if let Some(d) = faelle.first() {
            gründe.push(format!("{bezeichnung} · {} Kombinationen ab {}. Der reguläre STR-Nachweis deckt {art} nicht ab. Getrennte Bemessung erforderlich.",faelle.len(),d.case));
        } else if art == "ULS_SEIS" && s.ersatzbeben.is_some() {
            gründe.push("Erdbebenansatz vorhanden. Erdbebenfälle fehlen im Lauf.".into());
        }
    }
    gründe
}
#[test]
fn str04_wind_nutzung_und_beben_getrennt() {
    use crate::norm::{Aktion, Ansatz, Fall};
    let mut s = Stand::default();
    let mut n = Ansatz::default();
    n.aktionen.insert(
        "W1".into(),
        Aktion {
            gruppe: crate::lastmodelle::wetter::gebaeude::vorlage(true).into(),
            quelle: "Standort".into(),
            kategorie: "Wind".into(),
            ..Default::default()
        },
    );
    n.aktionen.insert(
        "Q".into(),
        Aktion {
            nutzlast: true,
            quelle: "Raumbuch".into(),
            kategorie: "A".into(),
            ..Default::default()
        },
    );
    s.system.norm = Some(n);
    let mut netz = Netz::default();
    let lauf = Lauf {
        faelle: vec![],
        anzahl: 0,
    };
    let pruefen = |netz: &Netz| {
        einwirkungen(&Auftrag {
            stand: &s,
            run: "Test",
            netz,
            lauf: &lauf,
        })
    };
    let mut d = Fall {
        case: "K1".into(),
        kind: "ULS_STR",
        leading: None,
        factors: [("Q".into(), 1.), ("W1".into(), 0.)].into(),
        formel: "Test",
    };
    netz.design.push(d.clone());
    let offen = pruefen(&netz);
    assert_eq!(offen.len(), 1);
    assert!(offen[0].contains("W1"));
    netz.design[0].factors.insert("W1".into(), 1.);
    assert!(pruefen(&netz).is_empty());
    d.kind = "ULS_SEIS";
    d.case = "E1".into();
    netz.design.push(d);
    assert!(pruefen(&netz)[0].contains("E1"));
}
/// Ein Durchgang. Jedes tragende Bauteil bekommt mindestens einen Eintrag.
pub(super) fn suchen(
    a: &Auftrag,
    start: &Stand,
    faecher: Faecher,
    fort: &Fortschritt,
    stop: &AtomicBool,
) -> R<Teile> {
    let fehlend = einwirkungen(a);
    let tragend: Vec<_> = a
        .stand
        .system
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .collect();
    fort.gesamt.store(tragend.len(), Ordering::Relaxed);
    let mut buch = Fachbuch::default();
    let mut teile = Teile::new();
    for (i, t) in tragend.into_iter().enumerate() {
        fort.fertig.store(i, Ordering::Relaxed);
        if stop.load(Ordering::Relaxed) {
            return Err(ABBRUCH.into());
        }
        let mut v = vec![];
        if t.gesperrt {
            v.push(Eintrag {
                lage: Lage::Gesperrt,
                ..Eintrag::offen(
                    t,
                    None,
                    0,
                    "Das Bauteil ist gesperrt. Zum Bemessen die Sperre lösen.",
                )
            });
        } else {
            for &(fach, suche) in faecher {
                match suche(a, t) {
                    Ok(None) => {}
                    Ok(Some(mut x)) => {
                        zwischenlauf(start, a.stand, &mut x);
                        v.push(einordnen(a, t, fach, x, &mut buch))
                    }
                    Err(x) => v.push(Eintrag::offen(t, Some(fach), 0, x)),
                }
            }
            if v.is_empty() {
                v.push(Eintrag::offen(
                    t,
                    None,
                    0,
                    "Kein Fach ist zuständig. Baustoff, Querschnitt und Lage im Modell prüfen.",
                ));
            }
            if t.bettung.is_some()
                && !v
                    .iter()
                    .any(|e| e.vorschlag.nachweis == super::beton::FLAECHE)
            {
                for e in v.iter_mut().filter(|e| e.vorschlag.nachweis == 40) {
                    e.sperren(
                        "Für die Bodenplatte fehlt die zugehörige Flächenbemessung (34).".into(),
                    );
                }
            }
            widerspruch(&mut v);
            for e in &mut v {
                for grund in &fehlend {
                    e.sperren(grund.clone());
                }
            }
        }
        teile.entry(t.id.clone()).or_default().extend(v);
    }
    fundamentlage(&mut teile);
    fort.fertig
        .store(fort.gesamt.load(Ordering::Relaxed), Ordering::Relaxed);
    if stop.load(Ordering::Relaxed) {
        return Err(ABBRUCH.into());
    }
    Ok(teile)
}
fn brauchbar(teile: &Teile) -> impl Iterator<Item = &Vorschlag> {
    teile
        .values()
        .filter(|v| frei(v))
        .flatten()
        .map(|e| &e.vorschlag)
}
fn uebernehmen(s: &mut Stand, teile: &Teile) -> R<()> {
    let mut buch = Fachbuch::default();
    for v in brauchbar(teile) {
        annahme::masse_setzen(&mut s.system, v)?;
        buch.eintragen(s, v)?;
    }
    buch.schreiben(s)
}

/// Legt neue Einträge auf die früheren eines Bauteils. Ein Fach darf je
/// Durchlauf einen anderen Nachweis nennen, etwa erst den Stab und dann den
/// Anschluss. Die Kopie enthält beide, also muss es auch die Annahme.
/// Modellmaße stehen danach nur einmal im Stapel, mit dem letzten Wert.
fn auflegen(stapel: &mut Vec<Eintrag>, mut neu: Vec<Eintrag>) {
    for n in &mut neu {
        profilwerte(stapel, &mut n.vorschlag);
    }
    stapel.retain(|a| {
        !neu.iter()
            .any(|n| fachbuch::ersetzt(&n.vorschlag, &a.vorschlag))
    });
    for a in stapel.iter_mut() {
        a.vorschlag.angaben.retain(|x| {
            !x.im_modell
                || !neu
                    .iter()
                    .flat_map(|n| &n.vorschlag.angaben)
                    .any(|y| y.im_modell && y.name == x.name)
        });
    }
    stapel.extend(neu);
}
fn profil(v: &Vorschlag) -> Option<String> {
    v.angaben
        .iter()
        .find(|a| a.im_modell && a.name == "Profil")
        .map(Angabe::neu_text)
}
/// Bleibt ein neues Profil im nächsten Durchlauf gleich, nennt das Fach seine
/// Querschnittswerte nicht noch einmal. Die Annahme braucht sie trotzdem.
fn profilwerte(stapel: &[Eintrag], v: &mut Vorschlag) {
    let Some(p) = profil(v).filter(|_| v.eingabe.get("koerper").is_none()) else {
        return;
    };
    let werte = stapel
        .iter()
        .rev()
        .map(|e| &e.vorschlag)
        .filter(|a| profil(a).as_ref() == Some(&p))
        .find_map(|a| a.eingabe.get("koerper"));
    if let Some(k) = werte {
        if v.eingabe.is_null() || v.eingabe.is_object() {
            v.eingabe["koerper"] = k.clone();
        }
    }
}
fn frei(v: &[Eintrag]) -> bool {
    !v.iter().any(|e| e.lage.blockiert())
}

/// Bauteil und Angabe mit dem Wert vor dem ersten Durchlauf. Ein Modellmaß
/// ist für alle Nachweise dasselbe, sonst zählt der Nachweis mit.
type Anfang = BTreeMap<(String, Option<usize>, String), String>;
fn schluessel(v: &Vorschlag, a: &Angabe) -> (String, Option<usize>, String) {
    (
        v.bauteil.clone(),
        (!a.im_modell).then_some(v.nachweis),
        a.name.clone(),
    )
}
fn merken(anfang: &mut Anfang, teile: &Teile) {
    for v in teile.values().flatten().map(|e| &e.vorschlag) {
        for a in &v.angaben {
            anfang
                .entry(schluessel(v, a))
                .or_insert_with(|| a.vorher.clone());
        }
    }
}
/// Vergleicht das Ergebnis der Kopie wieder mit dem wirklichen Stand.
fn zurueckfuehren(
    start: &Stand,
    teile: &mut Teile,
    anfang: &Anfang,
    geaendert: &BTreeMap<String, BTreeSet<String>>,
) {
    let mut buch = Fachbuch::default();
    for (id, v) in teile {
        let blockiert = !frei(v);
        for e in v.iter_mut() {
            for i in 0..e.vorschlag.angaben.len() {
                let key = schluessel(&e.vorschlag, &e.vorschlag.angaben[i]);
                if let Some(x) = anfang.get(&key) {
                    e.vorschlag.angaben[i].vorher = x.clone();
                }
            }
            if !e.lage.blockiert() {
                match unveraendert(start, &e.vorschlag, &mut buch) {
                    Ok(true) => e.lage = Lage::Unveraendert,
                    Ok(false) => e.lage = Lage::Vorschlag,
                    Err(x) => e.sperren(x),
                }
            }
        }
        // Was am Ende doch wie vorher ist, braucht keine eigene Zeile.
        v.retain(|e| e.aus.is_none() || e.lage != Lage::Unveraendert);
        if let Some(m) = geaendert.get(id).filter(|_| blockiert) {
            let text = m.iter().cloned().collect::<Vec<_>>().join(", ");
            if let Some(e) = v.iter_mut().find(|e| e.lage.blockiert()) {
                e.vorschlag.offen.push(format!(
                    "Im letzten Durchlauf mit {text} gerechnet. Dieses Maß gilt noch nicht."
                ));
            }
        }
    }
}

/// Die ganze Schleife. `rechnen` liefert den Gebäudelauf für einen geänderten
/// Stand, dessen Bestätigung nur in dieser Kopie gilt.
#[allow(clippy::too_many_arguments)]
pub(super) fn schleife(
    p: &Plan,
    start: &Stand,
    faecher: Faecher,
    (mut m, mut l): Rechnung,
    mut rechnen: impl FnMut(&mut Stand) -> R<Rechnung>,
    fort: &Fortschritt,
    stop: &AtomicBool,
) -> R<Bericht> {
    let run = start.system.stand(p);
    if start.system.bestaetigt != run {
        return Err("Zuerst das Gesamtmodell bestätigen und rechnen.".into());
    }
    let basis = crate::nachweisplan::basis(start, &run);
    let mut verlauf = annahme::verlauf(start);
    // Vor der Flächenerneuerung prüfen. Ein veralteter Ausgangsstand
    // darf auch bei leeren Kombinationen nicht als Ruhezustand enden.
    if let Some(a) = &start.system.lastansatz {
        if a.zustand(&start.system, p) != crate::lastansatz::Zustand::Bestaetigt {
            let grund = a
                .pruefen(&start.system, p)
                .err()
                .unwrap_or_else(|| "Lastansatz des Ausgangsstands zuerst bestätigen.".into());
            let teile = start
                .system
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend)
                .map(|t| {
                    (
                        t.id.clone(),
                        vec![Eintrag::offen(t, None, 0, grund.clone())],
                    )
                })
                .collect();
            return Ok(Bericht {
                basis,
                pruefplan: crate::system::hash(&start.pruefplan),
                run,
                durchlaeufe: 0,
                ausgang: Ausgang::Rechenfehler(grund),
                teile,
                hinweise: vec![],
                verlauf,
            });
        }
    }
    let mut s = start.clone();
    let mut anfang = Anfang::new();
    let mut geaendert: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut erste: Option<(Teile, Verlauf)> = None;
    let mut stapel = Teile::new();
    let mut nr = 1;
    // Nach einer Annahme gehören Flächen noch zum vorigen Lauf.
    if crate::arbeit::flaechen_veraltet(&s) {
        fort.durchlauf.store(nr, Ordering::Relaxed);
        match rechnen(&mut s) {
            Ok(x) => (m, l) = x,
            Err(x) if stop.load(Ordering::Relaxed) => return Err(x),
            // Es gilt die übergebene Rechnung, die Flächen bleiben offen.
            Err(_) => {}
        }
    }
    let (ausgang, mut teile) = loop {
        fort.durchlauf.store(nr, Ordering::Relaxed);
        let stand = s.system.bestaetigt.clone();
        let mut teile = suchen(
            &Auftrag {
                stand: &s,
                run: &stand,
                netz: &m,
                lauf: &l,
            },
            start,
            faecher,
            fort,
            stop,
        )?;
        merken(&mut anfang, &teile);
        let schritt = verlauf.schritt(
            brauchbar(&teile).flat_map(|v| v.angaben.iter().map(move |a| (v.bauteil.as_str(), a))),
        );
        match schritt {
            Schritt::Ruhe => break (Ausgang::Ruhe, teile),
            Schritt::Schwingt(w) => {
                for x in &w {
                    if let Some(e) = teile.get_mut(&x.bauteil).and_then(|v| v.first_mut()) {
                        e.sperren(x.text());
                    }
                }
                break (Ausgang::Schwingt(w), teile);
            }
            Schritt::Weiter(ids) if nr >= MAX_DURCHLAEUFE || verlauf.laenge() > MAX_DURCHLAEUFE => {
                for id in &ids {
                    if let Some(e) = teile.get_mut(id).and_then(|v| v.first_mut()) {
                        e.sperren("Das Maß ändert sich noch.".into());
                    }
                }
                break (Ausgang::Obergrenze(ids), teile);
            }
            Schritt::Weiter(_) => {}
        }
        for v in brauchbar(&teile) {
            for a in v.angaben.iter().filter(|a| a.im_modell && a.geaendert()) {
                let m = geaendert.entry(v.bauteil.clone()).or_default();
                m.retain(|x| !x.starts_with(&format!("{} ", a.name)));
                m.insert(format!("{} {}", a.name, a.neu_text()));
            }
        }
        let neu = uebernehmen(&mut s, &teile).and_then(|()| {
            // Eigengewicht und Lastansatz folgen den neuen Maßen.
            if start.system.lastansatz.is_some() {
                s.system = crate::lastansatz::nachfuehren(&start.system, &s.system, p)?;
            }
            s.system.bestaetigt = s.system.stand(p);
            rechnen(&mut s)
        });
        if stop.load(Ordering::Relaxed) {
            return Err(ABBRUCH.into());
        }
        for (id, v) in teile.iter().filter(|(_, v)| frei(v)) {
            let mut v = v.clone();
            v.iter_mut().for_each(|e| e.aus = Some(nr));
            auflegen(stapel.entry(id.clone()).or_default(), v);
        }
        erste.get_or_insert_with(|| (teile, verlauf.clone()));
        match neu {
            Ok((a, b)) => (m, l) = (a, b),
            Err(x) => {
                // Nur der erste Durchlauf beruht auf bestätigten Schnittgrößen.
                let (t, v) = erste.take().ok_or("Durchlauf fehlt.")?;
                verlauf = v;
                geaendert.clear();
                stapel.clear();
                break (Ausgang::Rechenfehler(x), t);
            }
        }
        nr += 1;
    };
    // Nach einem Rechenfehler passen Netz und Vorschläge nicht zusammen.
    let hinweise = if matches!(ausgang, Ausgang::Rechenfehler(_)) {
        vec![]
    } else {
        let a = Auftrag {
            stand: &s,
            run: &s.system.bestaetigt,
            netz: &m,
            lauf: &l,
        };
        fundamentbilanz(&a, &mut teile)
    };
    for (id, v) in teile.iter_mut().filter(|(_, v)| frei(v)) {
        if let Some(mut alt) = stapel.remove(id) {
            auflegen(&mut alt, std::mem::take(v));
            *v = alt;
        }
    }
    zurueckfuehren(start, &mut teile, &anfang, &geaendert);
    Ok(Bericht {
        basis,
        pruefplan: crate::system::hash(&start.pruefplan),
        run,
        durchlaeufe: nr,
        ausgang,
        teile,
        hinweise,
        verlauf,
    })
}

/// Lauf im Hintergrund. Beim Verwerfen bricht er ab.
pub(crate) struct Laufend {
    pub basis: String,
    pub fort: Arc<Fortschritt>,
    rx: Receiver<R<Bericht>>,
    stop: Arc<AtomicBool>,
}
impl Laufend {
    pub fn starten(
        p: &Plan,
        s: &Stand,
        rechnung: (Arc<Netz>, Arc<Lauf>),
        faecher: Faecher,
        fertig: impl FnOnce() + Send + 'static,
    ) -> Self {
        let basis = crate::nachweisplan::basis(s, &s.system.bestaetigt);
        let (p, s) = (p.clone(), s.clone());
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let fort = Arc::new(Fortschritt::default());
        let (flag, f) = (stop.clone(), fort.clone());
        std::thread::spawn(move || {
            let mut hinweise = vec![];
            let mut rechnen =
                |s: &mut Stand| crate::arbeit::bemessungslauf(&p, s, &flag, &mut hinweise);
            let r = schleife(&p, &s, faecher, rechnung, &mut rechnen, &f, &flag);
            let _ = tx.send(r.map(|mut b| {
                b.hinweise.extend(hinweise);
                b
            }));
            fertig();
        });
        Self {
            basis,
            fort,
            rx,
            stop,
        }
    }
    /// `None`, solange noch gerechnet wird.
    pub fn abholen(&self) -> Option<R<Bericht>> {
        use std::sync::mpsc::TryRecvError;
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("Der Bemessungslauf wurde unerwartet beendet.".into()))
            }
        }
    }
}
impl Drop for Laufend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Langsam genug, dass der Lauf beim Verwerfen noch rechnet.
    fn langsam(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
        std::thread::sleep(std::time::Duration::from_millis(20));
        Ok(None)
    }
    #[test]
    fn verwerfen_beendet_den_lauf_im_hintergrund() {
        let (p, s) = crate::bemessung::probe::drei_traeger();
        let m = Arc::new(Netz::default());
        let l = Arc::new(Lauf {
            faelle: vec![],
            anzahl: 0,
        });
        let (tx, rx) = channel();
        let lauf = Laufend::starten(&p, &s, (m, l), &[(Fach::Stahl, langsam)], move || {
            let _ = tx.send(());
        });
        let stop = lauf.stop.clone();
        assert!(!stop.load(Ordering::Relaxed));
        drop(lauf);
        assert!(stop.load(Ordering::Relaxed));
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .expect("Der Hintergrundlauf endet nicht");
    }
}
