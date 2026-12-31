//! BIM-47 · Ein Satz Körper je Modellstand für Trassen und Wartungsräume.
//! Die Platte hat nur die gespeicherten bzw. vom Modell geführten Öffnungen.
//! Teile und Freiräume eines Objekts ergeben zusammen höchstens einen Treffer.
use super::{schnitt::Prisma, *};
use crate::{erschliessung::Koerper, stuetze::Hoehen};
use std::sync::atomic::{AtomicBool, Ordering};

struct Teil {
    was: &'static str,
    form: Prisma,
    /// Ein mit Quelle bemaßter Freiraum enthält bereits das freie Maß.
    /// Bei einer Messung gegen Festkörper darf er nicht mitwachsen.
    schutz: Option<usize>,
}

impl Teil {
    fn aus(was: &'static str, k: &Koerper, null: f64) -> Self {
        let [a, b, c, d] = k.ecken;
        let mut ring = k.ecken.to_vec();
        ring.dedup_by(|p, q| p.dist(*q) < EPS);
        let achse = [(a + b) * 0.5, (c + d) * 0.5];
        let z = |v: [f64; 4]| [null + v[0], null + v[2]];
        Self { was, form: Prisma::neu(ring, achse, z(k.unten), z(k.oben)), schutz: None }
    }
}

struct Bauteil {
    key: String,
    titel: String,
    tiefe: f64,
    platte: Option<usize>,
    teile: Vec<Teil>,
}

impl Bauteil {
    fn neu(key: String, titel: String, tiefe: f64) -> Self {
        Self { key, titel, tiefe, platte: None, teile: vec![] }
    }
    fn gerade(&mut self, was: &'static str, ring: Vec<Pt>, u: f64, o: f64) {
        if o > u + EPS {
            self.teile.push(Teil { was, form: Prisma::gerade(ring, u, o), schutz: None });
        }
    }

    fn schacht(&mut self, was: &'static str, ring: &[Pt], u: f64, o: f64) {
        for t in crate::platte::dreiecke(ring) {
            self.gerade(was, t.to_vec(), u, o);
        }
    }

    fn schnitt(&self, e: Edge, r: f64, h: f64, c: f64) -> Option<(f64, &Teil)> {
        let mut hits = self.teile.iter()
            .filter(|k| c<=0. || k.schutz.is_none())
            .filter_map(|k| Some((k.form.treffer(e, r, h, c)?, k)));
        let ([mut a, mut b], teil) = hits.next()?;
        // Die Diagonalen der Dreiecke sind keine Plattenkanten.
        if self.platte.is_some() && e.a.dist(e.b) >= EPS {
            let mut rest = hits.map(|x| x.0).collect::<Vec<_>>();
            rest.push([a, b]);
            rest.sort_by(|x, y| x[0].total_cmp(&y[0]));
            [a, b] = rest[0];
            for [l, o] in &rest[1..] {
                if *l > b + EPS {
                    break;
                }
                b = b.max(*o);
            }
        }
        Some(((a + b) * 0.5, teil))
    }
}

pub(crate) struct Modell {
    teile: Vec<Bauteil>,
    pub luecken: Vec<String>,
}

impl Modell {
    pub(super) fn direkt(d: &Doc, b: &Book) -> Self {
        Self::neu(d, b, &AtomicBool::new(false)).expect("Kein Abbruch angefordert")
    }

