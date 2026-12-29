//! IFC-10 · Macht aus den Angaben der Datei ein eigenes Bauteil. Was nicht
//! eindeutig ist, bleibt offen und nennt den Grund. Was PLAN nur verfälscht
//! wiedergeben könnte, bleibt Referenz und wird nicht übernommen.
use super::step::satz;
use super::*;
use crate::detail::{material::System, Spec};
use crate::netze::fremd::{geraet_bekannt, Dienst, Verlauf};
use crate::netze::Network;
use crate::stuetze::{self, Kante, Profilreihe, Querschnitt, Stuetze, Traeger};

/// Lagen gelten bis zu dieser Abweichung in Metern als gleich.
const NAH: f64 = 0.001;
/// Schichten und hinterlegte Profile müssen auf 0,1 mm passen.
const GENAU: f64 = 0.0001;
const GERADE: f64 = 1. - 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ergebnis {
    /// Eigenes Bauteil unter diesem Exportschlüssel.
    Bauteil(String),
    /// Als offenes Bauteil geführt, mit Gründen.
    Offen(Vec<String>),
    /// Nicht übernommen, das Bauteil bleibt in der Referenzdatei.
    Referenz(String),
}
enum Absage {
    Offen(Vec<String>),
    Referenz(String),
}
type E<T> = Result<T, Absage>;
fn offen<T>(grund: impl Into<String>) -> E<T> {
    Err(Absage::Offen(vec![grund.into()]))
}
fn referenz<T>(grund: impl Into<String>) -> E<T> {
    Err(Absage::Referenz(grund.into()))
}

/// Ein Auftrag in Arbeit. Doc und Book sind Kopien des Projektstands.
pub(crate) struct Werk<'a> {
    pub doc: Doc,
    pub book: Book,
    pub zuordnung: &'a Zuordnung,
    /// Kennungen, die es im Projekt schon gibt.
    pub belegt: std::collections::HashSet<String>,
}

/// Geschoss, dessen Fußboden auf 1 mm zur Datei passt.
pub(crate) fn ebene(b: &Book, z: Option<f64>) -> R<usize> {
    let z = z.ok_or("Die Datei ordnet das Bauteil keinem Geschoss eindeutig zu.")?;
    let h = Hoehen::aus(b);
    (0..h.anzahl())
        .find(|i| (h.z(*i) - z).abs() < NAH)
        .ok_or_else(|| format!("Kein Geschoss in PLAN liegt auf {} m. Zuerst die Geschosse oder die Lage der Datei angleichen.", zahl(z, 3)))
}

