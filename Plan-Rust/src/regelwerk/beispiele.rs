//! Synthetische Beispielprofile. Alle Angaben sind erfunden und verweisen auf
//! kein bestehendes Regelwerk. `XA` ist ein frei verfügbares Länderkürzel.
use super::*;
use crate::rechnung::Methode;

pub(super) fn bezug() -> Projektbezug {
    Projektbezug {
        gebiet: Gebiet {
            land: "XA".into(),
            region: "Musterland".into(),
            ..Default::default()
        },
        stichtag: "2026-12-01".into(),
    }
}

fn vollstaendig(kennung: &str, titel: &str, fassung: &str) -> RuleProfile {
    RuleProfile {
        kennung: kennung.into(),
        fassung: fassung.into(),
        titel: titel.into(),
        thema: "Beispiel".into(),
        quelle: Quelle {
            bezeichnung: format!("Erfundene Musterregel {fassung}"),
            stelle: "Musterstelle".into(),
            fundstelle: "Beispielakte, Abschnitt 1".into(),
        },
        lizenz: Lizenz {
            status: Lizenzstatus::NurVerweis,
            nachweis: "Erfundener Text, kein fremder Inhalt".into(),
        },
        gebiet: Gebiet {
            land: "XA".into(),
            ..Default::default()
        },
        gueltig_ab: "2026-01-01".into(),
        pruefmethode: Some(Methode {
            name: "Beispielprüfung".into(),
            version: 1,
        }),
        verantwortlich: Verantwortlich {
            name: "Beispielperson".into(),
            rolle: "Fachplanung".into(),
        },
        beispiel: true,
        ..Default::default()
    }
}

fn geprueft(mut p: RuleProfile) -> RuleProfile {
    p.pruefung = Some(Pruefvermerk {
        person: "Beispielperson".into(),
        datum: "2026-06-01".into(),
        faelle: "Beispielfälle A bis D".into(),
        inhalt: p.inhalt(),
    });
    p
}

/// Je ein Profil für die Sperrgründe Quelle, Lizenz und Prüfung sowie ein
/// vollständiges in zwei Fassungen für den Profilwechsel.
pub(super) fn profile() -> Vec<RuleProfile> {
    let muster = |fassung: &str| {
        geprueft(vollstaendig(
            "muster-vollstaendig",
            "Vollständig belegtes Muster",
            fassung,
        ))
    };
    let mut ohne_quelle = vollstaendig("muster-ohne-quelle", "Muster ohne Quelle", "2026");
    ohne_quelle.quelle = Quelle::default();
    let mut lizenz_offen = vollstaendig("muster-lizenz-offen", "Muster mit offener Lizenz", "2026");
    lizenz_offen.lizenz = Lizenz::default();
    vec![
        geprueft(lizenz_offen),
        geprueft(ohne_quelle),
        vollstaendig("muster-ohne-pruefung", "Muster ohne Prüfung", "2026"),
        muster("2026"),
        muster("2027"),
    ]
}
