//! PLN-13 · Ausführungsgrundriss 1:50. Ein Geschoss mit allen Maßen und
//! Angaben, die der Rohbau braucht. Alle Maße gelten im Rohbau.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`ketten`] | welche Maßketten nötig sind, ohne Zeichnung |
//! | [`bild`] | Wände, Öffnungen, Umbau, Treppen, Stützen, Unterzüge |
//! | [`raum`] | Raumangaben mit Höhen und Aufbauten |
//!
//! Der Entwurfsgrundriss in `planblatt.rs` bleibt davon unberührt.
use super::hoehe::{self, Angabe, Stand};
use super::kennung::Verzeichnis;
use super::mass::{self, Geschrieben, Kette, Schreibweise, KETTENABSTAND};
use super::oeffnung::{self, Oeffnung};
use super::rohbau::Rohbau;
use super::schraffur::{self, Baustoff};
use super::stift::{self, schrift, strecke, Stift, Strichart, ANGABE, GRAU, PAPIER, TINTE};
use super::Stil;
use crate::achsen::ansicht::{zeichnung as raster, Masse, Zeichen};
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::planblatt::{width, Drawing, Mark};
use crate::planbuch::blattangaben::{self as angaben, Befund, Befundart, Blattangaben, Gruppe, Legende, Oeffnungsangabe, Ziel, MUSTERFELD};
use crate::planbuch::blattarten::{Blattart, Vorlage, Zeichnung};
use crate::text::schild::Abbildung;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use ketten::{Hinweis, Kettenplan, Platz, Zweck};
use std::collections::{BTreeMap, BTreeSet};

mod bild;
pub(crate) mod ketten;
mod raum;
#[cfg(test)]
mod tests;

pub(crate) static BLATTART: Blattart = Blattart {
    name: "ausfuehrungsgrundriss",
    kuerzel: "AG",
    massstaebe: &[50, 100],
    titel,
    angebot: |doc, b| super::geschosse(doc, b, 50),
    zeichnen: |v| zeichnen(v).map(|b| b.zeichnung),
    ausfuehrung: true,
};

fn titel(m: &Meta, b: &Book, objekt: &str) -> String {
    let art = m.t("Ausführungsgrundriss", "Pianta esecutiva", "Construction floor plan", "Plan d'exécution");
    match super::ebene(b, objekt) {
        Ok(ix) => format!("{art}  ·  {}", b.level_label(ix, m.lang, true)),
        Err(_) => art.into(),
    }
}

/// Fertiges Blatt mit allem, was darauf geschrieben steht.
pub(crate) struct Blatt {
    pub zeichnung: Zeichnung,
    /// Jede gezeichnete Kette mit ihren Zahlen.
    pub ketten: Vec<(Kettenplan, Geschrieben)>,
}

/// Zeichnung im Entstehen.
struct Feder<'a> {
    d: Drawing,
    stil: Stil,
    doc: &'a Doc,
    book: &'a Book,
    /// Grundriss dieses Geschosses.
    plan: &'a Doc,
    ix: usize,
    /// Papier zum Ursprung des Modells.
    null: Pos2,
    /// Flächen, die Raumangaben und Ketten meiden.
    belegt: Vec<Rect>,
    stoffe: BTreeSet<Baustoff>,
    linien: BTreeSet<Linie>,
    kuerzel: BTreeMap<String, String>,
    /// Umbau auf dem Blatt: Bestand, Neubau, Abbruch.
    umbau: [bool; 3],
    offen: Vec<String>,
    befunde: Vec<Befund>,
    /// Raumangaben, die im Raum keinen Platz haben.
    tabelle: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Linie {
    Darueber,
    Verdeckt,
    Achse,
    /// Zugestimmt und im Modell.
    Aussparung,
    AussparungOffen,
}

