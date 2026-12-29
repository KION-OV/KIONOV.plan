//! Gemeinsame Fachoperation für Vordächer und Wintergärten. Bedienung und
//! KI-Agent übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die
//! Prüfung liefert eine Vorschau. Übernommen wird sie als ein Schritt der
//! Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::geometrie::{bauteil, grundriss, Flucht, Masse};
use super::nachfuehren::raum;
use super::*;
use crate::app::Plan;
use crate::baukoerper::{Body, Kind as Koerperart};
use crate::oeffnung::{Ausstattung, Fluegel, Fluegelart, Rahmen, Richtung, Seite};
use crate::stuetze::{Bezug as Hoehenbezug, Hoehen, Kante, Stuetze};

/// Fenster enden so weit vor der Hauswand und vor der nächsten Wandinnenseite.
const PFEILER: f64 = 0.05;
/// Riegel über den Fenstern.
const RIEGEL: f64 = 0.10;

/// Alle Angaben, aus denen ein Wintergarten entsteht. Nach dem Setzen stehen
/// Breite, Tiefe und Traufe nur noch in seinen Wänden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wintergartenangabe {
    pub id: String,
    pub name: String,
    pub wand: u32,
    pub seite: Wandseite,
    /// Mitte ab dem Anfang der Wandachse.
    pub mitte: f64,
    /// Außenmaß entlang der Hauswand.
    pub breite: f64,
    /// Außenmaß ab der Außenseite der Hauswand.
    pub tiefe: f64,
    /// Höhe der drei Wände.
    pub traufe: f64,
    pub anschluss: f64,
    pub wanddicke: f64,
    pub plattendicke: f64,
    pub dicke: f64,
    pub dach: Verglasung,
    pub giebelrand: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beheizt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entwaesserung: Option<Entwaesserung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub produkt: Option<Produkt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigenlast: Option<Wert>,
}
impl Wintergartenangabe {
    pub fn pruefe(&self) -> R<()> {
        let was = self.name.trim();
        for (v, min, max, name) in [
            (self.breite, 1., 40., "Breite"),
            (self.tiefe, 1., 20., "Tiefe"),
            (self.traufe, 1.8, 20., "Traufhöhe"),
            (self.wanddicke, 0.06, 0.6, "Wanddicke"),
            (self.plattendicke, 0.1, 1., "Dicke der Bodenplatte"),
        ] {
            meter(v, min, max, name).map_err(|e| format!("{was} · {e}"))?;
        }
        if !self.mitte.is_finite() {
            return Err(format!("{was} · Die Lage an der Wand ist ungültig."));
        }
        if self.anschluss <= self.traufe {
            return Err(format!(
                "{was} · Das Glasdach braucht Gefälle. Der Anschluss am Haus muss über der Traufe liegen."
            ));
        }
        // Alles Weitere prüft das Bauteil selbst, hier mit freien Nummern.
        self.bauteil([1, 2, 3], 4, "platte").pruefe()
    }
    fn bauteil(&self, waende: [u32; 3], wand: u32, platte: &str) -> Wintergarten {
        Wintergarten {
            id: self.id.clone(),
            name: self.name.trim().into(),
            wand,
            seite: self.seite,
            waende,
            platte: platte.into(),
            anschluss: self.anschluss,
            dicke: self.dicke,
            dach: self.dach.clone(),
            giebelrand: self.giebelrand,
            beheizt: self.beheizt,
            entwaesserung: self.entwaesserung,
            produkt: self.produkt.clone(),
            eigenlast: self.eigenlast.clone(),
        }
    }
    /// Achsen der drei Wände in Weg und Abstand von der Hauswand.
    fn achsen(&self, f: &Flucht) -> [[[f64; 2]; 2]; 3] {
        let d = self.wanddicke * 0.5;
        let (s0, s1) = (self.mitte - self.breite * 0.5 + d, self.mitte + self.breite * 0.5 - d);
        let (t0, t1) = (-f.dicke * 0.5, self.tiefe - d);
        [[[s0, t0], [s0, t1]], [[s0, t1], [s1, t1]], [[s1, t1], [s1, t0]]]
    }
}
impl Wintergarten {
    /// Angaben des vorhandenen Wintergartens, gelesen aus seinen Wänden.
    pub(crate) fn angabe(&self, doc: &Doc, book: &Book) -> R<Wintergartenangabe> {
        let m = self.masse(doc, book)?;
        let platte = book.volumes.bodies.iter().find(|b| b.id == self.platte);
        Ok(Wintergartenangabe {
            id: self.id.clone(),
            name: self.name.clone(),
            wand: self.wand,
            seite: self.seite,
            mitte: rund(m.mitte()),
            breite: rund(m.breite),
            tiefe: rund(m.tiefe),
            traufe: m.traufe,
            anschluss: self.anschluss,
            wanddicke: m.dicken[1],
            plattendicke: platte.map_or(0.2, |b| b.depth),
            dicke: self.dicke,
            dach: self.dach.clone(),
            giebelrand: self.giebelrand,
            beheizt: self.beheizt,
            entwaesserung: self.entwaesserung,
            produkt: self.produkt.clone(),
            eigenlast: self.eigenlast.clone(),
        })
    }
}
/// Ohne Rechenrest hinter dem Mikrometer.
fn rund(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neues Vordach oder neue Angaben für das Vordach mit derselben Kennung.
    VordachSetzen { vordach: Vordach },
    /// Neuer Wintergarten oder neue Maße und Angaben für einen vorhandenen.
    /// Vorhandene Fenster behalten ihren Abstand zu den Ecken.
    WintergartenSetzen { wintergarten: Wintergartenangabe },
    /// Entfernt den Vorbau mit allem, was zu ihm gehört.
    Entfernen { id: String },
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Vorbau unlesbar: {e}"))
    }
    pub fn kennung(&self) -> &str {
        match self {
            Self::VordachSetzen { vordach } => &vordach.id,
            Self::WintergartenSetzen { wintergarten } => &wintergarten.id,
            Self::Entfernen { id } => id,
        }
    }

    /// Reine Fachoperation ohne Seiteneffekt. Was nicht passt, wird mit Grund
    /// abgelehnt.
    pub fn anwenden(&self, doc: &Doc, alt: &Book) -> R<(Doc, Book, String)> {
        let (mut d, mut b) = (doc.clone(), alt.clone());
        let text = match self {
            Self::VordachSetzen { vordach } => vordach_setzen(&d, &mut b, vordach)?,
            Self::WintergartenSetzen { wintergarten } => wintergarten_setzen(&mut d, &mut b, wintergarten)?,
            Self::Entfernen { id } => entfernen(&mut d, &mut b, id)?,
        };
        if d == *doc && b == *alt {
            return Err("Die Angaben sind unverändert.".into());
        }
        crate::kern::validate(&d)?;
        if let Some(h) = &b.house {
            h.check(&d)?;
        }
        b.vorbauten.pruefe()?;
        b.tragwerk.pruefe(&Hoehen::aus(&b))?;
        let jetzt = auswerten(&d, &b);
        if let Some(m) = jetzt.iter().find(|s| s.id == self.kennung()).and_then(Stand::meldung) {
            return Err(m);
        }
        let bisher = auswerten(doc, alt);
        for s in &jetzt {
            let passte = bisher.iter().any(|v| v.id == s.id && v.gueltig());
            if let Some(m) = s.meldung().filter(|_| passte) {
                return Err(format!("Danach passt ein anderer Vorbau nicht mehr: {m}"));
            }
        }
        Ok((d, b, text))
    }
}

