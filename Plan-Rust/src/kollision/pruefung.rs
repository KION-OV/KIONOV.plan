//! KOD-05 · Befunde aus Modell und Vorgaben. Geometrie rechnet
//! [`gesamt`](crate::netze::gesamt), hier stehen Befundart, Forderung und der
//! Zustand einer Ausnahme.
use super::*;
use crate::netze::gesamt::{self, Quader, Strecke, Treffer};
use std::sync::atomic::{AtomicBool, Ordering};

/// Unterschied zwischen einem Kanal in der Wand, einem verstellten Filter und
/// einem zu knappen Abstand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Art {
    Ueberschneidung,
    Wartung,
    Abstand,
}
impl Art {
    pub const ALLE: [Self; 3] = [Self::Ueberschneidung, Self::Wartung, Self::Abstand];
    pub const fn titel(self) -> &'static str {
        match self {
            Self::Ueberschneidung => "Überschneidung",
            Self::Wartung => "Wartungsbereich",
            Self::Abstand => "Mindestabstand",
        }
    }
    pub const fn kennung(self) -> &'static str {
        match self {
            Self::Ueberschneidung => "ueberschneidung",
            Self::Wartung => "wartung",
            Self::Abstand => "abstand",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Zustand {
    Offen,
    /// KOD-01: Ein Durchbruch ist für genau diese Stelle angefragt.
    Angefragt,
    /// KOD-06: Nummer und Zustand der Durchbruchsanfrage.
    Durchbruch(u32, crate::durchbruch::Stand),
    Ausnahme,
    /// Diese Beteiligten haben sich seit der Ausnahme geändert.
    Verfallen(Vec<String>),
}
impl Zustand {
    pub fn titel(&self) -> String {
        match self {
            Self::Offen => "Offen".into(),
            Self::Angefragt => "Durchbruch angefragt".into(),
            Self::Durchbruch(id, s) => format!("{} · {}", crate::durchbruch::kennung(*id), s.titel()),
            Self::Ausnahme => "Ausnahme geprüft".into(),
            Self::Verfallen(w) => format!("Ausnahme verfallen: {} geändert", w.join(", ")),
        }
    }
    /// Braucht noch eine Entscheidung.
    pub fn offen(&self) -> bool {
        use crate::durchbruch::Stand;
        match self {
            Self::Offen | Self::Verfallen(_) => true,
            Self::Durchbruch(_, s) => !matches!(s, Stand::Angefragt | Stand::Zugestimmt),
            Self::Angefragt | Self::Ausnahme => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    /// `art/nummer/bauteil`. Bleibt gleich, solange es beide gibt.
    pub schluessel: String,
    pub art: Art,
    pub titel: String,
    pub text: String,
    pub ix: usize,
    pub p: Pt,
    pub z: f64,
    /// Schlüssel und Name der beiden Beteiligten.
    pub teile: [(String, String); 2],
    /// Gemessen und gefordert in mm.
    pub abstand: Option<[f64; 2]>,
    pub zustand: Zustand,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ergebnis {
    pub befunde: Vec<Befund>,
    pub strecken: usize,
    pub bereiche: usize,
    /// Fehlende Vorgaben und nicht prüfbare Teile.
    pub luecken: Vec<String>,
    /// Bestätigte, hergestellte Öffnungen der zugehörigen Strecke.
    pub durchgaenge: Vec<String>,
    /// Ausnahmen, deren Befund es nicht mehr gibt.
    pub erledigt: Vec<String>,
}
impl Ergebnis {
    pub fn zahl(&self, art: Art) -> usize {
        self.befunde.iter().filter(|b| b.art == art).count()
    }
    pub fn offen(&self) -> usize {
        self.befunde.iter().filter(|b| b.zustand.offen()).count()
    }
    pub fn text(&self) -> String {
        let teile = Art::ALLE.map(|a| format!("{} {}", a.titel(), self.zahl(a)));
        let rest = if self.luecken.is_empty() {
            String::new()
        } else {
            format!(" · Nicht vollständig geprüft ({})", self.luecken.len())
        };
        format!("{} · Offene Befunde {}{rest}", teile.join(" · "), self.offen())
    }
    pub fn umfang(&self) -> String {
        let leitungen = if self.strecken == 1 { "Strecke" } else { "Strecken" };
        let bereiche = if self.bereiche == 1 { "Wartungsbereich" } else { "Wartungsbereiche" };
        format!("{} {leitungen} · {} {bereiche}", self.strecken, self.bereiche)
    }
}

impl Befund {
    pub fn lage(&self, b: &Book) -> String {
        let m = |v: f64| format!("{v:.3}").replace('.', ",").replace('-', "−");
        format!("{} · X {} m · Y {} m · Z {} m über Projekt-Null",
            b.level_name(self.ix), m(self.p.x), m(self.p.y), m(self.z))
    }
}

impl Ergebnis {
    /// Klartext für die Zwischenablage. Auch die Grenzen der Prüfung
    /// gehören zur Ausgabe, unabhängig vom gerade gewählten Listenfilter.
    pub fn bericht(&self, b: &Book) -> String {
        let mut zeilen = vec!["Kollisionen und Wartungsräume".to_owned(), self.text(),
            format!("{} · Maße je Achse", self.umfang())];
        // Die Vorgabe gehört auch in einen Bericht ohne Treffer. Der Beleg
        // bleibt hier vor Ort und erscheint nicht im übertragbaren Titel.
        for s in b.erschliessung.schaechte.values() {
            let Some(aufzug) = s.angabe.aufzug.as_ref() else { continue };
            let Some(h) = aufzug.vorplatzhoehe.as_ref().filter(|h| h.pruefen().is_ok()) else { continue };
            let hoehe = format!("{:.3}", h.hoehe).replace('.', ",");
            let tiefe = format!("{:.3}", aufzug.vorplatz).replace('.', ",");
            let breite = format!("{:.3}", aufzug.vorplatz.max(aufzug.tuer_breite)).replace('.', ",");
            zeilen.push(format!(
                "Vorgabe · {} · Vorplatz an {} Halten · Breite {breite} m · Tiefe {tiefe} m · freie Höhe {hoehe} m · {} · {}",
                s.titel(), aufzug.halte.len(), h.quelle.trim(), h.stand.trim()
            ));
        }
        for f in &self.befunde {
            zeilen.push(format!("\n{} · {} · {}", f.art.titel(), f.zustand.titel(), f.schluessel));
            zeilen.push(f.titel.clone());
            zeilen.push(f.lage(b));
            zeilen.push(f.text.clone());
            if let Some(a) = b.kollisionen.ausnahmen.get(&f.schluessel) {
                zeilen.push(format!("Ausnahme vom {} · {} · {}", a.datum, a.begruendung, a.beleg.kurz()));
            }
        }
        zeilen.extend(self.durchgaenge.iter().map(|t| format!("Hergestellter Durchbruch · {t}")));
        zeilen.extend(self.luecken.iter().map(|t| format!("Nicht vollständig geprüft · {t}")));
        zeilen.extend(self.erledigt.iter().map(|t| format!("Ausnahme ohne aktuellen Befund · {t}")));
        zeilen.join("\n")
    }
}

/// Was geprüft wird. Eine einzelne Ausnahme braucht nicht das ganze Haus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Umfang {
    Alles,
    Strecke(u32),
    Bereich(u32),
}
impl Umfang {
    pub fn aus(schluessel: &str) -> Option<Self> {
        let mut t = schluessel.splitn(3, '/');
        let (art, id) = (t.next()?, t.next()?.parse().ok()?);
        t.next()?;
        match Art::ALLE.into_iter().find(|a| a.kennung() == art)? {
            Art::Wartung => Some(Self::Bereich(id)),
            _ => Some(Self::Strecke(id)),
        }
    }
}

/// Lage eines Wartungsbereichs im Gebäude.
pub(crate) fn raum(w: &Wartungsbereich, book: &Book) -> R<(usize, Quader)> {
    let (ix, p) = match &w.ort {
        Ort::Anschluss(id) => {
            let (ix, p, _) = gesamt::anschluss(book, *id)
                .ok_or_else(|| format!("{}: Der Anschluss {id} fehlt im Leitungsnetz.", w.name))?;
            (ix, p)
        }
        Ort::Frei { geschoss, p } => {
            let zahl = book.house.as_ref().map_or(1, |h| h.levels.len());
            let ix = (0..zahl).find(|ix| book.identity.key(&format!("storey/{ix}")) == *geschoss);
            (ix.ok_or_else(|| format!("{}: Das Geschoss gibt es nicht mehr.", w.name))?, *p)
        }
    };
    let (s, c) = w.richtung.to_radians().sin_cos();
    // sin(180°) ist im Rechner nicht genau null. Ohne Rundung läge ein
    // bündiger Bereich um Bruchteile eines Nanometers schief.
    let rund = |v: f64| (v * 1e12).round() / 1e12;
    let u = Pt::new(rund(c), rund(s));
    let a = p + u * w.versatz;
    let unten = gesamt::geschosshoehe(book, ix) + w.unterkante;
    Ok((ix, Quader { a, b: a + u * w.tiefe, breite: w.breite, hoehe: w.hoehe, unten }))
}

/// Größter geforderter Abstand gegen Leitungen, damit jede Paarung innerhalb
/// der Suchweite liegt.
fn weiteste(a: &Pruefangaben, gegen: Gegen) -> f64 {
    a.abstaende.iter().filter(|x| x.gegen == gegen).map(|x| x.mm).fold(0., f64::max)
}

struct Fund<'a> {
    art: Art,
    /// Nummer der Strecke oder des Bereichs.
    id: u32,
    wer: (String, String),
    ix: usize,
    t: Treffer,
    mass: Option<[f64; 2]>,
    vorgabe: Option<&'a Mindestabstand>,
    zweck: &'a str,
}
impl Fund<'_> {
    fn befund(self) -> Befund {
        let t = self.t;
        let abstand = t.abstand.zip(self.vorgabe).map(|(a, v)| [a * 1000., v.mm]);
        let (titel, mut text) = match self.art {
            Art::Ueberschneidung => (
                format!("{} schneidet {}", self.wer.1, t.titel),
                if t.geschoss.is_some() && gesamt::eigener_koerper(&t.objekt) {
                    "Die Leitung belegt einen Bauteil- oder Schutzbereich. Leitung umlegen. Hier ist kein Durchbruch möglich.".to_owned()
                } else {
                    "Beide belegen denselben Raum. Verlauf prüfen.".to_owned()
                },
            ),
            Art::Wartung => (
                format!("{} · {}", self.wer.1, t.titel),
                format!("Zugang verstellt: {}.", self.zweck),
            ),
            Art::Abstand => {
                let [ist, soll] = abstand.unwrap_or_default();
                let quelle = self.vorgabe.map(|v| v.quelle.kurz()).unwrap_or_default();
                (
                    format!("{} zu nah an {}", self.wer.1, t.titel),
                    format!("Abstand {} mm, gefordert {} mm. {quelle}", zahl(ist), zahl(soll)),
                )
            }
        };
        if let Some([breite, hoehe]) = self.mass {
            if t.geschoss.is_some() {
                text.push_str(&format!(" Außenmaß {} × {} mm.", zahl(breite), zahl(hoehe)));
            }
        }
        Befund {
            schluessel: format!("{}/{}/{}", self.art.kennung(), self.id, t.objekt),
            art: self.art,
            titel,
            text,
            ix: t.geschoss.unwrap_or(self.ix),
            p: t.p,
            z: t.z,
            teile: [self.wer, (t.objekt, t.titel)],
            abstand,
            zustand: Zustand::Offen,
        }
    }
}

/// Prüft das Modell. `None` nach einem Abbruch.
pub(crate) fn pruefen(d: &Doc, b: &Book, umfang: Umfang, stop: &AtomicBool) -> Option<Ergebnis> {
    let modell = gesamt::Modell::neu(d, b, stop)?;
    let angaben = &b.kollisionen;
    let (strecken, ohne_lage) = gesamt::strecken(b);
    let mut e = Ergebnis { strecken: strecken.len(), bereiche: angaben.bereiche.len(), ..Default::default() };
    let mut funde: Vec<Fund> = Vec::new();
    let weite = weiteste(angaben, Gegen::Leitung) / 1000.;
    for (i, s) in strecken.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if !matches!(umfang, Umfang::Alles) && umfang != Umfang::Strecke(s.id) {
            continue;
        }
        let vorgabe = angaben.abstand(&s.netz, Gegen::Bauteil);
        for t in s.gegen_bauteile(&modell, vorgabe.map_or(0., |v| v.mm / 1000.), d, b) {
            funde.push(strecke_fund(s, t, vorgabe));
        }
        // Jedes Paar einmal, unter der kleineren Nummer.
        for andere in &strecken[i + 1..] {
            if stop.load(Ordering::Relaxed) { return None; }
            let vorgabe = [s, andere]
                .into_iter()
                .filter_map(|x| angaben.abstand(&x.netz, Gegen::Leitung))
                .max_by(|x, y| x.mm.total_cmp(&y.mm));
            let gefordert = vorgabe.map_or(0., |v| v.mm / 1000.).min(weite);
            if let Some(t) = s.gegen_leitung(andere, gefordert, b) {
                funde.push(strecke_fund(s, t, vorgabe));
            }
        }
    }
    for (id, w) in &angaben.bereiche {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if !matches!(umfang, Umfang::Alles) && umfang != Umfang::Bereich(*id) {
            continue;
        }
        match raum(w, b) {
            Ok((ix, q)) => {
                for t in gesamt::im_raum(&modell, &q, &strecken, d, b) {
                    let wer = (format!("bereich/{id}"), format!("{} {}", kennung(*id), w.name));
                    funde.push(Fund { art: Art::Wartung, id: *id, wer, ix, t, mass: None, vorgabe: None, zweck: w.zweck.trim() });
                }
            }
            Err(f) => e.luecken.push(format!("Nicht geprüft. {f}")),
        }
    }
    e.befunde = funde.into_iter().map(Fund::befund).collect();
    for f in &mut e.befunde {
        if stop.load(Ordering::Relaxed) { return None; }
        f.zustand = zustand(f, d, b);
    }
    e.befunde.sort_by(|x, y| {
        let rang = |f: &Befund| (!f.zustand.offen(), f.art, f.ix);
        rang(x).cmp(&rang(y)).then_with(|| x.titel.cmp(&y.titel))
    });
    if umfang == Umfang::Alles {
        e.luecken.extend(modell.luecken);
        for (nr,x) in &b.durchbrueche.0 {
            if stop.load(Ordering::Relaxed) { return None; }
            let db = crate::durchbruch::kennung(*nr);
            if crate::durchbruch::stand(*nr,d,b) == Some(crate::durchbruch::Stand::Hergestellt) {
                if let Some(a) = b.durchbruchsanfragen.liste.get(nr) {
                    e.durchgaenge.push(format!("{db} · {} · {} · {} × {} mm",
                        a.namen[0],a.namen[1],zahl(1000.*x.lage.breite),zahl(1000.*x.lage.hoehe)));
                }
            } else {
                e.luecken.push(format!("{db} · Öffnung vorhanden. Zustimmung und aktuelle Lage erneut prüfen."));
            }
        }
        luecken(&mut e, &strecken, &ohne_lage, angaben);
        let da = |k: &str| e.befunde.iter().any(|f| f.schluessel == k);
        e.erledigt = angaben.ausnahmen.keys().filter(|k| !da(k)).cloned().collect();
    }
    Some(e)
}
fn strecke_fund<'a>(s: &Strecke, t: Treffer, vorgabe: Option<&'a Mindestabstand>) -> Fund<'a> {
    Fund {
        art: if t.abstand.is_some() { Art::Abstand } else { Art::Ueberschneidung },
        id: s.id,
        wer: (format!("route/{}", s.id), s.titel.clone()),
        ix: s.ix,
        mass: Some(s.rohr().halb.map(|v| v * 2000.)),
        t,
        vorgabe,
        zweck: "",
    }
}

