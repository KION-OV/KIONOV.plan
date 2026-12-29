//! Synthetischer Abnahmefall: Hang mit Senke, Rinne an der Überlaufstelle,
//! Balkon, Schacht und drei Leitungen. Maße, Regen und Beiwerte sind frei
//! gewählt und stehen in der Handrechnung zu REG-04. Tests und Prüfbilder
//! lesen denselben Fall.
use super::*;
use crate::aussenleitungen::beispiel::{beleg as lagebeleg, linie};
use crate::aussenleitungen::{Herkunft, Leitung, Schacht, Vorgang as Leitungsvorgang};
use crate::balkon;
use crate::gelaende::Site;

pub(in crate::regenwasser) fn beleg() -> Beleg {
    Beleg { quelle: "Synthetischer Prüfwert".into(), stand: "REG-04".into() }
}
fn schacht() -> Schacht {
    Schacht {
        name: "Sammelschacht".into(),
        sparte: Sparte::Regenwasser,
        zustand: Zustand::Geplant,
        betreiber: String::new(),
        baustoff: String::new(),
        ort: Pt::new(12., 22.),
        lage: lagebeleg(Herkunft::Plan, None),
        durchmesser: Some(1.),
        deckel: None,
        sohle: None,
    }
}
fn leitung(name: &str, punkte: &[[f64; 2]], an: [Option<Anschluss>; 2]) -> Leitung {
    let mut l = linie(Sparte::Regenwasser, Zustand::Geplant, Herkunft::Plan, punkte);
    l.name = name.into();
    let ende = l.punkte.len() - 1;
    let [von, nach] = an;
    l.punkte[0].an = von;
    l.punkte[ende].an = nach;
    l
}
fn balkonangabe() -> balkon::Angabe {
    balkon::Angabe {
        name: "Balkon Ost".into(),
        art: balkon::Art::Balkon,
        ebene: 0,
        umriss: [[14., 10.], [17., 10.], [17., 11.5], [14., 11.5]].map(|[x, y]| Pt::new(x, y)).to_vec(),
        oberkante: 0.,
        dicke: 0.2,
        gefaelle: None,
        abdichtung: None,
        belag: None,
        gelaender: None,
        lagerung: None,
        trennung: None,
        entwaesserung: Some(balkon::Entwaesserung { weg: Wasserweg::Ablauf, ziel: String::new() }),
        lasten: None,
    }
}
/// Regenspende in l/(s·ha) und Dauer in min. Ohne `ziel` endet AL-03 offen.
pub(in crate::regenwasser) fn projekt(d: &Doc, [spende, dauer]: [f64; 2], ziel: bool) -> R<Book> {
    let mut b = Book { site: Site::entwaesserungsbeispiel()?, ..Default::default() };
    let neu = balkon::Auftrag::Balkon { bauteil: None, angabe: balkonangabe() };
    b.balkone = neu.anwenden(&b)?.balkone;
    let haus = |k: &str| Some(Anschluss::Haus(k.into()));
    let schachtende = || Some(Anschluss::Schacht(1));
    let teile = [
        Leitungsvorgang::SchachtSetzen { teil: None, angabe: schacht() },
        Leitungsvorgang::LeitungSetzen {
            teil: None,
            angabe: leitung("Ablauf Rinne", &[[4., 22.], [12., 22.]], [haus("anlage/OW-001"), schachtende()]),
        },
        Leitungsvorgang::LeitungSetzen {
            teil: None,
            angabe: leitung("Ablauf Balkon", &[[15.5, 10.75], [12., 22.]], [haus("balkon/BK-01"), schachtende()]),
        },
        Leitungsvorgang::LeitungSetzen {
            teil: None,
            angabe: leitung("Sammelleitung", &[[12., 22.], [24., 23.]], [schachtende(), None]),
        },
    ];
    for t in teile {
        b.aussenleitungen = t.anwenden(d, &b)?.leitungen;
    }
    let mut angaben = vec![
        Vorgang::Regen { regen: Regen { spende, dauer, beleg: beleg() } },
        Vorgang::NetzbeiwertSetzen { stelle: "balkon/BK-01".into(), wert: 1., beleg: beleg() },
    ];
    if ziel {
        let ziel = Endziel::Anschluss { name: "Regenwasserkanal".into() };
        angaben.push(Vorgang::NetzzielSetzen { stelle: "AL-03".into(), ziel, beleg: beleg() });
    }
    for v in angaben {
        b = v.anwenden(&b)?.0;
    }
    Ok(b)
}
