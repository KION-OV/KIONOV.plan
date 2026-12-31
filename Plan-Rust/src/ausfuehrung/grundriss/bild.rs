//! Was im Grundriss geschnitten, zu sehen oder darüber liegt: Wände mit
//! Schraffur, Öffnungen, Umbau, Treppen, Stützen, Unterzüge und Lufträume.
use super::ketten::{enthaelt, links, Koerper, Platz};
use super::*;
use crate::ausbau::geometrie::{abziehen, aus_kontur, dreiecke, inhalt, schneiden, Flaeche};
use crate::ausfuehrung::rohbau::{dot, sammeln, Rohwand};
use crate::kern::Item;
use crate::stuetze::{stoff, Hoehen};
use crate::treppe::Stair;

/// Höhe der Schnittebene über Oberkante Fertigfußboden.
pub(super) const SCHNITTEBENE: f64 = crate::fassade::ansicht::SCHNITTHOEHE;
/// Bestand. Hell genug für die Schraffur und auch in Graustufen zu erkennen.
const BESTAND: u32 = 0xe2e5e7;
/// Kleinere Unterschiede zwischen Bestand und Entwurf sind Rundung, in m².
const SPLITTER: f64 = 0.002;

fn ringe(f: &[Vec<Vec<[f64; 2]>>]) -> impl Iterator<Item = Vec<Pt>> + '_ {
    f.iter().flatten().map(|r| r.iter().map(|p| Pt::new(p[0], p[1])).collect())
}
fn rechteck(lo: Pt, hi: Pt) -> Vec<Pt> {
    vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]
}
fn mitte(k: &[Pt]) -> Pt {
    k.iter().fold(Pt::default(), |a, b| a + *b) * (k.len().max(1) as f64).recip()
}

/// Legendenfeld für 0 Bestand, 1 Neubau, 2 Abbruch.
pub(super) fn umbaumuster(d: &mut Drawing, ring: &[Pos2], art: usize, massstab: u32) {
    if art == 0 {
        d.path(ring.to_vec(), BESTAND, 0.);
    }
    let strich = if art == 2 { Strichart::Verdeckt } else { Strichart::Voll };
    stift::umriss(d, ring, strich, Stift::Schnitt.mm(massstab), TINTE);
    if art == 2 {
        let fein = Stift::Mass.mm(massstab);
        d.line(ring[0], ring[2], fein, TINTE);
        d.line(ring[1], ring[3], fein, TINTE);
    }
}

