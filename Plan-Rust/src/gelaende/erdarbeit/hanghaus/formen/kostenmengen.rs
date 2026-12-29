//! KOS-03 · Aushub, Hinterfüllung, Abfuhr, Verbau und Stützmauern als Mengen
//! für die Baukosten. Volumen und Bodenklassen kommen aus LAND-06 und LAND-07.
//!
//! Der Aushub zählt ab dem geplanten Gelände. Wo es über dem Bestand liegt,
//! gibt es diesen Boden noch nicht. Dort zählt weder Aushub noch Auftrag.
use super::*;
use crate::mitrechnung::mengenliste::{zahl, Einheit::*, Posten};
use baugrund::{Klasse, FUELLUNG, NAMEN, OFFEN};

/// Kleinste Menge, die als Boden ohne Ziel gilt, in m³.
const REST: f64 = 5e-4;
/// Teil der Kennung je Bodenklasse, in der Reihenfolge von [`NAMEN`].
const KLASSEN: [&str; 4] = ["oberboden", "boden", "fels", "offen"];

/// Name der Grube, mit Nummer, falls mehrere Gruben gleich heißen.
fn grubenname(forms: &Forms, i: usize) -> String {
    let name = |p: &Pit| p.bau.as_ref().map_or(String::new(), |b| b.name.trim().to_owned());
    let eigen = name(&forms.pit[i]);
    let einmalig = forms.pit.iter().filter(|p| name(p) == eigen).count() == 1;
    match eigen.as_str() {
        "" => (i + 1).to_string(),
        n if einmalig => n.to_owned(),
        n => format!("{n} {}", i + 1),
    }
}
/// Oberboden im Garten zählt dort als Schicht.
fn oberboden_im_garten(forms: &Forms) -> bool {
    forms.garten.as_ref().is_some_and(|g| {
        let geplant = g.flaechen.iter().filter(|f| f.zustand == garten::Zustand::Planung);
        geplant.flat_map(|f| &f.schichten).any(|s| s.baustoff.to_lowercase().contains("oberboden"))
    })
}

