//! Prüfung gegen das aktuelle Modell und Übersicht der erreichbaren Ebenen.
//! Nichts davon ändert das Projekt. Die Befunde sind Hinweise zur Geometrie,
//! kein Nachweis.
use super::flaechen::{ausserhalb, gleich};
use super::*;
use crate::kern::{Doc, Item, Kind};
use crate::platte::decke::geometrie::treffer;
use crate::teilgeschoss::schnittflaeche;
use crate::treppe::oeffnung::KOPFHOEHE;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Thema {
    /// Mit der neuen Geschosshöhe geht das Bauteil so nicht mehr.
    Hoehe,
    Steigung,
    Oeffnung,
    Kopfhoehe,
    Grenzwert,
    Wand,
    Treppe,
    Bauteil,
    Rand,
    Boden,
    Halt,
    Grube,
    Kopf,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub bauteil: Bauteil,
    pub thema: Thema,
    pub text: String,
    /// „Nachführen“ behebt den Befund.
    pub nachfuehrbar: bool,
}

/// Unterkante der niedrigsten Decke über der Rampe, absolut.
pub(super) fn decke_darueber(book: &Book, h: &Hoehen, r: &Rampenangabe) -> R<f64> {
    let k = r.verlauf(h)?.konturen();
    let ueber = book.decken.auf_ebene(r.von + 1).filter(|d| k.iter().any(|k| treffer(d, k) > EPS_FLAECHE));
    Ok(ueber.map(|d| d.unterkante).fold(h.decke_unten(r.von), f64::min))
}

fn plan<'a>(doc: &'a Doc, book: &'a Book, ebene: usize) -> &'a Doc {
    book.house.as_ref().map_or(doc, |h| h.doc(doc, ebene))
}
/// Wand als Viereck.
fn wandkontur(w: &Item) -> Vec<Pt> {
    let l = w.a.dist(w.b).max(EPS);
    let n = Pt::new(-(w.b.y - w.a.y) / l, (w.b.x - w.a.x) / l) * (w.thick / 2.);
    vec![w.a + n, w.b + n, w.b - n, w.a - n]
}
fn trifft_wand(doc: &Doc, k: &[Vec<Pt>]) -> bool {
    doc.items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .map(wandkontur)
        .any(|w| k.iter().any(|k| schnittflaeche(k, &w) > EPS_FLAECHE))
}
fn trifft(a: &[Vec<Pt>], b: &[Vec<Pt>]) -> bool {
    a.iter().any(|a| b.iter().any(|b| schnittflaeche(a, b) > EPS_FLAECHE))
}
/// Öffnungen im Boden von `ebene`, ohne den Bereich `eigen`.
fn bodenloecher(book: &Book, ebene: usize, eigen: Option<u32>) -> Vec<Vec<Pt>> {
    let bereiche = book.teilebenen.bereiche.values();
    let mut out: Vec<Vec<Pt>> =
        bereiche.filter(|b| Some(b.id) != eigen && b.offen_auf(ebene)).map(|b| b.kontur.clone()).collect();
    out.extend(treppenloecher(book, ebene));
    out
}
fn treppenloecher(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    let loecher = book.house.as_ref().map_or(vec![], |h| h.loecher(ebene));
    loecher.into_iter().map(|(lo, hi)| vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]).collect()
}
/// Stufen aller Treppen, die auf `ebene` beginnen.
fn stufen(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    let treppen = book.house.iter().flat_map(|h| h.laeufe(ebene));
    treppen.flat_map(|s| s.stufen()).map(|x| x.ecken).collect()
}
fn umriss(book: &Book, ebene: usize) -> Option<&Vec<Pt>> {
    let u = &book.house.as_ref()?.levels.get(ebene)?.plate.outline;
    (u.len() >= 3).then_some(u)
}
fn ueber_rand(book: &Book, ebene: usize, k: &[Vec<Pt>]) -> bool {
    umriss(book, ebene).is_some_and(|u| k.iter().any(|k| ausserhalb(k, u) > EPS_FLAECHE))
}

