//! PLN-17 · Bodenplan je Geschoss: Aufbau, Belag und Verlegerichtung je Raum,
//! Belagswechsel, Fugen, Gefälle, Abläufe, Sockel, Roh- und Fertighöhe.
use super::geruest::*;
use super::hoehe::{self, Angabe};
use super::kennung::Bauteil;
use super::mass::{angabe, mm};
use super::raumflaechen::{enthaelt, Belegung, Geschoss, Raum, Stueck, Uebergang};
use super::stift::{lesbar, oben, schrift, Stift, Strichart, ANGABE, GRAU, TINTE};
use crate::ausbau::ansicht::komma;
use crate::ausbau::geometrie::{raender, Flaeche};
use crate::ausbau::verlegung::{hinweise, senken, Bodenablauf, Fuge, Fugenart, Muster, Verlegung};
use crate::ausbau::{Art, Stoff};
use crate::kern::Pt;
use crate::planblatt::{width, Drawing};
use crate::planbuch::blattangaben::Gruppe;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::{detail::Book, kern::Doc};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

pub(crate) static BLATTART: Blattart = Blattart {
    name: "bodenplan",
    kuerzel: "BP",
    massstaebe: &[50, 20, 100],
    titel: |m, b, o| geschosstitel(m.t("Bodenplan", "Pianta dei pavimenti", "Floor finishes plan", "Plan des sols"), b, o),
    angebot,
    zeichnen,
    ausfuehrung: true,
};

fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    geschosse(doc, b).into_iter().map(|objekt| Angebot { objekt, massstab: 50, im_satz: true }).collect()
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let (g, d) = lesen(v)?;
    let mitte = kasten(d.items.iter().flat_map(|i| [i.a, i.b])).map_or(Pt::default(), |k| (k[0] + k[1]) * 0.5);
    let mut b = Blatt::neu(v, mitte);
    b.grundriss(g.ix);
    let roh = b.waende(d);
    let kanten = raender(&roh.umriss(true));
    for r in &g.raeume {
        flaechen(&mut b, r);
    }
    for s in g.sockel(v.book).map(|(a, l)| (a.id, l.clone())).collect::<Vec<_>>() {
        sockel(&mut b, &g, s.0, &s.1.umriss);
    }
    for t in &g.tueren {
        tuer(&mut b, t);
    }
    // Maße zuerst: Die Stempel suchen sich danach eine freie Stelle.
    for r in &g.raeume {
        teilungen(&mut b, r, &kanten);
        for s in &r.boden.stuecke {
            verlegung(&mut b, &g, s, &kanten);
        }
    }
    for r in &g.raeume {
        stempel(&mut b, &g, r);
    }
    summen(&mut b, &g);
    for m in &g.meldungen {
        b.offen(m.clone());
    }
    luecken(&mut b, &g);
    let hinweise = [
        "Maße an Abläufen, Fugen und Belagsgrenzen ab Rohbaukante.",
        "An Türen wechselt der Belag in der Mitte der Wand unter dem Türblatt.",
        "Flächen netto nach Raumbuch, ohne Türdurchgänge und Verschnitt.",
    ];
    Ok(b.fertig(&hinweise))
}

/// Geschoss der Vorlage mit Belegung und Grundriss.
pub(super) fn lesen<'a>(v: &Vorlage<'a>) -> Result<(Geschoss, &'a Doc), String> {
    const FEHLT: &str = "Dieses Geschoss gibt es im Modell nicht mehr.";
    let ix = geschoss(v.book, v.objekt).ok_or(FEHLT)?;
    let d = crate::ausbau::geometrie::ebenen_doc(v.doc, v.book, ix).ok_or(FEHLT)?;
    let g = Geschoss::lesen(v.doc, v.book, ix).ok_or(FEHLT)?;
    if g.raeume.is_empty() {
        return Err("Im Geschoss gibt es keinen geschlossenen Raum.".into());
    }
    Ok((g, d))
}

