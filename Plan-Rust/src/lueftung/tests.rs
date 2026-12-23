//! LUE-03 · Prüffälle. Alle Luftmengen sind frei gewählte Beispielzahlen ohne
//! Bezug zu einer Norm. Die Referenzwerte sind von Hand gerechnet, die
//! Gegenrechnung löst das Gleichungssystem unabhängig vom Rechenkern.
use super::aufbau::{aufbau, raumschritt};
use super::auftrag::{anwenden, Auftrag};
use super::bilanz::{klartext, Befundart, Bilanz, Ort};
use super::eingabe::{menge_lesen, Felder};
use super::grundlage::{kurz, Geschossort, Modell, Raumort, Tuerort};
use super::rechnen::VERFAHREN;
use super::*;
use crate::app::Plan;
use crate::detail::{decode, encode, Book};
use crate::kern::{Op, Pt};
use crate::rechnung::{reproduziere, Rechenstand};
use eframe::egui::Context;

fn quelle() -> Quelle {
    Quelle {
        titel: "Beispielkonzept".into(),
        stand: "Index A".into(),
    }
}
fn raum(key: &str, zu: f64, ab: f64) -> Auftrag {
    Auftrag::Raum {
        raum: key.into(),
        zuluft: Some(zu),
        abluft: Some(ab),
        quelle: quelle(),
    }
}
fn tuer(tuer: u32, von: &str) -> Auftrag {
    Auftrag::WegUeberTuer {
        tuer,
        von: von.into(),
        menge: None,
        quelle: None,
    }
}
fn tuer_belegt(tuer: u32, von: &str, menge: f64) -> Auftrag {
    Auftrag::WegUeberTuer {
        tuer,
        von: von.into(),
        menge: Some(menge),
        quelle: Some(quelle()),
    }
}
fn nah(ist: Option<f64>, soll: f64) {
    let ist = ist.unwrap_or_else(|| panic!("offen statt {soll}"));
    assert!((ist - soll).abs() < 1e-9, "{ist} statt {soll}");
}

/// Räume mit Geschoss und Türen zwischen je zwei Räumen. Schlüssel und Name
/// sind gleich. Nur die Verbindungen zählen, nicht die Lage.
fn modell(raeume: &[(&str, usize)], tueren: &[(u32, &str, &str)]) -> Modell {
    let ort = |n: &str| raeume.iter().position(|r| r.0 == n);
    Modell {
        kennung: "PRUEFMODELL".into(),
        index: "A".into(),
        geschosse: ["EG", "OG"]
            .iter()
            .enumerate()
            .map(|(i, n)| Geschossort {
                name: n.to_string(),
                teil: format!("teil-{i}"),
            })
            .collect(),
        raeume: raeume
            .iter()
            .enumerate()
            .map(|(i, (n, ix))| {
                let x = i as f64 * 5.;
                Raumort {
                    ix: *ix,
                    key: n.to_string(),
                    kurz: kurz(n),
                    name: n.to_string(),
                    flaeche: 16.,
                    mitte: Pt::new(x + 2., 2.),
                    kontur: vec![
                        Pt::new(x, 0.),
                        Pt::new(x + 4., 0.),
                        Pt::new(x + 4., 4.),
                        Pt::new(x, 4.),
                    ],
                }
            })
            .collect(),
        tueren: tueren
            .iter()
            .map(|(id, a, b)| Tuerort {
                id: *id,
                kennung: format!("item/{id}"),
                mitte: Pt::new(0., 0.),
                quer: Pt::new(0., 1.),
                seiten: [ort(a), ort(b)],
            })
            .collect(),
    }
}
struct Fall {
    m: Modell,
    l: Lueftung,
    stand: Rechenstand,
    b: Bilanz,
}
impl Fall {
    fn neu(m: Modell, liste: &[Auftrag]) -> Self {
        let mut f = Self {
            m,
            l: Lueftung::default(),
            stand: Rechenstand::default(),
            b: Bilanz::default(),
        };
        f.weiter(liste);
        f
    }
    fn weiter(&mut self, liste: &[Auftrag]) {
        self.l = anwenden(liste, &self.m, &self.l).unwrap().0;
        self.rechne();
    }
    fn rechne(&mut self) {
        self.b = Bilanz::neu(&self.m, &self.l, &mut self.stand).unwrap();
        self.stand.pruefe().unwrap();
    }
    fn weg(&self, id: u32) -> Option<f64> {
        self.b.wege.iter().find(|w| w.id == id).unwrap().menge
    }
    fn saldo(&self, key: &str) -> Option<f64> {
        self.b.raum(key).unwrap().mengen.saldo
    }
    fn befund(&self, art: Befundart, text: &str) -> bool {
        self.b
            .befunde
            .iter()
            .any(|b| b.art == art && b.text.contains(text))
    }
}

fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(crate::beispiel::haus(), Book::default(), "Haus am Hof");
    p.sample_rooms();
    p
}
fn key(m: &Modell, name: &str) -> String {
    m.raeume
        .iter()
        .find(|r| r.name.contains(name))
        .unwrap_or_else(|| panic!("{name} fehlt"))
        .key
        .clone()
}
/// Referenzfall am Haus am Hof. Zuluft in Arbeit, Gäste, Kinder und Wohnen,
/// Abluft im Bad, vier Türen als Überströmwege.
fn referenz(m: &Modell) -> Vec<Auftrag> {
    let k = |n: &str| key(m, n);
    vec![
        raum(&k("Arbeitszimmer"), 30., 0.),
        raum(&k("Gästezimmer"), 40., 0.),
        raum(&k("Kinderzimmer"), 40., 0.),
        raum(&k("Wohnen"), 20., 0.),
        raum(&k("Bad"), 0., 130.),
        tuer(14, &k("Arbeitszimmer")),
        tuer(16, &k("Gästezimmer")),
        tuer(17, &k("Kinderzimmer")),
        tuer(15, &k("Wohnen")),
    ]
}

/// Handrechnung: 30, 40 und 40 strömen aus den Zimmern in den Wohnraum mit
/// Flur. Mit dessen 20 sind es 130 ins Bad. Geschoss: 130 zu, 130 ab.
#[test]
fn referenzgeschoss_mit_vorschau_uebernahme_und_ruecknahme() {
    let mut p = plan();
    let m = Modell::lesen(&p.doc, &p.book);
    assert_eq!(m.raeume.len(), 5);
    let auftraege = referenz(&m);

    // Die Vorschau lässt den Plan unverändert.
    p.luft_vormerken(auftraege).unwrap();
    assert!(p.book.lueftung.is_empty() && p.luft.pending());
    p.luft.aktualisiere(&p.doc, &p.book, [0, 0]);
    let bild = p.luft.bild.clone().unwrap();
    assert_eq!(bild.texte.len(), 9);
    assert!(bild.bisher.as_ref().unwrap().geschosse.is_empty());

    p.luft_uebernehmen().unwrap();
    assert!(!p.luft.pending());
    assert_eq!(
        p.book.lueftung.eingabe, 1,
        "ein Schritt, eine Eingaberevision"
    );
    let mut stand = Rechenstand::default();
    let b = Bilanz::neu(
        &Modell::lesen(&p.doc, &p.book),
        &p.book.lueftung,
        &mut stand,
    )
    .unwrap();
    assert_eq!(
        b, bild.bilanz,
        "Vorschau und übernommener Stand stimmen überein"
    );

    for (id, soll) in [(1, 30.), (2, 40.), (3, 40.), (4, 130.)] {
        nah(b.wege.iter().find(|w| w.id == id).unwrap().menge, soll);
    }
    let wohnen = b.raum(&key(&m, "Wohnen")).unwrap().mengen;
    nah(wohnen.zu, 20.);
    nah(wohnen.ab, 0.);
    nah(wohnen.ein, 110.);
    nah(wohnen.aus, 130.);
    nah(wohnen.saldo, 0.);
    nah(b.raum(&key(&m, "Bad")).unwrap().mengen.ein, 130.);
    let eg = b.geschoss(0).unwrap();
    nah(eg.mengen.zu, 130.);
    nah(eg.mengen.ab, 130.);
    nah(eg.mengen.ein, 0.);
    nah(eg.mengen.aus, 0.);
    nah(eg.mengen.saldo, 0.);
    assert_eq!(eg.status(), "ausgeglichen");
    assert!(b.befunde.is_empty(), "{:?}", b.befunde);
    let text = b.text();
    assert!(text.contains("Beispielkonzept · Index A · Eingabe 1") && text.contains(HINWEIS));

    // Eingaben, Zwischenwerte und Quellen stehen im Lauf der Raumbilanz.
    let lauf = stand.ergebnisse[&raumschritt(&kurz(&key(&m, "Wohnen")))]
        .gueltig()
        .unwrap();
    assert_eq!(lauf.zwischenwerte["hinaus_w00001"].0, -30.);
    assert_eq!(lauf.zwischenwerte["hinaus_w00004"].0, 130.);
    assert_eq!(lauf.werte["aus"], (130., "m³/h".to_string()));
    let zu = format!("raum/{}/zu", kurz(&key(&m, "Wohnen")));
    assert_eq!(lauf.eingaben[&zu].einheit, "m³/h");
    assert_eq!(
        lauf.eingaben[&zu].herkunft.stand,
        "Beispielkonzept · Index A · Eingabe 1"
    );

    // Rücknahme, Wiederholung, Speichern und Laden.
    let gesetzt = p.book.lueftung.clone();
    p.history(false);
    assert!(p.book.lueftung.is_empty());
    p.history(true);
    assert_eq!(p.book.lueftung, gesetzt);
    let (_, geladen) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(geladen.lueftung, gesetzt);
}