impl Feder<'_> {
    fn at(&self, p: Pt) -> Pos2 {
        let mm = 1000. / f64::from(self.stil.massstab);
        pos2((f64::from(self.null.x) + p.x * mm) as f32, (f64::from(self.null.y) + p.y * mm) as f32)
    }
    fn richtung(&self, r: Pt) -> Vec2 {
        vec2(r.x as f32, r.y as f32)
    }
    fn stift(&self, s: Stift) -> f32 {
        s.mm(self.stil.massstab)
    }
    fn linie(&mut self, a: Pt, b: Pt, art: Strichart, s: Stift, farbe: u32) {
        let (a, b, w) = (self.at(a), self.at(b), self.stift(s));
        self.merken(art);
        strecke(&mut self.d, a, b, art, w, farbe);
    }
    fn ring(&mut self, ring: &[Pt], art: Strichart, s: Stift, farbe: u32) {
        let p: Vec<Pos2> = ring.iter().map(|p| self.at(*p)).collect();
        let w = self.stift(s);
        self.merken(art);
        stift::umriss(&mut self.d, &p, art, w, farbe);
    }
    fn merken(&mut self, art: Strichart) {
        self.linien.extend(match art {
            Strichart::Voll => None,
            Strichart::Verdeckt => Some(Linie::Verdeckt),
            Strichart::Darueber => Some(Linie::Darueber),
            Strichart::Achse => Some(Linie::Achse),
        });
    }
    /// Kürzel, das auf dem Blatt steht und in die Legende gehört.
    fn kurz(&mut self, a: Angabe) -> &'static str {
        let k = a.kuerzel(self.stil.sprachraum);
        self.kuerzel.insert(k.to_owned(), a.erklaerung(self.stil.sprachraum));
        k
    }
    /// Benannter Text, der seinen Platz selbst sucht.
    fn text(&mut self, ort: Pos2, t: impl Into<String>, winkel: f32, schluessel: String, anker: Pos2) {
        let von = self.d.marks.len();
        schrift(&mut self.d, ort, t, ANGABE, false, winkel);
        mass::benannt(&mut self.d, von, schluessel, anker);
    }
    fn fehlt(&mut self, art: Befundart, text: impl Into<String>, ort: Option<Pt>, ziel: Option<Ziel>) {
        let (text, ort) = (text.into(), ort.map(|p| self.at(p)));
        self.offen.push(text.clone());
        self.befunde.push(Befund::neu(art, text, ort, ziel));
    }
    fn bauteil(&self, id: u32) -> Option<Ziel> {
        Some(Ziel::Bauteil { ebene: self.ix, id })
    }
}

