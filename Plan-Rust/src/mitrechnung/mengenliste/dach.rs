//! Dachflächen je Schicht, freie Platten, Begrünung, Rinnen und Einbauten.
use super::{platten::betonplatte, zahl, Einheit::*, Posten, Umgebung};
use crate::{
    ausgabe::Meta,
    baukoerper::{
        dach::{
            abzug, brutto, daecher,
            rand::{self, traufe},
            sparren,
            wand::ebene_von,
            Dachtyp,
        },
        gruendung::Base,
        Kind,
    },
    detail::Book,
    gruendach,
};

/// Bauteilart zu einer Schicht aus Dachtyp, Gefälledämmung oder Begrünung.
/// `None` bei einer Luftschicht.
fn schichtart(name: &str) -> Option<&'static str> {
    let hat = |t: &str| name.contains(t);
    Some(if hat("Hinterlüftung") {
        return None;
    } else if hat("Sparren") {
        "dach/sparren"
    } else if hat("ziegel") || hat("blech") {
        "dach/eindeckung"
    } else if hat("Dampfsperre") {
        "dach/dampfsperre"
    } else if hat("Abdichtung") {
        "dach/abdichtung"
    } else if hat("Stahlbeton") || hat("Brettsperrholz") {
        "dach/tragschicht"
    } else if hat("dämmung") || hat("unterdeckplatte") {
        "dach/daemmung"
    } else if hat("Kies") {
        "dach/kies"
    } else if hat("attung") || hat("schalung") {
        "dach/lattung"
    } else if hat("Gipskarton") {
        "dach/bekleidung"
    } else {
        "dach/begruenung"
    })
}
/// Das Dach hat eine Begrünung, deren Mengen feststehen.
fn mit_begruenung(b: &Book, dach: &str) -> bool {
    gruendach::finden(b, dach).is_some_and(|g| gruendach::auswerten(b, g).is_ok())
}
/// Diese Schichten liefert die Begrünung selbst, sobald sie geplant ist.
fn begruent(name: &str) -> bool {
    matches!(name, "Substrat" | "Dränmatte" | "Kies")
}

pub(super) fn koerper(u: &Umgebung) -> Vec<Posten> {
    let b = u.book;
    let keile = crate::flachdach::ersetzte(b);
    let mut out = Vec::new();
    for v in b.volumes.bodies.iter().filter(|v| !keile.contains(&v.id.as_str())) {
        let (kennung, ix) = (format!("koerper/{}", v.id), v.ix(b).unwrap_or(0));
        // BIM-36: Am Tonnendach zählt der Bogen über dem Streifen.
        let (brutto, weg) = (brutto(b, v), abzug(b, v));
        match v.kind {
            Kind::Slab | Kind::Basement => {
                let gruendung = v.kind == Kind::Basement || b.volumes.footings.is_base(&Base::body(&v.id));
                let art = if gruendung { "gruendung/bodenplatte" } else { "decke/platte" };
                let p = Posten::neu(&kennung, ix, art, &v.label, (0., Kubikmeter));
                out.push(betonplatte(p, &v.ring, v.depth, brutto, weg));
                if v.kind == Kind::Basement {
                    let m = v.wall_volume();
                    out.push(
                        Posten::neu(&kennung, ix, "gruendung/kellerwand", format!("{} · Wände", v.label), (m, Kubikmeter))
                            .aus("Stahlbeton")
                            .dick(v.wall)
                            .weil(format!("Außenkontur − Innenkontur, {} m hoch", zahl(v.clear, 2))),
                    );
                }
            }
            Kind::Roof => {
                let dach = daecher(b).iter().find(|d| d.flaechen.contains(&v.id));
                let netto = (brutto - weg).max(0.);
                let weg = format!("Geneigte Fläche {} m² − {} m² Öffnungen", zahl(brutto, 3), zahl(weg, 3));
                match dach.and_then(|d| Some((d, Dachtyp::finden(&d.typ)?))) {
                    Some((d, typ)) => {
                        let gruen = mit_begruenung(b, &d.id);
                        for &(name, mm) in typ.schichten.iter().filter(|s| !(gruen && begruent(s.0))) {
                            let Some(art) = schichtart(name) else { continue };
                            out.push(
                                Posten::neu(&kennung, ix, art, format!("{} · {name}", d.name), (netto, Quadratmeter))
                                    .aus(name)
                                    .dick(mm / 1000.)
                                    .weil(&weg),
                            );
                        }
                    }
                    None => out.push(
                        Posten::neu(&kennung, ix, "dach/aufbau", &v.label, (netto, Quadratmeter)).dick(v.depth).weil(&weg),
                    ),
                }
                if let Ok(Some(g)) = v.gable(b) {
                    out.push(
                        Posten::neu(&kennung, ix, "dach/giebel", format!("{} · Giebel und Dachrand", v.label), (g.volume, Kubikmeter))
                            .dick(g.thickness)
                            .weil("Körper zwischen Dachplatte und Dachunterseite"),
                    );
                }
            }
        }
    }
    out
}

