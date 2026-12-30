//! Zeichnung eines Installationsblatts in Papiermillimetern. Der Grundriss
//! liegt grau darunter, das Gewerk mit Maßen und Angaben darüber, Stückliste
//! und Stromkreise stehen rechts daneben. Legende und Maße für die Prüfung vor
//! der Ausgabe gehen als [`Blattangaben`] an den Blattaufbau.
use super::super::mass::{self, benannt, klartext, mm, Geschrieben, Kette};
use super::super::rohbau::{dot, Rohbau};
use super::super::stift::{self, lesbar, oben, schrift, Strichart, ANGABE, GRAU, RAUMNAME, TINTE};
use super::super::{hoehe, Stil};
use super::daten::{self, benennung, medientitel, Blattdaten, Element, Gewerk, Leitung};
use super::einmessung::{einmessen, konturen, Einmessung, Kontur, Messpunkt};
use super::symbole;
use crate::ausgabe::Meta;
use crate::erschliessung::ansicht::{formen_drucken, Form};
use crate::fussbodenheizung::stand::{Kreis, Raumstand};
use crate::kern::Pt;
use crate::netze::installation::{Medium, Rolle};
use crate::planblatt::{contains, lage, platz, unterlage, width, Drawing, Mark};
use crate::planbuch::blattangaben::{self, Bereich, Blattangaben, Grundriss, Gruppe, Legende, Messstelle};
use crate::planbuch::blattarten::{zahl, Vorlage};
use crate::text::anordnung::Spielraum;
use crate::text::schild::Abbildung;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::{BTreeMap, BTreeSet};

/// Abstand der Maßlinie von der Rohkante. Dazwischen stehen die Zeichen.
const VOR_WAND: f64 = 0.6;
/// Kleinster Abstand zweier Maßlinien, 12 mm auf dem Papier.
const LUECKE: f64 = 0.6;
const ZEILE: f32 = 3.2;

/// Fertiges Blatt mit allem, was darauf steht.
pub(crate) struct Blattbild {
    pub bild: Drawing,
    pub daten: Blattdaten,
    pub einmessung: Einmessung,
    /// Geschriebene Zahlen, in der Reihenfolge der Ketten.
    pub ketten: Vec<Geschrieben>,
    pub offen: Vec<String>,
    pub angaben: Blattangaben,
}

