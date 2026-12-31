//! Kopie eines Hauses, gleich oder gespiegelt.
//!
//! Kopiert wird das Gebäude: Zeichnung, Geschosse, Aufbauten, Räume und
//! Fachmodelle. Nachweise, Aufnahmen, Freigaben, Kosten und Verläufe gehören
//! zum Vorbild und bleiben dort. Was fehlt, nennt die Vorschau. Jedes Feld des
//! Projektbuchs ist hier ausdrücklich zugeordnet, ein neues Feld bricht den
//! Bau, bis es entschieden ist.
use super::*;
use crate::baukoerper::gruendung::Step;
use crate::kern::Kind;
use crate::treppe::form::Seiten;

/// Inhalt eines neuen Hauses und die Namen der Angaben, die fehlen.
pub(crate) struct Kopie {
    pub doc: Doc,
    pub book: Book,
    pub fehlend: Vec<&'static str>,
}

/// Teilt die Felder: `nehmen` immer, `gleich` nur in der ungespiegelten Kopie,
/// `lassen` nie. Projektweite Angaben stehen unter `projekt`.
macro_rules! felder {
    ($alt:ident, $spiegeln:ident;
     nehmen $($n:ident)*;
     gleich $($g:ident => $gt:literal,)*;
     lassen $($l:ident => $lt:literal,)*;
     projekt $($p:ident)*;) => {{
        let Book { $($n,)* $($g,)* $($l,)* $($p: _,)* } = $alt;
        let leer = Book::default();
        let mut fehlend: Vec<&'static str> = Vec::new();
        let mut neu = Book { $($n: $n.clone(),)* ..Book::default() };
        $(if !$spiegeln {
            neu.$g = $g.clone();
        } else if *$g != leer.$g {
            fehlend.push($gt);
        })*
        $(if *$l != leer.$l {
            fehlend.push($lt);
        })*
        (neu, fehlend)
    }};
}

fn auswaehlen(alt: &Book, spiegeln: bool) -> (Book, Vec<&'static str>) {
    felder! { alt, spiegeln;
        nehmen house identity types rooms volumes walls windows feet thresholds physics
            section section_lines decken tragwerk oeffnungen teilebenen analysis profiles
            glaswaende;
        gleich
            section_links => "Schnittbezüge",
            tech => "Technikstrecken",
            sketches => "Freie Profile",
            solids => "Profilkörper",
            cuts => "Verschneidungen",
            constraints => "Maßbindungen",
            network => "Leitungsnetz",
            texte => "Texte",
            ausbau => "Innenausbau",
            fassaden => "Fassaden",
            freiraeume => "Freiräume am Fenster",
            elektro => "Elektroverteilung",
            heizung => "Heizlast",
            lueftung => "Luftmengen",
            trinkwasser => "Trinkwasser",
            abwasser => "Schmutzwasser",
            strangschema => "Strangschema",
            regenwasser => "Dachentwässerung",
            solar => "Solaranlage",
            dacheinbauten => "Dacheinbauten",
            dachsicherheit => "Dachsicherheit",
            flachdach => "Flachdachgefälle",
            erschliessung => "Rampen, Schächte und Aufzüge",
            keller => "Kellerabdichtung",
            schornsteine => "Schornsteine und Feuerstätten",
            fussbodenheizung => "Fußbodenheizung",
            brandschutz => "Brandabschnitte",
            barrierefrei => "Bewegungsflächen",
            vorbauten => "Vordächer und Wintergärten",
            achsen => "Gebäudeachsen",
            raumtypen => "Raum- und Geschosstypen",
            hallenbau => "Hallen und Tiefgaragen",
            balkone => "Balkone, Loggien und Terrassen",
            einheiten => "Wohnungen und Nutzungseinheiten",
            waermebruecken => "Wärmebrücken",
            zonen => "Thermische Zonen",;
        lassen
            rechenstaende => "Rechenstände",
            rechenarchiv => "Rechenarchiv und Freigaben",
            bauphysik => "Projektbezogene Bauphysik und Ergebnisse",
            coordinates => "Vermessung",
            cameras => "Kameraprofile",
            scans => "Scanstandorte",
            stock => "Bestandsnachweise",
            images => "Bildfolgen",
            bridges => "Übergänge",
            survey => "Feldbuch",
            sources => "Bauteilquellen",
            results => "Berechnungsstände",
            inspections => "Maßkontrollen",
            media => "Aufnahmen",
            structure => "Projektstruktur",
            field => "Baustelle",
            costs => "Kosten",
            site => "Gelände",
            sheets => "Planblätter",
            uebergaben => "Übergabepakete",
            phases => "Bauphasen",
            renovation => "Umbaustände",
            abfangungen => "Abfangungen",
            stabmodell => "Angaben zum Stabmodell",
            references => "Referenzmodelle",
            detailauftraege => "Detailaufträge",
            anschlussdetails => "Anschlussdetails",
            bestand => "Bestand und Schäden",
            kandidaten => "Scankandidaten",
            blender => "Blender-Varianten",
            tragangaben => "Tragangaben",
            tragannahmen => "Tragwerksannahmen",
            tragwerksstand => "Tragwerksstand",
            aussenleitungen => "Leitungen im Außenbereich",
            kollisionen => "Kollisionsprüfung",
            durchbruchsanfragen => "Durchbruchsanfragen",
            durchbrueche => "Durchbrüche",
            skizzen => "Handskizzen",
            papierplaene => "Papierpläne",
            fachbauteile => "Angaben aus IFC-Dateien",
            history => "Detailverlauf",;
        projekt meta releases agent office regelwerk richtpreise standortlasten hausgruppe ausfuehrung;
    }
}

