//! Angaben zum Beispielnetz im Referenzwohnhaus, frei gewählt. Sollwerte dazu
//! stehen in `Test/PLN-19/Handrechnung.md`. Absichtlich offen bleiben der
//! Stromkreis der Steckdose Süd 2, der Innendurchmesser zwischen Bogen
//! Waschtisch und Fallstrang und die Dämmung am Abzweig WC.
use crate::abwasser;
use crate::detail::Book;
use crate::elektro::{self, Beleg, Modellstand};
use crate::kern::Doc;
use crate::strangschema;
use crate::trinkwasser::block::Block;
use crate::trinkwasser::{Angabe, Quelle};

const TITEL: &str = "Synthetischer Prüfwert";
const STAND: &str = "frei gewählt";

fn block(werte: &[(&str, f64)]) -> Block {
    let quelle = Quelle { titel: TITEL.into(), stand: STAND.into(), fundstelle: String::new() };
    let angaben = werte.iter().map(|(k, wert)| (k.to_string(), Angabe { wert: *wert, quelle: quelle.clone() })).collect();
    Block { angaben, ..Default::default() }
}

/// Netz, Stromkreise, Nennweiten, Dämmung und Innendurchmesser.
pub(crate) fn angaben(d: &Doc, b: &Book) -> Result<Book, String> {
    let mut b = b.clone();
    b.network = crate::netze::installation::beispiel(d, &b)?;

    use elektro::Vorgang as E;
    let schluessel = |ids: &[u32]| ids.iter().map(|id| format!("net/{id}")).collect::<Vec<_>>();
    let mut liste = vec![E::VerteilerSetzen { verteiler: 1, name: "Unterverteiler EG".into(), netzpunkt: Some(1), einspeisung: None }];
    for (kreis, name, ids, mm2) in [(1, "Licht", &[4][..], 1.5), (2, "Steckdosen", &[5, 6, 7][..], 2.5)] {
        liste.push(E::KreisSetzen { kreis, name: name.into(), verteiler: 1, phase: None });
        liste.push(E::Zuordnen { verbraucher: schluessel(ids), kreis, phase: None });
        let typ = elektro::Angabe { text: "Mantelleitung".into(), quelle: TITEL.into(), stand: STAND.into() };
        liste.push(E::LeitungstypSetzen { kreis, angabe: Some(typ) });
        let beleg = Beleg { wert: mm2, quelle: TITEL.into(), stand: STAND.into() };
        liste.push(E::QuerschnittSetzen { kreis, beleg: Some(beleg) });
    }
    b.elektro = E::alle(&liste, &b.elektro, &Modellstand::lies(d, &b))?.0;

    let innen = [(54, 100.), (55, 100.), (56, 100.), (57, 50.), (58, 50.), (60, 50.), (61, 100.)];
    let liste: Vec<_> = innen
        .iter()
        .map(|&(strecke, wert)| abwasser::Vorgang::Strecke { strang: 1, strecke, angabe: block(&[("innen", wert)]) })
        .collect();
    b = abwasser::Vorgang::alle(&liste, d, &b)?.0;

    let mut liste = vec![strangschema::Vorgang::Medium {
        netz: 1,
        angabe: Block { wahl: [("medium".to_string(), "kalt".to_string())].into(), ..Default::default() },
    }];
    let werte: [(&[u32], &[(&str, f64)]); 5] = [
        (&[54, 55, 56, 61], &[("dn", 100.)]),
        (&[57, 58, 59, 60], &[("dn", 50.)]),
        (&[62, 63], &[("dn", 25.), ("daemmung", 13.)]),
        (&[64, 65, 66, 68, 69, 70], &[("dn", 15.), ("daemmung", 9.)]),
        (&[67], &[("dn", 15.)]),
    ];
    for (strecken, werte) in werte {
        liste.extend(strecken.iter().map(|&strecke| strangschema::Vorgang::Nennweite { strecke, angabe: block(werte) }));
    }
    b = strangschema::Vorgang::alle(&liste, d, &b)?.0;
    Ok(b)
}
