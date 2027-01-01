//! STR-07: Beplankung, Befestigungsabstand und Randrippen einer Wand. Die
//! Produkte stammen aus dem Fachstand, dort sind sie mit Quelle belegt.
use super::*;
use crate::{
    bemessung::{
        holz::{angabe, erster, zahl, Suchlauf, Urteil},
        Angabe,
    },
    holzbau::suche::{ist_c24, kvh, KVH_QUELLE},
};

const HINWEISE: &[&str] = &[
    "Synthetische Prüfannahmen",
    "AT · Nationale Angaben",
    "Gesamtgleichgewicht EQU",
];
const WEITERE: usize = 3;

pub(crate) struct Loesung {
    pub angaben: Vec<Angabe>,
    pub urteil: Urteil,
    pub geprueft: usize,
    pub quellen: Vec<String>,
    pub eingabe: Value,
}
impl Eingabe {
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, id: &str, run: &str) -> bool {
        let Some(nr) = self.waende.iter().position(|w| w.id == id) else {
            return true;
        };
        let neu = self.waende[nr].key(self, run);
        std::mem::replace(&mut self.waende[nr].stand, neu.clone()) == neu
    }
}
impl Wand {
    fn seiten(&self) -> impl Iterator<Item = &Seite> {
        self.tafeln.iter().flat_map(|t| t.seiten.iter().flatten())
    }
    /// Verschiedene Werte aller Seiten in einem Text.
    fn text(&self, f: impl Fn(&Seite) -> String) -> String {
        let werte = self.seiten().map(f).collect::<BTreeSet<_>>();
        werte.into_iter().collect::<Vec<_>>().join(" / ")
    }
    fn rippen(&self) -> String {
        let werte = self.tafeln.iter().map(|t| zahl(t.rand_mm));
        let werte = werte.collect::<BTreeSet<_>>();
        werte.into_iter().collect::<Vec<_>>().join(" / ")
    }
}
/// Produkt ohne Anordnung, damit gleiche Produkte nur einmal vorkommen.
fn produkt(q: &Seite) -> Seite {
    Seite {
        s_mm: 0.,
        s_mitte_mm: 0.,
        kante_mm: 0.,
        ..q.clone()
    }
}
/// Dünne Beplankung zuerst, je Produkt der größte Abstand zuerst. `None`
/// behält die Produkte der Wand.
fn varianten(e: &Eingabe, w: &Wand, run: &str) -> Vec<Wand> {
    let bisher = w.seiten().map(produkt).collect::<Vec<_>>();
    let dicke = bisher.iter().map(|q| q.dicke_mm).fold(0., f64::max);
    let mut produkte = vec![(dicke, None)];
    for q in e.waende.iter().flat_map(Wand::seiten).map(produkt) {
        let neu = Some(q.clone());
        if bisher.iter().any(|x| *x != q) && produkte.iter().all(|x| x.1 != neu) {
            produkte.push((q.dicke_mm, neu));
        }
    }
    // Stabile Sortierung: Bei gleicher Dicke bleibt der Bestand vorn.
    produkte.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut raster = (4..=20).map(|i| f64::from(i) * 10.).collect::<Vec<_>>();
    raster.extend(w.seiten().map(|q| q.s_mm));
    raster.sort_by(|a, b| b.total_cmp(a));
    raster.dedup();
    let mut aus = Vec::new();
    for (_, neu) in &produkte {
        for &s in &raster {
            let mut v = w.clone();
            for q in v.tafeln.iter_mut().flat_map(|t| t.seiten.iter_mut()) {
                let Some(q) = q else { continue };
                let (mitte, kante) = (q.s_mitte_mm, q.kante_mm);
                if let Some(neu) = neu {
                    *q = neu.clone();
                }
                q.s_mm = s;
                // Am Zwischenständer höchstens der doppelte Randabstand.
                q.s_mitte_mm = mitte.min(2. * s);
                q.kante_mm = kante;
            }
            v.stand = v.key(e, run);
            aus.push(v);
        }
    }
    aus
}
/// Breitere Randrippen gleicher Tiefe aus der KVH-Reihe.
fn breitere(e: &Eingabe, w: &Wand, run: &str) -> Vec<Wand> {
    let breite = w.tafeln.iter().map(|t| t.rand_mm).fold(0., f64::max);
    if w.holz.bsh || !ist_c24(&w.holz.klasse) {
        return Vec::new();
    }
    kvh()
        .into_iter()
        .filter(|m| m[1] == w.tiefe_mm && m[0] > breite)
        .flat_map(|m| {
            let mut v = w.clone();
            for t in &mut v.tafeln {
                t.rand_mm = m[0];
            }
            varianten(e, &v, run)
        })
        .collect()
}
fn urteil(w: &Wand, e: &Eingabe, s: &System, run: &str, f: (&Netz, &Lauf)) -> R<Urteil> {
    Urteil::lesen(&w.rechnen(e, s, run, Some(f))?, HINWEISE)
}
pub(crate) fn suchen(
    id: &str,
    e: &Eingabe,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Loesung> {
    let nr = e.waende.iter().position(|w| w.id == id);
    let nr = nr.ok_or("Wand fehlt im Nachweis.")?;
    let w = &e.waende[nr];
    urteil(w, e, s, run, (m, l))?;
    let lauf =
        |v: Vec<Wand>| -> Suchlauf<Wand> { erster(v, WEITERE, |w| urteil(w, e, s, run, (m, l))) };
    let mut z = lauf(varianten(e, w, run));
    let mut quellen = vec![
        "Beplankung und Verbindungsmittel aus dem Fachstand mit den dort belegten Quellen".into(),
        "Abstände im 10-mm-Raster innerhalb der Grenzen von EC5 9.2.4.2 und 10.8.2".into(),
    ];
    if z.fund.is_none() {
        let bisher = z.geprueft;
        z = lauf(breitere(e, w, run));
        z.geprueft += bisher;
        if let Some((neu, u)) = &mut z.fund {
            for t in &neu.tafeln {
                if let Some(g) = t.ankerbereich.as_ref().filter(|g| g.gilt(t.rand_mm)) {
                    quellen.push(format!(
                        "{} · Endanker bei {} mm Randrippenbreite · {}",
                        t.name,
                        zahl(t.rand_mm),
                        g.beleg
                    ));
                } else {
                    u.offen.insert("Breitere Randrippen verschieben die Achse der Endverankerung. Widerstand und Steifigkeit der Verankerung für die neue Breite belegen.".into());
                }
            }
            quellen.push(KVH_QUELLE.into());
        }
    }
    let (mut neu, urteil) = z
        .fund
        .ok_or_else(|| format!("Keine ausreichende Ausführung gefunden. {}", z.grund))?;
    let mut angaben = Vec::new();
    let mut dazu = |name: &str, f: &dyn Fn(&Wand) -> String, einheit: &str| {
        angaben.push(angabe(name, f(w), f(&neu), einheit, false));
    };
    dazu(
        "Beplankung",
        &|w| w.text(|q| format!("{} {} mm", q.bezeichnung, zahl(q.dicke_mm))),
        "",
    );
    dazu("Verbindungsmittel", &|w| w.text(|q| q.produkt.clone()), "");
    dazu(
        "Abstand am Plattenrand",
        &|w| w.text(|q| zahl(q.s_mm)),
        "mm",
    );
    if w.tafeln.iter().any(|t| !t.mitte_mm.is_empty()) {
        dazu(
            "Abstand am Zwischenständer",
            &|w| w.text(|q| zahl(q.s_mitte_mm)),
            "mm",
        );
    }
    dazu("Breite der Randrippen", &Wand::rippen, "mm");
    neu.stand.clear();
    let mut eingabe = e.clone();
    eingabe.waende[nr] = neu;
    Ok(Loesung {
        angaben,
        urteil,
        geprueft: z.geprueft,
        quellen,
        eingabe: json!(eingabe),
    })
}

#[cfg(test)]
mod proben {
    use super::super::pruefung::{basis, beispiel};
    use super::*;
    use crate::{bemessung::holz::vorschlag, entwurf, plan::Plan};

    const ID: &str = "BW-01";

    /// Einseitige Beplankung mit anderthalbfachem Wind: +6 und −4,5 kN.
    fn wand(p: &Plan) -> entwurf::Stand {
        let mut stand = beispiel(p, false);
        let s = &mut stand.system;
        for l in s.lasten.iter_mut().filter(|l| l.fall.starts_with('W')) {
            l.v = l.v.map(|x| 1.5 * x);
        }
        s.bestaetigt = s.stand(p);
        let run = s.bestaetigt.clone();
        let e = stand.holztafel.as_mut().unwrap();
        let mut w = e.waende[0].clone();
        for t in &mut w.tafeln {
            t.seiten[1] = None;
        }
        // Die Ersatzschale steht für die beidseitige Beplankung. Ihre
        // Abweichung ist hier nicht Gegenstand der Prüfung.
        w.toleranz_prozent = 100.;
        w.stand = w.key(e, &run);
        e.waende[0] = w;
        stand
    }

    #[test]
    fn str07_ankerbereich_beide_grenzen_und_beleg() {
        let mut b = Ankerbereich {
            breite_mm: [80., 120.],
            beleg: "Versuch A".into(),
        };
        assert!(b.gilt(80.) && b.gilt(120.) && !b.gilt(120.01));
        b.beleg.clear();
        assert!(!b.gilt(100.));
    }
    #[test]
    fn groesster_ausreichender_abstand() {
        let (_, p) = basis();
        let stand = wand(&p);
        let v = vorschlag(&stand, &p, ID);
        assert_eq!(v.nachweis, 27);
        let a = v.angaben.iter().find(|a| a.name.contains("Plattenrand"));
        assert_eq!(a.unwrap().nachher, "90", "{v:?}");
        assert!(v.angaben.iter().all(|a| !a.im_modell));
        // Drahtnagel 3,1 × 65 in 18 mm OSB, Johansen-Modus d: 0,82804 kN.
        // Wind mit kmod = 1,0 für beide Baustoffe, γM = 1,3.
        // Je Tafel halbe Last: 1,5·6 kN + 1,35·12 kN / 70 aus Schiefstellung.
        let last = 0.5 * (1.5 * 6. + 1.35 * 12. / 70.);
        let eta = |s: f64| last * s / (1000. * (2. / 3.) * 0.8280391538 / 1.3);
        assert!(eta(90.) < 1. && eta(100.) > 1.);
        assert!((v.ausnutzung.unwrap() - eta(90.)).abs() < 1e-6, "{v:?}");
        // Das Fenster verlangt weiterhin einen gesonderten Nachweis.
        assert!(!v.annehmbar());
        // Ohne Kopfkraft in einem Lastfall bleibt auch die Verschiebung offen.
        assert_eq!(v.offen.len(), 2, "{v:?}");
        for grund in ["Öffnungen", "nahezu verschwindender Kopfkraft"] {
            assert!(v.offen.iter().any(|x| x.contains(grund)), "{v:?}");
        }
        // Der nächste Abstand fällt im vorhandenen Nachweis durch.
        let s = &stand.system;
        let e = stand.holztafel.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let weit = varianten(e, &e.waende[0], &s.bestaetigt)
            .into_iter()
            .find(|w| w.seiten().all(|q| q.s_mm == 100.))
            .unwrap();
        let u = urteil(&weit, e, s, &s.bestaetigt, (&m, &l)).unwrap();
        assert!((u.eta - eta(100.)).abs() < 1e-6);
    }

    #[test]
    fn fehlende_angaben_sperren() {
        let (_, p) = basis();
        let mut stand = wand(&p);
        let run = stand.system.bestaetigt.clone();
        let e = stand.holztafel.as_mut().unwrap();
        let mut w = e.waende[0].clone();
        w.lastpfad.clear();
        w.stand = w.key(e, &run);
        e.waende[0] = w;
        let v = vorschlag(&stand, &p, ID);
        assert!(!v.annehmbar() && v.angaben.is_empty());
        assert!(v.offen[0].contains("belegen"), "{v:?}");
    }
}