    pub(crate) fn neu(d: &Doc, b: &Book, stop: &AtomicBool) -> Option<Self> {
        let mut m = Self { teile: vec![], luecken: vec![] };
        let weiter = || (!stop.load(Ordering::Relaxed)).then_some(());
        weiter()?;
        let h = Hoehen::aus(b);
        let mut zuege = std::collections::BTreeMap::new();
        for (id, z) in &b.schornsteine.zuege {
            weiter()?;
            let titel = format!("Schornstein {}", z.titel(*id));
            let Some(([u, o], dach)) = zughoehe(b, z) else {
                m.luecken.push(format!("{titel} · Geschoss oder Höhenbezug fehlt."));
                continue;
            };
            if !dach {
                m.luecken
                    .push(format!("{titel} · Dachfläche fehlt. Die Mündung ist vorläufig auf die Dachplatte bezogen."));
            }
            if o <= u + EPS {
                m.luecken.push(format!("{titel} · Mündung liegt nicht über dem Fuß."));
                continue;
            }
            let mut k = Bauteil::neu(format!("schornstein/{id}"), titel, o - u);
            // Auch der Abgasweg im Inneren ist kein freier Leitungsschacht.
            k.gerade("Zug einschließlich Abgasweg", z.umriss(z.wandung()), u, o);
            if z.reinigung.iter().all(|r| r.ebene < h.anzahl()) {
                for (_, t) in crate::schornstein::stand::tueren(z, &h.z) {
                    k.gerade("Reinigungstür", t.unten.iter().map(|p| p.0).collect(), t.unten[0].1, t.oben[0].1);
                }
            } else {
                m.luecken.push(format!("{} · Geschoss der Reinigungstür fehlt.", k.titel));
            }
            zuege.insert(*id, [u, o]);
            m.teile.push(k);
        }
        for (id, s) in &b.erschliessung.schaechte {
            weiter()?;
            let a = &s.angabe;
            let Some(x) = &a.aufzug else { continue };
            let mut k = Bauteil::neu(format!("schacht/{id}"), format!("Aufzug {}", s.titel()), a.wand);
            if a.von > a.bis || a.bis >= h.anzahl() || x.tuerseite >= a.kontur.len() || a.kontur.len() < 3 {
                m.luecken.push(format!("{} · Geschosse oder Schachtkontur prüfen.", k.titel));
                continue;
            }
            m.oeffnung(b, &h, s.bauteil(), Some(s.bereich));
            let null = h.z(a.von);
            if x.vorplatz > EPS && x.vorplatzhoehe.is_none() {
                m.luecken.push(format!("{} · Für den Vorplatz ist nur die Grundfläche angegeben. Die freie Höhe vor den Türen ist nicht geprüft.", k.titel));
            }
            if x.kopf > h.decke_unten(a.bis) - h.z(a.bis) + EPS {
                m.luecken.push(format!(
                    "{} · Der Schachtkopf reicht über die lichte Höhe in {}. Deckenanschluss prüfen.",
                    k.titel,
                    b.level_name(a.bis)
                ));
            }
            if let Err(f) = a.aussen() {
                m.luecken.push(format!("{} · {f}", k.titel));
            }
            for i in a.von..=a.bis {
                weiter()?;
                k.teile.extend(a.waende(i, &h).iter().map(|t| Teil::aus("Schachtwand", t, 0.)));
                if x.halte.contains(&i) && a.wand > EPS {
                    // tuer() zeichnet bei dünner Wand mindestens 5 cm. Nur die
                    // tatsächliche Wandtiefe gehört zum freien Türdurchgang.
                    if let Some([p, q, r, t]) = a.tuer() {
                        let f = a.wand / a.wand.max(0.05);
                        k.gerade(
                            "Türdurchgang freihalten",
                            vec![p, q, q + (r - q) * f, p + (t - p) * f],
                            h.z(i),
                            h.z(i) + x.tuer_hoehe,
                        );
                    }
                }
            }
            match a.kabine() {
                Ok(Some(r)) => k.gerade("Kabine am unteren Halt", r.to_vec(), null, null + x.kabinenhoehe()),
                _ => m.luecken.push(format!("{} · Kabinengeometrie fehlt.", k.titel)),
            }
            k.schacht(
                "Fahrraum und Schachtkopf freihalten",
                &a.kontur,
                null,
                h.decke_unten(a.bis).max(h.z(a.bis) + x.kopf),
            );
            if x.grube > EPS {
                k.schacht("Grubenraum freihalten", &a.kontur, null - x.grube, null);
                if let Some(g) = a.grube(b, &h) {
                    for f in g.offen() {
                        m.luecken.push(format!("{} · {f}.", k.titel));
                    }
                    k.teile.extend(g.waende.iter().map(|t| Teil::aus("Grubenwand", t, 0.)));
                    k.teile.extend(g.sohle.iter().map(|t| Teil::aus("Grubensohle", t, 0.)));
                } else {
                    m.luecken.push(format!("{} · Bezug der Grube zur Platte fehlt.", k.titel));
                }
            }
            // An jedem Halt von der tatsächlichen Wandaußenseite aus.
            // Bei demselben Leitungsstück hat ein Treffer am Schacht selbst Vorrang.
            if let Some(wert) = &x.vorplatzhoehe {
                if let Err(fehler) = wert.pruefen() {
                    m.luecken.push(format!("{} · {fehler}", k.titel));
                } else {
                    for &i in &x.halte {
                        weiter()?;
                        if i<a.von || i>a.bis {
                            m.luecken.push(format!("{} · Geschoss des Halts prüfen.",k.titel));
                            continue;
                        }
                        let doc = b.house.as_ref().map_or(d,|haus|haus.doc(d,i));
                        let Some(ring) = a.vorplatz_im_plan(doc) else {
                            m.luecken.push(format!("{} · Vorplatz in {} fehlt.",k.titel,b.level_name(i)));
                            continue;
                        };
                        let von=h.z(i);
                        let bis=von+wert.hoehe;
                        if bis > h.decke_unten(i)+EPS {
                            m.luecken.push(format!("{} · Die freie Höhe des Vorplatzes in {} übersteigt die lichte Geschosshöhe. Deckenlage prüfen.", k.titel,b.level_name(i)));
                        }
                        k.teile.push(Teil {
                            was: "Vorplatz freihalten",
                            form: Prisma::gerade(ring.to_vec(),von,bis),
                            schutz: Some(i),
                        });
                    }
                }
            }
            m.teile.push(k);
        }
        for (id, r) in &b.erschliessung.rampen {
            weiter()?;
            let a = &r.angabe;
            let mut k = Bauteil::neu(format!("rampe/{id}"), format!("Rampe {}", r.titel()), a.dicke);
            if a.nach() >= h.anzahl() {
                m.luecken.push(format!("{} · Zielgeschoss fehlt.", k.titel));
                continue;
            }
            m.oeffnung(b, &h, r.bauteil(), r.bereich);
            match a.verlauf(&h) {
                Ok(v) => {
                    let null = h.z(a.von);
                    for s in &v.stuecke {
                        let was = if s.lauf { "Rampenlauf" } else { "Podest" };
                        k.teile.extend(s.koerper(a.dicke).iter().map(|t| Teil::aus(was, t, null)));
                    }
                    k.teile.extend(
                        crate::erschliessung::gelaender(a, &v)
                            .iter()
                            .map(|t| Teil::aus("Handlauf oder Pfosten", t, null)),
                    );
                    m.teile.push(k);
                }
                Err(f) => m.luecken.push(format!("{} · {f}", k.titel)),
            }
        }
        if let Some(haus) = b.house.as_ref().filter(|h| !h.levels.is_empty()) {
            let n = haus.levels.len();
            for ix in 0..=n {
                weiter()?;
                let dach = ix == n;
                let (p, top, key, titel, treppe, mut offen) = if dach {
                    (
                        &haus.roof,
                        haus.top(),
                        b.identity.key("roof-slab"),
                        "Dachplatte".to_owned(),
                        vec![],
                        dachloecher(b),
                    )
                } else {
                    (
                        &haus.levels[ix].plate,
                        h.z(ix),
                        b.identity.key(&format!("slab/{ix}")),
                        format!("Platte · {}", b.level_name(ix)),
                        haus.loecher(ix),
                        bereiche(b, ix),
                    )
                };
                if p.depth() <= EPS {
                    continue;
                }
                if p.outline.len() < 3 {
                    m.luecken.push(format!("{titel} · Umriss fehlt."));
                    continue;
                }
                let unten = top - p.depth();
                for (id, ring) in crate::schornstein::oeffnung::je_zug(b, ix) {
                    if let Some([u, o]) = zuege.get(&id) {
                        if durchdringt([*u, *o], top, p.depth()) {
                            if p.holz.is_some() && b.schornsteine.zuege[&id].abstand.is_none() {
                                m.luecken.push(format!("ZU-{id:02} · {titel} · Abstand zu Holz mit Quelle fehlt."));
                            }
                            offen.push(ring);
                        } else if *u < top && *o > unten {
                            m.luecken.push(format!(
                                "ZU-{id:02} · {titel} · Der Zug endet in der Platte. Durchdringung prüfen."
                            ));
                        }
                    }
                }
                let mut k = Bauteil::neu(key, titel, p.depth());
                k.platte = Some(ix);
                k.teile = platte(p, top, &treppe, &offen);
                m.teile.push(k);
            }
        }
        weiter()?;
        Some(m)
    }

