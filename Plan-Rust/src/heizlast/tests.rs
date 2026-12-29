//! HEI-01 · Prüffälle. Alle Temperaturen, Luftwechsel, U-Werte und Stoffwerte
//! sind frei gewählte Beispielzahlen ohne Bezug zu einer Norm. Die
//! Referenzwerte sind von Hand gerechnet. Die Gegenrechnung arbeitet mit
//! eigener Geometrie und Leitwertmatrix, unabhängig von Analyse und Rechenkern.
use super::aufbau::aufbau;
use super::auftrag::{anwenden, Auftrag};
use super::bilanz::{Bilanz, Raumzeile};
use super::rechnen::VERFAHREN;
use super::*;
use crate::analyse::raumhuelle::{Art, Aufbau as Waermeschutz, Nach, Raumhuelle};
use crate::detail::{Book, Spec};
use crate::kern::{Doc, Item, Kind, Pt};
use crate::lueftung::{Lueftung, Raumluft, Sollwert, Weg};
use crate::rechnung::{reproduziere, Rechenstand};
use std::collections::BTreeSet;

mod app;
mod bedienung;
mod durchsicht;
mod heizflaeche; // HEI-02
mod shedglas; // BIM-36

fn quelle() -> Quelle {
    Quelle {
        titel: "Beispielvorgabe".into(),
        stand: "Index A".into(),
    }
}
fn nah(ist: Option<f64>, soll: f64) {
    let ist = ist.unwrap_or_else(|| panic!("offen statt {soll}"));
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}

/// Zwei Räume in 6 × 4 m Achsmaß, 3 m hoch, Wände 0,2 m. Die Innenwand steht
/// bei `x`. Im linken Raum sitzt ein Fenster von 1 × 1 m.
fn zeichnung(x: f64) -> Doc {
    let mut d = Doc::default();
    for (a, b, u, v) in [
        (0., 0., 6., 0.),
        (6., 0., 6., 4.),
        (6., 4., 0., 4.),
        (0., 4., 0., 0.),
        (x, 4., x, 0.),
    ] {
        d.items.push(Item {
            id: d.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(a, b),
            b: Pt::new(u, v),
            height: 3.,
            thick: 0.2,
            ..Default::default()
        });
    }
    d.items.push(Item {
        id: 6,
        kind: Kind::Window,
        a: Pt::new(2., 4.),
        b: Pt::new(1., 4.),
        host: 3,
        sill: 1.,
        height: 1.,
        thick: 0.2,
        ..Default::default()
    });
    d
}

fn projekt(groesse: Groesse, wert: f64) -> Auftrag {
    Auftrag::Projektwert {
        groesse,
        wert,
        quelle: quelle(),
    }
}
fn temperatur(raum: &str, wert: f64) -> Auftrag {
    Auftrag::Raumtemperatur {
        raeume: vec![raum.into()],
        wert,
        quelle: quelle(),
    }
}
fn wechsel(raum: &str, wert: f64) -> Auftrag {
    Auftrag::Luftwechsel {
        raeume: vec![raum.into()],
        wert,
        quelle: quelle(),
    }
}
fn mengen(raum: &str, zuluft: Option<f64>, aussenluft: Option<f64>) -> Auftrag {
    Auftrag::Luftmengen {
        raum: raum.into(),
        zulufttemperatur: zuluft,
        aussenluft,
        quelle: Some(quelle()),
    }
}
fn bauteile(m: &Raumhuelle, art: Art) -> Vec<String> {
    let alle = m.zonen.iter().flat_map(|z| &z.teile);
    let keys: BTreeSet<_> = alle.filter(|t| t.art == art).map(|t| &t.key).collect();
    assert!(!keys.is_empty(), "{art:?} fehlt");
    keys.into_iter().cloned().collect()
}
fn uwert(m: &Raumhuelle, art: Art, wert: f64) -> Auftrag {
    Auftrag::UWert {
        bauteile: bauteile(m, art),
        wert,
        quelle: quelle(),
    }
}