/// Grenzen der Beläge, offene Flächen und Öffnungen in der Rohdecke.
fn flaechen(b: &mut Blatt, r: &Raum) {
    for s in &r.boden.stuecke {
        b.rand(&s.flaeche, Strichart::Voll, Stift::Ansicht, TINTE);
    }
    offene_flaeche(b, &r.boden, "boden-offen", "Fußboden ohne eigenen Belag im Raum");
}
/// Offene Fläche gestrichelt, Öffnung mit Diagonalen.
pub(super) fn offene_flaeche(b: &mut Blatt, f: &Belegung, key: &str, text: &str) {
    if !f.offen.is_empty() {
        b.rand(&f.offen, Strichart::Verdeckt, Stift::Ansicht, TINTE);
        b.erklaeren(Gruppe::Linie, key, text, linienmuster(Strichart::Verdeckt, Stift::Ansicht, TINTE));
    }
    for teil in &f.loch {
        let eine = vec![teil.clone()];
        b.rand(&eine, Strichart::Voll, Stift::Ansicht, TINTE);
        let ring = &teil[0];
        if ring.len() == 4 {
            for (i, k) in [(0, 2), (1, 3)] {
                b.linie(punkt(ring[i]), punkt(ring[k]), Strichart::Voll, Stift::Fein, GRAU);
            }
        }
        b.erklaeren(Gruppe::Zeichen, "deckenloch", "Öffnung in der Rohdecke", |d, stil| {
            let r = Rect::from_min_size(Pos2::ZERO, vec2(10., 5.));
            d.border(r, TINTE, Stift::Ansicht.mm(stil.massstab));
            d.line(r.left_top(), r.right_bottom(), Stift::Fein.mm(stil.massstab), GRAU);
            d.line(r.left_bottom(), r.right_top(), Stift::Fein.mm(stil.massstab), GRAU);
        });
    }
}

/// Belagsgrenzen, die nicht an einer Wand liegen, brauchen ein eigenes Maß.
fn teilungen(b: &mut Blatt, r: &Raum, roh: &[(Pt, Pt)]) {
    if r.boden.stuecke.len() < 2 && (r.boden.stuecke.is_empty() || r.boden.offen.is_empty()) {
        return;
    }
    let wand = raender(&r.form);
    let mut gemessen: Vec<(Pt, Pt)> = Vec::new();
    for s in &r.boden.stuecke {
        for (p, q) in raender(&s.flaeche) {
            let l = p.dist(q);
            if l < 0.05 {
                continue;
            }
            let (m, u) = ((p + q) * 0.5, richtung(p, q));
            let n = Pt::new(-u.y, u.x);
            // Kante frei im Raum: beidseits liegt Raumfläche, keine Öffnung.
            let frei = [0.03, -0.03].iter().all(|t| enthaelt(&r.form, m + n * *t) && !enthaelt(&r.boden.loch, m + n * *t));
            let doppelt = gemessen.iter().any(|(a, v)| dot(*v, u).abs() > 0.9999 && dot(m - *a, n).abs() < 0.001);
            if !frei || doppelt || an_bekleidung(&wand, m, n, r) {
                continue;
            }
            gemessen.push((m, u));
            b.linie(p, q, Strichart::Voll, Stift::Schnitt, TINTE);
            b.abstand(roh, m, n, &format!("grenze:{}:{}", s.ausbau, gemessen.len()), &format!("Belagsgrenze in {}", r.name()), None);
        }
    }
    if !gemessen.is_empty() {
        b.erklaeren(Gruppe::Linie, "belagsgrenze", "Belagswechsel in der Fläche", linienmuster(Strichart::Voll, Stift::Schnitt, TINTE));
    }
}
/// Vor einer Wandbekleidung endet der Belag ohnehin.
fn an_bekleidung(wand: &[(Pt, Pt)], m: Pt, n: Pt, r: &Raum) -> bool {
    r.bekleidung > 1e-6 && [n, n * -1.].into_iter().any(|u| strahl(wand, m, u).is_some_and(|t| t < 0.35))
}