    fn oeffnung(&mut self, b: &Book, h: &Hoehen, teil: crate::erschliessung::Bauteil, id: Option<u32>) {
        let ist = id.and_then(|id| b.teilebenen.bereiche.get(&id));
        let grund = match b.erschliessung.soll(teil, b, h) {
            Ok(soll) if soll.as_ref() == ist => return,
            Ok(_) => "Die Deckenöffnung fehlt oder passt nicht mehr. Öffnung nachführen.".to_owned(),
            Err(f) => f,
        };
        self.luecken.push(format!("{} · {grund}", teil.kennung()));
    }

    fn hindernis(&self, e: Edge, r: f64, h: f64) -> Option<&str> {
        self.teile.iter().find(|k| k.platte.is_none() && k.schnitt(e, r, h, 0.).is_some()).map(|k| k.titel.as_str())
    }

    pub(super) fn pruefen(&self, hits: &mut Vec<Hit>, e: Edge, c: Config, b: &Book, genau: bool) {
        let [r, h] = c.size.map(|v| v * 0.0005);
        let reserve = (c.tray + c.part) * 0.001;
        for k in &self.teile {
            let (t, teil, abstand) = if let Some((t, teil)) = k.schnitt(e, r, h, 0.) {
                (t, teil, None)
            } else {
                if reserve <= EPS {
                    continue;
                }
                let test = |ab| k.schnitt(e, r, h, ab).map(|x| x.0);
                let Some((_, Some(c))) = messen(&test, reserve, genau) else { continue };
                let Some((t, teil)) = k.schnitt(e, r, h, c) else { continue };
                (t, teil, Some(c))
            };
            let [u, o] = teil.form.grenzen();
            let z = e.elevation(t);
            let ix = b
                .house
                .as_ref()
                .and_then(|haus| {
                    let n = haus.levels.len();
                    k.platte.map(|i| i.min(n - 1)).or_else(|| {
                        let hoch = z.clamp(u, o);
                        (0..n).rev().find(|&i| haus.z(i) <= hoch + EPS).or(Some(0))
                    })
                })
                .unwrap_or(0);
            let ix = teil.schutz.unwrap_or(ix);
            let title = if k.platte.is_some() {
                k.titel.clone()
            } else {
                let mass = format!("{u:.3} bis {o:.3} m").replace('.', ",");
                format!("{} · {} · {} · {mass}", k.titel, teil.was, b.level_name(ix))
            };
            let mut structure = c.from != 0
                && abstand.is_none()
                && k.platte.is_some_and(|i| b.house.as_ref().is_some_and(|haus| i < haus.levels.len()))
                && e.a.dist(e.b) < EPS
                && e.z0.min(e.z1) <= u + EPS
                && e.z0.max(e.z1) >= o - EPS;
            if structure {
                // Keine Vormerkung über eine vorhandene Öffnung oder einen Fremdkörper.
                let delta = Pt::new(r + reserve, h + reserve);
                let (lo, hi) = (e.a - delta, e.a + delta);
                let ring = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
                let ix = k.platte.unwrap();
                let haus = b.house.as_ref().unwrap();
                let offen = gesamt::plattenoeffnungen(b, ix).into_iter().chain(crate::durchbruch::deckenloecher(b, ix));
                structure = crate::platte::loch_ok(&haus.levels[ix].plate.outline, lo, hi).is_ok()
                    && !haus.loecher(ix).iter().any(|(a, b)| a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y)
                    && !offen.into_iter().any(|k| crate::teilgeschoss::schnittflaeche(&ring, &k) > 1e-10)
                    && self.hindernis(Edge { z0: u, z1: o, ..e }, r + reserve, h + reserve).is_none();
            }
            hits.push(Hit {
                key: k.key.clone(),
                title,
                p: e.at(t),
                z,
                depth: k.tiefe,
                hard: abstand.is_none(),
                structure,
                abstand,
                geschoss: Some(ix),
                plattenstand: if structure { gesamt::plattenstand(&k.key, b) } else { None },
            });
        }
    }
}