struct Fall {
    m: Raumhuelle,
    luft: Lueftung,
    h: Heizung,
    stand: Rechenstand,
    b: Bilanz,
    /// Raum mit Fenster und sein Nachbar.
    links: String,
    rechts: String,
}
impl Fall {
    fn neu(doc: &Doc, book: &Book) -> Self {
        let m = Raumhuelle::lesen(doc, book);
        assert_eq!(m.zonen.len(), 2);
        let mit_fenster =
            |z: &&crate::analyse::raumhuelle::Zone| z.teile.iter().any(|t| t.art == Art::Fenster);
        let links = m.zonen.iter().find(mit_fenster).unwrap().key.clone();
        let rechts = m.zonen.iter().find(|z| z.key != links).unwrap().key.clone();
        Self {
            m,
            luft: Lueftung::default(),
            h: Heizung::default(),
            stand: Rechenstand::default(),
            b: Bilanz::default(),
            links,
            rechts,
        }
    }
    /// Handgerechneter Referenzfall, siehe Test/HEI-01/Heizlast.md.
    fn referenz() -> Self {
        let mut f = Self::neu(&zeichnung(3.), &Book::default());
        f.mit(&f.referenzwerte());
        f
    }
    fn referenzwerte(&self) -> Vec<Auftrag> {
        vec![
            projekt(Groesse::Aussentemperatur, -12.),
            projekt(Groesse::Erdreichtemperatur, 8.),
            projekt(Groesse::Luftwaerme, 0.35),
            temperatur(&self.links, 20.),
            temperatur(&self.rechts, 16.),
            wechsel(&self.links, 0.5),
            wechsel(&self.rechts, 0.5),
            uwert(&self.m, Art::Aussenwand, 0.25),
            uwert(&self.m, Art::Fenster, 1.1),
            uwert(&self.m, Art::Innenwand, 1.5),
            uwert(&self.m, Art::Dach, 0.2),
            uwert(&self.m, Art::Boden, 0.3),
        ]
    }
    fn mit(&mut self, liste: &[Auftrag]) {
        self.h = anwenden(liste, &self.m, &self.h).unwrap().0;
        self.rechne();
    }
    fn rechne(&mut self) {
        self.b = Bilanz::neu(&self.m, &self.luft, &self.h, &mut self.stand).unwrap();
        self.stand.pruefe().unwrap();
        // Ein offener Punkt und ein Ergebnis schließen sich aus.
        for z in self.b.raeume.iter().filter(|z| z.da && z.erfasst) {
            if !z.unbeheizt {
                assert_eq!(z.offen.is_empty(), z.summe.is_some(), "{:?}", z.offen);
            }
        }
    }
    fn raum(&self, key: &str) -> &Raumzeile {
        self.b.raum(key).unwrap()
    }
    fn links(&self) -> &Raumzeile {
        self.raum(&self.links)
    }
    fn rechts(&self) -> &Raumzeile {
        self.raum(&self.rechts)
    }
}
/// Wärmestrom durch ein Bauteil.
fn strom(z: &Raumzeile, name: &str) -> Option<f64> {
    let t = z.teile.iter().find(|t| t.angaben.name.starts_with(name));
    t.unwrap_or_else(|| panic!("{name} fehlt")).phi
}
fn offen(z: &Raumzeile, text: &str) -> bool {
    z.offen.iter().any(|o| o.contains(text))
}

/// Abnahme: Handrechnung für den linken Raum bei 20 °C, außen −12 °C, unter
/// dem Boden 8 °C, Nachbar 16 °C.
#[test]
fn referenzraum_trennt_huelle_und_luftwechsel() {
    let f = Fall::referenz();
    let z = f.links();
    assert!(z.offen.is_empty(), "{:?}", z.offen);
    nah(strom(z, "Außenwand 1"), 9. * 0.25 * 32.); // 72
    nah(strom(z, "Außenwand 3"), 8. * 0.25 * 32.); // 64, ohne Fenster
    nah(strom(z, "Außenwand 4"), 12. * 0.25 * 32.); // 96
    nah(strom(z, "Fenster 6"), 35.2);
    nah(strom(z, "Innenwand 5"), 72.);
    nah(strom(z, "Dach"), 68.096);
    nah(strom(z, "Boden"), 38.304);
    nah(z.huelle, 445.6);
    assert_eq!(z.stroeme.len(), 1);
    nah(z.stroeme[0].strom, 15.96);
    nah(z.stroeme[0].dt, 32.);
    nah(z.luft, 178.752);
    nah(z.summe, 624.352);
    nah(z.ohne_gewinne, 624.352);

    // Der kühlere Nachbar erhält genau die 72 W durch die Innenwand.
    let n = f.rechts();
    nah(strom(n, "Innenwand 5"), -72.);
    nah(n.huelle, 223.12);
    nah(n.luft, 156.408);
    nah(n.summe, 379.528);
    nah(n.ohne_gewinne, 451.528);
    assert!(n.hinweise.iter().any(|h| h.contains("liefern 72,0 W")));

    // Eingaben, Einheit, Quelle und Revision stehen im Lauf.
    let l = f.stand.ergebnisse[&format!("huelle_{}", z.kurz)]
        .gueltig()
        .unwrap();
    let t = &l.eingaben[&format!("{}/temperatur", z.kurz)];
    assert_eq!((t.wert, t.einheit.as_str()), (20., "°C"));
    assert_eq!(t.herkunft.stand, "Beispielvorgabe · Index A · Eingabe 1");
    let text = f.b.text();
    assert!(text.contains("445,6") && text.contains("178,8") && text.contains(HINWEIS));
}

