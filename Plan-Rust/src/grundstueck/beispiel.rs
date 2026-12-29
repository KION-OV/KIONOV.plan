//! Synthetischer Prüffall für LAND-03 und LAND-04. Flurstücke, Höhen,
//! Dokumente und vor allem die Zahlen der „Ortsregel“ sind frei erfunden. Sie
//! gelten nirgends. Die Rechnung dazu steht in `Test/LAND-03/Handrechnung.md`
//! und `Test/LAND-04/Handrechnung.md`.
use super::auflagen::ansatz::{Ansatz, Posten};
use super::auflagen::{Art, Auflage, Gelaendebezug, Herkunft, Verlauf};
use super::flurstuecke::{Eingriff, Flaechenangabe};
use super::umgebung::{Ebene, Ebenenart, Form, Hoehen, Objekt};
use super::*;
use crate::app::Plan;
use crate::gelaende::{hauslagen::Studie, Site};
use crate::regelwerk::grundlage::Bindung;
use crate::regelwerk::{Gebiet, Lizenz, Lizenzstatus, Projektbezug, Pruefvermerk, Regelwerk, RuleProfile, Verantwortlich};
use crate::wegsuche::grenzwert::{Angabe, Grenzwert};

pub(crate) const GEOJSON: &str = include_str!("../../Test/LAND-03/Flurstuecke.geojson");
const O: XY = [680_000., 5_150_000.];
pub(super) const PROFIL: &str = "muster-ortsregel";
pub(super) const PLAN: &str = "Erfundener Lageplan zur Musterregel";
pub(super) const STAND: &str = "2026-11-03";

/// Punkt aus Ost und Nord der Handrechnung.
pub(crate) fn xy(ost: f64, nord: f64) -> XY {
    [O[0] + ost, O[1] + nord]
}
pub(super) fn feld(o: [f64; 2], n: [f64; 2]) -> Vec<XY> {
    vec![xy(o[0], n[0]), xy(o[1], n[0]), xy(o[1], n[1]), xy(o[0], n[1])]
}

fn umgebung() -> Vec<Ebene> {
    let ebene = |art: Ebenenart, hoehensystem: &str, objekte| Ebene {
        name: art.titel().into(),
        art,
        quelle: "Synthetische Testdaten KIONOV, keine amtlichen Daten".into(),
        stand: STAND.into(),
        hoehensystem: hoehensystem.into(),
        datei: None,
        objekte,
        bild: None,
        sichtbar: true,
    };
    let objekt = |name: &str, form, punkte, h: [Option<f64>; 3]| Objekt { name: name.into(), form, punkte, hoehen: Hoehen { gelaende: h[0], traufe: h[1], oben: h[2] } };
    vec![
        ebene(Ebenenart::Strasse, "", vec![objekt("Musterweg", Form::Linie, vec![xy(0., -4.), xy(54., -4.)], [None; 3])]),
        ebene(
            Ebenenart::Nachbar,
            "Musterhöhe",
            vec![
                objekt("Nachbarhaus 200", Form::Flaeche, feld([-12., -4.], [8., 18.]), [Some(100.4), Some(106.4), Some(109.)]),
                objekt("Nachbarhaus 202", Form::Flaeche, feld([10., 20.], [36., 44.]), [Some(101.2), Some(107.4), Some(110.15)]),
            ],
        ),
        ebene(Ebenenart::Baum, "Musterhöhe", vec![objekt("Linde", Form::Punkt, vec![xy(46., 26.)], [Some(102.3), None, Some(114.)])]),
        ebene(Ebenenart::Gewaesser, "", vec![objekt("Musterbach", Form::Linie, vec![xy(0., 56.), xy(25., 53.), xy(54., 57.)], [None; 3])]),
        ebene(Ebenenart::Vermessung, "Musterhöhe", vec![objekt("Grenzpunkt 1", Form::Punkt, vec![xy(0., 0.)], [Some(100.), None, None])]),
    ]
}

