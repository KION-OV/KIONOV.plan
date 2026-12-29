//! Fundamentplan: Fundamente ausgezogen, Bodenplatte und Wände darüber
//! strichpunktiert, Grundleitungen gestrichelt mit Sohle und Gefälle.
use super::aussparung::aussparungen;
use super::blatt::{hauptrichtung, mitte, spanne, wert, wort, Blatt, Kanten, Reihe, Seite};
use super::gruendung::{gruendung, vorhanden, Fundament, Gruendung};
use super::rohwand::{dot, quer, Tragend};
use crate::{
    ausfuehrung::{
        hoehe::{self, Angabe},
        stift::{self, Stift, Strichart},
    },
    ausgabe::Meta,
    baukoerper::gruendung::Form,
    detail::Book,
    kern::{Doc, Pt},
    planbuch::{
        blattangaben::Messstelle,
        blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
    },
};
use eframe::egui::vec2;

pub(crate) static BLATTART: Blattart = Blattart {
    name: "fundamentplan",
    kuerzel: "FU",
    massstaebe: &[50, 100],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: true,
};

fn titel(m: &Meta, _: &Book, _: &str) -> String {
    m.t("Fundamentplan", "Pianta fondazioni", "Foundation plan", "Plan de fondation").into()
}
fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    if vorhanden(b) {
        vec![Angebot { objekt: String::new(), massstab: 50, im_satz: false }]
    } else {
        Vec::new()
    }
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let g = gruendung(v.doc, v.book);
    if g.fundamente.is_empty() && g.platten.is_empty() {
        return Err("Im Modell gibt es weder Fundamente noch eine Bodenplatte.".into());
    }
    let liste = aussparungen(v.doc, v.book);
    let mut b = Blatt::neu(v, 0);
    let aussen: Vec<Pt> =
        g.platten.iter().flat_map(|p| &p.umriss).chain(g.fundamente.iter().flat_map(|f| &f.ring)).copied().collect();
    let platten: Vec<Pt> = g.platten.iter().flat_map(|p| p.umriss.iter().copied()).collect();
    let u = hauptrichtung(g.platten.first().map_or(&g.fundamente[0].ring, |p| &p.umriss));

    for p in &g.platten {
        b.raender(&p.netto, Strichart::Darueber, Stift::Schnitt);
        b.linie("bodenplatte", "Rand der Bodenplatte", Strichart::Darueber, Stift::Schnitt);
    }
    for w in g.waende.iter().filter(|w| w.tragend != Tragend::Nein) {
        b.raender(&w.voll, Strichart::Darueber, Stift::Fein);
        b.linie("wand-darueber", "Wand über der Bodenplatte", Strichart::Darueber, Stift::Fein);
    }
    for (i, f) in g.fundamente.iter().enumerate() {
        fundament(&mut b, f, i);
    }
    leitungen(&mut b, &g);
    let hier: Vec<_> = liste.in_platte(0).collect();
    for a in &hier {
        b.aussparung(a);
    }
    for (i, p) in g.platten.iter().enumerate() {
        let ort = Pt::new(p.umriss[0].x, p.umriss[0].y) * 0.35 + mitte(&p.umriss) * 0.65;
        let anker = b.p(ort);
        let zeilen = [
            p.name.clone(),
            format!("d = {}", b.mass(p.dicke())),
            b.hoehe(Angabe::Rohdecke, p.z[1]),
            format!("UK Platte {}", hoehe::text(p.z[0], &b.stil)),
        ];
        b.schild(anker, &zeilen, 0., &format!("platte:{i}"), anker);
        b.abkuerzung("UK", "Unterkante");
    }

    // Jedes Fundament steht in der Kette der näheren Seite.
    for seite in Seite::ALLE {
        let [_, n] = seite.achsen(u);
        let [von, bis] = spanne(&aussen, n);
        let halb = (von + bis) * 0.5;
        let nah = |ring: &[Pt]| {
            let d = dot(mitte(ring), n) - halb;
            // Was in der Mitte liegt, steht unten und rechts.
            if matches!(seite, Seite::Unten | Seite::Rechts) { d > -1e-6 } else { d > 1e-6 }
        };
        let teile = g.fundamente.iter().enumerate().filter(|(_, f)| nah(&f.ring)).flat_map(|(i, f)| {
            f.stufen.iter().map(move |s| Kanten { ring: s.ring.clone(), teil: i as u32 + 1 })
        });
        let mut reihen = vec![Reihe { name: "Fundamente".into(), teile: teile.collect(), rand: aussen.clone() }];
        if matches!(seite, Seite::Unten | Seite::Rechts) {
            let teile = hier.iter().map(|a| Kanten { ring: a.umriss.clone(), teil: a.nummer() }).collect();
            reihen.insert(0, Reihe { name: "Aussparungen".into(), teile, rand: platten.clone() });
            // Der Überstand der Fundamente vor der Platte.
            if !g.fundamente.is_empty() && !platten.is_empty() {
                let teile = g.platten.iter().map(|p| Kanten { ring: p.umriss.clone(), teil: 0 }).collect();
                reihen.push(Reihe { name: "Bodenplatte".into(), teile, rand: aussen.clone() });
            }
        }
        b.ketten(seite, u, &aussen, &reihen);
    }
    messstellen(&mut b, &g, u);
    tabellen(&mut b, &g);

    b.z.offen.extend(g.offen.iter().cloned());
    for a in hier.iter().filter(|a| !a.stand.fest()) {
        b.z.offen.push(format!("{}: {}.", a.nr, a.stand.titel()));
    }
    Ok(b.fertig())
}