fn platte(p: &crate::gebaeude::Plate, top: f64, treppe: &[(Pt, Pt)], offen: &[Vec<Pt>]) -> Vec<Teil> {
    use crate::teilgeschoss::platte::{dreiecke, ringe};
    // NonZero darf überlappende Öffnungen mit entgegengesetztem Umlaufsinn nicht aufheben.
    let offen = offen.iter().cloned().map(crate::platte::decke::werkzeug::ausrichten).collect::<Vec<_>>();
    dreiecke(&ringe(&p.outline, treppe, &offen))
        .into_iter()
        .map(|t| Teil { was: "Platte", form: Prisma::gerade(t.to_vec(), top - p.depth(), top), schutz: None })
        .collect()
}

#[cfg(test)]
pub(super) fn plate_hit(
    e: Edge,
    r: f64,
    h: f64,
    p: &crate::gebaeude::Plate,
    top: f64,
    treppe: &[(Pt, Pt)],
    offen: &[Vec<Pt>],
) -> Option<f64> {
    let mut k = Bauteil::neu(String::new(), String::new(), p.depth());
    k.platte = Some(0);
    k.teile = platte(p, top, treppe, offen);
    k.schnitt(e, r, h, 0.).map(|x| x.0)
}

fn zughoehe(b: &Book, z: &crate::schornstein::Zug) -> Option<([f64; 2], bool)> {
    let h = b.house.as_ref()?;
    h.levels.get(z.von)?;
    let stellen = crate::schornstein::oeffnung::dachstellen(b, z);
    let oben = stellen.first().map_or_else(|| h.top(), |s| s.z);
    Some(([h.z(z.von) + z.fuss, oben + z.ueber_dach], !stellen.is_empty()))
}