#[test]
fn alte_dateien_ohne_luftmengen_bleiben_lesbar() {
    let p = plan();
    let text = encode(&p.doc, &p.book);
    assert!(
        !text.contains("\"lueftung\""),
        "leeres Feld wird nicht geschrieben"
    );
    assert!(decode(text.as_bytes()).unwrap().1.lueftung.is_empty());
}

/// Grenzfall: Zuluft in einem Raum ohne Überströmweg.
#[test]
fn raum_ohne_ueberstroemweg_traegt_die_unwucht() {
    let m = modell(&[("A", 0), ("B", 0), ("C", 0)], &[(1, "A", "B")]);
    let f = Fall::neu(
        m,
        &[
            raum("A", 30., 0.),
            raum("B", 0., 30.),
            raum("C", 25., 0.),
            tuer(1, "A"),
        ],
    );
    nah(f.weg(1), 30.);
    nah(f.saldo("A"), 0.);
    nah(f.saldo("B"), 0.);
    nah(f.saldo("C"), 25.);
    nah(f.b.geschoss(0).unwrap().mengen.saldo, 25.);
    assert!(f.befund(
        Befundart::Unwucht,
        "C · Unwucht +25,0 m³/h. Der Raum hat keinen Überströmweg."
    ));
    assert!(f.befund(
        Befundart::Unwucht,
        "EG · Unwucht +25,0 m³/h. Zuluft überwiegt."
    ));
    assert_eq!(f.b.unwuchtraeume().into_iter().collect::<Vec<_>>(), ["C"]);
}

