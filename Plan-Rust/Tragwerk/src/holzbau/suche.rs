//! STR-07: Lieferreihen und Einzelurteil für die Querschnittssuche. Gerechnet
//! wird ausschließlich mit dem vorhandenen Nachweis dieses Moduls.
use super::*;
use crate::bemessung::holz::Urteil;

/// Vorzugsquerschnitte KVH® NSi, Fichte/Tanne, C24/C24M. Breite und Höhen in mm.
const KVH: [(u32, &[u32]); 5] = [
    (60, &[100, 120, 140, 160, 180, 200, 220, 240]),
    (80, &[120, 160, 180, 200, 220, 240]),
    (100, &[100, 160, 200, 240]),
    (120, &[120, 160, 200, 240]),
    (140, &[140]),
];
pub(crate) const KVH_QUELLE: &str = "Vorzugsquerschnitte KVH NSi C24/C24M · Überwachungsgemeinschaft KVH e.V., Technische Informationen, Stand 03/2016, Tabelle 4.1 · gleichlautend Holzbau Deutschland, Bauholz, Konstruktionsvollholz, Balkenschichtholz, 11/2017, Tabelle 3";
const BSH_QUELLE: &str = "Brettschichtholz, Breite ab 60 mm in 20-mm-Stufen bis 240 mm, Höhe ab 120 mm in 40-mm-Stufen bis 2000 mm, h/b höchstens 10 · Studiengemeinschaft Holzleimbau, holzbau handbuch R4 T2 F2, 10/2024, Abschnitt 3.4.4.4";

