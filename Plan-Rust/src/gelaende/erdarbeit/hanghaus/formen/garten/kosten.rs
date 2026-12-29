//! KOS-03 · Freianlagen, Wege und Stellplätze als Mengen für die Baukosten.
//! Flächen kommen aus der [`Bilanz`]. Jede Stelle des Grundstücks zählt dort
//! einmal, deshalb überlagern sich auch die Kosten nicht. Eine Fläche mit
//! Aufbau steht nur mit ihren Schichten in der Liste.
use super::bilanz::{gebaeude, Bilanz, Feldart};
use super::*;
use crate::mitrechnung::mengenliste::{zahl, Einheit, Einheit::*, Posten, Zustand as Bauzustand};

fn mit(baustoff: &str, zusatz: &str) -> String {
    match zusatz.trim() {
        "" => baustoff.to_owned(),
        z => format!("{baustoff} · {z}"),
    }
}
/// Posten im Zustand des Gartens. Entfallendes zählt als Rückbau.
fn posten(id: &str, z: Zustand, art: &str, name: &str, menge: (f64, Einheit), stoff: &str) -> Posten {
    let mut p = Posten::neu(format!("garten/{id}"), 0, art, name, menge).aus(stoff);
    p.zustand = match z {
        Zustand::Planung => Bauzustand::Neubau,
        Zustand::Bestand => Bauzustand::Bestand,
        Zustand::Entfall => Bauzustand::Rueckbau,
    };
    p
}

fn flaechen(b: &Bilanz, out: &mut Vec<Posten>) {
    // Mauern stehen bei den Linien.
    for f in b.aussen().filter(|f| f.art != Feldart::Mauer) {
        let id = if f.id == 0 { format!("weg/{}", f.name) } else { f.kennung.clone() };
        let m2 = zahl(f.m2, 2);
        let flaeche = |art: &str| posten(&id, f.zustand, art, &f.name, (f.m2, Quadratmeter), f.art.titel());
        for s in &f.schichten {
            let name = format!("{} · {}", f.name, s.baustoff);
            out.push(
                posten(&unter(f.id, s.id), f.zustand, "aussen/schicht", &name, (f.m2, Quadratmeter), &s.baustoff)
                    .dick(s.dicke)
                    .auch(f.m2 * s.dicke, Kubikmeter)
                    .weil(format!("{m2} m² im Grundriss × {} m", zahl(s.dicke, 3))),
            );
        }
        if f.art.befestigt() && f.schichten.is_empty() {
            out.push(flaeche("aussen/belag").weil("Noch ohne Aufbau, Fläche im Grundriss"));
        }
        if f.art == Feldart::Rasen {
            out.push(flaeche("aussen/rasen").weil("Ansaat oder Rollrasen, Fläche im Grundriss"));
        }
        if f.art == Feldart::Pflanzflaeche && f.pflanzen.is_empty() {
            out.push(flaeche("aussen/pflanzflaeche").weil("Noch ohne Pflanzen, Fläche im Grundriss"));
        }
        for p in &f.pflanzen {
            let n = p.anzahl(f.m2);
            let name = format!("{} · {}", f.name, p.art);
            let menge = (n.map_or(0., f64::from), Stueck);
            let q = posten(&unter(f.id, p.id), f.zustand, "aussen/pflanze", &name, menge, &mit(&p.art, &p.groesse));
            out.push(match n {
                Some(_) => q.weil(format!("Stückzahl oder Dichte auf {m2} m²")),
                None => q.fehlt("Für diese Pflanzen fehlt die Stückzahl oder die Dichte."),
            });
        }
    }
}

fn bauteile(g: &Garten, out: &mut Vec<Posten>) {
    let art = |z: Zustand, neu: &'static str| if z == Zustand::Entfall { "rueckbau/aussenbauteil" } else { neu };
    for l in &g.linien {
        let lang = l.laenge();
        let ansicht = lang * l.hoehe;
        let weg = format!("{} m ohne Tore × {} m", zahl(lang, 2), zahl(l.hoehe, 2));
        let id = kennung(l.id);
        let p = match l.art {
            Linienart::Mauer => {
                let stoff = mit("Mauer", &l.baustoff);
                let menge = (ansicht * l.dicke, Kubikmeter);
                posten(&id, l.zustand, art(l.zustand, "aussen/mauer"), &l.name, menge, &stoff)
                    .dick(l.dicke)
                    .auch(lang, Meter)
                    .weil(format!("{weg} × {} m, ohne Fundament", zahl(l.dicke, 2)))
            }
            Linienart::Zaun => {
                let stoff = format!("{} · {} m hoch", mit("Zaun", &l.baustoff), zahl(l.hoehe, 2));
                posten(&id, l.zustand, art(l.zustand, "aussen/zaun"), &l.name, (lang, Meter), &stoff).weil(weg)
            }
        };
        out.push(p.auch(ansicht, Quadratmeter));
        for t in &l.tore {
            let stoff = format!("{} · {} × {} m", mit("Tor", &t.baustoff), zahl(t.breite, 2), zahl(t.hoehe, 2));
            let name = format!("{} · Tor", l.name);
            out.push(
                posten(&unter(l.id, t.id), l.zustand, art(l.zustand, "aussen/tor"), &name, (1., Stueck), &stoff)
                    .auch(t.breite * t.hoehe, Quadratmeter),
            );
        }
    }
    for b in &g.baeume {
        let art = if b.zustand == Zustand::Entfall { "rueckbau/baum" } else { "aussen/baum" };
        out.push(posten(&kennung(b.id), b.zustand, art, &b.name, (1., Stueck), &mit(&b.art, &b.groesse)));
    }
    for d in &g.dinge {
        let [b, t, h] = [d.breite, d.tiefe, d.hoehe].map(|v| zahl(v, 2));
        let stoff = format!("{} · {b} × {t} × {h} m", mit(d.art.titel(), &d.baustoff));
        let art = art(d.zustand, "aussen/ausstattung");
        out.push(posten(&kennung(d.id), d.zustand, art, &d.name, (1., Stueck), &stoff));
    }
    for f in g.flaechen.iter().filter(|f| f.zustand == Zustand::Entfall) {
        let menge = (crate::platte::flaeche(&f.ring), Quadratmeter);
        out.push(
            posten(&kennung(f.id), f.zustand, "rueckbau/aussenflaeche", &f.name, menge, f.art.titel())
                .weil("Gezeichnete Fläche"),
        );
    }
    for w in g.belaege.iter().filter(|w| w.zustand == Zustand::Entfall) {
        out.push(
            posten(&kennung(w.id), w.zustand, "rueckbau/aussenflaeche", &w.weg, (0., Quadratmeter), "Belag")
                .fehlt("Für den entfallenden Belag gibt es keine Fläche."),
        );
    }
}