pub(crate) fn zeichnen(v: &Vorlage<'_>, ix: usize, g: Gewerk) -> Result<Blattbild, String> {
    let stil = Stil::aus(v);
    let m = Meta { scale: v.massstab, ..v.meta.clone() };
    let plan = v.book.house.as_ref().map_or(v.doc, |h| h.doc(v.doc, ix));
    let daten = daten::lesen(v.doc, v.book, ix, g, &stil);
    if daten.elemente.is_empty() && daten.boden.raeume.is_empty() {
        return Err("Für dieses Gewerk ist im Geschoss nichts geplant.".into());
    }
    let at = lage(plan, v.massstab);
    let rohbau = Rohbau::lesen(plan, v.book);
    let konturen = konturen(&rohbau.umriss(true));
    let punkte: Vec<Messpunkt> =
        daten.elemente.iter().enumerate().filter(|(_, e)| einzumessen(e)).map(|(i, e)| Messpunkt { id: i as u32, ort: e.ort }).collect();
    let einmessung = einmessen(&rohbau, &konturen, &punkte, VOR_WAND, LUECKE);

    let mut d = unterlage(v.doc, v.book, &m, ix)?;
    ergrauen(&mut d);
    rohkanten(&mut d, &konturen, &at);
    if g == Gewerk::Sanitaer {
        objekte(&mut d, v, ix, &at);
    }
    heizkreise(&mut d, &stil, &daten, ix, &at);
    for l in &daten.leitungen {
        symbole::leitung(&mut d, at(l.von), at(l.nach), l.medium, l.warm, l.breite.map(|b| stil.mm(b)));
    }
    let orte = zeichenorte(&daten, &einmessung, &at);
    for &(s, l) in &daten.schaltungen {
        symbole::schaltung(&mut d, orte[s].mitte, orte[l].mitte);
    }
    let ketten = masse(&mut d, &stil, &daten, &einmessung, &at);
    // Vom Einbauort zum versetzten Zeichen.
    for (e, o) in daten.elemente.iter().zip(&orte) {
        let p = at(e.ort);
        if p.distance(o.mitte) > 2.2 {
            d.line(p, o.mitte, 0.13, GRAU);
        }
    }
    for (e, o) in daten.elemente.iter().zip(&orte) {
        symbole::punkt(&mut d, e, o.mitte, o.n);
        d.freihalten(Rect::from_center_size(o.mitte, Vec2::splat(symbole::halb(e.rolle) * 2.)));
    }
    let raeume = raumnamen(&mut d, v, ix, &at, &orte);
    for l in &daten.leitungen {
        leitungstext(&mut d, l, at(l.von), at(l.nach), l.breite.map_or(0., |b| stil.mm(b) * 0.5));
    }
    for (i, (e, o)) in daten.elemente.iter().zip(&orte).enumerate() {
        let tiefe = einmessung.tiefen.get(&(i as u32)).map(|t| format!("T {}", klartext(mm(*t), &stil)));
        schild(&mut d, e, o, tiefe, &raeume);
    }

    let mut offen = daten.offen.clone();
    let ohne = rohbau.offen().len();
    if ohne > 0 {
        let wand = if ohne == 1 { "Wand" } else { "Wänden" };
        offen.push(format!("Wandaufbau fehlt bei {ohne} {wand}. Dort gilt die gezeichnete Wandfläche als Rohbaukante."));
    }
    let mut gruende = BTreeMap::<&str, Vec<&str>>::new();
    for (id, grund) in &einmessung.offen {
        gruende.entry(grund).or_default().push(&daten.elemente[*id as usize].name);
    }
    for (grund, namen) in gruende {
        offen.push(format!("Nicht eingemessen, {grund}: {}.", daten::aufzaehlen(namen)));
    }
    let boden = v.book.house.as_ref().and_then(|h| Some((h.levels.get(ix)?.plate.finish, h.z(ix))));
    if boden.is_none_or(|b| b.0 < 0.0005) {
        offen.push("Fußbodenaufbau fehlt. Der Abstand zur Rohdecke ist deshalb nicht angegeben.".into());
    }
    listen(&mut d, &stil, &daten, boden);
    let angaben = Blattangaben {
        // Ohne `raeume` und `oeffnungen` gilt für die Prüfung allein
        // `zu_messen`. Türen, Fenster und Wände bemaßt der Ausführungsgrundriss.
        grundriss: Some(Grundriss {
            ebene: ix,
            abbildung: Abbildung { null: at(Pt::default()), je_m: Vec2::splat(v.mm(1.)) },
            raeume: false,
        }),
        bereich: konturen.iter().find(|k| k.aussen).map(|k| Bereich::Flaeche { ebene: ix, ring: k.punkte.clone() }),
        legende: legende(&daten, &stil, !einmessung.tiefen.is_empty()),
        ketten: masse_fuer_pruefung(&stil, &daten, &einmessung, &ketten, &at),
        zu_messen: zu_messen(&daten, &einmessung, &at),
        ..Default::default()
    };
    Ok(Blattbild { bild: d, daten, einmessung, ketten, offen, angaben })
}