impl Werk<'_> {
    pub fn plan(&mut self, ix: usize) -> &mut Doc {
        match &mut self.book.house {
            Some(h) if h.active != ix => &mut h.levels[ix].plan,
            _ => &mut self.doc,
        }
    }
    fn neue_nummer(&self) -> u32 {
        let alle = plaene(&self.doc, &self.book);
        alle.iter().flat_map(|p| p.items.iter().map(|i| i.id)).max().unwrap_or(0) + 1
    }

    /// Setzt ein Bauteil in das Geschoss `ix` ein.
    pub fn einsetzen(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> Ergebnis {
        let klasse = t.klasse.as_str();
        let ergebnis = if leser::ist_wand(klasse) {
            self.wand(t, ix, quelle)
        } else if !t.oeffnungen.is_empty() {
            referenz("Öffnungen führt PLAN nur an Wänden.")
        } else if klasse.starts_with("IFCCOLUMN") {
            self.stuetze(t, ix, quelle)
        } else if klasse.starts_with("IFCBEAM") {
            self.traeger(t, ix, quelle)
        } else if matches!(klasse, "IFCPIPESEGMENT" | "IFCDUCTSEGMENT" | "IFCCABLECARRIERSEGMENT") {
            self.strecke(t, ix, quelle)
        } else {
            self.geraet(t, ix, quelle)
        };
        match ergebnis {
            Ok(k) => Ergebnis::Bauteil(k),
            Err(Absage::Offen(g)) => Ergebnis::Offen(g),
            Err(Absage::Referenz(g)) => Ergebnis::Referenz(g),
        }
    }

    /// Hält fest, woher ein Bauteil stammt. Der Originalkörper entfällt, wenn
    /// PLAN die Form selbst führt.
    fn merken(&mut self, k: &str, t: &Rohteil, quelle: &str, koerper: bool, stoff: Option<String>, anlage: Option<String>) {
        let mut teil = Rohteil { oeffnungen: vec![], ..t.clone() };
        if !koerper {
            teil.koerper = None;
        }
        let nr = schluessel(k).map_or(0, |v| v.1);
        let typ = self.book.tragwerk.stuetzen.get(&nr).filter(|_| k.starts_with("column/")).map(|s| s.typ.clone());
        let typ = typ.or_else(|| self.book.tragwerk.traeger.get(&nr).filter(|_| k.starts_with("beam/")).map(|s| s.typ.clone()));
        let masse = masse(&self.doc, &self.book, k).unwrap_or_default();
        self.belegt.insert(teil.guid.clone());
        let h = Herkunft { teil, masse, stoff, anlage, typ, quelle: quelle.into() };
        self.book.fachbauteile.herkunft.insert(k.into(), h);
    }

    // Wand mit Schichten und Öffnungen

    fn wand(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> E<String> {
        let Some(f) = &t.form else { return referenz(t.formgrund.clone()) };
        let Profil::Rechteck { x, y } = f.profil else {
            return referenz("Der Grundriss der Wand ist kein Rechteck.");
        };
        if f.lage.z[2].abs() < GERADE {
            return referenz("Die Wand steht nicht senkrecht.");
        }
        let achse = t.lage.x;
        let (laenge, dicke) = if skalar(f.lage.x, achse).abs() > GERADE {
            (x, y)
        } else if skalar(f.lage.y(), achse).abs() > GERADE {
            (y, x)
        } else {
            return referenz("Der Körper der Wand liegt schräg zu ihrer Achse.");
        };
        if t.lage.z[2] < GERADE {
            return referenz("Die Achse der Wand ist gekippt.");
        }
        if !(0.01..=2.).contains(&dicke) {
            return referenz(format!("Eine Wanddicke von {} mm ist nicht vorgesehen.", zahl(dicke * 1000., 1)));
        }
        let h = Hoehen::aus(&self.book);
        let fuss = f.lage.o[2].min(f.ende()[2]);
        if (fuss - h.z(ix)).abs() > NAH {
            return referenz(format!("Der Wandfuß liegt {} m über dem Fußboden. PLAN führt Wände ab dem Geschoss.", zahl(fuss - h.z(ix), 3)));
        }
        let licht = h.licht[ix];
        if self.book.house.is_some() && f.laenge > licht + 1e-7 {
            return referenz(format!("Die Wand ist {} m hoch, das Geschoss nur {} m.", zahl(f.laenge, 3), zahl(licht, 3)));
        }

        // Lage der Schichten gegen den Körper prüfen, erst dann zählt sie.
        let quer = t.lage.y();
        let mitte = skalar(weiter(f.lage.o, t.lage.o, -1.), quer);
        let mut roh = Rohteil { schichtlage: None, ..t.clone() };
        let mut richtung = achse;
        let mut spec = None;
        if let (Some(l), true) = (t.schichtlage, !t.stoffe.is_empty()) {
            let summe: f64 = t.stoffe.iter().filter_map(|s| s.dicke).sum();
            let passt = l.quer
                && (summe - dicke).abs() < GENAU
                && (l.versatz + if l.positiv { summe / 2. } else { -summe / 2. } - mitte).abs() < GENAU;
            if passt {
                roh.schichtlage = Some(Schichtlage { versatz: l.versatz - mitte, ..l });
                // Die erste Schicht liegt dort, wo der Aufbau beginnt.
                let erste = if l.positiv { quer.map(|v| -v) } else { quer };
                if let Some((s, codes, vorwaerts)) = schichten(&t.stoffe) {
                    let aussen = if vorwaerts { erste } else { erste.map(|v| -v) };
                    richtung = kreuz(aussen, [0., 0., 1.]);
                    for (lage, code) in roh.stoffe.iter_mut().zip(codes) {
                        lage.code = code.into();
                    }
                    spec = Some(s);
                    if roh.material.as_ref().is_some_and(schicht_mit_zusatz) {
                        roh.verluste.push(("Zusatz zur Schicht".into(), "Belüftung, Rang und Beschreibung je Schicht führt PLAN nicht".into()));
                    }
                }
            } else {
                roh.verluste.push(("Lage des Schichtaufbaus".into(), "Dicke oder Versatz passen nicht zum Körper der Wand".into()));
            }
        }
        let m = [f.lage.o[0], f.lage.o[1], 0.];
        let (a, b) = (plan(weiter(m, richtung, -laenge / 2.)), plan(weiter(m, richtung, laenge / 2.)));
        let doppelt = plaene(&self.doc, &self.book)[ix].items.iter().find(|i| {
            i.kind == Kind::Wall && ((i.a.dist(a) < 0.01 && i.b.dist(b) < 0.01) || (i.a.dist(b) < 0.01 && i.b.dist(a) < 0.01))
        });
        if let Some(i) = doppelt {
            return referenz(format!("An dieser Stelle steht bereits Wand {}.", i.id));
        }
        // Schichtdicken gelten in PLAN auf 0,01 mm, die Wand folgt ihrer Summe.
        let dicke = spec.as_ref().map_or(dicke, |s| s.total() as f64 / 1000.);
        let id = self.neue_nummer();
        let wand = Item { id, kind: Kind::Wall, a, b, thick: dicke, height: f.laenge, ..Item::default() };
        let mut neu = vec![wand];
        let mut fremd = vec![];
        for (n, o) in t.oeffnungen.iter().enumerate() {
            let item = oeffnung(o, id + 1 + n as u32, &neu[0], richtung, m, fuss)?;
            fremd.push((item.id, o));
            neu.push(item);
        }

        // Ab hier wird geändert. Passt eine Öffnung nicht, geht alles zurück.
        let vorher = self.plan(ix).items.len();
        self.plan(ix).items.extend(neu.iter().cloned());
        if let Some(s) = spec {
            self.book.walls.insert(id, s);
        }
        let plan = self.plan(ix).clone();
        let fehler = crate::kern::validate(&plan)
            .and_then(|()| neu[1..].iter().try_for_each(|o| crate::serie::check_one(&plan, &self.book, o)));
        if let Err(e) = fehler {
            self.plan(ix).items.truncate(vorher);
            self.book.walls.remove(&id);
            return referenz(e);
        }
        let k = format!("item/{id}");
        self.merken(&k, &roh, quelle, false, None, None);
        for (nr, o) in fremd {
            self.merken(&format!("cut/{nr}"), &o.teil, quelle, false, None, None);
            let mut f = o.fuellungen[0].clone();
            f.verluste.push(("Gestalt".into(), "Rahmen, Flügel und Glas zeichnet PLAN selbst".into()));
            if f.klasse.starts_with("IFCDOOR") {
                f.verluste.push(("Anschlag".into(), "Band- und Öffnungsseite in PLAN prüfen".into()));
            }
            self.merken(&format!("item/{nr}"), &f, quelle, false, None, None);
        }
        Ok(k)
    }

    // Tragwerk

    fn baustoff(&self, t: &Rohteil) -> R<String> {
        let namen: BTreeSet<&str> = t.stoffe.iter().map(|s| s.name.trim()).filter(|n| !n.is_empty()).collect();
        let mut namen = namen.into_iter();
        match (namen.next(), namen.next()) {
            (None, _) => Err("Die Datei nennt keinen Baustoff.".into()),
            (Some(_), Some(_)) => Err("Die Datei nennt mehrere Baustoffe für einen Querschnitt.".into()),
            (Some(n), None) => self.zuordnung.stoff(n).or_else(|| tragstoff(n)).ok_or_else(|| format!("Baustoff „{n}“ ist in PLAN nicht hinterlegt.")),
        }
    }
    /// Querschnitt und Baustoff, sonst beide Gründe zusammen.
    fn stab(&self, t: &Rohteil, f: &Koerper) -> E<(Querschnitt, String)> {
        let q = self.zuordnung.querschnitt(&f.name).map_or_else(|| querschnitt(f), Ok).and_then(|q| q.pruefe().map(|()| q));
        match (q, self.baustoff(t)) {
            (Ok(q), Ok(s)) => Ok((q, s)),
            (q, s) => Err(Absage::Offen([q.err(), s.err()].into_iter().flatten().collect())),
        }
    }
    fn stuetze(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> E<String> {
        let Some(f) = &t.form else { return offen(t.formgrund.clone()) };
        let (q, stoff) = self.stab(t, f)?;
        if f.lage.z[2].abs() < GERADE {
            return offen("Die Stütze steht nicht senkrecht.");
        }
        let h = Hoehen::aus(&self.book);
        let (e0, e1) = (f.lage.o[2], f.ende()[2]);
        let kante = |z: f64| Kante { bezug: stuetze::Bezug::Geschoss, versatz: glatt(z - h.z(ix)) };
        let s = Stuetze {
            id: self.book.tragwerk.naechste_stuetze(),
            ebene: ix,
            fuss: glatter_punkt(plan(f.lage.o)),
            drehung: glatt((-f.lage.x[1]).atan2(f.lage.x[0]).to_degrees()).rem_euclid(360.),
            unten: kante(e0.min(e1)),
            oben: kante(e0.max(e1)),
            typ: stabtyp(stuetze::Art::Stuetze, &q, &stoff, t),
            querschnitt: q,
            stoff: stoff.clone(),
        };
        if let Err(e) = s.pruefe(&h) {
            return offen(e);
        }
        if let Some(o) = self.book.tragwerk.stuetze_an(ix, s.fuss, stuetze::GLEICH) {
            return referenz(format!("An dieser Stelle steht bereits {}.", o.kennung()));
        }
        let k = format!("column/{}", s.id);
        self.book.tragwerk.stuetzen.insert(s.id, s);
        self.merken(&k, t, quelle, false, Some(stoff), None);
        Ok(k)
    }
    fn traeger(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> E<String> {
        let Some(f) = &t.form else { return offen(t.formgrund.clone()) };
        let (mut q, stoff) = self.stab(t, f)?;
        if f.lage.z[2].abs() > 1e-9 {
            return offen("Der Träger liegt nicht waagerecht.");
        }
        if f.lage.x[2].abs() > GERADE {
            // Die Höhe steht im Profil an erster Stelle.
            match &mut q {
                Querschnitt::Rechteck { breite, tiefe } => std::mem::swap(breite, tiefe),
                Querschnitt::Rund { .. } => {}
                Querschnitt::Profil { .. } => return offen("Das I-Profil liegt auf der Seite."),
            }
        } else if f.lage.y()[2].abs() < GERADE && !matches!(q, Querschnitt::Rund { .. }) {
            return offen("Der Träger ist um seine Achse verdreht.");
        }
        let h = Hoehen::aus(&self.book);
        let (a, b) = (glatter_punkt(plan(f.lage.o)), glatter_punkt(plan(f.ende())));
        let tw = &self.book.tragwerk;
        let an = |p: Pt| tw.stuetze_an(ix, p, stuetze::GLEICH).map(|s| s.id);
        let r = Traeger {
            id: tw.naechster_traeger(),
            ebene: ix,
            a,
            b,
            unter_decke: glatt(h.decke_unten(ix) - f.lage.o[2] - q.tiefe() / 2.),
            typ: stabtyp(stuetze::Art::Traeger, &q, &stoff, t),
            querschnitt: q,
            stoff: stoff.clone(),
            von: an(a),
            bis: an(b),
        };
        if let Err(e) = r.pruefe(&h) {
            return offen(e);
        }
        let gleich = |o: &&Traeger| {
            o.ebene == ix && (o.unter_decke - r.unter_decke).abs() < NAH
                && ((o.a.dist(a) < NAH && o.b.dist(b) < NAH) || (o.a.dist(b) < NAH && o.b.dist(a) < NAH))
        };
        if let Some(o) = tw.traeger.values().find(gleich) {
            return referenz(format!("An dieser Stelle liegt bereits {}.", o.kennung()));
        }
        let k = format!("beam/{}", r.id);
        self.book.tragwerk.traeger.insert(r.id, r);
        self.merken(&k, t, quelle, false, Some(stoff), None);
        Ok(k)
    }

    // Gebäudetechnik

    /// Strang für die Anlage des Bauteils. Eine schon geführte Anlage behält
    /// ihren Strang.
    fn strang(&self, t: &Rohteil) -> R<(Dienst, u16, Anlage)> {
        let a = match t.anlagen.as_slice() {
            [a] => a,
            [] => return Err("Das Bauteil gehört in der Datei zu keiner Anlage.".into()),
            _ => return Err("Das Bauteil gehört in der Datei zu mehreren Anlagen.".into()),
        };
        let gefuehrt = self.book.fachbauteile.anlagen.iter().find(|(_, x)| x.guid == a.guid);
        if let Some((d, g)) = gefuehrt.and_then(|(name, _)| Dienst::aus_name(name)) {
            return Ok((d, g, a.clone()));
        }
        let name = Dienst::aus_name(&a.name);
        let dienst = self
            .zuordnung
            .anlage(&a.name)
            .or(name.map(|v| v.0))
            .or_else(|| a.predefined.as_deref().and_then(Dienst::aus_typ))
            .ok_or_else(|| format!("Anlage „{}“ nennt keine eindeutige Leitungsart.", a.titel()))?;
        let wunsch = name.filter(|v| v.0 == dienst).map(|v| v.1);
        let gruppe = self.book.network.fremd_gruppe_frei(dienst, wunsch).ok_or("Alle Stränge dieser Leitungsart sind belegt.")?;
        Ok((dienst, gruppe, a.clone()))
    }
    fn strecke(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> E<String> {
        let Some(f) = &t.form else { return offen(t.formgrund.clone()) };
        let (d, gruppe, anlage) = self.strang(t).or_else(offen)?;
        if t.klasse[3..] != *d.strecke() {
            return offen(format!("{} passt nicht zur Leitungsart {}.", klassentitel(&t.klasse), d.titel()));
        }
        let mm = leitungsmass(f).or_else(offen)?;
        let boden = Hoehen::aus(&self.book).z(ix);
        let ende = |p: V| (glatter_punkt(plan(p)), glatt(p[2] - boden));
        let v = Verlauf { ebene: ix, enden: [ende(f.lage.o), ende(f.ende())], mm };
        let mut netz = self.book.network.clone();
        let mut hilf = std::mem::take(&mut self.book.fachbauteile.hilfspunkte);
        let vorher = hilf.clone();
        let ergebnis = netz.fremd_strecke(d, gruppe, &self.book, &v, &mut hilf);
        self.netz_uebernehmen(ergebnis, netz, hilf, vorher, (d, gruppe, anlage), t, quelle, false)
    }
    fn geraet(&mut self, t: &Rohteil, ix: usize, quelle: &str) -> E<String> {
        let typ = t.predefined.as_deref();
        if !geraet_bekannt(&t.klasse, typ) {
            return offen(format!("{}: PLAN hat dafür kein eigenes Bauteil.", klassentitel(&t.klasse)));
        }
        let (d, gruppe, anlage) = self.strang(t).or_else(offen)?;
        let boden = Hoehen::aus(&self.book).z(ix);
        let ort = (ix, glatter_punkt(plan(t.lage.o)), glatt(t.lage.o[2] - boden));
        let mut netz = self.book.network.clone();
        let mut hilf = std::mem::take(&mut self.book.fachbauteile.hilfspunkte);
        let vorher = hilf.clone();
        let name = t.name.as_deref().unwrap_or_default();
        let ergebnis = netz.fremd_geraet(d, gruppe, &self.book, (&t.klasse, typ, name), ort, &mut hilf);
        self.netz_uebernehmen(ergebnis, netz, hilf, vorher, (d, gruppe, anlage), t, quelle, true)
    }
    #[allow(clippy::too_many_arguments)]
    fn netz_uebernehmen(
        &mut self,
        ergebnis: R<u32>,
        netz: Network,
        hilf: BTreeSet<u32>,
        vorher: BTreeSet<u32>,
        (d, gruppe, anlage): (Dienst, u16, Anlage),
        t: &Rohteil,
        quelle: &str,
        koerper: bool,
    ) -> E<String> {
        let id = match ergebnis.and_then(|id| netz.validate().map(|()| id)) {
            Ok(id) => id,
            Err(e) => {
                self.book.fachbauteile.hilfspunkte = vorher;
                return offen(e);
            }
        };
        self.book.network = netz;
        self.book.fachbauteile.hilfspunkte = hilf;
        let guid = anlage.guid.clone();
        self.book.fachbauteile.anlagen.insert(Network::fremd_gruppenname(d, gruppe), anlage);
        let k = format!("net/{id}");
        self.merken(&k, t, quelle, koerper, None, Some(guid));
        Ok(k)
    }
}

/// Rundet Rechenreste weg, ohne ein Maß zu verändern.
fn glatt(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    r + 0.
}
fn glatter_punkt(p: Pt) -> Pt {
    Pt::new(glatt(p.x), glatt(p.y))
}

/// Tür oder Fenster aus einer rechteckigen Aussparung.
fn oeffnung(o: &Oeffnung, id: u32, wand: &Item, richtung: V, mitte: V, fuss: f64) -> E<Item> {
    let name = o.teil.name.as_deref().unwrap_or("ohne Namen");
    let [f] = o.fuellungen.as_slice() else {
        return referenz(format!("Öffnung „{name}“ hat nicht genau ein Fenster oder eine Tür."));
    };
    let kind = match f.klasse.as_str() {
        "IFCWINDOW" | "IFCWINDOWSTANDARDCASE" => Kind::Window,
        "IFCDOOR" | "IFCDOORSTANDARDCASE" => Kind::Door,
        k => return referenz(format!("Öffnung „{name}“ enthält {}.", klassentitel(k))),
    };
    let Some(k) = &o.teil.form else {
        return referenz(format!("Öffnung „{name}“: {}", o.teil.formgrund));
    };
    let Profil::Rechteck { x, y } = k.profil else {
        return referenz(format!("Öffnung „{name}“ ist nicht rechteckig."));
    };
    // Die acht Ecken entlang der Wand, quer dazu und in der Höhe.
    let quer = kreuz([0., 0., 1.], richtung);
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (sx, sy, l) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)].into_iter().flat_map(|(a, b)| [(a, b, 0.), (a, b, k.laenge)]) {
        let p = k.lage.punkt([sx * x / 2., sy * y / 2., l]);
        let r = weiter(p, mitte, -1.);
        for (i, v) in [skalar(r, richtung), skalar(r, quer), p[2] - fuss].into_iter().enumerate() {
            (lo[i], hi[i]) = (lo[i].min(v), hi[i].max(v));
        }
    }
    let raum: f64 = (0..3).map(|i| hi[i] - lo[i]).product();
    if (raum - x * y * k.laenge).abs() > 1e-6 * raum.max(1.) {
        return referenz(format!("Öffnung „{name}“ liegt schräg zur Wand."));
    }
    let halb = wand.thick / 2.;
    if lo[1] > -halb + NAH || hi[1] < halb - NAH {
        return referenz(format!("Öffnung „{name}“ geht nicht durch die ganze Wand."));
    }
    if lo[2] < -NAH {
        return referenz(format!("Öffnung „{name}“ reicht unter den Wandfuß."));
    }
    let u = (wand.b - wand.a) * (1. / wand.a.dist(wand.b));
    let m = (wand.a + wand.b) * 0.5;
    Ok(Item {
        id,
        kind,
        a: m + u * lo[0],
        b: m + u * hi[0],
        thick: wand.thick,
        height: glatt(hi[2] - lo[2]),
        sill: glatt(lo[2]).max(0.),
        host: wand.id,
        ..Item::default()
    })
}

/// Schlüssel einer PLAN-Schicht aus Kategorie oder genauem Namen.
fn schichtcode(l: &Lagenstoff) -> Option<&'static str> {
    const FEST: [&str; 4] = ["EXTERIOR_RENDER", "INTERIOR_PLASTER", "MINERAL_WOOL", "WOOD_FIBRE"];
    let codes = || FEST.into_iter().chain(System::ALL.map(System::code));
    for k in [&l.schichtkategorie, &l.kategorie] {
        if let Some(c) = codes().find(|c| c.eq_ignore_ascii_case(k.trim())) {
            return Some(c);
        }
    }
    let name = l.name.trim();
    if let Some(s) = System::ALL.into_iter().find(|s| s.name() == name) {
        return Some(s.code());
    }
    let rollen: BTreeSet<&str> = stuetze::baustoffrollen().filter(|(n, _)| *n == name).map(|(_, r)| r).collect();
    match rollen.into_iter().collect::<Vec<_>>().as_slice() {
        [r] => codes().find(|c| c == r),
        _ => None,
    }
}
/// Schichtaufbau von PLAN, die Schlüssel je Lage und ob die Datei von außen
/// nach innen zählt.
fn schichten(lagen: &[Lagenstoff]) -> Option<(Spec, Vec<&'static str>, bool)> {
    let codes: Vec<&'static str> = lagen.iter().map(schichtcode).collect::<Option<_>>()?;
    let mm: Vec<f32> = lagen.iter().map(|l| l.dicke.map(|d| ((d * 1e5).round() / 100.) as f32)).collect::<Option<_>>()?;
    let kern = |c: &str| System::ALL.into_iter().find(|s| s.code() == c);
    let putz = |c: &str| matches!(c, "EXTERIOR_RENDER" | "INTERIOR_PLASTER");
    let mut s = Spec::default();
    let vorwaerts = match codes.as_slice() {
        [a, k, i] if putz(a) && a == i && mm[0] == mm[2] => {
            s.assign_material(kern(k).filter(|k| k.innenwand())?);
            s.set_partition(true);
            (s.outside, s.core, s.inside) = (mm[0], mm[1], mm[2]);
            true
        }
        [a, _, _, i] if a != i && putz(a) && putz(i) => {
            let v = *a == "EXTERIOR_RENDER";
            let (d, k) = if v { (1, 2) } else { (2, 1) };
            s.wood = match codes[d] {
                "WOOD_FIBRE" => true,
                "MINERAL_WOOL" => false,
                _ => return None,
            };
            s.assign_material(kern(codes[k])?);
            let (aussen, innen) = if v { (mm[0], mm[3]) } else { (mm[3], mm[0]) };
            (s.outside, s.insulation, s.core, s.inside) = (aussen, mm[d], mm[k], innen);
            let grenze = s.total() - s.frame - 10.;
            if grenze < 20. {
                return None;
            }
            s.recess = (s.outside + s.insulation - 15.).clamp(20., grenze);
            v
        }
        _ => return None,
    };
    s.range().ok()?;
    let summe: f64 = lagen.iter().filter_map(|l| l.dicke).sum();
    ((s.total() as f64 / 1000. - summe).abs() < GENAU).then_some((s, codes, vorwaerts))
}
/// Trägt eine Schicht Angaben, die PLAN nicht führt?
fn schicht_mit_zusatz(a: &Ausschnitt) -> bool {
    let lagen = a.zeilen.iter().filter_map(|z| satz(z)).filter(|s| s.klasse == "IFCMATERIALLAYER");
    lagen.into_iter().any(|s| s.arg(2) == ".T." || s.arg(4) != "$" || s.arg(6) != "$")
}

/// Baustoff eines Stabs, nur bei genau einem passenden Namen.
fn tragstoff(name: &str) -> Option<String> {
    if matches!(name, "S235" | "S235JR" | "S235J0" | "S235J2" | "Baustahl S235") {
        return Some(stuetze::STAHL.into());
    }
    let mut treffer = stuetze::tragstoffe().into_iter().filter(|s| s.name == name);
    match (treffer.next(), treffer.next()) {
        (Some(s), None) => Some(s.schluessel),
        _ => None,
    }
}
fn querschnitt(f: &Koerper) -> R<Querschnitt> {
    let titel = if f.name.is_empty() { f.profil.text() } else { format!("„{}“ ({})", f.name, f.profil.text()) };
    match f.profil {
        Profil::Rechteck { x, y } => Ok(Querschnitt::Rechteck { breite: glatt(x), tiefe: glatt(y) }),
        Profil::Kreis { d } => Ok(Querschnitt::Rund { durchmesser: glatt(d) }),
        Profil::Rohr { .. } => Err(format!("Hohlprofil {titel} führt PLAN nicht als Stabquerschnitt.")),
        Profil::DoppelT { breite, hoehe, steg, flansch, .. } => {
            let soll = [hoehe, breite, steg, flansch];
            let alle = [Profilreihe::Hea, Profilreihe::Heb].into_iter().flat_map(|reihe| {
                stuetze::PROFILGROESSEN.into_iter().map(move |nenn| Querschnitt::Profil { reihe, nenn })
            });
            alle.into_iter()
                .find(|q| q.profil().is_some_and(|m| m.iter().zip(soll).all(|(a, b)| (a - b).abs() < GENAU)))
                .ok_or_else(|| format!("Profil {titel} ist in PLAN nicht hinterlegt."))
        }
    }
}
/// Passender Typ aus der Liste, sonst die Bezeichnung der Datei.
fn stabtyp(art: stuetze::Art, q: &Querschnitt, stoff: &str, t: &Rohteil) -> String {
    if let Some(v) = stuetze::typen_fuer(art).find(|v| v.querschnitt == *q && v.stoff == stoff) {
        return v.id.into();
    }
    let name = t.objekttyp.as_deref().or(t.typ.as_ref().map(|v| v.name.as_str())).unwrap_or_default();
    let name: String = name.trim().chars().take(64).collect();
    // Eine Bezeichnung aus unserer Typliste stünde für einen anderen Querschnitt.
    if name.is_empty() || stuetze::typ(&name).is_some() { "IFC".into() } else { name }
}
/// Breite und Höhe einer Strecke in Millimetern, wie PLAN sie ausrichtet.
fn leitungsmass(f: &Koerper) -> R<[f64; 2]> {
    let mm = |v: f64| glatt(v * 1000.);
    let (x, y) = match f.profil {
        Profil::Kreis { d } | Profil::Rohr { d, .. } => return Ok([mm(d); 2]),
        Profil::Rechteck { x, y } => (mm(x), mm(y)),
        Profil::DoppelT { .. } => return Err("Ein I-Profil ist kein Leitungsquerschnitt.".into()),
    };
    let senkrecht = f.lage.z[2].abs() > GERADE;
    let achse = |v: V| if senkrecht { v[1].abs() < 1e-9 } else { v[2].abs() < 1e-9 };
    if achse(f.lage.x) {
        Ok([x, y])
    } else if achse(f.lage.y()) {
        Ok([y, x])
    } else {
        Err("Der Querschnitt ist um die Leitungsachse verdreht.".into())
    }
}