/// Grenzfall: Zwischen gleich warmen Räumen fließt nichts. Der U-Wert der
/// Innenwand darf dann fehlen. Schon ein Grad Unterschied macht ihn nötig.
#[test]
fn gleich_warmer_nachbar_braucht_keinen_u_wert() {
    let mut f = Fall::referenz();
    let leeren = Auftrag::BauteilLeeren {
        bauteil: bauteile(&f.m, Art::Innenwand).remove(0),
    };
    f.mit(&[leeren, temperatur(&f.rechts, 20.)]);
    nah(strom(f.links(), "Innenwand 5"), 0.);
    nah(strom(f.rechts(), "Innenwand 5"), 0.);
    nah(f.links().huelle, 373.6);
    nah(f.links().summe, 552.352);

    f.mit(&[temperatur(&f.rechts, 19.)]);
    for z in [f.links(), f.rechts()] {
        assert!(offen(z, "U-Wert von Innenwand 5 fehlt"));
        assert_eq!((z.huelle, z.summe), (None, None));
        assert!(z.luft.is_some(), "die Luft hängt nicht an der Innenwand");
    }
}

/// Unabhängige Gegenrechnung: Flächen aus den Achsmaßen des Tests und Φ = L·θ
/// mit einer Leitwertmatrix über [links, rechts, außen, unter dem Boden].
#[test]
fn gegenrechnung_mit_leitwertmatrix() {
    let mut zufall = 20_261_223_u64;
    let mut bis = |von: f64, bis: f64| {
        zufall = zufall
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        von + (bis - von) * ((zufall >> 33) as f64 / (1_u64 << 31) as f64)
    };
    for _ in 0..20 {
        // 2,5 bis 5,0 m in Schritten von 5 cm.
        let x = 2.5 + bis(0., 50.).floor() * 0.05;
        let mut f = Fall::neu(&zeichnung(x), &Book::default());
        let [wand, glas, innen, dach, boden] = std::array::from_fn(|_| bis(0.1, 3.));
        let [n_links, n_rechts, rc] = [bis(0., 2.), bis(0., 2.), bis(0.2, 0.5)];
        let theta = [bis(15., 24.), bis(5., 24.), bis(-20., 5.), bis(0., 12.)];
        f.mit(&[
            projekt(Groesse::Aussentemperatur, theta[2]),
            projekt(Groesse::Erdreichtemperatur, theta[3]),
            projekt(Groesse::Luftwaerme, rc),
            temperatur(&f.links, theta[0]),
            temperatur(&f.rechts, theta[1]),
            wechsel(&f.links, n_links),
            wechsel(&f.rechts, n_rechts),
            uwert(&f.m, Art::Aussenwand, wand),
            uwert(&f.m, Art::Fenster, glas),
            uwert(&f.m, Art::Innenwand, innen),
            uwert(&f.m, Art::Dach, dach),
            uwert(&f.m, Art::Boden, boden),
        ]);
        let licht = [(x - 0.2) * 3.8, (6. - x - 0.2) * 3.8];
        let aussen = [
            (2. * x * 3. + 12. - 1.) * wand + glas + licht[0] * dach,
            (2. * (6. - x) * 3. + 12.) * wand + licht[1] * dach,
        ];
        let paar = 12. * innen;
        let huelle = [
            [
                aussen[0] + paar + licht[0] * boden,
                -paar,
                -aussen[0],
                -licht[0] * boden,
            ],
            [
                -paar,
                aussen[1] + paar + licht[1] * boden,
                -aussen[1],
                -licht[1] * boden,
            ],
        ];
        let mut gesamt = 0.;
        for (i, (z, n)) in [(f.links(), n_links), (f.rechts(), n_rechts)]
            .into_iter()
            .enumerate()
        {
            let phi: f64 = huelle[i].iter().zip(theta).map(|(l, t)| l * t).sum();
            let luft = licht[i] * 3. * n * rc * (theta[i] - theta[2]);
            nah(z.huelle, phi);
            nah(z.luft, luft);
            nah(z.summe, phi + luft);
            gesamt += z.huelle.unwrap();
        }
        // Der Austausch zwischen den Räumen hebt sich im Gebäude auf.
        let hinaus: f64 = (0..2)
            .map(|i| aussen[i] * (theta[i] - theta[2]) + licht[i] * boden * (theta[i] - theta[3]))
            .sum();
        nah(Some(gesamt), hinaus);
    }
}