/// Geschriebene Zahlen mit ihren Stationen. `teile` nennt die Stelle des
/// Punkts in [`Blattdaten::elemente`].
fn masse_fuer_pruefung(
    stil: &Stil,
    daten: &Blattdaten,
    e: &Einmessung,
    geschrieben: &[Geschrieben],
    at: &impl Fn(Pt) -> Pos2,
) -> Vec<blattangaben::Kette> {
    let mut out = Vec::new();
    for (k, g) in e.ketten.iter().zip(geschrieben) {
        let erster = k.punkte.iter().flatten().next().map_or("", |id| daten.elemente[*id as usize].name.as_str());
        let mut masse = Vec::new();
        for (z, w) in g.zahlen.iter().zip(k.stationen.windows(2)) {
            let ort = at(k.null + k.u * ((w[0] + w[1]) * 0.5));
            masse.push(mass::lesen(z, stil.schreibweise).map(|n| blattangaben::Mass { wert: n as f64 / 1000., ort }));
        }
        let mut stationen = Vec::new();
        for (i, teile) in k.punkte.iter().enumerate() {
            stationen.push(blattangaben::Station { bei: dot(k.ort(i), k.u), teile: teile.clone() });
        }
        out.push(blattangaben::Kette { name: format!("Maßkette ab {erster}"), richtung: k.u, stationen, masse, gesamt: None });
    }
    out
}
/// Jeder Punkt muss in einer Kette stehen: an der Wand entlang der Wand, frei
/// im Raum in beiden Richtungen. Was sich nicht einmessen ließ, steht mit
/// Grund bei den offenen Angaben.
fn zu_messen(daten: &Blattdaten, e: &Einmessung, at: &impl Fn(Pt) -> Pos2) -> Vec<Messstelle> {
    let mut out = Vec::new();
    for (i, el) in daten.elemente.iter().enumerate().filter(|(_, el)| einzumessen(el)) {
        let teil = i as u32;
        if e.offen.contains_key(&teil) {
            continue;
        }
        let richtungen = match e.normalen.get(&teil) {
            Some(n) => vec![Pt::new(-n.y, n.x)],
            None => {
                // Hauptrichtungen des Raums, sonst die Achsen des Plans.
                let eigene = e.ketten.iter().find(|k| k.punkte.iter().any(|p| p.contains(&teil)));
                let u = eigene.map_or(Pt::new(1., 0.), |k| k.u);
                vec![u, Pt::new(-u.y, u.x)]
            }
        };
        for u in richtungen {
            out.push(Messstelle { was: el.name.clone(), richtung: u, bei: dot(el.ort, u), teil, ort: at(el.ort), ziel: None });
        }
    }
    out
}

/// Der Richtungswechsel einer Elektroleitung ist kein Einbauort.
fn einzumessen(e: &Element) -> bool {
    e.gueltig && (e.medium, e.rolle) != (Medium::Strom, Rolle::Bogen)
}

/// Setzt den Grundriss in Grautöne. Helligkeit bleibt unterscheidbar, der
/// dunkelste Ton lässt jeder Leitung Vorrang.
fn ergrauen(d: &mut Drawing) {
    d.marks.retain(|m| matches!(m, Mark::Path(..)));
    d.namen.clear();
    d.sperren.clear();
    for m in &mut d.marks {
        if let Mark::Path(_, c, w) = m {
            *c = grau(*c);
            *w = w.min(0.18);
        }
    }
}
fn grau(c: u32) -> u32 {
    let [_, r, g, b] = c.to_be_bytes();
    let hell = (f32::from(r) * 0.3 + f32::from(g) * 0.59 + f32::from(b) * 0.11) / 255.;
    let t = ((0.6 + 0.4 * hell) * 255.).round() as u32;
    (t << 16) | (t << 8) | t
}
/// Die Kanten, ab denen gemessen wird.
fn rohkanten(d: &mut Drawing, konturen: &[Kontur], at: &impl Fn(Pt) -> Pos2) {
    for k in konturen {
        let ring: Vec<Pos2> = k.punkte.iter().map(|p| at(*p)).collect();
        stift::umriss(d, &ring, Strichart::Voll, 0.18, GRAU);
    }
}
fn objekte(d: &mut Drawing, v: &Vorlage<'_>, ix: usize, at: &impl Fn(Pt) -> Pos2) {
    for o in crate::moebel::sanitaerobjekte(v.book).into_iter().filter(|o| o.ix == ix) {
        let r = o.umriss().map(at);
        stift::umriss(d, &r, Strichart::Voll, 0.25, GRAU);
        let mitte = r[0] + (r[2] - r[0]) * 0.5;
        let von = d.marks.len();
        d.text(mitte.x, mitte.y, o.art, ANGABE, GRAU, false, 0);
        benannt(d, von, format!("objekt:{}", o.id), mitte);
    }
}