/// Kataster mit gewähltem Baugrundstück 201/1 und 201/2 und Umgebung.
pub(crate) fn grundstueck() -> R<Grundstueck> {
    let mut g = Grundstueck::neu(Bezug::Utm32)?;
    g.anwenden(Schritt::Kataster(kataster_lesen("Flurstuecke.geojson", GEOJSON.as_bytes(), None, None)?))?;
    g.anwenden(Schritt::Waehlen(vec!["201/1".into(), "201/2".into()]))?;
    for e in umgebung() {
        g.anwenden(Schritt::Umgebung(umgebung::Vorgang::Ebene(e)))?;
    }
    g.anwenden(Schritt::Flurstuecke(flurstuecke::Vorgang::Flaeche(Flaechenangabe {
        flurstueck: "201/1".into(),
        m2: 672.,
        quelle: "Erfundener Grundbuchauszug".into(),
        stand: STAND.into(),
        toleranz_m2: Some(1.),
    })))?;
    Ok(g)
}
/// LAND-13 · Birke und Schuppen ohne Höhe nach `Test/LAND-13/Handrechnung.md`.
pub(crate) fn ohne_hoehe() -> Vec<Schritt> {
    let neu = |art: Ebenenart, name: &str, form, punkte| {
        let objekt = Objekt { name: name.into(), form, punkte, hoehen: Hoehen::default() };
        Schritt::Umgebung(umgebung::Vorgang::Objekt { ebene: art.titel().into(), objekt })
    };
    vec![
        neu(Ebenenart::Baum, "Birke", Form::Punkt, vec![xy(40., 20.)]),
        neu(Ebenenart::Nachbar, "Schuppen", Form::Flaeche, feld([62., 66.], [0., 4.])),
    ]
}
pub(crate) fn verbinden() -> Schritt {
    Schritt::Flurstuecke(flurstuecke::Vorgang::Eingriff(Eingriff::Verbinden { parzellen: vec!["201/1".into(), "201/2".into()], kennung: "V1".into() }))
}
pub(crate) fn teilen() -> Schritt {
    Schritt::Flurstuecke(flurstuecke::Vorgang::Eingriff(Eingriff::Teilen {
        parzelle: "V1".into(),
        linie: vec![xy(30., -1.), xy(30., 40.)],
        kennungen: ["V1 West".into(), "V1 Ost".into()],
    }))
}
/// LAND-15 · Teilt 201/2 bei Ost 48, der Innenring bleibt im Westen.
pub(crate) fn teilen_innenring() -> Schritt {
    Schritt::Flurstuecke(flurstuecke::Vorgang::Eingriff(Eingriff::Teilen {
        parzelle: "201/2".into(),
        linie: vec![xy(48., -1.), xy(48., 40.)],
        kennungen: ["T West".into(), "T Ost".into()],
    }))
}

/// Erfundenes Regelprofil, als Beispiel gekennzeichnet und damit nie
/// freigabefähig.
pub(crate) fn regelwerk() -> Regelwerk {
    let mut p = RuleProfile {
        kennung: PROFIL.into(),
        fassung: "2026".into(),
        titel: "Erfundene Ortsregel ohne Geltung".into(),
        thema: "Baufenster".into(),
        quelle: crate::regelwerk::Quelle {
            bezeichnung: "Erfundene Ortsregel".into(),
            stelle: "Musterstelle".into(),
            fundstelle: "Beispielakte, Abschnitt 4".into(),
        },
        lizenz: Lizenz { status: Lizenzstatus::NurVerweis, nachweis: "Erfundener Text, kein fremder Inhalt".into() },
        gebiet: Gebiet { land: "XA".into(), ..Default::default() },
        gueltig_ab: "2026-01-01".into(),
        pruefmethode: Some(crate::rechnung::Methode { name: "Beispielprüfung".into(), version: 1 }),
        verantwortlich: Verantwortlich { name: "Beispielperson".into(), rolle: "Fachplanung".into() },
        beispiel: true,
        ..Default::default()
    };
    p.pruefung = Some(Pruefvermerk {
        person: "Beispielperson".into(),
        datum: "2026-06-01".into(),
        faelle: "Handrechnung LAND-04".into(),
        inhalt: p.inhalt(),
    });
    Regelwerk {
        bezug: Projektbezug { gebiet: Gebiet { land: "XA".into(), ..Default::default() }, stichtag: "2026-12-01".into() },
        auswahl: [(p.kennung.clone(), p.fassung.clone())].into(),
        profile: vec![p],
        staende: vec![],
    }
}
/// EUR-08: Erfundene Grundlage für den Verlauf der Grenzen, nur für Tests.
#[cfg(test)]
pub(crate) fn kataster_grundlage() -> RuleProfile {
    let mut p = regelwerk().profile.remove(0);
    p.kennung = "muster-kataster".into();
    p.titel = "Erfundener Katasterauszug".into();
    p.art = Some(crate::regelwerk::grundlage::Grundlagenart::Grenzen);
    p
}
/// Auflage ohne geklärten Verlauf.
pub(crate) const UEBERFAHRT: &str = "Überfahrt laut alter Urkunde";