fn sockel(b: &mut Blatt, g: &Geschoss, id: u32, umriss: &Flaeche) {
    let Some(a) = b.v.book.ausbau.get(id).cloned() else { return };
    b.fuellen(umriss, TINTE);
    b.rand(umriss, Strichart::Voll, Stift::Ansicht, TINTE);
    b.erklaeren(Gruppe::Linie, "sockelleiste", "Sockelleiste", |d, _| d.fill(Rect::from_min_size(pos2(0., 2.2), vec2(10., 0.6)), TINTE));
    let kuerzel = b.kennung.ausbau(id).cloned();
    let k = b.aufbau(kuerzel);
    let hoehe = a.hoehe.map_or("Höhe offen".to_owned(), |h| format!("h {}", b.mass(h)));
    // An der längsten Leiste, zum Raum hin.
    let Some((p, q)) = raender(umriss).into_iter().max_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1))) else { return };
    let (m, u) = ((p + q) * 0.5, richtung(p, q));
    let n = Pt::new(-u.y, u.x);
    let innen = g.raeume.iter().find(|r| enthaelt(&r.form, m + n * 0.1)).map_or(n * -1., |_| n);
    // Ein Drittel der Kante, damit die Mitte für Maße frei bleibt.
    let ort = b.at(p + (q - p) * 0.3) + vek(innen) * 2.6;
    let w = lesbar(vek(u)).angle();
    let von = b.bild.marks.len();
    schrift(&mut b.bild, ort, format!("{k}  {hoehe}"), ANGABE, false, w);
    b.bild.benennen(von, format!("sockel:{id}"), Some(ort));
}

fn tuer(b: &mut Blatt, t: &Uebergang) {
    let mitte = b.at((t.a + t.b) * 0.5);
    let laengs = lesbar(vek(richtung(t.a, t.b)));
    let text = |b: &mut Blatt, t: String, versatz: f32, key: String| {
        let von = b.bild.marks.len();
        let halb = width(&t, ANGABE, false) * 0.5;
        // Quer zur Tür neben die Wand, damit der Durchgang frei bleibt.
        let ort = mitte + oben(laengs) * -(versatz + if laengs.x.abs() < 0.7 { halb } else { 0. });
        schrift(&mut b.bild, ort, t, ANGABE, false, 0.);
        b.bild.benennen(von, key, Some(mitte));
    };
    if t.wechsel(b.v.book) {
        b.linie(t.a, t.b, Strichart::Voll, Stift::Tragend, TINTE);
        b.erklaeren(Gruppe::Linie, "belagswechsel", "Belagswechsel an der Tür", linienmuster(Strichart::Voll, Stift::Tragend, TINTE));
        let mut zeile = match t.profil {
            Some(p) => p.to_owned(),
            None => {
                b.offen("An mindestens einem Belagswechsel ist kein Übergangsprofil gewählt.");
                "Profil offen".into()
            }
        };
        if let Some(s) = t.stufe.filter(|s| mm(*s) != 0) {
            zeile = format!("Stufe {} · {zeile}", b.mass(s.abs()));
        }
        text(b, zeile, 6.5, format!("wechsel:{}", t.tuer));
    } else if t.einseitig() {
        b.linie(t.a, t.b, Strichart::Verdeckt, Stift::Schnitt, TINTE);
        b.erklaeren(Gruppe::Linie, "belagsanschluss", "Anschluss an einen offenen Fußboden", linienmuster(Strichart::Verdeckt, Stift::Schnitt, TINTE));
    } else if let Some(p) = t.profil {
        text(b, p.to_owned(), 6.5, format!("wechsel:{}", t.tuer));
    }
}