/// Nummer am Verteiler, ohne Anbindung die feste Kennung im Raum.
fn kreisnummer(k: &Kreis) -> String {
    k.nummer.as_ref().unwrap_or(&k.kennung).clone()
}
/// Rohre, Anbindungen und Fugen der Fußbodenheizung. Nummer, Abstand und Länge
/// stehen hinterlegt auf jedem Kreis.
fn heizkreise(d: &mut Drawing, stil: &Stil, daten: &Blattdaten, ix: usize, at: &impl Fn(Pt) -> Pos2) {
    let mut formen = crate::fussbodenheizung::formen(&daten.boden, ix);
    formen.retain(|f| !matches!(f, Form::Text { .. }));
    formen_drucken(d, formen, stil.mm(1.), at);
    for k in daten.boden.raeume.iter().flat_map(|r| &r.kreise) {
        let laenge = k.gesamtlaenge.map_or("Länge offen".to_string(), |l| format!("{} m", zahl(l, 1, stil.zahlen)));
        let zeilen = [(format!("Kreis {}", kreisnummer(k)), true), (format!("VA {} · {laenge}", klartext(mm(k.abstand), stil)), false)];
        let breit = zeilen.iter().map(|(t, fett)| width(t, ANGABE, *fett)).fold(0., f32::max) + 1.6;
        let (mitte, von) = (at(k.mitte), d.marks.len());
        let feld = Rect::from_center_size(mitte, vec2(breit, ZEILE * 2. + 0.8));
        d.path([feld.left_top(), feld.right_top(), feld.right_bottom(), feld.left_bottom()], stift::PAPIER, 0.);
        for (i, (t, fett)) in zeilen.into_iter().enumerate() {
            schrift(d, mitte + vec2(0., ZEILE * (i as f32 - 0.5)), t, ANGABE, fett, 0.);
        }
        benannt(d, von, format!("heizkreis:{}", k.kennung), mitte);
    }
}

/// Lage eines Zeichens auf dem Papier.
struct Zeichenort {
    mitte: Pos2,
    /// Von der Wand in den Raum.
    n: Vec2,
    wand: bool,
}
/// Zeichen stehen am Einbauort, an einer Wand davor. Liegen mehrere
/// übereinander, rücken sie in den Raum, das unterste zuerst.
fn zeichenorte(daten: &Blattdaten, e: &Einmessung, at: &impl Fn(Pt) -> Pos2) -> Vec<Zeichenort> {
    let fest = |r: Rolle| matches!(r, Rolle::Bogen | Rolle::Abzweig);
    let mut folge: Vec<usize> = (0..daten.elemente.len()).collect();
    folge.sort_by(|&a, &b| {
        let (x, y) = (&daten.elemente[a], &daten.elemente[b]);
        let hoch = |e: &Element| e.hoehe.unwrap_or(9.);
        fest(y.rolle).cmp(&fest(x.rolle)).then(hoch(x).total_cmp(&hoch(y))).then(a.cmp(&b))
    });
    let mut belegt: Vec<(Pos2, f32)> = Vec::new();
    let mut out: Vec<Option<Zeichenort>> = daten.elemente.iter().map(|_| None).collect();
    for i in folge {
        let el = &daten.elemente[i];
        let p = at(el.ort);
        let r = symbole::halb(el.rolle);
        let wand = e.normalen.get(&(i as u32)).map(|n| (at(el.ort + *n) - p).normalized());
        let n = wand.unwrap_or(vec2(0., -1.));
        let mut mitte = p;
        if !fest(el.rolle) {
            if wand.is_some() && el.rolle != Rolle::Steigzone && !e.tiefen.contains_key(&(i as u32)) {
                mitte += n * 1.6;
            }
            for _ in 0..12 {
                if belegt.iter().all(|(q, s)| q.distance(mitte) >= r + s + 0.2) {
                    break;
                }
                mitte += n * 2.;
            }
        }
        belegt.push((mitte, r));
        out[i] = Some(Zeichenort { mitte, n, wand: wand.is_some() });
    }
    out.into_iter().flatten().collect()
}

