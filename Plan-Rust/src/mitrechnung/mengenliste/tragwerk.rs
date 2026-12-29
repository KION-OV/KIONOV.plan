//! Stützen, Träger, Fundamente, Treppen, Rampen und Schächte.
use super::{zahl, Einheit::*, Posten, Umgebung};
use crate::{
    erschliessung::{Gelaender, Koerper},
    stuetze::{self, Hoehen, Schraffur},
    treppe::form::Bauart,
};

/// Baustoff eines Stabs und seine Rohdichte in kg/m³.
fn stoff(schluessel: &str) -> (String, Option<f64>) {
    let Some(s) = stuetze::stoff(schluessel) else { return (schluessel.to_owned(), None) };
    let name = match s.schraffur {
        Schraffur::Beton => "Stahlbeton".into(),
        Schraffur::Holz => "Brettschichtholz".into(),
        Schraffur::Stahl => "Stahl".into(),
        Schraffur::Diagonal => s.name,
    };
    (name, Some(s.rho))
}

pub(super) fn staebe(u: &Umgebung) -> Vec<Posten> {
    let (t, h) = (&u.book.tragwerk, Hoehen::aus(u.book));
    let stab = |art: &str, ebene, kennung: String, q: String, s: &str, laenge: f64, volumen: f64| {
        let (name, rho) = stoff(s);
        let mut p = Posten::neu(format!("tragwerk/{kennung}"), ebene, art, format!("{kennung} · {q}"), (volumen, Kubikmeter))
            .aus(name)
            .auch(laenge, Meter)
            .weil(format!("Querschnitt {q}, {} m lang", zahl(laenge, 3)));
        if let Some(rho) = rho {
            p = p.auch(volumen * rho, Kilogramm);
        }
        p
    };
    let stuetzen = t.stuetzen.values().map(|s| {
        stab("tragwerk/stuetze", s.ebene, s.kennung(), s.querschnitt.text(), &s.stoff, s.laenge(&h), s.volumen(&h))
    });
    let traeger = t.traeger.values().map(|s| {
        // KOD-06: hergestellte Durchbrüche
        let offen = crate::durchbruch::traegerabzug(u.book, s, &h);
        let p = stab("tragwerk/traeger", s.ebene, s.kennung(), s.querschnitt.text(), &s.stoff, s.laenge(), s.volumen() - offen);
        if offen > 0. {
            let q = s.querschnitt.text();
            return p.weil(format!("Querschnitt {q}, {} m lang, abzüglich {} m³ Durchbruch", zahl(s.laenge(), 3), zahl(offen, 4)));
        }
        p
    });
    stuetzen.chain(traeger).collect()
}

pub(super) fn fundamente(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for f in &u.book.volumes.footings.items {
        let art = match f.form {
            crate::baukoerper::gruendung::Form::Strip => "gruendung/streifenfundament",
            crate::baukoerper::gruendung::Form::Pad => "gruendung/einzelfundament",
        };
        let name = format!("{} {}", f.form.name(), f.label);
        let kennung = format!("fundament/{}", f.id);
        let ebene = match f.base.resolve(u.book) {
            Ok(at) => at.level,
            Err(e) => {
                out.push(Posten::neu(kennung, 0, art, name, (0., Kubikmeter)).fehlt(e));
                continue;
            }
        };
        let teile = f.parts();
        let volumen: f64 = teile.iter().map(|p| (p.end - p.start) * f.width * p.depth).sum();
        let laenge: f64 = teile.iter().map(|p| p.end - p.start).sum();
        out.push(
            Posten::neu(kennung, ebene, art, name, (volumen, Kubikmeter))
                .aus("Stahlbeton")
                .auch(laenge * f.width, Quadratmeter)
                .auch(laenge, Meter)
                .weil(format!("{} × {} m, {} Abschnitte mit eigener Höhe", zahl(laenge, 3), zahl(f.width, 3), teile.len())),
        );
    }
    out
}