/// BIM-25 · Schichten unter, in und über der Gefälledämmung.
pub(super) fn gefaelledaemmung(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for z in crate::flachdach::mengenzeilen(u.book, &Meta::default()) {
        let stoff = z.schicht.trim_end_matches(" im Mittel");
        if mit_begruenung(u.book, &z.dach) && begruent(stoff) {
            continue;
        }
        let Some(art) = schichtart(stoff) else { continue };
        out.push(
            Posten::neu(format!("dach/{}", z.dach), z.ebene, art, &z.name, (z.flaeche, Quadratmeter))
                .aus(stoff)
                .dick(z.dicke)
                .weil(format!("Geometrie {}", z.geometrie)),
        );
    }
    out
}

/// BIM-23 · Begrünung und Kiesstreifen.
pub(super) fn begruenung(u: &Umgebung) -> Vec<Posten> {
    gruendach::mengenzeilen(u.book, &Meta::default())
        .into_iter()
        .map(|z| {
            let art = if z.lage == "Kies" { "dach/kies" } else { "dach/begruenung" };
            // Extensiv, intensiv und Retention haben eigene Preise.
            let stoff = if z.lage == "Kies" { z.lage.to_owned() } else { format!("{} · {}", z.lage, z.geometrie) };
            Posten::neu(format!("gruendach/{}", z.kennung), z.ebene, art, z.name, (z.flaeche, Quadratmeter))
                .aus(stoff)
                .dick(z.dicke)
                .weil("Fläche in der Dachneigung")
        })
        .collect()
}

pub(super) fn raender(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for d in daecher(u.book) {
        for z in rand::zeilen(u.doc, u.book, d, 0) {
            let id = if z.id.is_empty() { &d.id } else { &z.id };
            let mut p = Posten::neu(
                format!("{}/{id}", z.art),
                z.ix,
                z.art,
                format!("{} · {}", z.dach, z.bauteil),
                (z.laenge.unwrap_or_default(), Meter),
            )
            .weil(z.ausfuehrung);
            // Zuschnitt der Rinne und Durchmesser des Rohrs bestimmen den Preis.
            if let Some(mm) = z.mass {
                p = p.dick(mm / 1000.);
            }
            if let Some(form) = z.form {
                p = p.aus(form);
            }
            if let Some(Some(f)) = z.flaeche {
                p = p.auch(f, Quadratmeter);
            }
            if z.laenge.is_none() {
                p = p.fehlt("Die Länge steht erst fest, wenn Rinne und Fallrohr verbunden sind.");
            }
            out.push(p);
        }
    }
    out
}