fn frei(book: &Book, id: &str, vordach: bool) -> R<()> {
    let v = &book.vorbauten;
    let belegt = if vordach { v.wintergarten(id).is_some() } else { v.vordach(id).is_some() };
    if belegt {
        return Err("Diese Kennung gehört schon zu einem anderen Vorbau.".into());
    }
    Ok(())
}

/// Liegt der Punkt in einem Raum, der schon ohne die eigenen Wände besteht?
fn im_raum(doc: &Doc, book: &Book, ebene: usize, eigene: &[u32], p: Pt) -> bool {
    let mut d = grundriss(doc, book, ebene).clone();
    d.items.retain(|i| i.kind == Kind::Wall && !eigene.contains(&i.id));
    crate::raeume::erkennen(&d).iter().any(|r| crate::baukoerper::dach::innen(&r.achsen, p))
}
/// Vorbauten stehen an der Außenseite.
fn aussen_pruefen(doc: &Doc, book: &Book, f: &Flucht, eigene: &[u32], p: Pt, name: &str) -> R<()> {
    if im_raum(doc, book, f.ebene, eigene, p) {
        return Err(format!("{name} · Auf dieser Seite der Wand liegt ein Raum. Die Außenseite der Wand wählen."));
    }
    Ok(())
}

// ---- Vordach ----