fn durchdringt([u, o]: [f64; 2], top: f64, dicke: f64) -> bool {
    u <= top - dicke + EPS && o >= top - EPS
}

pub(super) fn zugoeffnungen(b: &Book, ix: usize, top: f64, dicke: f64) -> Vec<Vec<Pt>> {
    crate::schornstein::oeffnung::je_zug(b, ix)
        .filter_map(|(id, ring)| {
            let (z, _) = zughoehe(b, b.schornsteine.zuege.get(&id)?)?;
            durchdringt(z, top, dicke).then_some(ring)
        })
        .collect()
}

/// Bezug der Öffnung, aller Höhen und der zugehörigen Geschosse.
/// Die Lage der Grubenwände hängt zusätzlich von der Platte am ersten Halt ab.
pub(super) fn stand(art: &str, id: u32, d: &Doc, b: &Book) -> Option<serde_json::Value> {
    use serde_json::json;
    let h = b.house.as_ref()?;
    let ebenen = |von: usize, bis: usize| {
        (von..=bis)
            .map(|i| {
                let l = h.levels.get(i)?;
                Some((b.identity.key(&format!("storey/{i}")), h.z(i), l.clear, l.plate.depth()))
            })
            .collect::<Option<Vec<_>>>()
    };
    let bereich = |nr: u32| b.teilebenen.bereiche.get(&nr);
    Some(match art {
        "schornstein" => {
            let z = b.schornsteine.zuege.get(&id)?;
            let hoehe = zughoehe(b, z)?;
            let n = h.levels.len();
            let mut offen = vec![];
            for i in z.von + 1..=n {
                let p = h.levels.get(i).map_or(&h.roof, |l| &l.plate);
                let top = if i == n { h.top() } else { h.z(i) };
                if top - p.depth() >= hoehe.0[1] {
                    break;
                }
                let ring = crate::schornstein::oeffnung::je_zug(b, i).find(|x| x.0 == id)?.1;
                if crate::teilgeschoss::schnittflaeche(&p.outline, &ring) > EPS {
                    offen.push((i, ring, top, p.depth(), p.holz.is_some()));
                }
            }
            let bis = (z.von..n).rev().find(|&i| h.z(i) < hoehe.0[1])?;
            json!([z, hoehe, offen, ebenen(z.von, bis)?])
        }
        "schacht" => {
            let s = b.erschliessung.schaechte.get(&id)?;
            let a = s.angabe.aufzug.as_ref()?;
            let loch = bereich(s.bereich)?;
            let grund = ebenen(s.angabe.von, s.angabe.bis)?;
            if a.vorplatzhoehe.is_some() {
                let flaechen = a.halte.iter().map(|&i|{
                    h.levels.get(i)?;
                    s.angabe.vorplatz_im_plan(h.doc(d,i))
                }).collect::<Option<Vec<_>>>()?;
                json!([s, loch, grund, flaechen])
            } else {
                // Alte Ausnahmen ohne Vorplatz behalten ihren ursprünglichen Stand.
                json!([s, loch, grund])
            }
        }
        "rampe" => {
            let r = b.erschliessung.rampen.get(&id)?;
            let a = &r.angabe;
            let loch = if a.hoehe.is_none() { Some(bereich(r.bereich?)?) } else { None };
            json!([a, loch, ebenen(a.von, a.nach())?])
        }
        _ => return None,
    })
}