fn rechnen(book: &crate::detail::Book, forms: &Forms) -> R<Vec<Posten>> {
    let t = book.site.visible_surface().ok_or("Für die Freianlagen fehlt das Gelände.")?;
    let wege = verkehr::Stand::neu(forms, &t, &t.triangulate()?)?;
    let b = Bilanz::neu(forms, &t, &wege, &gebaeude(book));
    let mut out = vec![];
    flaechen(&b, &mut out);
    if let Some(g) = &forms.garten {
        bauteile(g, &mut out);
    }
    Ok(out)
}
/// Alle Freianlagen des Projekts. Ein Fehler im Gelände erscheint als offen.
pub(crate) fn kostenposten(book: &crate::detail::Book) -> Vec<Posten> {
    let forms = book.site.forms();
    let wege = forms.verkehr.as_ref().is_some_and(|v| !v.strecken.is_empty() || !v.stellplaetze.is_empty());
    if !wege && forms.garten.as_ref().is_none_or(|g| g.leer()) {
        return vec![];
    }
    rechnen(book, &forms).unwrap_or_else(|e| {
        vec![Posten::neu("garten", 0, "aussen/belag", "Freianlagen", (0., Quadratmeter)).fehlt(e)]
    })
}
/// Legt den synthetischen Garten aus LAND-09 auf ein Grundstück und führt
/// danach `weitere` Vorgänge aus.
fn auf(base: &Site, weitere: &[vorgang::Gartenvorgang]) -> R<Site> {
    let mut forms = base.forms();
    forms.reference = None;
    let s = Study::prepare(base, &forms)?;
    let (forms, s, _) = s.wege_aendern(base, &forms, &beispiel::wege())?;
    let mut alle = beispiel::vorgaenge();
    alle.extend_from_slice(weitere);
    let (_, s, _) = s.garten_aendern(base, &forms, &alle)?;
    Ok(s.site)
}
/// Garten auf einem Prüfgrundstück, wahlweise mit der Terrasse 2 m weiter
/// östlich.
pub(crate) fn anlegen(base: Site, verschoben: bool) -> R<Site> {
    auf(&base, &[beispiel::verschieben()][..usize::from(verschoben)])
}
#[cfg(test)]
fn hang() -> R<Site> {
    const CSV: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");
    Ok(Site {
        land: Some(Terrain::parse(CSV, "Synthetisches Hanggrundstück".into())?),
        datum: 100.64,
        show_land: true,
        ..Default::default()
    })
}
/// Prüffall aus der Handrechnung zu LAND-09.
#[cfg(test)]
pub(crate) fn prueffall(verschoben: bool) -> R<Site> {
    anlegen(hang()?, verschoben)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::Book;
    use vorgang::Gartenvorgang::ZustandSetzen;

    #[test]
    fn bestand_und_entfall_im_garten() {
        let setzen = |name: &str, zustand| ZustandSetzen { name: name.into(), zustand };
        let v = [
            setzen("Linde", Zustand::Entfall),
            setzen("Rasen Süd", Zustand::Entfall),
            setzen("Zaun West", Zustand::Bestand),
        ];
        let l = kostenposten(&Book { site: auf(&hang().unwrap(), &v).unwrap(), ..Default::default() });
        let zu = |name: &str| l.iter().filter(|p| p.bezeichnung.starts_with(name)).collect::<Vec<_>>();
        let [baum] = zu("Linde")[..] else { panic!("Linde fehlt") };
        assert_eq!((baum.art.as_str(), baum.zustand), ("rueckbau/baum", Bauzustand::Rueckbau));
        // Vom entfallenden Rasen bleibt nur der Rückbau, 16 × 8 m.
        let [rasen] = zu("Rasen Süd")[..] else { panic!("Der Rasen zählt doppelt") };
        assert_eq!((rasen.art.as_str(), rasen.zustand), ("rueckbau/aussenflaeche", Bauzustand::Rueckbau));
        assert!((rasen.menge - 128.).abs() < 1e-6);
        // Zaun und Tor stehen schon.
        assert_eq!(zu("Zaun West").len(), 2);
        assert!(zu("Zaun West").iter().all(|p| p.zustand == Bauzustand::Bestand));
    }
}
