//! Schalplan einer Stahlbetondecke. Die Deckenkante und alles in der Decke ist
//! ausgezogen, Unterzüge darunter sind gestrichelt. Tragende Wände und Stützen
//! unter der Decke sind geschnitten.
use super::aussparung::{aussparungen, Aussparung, Traeger};
use super::blatt::{hauptrichtung, mitte, spanne, wert, wort, Blatt, Kanten, Reihe, Seite, KNAPP};
use super::decke::{decke, decken, name, Decke};
use super::rohwand::{dot, quer, Tragend};
use crate::{
    ausbau::geometrie as flaechen,
    ausfuehrung::{
        hoehe::{self, Angabe},
        mass,
        schraffur::Baustoff,
        stift::{self, Stift, Strichart},
    },
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Pt},
    planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
    stuetze::{Schraffur, Stoff},
};
use eframe::egui::vec2;

pub(crate) static BLATTART: Blattart = Blattart {
    name: "schalplan",
    kuerzel: "SP",
    massstaebe: &[50, 100],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: true,
};

fn titel(m: &Meta, b: &Book, objekt: &str) -> String {
    let art = m.t("Schalplan", "Pianta casseri", "Formwork plan", "Plan de coffrage");
    format!("{art}  ·  {}", name(b, objekt).unwrap_or_else(|| "Decke".into()))
}
fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    decken(b).into_iter().map(|(objekt, _)| Angebot { objekt, massstab: 50, im_satz: true }).collect()
}
pub(super) fn baustoff(s: Option<&Stoff>) -> Option<Baustoff> {
    s.and_then(|s| match s.schraffur {
        Schraffur::Beton => Some(Baustoff::Stahlbeton),
        Schraffur::Stahl => Some(Baustoff::Stahl),
        Schraffur::Holz => Some(Baustoff::HolzQuer),
        _ => Baustoff::aus_name(&s.name),
    })
}
/// Stelle in der Decke für Dicke und Höhen: Mitte des größten Dreiecks der
/// Nettofläche.
fn freie_stelle(d: &Decke) -> Pt {
    let inhalt = |[a, b, c]: &[Pt; 3]| ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs();
    let t = flaechen::dreiecke(&d.netto).into_iter().max_by(|a, b| inhalt(a).total_cmp(&inhalt(b)));
    match t {
        Some([a, b, c]) => (a + b + c) * (1. / 3.),
        None => mitte(&d.umriss),
    }
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let d = decke(v.doc, v.book, v.objekt)?;
    let liste = aussparungen(v.doc, v.book);
    let mut b = Blatt::neu(v, d.ix - 1);

    b.waende(&d.waende, |w| &w.kopf);
    for s in &d.stuetzen {
        b.schnitt(&flaechen::aus_kontur(&s.kontur), baustoff(s.stoff.as_ref()), Pt::new(1., 0.));
    }
    for t in &d.unterzuege {
        b.umriss(&t.kontur, Strichart::Verdeckt, Stift::Schnitt);
        b.linie("unterzug", "Unterzug oder Träger unter der Decke", Strichart::Verdeckt, Stift::Schnitt);
    }
    b.umriss(&d.umriss, Strichart::Voll, Stift::Tragend);
    b.linie("deckenrand", "Deckenrand, Rohbaukante", Strichart::Voll, Stift::Tragend);
    for o in d.oeffnungen.iter().filter(|o| !o.durchbruch) {
        b.umriss(&o.ring, Strichart::Voll, Stift::Schnitt);
        b.diagonalen(&o.ring);
        b.linie("oeffnung", "Rand einer Deckenöffnung", Strichart::Voll, Stift::Schnitt);
    }
    for f in &d.felder {
        b.umriss(&f.ring, Strichart::Voll, Stift::Ansicht);
        for l in &f.loecher {
            b.umriss(l, Strichart::Voll, Stift::Ansicht);
        }
        b.linie("absatz", "Absatz oder Feld mit eigener Höhe", Strichart::Voll, Stift::Ansicht);
    }
    let hier: Vec<&Aussparung> = liste
        .teile
        .iter()
        .filter(|a| match a.bauteil {
            Traeger::Platte(ix) => ix == d.ix,
            Traeger::Unterzug(id) => d.unterzuege.iter().any(|t| t.id == id),
            Traeger::Wand(_) => false,
        })
        .collect();
    beschriften(&mut b, &d);
    for a in &hier {
        b.aussparung(a);
    }
    ketten(&mut b, &d, &hier);
    mengen(&mut b, &d);

    b.z.offen.extend(d.offen.iter().cloned());
    for a in hier.iter().filter(|a| !a.stand.fest()) {
        b.z.offen.push(format!("{}: {}.", a.nr, a.stand.titel()));
    }
    Ok(b.fertig())
}

