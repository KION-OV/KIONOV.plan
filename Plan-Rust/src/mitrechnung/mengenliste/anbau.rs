//! Balkone, Vordächer, Wintergärten, Hallen und Tiefgaragen.
//!
//! Was schon als eigenes Bauteil im Projekt steht, zählt nur dort: Wände,
//! Fenster und Bodenplatte des Wintergartens, dazu Stützen und Binder.
use super::{platten::umfang, zahl, Einheit::*, Posten, Stufen, Umgebung, Zustand};
use crate::{
    balkon::{self, Gelaender, Lage, Teil},
    halle,
    vorbau::{
        self,
        mengen::{Position, Stoff},
    },
};
use std::collections::BTreeMap;

/// Baustoff von Glas und Zugstangen eines abgehängten Vordachs.
pub(crate) const GLASVORDACH: &str = "Glas an Zugstangen";

/// BIM-32 · Platte, Abdichtung, Belag, Geländer und Anschluss je Balkon.
pub(super) fn balkone(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    if u.book.balkone.is_empty() {
        return out;
    }
    for (b, koerper) in balkon::alle(u.doc, u.book) {
        let a = &b.angabe;
        let an = balkon::strecken(u.doc, u.book, a);
        let volumen = |t: Teil| koerper.iter().filter(|k| k.teil == t).map(balkon::Koerper::volumen).sum::<f64>();
        let kennung = format!("balkon/{}", b.id);
        let neu = |art: &str, name: &str, menge| Posten::neu(&kennung, a.ebene, art, format!("{} · {name}", b.titel()), menge);
        let (platte, anschluss) = (volumen(Teil::Platte), volumen(Teil::Anschluss));
        out.push(
            neu("balkon/platte", "Platte", (platte + anschluss, Kubikmeter))
                .aus("Stahlbeton")
                .dick(a.dicke)
                .auch(a.flaeche(), Quadratmeter)
                .auch(umfang(&a.umriss), Meter)
                .weil(format!("Platte {} m³ + Anschluss an die Decke {} m³", zahl(platte, 4), zahl(anschluss, 4))),
        );
        for (lage, art, name) in
            [(&a.abdichtung, "balkon/abdichtung", "Abdichtung"), (&a.belag, "balkon/belag", "Belag")]
        {
            if let Some(Lage::Schicht { stoff, dicke }) = lage {
                out.push(
                    neu(art, name, (a.flaeche(), Quadratmeter)).aus(stoff).dick(dicke.unwrap_or(0.)).weil("Fläche des Umrisses"),
                );
            }
        }
        let laenge = a.gelaenderlaenge(&an);
        if let Some(hoch) = a.gelaender.as_ref().and_then(Gelaender::hoehe) {
            out.push(
                neu("balkon/gelaender", "Geländer", (laenge, Meter))
                    .weil(format!("Kanten ohne Wand, {} m hoch", zahl(hoch, 2))),
            );
        }
        if let Some(dicke) = a.trennung {
            out.push(
                neu("balkon/trennung", "Thermische Trennung", (a.anschlusslaenge(&an), Meter))
                    .dick(dicke)
                    .weil("Länge des Wandanschlusses"),
            );
        }
    }
    out
}

/// BIM-47 · Rückbau der Balkone aus dem Vergleich mit dem Bestand.
pub(super) fn balkonrueckbau(s: &Stufen) -> Vec<Posten> {
    let posten = s.balkonrueckbau.iter().map(|r| {
        let mut p = Posten::neu(
            format!("balkon/{}/rueckbau", r.id),
            r.ix,
            "rueckbau/balkon",
            format!("{} · Rückbau", r.titel),
            (r.beton, Kubikmeter),
        )
        .dick(r.dicke)
        .auch(r.flaeche, Quadratmeter)
        .weil("Beton der Platte ohne Anschluss, Belag, Abdichtung und Geländer");
        p.zustand = Zustand::Rueckbau;
        p
    });
    posten.collect()
}

