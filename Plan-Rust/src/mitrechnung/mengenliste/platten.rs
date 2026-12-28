//! Geschossplatten, Fußbodenaufbau, Dachplatte und mehrschichtige Decken.
use super::{zahl, Einheit::*, Posten, Umgebung};
use crate::{
    baukoerper::{gruendung::Base, Kind as Koerper},
    gebaeude::Plate,
    kern::Pt,
    platte::{self, balken, boden, decke},
};

pub(super) fn umfang(ring: &[Pt]) -> f64 {
    ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| a.dist(*b)).sum()
}

/// Betonplatte mit Volumen, Fläche und Randlänge.
pub(super) fn betonplatte(p: Posten, ring: &[Pt], dicke: f64, brutto: f64, abzug: f64) -> Posten {
    let netto = (brutto - abzug).max(0.);
    let mut p = p.aus("Stahlbeton").dick(dicke).auch(netto, Quadratmeter).auch(umfang(ring), Meter);
    (p.menge, p.einheit) = (netto * dicke, Kubikmeter);
    let minus = if abzug > 1e-9 { format!(" − {} m² Aussparungen", zahl(abzug, 3)) } else { String::new() };
    p.weil(format!("({} m²{minus}) × {} mm", zahl(brutto, 3), zahl(dicke * 1000., 0)))
}

pub(super) fn geschossplatte(u: &Umgebung) -> Vec<Posten> {
    let Some(h) = &u.book.house else { return Vec::new() };
    let Some(f) = h.levels.get(u.ix) else { return Vec::new() };
    let plate = &f.plate;
    let kennung = u.kennung(&format!("slab/{}", u.ix));
    let abzug = crate::mengen::plattenabzug(h, u.book, u.ix);
    let brutto = platte::flaeche(&plate.outline);
    if let Some(b) = &plate.holz {
        return balkendecke(u, &kennung, plate, b, (brutto - abzug).max(0.));
    }
    let g = &u.book.volumes.footings;
    // Ohne eigene Angabe liegt die unterste Platte auf dem Boden, wenn darunter
    // kein Keller steht.
    let unten = u.ix == 0
        && g.bases.is_empty()
        && u.book.volumes.bodies.iter().all(|v| v.kind == Koerper::Roof);
    let (art, name) = if unten || g.is_base(&Base::floor(u.book, u.ix)) {
        ("gruendung/bodenplatte", "Bodenplatte")
    } else {
        ("decke/platte", "Geschossdecke")
    };
    vec![betonplatte(
        Posten::neu(kennung, u.ix, art, name, (0., Kubikmeter)),
        &plate.outline,
        plate.slab,
        brutto,
        abzug,
    )]
}

fn balkendecke(u: &Umgebung, kennung: &str, plate: &Plate, b: &balken::Balkenlage, netto: f64) -> Vec<Posten> {
    let Some(h) = &u.book.house else { return Vec::new() };
    let lage = b.verlegen(&plate.outline, &balken::im_geschoss(h, u.book, u.ix));
    b.posten(&lage, netto)
        .into_iter()
        .map(|p| {
            let (art, name, stoff) = match p.teil {
                balken::Teil::Untersicht => ("decke/untersicht", "Untersicht", "Untersicht"),
                balken::Teil::Balken => ("decke/balken", "Deckenbalken", "Bauholz"),
                balken::Teil::Fuellung => ("decke/fuellung", "Füllung zwischen den Balken", "Dämmung"),
                balken::Teil::Beplankung => ("decke/beplankung", "Beplankung", "Holzwerkstoff"),
            };
            let neu = |menge| Posten::neu(kennung, u.ix, art, format!("Holzbalkendecke · {name}"), menge).aus(stoff);
            if p.teil == balken::Teil::Balken {
                neu((p.volumen, Kubikmeter)).auch(p.laufmeter, Meter).auch(p.flaeche, Quadratmeter).weil(format!(
                    "{} m Balken, Achsabstand {} mm",
                    zahl(p.laufmeter, 2),
                    zahl(b.abstand * 1000., 0)
                ))
            } else {
                neu((p.flaeche, Quadratmeter)).auch(p.volumen, Kubikmeter).dick(p.dicke)
            }
        })
        .collect()
}