fn vordach_setzen(doc: &Doc, book: &mut Book, neu: &Vordach) -> R<String> {
    neu.pruefe()?;
    frei(book, &neu.id, true)?;
    let mut neu = neu.clone();
    neu.name = neu.name.trim().into();
    // Eine fehlende Wand meldet die Auswertung.
    if let Some(f) = Flucht::neu(doc, book, neu.wand, neu.seite) {
        aussen_pruefen(doc, book, &f, &[], f.punkt(neu.mitte, neu.ausladung * 0.5), &neu.name)?;
    }
    // Welche Stützen dazugehören, weiß nur das Programm.
    let bisher = book.vorbauten.vordach(&neu.id).map_or(Vec::new(), |v| v.tragart.stuetzen().to_vec());
    if let Tragart::Stuetzen { ids, .. } = &mut neu.tragart {
        *ids = bisher.clone();
    } else {
        for id in &bisher {
            stuetze_entfernen(book, *id)?;
        }
    }
    let (id, name) = (neu.id.clone(), neu.name.clone());
    let text = match book.vorbauten.vordaecher.iter_mut().find(|v| v.id == id) {
        Some(v) => {
            *v = neu;
            "geändert"
        }
        None => {
            book.vorbauten.vordaecher.push(neu);
            "angesetzt"
        }
    };
    stuetzen_setzen(doc, book, &id)?;
    Ok(format!("{name} {text}"))
}

fn stuetze_entfernen(book: &mut Book, id: u32) -> R<()> {
    if book.tragwerk.traeger.values().any(|t| t.von == Some(id) || t.bis == Some(id)) {
        return Err(format!("An der Stütze S-{id:02} hängt ein Träger. Zuerst den Träger entfernen."));
    }
    book.tragwerk.stuetzen.remove(&id);
    Ok(())
}

/// Geschoss, Fußpunkte, Drehung in Grad und Oberkante der Stützen.
pub(super) fn stuetzenlage(doc: &Doc, book: &Book, v: &Vordach) -> Option<(usize, Vec<Pt>, f64, f64)> {
    let Tragart::Stuetzen { anzahl, typ, .. } = &v.tragart else { return None };
    let f = Flucht::neu(doc, book, v.wand, v.seite)?;
    let q = &crate::stuetze::typ(typ)?.querschnitt;
    let (s0, n) = (v.mitte - v.breite * 0.5, *anzahl);
    let halb = q.breite() * 0.5;
    let weg = |i: usize| match n {
        1 => v.mitte,
        _ => s0 + halb + (v.breite - 2. * halb) * i as f64 / (n - 1) as f64,
    };
    let t = v.ausladung - q.tiefe() * 0.5;
    let vorn = v.anschluss - v.ausladung * v.neigung.to_radians().tan();
    let orte = (0..n).map(|i| f.punkt(weg(i), t)).collect();
    Some((f.ebene, orte, f.u.y.atan2(f.u.x).to_degrees(), vorn))
}

/// Stellt die Stützen eines Vordachs an ihren Platz und legt fehlende an.
pub(super) fn stuetzen_setzen(doc: &Doc, book: &mut Book, id: &str) -> R<()> {
    let Some(v) = book.vorbauten.vordach(id).cloned() else { return Ok(()) };
    let Tragart::Stuetzen { typ, ids: bisher, .. } = &v.tragart else { return Ok(()) };
    let typ = crate::stuetze::typ(typ).ok_or("Diesen Stützentyp gibt es nicht.")?;
    let (ebene, orte, drehung, vorn) = stuetzenlage(doc, book, &v).ok_or("Die Bezugswand des Vordachs fehlt.")?;
    for id in bisher.iter().skip(orte.len()) {
        stuetze_entfernen(book, *id)?;
    }
    let oben = Kante { bezug: Hoehenbezug::Geschoss, versatz: vorn };
    let mut neu = Vec::new();
    for (i, fuss) in orte.into_iter().enumerate() {
        let id = bisher.get(i).copied().filter(|id| book.tragwerk.stuetzen.contains_key(id));
        let id = id.unwrap_or_else(|| book.tragwerk.naechste_stuetze());
        let s = book.tragwerk.stuetzen.entry(id).or_insert_with(|| Stuetze {
            id,
            ebene,
            fuss,
            querschnitt: typ.querschnitt.clone(),
            drehung,
            unten: Kante::GESCHOSS,
            oben,
            stoff: typ.stoff.into(),
            typ: typ.id.into(),
        });
        if s.typ != typ.id {
            (s.querschnitt, s.stoff, s.typ) = (typ.querschnitt.clone(), typ.stoff.into(), typ.id.into());
        }
        (s.ebene, s.fuss, s.drehung, s.oben) = (ebene, fuss, drehung, oben);
        neu.push(id);
    }
    let v = book.vorbauten.vordaecher.iter_mut().find(|v| v.id == id);
    if let Some(Tragart::Stuetzen { ids, .. }) = v.map(|v| &mut v.tragart) {
        *ids = neu;
    }
    Ok(())
}