/// Kleine Überstände des Deckenrands über die Wände darunter, in Millimetern.
fn ueberstaende(d: &Decke) -> Vec<i64> {
    let u = hauptrichtung(&d.umriss);
    let mut out = Vec::new();
    for r in [u, quer(u)] {
        let rand = spanne(&d.umriss, r);
        for w in d.waende.iter().filter(|w| w.tragend != Tragend::Nein && !w.kopf.is_empty() && !w.form && dot(w.u, r).abs() < 0.17) {
            let kante = spanne(&w.feld(0., w.laenge()), r);
            out.extend([kante[0] - rand[0], rand[1] - kante[1]].into_iter().filter(|x| (0.0006..KNAPP).contains(x)).map(mass::mm));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn beschriften(b: &mut Blatt<'_>, d: &Decke) {
    let anker = b.p(freie_stelle(d));
    let mut zeilen = vec![
        d.name.clone(),
        format!("d = {}", b.mass(d.dicke())),
        b.hoehe(Angabe::Rohdecke, d.z[1]),
        b.hoehe(Angabe::RohdeckeUnten, d.z[0]),
        d.beton.clone().unwrap_or_else(|| "Beton offen".into()),
    ];
    let vor = ueberstaende(d);
    if let (Some(a), Some(z)) = (vor.first(), vor.last()) {
        let bis = if a == z { mass::klartext(*a, &b.stil) } else { format!("{} bis {}", mass::klartext(*a, &b.stil), mass::klartext(*z, &b.stil)) };
        zeilen.push(format!("Deckenrand {bis} vor der Wand"));
    }
    b.schild(anker, &zeilen, 0., "decke", anker);
    b.wandnamen(&d.waende, |w| &w.kopf);
    for t in &d.unterzuege {
        let r = t.achse[1] - t.achse[0];
        let anker = b.p(t.achse[0] + r * 0.75);
        let r = stift::lesbar(vec2(r.x as f32, r.y as f32).normalized());
        let ort = anker + stift::oben(r) * (b.v.mm(t.breite * 0.5) + 4.5);
        let zeilen = [format!("{}  {}", t.name, t.querschnitt), b.hoehe(Angabe::UnterzugUnten, t.z[0])];
        b.schild(ort, &zeilen, r.angle(), &format!("traeger:{}", t.id), anker);
    }
    for s in &d.stuetzen {
        let anker = b.p(s.fuss);
        let zeilen = [format!("{}  {}", s.name, s.querschnitt)];
        b.schild(anker + vec2(-14., 8.), &zeilen, 0., &format!("stuetze:{}", s.id), anker);
    }
    for (i, o) in d.oeffnungen.iter().filter(|o| !o.durchbruch).enumerate() {
        let anker = b.p(mitte(&o.ring));
        b.schild(anker, std::slice::from_ref(&o.name), 0., &format!("oeffnung:{i}"), anker);
    }
    for (i, f) in d.felder.iter().enumerate() {
        let anker = b.p(mitte(&f.ring));
        let mut zeilen = vec![f.name.clone(), format!("d = {}", b.mass(f.dicke()))];
        zeilen.push(b.hoehe(Angabe::Rohdecke, f.z[1]));
        zeilen.push(b.hoehe(Angabe::RohdeckeUnten, f.z[0]));
        let absatz = f.z[1] - d.z[1];
        if absatz.abs() >= 0.0005 {
            zeilen.push(format!("Absatz {}", hoehe::text(absatz, &b.stil)));
        }
        b.schild(anker, &zeilen, 0., &format!("feld:{i}"), anker);
    }
}

fn ketten(b: &mut Blatt<'_>, d: &Decke, hier: &[&Aussparung]) {
    let u = hauptrichtung(&d.umriss);
    let reihe = |name: &str, teile: Vec<Kanten>| Reihe { name: name.into(), teile, rand: d.umriss.clone() };
    let durchbrueche: Vec<Kanten> = hier
        .iter()
        .filter(|a| matches!(a.bauteil, Traeger::Platte(_)))
        .map(|a| Kanten { ring: a.umriss.clone(), teil: a.nummer() })
        .collect();
    let offen = d.oeffnungen.iter().filter(|o| !o.durchbruch).map(|o| (&o.name, &o.ring));
    let felder = d.felder.iter().map(|f| (&f.name, &f.ring));
    let benannt: Vec<_> = offen.chain(felder).zip(1u32..).collect();
    let mut oeffnungen: Vec<Kanten> = benannt.iter().map(|((_, r), i)| Kanten { ring: (*r).clone(), teil: *i }).collect();
    let ohne_nummer = |ring: Vec<Pt>| Kanten { ring, teil: 0 };
    // Eine abgewinkelte Decke hat Kanten innerhalb ihrer Gesamtlänge.
    let n = d.umriss.len();
    if n > 4 {
        oeffnungen.extend((0..n).map(|i| ohne_nummer(vec![d.umriss[i], d.umriss[(i + 1) % n]])));
    }
    for seite in [Seite::Unten, Seite::Rechts] {
        let reihen = [reihe("Durchbrüche", durchbrueche.clone()), reihe("Öffnungen", oeffnungen.clone())];
        b.ketten(seite, u, &d.umriss, &reihen);
    }
    // Oben und links die Auflager: Wände quer zur Kette, Unterzüge, Stützen.
    for seite in [Seite::Oben, Seite::Links] {
        let r = seite.achsen(u)[0];
        let waende = d.waende.iter().filter(|w| w.tragend != Tragend::Nein && !w.kopf.is_empty() && !w.form);
        let quer = waende.filter(|w| dot(w.u, r).abs() < 0.17);
        let mut lager: Vec<Kanten> = quer.map(|w| Kanten { ring: w.feld(0., w.laenge()), teil: w.id }).collect();
        lager.extend(d.unterzuege.iter().map(|t| Kanten { ring: t.kontur.clone(), teil: t.id }));
        let stuetzen = d.stuetzen.iter().map(|s| Kanten { ring: s.kontur.clone(), teil: s.id }).collect();
        b.ketten(seite, u, &d.umriss, &[reihe("Stützen", stuetzen), reihe("Wände und Unterzüge", lager)]);
    }

    // Was der Polier einmessen muss, unabhängig von den Ketten oben.
    for r in [u, quer(u)] {
        for a in hier.iter().filter(|a| matches!(a.bauteil, Traeger::Platte(_))) {
            b.messen(&a.nr, &a.umriss, a.nummer(), r);
        }
        for ((name, ring), i) in &benannt {
            b.messen(name, ring, *i, r);
        }
        for s in &d.stuetzen {
            b.messen(&s.name, &s.kontur, s.id, r);
        }
    }
    for t in &d.unterzuege {
        let r = t.achse[1] - t.achse[0];
        b.messen(&t.name, &t.kontur, t.id, quer(r * dot(r, r).sqrt().max(1e-9).recip()));
    }
    for w in d.waende.iter().filter(|w| w.tragend == Tragend::Ja && !w.kopf.is_empty() && !w.form) {
        b.messen(&w.name(), &w.feld(0., w.laenge()), w.id, w.v);
    }
}

fn mengen(b: &mut Blatt<'_>, d: &Decke) {
    let m = &d.mengen;
    let zeile = |t: String, w: String| vec![t, w];
    let mut zeilen = vec![
        zeile("Deckenfläche ohne Öffnungen".into(), format!("{} m²", b.zahl(m.netto, 2))),
        zeile("Beton".into(), format!("{} m³", b.zahl(m.beton, 3))),
        zeile("Schalung Untersicht".into(), format!("{} m²", b.zahl(m.untersicht, 2))),
        zeile("Schalung Deckenrand".into(), format!("{} m²", b.zahl(m.deckenrand(), 2))),
        zeile("Schalung Öffnungsränder".into(), format!("{} m²", b.zahl(m.oeffnungen(), 2))),
        zeile("Schalung Decke gesamt".into(), format!("{} m²", b.zahl(m.schalung(), 2))),
    ];
    for t in d.unterzuege.iter().filter(|t| t.beton()) {
        zeilen.push(zeile(format!("{} Beton", t.name), format!("{} m³", b.zahl(t.volumen(), 3))));
        zeilen.push(zeile(format!("{} Schalung Seiten und Boden", t.name), format!("{} m²", b.zahl(t.schalung(), 2))));
    }
    let ort = b.unten() + vec2(0., 8.);
    b.tabelle(ort, &format!("Mengen {}", d.name), &[wort("Angabe"), wert("Menge")], &zeilen);
    if !d.felder.is_empty() {
        b.z.offen.push("Die Mengen gelten ohne Absätze und Felder mit eigener Höhe.".into());
    }
}
