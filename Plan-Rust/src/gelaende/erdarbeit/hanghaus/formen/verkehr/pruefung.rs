//! LAND-08 · Längsprofil, Gefälle, Engstellen und stufenloser Weg.
use super::{
    achse::Stueck,
    schlepp::{beruehrt, Schlepp},
    *,
};
use crate::barrierefrei::{
    auswerten, wege::Groesse, Bewegungskoerper, Hindernis, Hindernisart, Hindernisteil,
};
use netz::meter;

/// Abstand der geprüften Querschnitte in Metern.
const TAKT: f64 = 0.25;
/// Ab dieser Tiefe ragt eine Wand in die Strecke.
const TIEFE: f64 = 0.005;

/// Was außer dem Gelände in die Prüfung eingeht.
#[derive(Clone, Debug)]
pub(in super::super) struct Umfeld {
    /// Wände, Türflügel, Stützen und Einrichtung im EG.
    pub hindernisse: Vec<Hindernis>,
    /// Grenzwerte der Barrierefreiheit oder der Grund, warum sie fehlen.
    pub stufe: R<f64>,
    pub steigung: R<f64>,
    pub breite: R<f64>,
}
impl Default for Umfeld {
    fn default() -> Self {
        let fehlt = || Err("Grenzwert fehlt".to_owned());
        Self {
            hindernisse: vec![],
            stufe: fehlt(),
            steigung: fehlt(),
            breite: fehlt(),
        }
    }
}
impl Umfeld {
    pub fn aus(doc: &kern::Doc, book: &crate::detail::Book) -> Self {
        let ebene = book.house.as_ref().map_or(0, |h| h.datum.ground);
        let wert = |g| book.barrierefrei.wege.grenze(book, g).map(|g| g.wert);
        Self {
            hindernisse: crate::barrierefrei::hindernisse(doc, book, ebene)
                .into_iter()
                .map(|(h, _)| h)
                .collect(),
            stufe: wert(Groesse::Stufenhoehe),
            steigung: wert(Groesse::Rampensteigung),
            breite: wert(Groesse::Durchgangsbreite),
        }
    }
    /// Wände und Stützen als Umrisse, dazu die Stützmauern im Gelände.
    fn waende(&self, forms: &Forms) -> Vec<(String, Vec<Pt>)> {
        let haus = self
            .hindernisse
            .iter()
            .filter(|h| matches!(h.art, Hindernisart::Wand | Hindernisart::Stuetze))
            .flat_map(|h| {
                let name = format!("{} {}", h.art.titel(), h.id);
                h.teile.iter().map(move |t| (name.clone(), t.kontur()))
            });
        haus.chain(forms.wall.iter().enumerate().map(|(i, w)| {
            let n = rechts((w.b - w.a) * (w.width / 2. / w.a.dist(w.b).max(1e-9)));
            (
                format!("Stützmauer {}", i + 1),
                vec![w.a - n, w.b - n, w.b + n, w.a + n],
            )
        }))
        .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum Urteil {
    Gut,
    Offen,
    Abweichung,
}
/// Eine Aussage zur Strecke, wenn möglich mit Station.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Punkt {
    pub urteil: Urteil,
    pub s: Option<f64>,
    pub text: String,
}
/// Wert und Station, an der er auftritt.
pub(in super::super) type Stelle = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Befund {
    pub name: String,
    pub nutzung: Nutzung,
    pub laenge: f64,
    pub von: f64,
    pub nach: f64,
    /// Absolute Höhe der Schwelle.
    pub schwelle: Option<f64>,
    /// Größtes Längsgefälle ohne Treppen, mit Vorzeichen. Negativ bergab.
    pub laengs: Stelle,
    pub quer: Stelle,
    /// Kleinste freie Breite.
    pub breite: Stelle,
    /// Größter Wechsel des Längsgefälles in Prozentpunkten.
    pub wechsel: Stelle,
    pub schlepp: Option<Schlepp>,
    pub punkte: Vec<Punkt>,
    /// Längsprofil als Station und Höhe, mit Stufen und Schwelle.
    pub profil: Vec<[f64; 2]>,
}
impl Befund {
    /// Schwelle minus Ende der Strecke.
    pub fn absatz(&self) -> Option<f64> {
        self.schwelle.map(|z| z - self.nach)
    }
    pub fn urteil(&self) -> Urteil {
        let v = self.punkte.iter().map(|p| p.urteil);
        v.max().unwrap_or(Urteil::Gut)
    }
    pub fn text(&self) -> String {
        format!(
            "{} m · längs höchstens {} % · quer {} % · frei {} m",
            meter(self.laenge),
            meter(self.laengs[0]),
            meter(self.quer[0]),
            meter(self.breite[0])
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Flaechenbefund {
    pub name: String,
    pub kontur: Vec<Pt>,
    /// Größtes Gefälle in Prozent.
    pub gefaelle: f64,
    pub punkte: Vec<Punkt>,
}

/// Freie Breite um die Achse zwischen den Rändern einer Station.
fn frei(l: Pt, r: Pt, waende: &[(String, Vec<Pt>)]) -> (f64, Option<&str>) {
    let ganz = l.dist(r);
    let at = |t: f64| l + (r - l) * t;
    let (mut a, mut b, mut wer) = (0_f64, 1_f64, None);
    for (name, ring) in waende {
        let mut u = vec![0., 1.];
        for (&c, &d) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            if let Some(p) = terrain::crossing_point(l, r, c, d) {
                u.push(l.dist(p) / ganz);
            }
        }
        u.sort_by(f64::total_cmp);
        for w in u.windows(2) {
            let m = at((w[0] + w[1]) / 2.);
            let tief = ring
                .iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&c, &d)| {
                    let (e, q) = (d - c, m - c);
                    let k = (e.x * q.x + e.y * q.y) / (e.x * e.x + e.y * e.y).max(1e-18);
                    m.dist(c + e * k.clamp(0., 1.))
                })
                .fold(f64::INFINITY, f64::min);
            if tief < TIEFE || !terrain::within(m, ring) {
                continue;
            }
            wer = Some(name.as_str());
            if w[0] < 0.5 && w[1] > 0.5 {
                return (0., wer);
            }
            if w[1] <= 0.5 {
                a = a.max(w[1]);
            } else {
                b = b.min(w[0]);
            }
        }
    }
    (ganz * (b - a), wer)
}
fn cm(d: f64) -> String {
    format!("{:.1} cm", d.abs() * 100.)
        .replace(".0 ", " ")
        .replace('.', ",")
}
fn max(a: &mut Stelle, wert: f64, s: f64) {
    if wert.abs() > a[0].abs() + 1e-9 {
        *a = [wert, s];
    }
}

impl Study {
    fn schwelle(&self, s: &Strecke) -> R<Option<f64>> {
        Ok(match &s.schwelle {
            None => None,
            Some(Schwelle::Eg { versatz }) => Some(self.site.datum + versatz),
            Some(Schwelle::Anschluss { name }) => {
                let h = self.hang().ok_or_else(|| {
                    format!("Die Schwelle verweist auf den Anschluss „{name}“, es gibt aber keine Anschlüsse.")
                })?;
                let a = &h.anschluesse[h.anschluss(name)?];
                let b = a.bauteil.ok_or_else(|| {
                    format!("Am Anschluss „{name}“ fehlt die Höhe des Bauteils.")
                })?;
                Some(h.variante().eg + b)
            }
        })
    }
    /// Alle Strecken in ihrer Reihenfolge prüfen.
    pub(in super::super) fn wege_pruefen(&self, u: &Umfeld) -> Vec<Befund> {
        let Some(v) = self.verkehr() else {
            return vec![];
        };
        let waende = u.waende(&self.site.forms());
        v.strecken
            .iter()
            .zip(&self.verkehr.achsen)
            .map(|(s, a)| self.strecke_pruefen(s, a, &v.fahrzeug, u, &waende))
            .collect()
    }
    fn strecke_pruefen(
        &self,
        s: &Strecke,
        a: &Achse,
        f: &Fahrzeug,
        u: &Umfeld,
        waende: &[(String, Vec<Pt>)],
    ) -> Befund {
        let mut punkte = vec![];
        let mut sage = |urteil, s: Option<f64>, text: String| punkte.push(Punkt { urteil, s, text });
        let (von, nach) = (a.hoehe(0.), a.hoehe(a.laenge));
        let schwelle = match self.schwelle(s) {
            Ok(z) => z,
            Err(e) => {
                sage(Urteil::Offen, Some(a.laenge), e);
                None
            }
        };
        // Längsprofil mit allen Stufen. Stufen einzeln für den stufenlosen Weg.
        let mut profil = vec![[0., von]];
        let mut stufen: Vec<(f64, f64, &str)> = vec![];
        if s.borde.anfang > 0. {
            profil.insert(0, [0., von - s.borde.anfang]);
            stufen.push((0., s.borde.anfang, "Bordstein an der Straße"));
        }
        let mut laengs = [0., 0.];
        let mut wechsel = [0., 0.];
        let mut vorher: Option<f64> = None;
        for q in &a.abschnitte {
            if let Stueck::Treppe(n) = q.stueck {
                vorher = None;
                let dz = (q.z[1] - q.z[0]) / f64::from(n);
                let tritt = q.laenge() / f64::from(n.max(2) - 1);
                for i in 0..n {
                    let bei = q.von + f64::from(i) * tritt;
                    let z = q.z[0] + f64::from(i) * dz;
                    profil.push([bei, z]);
                    profil.push([bei, z + dz]);
                }
                profil.push([q.bis, q.z[1]]);
                sage(
                    Urteil::Gut,
                    Some(q.von),
                    format!(
                        "Treppe mit {n} {}, je {} hoch, Auftritt {}",
                        if n == 1 { "Stufe" } else { "Stufen" },
                        cm(dz),
                        cm(tritt)
                    ),
                );
                continue;
            }
            let p = q.prozent();
            max(&mut laengs, p, q.von);
            if let Some(v) = vorher {
                max(&mut wechsel, p - v, q.von);
            }
            vorher = Some(p);
            profil.push([q.bis, q.z[1]]);
        }
        let rampe = a.abschnitte.iter().filter(|q| q.stueck == Stueck::Podest);
        let podeste = rampe.count();
        if podeste > 0 {
            sage(Urteil::Gut, None, format!("Rampe mit {podeste} {}", if podeste == 1 { "Podest" } else { "Podesten" }));
        }
        if let Some(z) = schwelle {
            profil.push([a.laenge, z]);
            let d = z - nach;
            if d < -hang::GLEICH {
                sage(
                    Urteil::Abweichung,
                    Some(a.laenge),
                    format!("Die Strecke endet {} über der Schwelle", cm(d)),
                );
            } else if d > hang::GLEICH {
                sage(Urteil::Gut, Some(a.laenge), format!("Absatz {} an der Schwelle", cm(d)));
            } else {
                sage(Urteil::Gut, Some(a.laenge), "Schwelle ohne Absatz".into());
            }
            if d.abs() > hang::GLEICH {
                stufen.push((a.laenge, d.abs(), "Schwelle"));
            }
        }
        // Querschnitte im festen Takt und an jeder Station der Fläche.
        let n = (a.laenge / TAKT).ceil().max(1.) as usize;
        let mut takt = (0..=n)
            .map(|i| a.laenge * i as f64 / n as f64)
            .collect::<Vec<_>>();
        takt.extend(a.knoten.iter().copied());
        takt.sort_by(f64::total_cmp);
        let mut quer = [0., 0.];
        let mut breite = [f64::INFINITY, 0.];
        let mut wand = None;
        for bei in takt {
            let q = a.bei(bei);
            max(&mut quer, a.quer(bei), bei);
            let p = |v: V| Pt::new(v[0], v[1]);
            let (b, wer) = frei(p(q.links), p(q.rechts), waende);
            if b < breite[0] - 1e-9 {
                breite = [b, bei];
                wand = wer;
            }
        }
        if let Some(b) = s.oeffnung.filter(|b| *b < breite[0]) {
            breite = [b, a.laenge];
            wand = Some("Öffnung am Ziel");
        }
        if let Some(w) = wand {
            sage(
                Urteil::Gut,
                Some(breite[1]),
                format!("Engste Stelle {} m an {w}", meter(breite[0])),
            );
        }
        if breite[0] < 0.01 {
            sage(Urteil::Abweichung, Some(breite[1]), "Eine Wand versperrt die Strecke".into());
        }
        for (was, grenze, ist, zu_viel) in [
            ("Längsgefälle", s.grenzen.laengs, laengs, true),
            ("Quergefälle", s.grenzen.quer, quer, true),
            ("Freie Breite", s.grenzen.breite, breite, false),
        ] {
            let Some(g) = grenze else { continue };
            let w = ist[0].abs();
            let (falsch, einheit, wort) = if zu_viel {
                (w > g + 0.005, "%", "höchstens")
            } else {
                (w < g - 0.0005, "m", "mindestens")
            };
            let text = format!("{was} {} {einheit}, eigener Wert {wort} {} {einheit}", meter(w), meter(g));
            let urteil = if falsch { Urteil::Abweichung } else { Urteil::Gut };
            sage(urteil, Some(ist[1]), text);
        }
        let mut schlepp = None;
        if s.nutzung == Nutzung::Fahrt {
            for &[bei, r] in a.kurven.iter().filter(|k| k[1] < f.radius - 1e-9) {
                sage(
                    Urteil::Abweichung,
                    Some(bei),
                    format!("Kurvenradius {} m, {} braucht {} m", meter(r), f.name, meter(f.radius)),
                );
            }
            for &[bei, w] in &a.knicke {
                sage(
                    Urteil::Abweichung,
                    Some(bei),
                    format!("Knick um {w:.0}° ohne Radius, nicht befahrbar"),
                );
            }
            schlepp = Schlepp::neu(a, f, waende);
            if let Some(q) = &schlepp {
                for (seite, [d, bei]) in [("links", q.links), ("rechts", q.rechts)] {
                    if d > 0.005 {
                        sage(
                            Urteil::Abweichung,
                            Some(bei),
                            format!("Schleppkurve braucht {seite} {} m mehr", meter(d)),
                        );
                    }
                }
                if let Some((bei, name)) = &q.kontakt {
                    sage(Urteil::Abweichung, Some(*bei), format!("{} berührt {name}", f.name));
                }
                if q.links[0] <= 0.005 && q.rechts[0] <= 0.005 && q.kontakt.is_none() {
                    sage(Urteil::Gut, None, format!("{} bleibt in der Fahrbahn", f.name));
                }
            } else if a.knicke.is_empty() {
                sage(Urteil::Offen, None, "Für die Schleppkurve ist die Strecke zu kurz".into());
            }
        }
        if s.stufenlos {
            for q in &a.abschnitte {
                if let Stueck::Treppe(_) = q.stueck {
                    sage(Urteil::Abweichung, Some(q.von), "Treppe unterbricht den stufenlosen Weg".into());
                }
            }
            for (bei, h, was) in &stufen {
                match &u.stufe {
                    Ok(g) if *h > g + 1e-6 => sage(
                        Urteil::Abweichung,
                        Some(*bei),
                        format!("{was} {}, stufenlos höchstens {}", cm(*h), cm(*g)),
                    ),
                    Ok(_) => sage(Urteil::Gut, Some(*bei), format!("{was} stufenlos nutzbar")),
                    Err(e) => sage(Urteil::Offen, Some(*bei), format!("{was} {}: {e}", cm(*h))),
                }
            }
            match &u.steigung {
                Ok(g) if laengs[0].abs() > 100. * g + 1e-4 => sage(
                    Urteil::Abweichung,
                    Some(laengs[1]),
                    format!("Steigung {} %, stufenlos höchstens {} %", meter(laengs[0].abs()), meter(100. * g)),
                ),
                Ok(_) => sage(Urteil::Gut, None, "Steigung für den stufenlosen Weg eingehalten".into()),
                Err(e) => sage(Urteil::Offen, None, e.clone()),
            }
            match &u.breite {
                Ok(g) if breite[0] < g - 1e-6 => sage(
                    Urteil::Abweichung,
                    Some(breite[1]),
                    format!("Breite {} m, stufenlos mindestens {} m", meter(breite[0]), meter(*g)),
                ),
                Ok(_) => sage(Urteil::Gut, None, "Breite für den stufenlosen Weg eingehalten".into()),
                Err(e) => sage(Urteil::Offen, None, e.clone()),
            }
        }
        punkte.sort_by_key(|p| std::cmp::Reverse(p.urteil));
        Befund {
            name: s.name.clone(),
            nutzung: s.nutzung,
            laenge: a.laenge,
            von,
            nach,
            schwelle,
            laengs,
            quer,
            breite,
            wechsel,
            schlepp,
            punkte,
            profil,
        }
    }
    /// Größtes Gefälle der Geländedreiecke unter einer Fläche.
    fn gefaelle_unter(&self, kontur: &[Pt]) -> f64 {
        self.tin
            .iter()
            .map(|&tri| self.surface.xyz(tri))
            .filter(|q| beruehrt(&q.map(|p| Pt::new(p[0], p[1])), kontur))
            .map(|q| {
                let n = normal(q[0], q[1], q[2]);
                100. * (n[0] / n[2]).hypot(n[1] / n[2])
            })
            .fold(0., f64::max)
    }
    /// Stellplätze und Bewegungsflächen prüfen.
    pub(in super::super) fn flaechen_pruefen(&self, u: &Umfeld) -> Vec<Flaechenbefund> {
        let Some(v) = self.verkehr() else {
            return vec![];
        };
        let plot = self.surface.plot();
        let mauern = Umfeld::default()
            .waende(&self.site.forms())
            .into_iter()
            .map(|(id, r)| Hindernis {
                art: Hindernisart::Wand,
                id,
                teile: vec![Hindernisteil::Polygon(r)],
            })
            .collect::<Vec<_>>();
        let alle = [u.hindernisse.as_slice(), mauern.as_slice()].concat();
        let waende = u.waende(&self.site.forms());
        let f = &v.fahrzeug;
        let mut out = vec![];
        for s in &v.stellplaetze {
            let kontur = s.ecken().to_vec();
            let gefaelle = self.gefaelle_unter(&kontur);
            let mut punkte = vec![];
            let passt = f.breite <= s.breite() + 1e-9 && f.laenge <= s.tiefe + 1e-9;
            punkte.push(Punkt {
                urteil: if passt { Urteil::Gut } else { Urteil::Abweichung },
                s: None,
                text: format!(
                    "{} {} × {} m {} auf {} × {} m",
                    f.name,
                    meter(f.laenge),
                    meter(f.breite),
                    if passt { "passt" } else { "passt nicht" },
                    meter(s.tiefe),
                    meter(s.breite())
                ),
            });
            if let Some((name, _)) = waende.iter().find(|(_, r)| beruehrt(&kontur, r)) {
                punkte.push(Punkt {
                    urteil: Urteil::Abweichung,
                    s: None,
                    text: format!("Überschneidet {name}"),
                });
            }
            out.push(Flaechenbefund {
                name: s.name.clone(),
                kontur,
                gefaelle,
                punkte,
            });
        }
        for q in &v.flaechen {
            let koerper = Bewegungskoerper {
                mitte: q.mitte,
                winkel: q.winkel,
                form: q.form,
            };
            let kontur = koerper.kontur();
            let gefaelle = self.gefaelle_unter(&kontur);
            let mut punkte = vec![];
            let mut sage = |urteil, text: String| punkte.push(Punkt { urteil, s: None, text });
            if !terrain::enclosed(&kontur, &plot) {
                sage(Urteil::Abweichung, "Reicht über das Grundstück hinaus".into());
            }
            let w = auswerten(&koerper, &alle);
            for t in w.treffer.iter().filter(|t| t.flaeche > 0.) {
                sage(
                    Urteil::Abweichung,
                    format!("Überschneidet {} {} auf {} m²", t.art.titel(), t.id, meter(t.flaeche)),
                );
            }
            if w.betroffen() == 0 {
                sage(Urteil::Gut, "Frei von Wänden und Einbauten".into());
            }
            if let Some(g) = q.hoechstens {
                let zu_steil = gefaelle > g + 0.005;
                sage(
                    if zu_steil { Urteil::Abweichung } else { Urteil::Gut },
                    format!("Gefälle {} %, eigener Wert höchstens {} %", meter(gefaelle), meter(g)),
                );
            }
            punkte.sort_by_key(|p| std::cmp::Reverse(p.urteil));
            out.push(Flaechenbefund {
                name: q.name.clone(),
                kontur,
                gefaelle,
                punkte,
            });
        }
        out
    }
}