/// Grenzfall: vier Räume im Kreis. Ohne belegte Menge gibt es unendlich viele
/// Lösungen, der Rechenkern darf keine davon wählen.
#[test]
fn ringstroemung_bleibt_ohne_belegte_menge_offen() {
    let m = modell(
        &[("A", 0), ("B", 0), ("C", 0), ("D", 0)],
        &[(1, "A", "B"), (2, "B", "C"), (3, "C", "D"), (4, "D", "A")],
    );
    let mut f = Fall::neu(
        m,
        &[
            raum("A", 50., 0.),
            raum("B", 0., 0.),
            raum("C", 0., 50.),
            raum("D", 0., 0.),
            tuer(1, "A"),
            tuer(2, "B"),
            tuer(3, "C"),
            tuer(4, "D"),
        ],
    );
    for id in 1..=4 {
        assert_eq!(f.weg(id), None);
    }
    assert_eq!(f.saldo("A"), None);
    assert!(f.befund(Befundart::Offen, "Ringströmung. Ü1, Ü2, Ü3, Ü4 bilden"));
    // Zu- und Abluft des Geschosses stehen trotzdem fest.
    nah(f.b.geschoss(0).unwrap().mengen.saldo, 0.);

    // 20 über Ü1: 20 nach B und C, die übrigen 30 über D und damit gegen die
    // eingetragene Richtung von Ü3 und Ü4. Es gibt keinen Umlauf.
    let setzen = |menge| Auftrag::WegMenge {
        weg: 1,
        menge: Some(menge),
        quelle: Some(quelle()),
    };
    f.weiter(&[setzen(20.)]);
    nah(f.weg(2), 20.);
    nah(f.weg(3), -30.);
    nah(f.weg(4), -30.);
    for k in ["A", "B", "C", "D"] {
        nah(f.saldo(k), 0.);
    }
    assert!(f.befund(Befundart::Hinweis, "Ü3 strömt mit 30,0 m³/h entgegen"));
    assert!(!f.befund(Befundart::Hinweis, "Umlauf"));

    // 70 über Ü1 sind 20 mehr als die Zuluft von A. Genau diese 20 laufen um.
    f.weiter(&[setzen(70.)]);
    nah(f.weg(2), 70.);
    nah(f.weg(3), 20.);
    nah(f.weg(4), 20.);
    let ring = f.stand.ergebnisse.keys().find(|k| k.starts_with("ring_"));
    nah(f.stand.wert(&format!("{}.umlauf", ring.unwrap())), 20.);
    assert!(f.befund(Befundart::Hinweis, "Ringströmung 20,0 m³/h über"));
}

#[test]
fn unwucht_im_verbund_wird_verortet() {
    let m = modell(
        &[("A", 0), ("B", 0), ("C", 0), ("D", 0)],
        &[(1, "A", "B"), (2, "C", "D")],
    );
    let f = Fall::neu(
        m,
        &[
            raum("A", 30., 0.),
            raum("B", 0., 20.),
            raum("C", 15., 0.),
            raum("D", 0., 15.),
            tuer(1, "A"),
            tuer(2, "C"),
        ],
    );
    assert_eq!(f.weg(1), None, "keine Menge, die die Unwucht versteckt");
    nah(f.weg(2), 15.);
    assert!(f.befund(
        Befundart::Unwucht,
        "Verbund aus A, B · Zuluft überwiegt um 10,0 m³/h"
    ));
    assert_eq!(
        f.b.unwuchtraeume().into_iter().collect::<Vec<_>>(),
        ["A", "B"]
    );
    nah(f.b.geschoss(0).unwrap().mengen.saldo, 10.);
}

#[test]
fn belegte_menge_die_nicht_passt_zeigt_beide_raeume() {
    let m = modell(&[("A", 0), ("B", 0)], &[(1, "A", "B")]);
    let f = Fall::neu(
        m,
        &[
            raum("A", 30., 0.),
            raum("B", 0., 30.),
            tuer_belegt(1, "A", 22.5),
        ],
    );
    nah(f.saldo("A"), 7.5);
    nah(f.saldo("B"), -7.5);
    // Am Geschoss hebt sich der Fehler auf. Am Raum bleibt er sichtbar.
    nah(f.b.geschoss(0).unwrap().mengen.saldo, 0.);
    assert!(f.befund(Befundart::Unwucht, "A · Unwucht +7,5 m³/h. Belegte"));
    assert!(f.befund(Befundart::Unwucht, "B · Unwucht −7,5 m³/h. Belegte"));
}