pub(crate) fn hindernis(d: &Doc, b: &Book, p: Pt, mass: [f64; 2], z0: f64, z1: f64) -> Option<String> {
    if b.erschliessung.is_empty() && b.schornsteine.zuege.is_empty() {
        return None;
    }
    Modell::direkt(d, b).hindernis(Edge { a: p, b: p, z0, z1 }, mass[0] * 0.5, mass[1] * 0.5).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geneigte_rampe_und_lichter_restquerschnitt() {
        let p = Pt::new;
        let v = crate::erschliessung::Verlauf::neu(&[p(0., 0.), p(6., 0.)], 1.5, 6., 1.5, 0.6).unwrap();
        let mut rampe = Bauteil::neu("rampe/1".into(), "Rampe".into(), 0.2);
        rampe.teile.extend(v.koerper(0.2).iter().map(|k| Teil::aus("Lauf", k, 0.)));
        // Bei x = 4 ± 0,05 m beginnt der Beton bei 0,195 m.
        let quer = |z| Edge { a: p(4., -1.), b: p(4., 1.), z0: z, z1: z };
        let trifft = |e| rampe.schnitt(e, 0.05, 0.05, 0.).is_some();
        assert!(!trifft(quer(0.145)));
        assert!(trifft(quer(0.146)));
        let parallel = |z: f64| Edge { a: p(3., 0.), b: p(5., 0.), z0: z, z1: z + 0.2 };
        assert!(!trifft(parallel(0.049)));
        assert!(trifft(parallel(0.051)));
        // Ein Steigstrang im Spalt zwischen Außenkante 0,22 und Öffnung 0,24 m.
        let ring = |r: f64| vec![p(-r, -r), p(r, -r), p(r, r), p(-r, r)];
        let platte = crate::gebaeude::Plate::from_outline(ring(2.), false);
        let zug = Prisma::gerade(ring(0.22), -2., 1.);
        for (x, koerper, rest) in [(0.224, true, false), (0.230, false, false), (0.236, false, true)] {
            let e = Edge { a: p(x, 0.), b: p(x, 0.), z0: -1., z1: 0.5 };
            assert_eq!(zug.treffer(e, 0.005, 0.005, 0.).is_some(), koerper);
            assert_eq!(plate_hit(e, 0.005, 0.005, &platte, 0., &[], &[ring(0.24)]).is_some(), rest);
        }
    }
}