fn masse(d: &mut Drawing, stil: &Stil, daten: &Blattdaten, e: &Einmessung, at: &impl Fn(Pt) -> Pos2) -> Vec<Geschrieben> {
    let mut out = Vec::new();
    for k in &e.ketten {
        let null = at(k.null);
        let hilfe = (0..k.stationen.len()).map(|i| at(k.ziele[i]) - at(k.ort(i))).collect();
        let erster = k.punkte.iter().flatten().next().map_or("", |id| daten.elemente[*id as usize].schluessel.as_str());
        let schluessel = format!("mass:{:?}:{erster}", k.art);
        out.extend(Kette::neu(null, at(k.null + k.u) - null, &k.stationen, schluessel).hilfslinien(hilfe).zeichnen(d, stil));
    }
    out
}

/// Schreibt die Raumnamen und liefert die Umrisse der Räume auf dem Papier.
fn raumnamen(d: &mut Drawing, v: &Vorlage<'_>, ix: usize, at: &impl Fn(Pt) -> Pos2, orte: &[Zeichenort]) -> Vec<Vec<Pos2>> {
    let plan = v.book.house.as_ref().map_or(v.doc, |h| h.doc(v.doc, ix));
    let raeume = crate::teilgeschoss::raeume(plan, v.book, ix);
    let stempel = crate::raumdaten::stamps(v.book, ix, &raeume);
    let belegt: Vec<Rect> = orte.iter().map(|o| Rect::from_center_size(o.mitte, Vec2::splat(4.))).collect();
    let umrisse: Vec<Vec<Pos2>> = raeume.iter().map(|r| r.punkte.iter().map(|p| at(*p)).collect()).collect();
    for ((r, s), poly) in raeume.iter().zip(stempel).zip(&umrisse) {
        let name = s.info.label();
        let mitte = at(r.mitte);
        let ort = platz(poly, mitte, vec2(width(&name, RAUMNAME, true) + 1., 4.6), &belegt).unwrap_or(mitte);
        let von = d.marks.len();
        d.text(ort.x, ort.y, name, RAUMNAME, GRAU, true, 0);
        benannt(d, von, format!("raum:{}", s.key), mitte);
        d.spielraum(Spielraum::Raum(Rect::from_points(poly).shrink(1.)));
    }
    umrisse
}

