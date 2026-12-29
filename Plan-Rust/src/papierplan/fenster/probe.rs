//! ENT-04 · Zustände des Bereichs für die Fensterprobe, alle aus den erfundenen
//! Prüfvorlagen.
use super::*;
use crate::papierplan::pruefvorlage::{self, auf_blatt, Eingriffe};
use std::sync::OnceLock;

/// Einmal gelesene Blätter, damit nicht jedes Bild neu rechnet.
struct Proben {
    grundriss: Doc,
    scan: (Blatt, Bildblatt),
    foto: (Blatt, Bildblatt),
    stoerung: (Blatt, Bildblatt),
}

fn vorlage(name: &str, bild: Grau) -> Vorlage {
    Vorlage {
        datei: name.into(),
        summe: "0".repeat(64),
        seite: 0,
        seiten: 1,
        bild: Arc::new(bild),
        hinweis: None,
    }
}
fn gelesen(name: &str, bild: Grau, ecken: Option<[Pt; 4]>) -> R<(Blatt, Bildblatt)> {
    let (ecken, format) = match ecken {
        Some(e) => (e, Format::DinQuer),
        None => (bildecken(&bild), Format::WieImBild),
    };
    let e = Entzerrung::neu(ecken, format)?.ausrichten(&bild)?;
    // Blatt 17,82 m breit, das obere Gesamtmaß 10,36 m.
    let k = e.b / 17.82;
    let p = |x: f64| auf_blatt(Pt::new(x, -1.9)) * k;
    let a = Angaben {
        name: name.into(),
        strecke: (p(-0.18), p(10.18)),
        laenge: 10.36,
        geschoss: 0,
        hoehe: Some(2.73),
        wandbild: Wandbild::Selbst,
    };
    lesung::blatt(&vorlage(&format!("{name}.png"), bild), &e, &a)
}
fn proben() -> R<&'static Proben> {
    static PROBEN: OnceLock<R<Proben>> = OnceLock::new();
    PROBEN
        .get_or_init(|| {
            let doc = pruefvorlage::erdgeschoss()?;
            let sauber = pruefvorlage::sauber(&doc, &Eingriffe::default());
            let stoerung = Eingriffe {
                ohne_symbol: vec![Pt::new(1.5, 3.5)],
                zugezeichnet: vec![Pt::new(2., 5.9)],
                verdeckt: Some((Pt::new(5.7, 1.), Pt::new(6.3, 2.))),
                fehlerfrei: true,
            };
            Ok(Proben {
                scan: gelesen("Erdgeschoss Scan", pruefvorlage::scan(&sauber), None)?,
                foto: gelesen("Erdgeschoss Foto", pruefvorlage::foto(&sauber)?, Some(pruefvorlage::ECKEN))?,
                stoerung: gelesen("Erdgeschoss lückenhaft", pruefvorlage::sauber(&doc, &stoerung), None)?,
                grundriss: doc,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

impl Plan {
    /// Prüfbild `ix` auf einem eigenen leeren Projekt.
    pub(crate) fn papierplan_zeigen(&mut self, ix: usize) -> R<()> {
        self.papierplan = Default::default();
        let p = proben()?;
        self.replace(Doc::default(), "Papierplan");
        self.papierplan.open = true;
        if ix < 2 {
            let bild = pruefvorlage::foto(&pruefvorlage::sauber(&p.grundriss, &Eingriffe::default()))?;
            let daten = Arc::new(bild.png()?);
            let mut x = Einrichtung::neu("Erdgeschoss Foto.png", daten, 1, 0, None)?;
            if ix == 1 {
                let e = Entzerrung::neu(pruefvorlage::ECKEN, Format::DinQuer)?.ausrichten(&x.vorlage.bild)?;
                let k = e.b / 17.82;
                x.strecke = [-0.18, 10.18].map(|v| auf_blatt(Pt::new(v, -1.9)) * k).to_vec();
                (x.laenge, x.hoehe) = ("10,36".into(), "2,73".into());
                x.gerade = Some((e, Arc::new(e.raster(&x.vorlage.bild, 1.)?), 1.));
            }
            self.papierplan.einrichtung = Some(Box::new(x));
            return Ok(());
        }
        let legen = |plan: &mut Plan, (b, bild): &(Blatt, Bildblatt)| -> R<u32> {
            Vorgang::Einlesen { akte: Box::new(b.clone()), ersetzt: None }.ausfuehren(plan)?;
            plan.papierplan.bilder.push((b.herkunft.clone(), bild.clone()));
            Ok(plan.book.papierplaene.zaehler)
        };
        let nr = legen(self, if ix == 3 { &p.stoerung } else { &p.scan })?;
        self.papierplan.waehlen(Some(nr));
        let finden = |b: &Blatt, f: &dyn Fn(&Was) -> bool| b.teile.iter().find(|t| f(&t.was)).map(|t| t.nr);
        match ix {
            4 => {
                let b = self.book.papierplaene.blatt(nr)?.clone();
                // Die Hebeschiebetür ist nur als Verglasung gezeichnet.
                let breit = finden(&b, &|w| matches!(w, Was::Oeffnung { breite, .. } if *breite > 2.));
                let t = b.teil(breit.ok_or("Die breite Öffnung fehlt.")?)?;
                let f = Formular::neu(&b, Some(t.nr), t.was.clone());
                self.papierplan.teil = Some(t.nr);
                self.papierplan.formular = Some((f.clone(), f));
            }
            5 | 6 => {
                texte_eintragen(self, nr)?;
                self.papierplan.reiter = Reiter::Masse;
                if ix == 6 {
                    let foto = legen(self, &p.foto)?;
                    self.papierplan.vergleich = Some(foto);
                }
            }
            7 => {
                uebernehmen(self, nr)?;
                self.papierplan.open = false;
            }
            8 => {
                uebernehmen(self, nr)?;
                let nr = legen(self, &p.foto)?;
                Vorgang::Einstellen { blatt: nr, geschoss: Some(1), hoehe: None }.ausfuehren(self)?;
                self.papierplan.waehlen(Some(nr));
                self.papierplan.reiter = Reiter::Lage;
                self.papierplan.setzen = Setzen::Passpunkt;
                for modell in [Pt::new(0., 0.), Pt::new(10., 0.), Pt::new(10., 9.)] {
                    self.papierplan.passpunkte.push(Passpunkt { blatt: auf_blatt(modell), modell });
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Trägt die Beschriftung der Vorlage ein, mit dem absichtlichen Lesefehler.
fn texte_eintragen(p: &mut Plan, nr: u32) -> R<()> {
    let b = p.book.papierplaene.blatt(nr)?;
    let lesarten = pruefvorlage::beschriftung(&b.teile);
    Vorgang::Texte { blatt: nr, lesarten }.ausfuehren(p)?;
    let a = auf_blatt(Pt::new(-1.2, -0.18));
    let mass = Kontrollmass { name: "Hauslänge".into(), a, b: auf_blatt(Pt::new(-1.2, 9.18)), soll: 9.36 };
    Vorgang::KontrolleSetzen { blatt: nr, mass }.ausfuehren(p).map(|_| ())
}
fn uebernehmen(p: &mut Plan, nr: u32) -> R<()> {
    Vorgang::SichereAnnehmen { blatt: nr }.ausfuehren(p)?;
    Vorgang::Uebernehmen { blatt: nr }.ausfuehren(p).map(|_| ())
}