// ---- Wintergarten ----

/// Nächste freie Kennung im ganzen Gebäude.
fn naechste(doc: &Doc, book: &Book) -> u32 {
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let ids = (0..ebenen).flat_map(|ix| grundriss(doc, book, ix).items.iter().map(|i| i.id));
    ids.chain(doc.items.iter().map(|i| i.id)).max().unwrap_or(0) + 1
}

fn wintergarten_setzen(doc: &mut Doc, book: &mut Book, a: &Wintergartenangabe) -> R<String> {
    a.pruefe()?;
    frei(book, &a.id, false)?;
    let name = a.name.trim().to_owned();
    let f = Flucht::neu(doc, book, a.wand, a.seite).ok_or_else(|| format!("{name} · Die Wand am Haus fehlt."))?;
    if f.ebene != book.index() {
        return Err(format!("{name} · Zuerst {} öffnen, dort steht die Wand.", book.level_name(f.ebene)));
    }
    let alt = book.vorbauten.wintergarten(&a.id).cloned();
    if alt.as_ref().is_some_and(|w| w.waende.contains(&a.wand)) {
        return Err(format!("{name} · Ein Wintergarten kann nicht an seiner eigenen Wand stehen."));
    }
    let eigene: &[u32] = alt.as_ref().map_or(&[], |w| &w.waende);
    aussen_pruefen(doc, book, &f, eigene, f.punkt(a.mitte, a.tiefe * 0.5), &name)?;
    let achsen = a.achsen(&f).map(|w| w.map(|[s, t]| f.punkt(s, t)));
    let (waende, platte) = match &alt {
        Some(w) => {
            let m = w.masse(doc, book).map_err(|e| format!("{name} · {e}"))?;
            versetzen(doc, a, w, &m, &f, &achsen);
            (w.waende, w.platte.clone())
        }
        None => (bauen(doc, book, a, &f, &achsen), String::new()),
    };
    book.sync(doc);
    let platte = platte_setzen(book, a, &f, &platte, &name);
    let neu = a.bauteil(waende, a.wand, &platte);
    let text = match book.vorbauten.wintergaerten.iter_mut().find(|w| w.id == a.id) {
        Some(w) => {
            *w = neu.clone();
            "geändert"
        }
        None => {
            book.vorbauten.wintergaerten.push(neu.clone());
            "angebaut"
        }
    };
    // Der Raum entsteht aus den Wänden. Seinen Namen erhält er bei der
    // Übernahme, erst dann stehen die Kennungen der neuen Wände fest.
    if raum(doc, book, &neu).is_none() {
        return Err(format!("{name} · Wände und Hauswand schließen keinen Raum ein. Lage an der Wand prüfen."));
    }
    Ok(format!("{name} {text}"))
}

fn aussenseite(w: [Pt; 2], aussen: Pt) -> Wandseite {
    let u = w[1] - w[0];
    if -u.y * aussen.x + u.x * aussen.y >= 0. {
        Wandseite::Plus
    } else {
        Wandseite::Minus
    }
}