#[test]
fn fehlende_werte_bleiben_offen() {
    let m = modell(&[("A", 0), ("B", 0), ("C", 0)], &[(1, "A", "B")]);
    let nur_zuluft = Auftrag::Raum {
        raum: "A".into(),
        zuluft: Some(30.),
        abluft: None,
        quelle: quelle(),
    };
    let mut f = Fall::neu(m, &[nur_zuluft, raum("B", 0., 30.), tuer(1, "A")]);
    let a = f.b.raum("A").unwrap();
    nah(a.mengen.zu, 30.);
    assert_eq!((a.mengen.ab, a.mengen.saldo), (None, None));
    assert_eq!(f.weg(1), None);
    let eg = f.b.geschoss(0).unwrap();
    assert_eq!(eg.mengen.saldo, None);
    let offen = eg.offen.clone().unwrap();
    assert!(offen.contains("A ohne Abluft") && offen.contains("C ohne Zu- und Abluft"));
    assert!(f.b.geschoss(1).is_none(), "Geschoss ohne Eingaben");

    let null = Auftrag::Raum {
        raum: "A".into(),
        zuluft: None,
        abluft: Some(0.),
        quelle: quelle(),
    };
    f.weiter(&[null, raum("C", 0., 0.)]);
    nah(f.weg(1), 30.);
    nah(f.b.geschoss(0).unwrap().mengen.saldo, 0.);
    assert_eq!(f.l.raeume["A"].zuluft.as_ref().unwrap().eingabe, 1);
    assert_eq!(f.l.raeume["A"].abluft.as_ref().unwrap().eingabe, 2);
}

#[test]
fn geschosswechsel_zaehlt_an_beiden_geschossen() {
    let m = modell(&[("Diele", 0), ("Galerie", 1)], &[]);
    let f = Fall::neu(
        m,
        &[
            raum("Diele", 60., 0.),
            raum("Galerie", 0., 60.),
            Auftrag::WegOffen {
                name: "Treppenauge".into(),
                von: "Diele".into(),
                nach: "Galerie".into(),
                menge: None,
                quelle: None,
            },
        ],
    );
    nah(f.weg(1), 60.);
    let (eg, og) = (f.b.geschoss(0).unwrap(), f.b.geschoss(1).unwrap());
    nah(eg.mengen.aus, 60.);
    nah(eg.mengen.ein, 0.);
    nah(og.mengen.ein, 60.);
    nah(eg.mengen.saldo, 0.);
    nah(og.mengen.saldo, 0.);
}