pub(super) fn treppen(u: &Umgebung) -> Vec<Posten> {
    let Some(h) = &u.book.house else { return Vec::new() };
    let mut out = Vec::new();
    for s in h.stairs.iter().filter(|s| s.lower + 1 < h.levels.len()) {
        let m = s.mengen(h);
        let kennung = u.kennung(&format!("stair/{}", s.kennung().schluessel()));
        let bauart = s.art.bauart;
        let name = format!("{} · {}", bauart.label(), s.art.form.label());
        let (art, stoff) = match bauart {
            Bauart::Massiv => ("treppe/massiv", "Stahlbeton"),
            Bauart::Holz => ("treppe/holz", "Holz"),
            Bauart::Stahl => ("treppe/stahl", "Stahl"),
        };
        out.push(
            Posten::neu(&kennung, s.lower, art, &name, (m.volumen, Kubikmeter))
                .aus(stoff)
                .auch(m.steigungen as f64, Stueck)
                .auch(m.steigungen as f64 * s.width, Meter)
                .auch(m.trittflaeche + m.podestflaeche, Quadratmeter)
                .weil(format!("{} Steigungen, {} m breit", m.steigungen, zahl(s.width, 2))),
        );
        // Der Belag gehört bei Holz- und Stahltreppen zur Stufe.
        if bauart == Bauart::Massiv {
            out.push(
                Posten::neu(
                    &kennung,
                    s.lower,
                    "treppe/belag",
                    format!("{name} · Belag"),
                    (m.trittflaeche + m.podestflaeche, Quadratmeter),
                )
                .weil("Trittflächen und Podeste im Grundriss, ohne Setzstufen"),
            );
        }
        out.push(
            Posten::neu(&kennung, s.lower, "treppe/gelaender", format!("{name} · Geländer"), (m.gelaender, Meter))
                .weil("Wahre Länge entlang der Treppe"),
        );
    }
    out
}

pub(super) fn erschliessung(u: &Umgebung) -> Vec<Posten> {
    let (e, h) = (&u.book.erschliessung, Hoehen::aus(u.book));
    let mut out = Vec::new();
    for r in e.rampen.values() {
        let (a, kennung) = (&r.angabe, format!("erschliessung/{}", r.bauteil().kennung()));
        let neu = |art: &str, name: String, menge| Posten::neu(&kennung, a.von, art, name, menge);
        let v = match a.verlauf(&h) {
            Ok(v) => v,
            Err(e) => {
                out.push(neu("rampe/platte", r.titel(), (0., Kubikmeter)).fehlt(e));
                continue;
            }
        };
        let volumen: f64 = v.koerper(a.dicke).iter().map(Koerper::volumen).sum();
        out.push(
            neu("rampe/platte", r.titel(), (volumen, Kubikmeter))
                .aus("Stahlbeton")
                .dick(a.dicke)
                .auch(v.belag(), Quadratmeter)
                .weil("Rampenplatte und Podeste"),
        );
        out.push(neu("rampe/belag", format!("{} · Belag", r.titel()), (v.belag(), Quadratmeter)).weil("Geneigte Oberfläche"));
        let art = match a.gelaender {
            Gelaender::Keins => continue,
            Gelaender::Handlauf { .. } => ("rampe/handlauf", "Handlauf"),
            Gelaender::Gelaender { .. } => ("rampe/gelaender", "Geländer"),
        };
        out.push(neu(art.0, format!("{} · {}", r.titel(), art.1), (v.seitenlaenge(), Meter)).weil("Beide Seiten"));
    }
    for s in e.schaechte.values() {
        let (a, kennung) = (&s.angabe, format!("erschliessung/{}", s.bauteil().kennung()));
        for i in a.von..=a.bis {
            out.push(
                Posten::neu(&kennung, i, "schacht/wand", format!("{} · Wände", s.titel()), (a.wandvolumen(i, &h), Kubikmeter))
                    .aus("Stahlbeton")
                    .dick(a.wand)
                    .weil("Schachtwände in diesem Geschoss, ohne Türen"),
            );
        }
        if let Some(z) = &a.aufzug {
            out.push(
                Posten::neu(&kennung, a.von, "schacht/aufzug", format!("{} · Aufzug", s.titel()), (1., Stueck))
                    .weil(format!("{} Halte", z.halte.len())),
            );
        }
    }
    out
}