/// Fugen, Abläufe und Gefälle eines Fußbodens in diesem Raum.
fn verlegung(b: &mut Blatt, g: &Geschoss, s: &Stueck, roh: &[(Pt, Pt)]) {
    let Some(a) = b.v.book.ausbau.get(s.ausbau).cloned() else { return };
    let (Some(v), Some(l)) = (&a.verlegung, g.lage(a.id)) else { return };
    for h in hinweise(&a, &l.umriss) {
        b.offen(format!("{}: {h}", a.name()));
    }
    for (i, f) in v.fugen.iter().enumerate() {
        if enthaelt(&s.flaeche, (f.von + f.bis) * 0.5) {
            fuge(b, f, a.id, i, roh);
        }
    }
    let senken = senken(v, &l.umriss);
    let fertig = g.fertig(a.id);
    let estrich = a.typ.schichten.iter().find(|x| x.stoff == Stoff::Estrich).map(|e| e.dicke);
    let achse = laengsrichtung(&s.flaeche);
    for (i, x) in v.ablaeufe.iter().enumerate().filter(|(_, x)| enthaelt(&s.flaeche, x.punkt)) {
        let key = format!("ablauf:{}:{i}", a.id);
        for (n, u) in [achse, Pt::new(-achse.y, achse.x)].into_iter().enumerate() {
            if !b.abstand(roh, x.punkt, u, &format!("{key}:mass{n}"), &x.titel(i), None) {
                b.offen(format!("{}: Die Lage lässt sich nicht zur Wand vermaßen.", x.titel(i)));
            }
        }
        let mut zeilen = vec![format!("{}{}", x.titel(i), x.nennweite.map_or(" · DN offen".into(), |n| format!(" · DN {n}")))];
        if x.nennweite.is_none() {
            b.offen(format!("{}: Die Nennweite fehlt.", x.titel(i)));
        }
        match senken.get(i) {
            Some(Ok(k)) => {
                gefaelle(b, x.punkt, &k.ecken, k.tiefe);
                if let Some(z) = fertig {
                    zeilen.push(format!("OK Rost {}", b.v.kote(z - k.tiefe)));
                }
                if let Some(e) = estrich.filter(|e| *e > k.tiefe) {
                    zeilen.push(format!("Estrich am Ablauf {} mm", b.v.zahl((e - k.tiefe) * 1000., 0)));
                }
            }
            // Der Grund steht schon unter den offenen Angaben.
            Some(Err(_)) => zeilen.push("Gefälle offen".into()),
            None => {
                b.offen(format!("{}: Das Gefälle fehlt.", x.titel(i)));
                zeilen.push("Gefälle offen".into());
            }
        }
        ablauf(b, x, zeilen, &key);
    }
}

fn fuge(b: &mut Blatt, f: &Fuge, id: u32, i: usize, roh: &[(Pt, Pt)]) {
    let (art, stift) = match f.art {
        Fugenart::Schein => (Strichart::Verdeckt, Stift::Ansicht),
        Fugenart::Bewegung => (Strichart::Achse, Stift::Schnitt),
        Fugenart::Gebaeude => (Strichart::Voll, Stift::Tragend),
    };
    b.linie(f.von, f.bis, art, stift, TINTE);
    b.erklaeren(Gruppe::Linie, f.art.kuerzel(), format!("{}, {}", f.art.kuerzel(), f.art.label()), linienmuster(art, stift, TINTE));
    let u = richtung(f.von, f.bis);
    b.abstand(roh, f.von + (f.bis - f.von) * 0.25, Pt::new(-u.y, u.x), &format!("fuge:{id}:{i}:mass"), &format!("{} {}", f.art.label(), i + 1), None);
    let (p, q) = (b.at(f.von), b.at(f.bis));
    let w = lesbar(q - p).normalized();
    let ort = p + (q - p) * 0.65 + oben(w) * 2.2;
    let stil = b.stil;
    angabe(&mut b.bild, &stil, ort, f.art.kuerzel(), mm(f.von.dist(f.bis)), w.angle(), &format!("fuge:{id}:{i}"), p + (q - p) * 0.65);
}