/// Jede Angabe ist nötig. Fehlt eine, bleibt mindestens ein Raum ungeklärt
/// und nennt den Grund. `Fall::rechne` prüft beides gegeneinander.
#[test]
fn ohne_belegte_angabe_bleibt_der_raum_ungeklaert() {
    let voll = Fall::neu(&zeichnung(3.), &Book::default()).referenzwerte();
    for i in 0..voll.len() {
        let mut f = Fall::neu(&zeichnung(3.), &Book::default());
        let mut liste = voll.clone();
        let fehlt = liste.remove(i);
        f.mit(&liste);
        assert!(
            f.b.raeume.iter().any(|z| z.summe.is_none()),
            "{fehlt:?} fehlt unbemerkt"
        );
    }
    // Ohne jede Eingabe entsteht auch keine Null.
    let mut f = Fall::neu(&zeichnung(3.), &Book::default());
    f.rechne();
    assert!(f.b.raeume.iter().all(|z| z.summe.is_none() && !z.erfasst));
    assert_eq!(f.links().status(), "keine Angaben");
}

#[test]
fn unbeheizter_raum_ist_nur_gegenseite() {
    let mut f = Fall::referenz();
    let raum = f.rechts.clone();
    f.mit(&[
        temperatur(&raum, 10.),
        Auftrag::Beheizung {
            raum,
            unbeheizt: true,
        },
    ]);
    assert_eq!(f.rechts().summe, None);
    assert_eq!(f.rechts().status(), "unbeheizt, nur Gegenseite");
    nah(strom(f.links(), "Innenwand 5"), 180.);
}

#[test]
fn eigene_gegenseite_gilt_nur_ohne_nachbarraum() {
    let mut f = Fall::referenz();
    let wand = |key: &str| Auftrag::Gegenseite {
        bauteile: vec![key.into()],
        wert: 5.,
        quelle: quelle(),
    };
    f.mit(&[wand("W-4")]);
    nah(strom(f.links(), "Außenwand 4"), 12. * 0.25 * 15.);
    nah(strom(f.links(), "Außenwand 1"), 72.);
    let innen = bauteile(&f.m, Art::Innenwand).remove(0);
    let e = anwenden(&[wand(&innen)], &f.m, &f.h).unwrap_err();
    assert!(e.contains("Nachbarraums"), "{e}");
}