/// Drei Wände mit bodentiefen Fenstern: vorn Schiebeflügel, an den Seiten ein
/// festes Feld und ein Kippflügel.
fn bauen(doc: &mut Doc, book: &mut Book, a: &Wintergartenangabe, f: &Flucht, achsen: &[[Pt; 2]; 3]) -> [u32; 3] {
    let erste = naechste(doc, book);
    let waende = [erste, erste + 1, erste + 2];
    for (id, [p, q]) in waende.iter().zip(achsen) {
        doc.items.push(Item {
            id: *id,
            kind: Kind::Wall,
            a: *p,
            b: *q,
            thick: a.wanddicke,
            height: a.traufe,
            ..Item::default()
        });
    }
    let d = a.wanddicke;
    let (s0, s1) = (a.mitte - a.breite * 0.5, a.mitte + a.breite * 0.5);
    let (h, t) = (d * 0.5, a.tiefe - d - PFEILER);
    let spannen = [
        [[s0 + h, PFEILER], [s0 + h, t]],
        [[s0 + d + PFEILER, a.tiefe - h], [s1 - d - PFEILER, a.tiefe - h]],
        [[s1 - h, t], [s1 - h, PFEILER]],
    ];
    let rahmen = Rahmen { ansicht: 0.07, tiefe: d.min(0.08), fuge: 0.01, fuge_unten: 0., pfosten: 0.07 };
    let vorn = a.dach.felder.clamp(2, 6);
    for (i, spanne) in spannen.into_iter().enumerate() {
        let id = erste + 3 + i as u32;
        let [p, q] = spanne.map(|[s, t]| f.punkt(s, t));
        doc.items.push(Item {
            id,
            kind: Kind::Window,
            a: p,
            b: q,
            thick: d,
            height: a.traufe - RIEGEL,
            sill: 0.,
            host: waende[i],
            ..Item::default()
        });
        let aussen = [f.u * -1., f.n, f.u][i];
        let (vorlage, fluegel) = if i == 1 {
            // Jede Hälfte schiebt zu ihrer Seite auf.
            let band = |k: usize| if k * 2 < vorn { Seite::Links } else { Seite::Rechts };
            ("hebeschiebe", (0..vorn).map(|k| Fluegel::neu(Fluegelart::Hebeschiebe, band(k))).collect())
        } else {
            let neu = |art| Fluegel::neu(art, Seite::Links);
            ("fenster_fest", vec![neu(Fluegelart::Fest), neu(Fluegelart::Kipp)])
        };
        let ausstattung = Ausstattung {
            vorlage: vorlage.into(),
            fluegel,
            richtung: Richtung::Innen,
            aussen: aussenseite(achsen[i], aussen),
            rahmen,
            verschattung: None,
            tuer: Default::default(),
        };
        book.oeffnungen.0.insert(id, ausstattung);
    }
    waende
}

/// Versetzt die drei Wände. Ihre Öffnungen behalten den Abstand zu den Ecken,
/// dazwischen dehnen sie sich mit. Die Höhe folgt der Traufe.
fn versetzen(doc: &mut Doc, a: &Wintergartenangabe, w: &Wintergarten, m: &Masse, f: &Flucht, achsen: &[[Pt; 2]; 3]) {
    let ziel = a.achsen(f);
    for (i, id) in w.waende.iter().enumerate() {
        // Weg entlang der Wand: vorn entlang der Hauswand, sonst nach außen.
        let k = usize::from(i != 1);
        let ausmass = |s: f64, breite: f64, tiefe: f64| if i == 1 { [s, s + breite] } else { [0., tiefe] };
        let [von, bis] = ausmass(m.s0, m.breite, m.tiefe);
        let [nach, ende] = ausmass(a.mitte - a.breite * 0.5, a.breite, a.tiefe);
        let Some(wand) = doc.items.iter().find(|x| x.id == *id).cloned() else { continue };
        // Die Richtung der Wandachse bleibt, auch wenn jemand sie gedreht hat.
        let gedreht = {
            let (p, q) = (m.flucht.lage(wand.a), m.flucht.lage(wand.b));
            (q[k] - p[k]) * (ziel[i][1][k] - ziel[i][0][k]) < 0.
        };
        let wege: Vec<f64> = doc
            .items
            .iter()
            .filter(|x| x.host == *id && x.kind.is_opening())
            .flat_map(|x| [m.flucht.lage(x.a)[k], m.flucht.lage(x.b)[k]])
            .collect();
        let s = wege.iter().copied().fold(f64::INFINITY, f64::min);
        let e = wege.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let laenger = (ende - nach) - (bis - von);
        let faktor = if e - s > 1e-9 { (laenger + (e - s)) / (e - s) } else { 1. };
        let quer = ziel[i][0][1 - k];
        for x in doc.items.iter_mut() {
            if x.id == *id {
                let [p, q] = achsen[i];
                (x.a, x.b) = if gedreht { (q, p) } else { (p, q) };
                (x.thick, x.height) = (a.wanddicke, a.traufe);
            } else if x.host == *id && x.kind.is_opening() {
                let ort = |p: Pt| {
                    let weg = nach + (s - von) + (m.flucht.lage(p)[k] - s) * faktor;
                    if k == 0 {
                        f.punkt(weg, quer)
                    } else {
                        f.punkt(quer, weg)
                    }
                };
                (x.a, x.b) = (ort(x.a), ort(x.b));
                x.thick = a.wanddicke;
                x.height += a.traufe - m.traufe;
            }
        }
    }
}