/// Kehlen von den Ecken zum Ablauf, dazwischen Pfeile mit dem Gefälle.
fn gefaelle(b: &mut Blatt, tief: Pt, ecken: &[Pt], tiefe: f64) {
    b.erklaeren(Gruppe::Linie, "estrichkehle", "Kehle im Gefälleestrich", linienmuster(Strichart::Voll, Stift::Mass, GRAU));
    b.erklaeren(Gruppe::Zeichen, "bodengefaelle", "Gefälle zum Ablauf, Raumrand waagerecht auf dem Fertigfußboden", |d, _| {
        pfeil(d, pos2(0., 2.5), pos2(10., 2.5), 0.18);
    });
    for (i, &p) in ecken.iter().enumerate() {
        b.linie(p, tief, Strichart::Voll, Stift::Mass, GRAU);
        let q = ecken[(i + 1) % ecken.len()];
        let u = richtung(p, q);
        let mut n = Pt::new(-u.y, u.x);
        let mut weit = dot(tief - p, n);
        if weit < 0. {
            (n, weit) = (n * -1., -weit);
        }
        if weit < 0.05 || p.dist(q) < 0.05 {
            continue;
        }
        // Fallrichtung einer Fläche mit waagerechtem Rand: quer zum Rand.
        let mitte = (p + q + tief) * (1. / 3.);
        let halb = (weit * 0.18).min(0.35);
        let (s, e) = (b.at(mitte - n * halb), b.at(mitte + n * halb));
        let w = b.breite(Stift::Mass);
        pfeil(&mut b.bild, s, e, w);
        let r = lesbar(e - s).normalized();
        let ort = s + (e - s) * 0.5 + oben(r) * 2.1;
        let von = b.bild.marks.len();
        let t = format!("{} %", b.v.zahl(tiefe / weit * 100., 1));
        schrift(&mut b.bild, ort, t, ANGABE, false, r.angle());
        b.bild.benennen(von, format!("gefaelle:{:.2}:{:.2}:{i}", tief.x, tief.y), Some(s + (e - s) * 0.5));
        b.belegt.push(Rect::from_center_size(s + (e - s) * 0.5, Vec2::splat(7.)));
    }
}
/// Pfeil mit gefüllter Spitze bei `b`.
pub(super) fn pfeil(d: &mut Drawing, a: Pos2, b: Pos2, breite: f32) {
    let l = a.distance(b);
    if l < 0.1 {
        return;
    }
    let u = (b - a) / l;
    let n = vec2(-u.y, u.x);
    let k = 2.2f32.min(l);
    d.line(a, b - u * (k * 0.8), breite, TINTE);
    d.path([b, b - u * k + n * (k * 0.28), b - u * k - n * (k * 0.28)], TINTE, 0.);
}

fn ablauf(b: &mut Blatt, x: &Bodenablauf, zeilen: Vec<String>, key: &str) {
    let p = b.at(x.punkt);
    let w = b.breite(Stift::Schnitt);
    ablaufzeichen(&mut b.bild, p, w);
    b.erklaeren(Gruppe::Zeichen, "bodenablauf", "Ablauf im Boden", |d, stil| ablaufzeichen(d, pos2(5., 2.5), Stift::Schnitt.mm(stil.massstab)));
    let feld = Rect::from_center_size(p, Vec2::splat(4.));
    b.belegt.push(feld);
    b.bild.freihalten(feld);
    let von = b.bild.marks.len();
    let breit = zeilen.iter().map(|z| width(z, ANGABE, false)).fold(0., f32::max);
    for (i, z) in zeilen.iter().enumerate() {
        let ort = p + vec2(3.2 + breit * 0.5, 3.4 + ANGABE * 1.35 * i as f32);
        schrift(&mut b.bild, ort, z.as_str(), ANGABE, i == 0, 0.);
    }
    b.bild.benennen(von, key, Some(p));
    b.belegt.push(Rect::from_min_size(p + vec2(3., 1.5), vec2(breit + 0.5, ANGABE * 1.35 * zeilen.len() as f32 + 1.)));
}
/// Quadrat mit Diagonalen und Punkt.
pub(super) fn ablaufzeichen(d: &mut Drawing, p: Pos2, breite: f32) {
    let r = Rect::from_center_size(p, Vec2::splat(3.2));
    d.fill(r, super::stift::PAPIER);
    d.border(r, TINTE, breite);
    d.line(r.left_top(), r.right_bottom(), breite * 0.6, TINTE);
    d.line(r.left_bottom(), r.right_top(), breite * 0.6, TINTE);
}