/// Gleiche Kopie, alle Kennungen im Haus bleiben. Eindeutig werden sie durch
/// die Kennung des neuen Hauses.
pub(crate) fn gleich(doc: &Doc, book: &Book) -> R<Kopie> {
    let (book, fehlend) = auswaehlen(book, false);
    fertig(doc.clone(), book, fehlend)
}

/// Kopie, gespiegelt an der senkrechten Mittelachse der Außenwände. Sie steht
/// damit auf derselben Grundfläche wie das Vorbild.
pub(crate) fn gespiegelt(doc: &Doc, book: &Book) -> R<Kopie> {
    let (lo, hi) = fuge::breite(doc, book).ok_or("Zum Spiegeln braucht das Haus geschlossene Außenwände.")?;
    hindernisse(doc, book)?;
    let (mut neu, mut fehlend) = auswaehlen(book, true);
    let s = Spiegel(lo + hi);
    let mut d = doc.clone();
    s.zeichnung(&mut d.items);
    if let Some(h) = &mut neu.house {
        for f in &mut h.levels {
            s.zeichnung(&mut f.plan.items);
            s.platte(&mut f.plate);
        }
        s.platte(&mut h.roof);
        h.stair_log.clear();
        for t in &mut h.stairs {
            t.start = s.punkt(t.start);
            t.end = s.punkt(t.end);
            t.art.knicke.iter_mut().for_each(|p| *p = s.punkt(*p));
            t.art.gelaender.seiten = match t.art.gelaender.seiten {
                Seiten::Links => Seiten::Rechts,
                Seiten::Rechts => Seiten::Links,
                beide => beide,
            };
        }
    }
    for a in neu.section.iter_mut().chain(neu.section_lines.values_mut()) {
        (a.a, a.b) = (s.punkt(a.a), s.punkt(a.b));
    }
    s.baukoerper(doc, book, &mut neu, &mut fehlend)?;
    s.fachteile(&mut neu);
    neu.rooms = book.rooms.umgezogen((doc, book), (&d, &neu), |p| s.punkt(p));
    fertig(d, neu, fehlend)
}

/// Prüft den neuen Inhalt wie beim Öffnen einer Datei.
fn fertig(doc: Doc, mut book: Book, fehlend: Vec<&'static str>) -> R<Kopie> {
    // KOD-06: Ohne Durchbrüche bleibt auch die mehrschichtige Decke geschlossen.
    let mut decken = std::mem::take(&mut book.decken);
    crate::durchbruch::decken_oeffnen(&book, &mut decken);
    book.decken = decken;
    book.sync(&doc);
    detail::validate_geometry_edit(&doc, &book).map_err(|e| format!("Das Haus lässt sich nicht kopieren. {e}"))?;
    Ok(Kopie { doc, book, fehlend })
}

fn alle_bauteile<'a>(doc: &'a Doc, book: &'a Book) -> impl Iterator<Item = &'a Item> {
    let andere = book.house.iter().flat_map(|h| h.levels.iter().flat_map(|l| &l.plan.items));
    andere.chain(&doc.items)
}