/// Posten aller Bauphasen und der Aushub über dem Bestandsgelände in m³.
fn gruben(site: &Site, forms: &Forms) -> R<(Vec<Posten>, f64)> {
    let stock = site.land.as_ref().ok_or("Für die Baugrube fehlt das Gelände.")?;
    let planung = match site.work.as_ref().map(|w| &w.design) {
        None => None,
        Some(Target::Plane(g)) => Some(g.surface(stock)?),
        Some(Target::Points(t)) => Some(t.clone()),
    };
    let ende = planung.as_ref().unwrap_or(stock);
    let tin = ende.triangulate()?;
    let cut = grube::group(&forms.pit, ende, &tin, site.datum)?;
    let (_, bills) = phasen::analyse(forms, stock, cut.as_ref())?;
    let Some(cut) = cut else { return Ok((vec![], 0.)) };
    let bestand = match site.erdmassen() {
        Some((_, auftrag, _)) if auftrag > 1e-6 => Some(boden::Model::zone(stock, &stock.plot(), 0., 1000.)?),
        _ => None,
    };
    let garten = oberboden_im_garten(forms);
    let mut out: Vec<Posten> = vec![];
    let mut ueber = 0.;
    for (step, bill) in cut.steps.iter().zip(&bills) {
        let phase = step.phase;
        let posten = |art: &str, was: String, name: String, menge: f64, stoff: &str| {
            let kennung = format!("baugrube/{phase}/{was}");
            Posten::neu(kennung, 0, art, format!("Bauphase {phase} · {name}"), (menge, Kubikmeter)).aus(stoff)
        };
        let mut klassen = [0.; 4];
        let mut stoffe: [Vec<String>; 4] = Default::default();
        for (name, menge) in &bill.materials {
            if name == FUELLUNG {
                continue;
            }
            let k = forms.klasse(name).map_or(OFFEN, |k| k as usize);
            klassen[k] += menge;
            stoffe[k].push(format!("{name} {} m³", zahl(*menge, 3)));
        }
        if let Some(b) = &bestand {
            // Dieser Teil hat keine Schicht und liegt in „Ohne Einstufung“.
            let hier = (step.volume - step.rueck - b.belastet(&step.pieces)?).max(0.);
            klassen[OFFEN] = (klassen[OFFEN] - hier).max(0.);
            ueber += hier;
        }
        for k in 0..4 {
            let weg = format!("Feste Masse ohne Auflockerung. {}", stoffe[k].join(" + "));
            out.push(
                posten("erdbau/aushub", format!("aushub/{}", KLASSEN[k]), format!("Aushub {}", NAMEN[k]), klassen[k], NAMEN[k])
                    .weil(weg.trim_end()),
            );
        }
        out.push(
            posten("erdbau/aushub", "aushub/hinterfuellung".into(), "Aushub alter Hinterfüllung".into(), step.rueck, FUELLUNG)
                .weil("Hinterfüllung einer früheren Phase, feste Masse"),
        );

        let flow = forms.flows.get(&phase).cloned().unwrap_or_default();
        let wieder = |oben: bool| {
            let teile = flow.posten.iter().filter(|p| (p.klasse == Klasse::Oberboden) == oben);
            teile.map(|p| p.wiedereinbau).sum::<f64>()
        };
        let lager = (flow.reuse + wieder(false)).min(step.fuellung);
        let geliefert = flow.supply.min(step.fuellung - lager);
        for (was, stoff, menge) in [("lager", "aus dem Lager", lager), ("geliefert", "geliefert", geliefert)] {
            out.push(
                posten("erdbau/hinterfuellung", format!("fuellung/{was}"), format!("Hinterfüllung {stoff}"), menge, stoff)
                    .weil("Eingebaute feste Masse, der Wiedereinbau ist enthalten"),
            );
        }
        let fehlt = step.fuellung - lager - geliefert;
        if fehlt > REST {
            let p = posten(
                "erdbau/hinterfuellung",
                "fuellung/offen".into(),
                "Hinterfüllung ohne Herkunft".into(),
                fehlt,
                "ohne Herkunft",
            );
            out.push(p.fehlt(format!(
                "Für {} m³ Hinterfüllung unter „Baugrube“ Wiedereinbau oder Zufuhr eintragen.",
                zahl(fehlt, 3)
            )));
        }
        for (k, menge) in flow.posten.iter().map(|p| (p.klasse as usize, p.abfuhr)).chain([(OFFEN, flow.haul)]) {
            out.push(
                posten("erdbau/abfuhr", format!("abfuhr/{}", KLASSEN[k]), format!("Abfuhr {}", NAMEN[k]), menge, NAMEN[k])
                    .weil("Feste Masse ohne Auflockerung"),
            );
        }
        if !garten {
            let name = "Oberboden aus dem Lager andecken".into();
            out.push(posten("erdbau/oberboden", "oberboden".into(), name, wieder(true), NAMEN[0]));
        }
    }
    if let Some(b) = bills.last() {
        // Ohne Bodenklasse verplante Mengen lassen das Lager je Klasse offen.
        let reste: Vec<(usize, f64)> = if b.klassen.ohne > 1e-9 {
            vec![(OFFEN, b.stored - ueber)]
        } else {
            (0..4).map(|k| (k, b.klassen.lager[k] - if k == OFFEN { ueber } else { 0. })).collect()
        };
        for (k, menge) in reste.into_iter().filter(|r| r.1 > REST) {
            let name = format!("{} im Lager ohne Ziel", NAMEN[k]);
            out.push(
                Posten::neu(format!("baugrube/lager/{}", KLASSEN[k]), 0, "erdbau/lagerrest", name, (menge, Kubikmeter))
                    .aus(NAMEN[k])
                    .weil("Aushub − Wiedereinbau − Abfuhr nach der letzten Bauphase"),
            );
        }
    }
    for (i, m2) in cut.verbau.iter().enumerate() {
        let name = grubenname(forms, i);
        let titel = format!("Baugrube {name} · Verbau");
        out.push(
            Posten::neu(format!("baugrube/verbau/{name}"), 0, "erdbau/verbau", titel, (*m2, Quadratmeter))
                .weil("Ansichtsfläche von der Sohle bis zum geplanten Gelände, ohne Einbindetiefe"),
        );
    }
    Ok((out, ueber))
}