/// Maß und Höhe einer Leitung, alle Zeilen auf einer Seite der Achse.
fn leitungstext(d: &mut Drawing, l: &Leitung, a: Pos2, b: Pos2, halb: f32) {
    let mitte = a + (b - a) * 0.5;
    let kurz = symbole::kurz(l.medium, l.warm);
    let u = if a.distance(b) < 0.05 { vec2(1., 0.) } else { lesbar((b - a).normalized()) };
    let von = d.marks.len();
    for (i, t) in l.zeilen.iter().enumerate() {
        let t = if i == 0 && !kurz.is_empty() { format!("{kurz} {t}") } else { t.clone() };
        // Alle Zeilen auf einer Seite, dann liegt die Leitung nicht im Text.
        let weit = halb + 2.1 + ZEILE * (l.zeilen.len() - 1 - i) as f32;
        schrift(d, mitte + oben(u) * weit, t, ANGABE, false, u.angle());
    }
    if d.marks.len() > von {
        benannt(d, von, format!("leitung:{}", l.id), mitte);
        let breit = l.zeilen.iter().map(|t| width(t, ANGABE, false)).fold(0., f32::max) + width(kurz, ANGABE, false) + 0.7;
        d.gleiten(u, a.distance(b), breit);
    }
}
/// Angaben neben dem Zeichen, an einer Wand auf der Raumseite.
fn schild(d: &mut Drawing, e: &Element, o: &Zeichenort, tiefe: Option<String>, raeume: &[Vec<Pos2>]) {
    let zeilen: Vec<&String> = e.zeilen.iter().chain(&tiefe).collect();
    if zeilen.is_empty() {
        return;
    }
    let r = symbole::halb(e.rolle);
    let hoch = (zeilen.len() - 1) as f32 * ZEILE;
    let (mut x, mut y, mut seite) = if o.wand && o.n.x.abs() > o.n.y.abs() {
        let s = o.n.x.signum();
        (o.mitte.x + s * (r + 1.2), o.mitte.y - hoch * 0.5, -s as i8)
    } else if o.wand && o.n.y > 0. {
        (o.mitte.x + r + 1., o.mitte.y, -1)
    } else {
        (o.mitte.x + r + 1., o.mitte.y - hoch, -1)
    };
    // Vor der Wand im Raum: nicht auf der Wand, in einer Ecke auf der freien Seite.
    let davor = o.mitte + o.n * 4.;
    if let Some(raum) = raeume.iter().filter(|_| o.wand).find(|p| contains(p, davor)).map(|p| Rect::from_points(p)) {
        let breit = zeilen.iter().map(|t| width(t, ANGABE, false)).fold(0., f32::max) + 1.;
        if seite < 0 && x + breit > raum.right() && o.mitte.x - r - 1. - breit > raum.left() {
            (x, seite) = (o.mitte.x - r - 1., 1);
        }
        let (oben, unten) = (raum.top() + 2., raum.bottom() - 2. - hoch);
        if oben <= unten {
            y = y.clamp(oben, unten);
        }
    }
    let von = d.marks.len();
    for (i, t) in zeilen.into_iter().enumerate() {
        d.text(x, y + i as f32 * ZEILE, t.clone(), ANGABE, TINTE, false, seite);
    }
    benannt(d, von, format!("schild:{}", e.schluessel), o.mitte);
}