fn soll(wert: f64) -> Option<Sollwert> {
    Some(Sollwert {
        wert,
        quelle: crate::lueftung::Quelle {
            titel: "Beispielkonzept".into(),
            stand: "Index B".into(),
        },
        eingabe: 1,
        flaeche: None,
    })
}
/// 40 m³/h Zuluft links, Überströmung nach rechts, dort Abluft.
fn luftplan(f: &Fall, abluft: f64, menge: Option<Sollwert>) -> Lueftung {
    let raum = |name: &str, zu: f64, ab: f64| Raumluft {
        name: name.into(),
        zuluft: soll(zu),
        abluft: soll(ab),
    };
    let weg = Weg {
        id: 1,
        von: f.links.clone(),
        nach: f.rechts.clone(),
        tuer: None,
        name: "Öffnung".into(),
        menge,
    };
    let l = Lueftung {
        eingabe: 1,
        raeume: BTreeMap::from([
            (f.links.clone(), raum("Links", 40., 0.)),
            (f.rechts.clone(), raum("Rechts", 0., abluft)),
        ]),
        wege: BTreeMap::from([(1, weg)]),
        ..Lueftung::default()
    };
    l.pruefe().unwrap();
    l
}
/// Handrechnung: 40 · 0,35 · (20 − 18) = 28 W und 40 · 0,35 · (16 − 20) = −56 W.
#[test]
fn luftmengen_aus_der_lueftung() {
    let mut f = Fall::referenz();
    f.luft = luftplan(&f, 40., soll(40.));
    f.mit(&[
        mengen(&f.links, Some(18.), None),
        mengen(&f.rechts, None, None),
    ]);
    nah(f.links().luft, 28.);
    nah(f.links().huelle, 445.6);
    nah(f.rechts().luft, -56.);
    assert!(f.rechts().stroeme[0].herkunft.contains("Beispielkonzept"));

    // 10 m³/h Abluft ohne Herkunft bleiben offen, bis Außenluft belegt ist.
    f.luft = luftplan(&f, 50., soll(40.));
    f.rechne();
    assert!(offen(f.rechts(), "10,0 m³/h mehr ab als zu"));
    f.mit(&[mengen(&f.rechts, None, Some(0.5))]);
    nah(f.rechts().luft, 156.408 - 56.);

    // Eine unbelegte Menge stört nur, solange die Räume verschieden warm sind.
    f.luft = luftplan(&f, 40., None);
    f.mit(&[mengen(&f.rechts, None, None)]);
    assert!(offen(f.rechts(), "Menge nicht belegt"));
    f.mit(&[temperatur(&f.rechts, 20.)]);
    nah(f.links().luft, 28.);
    nah(f.rechts().luft, 0.);
}

/// U-Werte aus Bibliothek und Innenwandtyp, von Hand aus d/λ nachgerechnet.
#[test]
fn hinterlegter_aufbau_gilt_vor_der_eingabe() {
    let eintrag = crate::library::Library::examples().remove(0);
    let aussen = Spec {
        catalogue: Some(Box::new(eintrag.clone())),
        ..Spec::default()
    };
    let innen = Spec::kitchen_partition();
    let mut d = zeichnung(3.);
    let mut book = Book::default();
    for w in d.items.iter_mut().filter(|w| w.kind == Kind::Wall) {
        let s = if w.id == 5 { &innen } else { &aussen };
        w.thick = f64::from(s.total()) / 1000.;
        book.walls.insert(w.id, s.clone());
    }
    let mut f = Fall::neu(&d, &book);
    let teil = |key: &str| f.m.teile(key).next().unwrap().aufbau.clone();
    assert!(matches!(teil("W-1"), Some(Waermeschutz::U { .. })));
    assert!(matches!(teil("I-5"), Some(Waermeschutz::Schichten { .. })));

    let e = anwenden(&[uwert(&f.m, Art::Aussenwand, 0.2)], &f.m, &f.h).unwrap_err();
    assert!(e.contains("hinterlegten Aufbau"), "{e}");
    let mut liste = f.referenzwerte();
    liste.retain(|a| {
        let wand = |k: &String| k.starts_with("W-") || k.starts_with("I-");
        !matches!(a, Auftrag::UWert { bauteile, .. } if bauteile.iter().any(wand))
    });
    f.mit(&liste);
    assert!(offen(f.links(), "Übergangswiderstand innen je Seite fehlt"));
    f.mit(&[projekt(Groesse::Uebergang, 0.125)]);

    let r: f64 = (eintrag.wall.mm.iter().zip(&eintrag.materials))
        .map(|(mm, m)| f64::from(*mm) / 1000. / m.lambda)
        .sum();
    let u = |name: &str| {
        let t = f.links().teile.iter().find(|t| t.angaben.name == name);
        t.unwrap().u
    };
    nah(u("Außenwand 1"), 1. / (0.13 + r + 0.04));
    // 2 × 10 mm Putz mit λ 0,7 und 100 mm Ziegel mit λ 0,42.
    nah(u("Innenwand 5"), 1. / (0.25 + 0.02 / 0.7 + 0.1 / 0.42));
}