/// Sammelt die Befunde. Plan und Buch stehen in jedem Schritt als eigene
/// Verweise, damit neue Einträge daneben möglich sind.
struct Sammler<'a> {
    doc: &'a Doc,
    book: &'a Book,
    h: Hoehen,
    out: Vec<Befund>,
}
impl<'a> Sammler<'a> {
    fn neu(&mut self, bauteil: Bauteil, thema: Thema, nachfuehrbar: bool, text: String) {
        self.out.push(Befund { bauteil, thema, text, nachfuehrbar });
    }

    /// Vergleicht die geführte Öffnung mit der nötigen und sucht Decken ohne
    /// passenden Ausschnitt. Liefert, ob alles stimmt.
    fn oeffnung(&mut self, b: Bauteil) -> R<bool> {
        let book: &'a Book = self.book;
        let e = &book.erschliessung;
        let Some(soll) = e.soll(b, book, &self.h)? else { return Ok(true) };
        let Some(ist) = e.bereich(b).and_then(|id| book.teilebenen.bereiche.get(&id)) else {
            self.neu(b, Thema::Oeffnung, true, "Die Deckenöffnung fehlt".into());
            return Ok(false);
        };
        if (ist.ebene, ist.bis) != (soll.ebene, soll.bis) || !gleich(&ist.kontur, &soll.kontur) {
            let text = format!(
                "Die Deckenöffnung passt nicht mehr: {} m² vorhanden, {} m² nötig",
                zahl(ist.flaeche(), 2),
                zahl(soll.flaeche(), 2)
            );
            self.neu(b, Thema::Oeffnung, true, text);
            return Ok(false);
        }
        let titel = ist.oeffnung();
        let ohne: Vec<String> = (soll.ebene + 1..=soll.bis)
            .flat_map(|i| book.decken.auf_ebene(i))
            .filter(|d| treffer(d, &soll.kontur) > EPS_FLAECHE)
            .filter(|d| !d.oeffnungen.iter().any(|o| o.name == titel && o.schichten.is_none() && gleich(&o.kontur, &soll.kontur)))
            .map(|d| format!("D-{:02}", d.id))
            .collect();
        if !ohne.is_empty() {
            self.neu(b, Thema::Oeffnung, true, format!("Die Öffnung fehlt in {}", ohne.join(", ")));
            return Ok(false);
        }
        Ok(true)
    }

    fn rampe(&mut self, r: &Rampe) -> R<()> {
        let (doc, book): (&'a Doc, &'a Book) = (self.doc, self.book);
        let (b, a, h) = (r.bauteil(), &r.angabe, self.h.clone());
        let name = |i: usize| geschoss(book, i);
        a.pruefe_hoehe(&h)?;
        let v = a.verlauf(&h)?;
        if (v.steigung - r.steigung).abs() > 1e-6 {
            let text = format!(
                "Die Steigung beträgt jetzt {} % statt {} %",
                zahl(v.steigung * 100., 2),
                zahl(r.steigung * 100., 2)
            );
            self.neu(b, Thema::Steigung, true, text);
        }
        if let Some(g) = a.grenze.as_ref().filter(|g| v.steigung * 100. > g.steigung + 1e-6) {
            let text = format!(
                "Steigung {} %, höchstens {} % ({} · {})",
                zahl(v.steigung * 100., 2),
                zahl(g.steigung, 2),
                g.quelle,
                g.stand
            );
            self.neu(b, Thema::Grenzwert, false, text);
        }
        let passt = self.oeffnung(b)?;
        let k = kopfhoehe(book, &h, a, &v);
        if let Some(k) = k.filter(|k| *k < KOPFHOEHE - 5e-4) {
            let text = format!("Kopfhöhe {} m unter {} m", zahl(k, 2), zahl(KOPFHOEHE, 2));
            self.neu(b, Thema::Kopfhoehe, !passt, text);
        }
        let k = v.konturen();
        if trifft_wand(plan(doc, book, a.von), &k) {
            self.neu(b, Thema::Wand, false, format!("Läuft in {} durch eine Wand", name(a.von)));
        }
        if trifft(&k, &stufen(book, a.von)) {
            self.neu(b, Thema::Treppe, false, format!("Überschneidet die Treppe in {}", name(a.von)));
        }
        if trifft(&k, &bodenloecher(book, a.von, r.bereich)) {
            self.neu(b, Thema::Boden, false, format!("Liegt in {} über einer Deckenöffnung", name(a.von)));
        }
        if ueber_rand(book, a.von, &k) {
            self.neu(b, Thema::Rand, false, format!("Ragt in {} über den Plattenrand", name(a.von)));
        }
        if let Some(o) = r.bereich.and_then(|id| book.teilebenen.bereiche.get(&id)) {
            let (oben, k) = (o.bis, vec![o.kontur.clone()]);
            if trifft_wand(plan(doc, book, oben), &k) {
                self.neu(b, Thema::Wand, false, format!("Die Öffnung schneidet in {} eine Wand", name(oben)));
            }
            if trifft(&k, &stufen(book, oben)) || trifft(&k, &treppenloecher(book, oben)) {
                self.neu(b, Thema::Treppe, false, format!("Die Öffnung überschneidet in {} eine Treppe", name(oben)));
            }
            if ueber_rand(book, oben, &k) {
                self.neu(b, Thema::Rand, false, format!("Die Öffnung ragt in {} über den Plattenrand", name(oben)));
            }
        }
        for s in book.erschliessung.schaechte.values() {
            let auf = |i: usize| (s.angabe.von..=s.angabe.bis).contains(&i);
            if auf(a.von) && trifft(&k, &[s.angabe.aussen()?]) {
                self.neu(b, Thema::Bauteil, false, format!("Überschneidet {} in {}", s.titel(), name(a.von)));
            }
        }
        let andere = book.erschliessung.rampen.values().filter(|x| x.id > r.id && x.angabe.von == a.von);
        for x in andere {
            if trifft(&k, &x.angabe.verlauf(&h)?.konturen()) {
                self.neu(b, Thema::Bauteil, false, format!("Überschneidet {} in {}", x.titel(), name(a.von)));
            }
        }
        Ok(())
    }