/// Name, Aufbau, Belag, Fläche, Verlegung und Höhen im Raum.
fn stempel(b: &mut Blatt, g: &Geschoss, r: &Raum) {
    let mut titel = Some(r.titel()).filter(|t| !t.is_empty());
    let mut stuecke: Vec<&Stueck> = r.boden.stuecke.iter().collect();
    stuecke.sort_by(|x, y| y.m2().total_cmp(&x.m2()).then(x.ausbau.cmp(&y.ausbau)));
    for s in stuecke {
        let Some(a) = b.v.book.ausbau.get(s.ausbau).cloned() else { continue };
        let k = b.kennung.ausbau(a.id).cloned();
        let dicke = k.as_ref().map(|k| k.dicke() / 1000.);
        let k = b.aufbau(k);
        let mut z: Vec<Zeile> = titel.take().map(gross).into_iter().collect();
        z.push(fett(dicke.map_or(k.clone(), |d| format!("{k}  d = {}", b.mass(d)))));
        z.push(klein(a.typ.schichten.last().map_or("Belag offen".to_owned(), |s| s.name.clone())));
        z.push(klein(b.m2(s.m2())));
        let v = a.verlegung.clone().unwrap_or_default();
        z.push(klein(verband(&v)));
        let (hoehe, roh) = (g.fertig(a.id), g.hoehen.rohdecke);
        block(b, &s.flaeche, r.mitte, &z, Some(&v), hoehe, Some(roh), &format!("{}:{}", r.schluessel, a.id));
    }
    if r.boden.offen_m2() > 0.005 {
        let mut z: Vec<Zeile> = titel.take().map(gross).into_iter().collect();
        // Ohne eigenen Fußboden im Raum gilt der Aufbau des Geschosses, mit
        // demselben Kürzel wie im Ausführungsgrundriss.
        let vorgabe = b.kennung.zu(&Bauteil::Boden(g.ix)).cloned();
        if let Some(d) = vorgabe.as_ref().map(|a| a.dicke() / 1000.) {
            let k = b.aufbau(vorgabe);
            z.push(fett(format!("{k}  d = {}", b.mass(d))));
            z.push(klein("Belag und Verlegung offen"));
        } else {
            z.push(fett("Fußboden offen"));
        }
        z.push(klein(b.m2(r.boden.offen_m2())));
        if !r.info.finish.trim().is_empty() {
            z.push(klein(format!("Raumbuch: {}", r.info.finish.trim())));
        }
        let roh = g.hoehen.rohdecke;
        block(b, &r.boden.offen, r.mitte, &z, None, None, Some(roh), &format!("{}:offen", r.schluessel));
        b.offen(format!("Belag und Verlegung offen: {}, {}.", r.name(), b.m2(r.boden.offen_m2())));
    }
}
fn verband(v: &Verlegung) -> String {
    let mut t = Vec::new();
    if let Some([l, q]) = v.format {
        t.push(format!("{} × {} mm", komma(l * 1000., 0), komma(q * 1000., 0)));
    }
    t.push(v.muster.map_or("Verband offen", Muster::label).to_owned());
    t.join(", ")
}

/// Fester Block im Raum: Text, darunter Verlegezeichen und Höhen.
#[allow(clippy::too_many_arguments)]
fn block(b: &mut Blatt, f: &Flaeche, mitte: Pt, z: &[Zeile], v: Option<&Verlegung>, fertig: Option<f64>, roh: Option<f64>, key: &str) {
    let zeichen = v.map_or(0., |v| if v.richtung.is_some() { 11. } else { 4. });
    // Ohne Verlegezeichen ist die Höhe das breiteste Zeichen.
    let mindest = if v.is_some() { 26. } else { 16. };
    let (z, ort, breit) = b.einpassen(f, mitte, z.to_vec(), mindest, zeichen + 8.);
    let text: f32 = z.iter().map(|z| z.groesse * 1.4).sum();
    let hoch = text + zeichen + 8.;
    let oben = ort.y - hoch * 0.5;
    b.fest(pos2(ort.x, oben + text * 0.5), &z);
    if let Some(v) = v {
        let m = pos2(ort.x, oben + text + zeichen * 0.5);
        let von = b.bild.marks.len();
        if let Some(w) = v.richtung {
            verlegezeichen(&mut b.bild, m, v, w);
            b.erklaeren(Gruppe::Zeichen, "verlegung", "Verband und Verlegerichtung, Pfeil in Längsrichtung des Belags", |d, _| {
                verlegezeichen(d, pos2(5., 2.5), &Verlegung { muster: Some(Muster::Halbverband), ..Default::default() }, 0.);
            });
        } else {
            schrift(&mut b.bild, m, "Verlegerichtung offen", ANGABE, false, 0.);
        }
        b.bild.feststellen(von);
    }
    let von = b.bild.marks.len();
    let namen = b.bild.namen.len();
    let stil = b.stil;
    hoehe::bodenkote(&mut b.bild, &stil, pos2(ort.x, oben + hoch - 3.8), fertig, roh, key);
    // Die Dreiecke gehören fest zu ihrer Zahl.
    b.bild.namen.truncate(namen);
    b.bild.feststellen(von);
    let s = stil.sprachraum;
    if fertig.is_some() {
        let a = Angabe::Fertigboden;
        b.erklaeren(Gruppe::Zeichen, "okff", format!("{} {}", a.kuerzel(s), a.erklaerung(s)), |d, stil| {
            hoehe::dreieck(d, stil, pos2(5., 4.), hoehe::Stand::Fertig, true);
        });
    }
    if roh.is_some() {
        let a = Angabe::Rohdecke;
        b.erklaeren(Gruppe::Zeichen, "okrd", format!("{} {}", a.kuerzel(s), a.erklaerung(s)), |d, stil| {
            hoehe::dreieck(d, stil, pos2(5., 4.), hoehe::Stand::Roh, true);
        });
    }
    b.belegt.push(Rect::from_center_size(ort, vec2(breit, hoch)));
}