impl Site {
    /// Mengen der Baugruben und Stützmauern. Dazu der Aushub über dem
    /// Bestandsgelände in m³, der im Auftrag nicht mitzählt.
    pub(crate) fn baugrubenposten(&self) -> (Vec<Posten>, f64) {
        let forms = self.forms();
        let (mut out, ueber) = if forms.pit.is_empty() {
            (vec![], 0.)
        } else {
            gruben(self, &forms).unwrap_or_else(|e| {
                let p = Posten::neu("baugrube", 0, "erdbau/aushub", "Baugrube", (0., Kubikmeter));
                (vec![p.fehlt(e)], 0.)
            })
        };
        for (i, w) in forms.wall.iter().enumerate() {
            let lang = w.a.dist(w.b);
            let titel = format!("Stützmauer {}", i + 1);
            out.push(
                Posten::neu(
                    format!("baugrube/stuetzmauer/{}", i + 1),
                    0,
                    "aussen/stuetzmauer",
                    titel,
                    (lang * w.height, Quadratmeter),
                )
                .dick(w.width)
                .auch(lang, Meter)
                .weil(format!("{} m lang, {} m hoch, ohne Fundament", zahl(lang, 2), zahl(w.height, 2))),
            );
        }
        (out, ueber)
    }
    /// Synthetischer Prüffall aus LAND-07: Keller und Anbau in vier Phasen.
    pub(crate) fn grubenbeispiel() -> R<Self> {
        const CSV: &str = include_str!("../../../../../Test/LAND-07/Grundstueck.csv");
        let base = Self {
            land: Some(Terrain::parse(CSV, "Synthetisches Prüfgrundstück".into())?),
            datum: 100.,
            show_land: true,
            ..Default::default()
        };
        let mut forms = Forms::default();
        let mut studie = Study::prepare(&base, &forms)?;
        for v in beispiel::keller_und_anbau() {
            let (f, s, _) = studie.eintragen(&base, &forms, &v)?;
            (forms, studie) = (f, s);
        }
        Ok(studie.site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        detail::Book,
        kern::Doc,
        mitrechnung::{mengenliste::Speicher, Abbruch},
    };

    fn posten(site: Site) -> Vec<Posten> {
        let book = Book { site, ..Default::default() };
        Speicher::default().liste(&Doc::default(), &book, &Abbruch::default()).unwrap().to_vec()
    }
    #[track_caller]
    fn menge(l: &[Posten], kennung: &str, soll: f64) {
        let p = l.iter().find(|p| p.kennung == kennung).unwrap_or_else(|| panic!("{kennung} fehlt"));
        assert!((p.menge - soll).abs() < 1e-5, "{kennung}: {} statt {soll}", p.menge);
    }
    fn eben() -> Site {
        Site { work: None, ..Site::grubenbeispiel().unwrap() }
    }

    /// Prüfblatt Abschnitt 4: Planung auf 101,00 m, Bestand auf 100,00 m.
    #[test]
    fn aufgefuelltes_gelaende_zaehlt_ueber_der_grube_nicht() {
        let g = Pit {
            center: Pt::new(30., 20.),
            width: 8.,
            length: 6.,
            depth: 2.,
            reference: Some(101.),
            run: 0.5,
            ..Pit::default()
        };
        let mut plan = Study::prepare(&eben(), &Forms::default()).unwrap().site;
        let work = plan.work.as_mut().unwrap();
        work.forms = None;
        work.design = Target::Plane(Grade { x: 0., y: 0., z: 101., sx: 0., sy: 0. });
        // Ohne Grube zählt der ganze Auftrag, 60 × 40 × 1 m.
        let ohne = Study::prepare(&plan, &Forms::default()).unwrap().site;
        menge(&posten(ohne), "erdbau/auftrag", 2400.);

        let site = Study::prepare(&plan, &Forms { pit: vec![g], ..Forms::default() }).unwrap().site;
        let l = posten(site);
        menge(&l, "baugrube/1/aushub/offen", 55.333333333);
        menge(&l, "baugrube/lager/offen", 55.333333333);
        menge(&l, "erdbau/auftrag", 2328.666666667);
        assert!(l.iter().all(|p| p.art != "erdbau/abtrag"));
    }

    /// LAND-07, eigener Rechenfall: Grube 8 × 6 m, 2 m tief, ganz verbaut.
    #[test]
    fn verbau_und_fehler_bleiben_sichtbar() {
        let (base, forms) = (eben(), Forms::default());
        let s = Study::prepare(&base, &forms).unwrap();
        let v = baugrube::Vorgang::Baugrube(baugrube::Bauschritt::GrubeAnlegen {
            name: "Technik".into(),
            bauwerk: vec![[20., 14.], [28., 14.], [28., 20.], [20., 20.]],
            arbeitsraum: 0.,
            sohle: 98.,
            ausladung: 0.5,
            phase: 1,
            seiten: (1..=4)
                .map(|kante| baugrube::Seitenangabe {
                    kante,
                    art: baugrube::Art::Verbau,
                    text: "Trägerbohlwand".into(),
                    arbeitsraum: None,
                })
                .collect(),
        });
        let (_, s, _) = s.eintragen(&base, &forms, &v).unwrap();
        let l = posten(s.site.clone());
        menge(&l, "baugrube/1/aushub/offen", 96.);
        menge(&l, "baugrube/verbau/Technik", 56.);

        // Ohne Gelände gibt es keine Menge, aber auch keine Null.
        let l = posten(Site { land: None, ..s.site });
        let p = l.iter().find(|p| p.kennung == "baugrube").unwrap();
        assert!(p.offen.is_some());
    }
}