    fn schacht(&mut self, s: &Schacht) -> R<()> {
        let (doc, book): (&'a Doc, &'a Book) = (self.doc, self.book);
        let (b, a, h) = (s.bauteil(), &s.angabe, self.h.clone());
        a.pruefe_hoehe(book, &h)?;
        let name = |i: usize| geschoss(book, i);
        self.oeffnung(b)?;
        let k = [a.aussen()?];
        let ebenen = |treffer: &dyn Fn(usize) -> bool| {
            let v: Vec<String> = (a.von..=a.bis).filter(|i| treffer(*i)).map(name).collect();
            (!v.is_empty()).then(|| v.join(", "))
        };
        if let Some(wo) = ebenen(&|i| trifft_wand(plan(doc, book, i), &k)) {
            self.neu(b, Thema::Wand, false, format!("Überschneidet eine Wand in {wo}"));
        }
        let treppe = |i: usize| {
            trifft(&k, &stufen(book, i)) || trifft(&k, &treppenloecher(book, i))
        };
        if let Some(wo) = ebenen(&treppe) {
            self.neu(b, Thema::Treppe, false, format!("Überschneidet eine Treppe in {wo}"));
        }
        if let Some(wo) = ebenen(&|i| ueber_rand(book, i, &k)) {
            self.neu(b, Thema::Rand, false, format!("Ragt über den Plattenrand in {wo}"));
        }
        let andere = book.erschliessung.schaechte.values().filter(|x| x.id > s.id);
        for x in andere.filter(|x| x.angabe.von <= a.bis && a.von <= x.angabe.bis) {
            if trifft(&k, &[x.angabe.aussen()?]) {
                self.neu(b, Thema::Bauteil, false, format!("Überschneidet {}", x.titel()));
            }
        }
        let Some(x) = &a.aufzug else { return Ok(()) };
        if x.grube > EPS && a.von > 0 {
            let text = format!("Die Schachtgrube ragt {} m nach {}", zahl(x.grube, 2), name(a.von - 1));
            self.neu(b, Thema::Grube, false, text);
        }
        if let Some(g) = a.grube(book, &h) {
            for t in g.offen() {
                self.neu(b, Thema::Grube, false, t.into());
            }
            // Eine mehrschichtige Decke hat eigene Öffnungen.
            let zu: Vec<String> = book
                .decken
                .auf_ebene(a.von)
                .filter(|d| treffer(d, &g.kontur) > EPS_FLAECHE)
                .filter(|d| !d.oeffnungen.iter().any(|o| o.schichten.is_none() && ausserhalb(&g.kontur, &o.kontur) <= EPS_FLAECHE))
                .map(|d| format!("D-{:02}", d.id))
                .collect();
            if !zu.is_empty() {
                self.neu(b, Thema::Grube, false, format!("{} ist über der Schachtgrube geschlossen", zu.join(", ")));
            }
        }
        let licht = h.decke_unten(a.bis) - h.z(a.bis);
        if x.kopf > licht + 5e-4 {
            let text = format!(
                "Der Schachtkopf braucht {} m über {}, bis zur Decke sind es {} m",
                zahl(x.kopf, 2),
                name(a.bis),
                zahl(licht, 2)
            );
            self.neu(b, Thema::Kopf, false, text);
        }
        for &i in &x.halte {
            if let Some(grund) = self.vorplatz(s, i)? {
                self.neu(b, Thema::Halt, false, format!("{}: {grund} vor der Aufzugtür", name(i)));
            }
        }
        Ok(())
    }

