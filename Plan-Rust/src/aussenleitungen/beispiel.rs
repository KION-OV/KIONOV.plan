//! Synthetischer Abnahmefall: Leitungsquerung mit Baugrube und Stützmauer.
//! Maße und Quellen sind frei gewählt und in der Handrechnung zu LAND-10
//! begründet. Tests und Prüfbilder lesen denselben Fall.
use super::auftrag::Messung;
use super::*;
use crate::gelaende::Site;
use crate::kern::Doc;

/// Aushubsohle des Kellers in absoluter Höhe.
pub(crate) const SOHLE_KELLER: f64 = 98.5;
const QUELLE: &str = "Synthetischer Prüffall";

pub(crate) fn quelle(titel: &str) -> Quelle {
    Quelle { titel: titel.into(), stand: "Prüfstand 1".into(), fundstelle: String::new() }
}
pub(crate) fn beleg(herkunft: Herkunft, genauigkeit: Option<f64>) -> Beleg {
    Beleg { herkunft, genauigkeit, quelle: quelle(QUELLE) }
}
pub(crate) fn vorgabe(wert: f64) -> Option<Angabe> {
    Some(Angabe { wert, quelle: quelle("Prüfvorgabe, kein Normwert") })
}
pub(crate) fn sohle(z: f64, herkunft: Herkunft) -> Option<Kote> {
    Some(Kote { z, bezug: Bezug::Sohle, beleg: beleg(herkunft, Some(0.02)) })
}
/// Leitung ohne Höhen, Vorgaben und Durchmesser.
pub(crate) fn linie(sparte: Sparte, zustand: Zustand, herkunft: Herkunft, punkte: &[[f64; 2]]) -> Leitung {
    Leitung {
        name: String::new(),
        sparte,
        zustand,
        betreiber: String::new(),
        baustoff: String::new(),
        aussen: None,
        innen: None,
        lage: beleg(herkunft, None),
        punkte: punkte.iter().map(|[x, y]| Punkt::neu(*x, *y)).collect(),
        vorgaben: Vorgaben::default(),
        graben: None,
        trasse: String::new(),
    }
}

fn schacht() -> Schacht {
    Schacht {
        name: "Revisionsschacht".into(),
        sparte: Sparte::Schmutzwasser,
        zustand: Zustand::Bestand,
        betreiber: "Prüfbetreiber Kanal".into(),
        baustoff: "Beton".into(),
        ort: Pt::new(38., 12.),
        lage: beleg(Herkunft::Gemessen, Some(0.02)),
        durchmesser: Some(1.),
        deckel: sohle(101.4, Herkunft::Gemessen),
        sohle: sohle(99.38, Herkunft::Gemessen),
    }
}
/// AL-01, vorhandener Regenwasserkanal mit gemessener Lage und Höhe.
fn kanal() -> Leitung {
    let mut l = linie(Sparte::Regenwasser, Zustand::Bestand, Herkunft::Gemessen, &[[2., 12.], [38., 12.]]);
    l.name = "Regenwasserkanal".into();
    l.betreiber = "Prüfbetreiber Kanal".into();
    l.baustoff = "PVC-U".into();
    l.lage.genauigkeit = Some(0.02);
    (l.aussen, l.innen) = (Some(0.2), Some(0.188));
    l.punkte[0].hoehe = sohle(100.1, Herkunft::Gemessen);
    l.punkte[1].hoehe = sohle(99.38, Herkunft::Gemessen);
    l.punkte[1].an = Some(Anschluss::Schacht(1));
    l
}
/// AL-02, vorhandene Gasleitung aus dem Bestandsplan ohne Tiefe.
fn gas() -> Leitung {
    let mut l = linie(Sparte::Gas, Zustand::Bestand, Herkunft::Plan, &[[20., 30.], [20., 1.]]);
    l.name = "Gasleitung".into();
    l.betreiber = "Prüfbetreiber Gas".into();
    l.baustoff = "PE 100".into();
    l.aussen = Some(0.063);
    l.vorgaben.abstand = vorgabe(0.2);
    l
}
/// AL-03, geplanter Hausanschluss bis zum Revisionsschacht.
fn hausanschluss() -> Leitung {
    let mut l = linie(Sparte::Schmutzwasser, Zustand::Geplant, Herkunft::Plan, &[[25., 10.], [35., 10.], [38., 12.]]);
    l.name = "Hausanschluss".into();
    l.baustoff = "PP".into();
    (l.aussen, l.innen) = (Some(0.16), Some(0.15));
    for (p, z) in l.punkte.iter_mut().zip([99.8, 99.6, 99.55]) {
        p.hoehe = sohle(z, Herkunft::Plan);
    }
    l.punkte[2].an = Some(Anschluss::Schacht(1));
    l.vorgaben.ueberdeckung = vorgabe(1.6);
    l.vorgaben.gefaelle = vorgabe(1.5);
    l.graben = Some(Graben { breite: 0.8, bettung: 0.1 });
    l
}
/// Alle Schritte bis zum Ausgangsfall, wie sie von Hand oder vom Agenten kommen.
pub(crate) fn schritte() -> Vec<Vorgang> {
    let leitung = |angabe| Vorgang::LeitungSetzen { teil: None, angabe };
    vec![
        Vorgang::SchachtSetzen { teil: None, angabe: schacht() },
        leitung(kanal()),
        leitung(gas()),
        leitung(hausanschluss()),
    ]
}
/// Die drei bestätigten Messungen an der Gasleitung, von der Stützmauer zur
/// Nordseite der Baugrube.
pub(crate) fn messungen() -> [Vorgang; 3] {
    [(22., 1.1), (18., 1.2), (5., 1.25)].map(|(y, u)| Vorgang::OrtungEintragen {
        teil: Teil::Leitung(2),
        ort: Pt::new(20., y),
        messung: Messung::Ueberdeckung(u),
        genauigkeit: Some(0.02),
        quelle: quelle("Ortungsprotokoll, synthetisch"),
    })
}
/// Prüfgrundstück mit Baugrube, Stützmauer und allen Leitungen.
pub(crate) fn projekt(d: &Doc, b: &Book) -> R<Book> {
    let mut b = b.clone();
    b.site = Site::leitungsbeispiel(SOHLE_KELLER)?;
    b.aussenleitungen = Aussenleitungen::default();
    for s in schritte() {
        b.aussenleitungen = s.anwenden(d, &b)?.leitungen;
    }
    Ok(b)
}