/// Nur Zeichen, Linien und Kürzel, die auf dem Blatt vorkommen.
fn legende(daten: &Blattdaten, stil: &Stil, tiefe: bool) -> Vec<Legende> {
    let mut out = Vec::new();
    let mut gesehen = BTreeSet::new();
    let mut zeichen: Vec<&Element> = daten.elemente.iter().collect();
    zeichen.sort_by_key(|e| (e.medium, e.rolle));
    for e in zeichen {
        let text = benennung(e);
        if gesehen.insert(text.clone()) {
            let mut muster = Drawing::default();
            symbole::punkt(&mut muster, e, pos2(5., 2.5), vec2(0., 1.));
            out.push(Legende::muster(Gruppe::Zeichen, text.clone(), text, muster));
        }
    }
    let mut linien: Vec<&Leitung> = daten.leitungen.iter().collect();
    linien.sort_by_key(|l| (l.medium, l.warm));
    for l in linien {
        let text = match l.medium {
            Medium::Strom => "Leitungsweg Elektro".to_string(),
            m => {
                let warm = if l.warm { " warm" } else { "" };
                format!("{} {}{warm}, Pfeil in Fließrichtung", symbole::kurz(m, l.warm), medientitel(m))
            }
        };
        if gesehen.insert(text.clone()) {
            let mut muster = Drawing::default();
            symbole::muster(&mut muster, l, pos2(0., 2.5), pos2(10., 2.5));
            out.push(Legende::muster(Gruppe::Linie, text.clone(), text, muster));
        }
    }
    let boden = &daten.boden.raeume;
    let kreise = || boden.iter().flat_map(|r| &r.kreise);
    let mut linie = |gilt: bool, name: &str, text: &str, farbe: u32, art: Strichart| {
        if gilt {
            let mut muster = Drawing::default();
            stift::zug(&mut muster, &[pos2(0., 2.5), pos2(10., 2.5)], art, 0.25, farbe);
            out.push(Legende::muster(Gruppe::Linie, name, text, muster));
        }
    };
    linie(kreise().any(|k| !k.veraltet), "heizkreis", "Rohr der Fußbodenheizung, Farbe je Kreis", 0xb4532a, Strichart::Voll);
    linie(kreise().any(|k| k.veraltet), "heizkreis-alt", "Kreis passt nicht mehr zum Raum, nicht verlegen", GRAU, Strichart::Verdeckt);
    linie(boden.iter().any(|r| !r.fugen.is_empty()), "fuge", "Bewegungsfuge im Estrich", 0x2f6f9f, Strichart::Verdeckt);
    if !daten.schaltungen.is_empty() {
        let mut muster = Drawing::default();
        symbole::schaltung(&mut muster, pos2(0., 2.), pos2(10., 2.));
        out.push(Legende::muster(Gruppe::Linie, "schaltverbindung", "Schaltverbindung Schalter – Leuchte", muster));
    }
    out.extend(kuerzel(daten, stil, tiefe).into_iter().map(|(k, t)| Legende::kuerzel(k, t)));
    out
}
/// Kürzel mit Erklärung, nur soweit benutzt.
fn kuerzel(daten: &Blattdaten, stil: &Stil, tiefe: bool) -> Vec<(String, String)> {
    let zeilen: Vec<&str> =
        daten.elemente.iter().flat_map(|e| &e.zeilen).chain(daten.leitungen.iter().flat_map(|l| &l.zeilen)).map(String::as_str).collect();
    let hat = |v: &str| zeilen.iter().any(|z| z.split(" · ").any(|t| t.strip_prefix(v).is_some_and(|r| r.starts_with(' '))));
    let boden = hoehe::Angabe::Fertigboden;
    let ff = boden.kuerzel(stil.sprachraum);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut dazu = |gilt: bool, k: &str, t: String| {
        if gilt {
            out.push((k.to_string(), t));
        }
    };
    dazu(hat("h"), "h", format!("Höhe über {ff}, Mitte des Geräts oder Achse der Leitung"));
    dazu(hat("UK"), "UK", format!("Unterkante des Kanals über {ff}"));
    dazu(true, ff, boden.erklaerung(stil.sprachraum));
    dazu(hat("DN"), "DN", "Nennweite".into());
    dazu(hat("da"), "da", "Außenmaß der Leitung in mm".into());
    dazu(hat("S"), "S", "Sohlhöhe innen, über ±0,00".into());
    dazu(hat("Dämmung"), "Dämmung", "Dicke in mm".into());
    dazu(tiefe, "T", "Tiefe der Achse hinter der Rohbaukante".into());
    dazu(!daten.kreise.is_empty(), "E-01", "Stromkreis nach der Liste".into());
    dazu(daten.boden.raeume.iter().any(|r| !r.kreise.is_empty()), "VA", "Verlegeabstand, Achse zu Achse".into());
    dazu(zeilen.contains(&"E-?"), "E-?", "Stromkreis offen".into());
    out
}