pub(crate) fn zeichnen(v: &Vorlage<'_>) -> Result<Blatt, String> {
    let ix = super::ebene(v.book, v.objekt)?;
    let (doc, book) = (v.doc, v.book);
    let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    let at = crate::planblatt::lage(plan, v.massstab);
    let null = at(Pt::default());
    let mut f = Feder {
        d: Drawing::default(),
        stil: Stil::aus(v),
        doc,
        book,
        plan,
        ix,
        null,
        belegt: Vec::new(),
        stoffe: BTreeSet::new(),
        linien: BTreeSet::new(),
        kuerzel: BTreeMap::new(),
        umbau: [false; 3],
        offen: Vec::new(),
        befunde: Vec::new(),
        tabelle: Vec::new(),
    };
    let rohbau = Rohbau::lesen(plan, book);
    let oeffnungen = oeffnung::alle(plan, book, ix);
    let verzeichnis = Verzeichnis::lesen(doc, book);
    let raeume = raum::lesen(doc, book, ix);

    // Geschnittenes und Sichtbares, von unten nach oben.
    f.umbau_hinterlegen(&rohbau);
    f.waende(&rohbau);
    f.oeffnungen_zeichnen(&rohbau, &oeffnungen);
    f.nachbarn();
    f.treppen();
    f.luftraeume();
    f.tragwerk();
    f.aussparungen();
    if f.d.marks.is_empty() {
        return Err("Der Grundriss ist leer.".into());
    }

    // Maße.
    let anschlag = f.anschlaege();
    let koerper = f.koerper(ketten::achsen(&rohbau));
    let raum_an = |ring: &[Pt]| raeume.iter().find(|r| ketten::enthaelt(ring, r.punkt)).map(|r| (r.schluessel.clone(), r.titel()));
    let plaene = ketten::planen(&ketten::Eingabe {
        rohbau: &rohbau,
        oeffnungen: &oeffnungen,
        anschlag: &anschlag,
        koerper: &koerper,
        raum: &raum_an,
        je_mm: f64::from(v.massstab) / 1000.,
    });
    let mut geschrieben = Vec::new();
    // Ketten mit fester Lage zuerst, die übrigen weichen ihnen aus.
    let fest = |k: &&Kettenplan| matches!(k.platz, Platz::Fest(_));
    let beweglich = |k: &&Kettenplan| matches!(k.platz, Platz::Zwischen(..));
    for k in plaene.ketten.iter().filter(fest).chain(plaene.ketten.iter().filter(beweglich)) {
        geschrieben.extend(f.innenkette(k));
    }
    f.wandhinweise(&plaene.hinweise);
    let gerundet = f.oeffnungsschilder(&rohbau, &oeffnungen, &plaene);
    f.wandkuerzel(&rohbau, &oeffnungen, &verzeichnis);
    let raumangaben = f.raumangaben(&raeume, &verzeichnis, &rohbau);
    f.aussenketten(&plaene, &mut geschrieben);
    f.achsraster();
    let von = f.d.marks.len();
    crate::text::zeichnen::ausgabe(&mut f.d, doc, book, ix, &at);
    f.d.feststellen(von);

    // Verweise auf Schnitte und Ansichten außen herum.
    let ketten = Some(f.d.bounds()).filter(|r| r.is_finite());
    let mut verweise = crate::planbuch::schnittmarken(&mut f.d, book, &at, ketten);
    let platz = verweise.iter().fold(f.d.bounds(), |r, v| r.union(Rect::from_center_size(v.ort, vec2(12., 12.)))).expand(8.);
    verweise.extend(crate::planbuch::ansichtsmarken(platz, v.meta.lang));

    // Kontrolle: Was nicht aus den Ketten folgt, steht als offen auf dem Blatt.
    for (id, n) in ketten::fehlzaehlung(&plaene.ketten, &oeffnungen) {
        let o = oeffnungen.iter().find(|o| o.id == id).expect("Öffnung aus derselben Liste");
        let text = if n == 0 { "steht in keiner Maßkette" } else { "steht in mehreren Maßketten" };
        let ziel = f.bauteil(id);
        f.fehlt(Befundart::Mass, format!("{} {text}.", o.nummer), Some(o.mitte()), ziel);
    }
    for k in plaene.ketten.iter().filter(|k| !ketten::summe_stimmt(k)) {
        f.fehlt(Befundart::Kette, format!("{}: Die Maße ergeben nicht das Gesamtmaß.", k.name), None, None);
    }
    for id in rohbau.offen() {
        let ort = rohbau.wand(id).map(|w| (w.a + w.b) * 0.5);
        let ziel = f.bauteil(id);
        f.fehlt(Befundart::Aufbau, format!("Wand {id:02}: Der Aufbau ist nicht festgelegt."), ort, ziel);
    }
    let r = platz.expand(8.);
    f.fusszeilen(pos2(r.left() + 8., r.bottom() + 2.), !rohbau.offen().is_empty());

    let gezeigt = gerundet.into_iter().map(|(id, bruestung)| {
        let o = oeffnungen.iter().find(|o| o.id == id).expect("Öffnung aus derselben Liste");
        let zahl = geschrieben.iter().find_map(|(k, g)| {
            let h = k.hoehen.iter().find(|h| h.id == id)?;
            let i = k.stationen.windows(2).position(|w| (w[0].bei - h.von).abs() < 0.001 && (w[1].bei - h.bis).abs() < 0.001)?;
            Some((f.meter(&g.zahlen[i]), g.hoehen[i].as_ref().and_then(|z| f.meter(z))))
        });
        let (breite, hoehe) = zahl.unwrap_or_default();
        Oeffnungsangabe { id, ort: f.at(o.mitte()), breite, hoehe, bruestung }
    });
    let gezeigt: Vec<Oeffnungsangabe> = gezeigt.collect();
    let blattketten = f.blattketten(&geschrieben);
    let legende = f.legende();
    let je_m = 1000. / v.massstab as f32;
    let angaben = Blattangaben {
        grundriss: Some(angaben::Grundriss { ebene: ix, abbildung: Abbildung { null, je_m: Vec2::splat(je_m) }, raeume: true }),
        legende,
        aufbauten: f.aufbauten(&verzeichnis),
        ketten: blattketten,
        oeffnungen: gezeigt,
        raeume: raumangaben,
        befunde: f.befunde,
        ..Default::default()
    };
    let mut offen = f.offen;
    let mut schon = BTreeSet::new();
    offen.retain(|t| schon.insert(t.clone()));
    Ok(Blatt { zeichnung: Zeichnung { bild: f.d, verweise, offen, angaben }, ketten: geschrieben })
}