/// Einfacher Zufall mit festem Startwert, damit Fehler wiederholbar sind.
struct Folge(u64);
impl Folge {
    fn bis(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}
/// Gaußverfahren mit Spaltentausch. Nutzt nichts aus dem Rechenkern.
fn gauss(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for s in 0..n {
        let z = (s..n)
            .max_by(|x, y| a[*x][s].abs().total_cmp(&a[*y][s].abs()))
            .unwrap();
        a.swap(s, z);
        b.swap(s, z);
        assert!(a[s][s].abs() > 1e-12, "Gleichungssystem ist eindeutig");
        for z in s + 1..n {
            let q = a[z][s] / a[s][s];
            for t in s..n {
                let v = a[s][t];
                a[z][t] -= q * v;
            }
            let v = b[s];
            b[z] -= q * v;
        }
    }
    let mut x = vec![0.; n];
    for s in (0..n).rev() {
        let rest: f64 = (s + 1..n).map(|t| a[s][t] * x[t]).sum();
        x[s] = (b[s] - rest) / a[s][s];
    }
    x
}

/// Unabhängige Gegenrechnung: Knotenbilanz je Raum als Gleichungssystem über
/// alle offenen Wege, dazu Raum- und Geschosssummen direkt aus den Eingaben.
#[test]
fn gegenrechnung_mit_gleichungssystem() {
    let mut z = Folge(20_261_222);
    for runde in 0..20 {
        let n = 4 + z.bis(16);
        let namen: Vec<String> = (0..n).map(|i| format!("Raum {i:02}")).collect();
        let raeume: Vec<(&str, usize)> = namen
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), i % 2))
            .collect();
        // Ein Baum aus offenen Wegen und ein zusätzlicher belegter Weg.
        let mut wege: Vec<(usize, usize, Option<f64>)> = (1..n)
            .map(|i| {
                let j = z.bis(i);
                if z.bis(2) == 0 {
                    (i, j, None)
                } else {
                    (j, i, None)
                }
            })
            .collect();
        wege.push((0, n - 1, Some(z.bis(80) as f64 * 0.5)));
        let mut werte: Vec<(f64, f64)> = (0..n - 1)
            .map(|_| (z.bis(120) as f64 * 0.5, z.bis(120) as f64 * 0.5))
            .collect();
        let rest: f64 = werte.iter().map(|w| w.0 - w.1).sum();
        werte.push(if rest > 0. { (0., rest) } else { (-rest, 0.) });

        let tueren: Vec<(u32, &str, &str)> = wege
            .iter()
            .enumerate()
            .map(|(i, w)| (i as u32 + 1, raeume[w.0].0, raeume[w.1].0))
            .collect();
        let mut liste: Vec<Auftrag> = werte
            .iter()
            .zip(&raeume)
            .map(|(w, r)| raum(r.0, w.0, w.1))
            .collect();
        for (t, w) in tueren.iter().zip(&wege) {
            liste.push(match w.2 {
                Some(v) => tuer_belegt(t.0, t.1, v),
                None => tuer(t.0, t.1),
            });
        }
        let f = Fall::neu(modell(&raeume, &tueren), &liste);

        // Je Raum: Summe der abfließenden offenen Wege = Zu − Ab ± belegt.
        // Eine Gleichung ist überzählig, die letzte entfällt.
        let k = n - 1;
        let mut a = vec![vec![0.; k]; k];
        let mut b: Vec<f64> = werte[..k].iter().map(|w| w.0 - w.1).collect();
        for (i, (von, nach, menge)) in wege.iter().enumerate() {
            for (ort, vorzeichen) in [(*von, 1.), (*nach, -1.)] {
                if ort < k {
                    match menge {
                        Some(v) => b[ort] -= vorzeichen * v,
                        None => a[ort][i] = vorzeichen,
                    }
                }
            }
        }
        let mut fluss = gauss(a, b);
        fluss.push(wege[k].2.unwrap());
        for (i, soll) in fluss.iter().enumerate() {
            let ist = f.weg(i as u32 + 1).unwrap();
            assert!(
                (ist - soll).abs() < 1e-6,
                "Runde {runde}, Ü{}: {ist} statt {soll}",
                i + 1
            );
        }
        for (i, r) in raeume.iter().enumerate() {
            let hinaus: f64 = wege
                .iter()
                .zip(&fluss)
                .map(|(w, v)| {
                    if w.0 == i {
                        *v
                    } else if w.1 == i {
                        -*v
                    } else {
                        0.
                    }
                })
                .sum();
            let m = f.b.raum(r.0).unwrap().mengen;
            assert!((m.aus.unwrap() - m.ein.unwrap() - hinaus).abs() < 1e-6);
            assert!(m.saldo.unwrap().abs() < 1e-6, "Runde {runde}, {}", r.0);
        }
        for ix in 0..2 {
            let zu: f64 = (0..n).filter(|i| i % 2 == ix).map(|i| werte[i].0).sum();
            let ab: f64 = (0..n).filter(|i| i % 2 == ix).map(|i| werte[i].1).sum();
            let m = f.b.geschoss(ix).unwrap().mengen;
            assert!((m.zu.unwrap() - zu).abs() < 1e-6 && (m.ab.unwrap() - ab).abs() < 1e-6);
            // Der Überschuss des Geschosses muss in das andere strömen.
            assert!((m.aus.unwrap() - m.ein.unwrap() - (zu - ab)).abs() < 1e-6);
        }
    }
}