/// Stückliste, Stromkreise und Hinweise rechts neben dem Plan.
fn listen(d: &mut Drawing, stil: &Stil, daten: &Blattdaten, boden: Option<(f64, f64)>) {
    let r = d.bounds();
    let von = d.marks.len();
    let x = r.right() + 12.;
    let mut y = r.top() + 2.5;
    let titel = |d: &mut Drawing, y: &mut f32, t: &str| {
        d.text(x, *y, t, RAUMNAME, TINTE, true, -1);
        *y += 5.5;
    };
    titel(d, &mut y, "Stückliste");
    let name = daten.posten.iter().map(|p| width(&p.name, ANGABE, false)).fold(40., f32::max) * 1.1;
    let (stueck, laenge) = (x + name + 12., x + name + 28.);
    d.text(stueck, y, "Stück", ANGABE, TINTE, true, 1);
    d.text(laenge, y, "Länge", ANGABE, TINTE, true, 1);
    y += 4.2;
    for p in &daten.posten {
        d.text(x, y, p.name.clone(), ANGABE, TINTE, false, -1);
        d.text(stueck, y, p.stueck.to_string(), ANGABE, TINTE, false, 1);
        if let Some(l) = p.laenge {
            d.text(laenge, y, format!("{} m", zahl(l, 2, stil.zahlen)), ANGABE, TINTE, false, 1);
        }
        y += 4.2;
    }
    let mut tabelle = |d: &mut Drawing, name: &str, kopf: [&str; 5], zeilen: Vec<[String; 5]>| {
        if zeilen.is_empty() {
            return;
        }
        y += 4.;
        titel(d, &mut y, name);
        let zeilen: Vec<[String; 5]> = std::iter::once(kopf.map(String::from)).chain(zeilen).collect();
        let mut spalte = x;
        for i in 0..5 {
            let mut weit = 0_f32;
            for (j, z) in zeilen.iter().enumerate() {
                d.text(spalte, y + 4.2 * j as f32, z[i].clone(), ANGABE, TINTE, j == 0, -1);
                weit = weit.max(width(&z[i], ANGABE, j == 0));
            }
            spalte += weit * 1.1 + 3.;
        }
        y += 4.2 * zeilen.len() as f32;
    };
    let kreise = daten.kreise.iter().map(|k| [k.kreis.clone(), k.name.clone(), k.verteiler.clone(), k.leitung.clone(), k.stueck.to_string()]);
    tabelle(d, "Stromkreise", ["Kreis", "Name", "Verteiler", "Leitung", "Punkte"], kreise.collect());
    let offen = || "offen".to_string();
    let raeume = &daten.boden.raeume;
    let zeile = |r: &Raumstand, k: &Kreis| {
        let laenge = k.gesamtlaenge.map_or_else(offen, |l| format!("{} m", zahl(l, 1, stil.zahlen)));
        [kreisnummer(k), r.name.clone(), klartext(mm(k.abstand), stil), format!("{} m²", zahl(k.flaeche, 2, stil.zahlen)), laenge]
    };
    let kreise = raeume.iter().flat_map(|r| r.kreise.iter().map(|k| zeile(r, k)).collect::<Vec<_>>());
    tabelle(d, "Heizkreise", ["Kreis", "Raum", "Verlegeabstand", "Fläche", "Rohrlänge"], kreise.collect());
    let dick = |name: &str, m: f64| format!("{name} {}", klartext(mm(m), stil));
    let aufbau = |r: &Raumstand| {
        let a = r.aufbau.as_ref();
        [
            r.name.clone(),
            r.rohr.as_ref().map_or_else(offen, |x| x.bezeichnung.clone()),
            a.map_or_else(offen, |a| dick(&a.estrich, a.dicke)),
            a.map_or_else(offen, |a| a.belag.iter().map(|(n, m)| dick(n, *m)).collect::<Vec<_>>().join(", ")),
            a.map_or_else(offen, |a| hoehe::text(a.unten, stil)),
        ]
    };
    tabelle(d, "Beheizte Böden", ["Raum", "Rohr", "Estrich", "Darüber", "Unterkante Estrich"], raeume.iter().map(aufbau).collect());
    y += 4.;
    titel(d, &mut y, "Zu diesem Blatt");
    let ff = hoehe::Angabe::Fertigboden.kuerzel(stil.sprachraum);
    let rd = hoehe::Angabe::Rohdecke.kuerzel(stil.sprachraum);
    let mut texte = vec![
        "Maßketten beginnen und enden an der Rohbaukante, ohne Putz und Bekleidung.".to_string(),
        "Übereinander liegende Zeichen rücken in den Raum, das unterste steht an der Wand.".into(),
        "Durchbrüche stehen im Aussparungsplan.".into(),
    ];
    if let Some((aufbau, z)) = boden {
        texte.push(format!("{ff} dieses Geschosses: {}", hoehe::text(z, stil)));
        if aufbau >= 0.0005 {
            texte.push(format!("{rd} liegt {} unter {ff}.", klartext(mm(aufbau), stil)));
        }
    }
    for t in texte {
        d.text(x, y, t, ANGABE, TINTE, false, -1);
        y += 4.2;
    }
    d.feststellen(von);
}