/// Deckenflächen zwischen zwei Geschossen stehen an beiden Räumen.
#[test]
fn decken_verbinden_geschosse() {
    let d = zeichnung(3.);
    let mut house = crate::gebaeude::House::new(&d).unwrap();
    house.add(&d, true).unwrap();
    let book = Book {
        house: Some(house),
        ..Book::default()
    };
    let m = Raumhuelle::lesen(&d, &book);
    assert_eq!(m.zonen.len(), 4);
    for (i, z) in m.zonen.iter().enumerate() {
        assert!(z.unklar.is_empty(), "{:?}", z.unklar);
        let hat = |art: Art| z.teile.iter().any(|t| t.art == art);
        assert_eq!(hat(Art::Boden), z.ix == 0);
        assert_eq!(hat(Art::Dach), z.ix == 1);
        for t in &z.teile {
            let Nach::Zone(n) = t.nach else { continue };
            let gegen = m.zonen[n].teile.iter().find(|g| g.key == t.key).unwrap();
            assert_eq!(gegen.nach, Nach::Zone(i));
            nah(Some(gegen.flaeche), t.flaeche);
        }
    }
}

#[test]
fn offene_wandachse_macht_den_raum_ungeklaert() {
    let mut d = zeichnung(3.);
    let f = Fall::referenz();
    d.items[0].b.x = 5.8;
    let m = Raumhuelle::lesen(&d, &Book::default());
    assert!(m.zonen.iter().all(|z| !z.unklar.is_empty()));
    let b = Bilanz::neu(&m, &f.luft, &f.h, &mut Rechenstand::default()).unwrap();
    assert!(b.raeume.iter().all(|z| z.summe.is_none()));
}

#[test]
fn geaendertes_modell_loescht_keine_eingaben() {
    let mut f = Fall::referenz();
    let mut d = zeichnung(3.);
    d.items.retain(|i| i.id != 5);
    f.m = Raumhuelle::lesen(&d, &Book::default());
    f.rechne();
    assert_eq!(f.m.zonen.len(), 1);
    assert_eq!(f.links().status(), "Raum fehlt im Modell");
    assert_eq!(f.b.verwaist.len(), 1 + 4, "Innenwand und alte Decken");
    let neu = f.m.zonen[0].key.clone();
    f.mit(&[Auftrag::RaumZuordnen {
        alt: f.links.clone(),
        neu: neu.clone(),
    }]);
    assert_eq!(f.raum(&neu).temperatur, Some(20.));
    // Dach und Boden sind neue Bauteile und deshalb wieder offen.
    assert!(offen(f.raum(&neu), "U-Wert von Dach"));
}

#[test]
fn aenderung_rechnet_nur_betroffene_schritte_neu() {
    let mut f = Fall::referenz();
    let (neu, _) = anwenden(&[uwert(&f.m, Art::Fenster, 0.8)], &f.m, &f.h).unwrap();
    let modell = aufbau(&f.m, &f.luft, &neu).modell;
    let betroffen = f.stand.clone().uebernehme(modell).unwrap();
    let k = &f.links().kurz;
    let soll = BTreeSet::from([format!("huelle_{k}"), format!("raum_{k}")]);
    assert_eq!(betroffen, soll);
    f.h = neu;
    f.rechne();
    nah(f.links().huelle, 445.6 - 0.3 * 32.);
    // Jeder archivierte Lauf lässt sich bitgleich wiederholen.
    assert_eq!(f.stand.archiv.len(), 8);
    for l in &f.stand.archiv {
        assert!(reproduziere(l, VERFAHREN).unwrap().is_empty());
    }
}

#[test]
fn eingaben_werden_geprueft() {
    let f = Fall::referenz();
    let fehler = |a: Auftrag| anwenden(&[a], &f.m, &f.h).unwrap_err();
    assert!(fehler(temperatur(&f.links, 500.)).contains("von −70 bis 100 °C"));
    assert!(fehler(temperatur(&f.links, f64::NAN)).contains("Raumtemperatur"));
    assert!(fehler(temperatur("X", 20.)).contains("fehlt im Modell"));
    assert!(fehler(projekt(Groesse::UWert, 1.)).contains("nicht projektweit"));
    assert!(fehler(Auftrag::Raumtemperatur {
        raeume: vec![f.links.clone()],
        wert: 20.,
        quelle: Quelle::default(),
    })
    .contains("Quelle fehlt"));
    assert!(fehler(Auftrag::Luftmengen {
        raum: f.links.clone(),
        zulufttemperatur: Some(18.),
        aussenluft: None,
        quelle: None,
    })
    .contains("Quelle fehlt"));
    assert!(anwenden(&[], &f.m, &f.h).is_err());
}