pub(crate) fn auflagen(r: &Regelwerk) -> R<Vec<Auflage>> {
    let wert = |wert: f64, abschnitt: &str| -> R<Option<Grenzwert>> {
        Angabe { wert, fundstelle: format!("Erfundene Ortsregel, Abschnitt {abschnitt}"), stand: "2026".into(), profil: PROFIL.into() }.binden(r).map(Some)
    };
    // LAND-14: Die erfundene Ortsregel sieht ausdrücklich keine Eckbögen vor.
    let ohne_bogen = Ansatz::binden(&Angabe { wert: 0., fundstelle: "Erfundene Ortsregel, Abschnitt 4.3".into(), stand: "2026".into(), profil: PROFIL.into() }, r)?;
    let herkunft = || Some(Herkunft { dokument: PLAN.into(), stand: STAND.into() });
    let grundlage = Some(Bindung::an(r, PROFIL)?); // EUR-08
    let neu = |name: &str, art: Art| Auflage { grundlage: grundlage.clone().filter(|_| art.verlauf() != Verlauf::Keiner), ..Auflage::neu(name, art) };
    Ok(vec![
        Auflage { verlauf: vec![xy(5., 8.), xy(33., 8.)], herkunft: herkunft(), wert: wert(0.15, "4.1")?, ..neu("Baulinie Süd", Art::Baulinie) },
        Auflage { verlauf: feld([5., 33.], [5., 22.]), geschlossen: true, herkunft: herkunft(), ..neu("Baugrenze", Art::Baugrenze) },
        Auflage { wert: wert(3.25, "4.2")?, ..neu("Grenzabstand", Art::Grenzabstand) },
        Auflage { wert: wert(0.55, "4.3")?, mindest: wert(3.25, "4.3")?, bezug: Some(Gelaendebezug::TiefsterPunkt), ansaetze: [(Posten::Ecken, ohne_bogen)].into(), ..neu("Abstandsfläche", Art::Abstandsflaeche) },
        Auflage { wert: wert(8.5, "4.4")?, bezug: Some(Gelaendebezug::Eckenmittel), ..neu("Gebäudehöhe", Art::Hoehe) },
        Auflage { verlauf: vec![xy(0., 3.), xy(54., 3.)], herkunft: herkunft(), wert: wert(3.2, "4.5")?, ..neu("Wegerecht", Art::Wegerecht) },
        Auflage { verlauf: vec![xy(19., 0.), xy(19., 29.)], herkunft: herkunft(), wert: wert(1.75, "4.6")?, ..neu("Schutzstreifen Leitung", Art::Schutzstreifen) },
        Auflage { wert: wert(0.07, "4.7")?, ..neu("Grundflächenzahl", Art::Grundflaechenzahl) },
        Auflage { wert: wert(0.14, "4.8")?, ..neu("Geschossflächenzahl", Art::Geschossflaechenzahl) },
        Auflage { unsicher: "Der Verlauf ist ungeklärt".into(), ..neu(UEBERFAHRT, Art::Wegerecht) },
    ])
}
pub(crate) const LAGE_A: &str = "Lage A";
pub(crate) const LAGE_B: &str = "Lage B";

/// Geneigtes Gelände mit den beiden Hauslagen. `west` ist die Westwand von
/// Lage B.
pub(crate) fn standort(west: f64) -> R<Site> {
    let rand = [(-25., 10.), (60., 10.), (60., -65.), (-25., -65.)].map(|(x, y)| (Pt::new(x, y), 100. + 0.05 * x));
    let lage = |name: &str, x: f64| Studie {
        name: name.into(),
        ring: [Pt::new(x, -18.), Pt::new(x + 10., -18.), Pt::new(x + 10., -8.), Pt::new(x, -8.)],
        geschosse: 2,
        geschosshoehe: 3.,
        fuss: 100.5,
    };
    Site::beispielstudie("Erfundene schiefe Ebene", &rand, vec![lage(LAGE_A, 6.), lage(LAGE_B, west)])
}

impl Plan {
    /// Lädt den Prüffall in ein leeres Projekt.
    pub(crate) fn grundstueck_beispiel(&mut self) -> R<()> {
        let mut g = grundstueck()?;
        let r = regelwerk();
        for a in auflagen(&r)? {
            g.anwenden(Schritt::Auflagen(auflagen::Vorgang::Auflage(a)))?;
        }
        let mut b = self.book.clone();
        b.site = standort(2.)?;
        b.site.grundstueck = Some(Box::new(g));
        b.regelwerk = r;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