impl Feder<'_> {
    fn meter(&self, z: &mass::Zahl) -> Option<f64> {
        mass::lesen(z, self.stil.schreibweise).map(|n| n as f64 / 1000.)
    }

    // ---- Maßketten ----

    /// Kette zwischen den Wänden oder neben einer Wand.
    fn innenkette(&mut self, k: &Kettenplan) -> Option<(Kettenplan, Geschrieben)> {
        let u = self.richtung(k.r);
        let lagen = k.lagen();
        let (von, bis) = (*lagen.first()?, *lagen.last()?);
        let hoch = stift::oben(stift::lesbar(u));
        let hat_hoehe = !k.hoehen.is_empty();
        let feld = |f: &Self, q: f64| {
            let (a, b) = (f.at(k.ort(von, q)), f.at(k.ort(bis, q)));
            Rect::from_points(&[a + hoch * 4., b + hoch * 4., a - hoch * if hat_hoehe { 3.6 } else { 1.2 }, b - hoch])
        };
        let q = match k.platz {
            Platz::Fest(q) => q,
            Platz::Zwischen(a, b) => {
                // Nahe an einer Wand, wo am wenigsten im Weg steht.
                let m = f64::from(self.stil.massstab) / 1000.;
                let rand = (6. * m).min((b - a) * 0.5);
                let wahl = [a + 9. * m, b - 9. * m, a + 15. * m, b - 15. * m, a + (b - a) * 0.3, a + (b - a) * 0.7, (a + b) * 0.5];
                let last = |q: f64| {
                    let r = feld(self, q);
                    self.belegt.iter().map(|x| x.intersect(r)).filter(|x| x.is_positive()).map(|x| x.area()).sum::<f32>()
                };
                let mut best = ((a + b) * 0.5, f32::INFINITY);
                for q in wahl.into_iter().map(|q| q.clamp(a + rand, b - rand)) {
                    let l = last(q);
                    if l < best.1 - 0.5 {
                        best = (q, l);
                    }
                }
                best.0
            }
            Platz::Aussen { .. } => return None,
        };
        let null = self.at(k.ort(0., q));
        let mut kette = Kette::neu(null, u, &lagen, k.schluessel.as_str()).hinterlegt();
        let quer = self.richtung(ketten::links(k.r));
        kette = kette.hilfslinien(
            k.stationen.iter().map(|s| s.quer.map_or(Vec2::ZERO, |t| quer * self.stil.mm(t - q))).collect(),
        );
        for h in &k.hoehen {
            kette = kette.hoehe(h.von, h.bis, h.hoehe);
        }
        let g = kette.zeichnen(&mut self.d, &self.stil)?;
        let r = feld(self, q);
        self.belegt.push(r);
        Some((k.clone(), g))
    }

    /// Äußerster Punkt der bisherigen Zeichnung in Richtung `o`.
    fn rand(&self, o: Vec2) -> f32 {
        let mut weit = f32::NEG_INFINITY;
        for m in &self.d.marks {
            match m {
                Mark::Path(p, ..) => weit = p.iter().map(|p| p.to_vec2().dot(o)).fold(weit, f32::max),
                Mark::Text(p, t, fs, _, fett, w) => {
                    let halb = Vec2::angled(*w).dot(o).abs() * width(t, *fs, *fett) * 0.5 + fs * 0.6;
                    weit = weit.max(p.to_vec2().dot(o) + halb);
                }
            }
        }
        weit
    }
    fn aussenketten(&mut self, plaene: &ketten::Ergebnis, geschrieben: &mut Vec<(Kettenplan, Geschrieben)>) {
        let seiten = plaene.achsen.into_iter().flat_map(|r| [(r, 1.), (r, -1.)]);
        // Alle Seiten messen denselben Rand, damit keine Kette der anderen folgt.
        let mit_rand: Vec<(Pt, f64, f32)> =
            seiten.map(|(r, seite)| (r, seite, self.rand(self.richtung(ketten::links(r) * seite)))).collect();
        for (r, seite, rand) in mit_rand {
            let o = self.richtung(ketten::links(r) * seite);
            let hier = plaene.ketten.iter().filter(|k| k.r == r && matches!(k.platz, Platz::Aussen { seite: s, .. } if s == seite));
            for k in hier {
                let Platz::Aussen { reihe, .. } = k.platz else { continue };
                let null = self.null.to_vec2().dot(o);
                let weit = rand + 9. + KETTENABSTAND * reihe as f32;
                let lagen = k.lagen();
                let mut kette = Kette::neu(self.null + o * (weit - null), self.richtung(r), &lagen, k.schluessel.as_str());
                let linien = k.stationen.iter().map(|s| {
                    let bis = s.quer.map_or(weit, |q| null + self.stil.mm(q * seite));
                    if reihe == 0 { o * (bis - weit) } else { o * (-KETTENABSTAND * 0.35) }
                });
                kette = kette.hilfslinien(linien.collect());
                for h in &k.hoehen {
                    kette = kette.hoehe(h.von, h.bis, h.hoehe);
                }
                geschrieben.extend(kette.zeichnen(&mut self.d, &self.stil).map(|g| (k.clone(), g)));
            }
        }
    }
    /// Winkel und Bogenmaße an schrägen und gebogenen Wänden.
    fn wandhinweise(&mut self, hinweise: &[ketten::Wandhinweis]) {
        for h in hinweise {
            let u = stift::lesbar(self.richtung(h.richtung));
            let dicke = self.plan.items.iter().find(|i| i.id == h.wand).map_or(0., |w| w.thick);
            let zahl = |n: f64, stellen| crate::planbuch::blattarten::zahl(n, stellen, self.stil.zahlen);
            let laenge = |m: f64| mass::klartext(mass::mm(m), &self.stil);
            let t = match h.hinweis {
                Hinweis::Winkel(grad) => format!("∠ {}°", zahl(grad, 2)),
                Hinweis::Bogen { radius, stich, laenge: l } => {
                    format!("Wandachse: R {} · Stich {} · Bogen {}", laenge(radius), laenge(stich), laenge(l))
                }
            };
            let anker = self.at(h.ort);
            let ort = anker + stift::oben(u) * (self.stil.mm(dicke * 0.5) + 2.6);
            self.text(ort, t, u.angle(), format!("wand:{}:form", h.wand), anker);
        }
    }

    /// Achsen mit Blasen. Die Maße stehen in derselben Schreibweise wie alle
    /// anderen.
    fn achsraster(&mut self) {
        if self.book.achsen.raster.is_empty() {
            return;
        }
        let rahmen = Some(self.d.bounds()).filter(|r| r.is_finite());
        let zeichen = raster(&self.book.achsen, Masse { radius: 4., abstand: 7., reihe: 8. }, rahmen, |p| self.at(p));
        let mut nr = 0;
        for z in zeichen {
            match z {
                Zeichen::Linie { a, b, .. } => {
                    self.merken(Strichart::Achse);
                    let w = self.stift(Stift::Mass);
                    strecke(&mut self.d, a, b, Strichart::Achse, w, GRAU);
                }
                Zeichen::Blase { ort, name, .. } => {
                    self.d.circle(ort, 4., PAPIER, 0.);
                    let w = self.stift(Stift::Ansicht);
                    self.d.circle(ort, 4., TINTE, w);
                    let g = if name.chars().count() > 2 { ANGABE } else { 3.5 };
                    schrift(&mut self.d, ort, name, g, true, 0.);
                }
                Zeichen::Mass { a, b, wert } => {
                    let u = b - a;
                    if u.length() > 0.01 {
                        nr += 1;
                        Kette::neu(a, u, &[0., wert], format!("achsmass:{nr}")).zeichnen(&mut self.d, &self.stil);
                    }
                }
            }
        }
    }

    // ---- Fußzeilen, Legende, Angaben für Prüfung und Blattaufbau ----

    fn fusszeilen(&mut self, ort: Pos2, ohne_aufbau: bool) {
        let mut zeilen = vec![format!("{}.", self.stil.schreibweise.hinweis())];
        if self.plan.items.iter().any(|i| i.kind.is_opening()) {
            zeilen.push("Öffnungen im Rohbau: Breite über, Höhe unter der Maßlinie. Höhe bei Türen ab Oberkante Fertigfußboden.".into());
        }
        if ohne_aufbau {
            zeilen.push("Bei Wänden ohne festgelegten Aufbau gelten die Maße für die ganze Dicke.".into());
        }
        // Ein Haus mit eigener Höhenlage hat ein anderes Null als das Projekt.
        let versetzt = self.book.hausgruppe.aktiv().is_some_and(|h| h.hoehe != 0.);
        let null = self.book.site.projektnull();
        if (self.book.site.hat_gelaende() || null != 0.) && !versetzt {
            let bezug = self.book.coordinates.as_ref().map(|c| format!(" ({})", c.height)).unwrap_or_default();
            zeilen.push(format!("±0,000 = {} m absolute Höhe{bezug}", crate::planbuch::blattarten::zahl(null, 3, self.stil.zahlen)));
        }
        zeilen.append(&mut self.tabelle);
        let von = self.d.marks.len();
        for (i, z) in zeilen.into_iter().enumerate() {
            self.d.text(ort.x, ort.y + 4. * i as f32, z, ANGABE, TINTE, false, -1);
        }
        self.d.feststellen(von);
    }
    fn legende(&self) -> Vec<Legende> {
        let [b, h] = MUSTERFELD;
        let mut out = Vec::new();
        let ring = vec![pos2(0., 0.), pos2(b, 0.), pos2(b, h), pos2(0., h)];
        for s in &self.stoffe {
            let mut d = Drawing::default();
            schraffur::fuellen(&mut d, &self.stil, std::slice::from_ref(&ring), Some(*s), vec2(1., 0.));
            let kante = if s.tragend() { Stift::Tragend } else { Stift::Schnitt };
            stift::umriss(&mut d, &ring, Strichart::Voll, self.stift(kante), TINTE);
            out.push(Legende::muster(Gruppe::Schraffur, format!("{s:?}").to_lowercase(), s.titel(), d));
        }
        for (i, text) in ["Bestand, grau hinterlegt", "Neubau, ohne Hinterlegung", "Abbruch, gestrichelt mit Kreuz"].into_iter().enumerate() {
            if self.umbau[i] {
                let mut d = Drawing::default();
                bild::umbaumuster(&mut d, &ring, i, self.stil.massstab);
                out.push(Legende::muster(Gruppe::Schraffur, format!("umbau-{i}"), text, d));
            }
        }
        for l in &self.linien {
            let (art, name, text) = match l {
                Linie::Darueber => (Strichart::Darueber, "darueber", "Kante über der Schnittebene"),
                Linie::Verdeckt => (Strichart::Verdeckt, "verdeckt", "Verdeckte Kante"),
                Linie::Achse => (Strichart::Achse, "achse", "Bauachse"),
                Linie::Aussparung => (Strichart::Voll, "aussparung", "Aussparung, zugestimmt und im Modell"),
                Linie::AussparungOffen => (Strichart::Verdeckt, "aussparung-offen", "Aussparung ohne Abschluss, nicht herstellen"),
            };
            let mut d = Drawing::default();
            strecke(&mut d, pos2(0., h * 0.5), pos2(b, h * 0.5), art, self.stift(Stift::Ansicht), TINTE);
            out.push(Legende::muster(Gruppe::Linie, name, text, d));
        }
        for (stand, name, text) in
            [(Stand::Fertig, "hoehe-fertig", "Fertige Höhe über ±0,00"), (Stand::Roh, "hoehe-roh", "Rohe Höhe über ±0,00")]
        {
            let mut d = Drawing::default();
            hoehe::dreieck(&mut d, &self.stil, pos2(b * 0.5, h * 0.75), stand, true);
            out.push(Legende::muster(Gruppe::Zeichen, name, text, d));
        }
        out.extend(self.kuerzel.iter().map(|(k, t)| Legende::kuerzel(k, t)));
        out
    }
    /// Nur Aufbauten, deren Kürzel auf dem Blatt steht.
    fn aufbauten(&self, v: &Verzeichnis) -> Vec<angaben::Aufbau> {
        let steht = |k: &str| self.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t.contains(k)));
        let schicht = |s: &super::kennung::Schicht| angaben::Schicht { name: s.name.clone(), dicke: (s.mm > 0.).then_some(s.mm / 1000.) };
        v.aufbauten
            .iter()
            .filter(|a| steht(&a.kuerzel))
            .map(|a| angaben::Aufbau {
                kuerzel: a.kuerzel.clone(),
                name: format!("{}, {}", a.titel, a.art.richtung()),
                schichten: a.schichten.iter().map(schicht).collect(),
            })
            .collect()
    }
    fn blattketten(&self, alle: &[(Kettenplan, Geschrieben)]) -> Vec<angaben::Kette> {
        let mitte = |k: &Kettenplan, i: usize| {
            let s = (k.stationen[i].bei + k.stationen[i + 1].bei) * 0.5;
            let q = k.stationen[i].quer.or(match k.platz {
                Platz::Fest(q) => Some(q),
                Platz::Zwischen(a, b) => Some((a + b) * 0.5),
                Platz::Aussen { .. } => None,
            });
            self.at(k.ort(s, q.unwrap_or(0.)))
        };
        let gesamt = |k: &Kettenplan| {
            let Platz::Aussen { seite, .. } = k.platz else { return None };
            let gleich = |x: &Kettenplan| x.zweck == Zweck::Gesamt && x.r == k.r && matches!(x.platz, Platz::Aussen { seite: s, .. } if s == seite);
            let (x, g) = alle.iter().find(|x| gleich(&x.0)).filter(|_| k.zweck != Zweck::Gesamt)?;
            Some(angaben::Mass { wert: self.meter(g.zahlen.first()?)?, ort: mitte(x, 0) })
        };
        alle.iter()
            .map(|(k, g)| angaben::Kette {
                name: k.name.clone(),
                richtung: k.r,
                stationen: k.stationen.iter().map(|s| angaben::Station { bei: s.bei, teile: s.teile.clone() }).collect(),
                masse: g
                    .zahlen
                    .iter()
                    .enumerate()
                    .map(|(i, z)| Some(angaben::Mass { wert: self.meter(z)?, ort: mitte(k, i) }))
                    .collect(),
                gesamt: gesamt(k),
            })
            .collect()
    }
    /// Wohin jedes Türblatt aufschlägt.
    fn anschlaege(&self) -> BTreeMap<u32, Pt> {
        let tueren = self.plan.items.iter().filter(|i| i.kind == Kind::Door);
        tueren.map(|i| (i.id, i.leaf() - i.a)).collect()
    }
}