    /// Was die freie Fläche vor der Tür in Geschoss `i` stört.
    fn vorplatz(&self, s: &Schacht, i: usize) -> R<Option<&'static str>> {
        let doc = plan(self.doc, self.book, i);
        let Some(v) = s.angabe.vorplatz_hinter(s.angabe.schachtwand(doc)) else { return Ok(None) };
        let v = [v.to_vec()];
        if trifft_wand(doc, &v) {
            return Ok(Some("Eine Wand steht"));
        }
        if ueber_rand(self.book, i, &v) || trifft(&v, &bodenloecher(self.book, i, Some(s.bereich))) {
            return Ok(Some("Der Boden fehlt"));
        }
        if trifft(&v, &stufen(self.book, i)) {
            return Ok(Some("Eine Treppe liegt"));
        }
        for r in self.book.erschliessung.rampen.values().filter(|r| r.angabe.von == i) {
            if trifft(&v, &r.angabe.verlauf(&self.h)?.konturen()) {
                return Ok(Some("Eine Rampe liegt"));
            }
        }
        for x in self.book.erschliessung.schaechte.values().filter(|x| x.id != s.id) {
            if (x.angabe.von..=x.angabe.bis).contains(&i) && trifft(&v, &[x.angabe.aussen()?]) {
                return Ok(Some("Ein Schacht steht"));
            }
        }
        Ok(None)
    }
}

/// Kleinste Kopfhöhe der Rampe unter Geschossplatte und mehrschichtigen
/// Decken mit ihren vorhandenen Öffnungen. `None`, wenn alles offen ist.
pub(super) fn kopfhoehe(book: &Book, h: &Hoehen, a: &Rampenangabe, v: &Verlauf) -> Option<f64> {
    let (z, oben) = (h.z(a.von), a.von + 1);
    let platte = if oben < h.anzahl() {
        let k = umriss(book, oben).map(|u| u.as_slice());
        v.kopfhoehe(k, &bodenloecher(book, oben, None), h.decke_unten(a.von) - z)
    } else {
        v.kopfhoehe(None, &[], h.decke_unten(a.von) - z)
    };
    let decken = book.decken.auf_ebene(oben).filter_map(|d| {
        let l: Vec<Vec<Pt>> = d.oeffnungen.iter().map(|o| o.kontur.clone()).collect();
        v.kopfhoehe(Some(&d.kontur), &l, d.unterkante - z)
    });
    platte.into_iter().chain(decken).min_by(f64::total_cmp)
}

/// Alle offenen Punkte der Rampen und Schächte am aktuellen Modell.
pub(crate) fn befunde(doc: &Doc, book: &Book) -> Vec<Befund> {
    let e = &book.erschliessung;
    if e.is_empty() {
        return Vec::new();
    }
    let mut s = Sammler { doc, book, h: Hoehen::aus(book), out: Vec::new() };
    for r in e.rampen.values() {
        if let Err(t) = s.rampe(r) {
            s.neu(r.bauteil(), Thema::Hoehe, false, t.trim_end_matches('.').into());
        }
    }
    for x in e.schaechte.values() {
        if let Err(t) = s.schacht(x) {
            s.neu(x.bauteil(), Thema::Hoehe, false, t.trim_end_matches('.').into());
        }
    }
    s.out
}