/// Teile, für die es kein Spiegelbild im Modell gibt. Lieber gar keine Kopie
/// als eine falsche.
fn hindernisse(doc: &Doc, book: &Book) -> R<()> {
    let v = &book.volumes;
    if !v.turns.is_empty() {
        return Err("Eine mehrläufige Treppe lässt sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder die Treppe vorher entfernen und danach neu setzen.".into());
    }
    if v.fit.as_ref().is_some_and(|f| !f.nur_daecher()) {
        return Err("Podest, Dachausbau und Dachschichten lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren.".into());
    }
    if !book.erschliessung.is_empty() {
        return Err("Rampen, Schächte und Aufzüge lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren.".into());
    }
    // HEI-03
    if !book.fussbodenheizung.is_empty() {
        return Err("Die Fußbodenheizung lässt sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder sie vorher entfernen und danach neu anlegen.".into());
    }
    if !book.schornsteine.is_empty() {
        return Err("Schornsteine und Feuerstätten lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder sie vorher entfernen und danach neu setzen.".into());
    }
    // Ihre Wände und Stützen stehen im Plan und im Tragwerk und blieben ohne
    // Dach und Hülle zurück.
    if !book.vorbauten.wintergaerten.is_empty() {
        return Err("Wintergärten lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder sie vorher entfernen und danach neu setzen.".into());
    }
    if book.vorbauten.vordaecher.iter().any(|v| !v.tragart.stuetzen().is_empty()) {
        return Err("Vordächer auf Stützen lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder sie vorher entfernen und danach neu setzen.".into());
    }
    let h = &book.hallenbau;
    if !h.hallen.is_empty() || h.garagen.values().any(|g| !g.teile.is_empty()) {
        return Err("Hallen und Tiefgaragen mit Stützen lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder sie vorher entfernen und danach neu setzen.".into());
    }
    if !book.dacheinbauten.is_empty() {
        return Err("Dachfenster und andere Dacheinbauten lassen sich nicht spiegeln. Das Haus ohne Spiegelung kopieren oder die Einbauten vorher entfernen und danach neu setzen.".into());
    }
    let schief = alle_bauteile(doc, book).filter(|i| i.kind == Kind::Wall).find(|w| {
        v.forms.0.get(&w.id).is_some_and(|p| p.end_depth.is_some() || p.end_height.is_some())
    });
    if let Some(w) = schief {
        return Err(format!(
            "Wand {} ist an einem Ende dicker oder höher und lässt sich nicht spiegeln. Die Wandform vorher entfernen.",
            w.id
        ));
    }
    Ok(())
}