/// Drei Reihen des Belags in Verlegerichtung, darunter ein Doppelpfeil. Das
/// Zeichen zeigt Verband und Richtung, kein maßstäbliches Fugenbild.
fn verlegezeichen(d: &mut Drawing, m: Pos2, v: &Verlegung, grad: f64) {
    let u = Vec2::angled((grad as f32).to_radians());
    let n = vec2(-u.y, u.x);
    let p = |x: f32, y: f32| m + u * x + n * y;
    let halb = 5.;
    if v.muster == Some(Muster::Fischgraet) {
        for i in -2..=2 {
            let x = i as f32 * 2.;
            d.path([p(x - 1.4, -1.4), p(x, 0.), p(x - 1.4, 1.4)], TINTE, 0.18);
        }
    } else {
        let reihe = 1.1;
        for i in 0..4 {
            let y = (i as f32 - 1.5) * reihe;
            d.line(p(-halb, y), p(halb, y), 0.18, TINTE);
        }
        let versatz: [f32; 3] = match v.muster {
            Some(Muster::Halbverband) => [0., 0.5, 0.],
            Some(Muster::Drittelverband) => [0., 1. / 3., 2. / 3.],
            Some(Muster::Wild) => [0.1, 0.55, 0.3],
            Some(Muster::Kreuzfuge) => [0.; 3],
            // Ohne Verband zeigt das Zeichen nur die Richtung.
            _ => [f32::NAN; 3],
        };
        for (i, s) in versatz.into_iter().enumerate().filter(|(_, s)| s.is_finite()) {
            let y = (i as f32 - 1.5) * reihe;
            for k in 0..4 {
                let x = -halb + (k as f32 + s) * 3.6;
                if x > -halb + 0.05 && x < halb - 0.05 {
                    d.line(p(x, y), p(x, y + reihe), 0.18, TINTE);
                }
            }
        }
    }
    let y = 3.4;
    pfeil(d, p(0., y), p(halb, y), 0.18);
    pfeil(d, p(0., y), p(-halb, y), 0.18);
}