/// Erreichbarkeit eines Geschosses vom Eingangsgeschoss aus.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ebenenstand {
    pub ebene: usize,
    /// Verbindungen ins Geschoss darüber.
    pub hinauf: Vec<String>,
    /// Aufzüge mit Halt auf dieser Ebene.
    pub halte: Vec<String>,
    pub erreichbar: bool,
    /// Ohne Treppe erreichbar, nur über Rampen und Aufzüge.
    pub stufenlos: bool,
}

/// Übersicht vom untersten bis zum obersten Geschoss. Ausgangspunkt ist das
/// Erdgeschoss. Ob Türen und Räume den Weg freigeben, prüft die Barrierefreiheit.
pub(crate) fn uebersicht(book: &Book) -> Vec<Ebenenstand> {
    let Some(h) = &book.house else { return Vec::new() };
    let n = h.levels.len();
    let e = &book.erschliessung;
    // Verbindung, Name, stufenlos
    let mut kanten: Vec<(usize, usize, String, bool)> = Vec::new();
    for s in h.stairs.iter().filter(|s| s.lower + 1 < n && s.art.ziel.is_none()) {
        kanten.push((s.lower, s.lower + 1, s.kennung().wort(), false));
    }
    for r in e.rampen.values().filter(|r| r.angabe.hoehe.is_none()) {
        kanten.push((r.angabe.von, r.angabe.nach(), format!("Rampe {}", r.titel()), true));
    }
    let aufzuege: Vec<(&Schacht, &Aufzug)> =
        e.schaechte.values().filter_map(|s| Some((s, s.angabe.aufzug.as_ref()?))).collect();
    let mut nachbarn: Vec<(usize, usize, bool)> = kanten.iter().map(|k| (k.0, k.1, k.3)).collect();
    for (_, a) in &aufzuege {
        nachbarn.extend(a.halte.windows(2).map(|w| (w[0], w[1], true)));
    }
    let erreicht = |nur_stufenlos: bool| {
        let mut da = BTreeSet::from([h.datum.ground.min(n.saturating_sub(1))]);
        loop {
            let vorher = da.len();
            for (a, b, _) in nachbarn.iter().filter(|k| k.2 || !nur_stufenlos) {
                if da.contains(a) || da.contains(b) {
                    da.extend([*a, *b]);
                }
            }
            if da.len() == vorher {
                return da;
            }
        }
    };
    let (alle, stufenlos) = (erreicht(false), erreicht(true));
    (0..n)
        .map(|ebene| Ebenenstand {
            ebene,
            hinauf: kanten.iter().filter(|k| k.0 == ebene).map(|k| k.2.clone()).collect(),
            halte: aufzuege
                .iter()
                .filter(|(_, a)| a.halte.contains(&ebene))
                .map(|(s, _)| format!("Aufzug {}", s.titel()))
                .collect(),
            erreichbar: alle.contains(&ebene),
            stufenlos: stufenlos.contains(&ebene),
        })
        .collect()
}

/// Kurzer Satz zur Übersicht.
pub(crate) fn luecken(book: &Book, stand: &[Ebenenstand]) -> String {
    let namen = |passt: &dyn Fn(&Ebenenstand) -> bool| {
        let v: Vec<String> = stand.iter().filter(|s| passt(s)).map(|s| geschoss(book, s.ebene)).collect();
        v.join(", ")
    };
    let (ohne, stufen) = (namen(&|s| !s.erreichbar), namen(&|s| s.erreichbar && !s.stufenlos));
    match (ohne.as_str(), stufen.as_str()) {
        ("", "") => "Alle Ebenen sind stufenlos erreichbar.".into(),
        ("", s) => format!("Alle Ebenen sind erreichbar, nur über Treppen: {s}."),
        (o, _) => format!("Ohne Verbindung: {o}."),
    }
}
pub(crate) fn geschoss(book: &Book, ebene: usize) -> String {
    crate::wegsuche::ebenenname(book, ebene)
}