fn luecken(e: &mut Ergebnis, strecken: &[Strecke], ohne_lage: &[u32], a: &Pruefangaben) {
    for id in ohne_lage {
        e.luecken.push(format!("Nicht geprüft. Strecke {id}: Geschossbezug im Leitungsnetz prüfen."));
    }
    for (netz, titel) in gesamt::netze() {
        if !strecken.iter().any(|s| s.netz == netz) {
            continue;
        }
        for gegen in Gegen::ALLE {
            let gegenueber = gegen == Gegen::Bauteil || strecken.len() > 1;
            if gegenueber && a.abstand(&netz, gegen).is_none() {
                e.luecken.push(format!("Mindestabstand {titel} {} ist nicht festgelegt. Geprüft ist nur die Überschneidung.", gegen.titel()));
            }
        }
    }
    if !strecken.is_empty() && a.bereiche.is_empty() {
        e.luecken.push("Es ist kein Wartungsbereich eingetragen. Der Zugang zu Geräten ist nicht geprüft.".into());
    }
}

/// Beteiligte Bauteile mit ihrem heutigen Stand.
pub(super) fn beteiligte(f: &Befund, d: &Doc, b: &Book) -> R<Vec<Beteiligt>> {
    let mut out = Vec::new();
    for (schluessel, name) in &f.teile {
        let stand = stand(schluessel, d, b).ok_or_else(|| format!("{name}: Der Stand lässt sich nicht festhalten."))?;
        out.push(Beteiligt { schluessel: schluessel.clone(), name: name.clone(), stand });
    }
    if let Some([_, gefordert]) = f.abstand {
        let gegen = if f.teile[1].0.starts_with("route/") { Gegen::Leitung } else { Gegen::Bauteil };
        let regeln: Vec<_> = f.teile.iter().filter_map(|(key,_)| {
            let id = key.strip_prefix("route/")?.parse::<u32>().ok()?;
            let netz = gesamt::netz_der_strecke(b,id)?;
            b.kollisionen.abstand(&netz,gegen)
        }).collect();
        out.push(Beteiligt {
            schluessel: "abstand".into(),
            name: "Geforderter Mindestabstand".into(),
            stand: crate::folgen::checksum(&(gefordert,regeln))?,
        });
    }
    Ok(out)
}
fn stand(schluessel: &str, d: &Doc, b: &Book) -> Option<String> {
    let Some(id) = schluessel.strip_prefix("bereich/") else {
        let stand = gesamt::fingerabdruck(schluessel, d, b)?;
        // Nur Ausnahmen, nicht die Zustimmung zu ihrem eigenen Durchbruch,
        // hängen auch von den bereits ausgeführten Öffnungen ab.
        let offen: Vec<_> = b.durchbrueche.0.iter().filter(|(_,x)| x.bauteil.objekt(b) == schluessel).collect();
        return if offen.is_empty() { Some(stand) } else { crate::folgen::checksum(&(stand,offen)).ok() };
    };
    let w = b.kollisionen.bereiche.get(&id.parse().ok()?)?;
    let (_, q) = raum(w, b).ok()?;
    let lage = [q.a.x, q.a.y, q.b.x, q.b.y, q.breite, q.hoehe, q.unten];
    crate::folgen::checksum(&(w, lage)).ok()
}