fn fundament(b: &mut Blatt<'_>, f: &Fundament, i: usize) {
    b.umriss(&f.ring, Strichart::Voll, Stift::Tragend);
    b.linie("fundament", "Fundament", Strichart::Voll, Stift::Tragend);
    let r = f.achse[1] - f.achse[0];
    let lang = dot(r, r).sqrt();
    let u = if lang > 1e-9 { r * lang.recip() } else { Pt::new(1., 0.) };
    let v = quer(u) * (f.breite * 0.5);
    if f.form == Form::Strip {
        b.strecke(f.achse[0], f.achse[1], Strichart::Achse, Stift::Fein);
        b.linie("achse", "Achse", Strichart::Achse, Stift::Fein);
    }
    for s in f.stufen.iter().skip(1) {
        let p = f.achse[0] + u * s.von;
        b.strecke(p - v, p + v, Strichart::Voll, Stift::Ansicht);
        b.linie("stufe", "Stufe in der Fundamentsohle", Strichart::Voll, Stift::Ansicht);
    }
    let d = stift::lesbar(vec2(u.x as f32, u.y as f32));
    for (k, s) in f.stufen.iter().enumerate() {
        let anker = b.p(mitte(&s.ring));
        let mut zeilen = Vec::new();
        if k == 0 {
            zeilen.push(match f.form {
                Form::Strip => format!("{}  b {}", f.name, b.kurz(f.breite)),
                Form::Pad => format!("{}  {}/{}", f.name, b.kurz(f.breite), b.kurz(f.laenge)),
            });
        }
        zeilen.push(b.hoehe(Angabe::FundamentUnten, s.unterkante));
        // Schmale Streifen tragen ihre Angaben daneben.
        let ort = anker + stift::oben(d) * -(b.v.mm(f.breite * 0.5) + 4.5);
        b.schild(ort, &zeilen, d.angle(), &format!("fundament:{i}:{k}"), anker);
    }
}