/// BIM-38 · Vordächer und Wintergärten. Glasdächer und Lichtbänder im Dach
/// zählen als Dacheinbau.
pub(super) fn vorbauten(u: &Umgebung) -> Vec<Posten> {
    if u.book.vorbauten.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut ebenen = BTreeMap::new();
    for s in vorbau::auswerten(u.doc, u.book) {
        let ebene = s.ebene.unwrap_or(0);
        if let Some(grund) = s.meldung() {
            let p = Posten::neu(format!("vorbau/{}", s.id), ebene, "vorbau/dach", &s.name, (0., Quadratmeter));
            out.push(p.fehlt(grund));
        }
        ebenen.insert(s.id, ebene);
    }
    let liste = vorbau::mengen::posten(u.doc, u.book);
    for p in &liste {
        let Some(&ebene) = ebenen.get(&p.id) else { continue };
        let (art, name, einheit) = match p.position {
            // Glas, Rahmen, Sprossen und Randprofil gehören zu dieser Fläche.
            Position::Dachflaeche => ("vorbau/dach", "Dach", Quadratmeter),
            Position::Lueftung => ("vorbau/lueftung", "Lüftungsflügel", Stueck),
            Position::Sonnenschutz => ("vorbau/sonnenschutz", "Sonnenschutz", Quadratmeter),
            Position::Zugstangen => ("vorbau/zugstange", "Zugstangen", Stueck),
            Position::Rinne => ("vorbau/rinne", "Rinne", Meter),
            Position::Fallrohr => ("vorbau/fallrohr", "Fallrohr", Meter),
            Position::Giebelglas => ("vorbau/giebel", "Verglasung der Giebel", Quadratmeter),
            Position::Glas
            | Position::Rahmen
            | Position::Sprossen
            | Position::Randprofil
            | Position::Giebelrahmen
            | Position::Wandglas
            | Position::Wandrahmen
            | Position::Platte
            | Position::Plattenbeton
            | Position::Regenflaeche
            | Position::Raumflaeche
            | Position::Luftvolumen => continue,
        };
        let mut menge = p.menge;
        if p.position == Position::Giebelglas {
            let rahmen = liste.iter().find(|x| x.id == p.id && x.position == Position::Giebelrahmen);
            menge += rahmen.map_or(0., |x| x.menge);
        }
        let mut neu =
            Posten::neu(format!("vorbau/{}", p.id), ebene, art, format!("{} · {name}", p.bauteil), (menge, einheit));
        if let Stoff::Bekannt(stoff) = p.stoff {
            neu = neu.aus(stoff.titel());
        }
        // KOS-03: Glas an Zugstangen ist als ganzes Vordach eine Leistung.
        let glasdach = u.book.vorbauten.vordach(&p.id).is_some_and(|v| {
            v.eindeckung == vorbau::Eindeckung::Glas && matches!(v.tragart, vorbau::Tragart::Abgehaengt { .. })
        });
        if glasdach && matches!(p.position, Position::Dachflaeche | Position::Zugstangen) {
            neu = neu.aus(GLASVORDACH);
        }
        out.push(neu);
    }
    out
}

/// BIM-42 · Wand und Dach der Hallen, Fugen und Stellplätze. Stück, Volumen
/// und Masse der Platten beschreiben dieselbe Fläche und zählen nicht extra.
pub(super) fn hallen(u: &Umgebung) -> Vec<Posten> {
    let h = &u.book.hallenbau;
    if h.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Posten> = Vec::new();
    // Stelle der Fläche, zu der die folgenden Angaben gehören.
    let mut flaeche = 0;
    for p in halle::mengen::positionen(u.book) {
        let (angabe, ebene) = match p.bauteil {
            halle::Bauteil::Halle(id) => {
                let a = h.hallen.values().find(|x| x.id == id).map(|x| &x.angabe);
                (a, a.map(|a| a.ebene))
            }
            halle::Bauteil::Garage(id) => (None, h.garagen.values().find(|x| x.id == id).map(|x| x.angabe.ebene)),
        };
        let mut teile = p.kennung.rsplit('/');
        let (was, wo) = (teile.next().unwrap_or_default(), teile.next().unwrap_or_default());
        let kennung = format!("halle/{}", p.kennung.strip_suffix(was).unwrap_or(&p.kennung).trim_end_matches('/'));
        let mut neu = |art: &str, einheit| {
            let q = Posten::neu(&kennung, ebene.unwrap_or(0), art, &p.titel, (p.menge.unwrap_or(0.), einheit));
            out.push(if p.menge.is_none() { q.fehlt("Eine Angabe zur Halle fehlt.") } else { q });
        };
        match was {
            "flaeche" => {
                neu(if wo == "dach" { "halle/dach" } else { "halle/wand" }, Quadratmeter);
                flaeche = out.len() - 1;
                // Der Aufbau bestimmt den Preis.
                let q = &mut out[flaeche];
                q.baustoff = p.titel.split(" · ").nth(1).map(str::to_owned);
                q.dicke = angabe
                    .and_then(|a| if wo == "dach" { a.dach.as_ref() } else { a.wand.as_ref() })
                    .map(|x| x.aufbau.dicke());
            }
            "laengsfugen" => neu("halle/fuge", Meter),
            "stoesse" => neu("halle/stoss", Meter),
            "stellplaetze" => neu("halle/stellplatz", Stueck),
            // Nutzflächen ohne eigenes Bauteil.
            "stellplatzflaeche" | "fahrgassen" => {}
            _ => {
                let (einheit, faktor) = match p.einheit {
                    "Stück" => (Stueck, 1.),
                    "m³" => (Kubikmeter, 1.),
                    _ => (Kilogramm, 1000.),
                };
                if let (Some(q), Some(m)) = (out.get_mut(flaeche), p.menge) {
                    // Zwei Stoffe derselben Einheit ergeben keine Menge für einen Preis.
                    if q.weitere.iter().any(|w| w.0 == einheit) {
                        q.weitere.retain(|w| w.0 != einheit);
                    } else {
                        q.weitere.push((einheit, m * faktor));
                    }
                }
            }
        }
    }
    out
}