fn zustand(f: &Befund, d: &Doc, b: &Book) -> Zustand {
    if let Some(a) = b.kollisionen.ausnahmen.get(&f.schluessel) {
        let heute = beteiligte(f, d, b).unwrap_or_default();
        let gleich = |t: &&Beteiligt| heute.iter().any(|h| h.schluessel == t.schluessel && h.stand == t.stand);
        let mut anders: Vec<String> = a.teile.iter().filter(|t| !gleich(t)).map(|t| t.name.clone()).collect();
        if anders.is_empty() && heute.len() != a.teile.len() {
            anders.push("Prüfbezug".into());
        }
        return if anders.is_empty() { Zustand::Ausnahme } else { Zustand::Verfallen(anders) };
    }
    if f.art == Art::Ueberschneidung {
        if let Some(Umfang::Strecke(id)) = Umfang::aus(&f.schluessel) {
            // KOD-06: Eine Durchbruchsanfrage sagt mehr als die Vormerkung aus
            // der Trassenprüfung.
            if let Some(nr) = b.durchbruchsanfragen.zu(id, &f.teile[1].0, b) {
                if let Some(s) = crate::durchbruch::stand(nr, d, b) {
                    return Zustand::Durchbruch(nr, s);
                }
            }
            if gesamt::angefragt(id, &f.teile[1].0, d, b) {
                return Zustand::Angefragt;
            }
        }
    }
    Zustand::Offen
}