fn leitungen(b: &mut Blatt<'_>, g: &Gruendung) {
    for (i, l) in g.leitungen.iter().enumerate() {
        let [p, q] = l.punkte;
        b.strecke(p, q, Strichart::Verdeckt, Stift::Tragend);
        b.linie("grundleitung", "Grundleitung mit Rohrsohle", Strichart::Verdeckt, Stift::Tragend);
        let (a, e) = (b.p(p), b.p(q));
        let anker = a + (e - a) * 0.5;
        let r = stift::lesbar((e - a).normalized());
        let gefaelle = (l.sohle[0] - l.sohle[1]).abs() / p.dist(q) * 100.;
        let zeilen = [
            format!("{}  Ø {}", l.name, b.kurz(l.durchmesser)),
            format!("Sohle {} / {}", hoehe::text(l.sohle[0], &b.stil), hoehe::text(l.sohle[1], &b.stil)),
            if gefaelle < 0.005 { "ohne Gefälle".into() } else { format!("Gefälle {} %", b.zahl(gefaelle, 2)) },
        ];
        b.schild(anker + stift::oben(r) * 6., &zeilen, r.angle(), &format!("grundleitung:{i}"), anker);
        if gefaelle < 0.005 {
            b.z.offen.push(format!("{}: kein Gefälle im Modell.", l.name));
        }
    }
    let n = g.drainage.len();
    for (i, (p, sohle)) in g.drainage.iter().enumerate() {
        let (q, _) = g.drainage[(i + 1) % n];
        b.strecke(*p, q, Strichart::Achse, Stift::Schnitt);
        b.linie("drainage", "Drainage mit Rohrsohle", Strichart::Achse, Stift::Schnitt);
        let anker = b.p(*p);
        let text = format!("Sohle {}", hoehe::text(*sohle, &b.stil));
        b.schild(anker + vec2(0., -4.), &[text], 0., &format!("drainage:{i}"), anker);
    }
}

/// Beide Kanten jedes Fundaments müssen in beiden Richtungen bemaßt sein.
fn messstellen(b: &mut Blatt<'_>, g: &Gruendung, u: Pt) {
    for (i, f) in g.fundamente.iter().enumerate() {
        let ort = b.p(mitte(&f.ring));
        for r in [u, quer(u)] {
            for (bei, kante) in spanne(&f.ring, r).into_iter().zip(["Anfang", "Ende"]) {
                let was = format!("{}, {kante}", f.name);
                b.z.angaben.zu_messen.push(Messstelle { was, richtung: r, bei, teil: i as u32 + 1, ort, ziel: None });
            }
        }
    }
}

fn tabellen(b: &mut Blatt<'_>, g: &Gruendung) {
    let absolut = |b: &Blatt<'_>, z: f64| g.projektnull.map_or_else(|| "offen".into(), |n| b.zahl(n + z, 3));
    let mut ort = b.unten() + vec2(0., 8.);
    if !g.fundamente.is_empty() {
        let mut zeilen = Vec::new();
        for f in &g.fundamente {
            for (k, s) in f.stufen.iter().enumerate() {
                let erste = |t: String| if k == 0 { t } else { String::new() };
                zeilen.push(vec![
                    erste(f.name.clone()),
                    erste(f.form.name().into()),
                    erste(b.mass(f.breite)),
                    b.mass(s.bis - s.von),
                    b.mass(f.oberkante - s.unterkante),
                    erste(hoehe::text(f.oberkante, &b.stil)),
                    hoehe::text(s.unterkante, &b.stil),
                    absolut(b, s.unterkante),
                    erste(b.zahl(f.beton, 3)),
                ]);
            }
        }
        let mut summe = vec![String::new(); 9];
        summe[0] = "Summe".into();
        summe[8] = b.zahl(g.beton_fundamente(), 3);
        zeilen.push(summe);
        let spalten = [
            wort("Fundament"),
            wort("Art"),
            wert("Breite"),
            wert("Länge"),
            wert("Höhe"),
            wert("Oberkante"),
            wert("Unterkante"),
            wert("UK absolut in m"),
            wert("Beton in m³"),
        ];
        ort.y = b.tabelle(ort, "Fundamente", &spalten, &zeilen).bottom() + 8.;
    }
    if !g.platten.is_empty() {
        let zeile = |p: &super::gruendung::Bodenplatte| {
            vec![
                p.name.clone(),
                b.mass(p.dicke()),
                hoehe::text(p.z[1], &b.stil),
                hoehe::text(p.z[0], &b.stil),
                absolut(b, p.z[0]),
                b.zahl(p.flaeche, 2),
                b.zahl(p.beton, 3),
            ]
        };
        let zeilen: Vec<Vec<String>> = g.platten.iter().map(zeile).collect();
        let spalten = [
            wort("Platte"),
            wert("Dicke"),
            wert("Oberkante roh"),
            wert("Unterkante"),
            wert("UK absolut in m"),
            wert("Fläche in m²"),
            wert("Beton in m³"),
        ];
        b.tabelle(ort, "Bodenplatte", &spalten, &zeilen);
    }
}
