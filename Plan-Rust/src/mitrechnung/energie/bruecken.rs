//! ENE-03 · Wärmebrücken in der laufenden Energieanzeige.
//!
//! Anschlüsse, Kennwerte und die Regel „pauschal oder einzeln“ kommen aus der
//! Gebäudehülle. Hier entsteht daraus nur der Verlust zum heutigen Stand. Die
//! Heizlast je Raum bleibt ohne Wärmebrücken, wie im Fenster „Heizlast“.
use super::entwurf::{zahl, Entwurf};
use super::verlust;
use crate::analyse::raumhuelle::Ueberschlag;
use crate::gebaeudehuelle::anschluesse::{erkennen, typen, Anschlussart};
use crate::gebaeudehuelle::bilanz::{Ansatz, Kennwert};
use crate::gebaeudehuelle::Waermebruecken;
use crate::heizlast::Heizung;
use crate::mitrechnung::{Meldung, Stufe};
use crate::text::anzahl;
use std::collections::BTreeMap;

/// Anschlusstyp, der am meisten zählt: der größte Verlust oder, solange
/// Kennwerte fehlen, die größte offene Länge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stelle {
    pub art: Anschlussart,
    pub laenge: f64,
    pub verlust: f64,
    pub ort: Option<(usize, u32)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bruecken {
    /// In W, ohne Außentemperatur in W/K.
    pub verlust: f64,
    /// Hüllfläche des pauschalen Zuschlags in m².
    pub flaeche: f64,
    /// Aus Kennwerten je Anschluss statt pauschal.
    pub einzeln: bool,
    pub offen: usize,
    pub typen: usize,
    pub stelle: Option<Stelle>,
}

/// Rechnet, sobald Räume und Hüllflächen des Überschlags feststehen.
pub(super) fn auswerten(u: &Ueberschlag, h: &Heizung, w: &Waermebruecken, e: &mut Entwurf) {
    let grad: BTreeMap<&str, f64> = (e.raeume.iter())
        .filter_map(|r| {
            let innen = h.raeume.get(&r.key)?.temperatur.as_ref()?.wert;
            Some((r.key.as_str(), e.aussen.map_or(1., |a| innen - a)))
        })
        .collect();
    if grad.is_empty() {
        return;
    }
    let zonen = &u.huelle.zonen;
    let keys: Vec<&str> = zonen.iter().map(|z| z.key.as_str()).collect();
    let warm: Vec<bool> = keys.iter().map(|k| h.raeume.get(*k).is_none_or(|r| !r.unbeheizt)).collect();
    let linien = erkennen(&u.lage, &keys, &warm);
    let liste = typen(&linien);
    let ansatz = Ansatz::neu(&liste, w, !u.lage.unklar.is_empty());
    // Ein Anschluss an zwei Räumen verteilt sich gleichmäßig auf beide.
    let gradmeter = |i: usize| {
        let a = &linien[i];
        let summe: f64 = a.raeume.iter().filter_map(|r| grad.get(keys[*r])).sum();
        a.laenge * summe / a.raeume.len().max(1) as f64
    };
    let mut b = Bruecken { einzeln: ansatz.einzeln, offen: ansatz.offen, typen: ansatz.typen, ..Default::default() };
    let mut stellen = Vec::new();
    for t in &liste {
        let psi = Kennwert::von(t, w).psi();
        let verlust = psi.map_or(0., |p| p * t.stellen.iter().map(|i| gradmeter(*i)).sum::<f64>());
        if ansatz.einzeln {
            b.verlust += verlust;
        }
        if ansatz.einzeln || psi.is_none() {
            let ort = t.stellen.iter().find_map(|i| linien[*i].bauteil());
            stellen.push(Stelle { art: t.art, laenge: t.laenge, verlust, ort });
        }
    }
    let rang = |s: &Stelle| if ansatz.einzeln { s.verlust } else { s.laenge };
    b.stelle = stellen.into_iter().max_by(|x, y| rang(x).total_cmp(&rang(y)));
    if !ansatz.einzeln {
        // Dieselben Flächen wie beim Hüllverlust. Hinter der Wand zum
        // beheizten Nachbarhaus geht nichts verloren.
        for t in e.teile.iter().filter(|t| t.faktor != 0.) {
            b.flaeche += t.flaeche;
            b.verlust += ansatz.zuschlag.wert * t.flaeche * grad.get(t.raum.as_str()).copied().unwrap_or(0.);
        }
        if ansatz.zuschlag.annahme {
            e.annahmen_waerme.push(format!(
                "Wärmebrücken pauschal: {} W/(m²K) auf {} m² Hüllfläche. {}",
                zahl(ansatz.zuschlag.wert),
                zahl(b.flaeche),
                ansatz.zuschlag.quelle
            ));
        }
    }
    e.bruecken = b;
}

pub(super) fn meldung(e: &Entwurf) -> Option<Meldung> {
    let b = &e.bruecken;
    if e.raeume.is_empty() || (b.typen == 0 && b.flaeche == 0.) {
        return None;
    }
    let stelle = b.stelle.as_ref();
    let laenge = |s: &Stelle| format!("„{}“ mit {} m", s.art.titel(), zahl(s.laenge));
    let (text, rat) = if b.einzeln {
        let groesste = stelle.filter(|s| s.verlust > 0.);
        let am_meisten = groesste
            .map_or_else(String::new, |s| format!(" Am meisten zählt {}: {}.", laenge(s), verlust(e, s.verlust)));
        (format!("Die Wärmebrücken verlieren {} nach ihren Kennwerten.{am_meisten}", verlust(e, b.verlust)), None)
    } else {
        let warum = if b.offen > 0 {
            format!("Bei {} von {} fehlt ein Kennwert.", b.offen, anzahl(b.typen, "Anschlusstyp", "Anschlusstypen"))
        } else {
            "Nicht jeder Anschluss ließ sich zuordnen.".into()
        };
        let rat = stelle.map(|s| {
            format!("Im Fenster „Hüllflächen und Wärmebrücken“ belegte Kennwerte eintragen. Am längsten ist {}.", laenge(s))
        });
        (format!("Wärmebrücken sind pauschal angesetzt: {}. {warum}", verlust(e, b.verlust)), rat)
    };
    Some(Meldung { stufe: Stufe::Info, text, rat, ort: stelle.and_then(|s| s.ort) })
}