/// Legt die Bodenplatte an oder passt sie an. Gibt ihre Kennung zurück.
fn platte_setzen(book: &mut Book, a: &Wintergartenangabe, f: &Flucht, id: &str, name: &str) -> String {
    let ring = f.rechteck([a.mitte - a.breite * 0.5, a.mitte + a.breite * 0.5], [0., a.tiefe]);
    let label = format!("Bodenplatte {name}");
    if let Some(b) = book.volumes.bodies.iter_mut().find(|b| b.id == id) {
        (b.ring, b.depth, b.label) = (ring, a.plattendicke, label);
        return b.id.clone();
    }
    let mut b = Body::new(Koerperart::Slab, ring, book);
    (b.depth, b.label) = (a.plattendicke, label);
    let id = b.id.clone();
    book.volumes.bodies.push(b);
    id
}

// ---- Entfernen ----

fn entfernen(doc: &mut Doc, book: &mut Book, id: &str) -> R<String> {
    if let Some(i) = book.vorbauten.vordaecher.iter().position(|v| v.id == id) {
        let v = book.vorbauten.vordaecher.remove(i);
        for s in v.tragart.stuetzen() {
            stuetze_entfernen(book, *s)?;
        }
        return Ok(format!("{} entfernt", v.name));
    }
    let i = book.vorbauten.wintergaerten.iter().position(|w| w.id == id).ok_or("Diesen Vorbau gibt es nicht.")?;
    let w = book.vorbauten.wintergaerten[i].clone();
    let ebene = w.waende.iter().find_map(|x| bauteil(doc, book, *x)).map(|x| x.0);
    if let Some(ix) = ebene.filter(|ix| *ix != book.index()) {
        return Err(format!("{} · Zuerst {} öffnen.", w.name, book.level_name(ix)));
    }
    if let Some(r) = raum(doc, book, &w) {
        book.rooms.vergessen(&r.key);
        book.heizung.raum_vergessen(&r.key);
        book.analysis.unbeheizt_setzen(&r.key, false);
    }
    book.vorbauten.wintergaerten.remove(i);
    book.volumes.bodies.retain(|b| b.id != w.platte);
    for x in &w.waende {
        book.volumes.forms.0.remove(x);
    }
    doc.items.retain(|x| !w.waende.contains(&x.id) && !(x.kind.is_opening() && w.waende.contains(&x.host)));
    book.sync(doc);
    Ok(format!("{} entfernt", w.name))
}

// ---- Übernahme ----

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub doc: Doc,
    pub book: Book,
    pub text: String,
    /// Alle Vorbauten nach der Änderung.
    pub ergebnis: Vec<Stand>,
    epoch: u64,
}

impl Plan {
    /// Prüft mehrere Vorgänge zusammen. Scheitert einer, bleibt alles.
    pub(crate) fn vorbau_pruefen(&self, liste: &[Vorgang]) -> R<Wechsel> {
        if liste.is_empty() {
            return Err("Kein Vorgang zu Vordächern und Wintergärten.".into());
        }
        let (mut doc, mut book) = (self.doc.clone(), self.book.clone());
        let mut texte = Vec::new();
        for v in liste {
            let (d, b, text) = v.anwenden(&doc, &book)?;
            (doc, book) = (d, b);
            texte.push(text);
        }
        Ok(Wechsel {
            ergebnis: auswerten(&doc, &book),
            doc,
            book,
            text: texte.join(" · "),
            epoch: self.revision.epoch(),
        })
    }
    pub(crate) fn vorbau_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Vorbau erneut prüfen.".into());
        }
        self.try_commit_all(w.doc, w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und KI-Agent.
    pub(crate) fn vorbau_setzen(&mut self, liste: &[Vorgang]) -> R<String> {
        let w = self.vorbau_pruefen(liste)?;
        self.vorbau_uebernehmen(w)
    }
}