/// BIM-36 · Grat- und Kehlsparren, Wechsel und Shedverglasung. Die Sparren
/// selbst stecken meist schon in der Sparrenschicht des Dachtyps.
pub(super) fn sparrenlage(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for d in daecher(u.book) {
        let ix = ebene_von(u.book, d).unwrap_or(0);
        let im_aufbau = d.dachtyp().schichten.iter().any(|s| s.0.contains("Sparren"));
        for z in sparren::zeilen(u.book, d) {
            let name = format!("{} · {}", d.name, z.bauteil[0]);
            let kennung = format!("dach/{}", z.id);
            out.push(match z.flaeche {
                Some(f) => Posten::neu(kennung, ix, "dach/shedverglasung", name, (f, Quadratmeter))
                    .aus(z.baustoff[0])
                    .auch(z.laenge, Meter)
                    .weil("Sichtbare Glasfläche zwischen den Shedstreifen"),
                None if im_aufbau && z.id.ends_with("-sparren") => continue,
                None => Posten::neu(kennung, ix, "dach/sparrenholz", name, (z.laenge, Meter))
                    .aus(z.bauteil[0])
                    .auch(z.stueck as f64, Stueck)
                    .weil(format!("{} Stück in wahrer Länge, Querschnitt offen", z.stueck)),
            });
        }
    }
    out
}

/// BIM-13 · Fußpfette und Traufbrett.
pub(super) fn traufholz(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for d in daecher(u.book) {
        for h in traufe::hoelzer(u.book, d) {
            let art = match h.art {
                traufe::Holzart::Pfette => "dach/fusspfette",
                traufe::Holzart::Brett => "dach/traufbrett",
            };
            let name = format!("{} · {}", d.name, h.art.titel(0));
            let mut p = Posten::neu(format!("{art}/{}", d.id), h.ix, art, name, (h.laenge.unwrap_or(0.), Meter));
            // Der Querschnitt bestimmt den Preis je Meter.
            if let (Some(b), Some(hoehe)) = h.quer {
                p = p.aus(format!("{} × {} mm", zahl(b, 0), zahl(hoehe, 0)));
            }
            if let Some(v) = h.volumen() {
                p = p.auch(v, Kubikmeter);
            }
            if h.laenge.is_none() {
                let offen: Vec<_> = h.offen.iter().map(|o| o.text()).collect();
                p = p.fehlt(format!("Offen: {}", offen.join(", ")));
            }
            out.push(p);
        }
    }
    out
}

/// BIM-24 · Dachfenster, Lichtkuppeln, Ausstiege, Lüfter und Kamine.
pub(super) fn einbauten(u: &Umgebung) -> Vec<Posten> {
    crate::dacheinbau::auswerten(u.book)
        .into_iter()
        // KOS-03: Die Durchführung eines Schornsteins zählt beim Schornstein.
        .filter(|s| !s.gefuehrt)
        .map(|s| {
            let e = &s.einbau;
            let p = Posten::neu(
                format!("dacheinbau/{}", e.id),
                s.ebene.unwrap_or(0),
                "dach/einbau",
                format!("{} · {}", e.art.titel(), e.name),
                (1., Stueck),
            )
            .aus(e.art.titel())
            .auch(s.flaeche, Quadratmeter)
            .weil(format!("Öffnung {} × {} m", zahl(e.breite, 2), zahl(e.laenge, 2)));
            match s.meldung() {
                Some(m) => p.fehlt(m),
                None => p,
            }
        })
        .collect()
}

/// BIM-26 · Absturzsicherung und Schneefang.
pub(super) fn sicherheit(u: &Umgebung) -> Vec<Posten> {
    let mut out = Vec::new();
    for d in crate::dachsicherheit::auswerten(u.doc, u.book).daecher {
        let ix = d.ebene.unwrap_or(0);
        let mut dazu = |art: &str, id: &str, name: &str, menge| {
            out.push(Posten::neu(format!("dachsicherheit/{id}"), ix, art, format!("{} · {name}", d.name), menge));
        };
        for p in &d.punkte {
            dazu("dach/anschlagpunkt", &p.id, &p.name, (1., Stueck));
        }
        for s in &d.seile {
            dazu("dach/seilsystem", &s.id, &s.name, (s.laenge, Meter));
        }
        for g in &d.gelaender {
            dazu("dach/gelaender", &g.id, &g.name, (g.laenge, Meter));
        }
        for w in &d.wege {
            dazu("dach/wartungsweg", &w.id, &w.name, (w.laenge, Meter));
        }
        for f in &d.faenge {
            dazu("dach/schneefang", &f.id, &f.name, (f.laenge, Meter));
        }
    }
    out
}