impl Feder<'_> {
    fn papier(&self, ring: &[Pt]) -> Vec<Pos2> {
        ring.iter().map(|p| self.at(*p)).collect()
    }
    /// Fläche mit Löchern ohne Rand.
    fn flaeche(&mut self, f: &Flaeche, farbe: u32) {
        for t in dreiecke(f) {
            let t = self.papier(&t);
            self.d.path(t, farbe, 0.);
        }
    }
    /// Schraffur je zusammenhängendem Stück. In die Legende kommt nur, was
    /// auch zu sehen ist.
    fn schraffur(&mut self, f: &Flaeche, stoff: Option<Baustoff>, laengs: Pt) {
        let u = self.richtung(laengs);
        for stueck in f {
            let ringe: Vec<Vec<Pos2>> = ringe(std::slice::from_ref(stueck)).map(|r| self.papier(&r)).collect();
            let vorher = self.d.marks.len();
            schraffur::fuellen(&mut self.d, &self.stil, &ringe, stoff, u);
            if self.d.marks.len() > vorher {
                self.stoffe.extend(stoff);
            }
        }
    }
    fn raender(&mut self, f: &Flaeche, art: Strichart, s: Stift) {
        for r in ringe(f).collect::<Vec<_>>() {
            self.ring(&r, art, s, TINTE);
        }
    }

    // ---- Umbau ----

    /// Bestand grau, Abbruch gestrichelt mit Kreuz. Nur mit festgehaltenem
    /// Bestand.
    pub(super) fn umbau_hinterlegen(&mut self, neu: &Rohbau) {
        let Some(v) = crate::phasen::vergleich::lesen(self.doc, self.book) else { return };
        let Some(alt) = v.geschosse.iter().find(|g| g.ix == Some(self.ix)) else {
            // Ein aufgestocktes Geschoss ist ganz neu.
            self.umbau[1] = !neu.waende.is_empty();
            return;
        };
        let ganz = |r: &Rohbau| {
            let teile = r.waende.iter().flat_map(|w| w.schichten.iter().map(|s| &s.flaeche).chain([&w.kern]));
            sammeln(teile)
        };
        let gross = |f: Flaeche| -> Flaeche { f.into_iter().filter(|s| inhalt(&vec![s.clone()]) > SPLITTER).collect() };
        let (alt, neu) = (ganz(&Rohbau::lesen(&alt.doc, self.book)), ganz(neu));
        let bestand = gross(schneiden(&alt, &neu));
        let abbruch = gross(abziehen(&alt, &neu));
        self.umbau = [!bestand.is_empty(), !gross(abziehen(&neu, &alt)).is_empty(), !abbruch.is_empty()];
        self.flaeche(&bestand, BESTAND);
        self.raender(&abbruch, Strichart::Verdeckt, Stift::Ansicht);
        // Das eigene Zeichen für den Abbruch erklärt die Legende.
        self.linien.remove(&Linie::Verdeckt);
        for s in &abbruch {
            let k: Vec<Pt> = s.first().into_iter().flatten().map(|p| Pt::new(p[0], p[1])).collect();
            let r = Rect::from_points(&self.papier(&k)).shrink(0.4);
            // Bei einem langen Stück wiederholt sich das Kreuz.
            let n = (r.width().max(r.height()) / r.width().min(r.height()).max(6.)).round().clamp(1., 12.);
            let schritt = if r.width() > r.height() { vec2(r.width() / n, 0.) } else { vec2(0., r.height() / n) };
            let feld = if schritt.x > 0. { vec2(schritt.x, r.height()) } else { vec2(r.width(), schritt.y) };
            let fein = self.stift(Stift::Mass);
            let innen = |p: Pos2| enthaelt(&k, self.modell(p));
            let mut kreuze = Vec::new();
            for i in 0..n as usize {
                let f = Rect::from_min_size(r.min + schritt * i as f32, feld);
                if innen(f.center()) {
                    kreuze.extend([[f.left_top(), f.right_bottom()], [f.right_top(), f.left_bottom()]]);
                }
            }
            for [a, b] in kreuze {
                self.d.line(a, b, fein, TINTE);
            }
        }
    }
    fn modell(&self, p: Pos2) -> Pt {
        let m = f64::from(self.stil.massstab) / 1000.;
        Pt::new(f64::from(p.x - self.null.x) * m, f64::from(p.y - self.null.y) * m)
    }

    // ---- Wände ----

    pub(super) fn waende(&mut self, r: &Rohbau) {
        // Putz und Dämmung zuerst, der Rohbau liegt mit kräftigem Rand darüber.
        let mut lagen = BTreeMap::<Option<Baustoff>, Vec<&Flaeche>>::new();
        for w in &r.waende {
            for s in &w.schichten {
                self.schraffur(&s.flaeche, s.stoff, w.u);
                lagen.entry(s.stoff).or_default().push(&s.flaeche);
            }
        }
        for f in lagen.into_values() {
            self.raender(&sammeln(f.into_iter()), Strichart::Voll, Stift::Mass);
        }
        for w in r.waende.iter().filter(|w| w.glas) {
            self.schraffur(&w.kern, Some(Baustoff::Glas), w.u);
            self.raender(&w.kern, Strichart::Voll, Stift::Schnitt);
        }
        let gerichtet =
            |s: &Option<Baustoff>| matches!(s, Some(Baustoff::HolzQuer | Baustoff::HolzLaengs | Baustoff::Staenderwerk | Baustoff::Verbund));
        for w in r.waende.iter().filter(|w| !w.glas && gerichtet(&w.stoff)) {
            self.schraffur(&w.kern, w.stoff, w.u);
        }
        for (stoff, f) in r.je_stoff() {
            if !gerichtet(&stoff) {
                self.schraffur(&f, stoff, Pt::new(1., 0.));
            }
            self.raender(&f, Strichart::Voll, if stoff.is_none_or(Baustoff::tragend) { Stift::Tragend } else { Stift::Schnitt });
        }
    }

    // ---- Öffnungen ----

    pub(super) fn oeffnungen_zeichnen(&mut self, r: &Rohbau, alle: &[Oeffnung]) {
        for o in alle {
            let (Some(i), Some(w)) = (self.plan.items.iter().find(|i| i.id == o.id), r.wand(o.wand)) else { continue };
            let u = (o.b - o.a) * o.a.dist(o.b).max(1e-9).recip();
            let n = links(u) * (w.dicke * 0.5);
            // Kanten der Brüstung liegen unter, der Sturz einer Tür über dem
            // Schnitt. Eine hohe Brüstung lässt den Schnitt durch die Wand gehen.
            let art = if !o.fenster || o.bruestung > SCHNITTEBENE { Strichart::Darueber } else { Strichart::Voll };
            for q in [n, n * -1.] {
                self.linie(o.a + q, o.b + q, art, Stift::Mass, TINTE);
            }
            if o.fenster {
                self.fenster(i, o, w, u);
            } else {
                self.tuer(i, o, u);
            }
            let mut feld = Rect::from_points(&self.papier(&[o.a - n, o.a + n, o.b - n, o.b + n]));
            if !o.fenster {
                let blatt = links(u) * (o.a.dist(o.b) * i.swing());
                feld = feld.union(Rect::from_points(&self.papier(&[o.a + blatt, o.b + blatt])));
            }
            self.belegt.push(feld.expand(0.4));
        }
    }
    fn fenster(&mut self, i: &Item, o: &Oeffnung, w: &Rohwand, u: Pt) {
        let art = if o.bruestung > SCHNITTEBENE { Strichart::Darueber } else { Strichart::Voll };
        let wand = self.plan.items.iter().find(|x| x.id == w.id);
        let rahmen = wand.and_then(|x| crate::schichten::rahmen_an(x, self.book, i)).and_then(|f| Some((f.halb, f.mitte, f.fuge, f.division?)));
        // Vom Anfang der Wand gesehen kann die Öffnung andersherum liegen.
        let dreht = w.a.dist(o.a) > w.a.dist(o.b);
        let v = links(u);
        let Some((halb, lage, fuge, q)) = rahmen else {
            let g = v * (w.dicke * 0.21);
            self.ring(&[o.a - g, o.b - g, o.b + g, o.a + g], art, Stift::Ansicht, TINTE);
            self.linie(o.a, o.b, art, Stift::Fein, TINTE);
            return;
        };
        let g = v * halb;
        let null = o.a + v * (if dreht { -lage } else { lage }) + u * fuge;
        let at = |x: f64| null + u * x;
        let ganz = q.frame_width();
        self.ring(&[at(0.) - g, at(ganz) - g, at(ganz) + g, at(0.) + g], art, Stift::Ansicht, TINTE);
        self.linie(at(0.), at(ganz), art, Stift::Fein, TINTE);
        if art == Strichart::Voll {
            let post = q.start(dreht);
            for (x, y) in [(0., q.rim), (post - q.post * 0.5, post + q.post * 0.5), (ganz - q.rim, ganz)] {
                let p = self.papier(&[at(x) - g, at(y) - g, at(y) + g, at(x) + g]);
                self.d.path(p, TINTE, 0.);
            }
        }
    }
    fn tuer(&mut self, i: &Item, o: &Oeffnung, u: Pt) {
        let blatt = links(u) * (o.a.dist(o.b) * i.swing());
        self.linie(o.a, o.a + blatt, Strichart::Voll, Stift::Schnitt, TINTE);
        let bogen: Vec<Pos2> = (0..=32)
            .map(|j| {
                let (s, c) = (std::f64::consts::FRAC_PI_2 * f64::from(j) / 32.).sin_cos();
                self.at(o.a + (o.b - o.a) * c + blatt * s)
            })
            .collect();
        let fein = self.stift(Stift::Fein);
        self.d.path(bogen, TINTE, fein);
    }

    // ---- Übrige Bauteile ----

    /// Bauteile der Fachmodule in ihrer eigenen Darstellung.
    pub(super) fn nachbarn(&mut self) {
        let (null, je_m) = (self.null, 1000. / f64::from(self.stil.massstab));
        let at = move |p: Pt| pos2((f64::from(null.x) + p.x * je_m) as f32, (f64::from(null.y) + p.y * je_m) as f32);
        let (doc, book, ix, mm) = (self.doc, self.book, self.ix, je_m as f32);
        let hallen = crate::halle::drucken(&mut self.d, (doc, book), ix, mm, at);
        self.belegt.extend(hallen);
        crate::erschliessung::drucken(&mut self.d, book.house.as_ref().map_or(doc,|h| h.doc(doc,ix)), book, ix, mm, &mut self.belegt, at);
        crate::vorbau::drucken(&mut self.d, doc, book, ix, mm, at);
        crate::balkon::drucken(&mut self.d, doc, book, ix, mm, &mut self.belegt, at);
        crate::keller::drucken(&mut self.d, doc, book, ix, mm, &mut self.belegt, at);
        crate::schornstein::drucken(&mut self.d, doc, book, ix, mm, &mut self.belegt, at);
        for b in crate::fassade::ansicht::grundriss(doc, book, ix) {
            if b.profil {
                let p = self.papier(&b.ecken);
                self.d.path(p, TINTE, 0.);
            } else {
                self.ring(&b.ecken, Strichart::Voll, Stift::Ansicht, TINTE);
            }
        }
        for i in self.plan.items.iter() {
            match i.kind {
                Kind::Line => self.linie(i.a, i.b, Strichart::Voll, Stift::Ansicht, TINTE),
                Kind::Circle => {
                    let (c, r, w) = (self.at(i.a), self.stil.mm(i.a.dist(i.b)), self.stift(Stift::Ansicht));
                    self.d.circle(c, r, TINTE, w);
                }
                _ => {}
            }
        }
    }

    pub(super) fn treppen(&mut self) {
        let Some(h) = &self.book.house else { return };
        // Zuerst die Läufe, die hier ankommen, dann die abgehenden.
        let ankunft: Vec<&Stair> = h.stairs.iter().filter(|s| s.lower + 1 == self.ix).collect();
        let abgang: Vec<&Stair> = h.stairs.iter().filter(|s| s.lower == self.ix).collect();
        let hoch = |s: &Stair, j: usize| (j + 1) as f64 * s.rise(h);
        // Auftritte unter der Schnittebene verdecken alles darunter.
        let geschnitten: Vec<Vec<Pt>> = abgang
            .iter()
            .flat_map(|s| s.stufen().into_iter().enumerate().filter(|(j, _)| hoch(s, *j) <= SCHNITTEBENE).map(|(_, x)| x.ecken).collect::<Vec<_>>())
            .collect();
        let verdeckt = |k: &[Pt]| geschnitten.iter().any(|g| enthaelt(g, mitte(k)));
        let mut sichtbar: Vec<Vec<Pt>> = Vec::new();
        for s in &ankunft {
            let stufen: Vec<Vec<Pt>> = s.stufen().into_iter().skip(s.covered).map(|x| x.ecken).filter(|k| !verdeckt(k)).collect();
            self.kanten(&stufen, Strichart::Voll, Stift::Ansicht);
            sichtbar.extend(stufen);
            let (lo, hi) = s.hole();
            self.ring(&rechteck(lo, hi), Strichart::Voll, Stift::Schnitt, TINTE);
            let feld = Rect::from_points(&self.papier(&[lo, hi]));
            self.belegt.push(feld);
        }
        for s in &abgang {
            let (unten, oben): (Vec<_>, Vec<_>) =
                s.stufen().into_iter().enumerate().map(|(j, x)| (hoch(s, j) <= SCHNITTEBENE, x.ecken)).partition(|x| x.0);
            let unten: Vec<_> = unten.into_iter().map(|x| x.1).collect();
            let oben: Vec<_> = oben.into_iter().map(|x| x.1).filter(|k| !sichtbar.iter().any(|g| enthaelt(g, mitte(k)))).collect();
            self.kanten(&oben, Strichart::Darueber, Stift::Mass);
            self.kanten(&unten, Strichart::Voll, Stift::Ansicht);
            let (lo, hi) = s.bounds();
            let feld = Rect::from_points(&self.papier(&[lo, hi]));
            self.belegt.push(feld);
        }
        for s in ankunft.iter().filter(|s| !abgang.iter().any(|a| a.start.dist(s.start) < 0.05 && a.end.dist(s.end) < 0.05)) {
            self.lauflinie(s, s.covered, false);
        }
        for s in abgang {
            self.lauflinie(s, 0, true);
        }
    }
    /// Gemeinsame Kanten zweier Stufen nur einmal, sonst schließt eine
    /// gestrichelte Linie die Lücken der anderen.
    fn kanten(&mut self, stufen: &[Vec<Pt>], art: Strichart, s: Stift) {
        let mut schon = BTreeSet::new();
        for k in stufen {
            for i in 0..k.len() {
                let (a, b) = (k[i], k[(i + 1) % k.len()]);
                let key = |p: Pt| ((p.x * 1000.).round() as i64, (p.y * 1000.).round() as i64);
                let (x, y) = (key(a), key(b));
                if x != y && schon.insert((x.min(y), x.max(y))) {
                    self.linie(a, b, art, s, TINTE);
                }
            }
        }
    }
    /// Pfeil in Laufrichtung aufwärts mit Steigungsverhältnis.
    fn lauflinie(&mut self, s: &Stair, ab: usize, abgang: bool) {
        let Some(h) = &self.book.house else { return };
        let mut p: Vec<Pt> = if s.gerade() { vec![s.at(ab)] } else { (ab..s.rises.saturating_sub(1)).map(|j| s.at(j)).collect() };
        p.push(s.end);
        p.dedup_by(|a, b| a.dist(*b) < 0.001);
        if p.len() < 2 {
            return;
        }
        let zug = self.papier(&p);
        let w = self.stift(Stift::Mass);
        stift::zug(&mut self.d, &zug, Strichart::Voll, w, TINTE);
        self.d.circle(zug[0], 0.7, TINTE, 0.);
        let (vor, spitze) = (zug[zug.len() - 2], zug[zug.len() - 1]);
        let u = (spitze - vor).normalized();
        let v = vec2(-u.y, u.x);
        self.d.path([spitze, spitze - u * 2.4 + v * 0.8, spitze - u * 2.4 - v * 0.8], TINTE, 0.);
        // In derselben Einheit wie die Maße.
        let (faktor, stellen) = if self.stil.schreibweise == Schreibweise::Millimeter { (1000., 0) } else { (100., 1) };
        let zahl = |m: f64| crate::planbuch::blattarten::zahl(m * faktor, stellen, self.stil.zahlen);
        let mut t = format!("{} Stg {} / {}", s.rises, zahl(s.rise(h)), zahl(s.going()));
        if !abgang {
            t = format!("ab {} · {t}", self.book.level_name(s.lower));
        }
        let r = stift::lesbar(self.richtung(s.axis()));
        let anker = self.at((s.at(ab) + s.at((ab + s.rises) / 2)) * 0.5);
        let art = if abgang { "auf" } else { "an" };
        let key = s.kennung().schluessel();
        self.text(anker + stift::oben(r) * 2.2, t, r.angle(), format!("treppe:{key}:{art}"), anker);
        // Freies Maß unter der Decke, sofern die Öffnung den Lauf nicht ganz
        // freigibt.
        if abgang && s.covered > 0 {
            let t = format!("Durchgangshöhe {}", mass::klartext(mass::mm(s.air(h)), &self.stil));
            self.text(anker - stift::oben(r) * 2.2, t, r.angle(), format!("treppe:{key}:durchgang"), anker);
        }
    }

    /// Bereiche ohne Boden und Teilgeschosse.
    pub(super) fn luftraeume(&mut self) {
        let ix = self.ix;
        for b in self.book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ix)) {
            self.ring(&b.kontur, Strichart::Voll, Stift::Ansicht, TINTE);
            if let [a, b, c, d] = b.kontur[..] {
                self.linie(a, c, Strichart::Voll, Stift::Fein, TINTE);
                self.linie(b, d, Strichart::Voll, Stift::Fein, TINTE);
            }
            let anker = self.at(mitte(&b.kontur));
            // Im Schacht ist wenig Platz: Das Kürzel erklärt die Legende.
            let text = if b.art == crate::teilgeschoss::Art::Schacht {
                self.kuerzel.insert(b.art.kurz().into(), b.art.label().into());
                b.kennung()
            } else {
                b.oeffnung()
            };
            self.text(anker, text, 0., format!("bereich:{}", b.id), anker);
        }
        let null = self.fussboden();
        for t in self.book.teilebenen.teile_auf(ix) {
            self.ring(&t.kontur, Strichart::Voll, Stift::Ansicht, TINTE);
            let anker = self.at(mitte(&t.kontur));
            let k = self.kurz(Angabe::Fertigboden);
            let text = format!("{} · {k} {}", t.titel(), hoehe::text(null + t.versatz, &self.stil));
            self.text(anker, text, 0., format!("teilgeschoss:{}", t.id), anker);
        }
    }
    /// Oberkante Fertigfußboden des Geschosses über ±0,00.
    pub(super) fn fussboden(&self) -> f64 {
        self.book.house.as_ref().map_or(0., |h| h.z(self.ix))
    }

    pub(super) fn tragwerk(&mut self) {
        let (h, ix) = (Hoehen::aus(self.book), self.ix);
        for s in self.book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
            let k = s.kontur();
            let name = stoff(&s.stoff).map(|x| x.name).unwrap_or_default();
            // Eine Stütze ist quer zur Faser geschnitten.
            let art = match Baustoff::aus_name(&name) {
                Some(Baustoff::HolzLaengs) => Some(Baustoff::HolzQuer),
                x => x,
            };
            let f = aus_kontur(&k);
            self.flaeche(&f, PAPIER);
            self.schraffur(&f, art, Pt::new(1., 0.));
            self.ring(&k, Strichart::Voll, Stift::Tragend, TINTE);
            let r = Rect::from_points(&self.papier(&k));
            self.belegt.push(r);
            let mut t = format!("{} · {}", s.kennung(), s.querschnitt.text());
            if art.is_none() {
                t.push_str(" · Baustoff offen");
                self.fehlt(Befundart::Baustoff, format!("{}: Der Baustoff „{name}“ hat keine Schraffur.", s.kennung()), Some(s.fuss), None);
            }
            let anker = r.center();
            self.text(pos2(anker.x, r.top() - 2.), t, 0., format!("stuetze:{}", s.id), anker);
        }
        for t in self.book.tragwerk.traeger.values().filter(|t| t.ebene == ix) {
            let k = t.kontur();
            self.ring(&k, Strichart::Darueber, Stift::Ansicht, TINTE);
            let (unten, _) = t.z(&h);
            let uk = self.kurz(Angabe::UnterzugUnten);
            // Türen heißen ebenfalls T-01, darum steht „Unterzug“ davor.
            let text = format!("Unterzug {} · {} · {uk} {}", t.kennung(), t.querschnitt.text(), hoehe::text(unten, &self.stil));
            let u = stift::lesbar(self.richtung(t.b - t.a).normalized());
            let anker = self.at((t.a + t.b) * 0.5);
            let ort = anker + stift::oben(u) * (self.stil.mm(t.querschnitt.breite() * 0.5) + 2.);
            let breit = width(&text, ANGABE, false);
            self.text(ort, text, u.angle(), format!("unterzug:{}", t.id), anker);
            self.d.gleiten(u, self.stil.mm(t.laenge()), breit);
        }
    }

    /// Durchbrüche und Rohrdurchführungen des Geschosses. Grundriss, Schalplan
    /// und Aussparungsplan lesen dieselbe Liste.
    pub(super) fn aussparungen(&mut self) {
        for a in crate::ausfuehrung::rohbauplan::aussparungen(self.doc, self.book).im_geschoss(self.ix) {
            let fest = a.stand.fest();
            let art = if fest { Strichart::Voll } else { Strichart::Verdeckt };
            self.linien.insert(if fest { Linie::Aussparung } else { Linie::AussparungOffen });
            let (ring, w) = (self.papier(&a.umriss), self.stift(Stift::Schnitt));
            stift::umriss(&mut self.d, &ring, art, w, TINTE);
            if let (None, [p, q, r, s]) = (a.rund, &ring[..]) {
                let fein = self.stift(Stift::Mass);
                strecke(&mut self.d, *p, *r, art, fein, TINTE);
                strecke(&mut self.d, *q, *s, art, fein, TINTE);
            }
            self.belegt.push(Rect::from_points(&ring).expand(0.4));
            let stil = self.stil;
            let mass = |m: f64| mass::klartext(mass::mm(m), &stil);
            let groesse = match a.rund {
                Some(d) => format!("Ø {}", mass(d)),
                None => format!("{} × {}", mass(a.breite), mass(a.hoehe)),
            };
            // Kurze Zeilen passen neben den Durchbruch, eine lange läuft in die Wände.
            let mut zeilen = vec![format!("{} · {groesse}", a.nr)];
            // Ohne Höhe über der Rohdecke liegt die Aussparung in einer Decke.
            zeilen.push(match a.ueber_rohdecke.map(mass) {
                Some(z) => format!("UK {z} über {}", self.kurz(Angabe::Rohdecke)),
                None => a.bauteil_name.clone(),
            });
            if !fest {
                zeilen.push(a.stand.titel());
                self.fehlt(Befundart::Angabe, format!("{}: {}.", a.nr, a.stand.titel()), Some(a.mitte), None);
            }
            let anker = self.at(a.mitte);
            let von = self.d.marks.len();
            let oben = Rect::from_points(&ring).top() - 2. - 3.3 * (zeilen.len() - 1) as f32;
            for (i, t) in zeilen.into_iter().enumerate() {
                schrift(&mut self.d, pos2(anker.x, oben + 3.3 * i as f32), t, ANGABE, i == 0, 0.);
            }
            mass::benannt(&mut self.d, von, format!("aussparung:{}", a.nr), anker);
        }
    }

    /// Was zwischen und vor den Wänden einzumessen ist.
    pub(super) fn koerper(&self, achsen: [Pt; 2]) -> Vec<Koerper> {
        let ix = self.ix;
        let mut out = Vec::new();
        let mut dazu = |name: String, schluessel: String, id: u32, kontur: Vec<Pt>, richtungen: [bool; 2]| {
            out.push(Koerper { name, schluessel, id, kontur, richtungen });
        };
        for s in self.book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
            dazu(format!("Stütze {}", s.kennung()), format!("stuetze:{}", s.id), s.id, s.kontur(), [true; 2]);
        }
        for s in self.book.house.iter().flat_map(|h| &h.stairs) {
            let (k, wort) = (s.kennung(), s.kennung().wort());
            if s.lower == ix {
                let (lo, hi) = s.bounds();
                dazu(wort, format!("treppe:{}", k.schluessel()), 0, rechteck(lo, hi), [true; 2]);
            } else if s.lower + 1 == ix {
                let (lo, hi) = s.hole();
                dazu(format!("Deckenöffnung {wort}"), format!("loch:{}", k.schluessel()), 0, rechteck(lo, hi), [true; 2]);
            }
        }
        for t in self.book.tragwerk.traeger.values().filter(|t| t.ebene == ix) {
            let u = (t.b - t.a) * t.laenge().max(1e-9).recip();
            let quer = achsen.map(|a| dot(u, a).abs() < 0.7);
            dazu(format!("Unterzug {}", t.kennung()), format!("unterzug:{}", t.id), t.id, t.kontur(), quer);
        }
        for b in self.book.balkone.auf(ix) {
            dazu(b.titel(), format!("balkon:{}", b.id), 0, b.angabe.umriss.clone(), [true; 2]);
        }
        if !self.book.vorbauten.is_empty() {
            for s in crate::vorbau::auswerten(self.doc, self.book).iter().filter(|s| s.ebene == Some(ix) && s.gueltig()) {
                dazu(s.name.clone(), format!("vorbau:{}", s.id), 0, s.umriss.clone(), [true; 2]);
            }
        }
        for b in self.book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ix)) {
            dazu(b.oeffnung(), format!("bereich:{}", b.id), b.id, b.kontur.clone(), [true; 2]);
        }
        out
    }

    // ---- Schilder ----

    /// Nummer und Brüstung oder Sturz je Öffnung. Liefert die geschriebene
    /// Brüstung in Metern.
    pub(super) fn oeffnungsschilder(&mut self, r: &Rohbau, alle: &[Oeffnung], plan: &ketten::Ergebnis) -> Vec<(u32, Option<f64>)> {
        let mut out = Vec::new();
        for o in alle {
            let u = (o.b - o.a) * o.a.dist(o.b).max(1e-9).recip();
            let v = links(u);
            let halb = r.wand(o.wand).map_or(0.1, |w| w.dicke * 0.5);
            // Außen vor die Fassade, innen auf die Seite ohne Maßkette.
            let im_raum = |s: f64| plan.raeume.iter().any(|k| enthaelt(k, o.mitte() + v * (s * (halb + 0.05))));
            let kette = plan.ketten.iter().filter(|k| k.hoehen.iter().any(|h| h.id == o.id)).find_map(|k| match k.platz {
                Platz::Fest(q) => Some((k.ort(0., q) - o.mitte(), ketten::links(k.r))),
                _ => None,
            });
            let seite = match (im_raum(1.), im_raum(-1.)) {
                (true, false) => -1.,
                (false, true) => 1.,
                _ => kette.map_or(1., |(w, n)| if dot(w, n) * dot(n, v) > 0. { -1. } else { 1. }),
            };
            let anker = self.at(o.mitte());
            let raus = self.richtung(v) * seite as f32;
            let lies = stift::lesbar(self.richtung(u));
            let winkel = lies.angle();
            let nah = self.stil.mm(halb) + 2.2;
            // Die Nummer steht immer über der Angabe.
            let oben = raus.dot(stift::oben(lies)) > 0.;
            let (nummer, zusatz) = if oben { (nah + 3.3, nah) } else { (nah, nah + 3.3) };
            let von = self.d.marks.len();
            schrift(&mut self.d, anker + raus * nummer, o.nummer.clone(), ANGABE, true, winkel);
            mass::benannt(&mut self.d, von, format!("oeffnung:{}:nummer", o.id), anker);
            let ort = anker + raus * zusatz;
            let bruestung = if o.fenster {
                self.kurz(Angabe::Bruestung);
                let roh = o.bruestung_roh.is_some();
                oeffnung::bruestung(&mut self.d, &self.stil, o, roh, ort, winkel, anker);
                Some(mass::mm(o.bruestung_roh.unwrap_or(o.bruestung)) as f64 / 1000.)
            } else {
                // Im Rohbau zählt die Unterkante des Sturzes über der Rohdecke.
                let k = self.kurz(Angabe::SturzUnten);
                let zone = o.bruestung_roh.map(|z| z - o.bruestung);
                let vorsatz = if zone.is_some() { format!("{k} roh") } else { k.to_owned() };
                let wert = mass::mm(o.sturz() + zone.unwrap_or(0.));
                mass::angabe(&mut self.d, &self.stil, ort, &vorsatz, wert, winkel, &format!("oeffnung:{}:sturz", o.id), anker);
                None
            };
            out.push((o.id, bruestung));
        }
        out
    }

    /// Kürzel des Aufbaus an der längsten freien Strecke jeder Wand.
    pub(super) fn wandkuerzel(&mut self, r: &Rohbau, alle: &[Oeffnung], v: &Verzeichnis) {
        // Kern und Schichten der übrigen Wände auf dem Papier. Schräge Wände
        // zählen mit ihrem Rahmen und bleiben deshalb außen vor.
        let gerade = |w: &&Rohwand| w.u.x.abs() < 1e-3 || w.u.y.abs() < 1e-3;
        let waende_papier: Vec<(u32, Rect)> = r
            .waende
            .iter()
            .filter(gerade)
            .map(|w| {
                let h = w.dicke * 0.5;
                (w.id, Rect::from_points(&self.papier(&[w.ort(0., -h), w.ort(w.a.dist(w.b), h)])))
            })
            .collect();
        for w in &r.waende {
            let len = w.a.dist(w.b);
            let mut frei = vec![0.];
            for o in oeffnung::an_wand(alle, w) {
                frei.extend(o.stationen(w));
            }
            frei.push(len);
            let lang = frei.chunks_exact(2).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
            let t = v.wand(w.id).map_or_else(|| "Aufbau offen".to_owned(), |a| a.kuerzel.clone());
            let lies = stift::lesbar(self.richtung(w.u));
            let halb = width(&t, ANGABE, false) * 0.5 + 0.4;
            // Eine Stelle ohne Wandanschluss, Treppe und Maßkette, auf der einen
            // oder anderen Seite der Wand.
            let [von, bis] = lang.map_or([0., len], |s| [s[0], s[1]]);
            let stelle = |f: &Self, x: f64, seite: f64| {
                // Am Bogen weicht die Wand in der Mitte um den Stich von der Sehne ab.
                let bogen = if w.gerade() { 0. } else { f.stich(w, x) };
                let anker = f.at(w.ort(x, bogen));
                (anker, anker + f.richtung(w.v) * ((f.stil.mm(w.dicke * 0.5) + 2.) * seite as f32))
            };
            let stoert = |f: &Self, ort: Pos2| {
                let quer = vec2(-lies.y, lies.x);
                let ecken = [-1f32, 1.].map(|a| [-1f32, 1.].map(|b| ort + lies * (halb * a) + quer * (1.2 * b)));
                let feld = Rect::from_points(&ecken.concat());
                let wand = waende_papier.iter().filter(|x| x.0 != w.id && x.1.intersects(feld)).count();
                let zug = f.belegt.iter().map(|b| b.intersect(feld)).filter(|b| b.is_positive()).map(|b| b.area()).sum::<f32>();
                wand as f32 * 20. + zug
            };
            let wahl = [0.5, 0.35, 0.65, 0.2, 0.8].into_iter().flat_map(|k| [1., -1.].map(|s| (von + (bis - von) * k, s)));
            let mut best = (stelle(self, (von + bis) * 0.5, 1.), f32::INFINITY);
            let mut bei = (von + bis) * 0.5;
            for (x, seite) in wahl {
                let s = stelle(self, x, seite);
                let last = stoert(self, s.1);
                if last < best.1 - 0.05 {
                    best = (s, last);
                    bei = x;
                }
            }
            let (anker, ort) = best.0;
            self.text(ort, t, lies.angle(), format!("wand:{}:aufbau", w.id), anker);
            if w.gerade() {
                // Bis zur nächsten Öffnung oder zum Wandende.
                let lang = self.stil.mm((bei - von).min(bis - bei)) * 2.;
                self.d.gleiten(lies, lang, halb * 2.);
            }
        }
    }
    /// Abstand der gebogenen Wandachse von ihrer Sehne.
    fn stich(&self, w: &Rohwand, x: f64) -> f64 {
        let nah = |p: &Pt| (dot(*p - w.a, w.u) - x).abs() < 0.2;
        let q: Vec<f64> = ringe(&w.voll).flatten().filter(nah).map(|p| dot(p - w.a, w.v)).collect();
        if q.is_empty() { 0. } else { q.iter().sum::<f64>() / q.len() as f64 }
    }
}