#[test]
fn aenderung_rechnet_nur_betroffene_schritte_neu() {
    let m = modell(
        &[("A", 0), ("B", 0), ("C", 1), ("D", 1)],
        &[(1, "A", "B"), (2, "C", "D")],
    );
    let mut f = Fall::neu(
        m,
        &[
            raum("A", 30., 0.),
            raum("B", 0., 30.),
            raum("C", 10., 0.),
            raum("D", 0., 10.),
            tuer(1, "A"),
            tuer(2, "C"),
        ],
    );
    let (neu, _) = anwenden(&[raum("A", 35., 0.), raum("B", 0., 35.)], &f.m, &f.l).unwrap();
    let betroffen = f
        .stand
        .clone()
        .uebernehme(aufbau(&f.m, &neu).modell)
        .unwrap();
    for k in ["C", "D"] {
        assert!(!betroffen.contains(&raumschritt(&kurz(k))));
    }
    assert!(betroffen.contains(&raumschritt(&kurz("A"))) && betroffen.contains("geschoss_0"));
    assert!(!betroffen.contains("geschoss_1"));

    f.l = neu;
    f.rechne();
    nah(f.weg(1), 35.);
    // Jeder archivierte Lauf lässt sich bitgleich wiederholen.
    assert!(f.stand.archiv.len() > 8);
    for l in &f.stand.archiv {
        assert!(
            reproduziere(l, VERFAHREN).unwrap().is_empty(),
            "{}",
            l.schritt
        );
    }
}

#[test]
fn geaendertes_modell_loescht_keine_eingaben() {
    let mut f = Fall::neu(
        modell(&[("A", 0), ("B", 0)], &[(1, "A", "B")]),
        &[raum("A", 30., 0.), raum("B", 0., 30.), tuer(1, "A")],
    );
    // Raum A wird größer: Ergebnis bleibt, der Sollwert ist zu prüfen.
    f.m.raeume[0].flaeche = 18.5;
    f.rechne();
    nah(f.saldo("A"), 0.);
    assert!(f.befund(
        Befundart::Hinweis,
        "A · Raumfläche seit Eingabe der Zuluft von 16,0 auf 18,5 m² geändert"
    ));

    // Aus A wird N. Die Eingaben bleiben offen stehen, bis sie zugeordnet sind.
    f.m = modell(&[("N", 0), ("B", 0)], &[(1, "N", "B")]);
    f.rechne();
    assert!(f.befund(Befundart::Offen, "A · Raum fehlt im Modell"));
    assert_eq!(f.weg(1), None);
    let zuordnen = Auftrag::RaumZuordnen {
        alt: "A".into(),
        neu: "N".into(),
    };
    f.weiter(&[zuordnen]);
    nah(f.weg(1), 30.);
    nah(f.saldo("N"), 0.);
    assert!(f.l.raeume.contains_key("N") && !f.l.raeume.contains_key("A"));
}

#[test]
fn geloeschte_tuer_wird_am_weg_gemeldet() {
    let mut p = plan();
    let m = Modell::lesen(&p.doc, &p.book);
    p.luft_ausfuehren(&referenz(&m)).unwrap();
    let vorher = p.book.lueftung.clone();
    assert!(p.execute(&[Op::Delete { id: 14 }]));
    assert_eq!(p.book.lueftung, vorher);
    let m = Modell::lesen(&p.doc, &p.book);
    let b = Bilanz::neu(&m, &p.book.lueftung, &mut Rechenstand::default()).unwrap();
    let ort = |b: &Bilanz| {
        b.befunde
            .iter()
            .any(|x| x.ort == Ort::Weg(1) && x.art == Befundart::Offen)
    };
    assert!(ort(&b), "{:?}", b.befunde);
    p.history(false);
    let m = Modell::lesen(&p.doc, &p.book);
    let b = Bilanz::neu(&m, &p.book.lueftung, &mut Rechenstand::default()).unwrap();
    assert!(!ort(&b));
}