/// Spiegelung an einer senkrechten Achse: x wird zu Summe − x.
struct Spiegel(f64);
impl Spiegel {
    fn punkt(&self, p: Pt) -> Pt {
        // Auf Nanometer, damit das doppelte Spiegelbild das Vorbild ergibt.
        Pt::new(((self.0 - p.x) * 1e9).round() / 1e9, p.y)
    }
    /// Der Umlaufsinn bleibt erhalten.
    fn ring(&self, r: &mut [Pt]) {
        r.iter_mut().for_each(|p| *p = self.punkt(*p));
        r.reverse();
    }
    /// Welche Kante nach dem Umdrehen eines Rings mit `n` Ecken an Stelle `k`
    /// steht. Die Zuordnung ist ihre eigene Umkehrung.
    fn kante(k: usize, n: usize) -> usize {
        (2 * n - 2 - k) % n
    }
    /// Wände und Fenster laufen danach in der Gegenrichtung. So bleibt außen
    /// auf derselben Seite der Achse. Die Tür behält ihr Band und schlägt zur
    /// anderen Seite der gedrehten Achse auf.
    fn zeichnung(&self, items: &mut [Item]) {
        for i in items {
            (i.a, i.b) = (self.punkt(i.a), self.punkt(i.b));
            match i.kind {
                Kind::Wall | Kind::Window => std::mem::swap(&mut i.a, &mut i.b),
                Kind::Door => i.back_swing = !i.back_swing,
                _ => {}
            }
        }
    }
    fn platte(&self, p: &mut crate::gebaeude::Plate) {
        self.ring(&mut p.outline);
        if let Some(h) = &mut p.holz {
            h.richtung = (180. - h.richtung).rem_euclid(180.);
        }
    }
    fn baukoerper(&self, doc: &Doc, alt: &Book, b: &mut Book, fehlend: &mut Vec<&'static str>) -> R<()> {
        let laenge = |id: u32| alle_bauteile(doc, alt).find(|i| i.id == id).map(|w| w.a.dist(w.b));
        for v in &mut b.volumes.bodies {
            self.ring(&mut v.ring);
            for c in &mut v.cuts {
                (c.lo.x, c.hi.x) = (self.punkt(c.hi).x, self.punkt(c.lo).x);
                self.ring(&mut c.form);
            }
            // Die Firstrichtung kippt, damit liegt der First von der anderen
            // Seite aus gemessen.
            v.angle = 180. - v.angle;
            v.ridge = 1. - v.ridge;
        }
        for f in &mut b.volumes.footings.items {
            (f.a, f.b) = (self.punkt(f.a), self.punkt(f.b));
            let Some(t) = &mut f.tie else { continue };
            // Gebundene Fundamente folgen der umgedrehten Wandachse.
            std::mem::swap(&mut t.start, &mut t.end);
            std::mem::swap(&mut f.a, &mut f.b);
            let ganz = f.a.dist(f.b);
            let mut tiefen = vec![f.depth];
            tiefen.extend(f.steps.iter().map(|s| s.depth));
            tiefen.reverse();
            let stellen: Vec<f64> = f.steps.iter().rev().map(|s| ganz - s.at).collect();
            f.depth = tiefen[0];
            f.steps = stellen.iter().zip(&tiefen[1..]).map(|(&at, &depth)| Step { at, depth }).collect();
        }
        if let Some(s) = &mut b.volumes.footings.section {
            *s = s.map(|p| self.punkt(p));
        }
        for (id, p) in &mut b.volumes.forms.0 {
            if let (Some(c), Some(l)) = (&mut p.change, laenge(*id)) {
                c.at = l - c.at;
                std::mem::swap(&mut c.surface, &mut p.face);
            }
            p.openings.values_mut().for_each(|s| std::mem::swap(&mut s.start, &mut s.end));
        }
        if !b.volumes.furniture.is_empty() {
            b.volumes.furniture.clear();
            fehlend.push("Möbel");
        }
        let Some(fit) = &mut b.volumes.fit else { return Ok(()) };
        for d in &mut fit.daecher {
            self.ring(&mut d.umriss);
            let mut kanten = Vec::new();
            for t in &mut d.teile {
                let n = t.ring.len();
                kanten.push((0..n).map(|k| t.ring[k].dist(t.ring[(k + 1) % n])).collect::<Vec<_>>());
                self.ring(&mut t.ring);
                if t.kanten.len() == n {
                    t.kanten = (0..n).map(|k| t.kanten[Self::kante(k, n)]).collect();
                }
            }
            for g in &mut d.gauben {
                let l = kanten.get(g.teil).ok_or("Eine Gaube liegt auf einem fehlenden Dachteil.")?;
                g.mitte = l.get(g.kante).ok_or("Eine Gaube liegt an einer fehlenden Traufe.")? - g.mitte;
                g.kante = Self::kante(g.kante, l.len());
            }
            d.ablaeufe.iter_mut().for_each(|a| a.ort = self.punkt(a.ort));
        }
        for g in &mut fit.giebel {
            if let Some(l) = laenge(g.wand) {
                g.mitte = l - g.mitte;
            }
        }
        if !fit.gruendaecher.is_empty() {
            fit.gruendaecher.clear();
            fehlend.push("Gründach");
        }
        Ok(())
    }
    fn fachteile(&self, b: &mut Book) {
        for d in b.decken.liste.values_mut() {
            let n = d.kontur.len();
            self.ring(&mut d.kontur);
            d.raender.iter_mut().for_each(|r| r.kante = Self::kante(r.kante, n));
            for g in &mut d.gefaelle {
                g.tiefpunkt = self.punkt(g.tiefpunkt);
                g.richtung.x = -g.richtung.x;
            }
            d.oeffnungen.iter_mut().for_each(|o| self.ring(&mut o.kontur));
        }
        for s in b.tragwerk.stuetzen.values_mut() {
            s.fuss = self.punkt(s.fuss);
            s.drehung = if s.drehung == 0. { 0. } else { -s.drehung };
        }
        for t in b.tragwerk.traeger.values_mut() {
            (t.a, t.b) = (self.punkt(t.a), self.punkt(t.b));
        }
        b.teilebenen.teile.values_mut().for_each(|t| self.ring(&mut t.kontur));
        b.teilebenen.bereiche.values_mut().for_each(|t| self.ring(&mut t.kontur));
        b.oeffnungen.0.values_mut().for_each(|o| o.spiegeln());
        b.glaswaende.0.values_mut().for_each(|g| *g = g.gespiegelt());
    }
}
