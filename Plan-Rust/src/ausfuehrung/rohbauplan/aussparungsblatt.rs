//! Aussparungsplan eines Geschosses mit Liste: Durchbrüche in Wänden,
//! Unterzügen und der Decke darüber, im untersten Geschoss auch in der
//! Bodenplatte.
use super::aussparung::{aussparungen, platte_name, Aussparung, Bezug, Traeger};
use super::blatt::{hauptrichtung, mitte, wert, wort, Blatt, Kanten, Reihe, Seite, Spalte};
use super::{
    plattenkante,
    rohwand::{dot, quer, waende, Rohwand},
};
use crate::{
    ausbau::geometrie as flaechen,
    ausfuehrung::{
        hoehe::{self, Angabe},
        stift::{Stift, Strichart},
    },
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Pt},
    planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
};
use crate::text::anordnung::Spielraum;
use eframe::egui::{vec2, Rect};

pub(crate) static BLATTART: Blattart = Blattart {
    name: "aussparungsplan",
    kuerzel: "AP",
    massstaebe: &[50, 100],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: true,
};

/// Dauerhafte Kennung des Geschosses, dieselbe wie bei seiner Platte.
pub(super) fn schluessel(b: &Book, ix: usize) -> String {
    b.identity.key(&format!("slab/{ix}"))
}
fn geschoss(b: &Book, objekt: &str) -> Option<usize> {
    (0..b.house.as_ref()?.levels.len()).find(|ix| schluessel(b, *ix) == objekt)
}
fn titel(m: &Meta, b: &Book, objekt: &str) -> String {
    let art = m.t("Aussparungsplan", "Pianta forometrie", "Openings plan", "Plan des réservations");
    format!("{art}  ·  {}", geschoss(b, objekt).map_or_else(|| "Geschoss".into(), |ix| b.level_label(ix, m.lang, true)))
}
fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    let liste = aussparungen(doc, b);
    (0..b.house.as_ref().map_or(0, |h| h.levels.len()))
        .filter(|ix| liste.im_geschoss(*ix).next().is_some())
        .map(|ix| Angebot { objekt: schluessel(b, ix), massstab: 50, im_satz: true })
        .collect()
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let ix = geschoss(v.book, v.objekt).ok_or("Dieses Geschoss gibt es im Modell nicht mehr.")?;
    let h = v.book.house.as_ref().ok_or("Das Gebäude hat noch keine Geschosse.")?;
    let liste = aussparungen(v.doc, v.book);
    let hier: Vec<&Aussparung> = liste.im_geschoss(ix).collect();
    if hier.is_empty() {
        return Err("In diesem Geschoss gibt es keine Aussparungen.".into());
    }
    let waende = waende(h.doc(v.doc, ix), v.book, h.levels[ix].clear);
    let kante = |ix| plattenkante::umriss(v.doc, v.book, ix).ok_or("Der Umriss der Decke fehlt.");
    let (unten, oben) = (&kante(ix)?, &kante(ix + 1)?);
    let mut b = Blatt::neu(v, ix);

    b.waende(&waende, |w| &w.kern);
    b.umriss(unten, Strichart::Voll, Stift::Ansicht);
    b.linie("plattenrand", "Rand der Rohdecke im Geschoss", Strichart::Voll, Stift::Ansicht);
    b.umriss(oben, Strichart::Darueber, Stift::Ansicht);
    b.linie("decke-darueber", "Rand der Decke darüber", Strichart::Darueber, Stift::Ansicht);
    for t in v.book.tragwerk.traeger.values().filter(|t| t.ebene == ix) {
        b.umriss(&t.kontur(), Strichart::Verdeckt, Stift::Ansicht);
        b.linie("unterzug", "Unterzug oder Träger", Strichart::Verdeckt, Stift::Ansicht);
        let anker = b.p((t.a + t.b) * 0.5);
        b.schild(anker + vec2(0., -5.), &[t.kennung()], 0., &format!("traeger:{}", t.id), anker);
    }
    for s in v.book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
        let stoff = super::schalblatt::baustoff(crate::stuetze::stoff(&s.stoff).as_ref());
        b.schnitt(&flaechen::aus_kontur(&s.kontur()), stoff, Pt::new(1., 0.));
    }
    b.wandnamen(&waende, |w| &w.kern);
    for a in &hier {
        b.aussparung(a);
    }

    // Decke und Bodenplatte am Rand, Wände direkt an der Wand.
    let platte = |p: usize, umriss: &[Pt]| {
        let teile = hier.iter().filter(|a| a.bauteil == Traeger::Platte(p));
        Reihe {
            name: platte_name(v.book, p),
            teile: teile.map(|a| Kanten { ring: a.umriss.clone(), teil: a.nummer() }).collect(),
            rand: umriss.to_vec(),
        }
    };
    let aussen: Vec<Pt> = unten.iter().chain(oben).copied().collect();
    for seite in [Seite::Unten, Seite::Rechts] {
        let mut reihen = vec![platte(ix + 1, oben)];
        if ix == 0 {
            reihen.push(platte(0, unten));
        }
        b.ketten(seite, hauptrichtung(unten), &aussen, &reihen);
    }
    wandketten(&mut b, &hier, &waende, mitte(unten));
    let u = hauptrichtung(unten);
    for a in &hier {
        // In Wand und Unterzug zählt die Lage längs des Bauteils.
        let richtungen = match a.bauteil {
            Traeger::Platte(_) => vec![u, quer(u)],
            _ => a.bezuege.iter().map(|x| x.richtung).collect(),
        };
        for r in richtungen {
            b.messen(&a.nr, &a.umriss, a.nummer(), r);
        }
    }

    let anker = b.p(mitte(unten));
    let roh = b.hoehe(Angabe::Rohdecke, h.z(ix) - h.levels[ix].plate.finish);
    b.schild(anker, &[v.book.level_name(ix), roh], 0., "geschoss", anker);
    // Die Angabe gilt für das ganze Geschoss und steht, wo Platz ist.
    let rand = unten.iter().fold(Rect::NOTHING, |r, p| r.union(Rect::from_pos(b.p(*p))));
    b.z.bild.spielraum(Spielraum::Raum(rand.shrink(6.)));

    let zeilen: Vec<Vec<String>> = hier.iter().map(|a| zeile(&b, a)).collect();
    let ort = b.unten() + vec2(0., 8.);
    b.tabelle(ort, &format!("Aussparungsliste {}", v.book.level_name(ix)), &SPALTEN, &zeilen);
    offenes(&mut b, &hier, &waende);
    b.z.offen.extend(liste.offen.iter().cloned());
    Ok(b.fertig())
}