#[test]
fn eingaben_werden_geprueft() {
    let m = modell(&[("A", 0), ("B", 0)], &[(1, "A", "B")]);
    let fehler = |a: Auftrag| anwenden(&[a], &m, &Lueftung::default()).unwrap_err();
    assert!(fehler(raum("A", -1., 0.)).contains("ab 0"));
    assert!(fehler(raum("A", f64::NAN, 0.)).contains("ab 0"));
    assert!(fehler(raum("X", 1., 0.)).contains("fehlt im Modell"));
    assert!(fehler(Auftrag::Raum {
        raum: "A".into(),
        zuluft: Some(10.),
        abluft: None,
        quelle: Quelle::default(),
    })
    .contains("Quelle fehlt"));
    assert!(fehler(Auftrag::WegUeberTuer {
        tuer: 1,
        von: "A".into(),
        menge: Some(10.),
        quelle: None,
    })
    .contains("fehlt die Quelle"));
    // Dieselbe Tür trägt nur einen Weg. Der Entwurf bleibt dabei unberührt.
    let e = anwenden(&[tuer(1, "A"), tuer(1, "B")], &m, &Lueftung::default()).unwrap_err();
    assert!(e.contains("bereits belegt"));

    // Die Haustür führt ins Freie.
    let mut p = plan();
    let k = key(&Modell::lesen(&p.doc, &p.book), "Wohnen");
    assert!(p
        .luft_vormerken(vec![tuer(13, &k)])
        .unwrap_err()
        .contains("ins Freie"));
    assert!(!p.luft.pending());
}

#[test]
fn agent_und_fenster_nutzen_denselben_entwurf() {
    let mut p = plan();
    let k = key(&Modell::lesen(&p.doc, &p.book), "Bad");
    let json = serde_json::json!({
        "auftrag": "raum",
        "raum": k,
        "zuluft": 0.0,
        "abluft": 45.5,
        "quelle": { "titel": "Beispielkonzept", "stand": "Index A" },
    });
    p.luft_json(&json.to_string()).unwrap();
    assert!(p.luft.offen && p.luft.pending());
    assert!(
        p.book.lueftung.is_empty(),
        "der Agent übernimmt nichts selbst"
    );
    p.luft_uebernehmen().unwrap();
    assert_eq!(
        p.book.lueftung.raeume[&k].abluft.as_ref().unwrap().wert,
        45.5
    );
    assert!(p.luft_json(r#"{"auftrag":"freigeben"}"#).is_err());
}

#[test]
fn felder_uebernehmen_nur_geaenderte_mengen() {
    assert_eq!(menge_lesen("42,5").unwrap(), Some(42.5));
    assert_eq!(menge_lesen("  ").unwrap(), None);
    assert_eq!(menge_lesen("0").unwrap(), Some(0.));
    for t in ["1.200", "-5", "viel", "inf"] {
        assert!(menge_lesen(t).is_err(), "{t}");
    }
    let m = modell(&[("A", 0)], &[]);
    let (l, _) = anwenden(&[raum("A", 30., 10.)], &m, &Lueftung::default()).unwrap();
    let mut f = Felder::default();
    f.laden("A", &l);
    assert_eq!((f.zu.as_str(), f.ab.as_str()), ("30", "10"));
    assert!(f.raum_auftrag("A").is_err(), "nichts geändert");
    f.zu = "32,5".into();
    f.stand = "Index B".into();
    let Auftrag::Raum {
        zuluft,
        abluft,
        quelle,
        ..
    } = f.raum_auftrag("A").unwrap()
    else {
        panic!("Raumauftrag erwartet");
    };
    // Die Abluft behält ihre bisherige Quelle.
    assert_eq!((zuluft, abluft), (Some(32.5), None));
    assert_eq!(quelle.stand, "Index B");
    f.zu = "30".into();
    let Auftrag::Raum { zuluft, abluft, .. } = f.raum_auftrag("A").unwrap() else {
        panic!("Raumauftrag erwartet");
    };
    assert_eq!(
        (zuluft, abluft),
        (Some(30.), Some(10.)),
        "nur die Quelle ist neu"
    );
    f.ab.clear();
    assert!(f.raum_auftrag("A").unwrap_err().contains("Raum leeren"));
}

#[test]
fn zahlen_und_namen_sind_lesbar() {
    assert_eq!(zahl(30.), "30,0");
    assert_eq!(zahl(12.25), "12,25");
    assert_eq!(zahl(-0.), "0,0");
    assert_eq!(saldo(7.5), "+7,5");
    assert_eq!(saldo(-7.5), "−7,5");
    let namen = BTreeMap::from([("w00001".to_string(), "Ü1".to_string())]);
    assert_eq!(klartext("w00001, w00002.", &namen), "Ü1, w00002.");
}