/// Texte des Nachweises, die nicht auf eine fehlende Angabe hinweisen.
/// Unbekannte oder geänderte Texte bleiben offen und sperren den Vorschlag.
pub(crate) const HINWEISE: &[&str] = &[
    "Synthetische Einwirkungen",
    "Österreichische Eingabewerte und Ergänzungen",
    // Entscheidung vom 25.12.2026: Fehlt der Querdruck, warnt der Vorschlag nur.
    OHNE_QUERDRUCK,
    "ULS_EQU",
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reihe {
    /// Kleinere und größere Seite in mm, nach Fläche und dann nach Höhe geordnet.
    pub masse: Vec<[f64; 2]>,
    pub quelle: String,
}
fn ordnen(mut masse: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    masse.sort_by(|a, b| {
        (a[0] * a[1])
            .total_cmp(&(b[0] * b[1]))
            .then(a[1].total_cmp(&b[1]))
    });
    masse.dedup();
    masse
}
pub(crate) fn kvh() -> Vec<[f64; 2]> {
    ordnen(
        KVH.iter()
            .flat_map(|(b, h)| h.iter().map(move |h| [f64::from(*b), f64::from(*h)]))
            .collect(),
    )
}
pub(crate) fn bsh() -> Vec<[f64; 2]> {
    let mut masse = Vec::new();
    for b in (60..=240_u32).step_by(20) {
        for h in (120..=2000_u32).step_by(40) {
            if (b..=10 * b).contains(&h) {
                masse.push([f64::from(b), f64::from(h)]);
            }
        }
    }
    ordnen(masse)
}
pub(crate) fn ist_c24(klasse: &str) -> bool {
    matches!(
        klasse.trim().to_ascii_uppercase().as_str(),
        "C24" | "C24M" | "C24/C24M"
    )
}
impl Eingabe {
    /// Lieferreihe zur eingetragenen Holzart. Für andere Klassen gelten nur
    /// Querschnitte, die im Fachstand mit derselben Klasse bereits vorkommen.
    pub(crate) fn reihe(&self, liste: &Liste, s: &System) -> R<Reihe> {
        let h = &self.holz;
        if h.art == Bauart::Brettschichtholz {
            return Ok(Reihe {
                masse: bsh(),
                quelle: BSH_QUELLE.into(),
            });
        }
        if h.art == Bauart::Vollholz && ist_c24(&h.klasse) {
            return Ok(Reihe {
                masse: kvh(),
                quelle: KVH_QUELLE.into(),
            });
        }
        let masse = ordnen(
            s.teile
                .iter()
                .filter(|t| liste.get(&t.id).is_some_and(|v| self.gleiche_art(v)))
                .map(|t| [t.b.min(t.h) * 1000., t.b.max(t.h) * 1000.])
                .collect(),
        );
        if masse.len() < 2 {
            return Err(format!("Querschnittsreihe für {} fehlt. Im Fachstand ist kein weiterer Querschnitt dieser Klasse vorhanden. Lieferreihe mit Quelle ergänzen oder KVH C24 beziehungsweise Brettschichtholz wählen.", h.klasse));
        }
        Ok(Reihe {
            masse,
            quelle: format!("Querschnitte der Klasse {} aus dem Fachstand", h.klasse),
        })
    }
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, id: &str, run: &str) -> bool {
        let neu = self.schluessel(run, id);
        std::mem::replace(&mut self.bestaetigt, neu.clone()) == neu
    }
    pub(crate) fn gleiche_art(&self, v: &Self) -> bool {
        self.holz.art == v.holz.art
            && self.holz.klasse == v.holz.klasse
            && self.holz.keilgezinkt == v.holz.keilgezinkt
    }
    pub(crate) fn ohne_keilzinkung(&self) -> bool {
        self.holz.art == Bauart::Vollholz && !self.holz.keilgezinkt
    }
    /// Eingabe für einen neuen Querschnitt in mm. Eine Kontaktfläche kann nicht
    /// breiter sein als das Holz und wird dafür höchstens verkleinert.
    pub(crate) fn angepasst(
        &self,
        id: &str,
        run: &str,
        [b, h]: [f64; 2],
    ) -> (Self, Vec<[String; 3]>) {
        let mut v = self.clone();
        let mut geaendert = Vec::new();
        for k in &mut v.kontakte {
            let grenze = if k.richtung.index() == 2 { b } else { h };
            if k.breite_mm > grenze {
                geaendert.push([
                    k.name.clone(),
                    format!("{}", k.breite_mm),
                    format!("{grenze}"),
                ]);
                k.breite_mm = grenze;
            }
        }
        v.bestaetigt = v.schluessel(run, id);
        (v, geaendert)
    }
    /// Zum Übernehmen in den Fachstand. Die Bestätigung gibt der Mensch.
    pub(crate) fn uebergabe(&self) -> Value {
        let mut v = self.clone();
        v.bestaetigt.clear();
        json!(v)
    }
}
pub(crate) fn urteil(
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    m: &Netz,
    l: &Lauf,
    abgleich: bool,
) -> R<Urteil> {
    let e = nachweisen(v, t, run, s, m, l, abgleich)?;
    let (eta, fall, regel) = e
        .gzt
        .iter()
        .map(|g| (g.maximal, &g.fall, &g.massgebend))
        .chain(e.gzg.iter().map(|g| (g.maximal, &g.fall, &g.massgebend)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .ok_or("Holznachweis ohne Ergebnis.")?;
    Ok(Urteil::neu(eta, fall, regel, e.offen, HINWEISE))
}

/// Vollständige Angaben für einen Einfeldstab in C24, NK 1, zum Prüfen.
#[cfg(test)]
pub(crate) fn probe(s: &System, t: &Körper, kontakt_mm: f64) -> Eingabe {
    let quelle = "Synthetische Prüfannahmen, keine bauaufsichtliche Geltung".to_string();
    let l = laenge(t);
    let mut v = Eingabe::neu(s, t);
    v.geltung = quelle.clone();
    v.holz = Stoff::c24();
    v.nk = 1;
    v.dauer.insert(
        "Q".into(),
        Dauer {
            kled: Kled::Mittel,
            quelle: quelle.clone(),
        },
    );
    v.stabil = Stabil {
        knicklaenge_m: [l; 2],
        kippen: Kippform::Laenge,
        kipp_laenge_m: 0.9 * l,
        beleg: quelle.clone(),
    };
    v.auflagerbeleg = quelle.clone();
    if kontakt_mm > 0. {
        for (name, x) in [("A", 0.), ("B", l)] {
            v.kontakte.push(Kontakt {
                name: name.into(),
                station_m: x,
                kraft: Lagerart::Direkt,
                richtung: Achse::PlusZ,
                breite_mm: kontakt_mm,
                laenge_mm: 120.,
                rand_mm: if x == 0. { [0., 30.] } else { [30., 0.] },
                l1_mm: 1000. * l - 120.,
                fall_de: Kc90::Einzellager,
                kc_at: 1.,
                beleg: quelle.clone(),
            });
        }
    }
    v.felder[0].grenzen = [[300., 200., 300.]; 2];
    v.feldbeleg = quelle;
    v.gleiches_kriechen = true;
    v.voraussetzungen = true;
    v.bestaetigt = v.schluessel(&s.bestaetigt, &t.id);
    v
}

#[cfg(test)]
mod proben {
    use super::*;
    use crate::{bemessung::holz::vorschlag, entwurf::Stand, plan::Plan};

    /// Einfeldträger aus der Modulprüfung mit anderen Lasten in kN/m.
    fn traeger(g: f64, q: f64) -> (Plan, Stand) {
        let (p, mut s, _) = super::super::pruefung::beispiel(false);
        for l in &mut s.lasten {
            l.v[2] = -if l.fall == "G" { g } else { q };
        }
        s.bestaetigt = s.stand(&p);
        let v = probe(&s, &s.teile[0], 180.);
        let mut stand = Stand::neu(&p);
        stand.holzbau = Liste::from([("H1".into(), v)]);
        stand.system = s;
        (p, stand)
    }
    /// Anfangsdurchbiegung eines Einfeldträgers samt Schub, bezogen auf L/300.
    fn anfang(b: f64, h: f64, q: f64) -> f64 {
        let l = 6000_f64;
        let i = b * h.powi(3) / 12.;
        (5. * q * l.powi(4) / (384. * 11000. * i) + 1.2 * q * l * l / (8. * 690. * b * h))
            / (l / 300.)
    }

    #[test]
    fn reihen_stimmen_mit_den_tabellen_ueberein() {
        let k = kvh();
        assert_eq!(k.len(), 23);
        assert_eq!(k[0], [60., 100.]);
        assert!(k.contains(&[140., 140.]) && !k.contains(&[100., 120.]));
        assert!(k.windows(2).all(|p| p[0][0] * p[0][1] <= p[1][0] * p[1][1]));
        let g = bsh();
        assert!(g.contains(&[80., 400.]) && !g.contains(&[60., 640.]));
        assert!(!g.contains(&[80., 380.]) && !g.contains(&[160., 120.]));
    }

    #[test]
    fn balken_kleinster_ausreichender_querschnitt() {
        let (p, stand) = traeger(0.4, 0.6);
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.nachweis, 7);
        assert_eq!(v.angaben[0].nachher, "80");
        assert_eq!(v.angaben[1].nachher, "240");
        assert!(v.angaben.iter().take(2).all(|a| a.im_modell));
        // 80/240: w = 17,05 mm bei L/300 = 20 mm.
        let eta = anfang(80., 240., 1.);
        assert!((eta - 0.85268).abs() < 1e-4);
        assert!((v.ausnutzung.unwrap() - eta).abs() < 1e-6);
        // Alle davorliegenden Querschnitte scheitern bereits an der Durchbiegung.
        let stelle = kvh().iter().position(|m| *m == [80., 240.]).unwrap();
        assert_eq!(v.geprueft, stelle + 1);
        for [b, h] in &kvh()[..stelle] {
            assert!(anfang(*b, *h, 1.) > 1., "{b}/{h}");
        }
        // Der nächstkleinere Querschnitt gleicher Breite, neu gerechnet.
        let mut klein = stand.clone();
        klein.system.teile[0].b = 0.08;
        klein.system.teile[0].h = 0.22;
        klein.system.bestaetigt = klein.system.stand(&p);
        let s = &klein.system;
        let e = probe(s, &s.teile[0], 80.);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let u = urteil(&e, &s.teile[0], &s.bestaetigt, s, &m, &l, true).unwrap();
        assert!((u.eta - anfang(80., 220., 1.)).abs() < 1e-6 && u.eta > 1.);
        // Die Eingabe trägt die verkleinerte Kontaktbreite und keine Bestätigung.
        assert_eq!(v.eingabe["bestaetigt"], "");
        assert_eq!(v.eingabe["kontakte"][0]["breite_mm"], 80.);
        assert_eq!(stand.holzbau["H1"].kontakte[0].breite_mm, 180.);
    }

    /// Ohne Kontakt und ohne Lagerungsbeleg bleibt der Vorschlag annehmbar.
    /// Er trägt die Warnung zum Querdruck.
    #[test]
    fn fehlender_querdruck_steht_als_warnung_am_vorschlag() {
        let (p, mut stand) = traeger(0.4, 0.6);
        let mut e = probe(&stand.system, &stand.system.teile[0], 0.);
        e.auflagerbeleg.clear();
        e.bestaetigt = e.schluessel(&stand.system.bestaetigt, "H1");
        stand.holzbau.insert("H1".into(), e);
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.angaben[0].nachher, "80");
        assert_eq!(v.angaben[1].nachher, "240");
        assert!(v.quellen.iter().any(|q| q.contains(OHNE_QUERDRUCK)));
    }

    /// 30 mm Auflagerlänge ohne Ausbreitung und mit kc,90 = 1. Für die
    /// Biegung reicht 80/240, für die Auflagerpressung ist es zu schmal.
    #[test]
    fn querdruck_bestimmt_die_breite() {
        let (p, mut stand) = traeger(0.4, 0.6);
        let run = stand.system.bestaetigt.clone();
        let e = stand.holzbau.get_mut("H1").unwrap();
        for k in &mut e.kontakte {
            (k.laenge_mm, k.rand_mm, k.fall_de) = (30., [0.; 2], Kc90::Grundwert);
        }
        e.bestaetigt = e.schluessel(&run, "H1");
        // A = (1,35·0,4 + 1,5·0,6)·3 = 4,32 kN, fc,90,d = 2,5·0,8/1,3.
        let druck = |b: f64| 4320. / (30. * b) / (2.5 * 0.8 / 1.3);
        assert!((druck(80.) - 1.17).abs() < 1e-9 && druck(120.) < 1.);
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.angaben[0].nachher, "120");
        assert_eq!(v.angaben[1].nachher, "200");
        // Danach ist wieder die Anfangsdurchbiegung maßgebend.
        assert!((v.ausnutzung.unwrap() - anfang(120., 200., 1.)).abs() < 1e-6);
        // 80/240 scheitert allein an der Auflagerpressung.
        let mut klein = stand.clone();
        (klein.system.teile[0].b, klein.system.teile[0].h) = (0.08, 0.24);
        klein.system.bestaetigt = klein.system.stand(&p);
        let s = &klein.system;
        let (e, _) = stand.holzbau["H1"].angepasst("H1", &s.bestaetigt, [80., 240.]);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let u = urteil(&e, &s.teile[0], &s.bestaetigt, s, &m, &l, true).unwrap();
        assert!(u.regel.contains("Querdruck"), "{u:?}");
        assert!((u.eta - druck(80.)).abs() < 1e-6);
    }

    /// Im zweiten Durchlauf sind Bestätigungen geleert. Das Ergebnis bleibt
    /// gleich, der Vorschlag nennt die fehlende Bestätigung.
    #[test]
    fn eingabe_ohne_bestaetigung_wird_neu_gebunden() {
        let (p, mut stand) = traeger(0.4, 0.6);
        let vorher = vorschlag(&stand, &p, "H1");
        assert!(!vorher.quellen.iter().any(|q| q.contains("nicht bestätigt")));
        stand.holzbau.get_mut("H1").unwrap().bestaetigt.clear();
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!((&v.angaben, &v.eingabe), (&vorher.angaben, &vorher.eingabe));
        assert!(v.quellen.iter().any(|q| q.contains("nicht bestätigt")));
        assert!(stand.holzbau["H1"].bestaetigt.is_empty());
    }

    #[test]
    fn stuetze_kleinster_ausreichender_querschnitt() {
        let (p, mut stand) = traeger(1., 1.);
        let s = &mut stand.system;
        s.teile[0].punkte = Some([[0.; 3], [0., 0., 3.]]);
        s.lager[0].fix = [true, true, true, false, false, true];
        s.lager[1].ort = [0., 0., 3.];
        s.lager[1].fix = [true, true, false, false, false, false];
        for l in &mut s.lasten {
            l.punkt = Some([0., 0., 3.]);
            l.v = [0., 0., if l.fall == "G" { -15. } else { -20. }];
        }
        s.bestaetigt = s.stand(&p);
        let e = probe(s, &s.teile[0], 0.);
        stand.holzbau.insert("H1".into(), e);
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.angaben[0].nachher, "120");
        assert_eq!(v.angaben[1].nachher, "120");
        // Knicken nach 6.23, βc = 0,2, l = 3 m, N = 1,35·15 + 1,5·20 = 50,25 kN.
        let eta = |b: f64| {
            let lr = 3000. / (b / 12_f64.sqrt()) / PI * (21_f64 / 7400.).sqrt();
            let k = 0.5 * (1. + 0.2 * (lr - 0.3) + lr * lr);
            let kc = 1. / (k + (k * k - lr * lr).sqrt());
            50250. / (b * b) / (kc * 21. * 0.8 / 1.3)
        };
        assert!((v.ausnutzung.unwrap() - eta(120.)).abs() < 1e-6);
        // 100/100 fällt durch, die schmaleren Querschnitte knicken früher aus.
        assert!(eta(100.) > 1.);
        assert!(v.massgebend.unwrap().1.contains("Knicken"));
    }

    #[test]
    fn fehlende_angaben_sperren() {
        let (p, stand) = traeger(0.4, 0.6);
        let sperrt = |aendern: &dyn Fn(&mut Eingabe)| {
            let mut neu = stand.clone();
            let run = neu.system.bestaetigt.clone();
            let e = neu.holzbau.get_mut("H1").unwrap();
            aendern(e);
            e.bestaetigt = e.schluessel(&run, "H1");
            let v = vorschlag(&neu, &p, "H1");
            assert!(!v.annehmbar() && v.angaben.is_empty(), "{v:?}");
            v.offen.join(" ")
        };
        assert!(sperrt(&|e| e.nk = 0).contains("Nutzungsklasse"));
        assert!(sperrt(&|e| e.holz.klasse.clear()).contains("Festigkeitsklasse"));
        assert!(sperrt(&|e| e.holz.beleg.clear()).contains("Quelle"));
        assert!(sperrt(&|e| e.holz.klasse = "C30".into()).contains("Querschnittsreihe"));
        // Ohne Eintrag im Fachstand entsteht aus dem Material allein kein Maß.
        let mut leer = stand.clone();
        leer.holzbau.clear();
        let v = vorschlag(&leer, &p, "H1");
        assert!(!v.annehmbar() && v.offen[0].contains("Holzbau"));
        // Verlangter Brandschutznachweis ohne Eintrag.
        let mut brand = stand.clone();
        brand.pruefplan = serde_json::from_value(json!({"H1": {"pflicht": [15]}})).unwrap();
        let v = vorschlag(&brand, &p, "H1");
        assert!(!v.annehmbar() && v.offen.iter().any(|x| x.contains("Brandschutz")));
        // Zu hohe Last: Die Reihe endet, es wird kein Maß ergänzt.
        let (p, schwer) = traeger(4., 6.);
        let v = vorschlag(&schwer, &p, "H1");
        assert!(!v.annehmbar() && v.angaben.is_empty() && v.geprueft == 23);
    }
}
