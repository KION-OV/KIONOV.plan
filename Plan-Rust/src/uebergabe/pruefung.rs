//! Was der Ausgabe eines Pakets entgegensteht. Jeder Punkt sagt, was fehlt und
//! wo es sich erledigen lässt.
//!
//! Ein Stand gilt als einheitlich, wenn Blätter, Bauteile und Mengen der letzten
//! Ausgabe des Planbuchs entsprechen, der Kostenstand zum heutigen Modell passt
//! und die Freigaben der Fächer dafür gelten. Verglichen wird der Inhalt. Ein
//! anderes Geschoss in der Zeichnung oder eine andere Ansicht zählt nicht.
use super::entfall::{angaben, Angabe, Fach};
use super::*;
use crate::kern::Doc;
use crate::leistungsverzeichnis::angaben::{grundschluessel, Stand};
use crate::planbuch::uebergabe::{Ausgabestand, Blattstand};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    /// Teile des Pakets stammen aus verschiedenen Ständen.
    Revision,
    /// Ein Blatt oder ein Kostenstand fehlt.
    Datei,
    Freigabe,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Revision => "Anderer Stand",
            Self::Datei => "Fehlt",
            Self::Freigabe => "Fachfreigabe",
        }
    }
}
/// Bereich, in dem sich ein Punkt erledigen lässt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ort {
    /// In der Zusammenstellung selbst.
    Hier,
    Planbuch,
    Kosten,
    Tragwerk,
    Durchbrueche,
    Grundstueck,
    /// Detail dieser Öffnung.
    Detail(u32),
}
impl Ort {
    pub fn weg(self) -> &'static str {
        match self {
            Self::Hier => "Die Zusammenstellung hier ändern.",
            Self::Planbuch => "Im Planbuch prüfen und ausgeben. Sind alle Blätter unverändert, dort den Index eines Blatts weitersetzen.",
            Self::Kosten => "In der Kostenfortschreibung unter „Stände“ einen neuen Stand festhalten und hier wählen.",
            Self::Tragwerk => "Im Tragwerk unter „Freigaben und Import“ erledigen.",
            Self::Durchbrueche => "Unter „Kollisionen & Wartungsräume“ auf der Seite „Durchbrüche“ erledigen.",
            Self::Grundstueck => "Im Grundstück bei den Auflagen prüfen und freigeben.",
            Self::Detail(_) => "Am Anschlussdetail der Öffnung erneut freigeben.",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Punkt {
    pub art: Art,
    pub text: String,
    pub ort: Ort,
    /// Dieses Fach darf mit Begründung entfallen, das Projekt enthält dazu nichts.
    pub entfaellt: Option<Fach>,
}

/// Gültige Freigabe, wie sie im Paket steht.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fachfreigabe {
    pub bereich: String,
    pub gegenstand: String,
    pub person: String,
    pub datum: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ergebnis {
    pub punkte: Vec<Punkt>,
    pub hinweise: Vec<String>,
    /// Letzte Ausgabe, eingeschränkt auf die Blätter des Pakets.
    pub ausgabe: Option<Ausgabestand>,
    pub freigaben: Vec<Fachfreigabe>,
    pub entfallen: Vec<Angabe>,
}
impl Ergebnis {
    fn punkt(&mut self, art: Art, ort: Ort, text: impl Into<String>) {
        self.punkte.push(Punkt { art, ort, text: text.into(), entfaellt: None });
    }
    /// Im Projekt gibt es zu diesem Fach nichts. Entweder hat eine Person das
    /// begründet, oder das Fach fehlt.
    fn fehlt(&mut self, z: &Zusammenstellung, fach: Fach, ort: Ort, text: &str) {
        if !z.entfallen.contains_key(&fach) {
            self.punkte.push(Punkt { art: Art::Freigabe, ort, text: text.into(), entfaellt: Some(fach) });
        }
    }
    /// Alle Punkte als Text, je Ort mit dem Weg dorthin.
    pub fn meldung(&self) -> String {
        let mut out = String::new();
        let mut orte: Vec<Ort> = Vec::new();
        for p in &self.punkte {
            if !orte.contains(&p.ort) {
                orte.push(p.ort);
            }
        }
        for o in orte {
            let hier: Vec<&str> = self.punkte.iter().filter(|p| p.ort == o).map(|p| p.text.as_str()).collect();
            out.push_str(&format!("{}. {}\n", hier.join(". "), o.weg()));
        }
        for f in self.punkte.iter().filter_map(|p| p.entfaellt) {
            out.push_str(&format!("Kommt das Fach {} im Projekt nicht vor, kann eine Person das bei der Prüfung begründen.\n", f.titel()));
        }
        out.trim_end().to_owned()
    }
}

/// Die ersten Einträge und die Zahl der übrigen.
fn kurz(alle: &[String], zeigen: usize) -> String {
    let mut t = alle.iter().take(zeigen).cloned().collect::<Vec<_>>().join(", ");
    if alle.len() > zeigen {
        t.push_str(&format!(" und {} weitere", alle.len() - zeigen));
    }
    t
}

pub(crate) fn pruefen(doc: &Doc, book: &Book, zweck: Zweck) -> R<Ergebnis> {
    let z = book.uebergaben.pakete.get(&zweck);
    let z = z.ok_or_else(|| format!("Das Paket „{}“ ist noch nicht zusammengestellt.", zweck.titel()))?;
    let mut e = Ergebnis { entfallen: angaben(z), ..Ergebnis::default() };
    for f in z.entfallen.keys() {
        if let Some(da) = f.vorhanden(book) {
            let t = format!("{} · Als entfallen eingetragen, im Projekt liegt aber {da}. Das Fach wieder verlangen", f.titel());
            e.punkt(Art::Freigabe, Ort::Hier, t);
        }
    }
    let stand = plaene(doc, book, z, &mut e);
    kosten(doc, book, &z.kostenstand, &mut e);
    blattfreigaben(zweck, z, &stand, &mut e);
    match zweck {
        Zweck::Genehmigung => hauslage(doc, book, z, &mut e),
        Zweck::Ausfuehrung | Zweck::Bestand => {
            tragwerk(doc, book, z, &mut e);
            durchbrueche(doc, book, &mut e);
            for (id, t) in crate::anschlussdetail::veraltete(doc, book) {
                e.punkt(Art::Freigabe, Ort::Detail(id), t);
            }
        }
    }
    Ok(e)
}

/// Mengenlisten eines Modells als Text, mit den heutigen Projektangaben.
pub(super) fn mengenlisten(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Vec<(String, Vec<u8>)> {
    let alle = crate::hausgruppe::mengen::tabellen(doc, book, m, &Default::default());
    alle.iter().map(|t| (t.title.clone(), crate::mengen::csv(t, m).into_bytes())).collect()
}

fn plaene(doc: &Doc, book: &Book, z: &Zusammenstellung, e: &mut Ergebnis) -> Vec<Blattstand> {
    let s = &book.sheets;
    let mut ausgabe = match s.letzte_ausgabe() {
        Ok(a) => a,
        Err(t) => {
            e.punkt(Art::Datei, Ort::Planbuch, t.trim_end_matches('.'));
            return Vec::new();
        }
    };
    let da = s.blattwahl();
    for nr in &z.blaetter {
        if !da.iter().any(|b| b.nr == *nr) {
            e.punkt(Art::Datei, Ort::Hier, format!("{nr} · Das Blatt steht nicht mehr im Planbuch"));
        } else if !ausgabe.blaetter.iter().any(|b| b.nr == *nr) {
            e.punkt(Art::Datei, Ort::Planbuch, format!("{nr} · Das Blatt fehlt in Ausgabe {:02}", ausgabe.nummer));
        }
    }
    let stand = match s.planabgleich(doc, book) {
        Ok(a) => {
            for t in a.blaetter {
                e.punkt(Art::Revision, Ort::Planbuch, t);
            }
            if !a.bauteile.is_empty() {
                let t = format!("Seit Ausgabe {:02} geänderte Bauteile: {}", ausgabe.nummer, kurz(&a.bauteile, 4));
                e.punkt(Art::Revision, Ort::Planbuch, t);
            }
            a.stand
        }
        Err(t) => {
            e.punkt(Art::Revision, Ort::Planbuch, t.trim_end_matches('.'));
            Vec::new()
        }
    };
    // Mengen, die nicht auf den Blättern stehen, etwa Schichten oder Flächen.
    match s.ausgabemodell() {
        Ok((d, b)) => {
            let (alt, neu) = (mengenlisten(&d, &b, &book.meta), mengenlisten(doc, book, &book.meta));
            let mut anders: Vec<String> = neu.iter().filter(|t| !alt.contains(t)).map(|t| t.0.clone()).collect();
            anders.extend(alt.iter().filter(|t| !neu.iter().any(|n| n.0 == t.0)).map(|t| t.0.clone()));
            if !anders.is_empty() {
                let t = format!("Mengen weichen von Ausgabe {:02} ab: {}", ausgabe.nummer, anders.join(", "));
                e.punkt(Art::Revision, Ort::Planbuch, t);
            }
        }
        Err(t) => e.punkt(Art::Revision, Ort::Planbuch, t.trim_end_matches('.')),
    }
    ausgabe.blaetter.retain(|b| z.blaetter.contains(&b.nr));
    e.ausgabe = Some(ausgabe);
    stand
}

/// Leistung ohne ihren Preis. So bleibt ein Stand gültig, wenn sich nur ein
/// Einzelpreis geändert hat.
fn leistung(schluessel: &str) -> &str {
    let s = grundschluessel(schluessel.trim_end_matches('#'));
    s.strip_prefix("einzel|").or_else(|| s.strip_prefix("typ|")).unwrap_or(s)
}
/// Menge je Leistung und Bauteil. `None` heißt: Die Menge ist offen.
fn mengen(s: &Stand) -> BTreeMap<(String, String), (Option<f64>, String)> {
    let mut out = BTreeMap::new();
    for p in &s.positionen {
        for (teil, t) in &p.teile {
            let stamm = teil.split('~').next().unwrap_or(teil);
            let x = out.entry((leistung(&p.schluessel).to_owned(), stamm.to_owned())).or_insert((Some(0.), t.name.clone()));
            x.0 = x.0.zip(t.menge).map(|(a, b)| a + b);
        }
    }
    out
}
/// Bauteile, deren Leistung oder Menge sich zwischen zwei Ständen unterscheidet.
pub(super) fn abweichend(alt: &Stand, neu: &Stand) -> Vec<String> {
    let (alt, neu) = (mengen(alt), mengen(neu));
    let gleich = |a: &Option<f64>, b: &Option<f64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-5 * a.abs().max(1.),
        (None, None) => true,
        _ => false,
    };
    let anders = neu.iter().filter(|(k, v)| !alt.get(*k).is_some_and(|w| gleich(&v.0, &w.0)));
    let weg = alt.iter().filter(|(k, _)| !neu.contains_key(*k));
    let mut namen: Vec<String> = Vec::new();
    for (_, (_, name)) in anders.chain(weg) {
        if !namen.contains(name) {
            namen.push(name.clone());
        }
    }
    namen
}

fn kosten(doc: &Doc, book: &Book, name: &str, e: &mut Ergebnis) {
    let Some(s) = book.costs.leistungen.stand(name) else {
        return e.punkt(Art::Datei, Ort::Kosten, format!("Der Kostenstand „{name}“ fehlt"));
    };
    let Some(k) = &s.kosten else {
        return e.punkt(Art::Datei, Ort::Kosten, format!("Der Kostenstand „{name}“ enthält keine Beträge"));
    };
    let haus = |h: &Option<crate::kostenfortschreibung::angaben::Haus>| h.as_ref().map(|h| h.kennung.clone());
    if k.variante.is_some() || haus(&k.haus) != haus(&crate::kostenfortschreibung::Kostenkopf::haus(book)) {
        return e.punkt(Art::Revision, Ort::Kosten, format!("Der Kostenstand „{name}“ gehört zu einem anderen Haus oder einer Variante"));
    }
    let v = crate::leistungsverzeichnis::auftrag::aus_modell(doc, book);
    let heute = Stand::neu(name, &s.datum, &v, |ix| book.level_name(ix));
    let anders = abweichend(s, &heute);
    if !anders.is_empty() {
        let t = format!("Der Kostenstand „{name}“ hat andere Mengen oder Leistungen als das Modell: {}", kurz(&anders, 4));
        e.punkt(Art::Revision, Ort::Kosten, t);
    }
    let offen = paket::offene(s);
    if offen > 0 {
        let p = if offen == 1 { "1 Position hat".to_owned() } else { format!("{offen} Positionen haben") };
        e.hinweise.push(format!("{p} im Kostenstand keinen vollständigen Betrag. Im Paket stehen sie als offen."));
    }
}

fn blattfreigaben(zweck: Zweck, z: &Zusammenstellung, stand: &[Blattstand], e: &mut Ergebnis) {
    for b in stand.iter().filter(|b| z.blaetter.contains(&b.nr)) {
        if !b.ausfuehrung {
            if zweck == Zweck::Ausfuehrung {
                let t = format!("{} ist ein Entwurfsblatt. In dieses Paket gehören nur freigegebene Ausführungspläne", b.nr);
                e.punkt(Art::Freigabe, Ort::Hier, t);
            }
            continue;
        }
        if b.freigegeben {
            let blatt = e.ausgabe.iter().flat_map(|a| &a.blaetter).find(|x| x.nr == b.nr);
            let frei = blatt.and_then(|x| {
                let (person, datum) = x.freigabe.clone()?;
                Some(Fachfreigabe { bereich: "Ausführungsplan".into(), gegenstand: format!("{} · Index {}", x.nr, x.index), person, datum })
            });
            if let Some(f) = frei {
                e.freigaben.push(f);
                continue;
            }
        }
        if zweck == Zweck::Genehmigung {
            continue;
        }
        let mut t = format!("{} · Zur Ausführung nicht freigegeben", b.nr);
        if let Some(erster) = b.offen.first() {
            let n = b.offen.len();
            let punkte = if n == 1 { "1 offener Punkt".to_owned() } else { format!("{n} offene Punkte") };
            t.push_str(&format!(", {punkte}: {}", erster.trim_end_matches('.')));
        }
        e.punkt(Art::Freigabe, Ort::Planbuch, t);
    }
}

fn tragwerk(doc: &Doc, book: &Book, z: &Zusammenstellung, e: &mut Ergebnis) {
    use crate::tragwerksstand::{modellwert, Geltung};
    let t = &book.tragwerksstand;
    let Some(s) = t.stand.as_ref().filter(|s| !s.faecher.is_empty()) else {
        return e.fehlt(z, Fach::Tragwerk, Ort::Tragwerk, "Tragwerk · Im Projekt liegt kein nachgewiesener Tragwerksstand");
    };
    let modell = modellwert(doc, book, s);
    let modell = || modell.as_deref().map_err(Clone::clone);
    for f in &s.faecher {
        if let Some(g) = t.gueltige(&f.kennung, modell()) {
            e.freigaben.push(Fachfreigabe {
                bereich: "Tragwerk".into(),
                gegenstand: format!("{} · Fassung {} · {}", g.titel, g.fassung, g.umfang.split_whitespace().collect::<Vec<_>>().join(" ")),
                person: g.person.clone(),
                datum: g.datum.clone(),
            });
            continue;
        }
        let letzte = t.freigaben().iter().rev().find(|x| x.fach == f.kennung);
        let grund = match letzte.map(|x| t.geltung(x, modell())) {
            Some(Geltung::Veraltet(g)) => format!("Die Freigabe gilt nicht mehr. {g}"),
            Some(Geltung::Widerrufen) => "Die Freigabe ist zurückgezogen".into(),
            _ => match f.offen.first() {
                Some(o) => format!("Noch nicht freigegeben. {o}"),
                None => "Noch nicht freigegeben".into(),
            },
        };
        e.punkt(Art::Freigabe, Ort::Tragwerk, format!("Tragwerk · {} · {}", f.titel, grund.trim_end_matches('.')));
    }
    if !t.annahmen.is_empty() {
        e.hinweise.push("Im Tragwerk stehen übernommene Vorschläge des KI-Agenten ohne Beleg.".into());
    }
}

fn durchbrueche(doc: &Doc, book: &Book, e: &mut Ergebnis) {
    use crate::durchbruch::{kennung, stand, Entscheid, Stand as Lage};
    for (id, a) in &book.durchbruchsanfragen.liste {
        let Some(s) = stand(*id, doc, book) else { continue };
        match (&s, &a.entscheid) {
            (Lage::Hergestellt, Some(Entscheid::Zugestimmt { vermerk, .. })) => e.freigaben.push(Fachfreigabe {
                bereich: "Durchbruch".into(),
                gegenstand: format!("{} · {} · {}", kennung(*id), a.namen[1], a.namen[0]),
                person: vermerk.person.clone(),
                datum: vermerk.datum.clone(),
            }),
            _ => {
                let weiter = s.naechster().map_or_else(String::new, |t| format!(", als Nächstes: {t}"));
                e.punkt(Art::Freigabe, Ort::Durchbrueche, format!("{} · {}{weiter}", kennung(*id), s.titel()));
            }
        }
    }
}

/// Zur Genehmigung gehört die freigegebene Hauslage. Gibt es ein gezeichnetes
/// Gebäude, zählt nur dessen Lage, sonst genügt eine der Studien.
fn hauslage(doc: &Doc, book: &Book, z: &Zusammenstellung, e: &mut Ergebnis) {
    use crate::grundstueck::auflagen::{freigabe, haus, pruefung};
    if book.site.grundstueck.is_none() {
        return e.fehlt(z, Fach::Hauslage, Ort::Grundstueck, "Hauslage · Im Projekt fehlt das geprüfte Baugrundstück");
    }
    let mut lagen = haus::hauslagen(doc, book);
    if lagen.iter().any(|h| h.name == haus::BESTAND) {
        lagen.retain(|h| h.name == haus::BESTAND);
    }
    let mut offen: Option<String> = None;
    for h in &lagen {
        let grund = match pruefung::pruefen(book, h) {
            Err(t) => t,
            Ok(q) => {
                if let Some(f) = freigabe::gilt(book, h, &q) {
                    return e.freigaben.push(Fachfreigabe {
                        bereich: format!("Auflagen, {}", f.rolle),
                        gegenstand: format!("Hauslage {}", h.name),
                        person: f.person.clone(),
                        datum: f.datum.clone(),
                    });
                }
                if freigabe::veraltet(book, h, &q).is_some() {
                    "Die Freigabe gilt nach einer Änderung nicht mehr".into()
                } else {
                    let sperre = freigabe::sperren(book, &q).into_iter().next();
                    sperre.map_or_else(|| "Noch nicht freigegeben".into(), |t| format!("Noch nicht freigegeben. {t}"))
                }
            }
        };
        offen.get_or_insert(format!("Hauslage {} · {}", h.name, grund.trim_end_matches('.')));
    }
    let t = offen.unwrap_or_else(|| "Hauslage · Auf dem Grundstück steht noch kein Gebäude".into());
    e.punkt(Art::Freigabe, Ort::Grundstueck, t);
}