/// Summen je Aufbau. Sie stehen genauso in Raumbuch und Mengenliste.
fn summen(b: &mut Blatt, g: &Geschoss) {
    let mut zeilen = Vec::new();
    let mut je: Vec<(String, String, f64)> = Vec::new();
    for (id, m2) in g.summe(Art::Boden) {
        let Some(a) = b.v.book.ausbau.get(id) else { continue };
        let belag = a.typ.schichten.last().map_or(String::new(), |s| s.name.clone());
        let k = b.kennung.ausbau(id).map_or("offen".to_owned(), |a| a.kuerzel.clone());
        match je.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.2 += m2,
            None => je.push((k, belag, m2)),
        }
    }
    je.sort_by(|x, y| x.0.cmp(&y.0));
    for (k, belag, m2) in &je {
        zeilen.push(vec![k.clone(), belag.clone(), b.v.zahl(*m2, 2)]);
    }
    let geschoss = b.kennung.zu(&Bauteil::Boden(g.ix)).map_or("–".to_owned(), |a| a.kuerzel.clone());
    let rest = [
        ("Belag und Verlegung offen", g.raeume.iter().map(|r| r.boden.offen_m2()).sum::<f64>()),
        ("Öffnung in der Rohdecke", g.raeume.iter().map(|r| crate::ausbau::geometrie::inhalt(&r.boden.loch)).sum()),
        ("unter Wandbekleidung", g.raeume.iter().map(|r| r.bekleidung).sum()),
    ];
    for (t, m2) in rest.into_iter().filter(|(_, m)| *m > 0.005) {
        let k = if t == "Belag und Verlegung offen" { geschoss.clone() } else { "–".into() };
        zeilen.push(vec![k, t.into(), b.v.zahl(m2, 2)]);
    }
    zeilen.push(vec![String::new(), "Alle Räume".into(), b.v.zahl(g.raeume.iter().map(|r| r.m2).sum(), 2)]);
    let t = tabelle("Bodenflächen", &[links("Aufbau", 16.), links("Belag", 48.), rechts("m²", 18.)], &zeilen, &b.stil);
    b.tabellen.push(t);
    let mut leisten = Vec::new();
    for (a, l) in g.sockel(b.v.book) {
        let k = b.kennung.ausbau(a.id).map_or("offen".to_owned(), |a| a.kuerzel.clone());
        leisten.push(vec![k, a.typ.name.clone(), a.hoehe.map_or("offen".into(), |h| b.mass(h)), b.v.zahl(l.laenge, 2)]);
    }
    if !leisten.is_empty() {
        let spalten = [links("Aufbau", 16.), links("Sockel", 36.), links("Höhe", 15.), rechts("m", 15.)];
        let t = tabelle("Sockelleisten", &spalten, &leisten, &b.stil);
        b.tabellen.push(t);
    }
}

/// Angaben, die zum Verlegen fehlen, je Art ein Satz.
fn luecken(b: &mut Blatt, g: &Geschoss) {
    let book = b.v.book;
    let raeume = |fehlt: &dyn Fn(&Raum) -> bool| {
        let n: Vec<String> = g.raeume.iter().filter(|r| !r.boden.stuecke.is_empty() && fehlt(r)).map(Raum::name).collect();
        (!n.is_empty()).then(|| n.join(", "))
    };
    let ohne = |r: &Raum, f: &dyn Fn(&Verlegung) -> bool| {
        r.boden.stuecke.iter().filter_map(|s| book.ausbau.get(s.ausbau)).any(|a| a.verlegung.as_ref().is_none_or(f))
    };
    let mut neu = Vec::new();
    if let Some(n) = raeume(&|r| ohne(r, &|v| v.richtung.is_none())) {
        neu.push(format!("Verlegerichtung offen: {n}."));
    }
    if let Some(n) = raeume(&|r| ohne(r, &|v| v.muster.is_none())) {
        neu.push(format!("Verband offen: {n}."));
    }
    if let Some(n) = raeume(&|r| ohne(r, &|v| v.fugen.is_empty())) {
        neu.push(format!("Keine Fugen angegeben: {n}."));
    }
    let leiste = |r: &Raum| g.sockel(book).any(|(a, _)| matches!(&a.ort, crate::ausbau::Ort::Raum { punkt } if enthaelt(&r.form, *punkt)));
    if let Some(n) = raeume(&|r| !leiste(r)) {
        neu.push(format!("Keine Sockelleiste im Modell: {n}."));
    }
    let nachbar = g.tueren.iter().filter(|t| t.einseitig()).count();
    if nachbar > 0 {
        let tuer = if nachbar == 1 { "1 Tür".to_owned() } else { format!("{nachbar} Türen") };
        neu.push(format!("Belagswechsel offen, weil im Nachbarraum der Fußboden fehlt: {tuer}."));
    }
    for t in neu {
        b.offen(t);
    }
}