pub(super) fn fussboden(u: &Umgebung) -> Vec<Posten> {
    let Some(h) = &u.book.house else { return Vec::new() };
    let Some(f) = h.levels.get(u.ix) else { return Vec::new() };
    let (plan, plate) = (u.plan(), &f.plate);
    let kennung = u.kennung(&format!("floor/{}", u.ix));
    if plate.finish <= 0. {
        return Vec::new();
    }
    let Some(layout) = boden::layout(plan, u.book, plate, &h.loecher(u.ix)) else {
        return vec![Posten::neu(kennung, u.ix, "boden/aufbau", "Fußbodenaufbau", (0., Quadratmeter))
            .fehlt("Der Fußbodenaufbau lässt sich mit diesem Grundriss noch nicht bestimmen.")];
    };
    // Eigene Fußböden aus dem Ausbau liegen in derselben Zone. Sie ersetzen den
    // allgemeinen Aufbau auf ihrer Fläche.
    let eigene = super::ausbau::bodenflaeche(u);
    let mut out = Vec::new();
    let arten = [
        ("boden/belag", "Bodenbelag"),
        ("boden/estrich", "Estrich"),
        ("boden/trittschall", "Trittschalldämmung"),
    ];
    let mut dazu = |art, name: String, stoff: Option<&str>, dicke: f64, flaeche: f64, weg: f64| {
        if dicke <= 1e-8 {
            return;
        }
        let mut p = Posten::neu(kennung.clone(), u.ix, art, name, (flaeche - weg, Quadratmeter)).dick(dicke);
        p.baustoff = stoff.map(str::to_owned);
        p.herleitung = if weg > 1e-9 {
            format!("{} m² zwischen den Wänden − {} m² eigene Fußböden", zahl(flaeche, 3), zahl(weg, 3))
        } else {
            "Fläche zwischen den Wänden mit Türdurchgängen, ohne Treppenlöcher".into()
        };
        out.push(p);
    };
    for (nr, ((art, name), (dicke, flaeche))) in
        arten.into_iter().zip(crate::mengen::bodenschichten(plate, &layout)).enumerate()
    {
        let felder = (nr == 0 && eigene <= 1e-9)
            .then(|| boden::belag::split(plan, u.book, u.ix, &layout.floor))
            .flatten();
        match felder {
            Some(felder) => {
                for x in felder {
                    let stoff = (!x.name.is_empty()).then_some(x.name.as_str());
                    let titel = stoff.map_or_else(|| name.to_owned(), |s| format!("{name} · {s}"));
                    dazu(art, titel, stoff, dicke, x.field.area(), 0.);
                }
            }
            None => dazu(art, name.into(), None, dicke, flaeche, eigene.min(flaeche)),
        }
    }
    // Die Wandschichten laufen bis zur Rohdecke durch.
    for l in &layout.layers {
        let hoehe = if l.raised { plate.top } else { plate.finish };
        out.push(
            Posten::neu(
                kennung.clone(),
                u.ix,
                "wand/fuss",
                format!("Wandfuß · {}", l.material),
                (l.field.area() * hoehe, Kubikmeter),
            )
            .aus(l.material)
            .weil(format!("{} m² Grundfläche × {} mm Bodenaufbau", zahl(l.field.area(), 3), zahl(hoehe * 1000., 0))),
        );
    }
    out
}

pub(super) fn dachplatte(u: &Umgebung) -> Vec<Posten> {
    let Some(h) = &u.book.house else { return Vec::new() };
    let p = Posten::neu(
        u.kennung("roof-slab"),
        h.levels.len().saturating_sub(1),
        "dach/platte",
        "Dachplatte",
        (0., Kubikmeter),
    );
    // BIM-24, BIM-37: Dacheinbauten und Schornsteine öffnen sie.
    let abzug = crate::dacheinbau::platte::abzug(u.book);
    let abzug = crate::dacheinbau::platte::abzug(u.book); // BIM-24
    vec![betonplatte(p, &h.roof.outline, h.roof.slab, platte::flaeche(&h.roof.outline), abzug)]
}

/// BIM-12 · Eigene Decken mit Schichtfolge.
pub(super) fn schichtdecken(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for d in u.book.decken.liste.values() {
        let kennung = format!("decke/{}", d.id);
        let mengen = match decke::geometrie::mengen(d) {
            Ok(m) => m,
            Err(e) => {
                out.push(Posten::neu(kennung, d.ebene, "decke/platte", d.typ.titel(), (0., Quadratmeter)).fehlt(e));
                continue;
            }
        };
        for m in mengen {
            let art = match m.rolle {
                decke::Rolle::Unterdecke => "decke/untersicht",
                decke::Rolle::Tragschicht => "decke/platte",
                decke::Rolle::Trittschall => "boden/trittschall",
                decke::Rolle::Estrich => "boden/estrich",
                decke::Rolle::Belag => "boden/belag",
            };
            let rolle = decke::baustoff(&m.stoff).map(|s| s.role.as_str());
            let stoff = match rolle {
                Some("REINFORCED_CONCRETE") => "Stahlbeton",
                Some("CLT") => "Brettsperrholz",
                _ => m.baustoff.as_str(),
            };
            let mittel = if m.flaeche > 1e-9 { m.volumen / m.flaeche } else { 0. };
            let p = Posten::neu(
                kennung.clone(),
                d.ebene,
                art,
                format!("Decke {} · {}", d.id, m.baustoff),
                (m.flaeche, Quadratmeter),
            );
            out.push(p.aus(stoff).dick(mittel).auch(m.volumen, Kubikmeter).auch(m.masse, Kilogramm).weil(format!(
                "Schicht {} von {}, mittlere Dicke {} mm",
                m.schicht + 1,
                d.schichten(),
                zahl(mittel * 1000., 0)
            )));
        }
    }
    out
}