fn offenes(b: &mut Blatt<'_>, hier: &[&Aussparung], waende: &[Rohwand]) {
    let offen = &mut b.z.offen;
    for a in hier {
        if !a.stand.fest() {
            offen.push(format!("{}: {}.", a.nr, a.stand.titel()));
        }
        if a.gewerk.is_none() && a.rund.is_none() {
            offen.push(format!("{}: Gewerk offen.", a.nr));
        }
        if a.bezuege.is_empty() {
            offen.push(format!("{}: Maß zur Rohbaukante offen.", a.nr));
        }
    }
    offen.push("Schlitze sind im Modell nicht erfasst.".into());
    let namen = |f: &dyn Fn(&Rohwand) -> bool| {
        waende.iter().filter(|w| f(w)).map(Rohwand::name).collect::<Vec<_>>().join(", ")
    };
    let angenommen = namen(&|w| !w.belegt);
    if !angenommen.is_empty() {
        offen.push(format!("Wandaufbau nicht bestätigt: {angenommen}. Als Rohbau gilt die ganze Wanddicke."));
    }
}

/// Aussparungen zwischen denselben Rohbaukanten stehen in einer Kette.
fn wandketten(b: &mut Blatt<'_>, hier: &[&Aussparung], waende: &[Rohwand], innen: Pt) {
    struct Gemeinsam<'a> {
        traeger: Traeger,
        bezug: &'a Bezug,
        stationen: Vec<(f64, u32)>,
    }
    let mut ketten: Vec<Gemeinsam<'_>> = Vec::new();
    for a in hier.iter().filter(|a| !matches!(a.bauteil, Traeger::Platte(_))) {
        for x in &a.bezuege {
            let [von, links, rechts, bis] = x.stationen();
            let stationen = [(von, 0), (links, a.nummer()), (rechts, a.nummer()), (bis, 0)];
            match ketten.iter_mut().find(|k| k.traeger == a.bauteil && k.bezug.null.dist(x.null) < 1e-6) {
                Some(k) => k.stationen.extend(stationen),
                None => ketten.push(Gemeinsam {
                    traeger: a.bauteil,
                    bezug: x,
                    stationen: stationen.to_vec(),
                }),
            }
        }
    }
    for k in ketten {
        let halb = match k.traeger {
            Traeger::Wand(id) => waende.iter().find(|w| w.id == id).map_or(0., |w| w.kerndicke() * 0.5),
            _ => 0.3,
        };
        let v = quer(k.bezug.richtung);
        let seite = if dot(innen - k.bezug.null, v) < 0. { v * -1. } else { v };
        let name = match k.traeger {
            Traeger::Wand(id) => format!("W-{id:02} zwischen {} und {}", k.bezug.von, k.bezug.bis),
            _ => format!("{} bis {}", k.bezug.von, k.bezug.bis),
        };
        b.wandkette(&name, k.bezug.null, k.bezug.richtung, seite, b.v.mm(halb) + 9., &k.stationen);
    }
}

static SPALTEN: [Spalte; 11] = [
    wort("Nr."),
    wort("Bauteil"),
    wort("Lage ab Rohbaukante"),
    wert("Breite"),
    wert("Höhe/Länge"),
    wert("Tiefe"),
    wert("UK über Rohdecke"),
    wert("UK über ±0,00"),
    wort("Gewerk"),
    wort("Leitung"),
    wort("Zustimmung"),
];
/// Zeile der Aussparungsliste. Fehlendes steht als „offen“.
pub(super) fn zeile(b: &Blatt<'_>, a: &Aussparung) -> Vec<String> {
    let offen = || "offen".to_owned();
    let platte = matches!(a.bauteil, Traeger::Platte(_));
    let text = |(x, r): (&Bezug, &str)| {
        let ab = format!("{} ab {}", b.mass(x.mass[0]), x.von);
        if platte { format!("{r} {ab}") } else { format!("{ab}, Rest {} bis {}", b.mass(x.mass[2]), x.bis) }
    };
    let lage: Vec<String> = a.bezuege.iter().zip(["X", "Y"]).map(text).collect();
    vec![
        a.nr.clone(),
        a.bauteil_name.clone(),
        if lage.is_empty() { offen() } else { lage.join(", ") },
        if a.rund.is_some() { format!("Rohr Ø {}", b.mass(a.breite)) } else { b.mass(a.breite) },
        if a.rund.is_some() { offen() } else { b.mass(a.hoehe) },
        a.tiefe.map_or_else(offen, |t| b.mass(t)),
        match a.ueber_rohdecke {
            Some(z) => b.mass(z),
            None if platte => "–".into(),
            None => offen(),
        },
        a.unterkante.map_or_else(offen, |z| hoehe::text(z, &b.stil)),
        a.gewerk.map_or_else(offen, str::to_owned),
        a.leitung.clone(),
        a.stand.titel(),
    ]
}
