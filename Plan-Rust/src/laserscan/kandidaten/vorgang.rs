//! AUF-15: Vormerken, Bestätigen, Verwerfen und Wiederöffnen von
//! Scankandidaten. Oberfläche und Agent senden denselben Auftrag. Stützen und
//! Träger entstehen über die Aufträge des Tragwerks.
use super::*;
use crate::{
    kern::Pt,
    stuetze::{Auftrag, Hoehen, Kante},
};
use aufmasskern::wolke::Xyz;

/// Zulässige Abweichung der Höhe zwischen Messung und Geschoss.
const HOEHE: f64 = 0.02;

/// Einheitlicher Auftrag für Oberfläche und Agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Legt gemessene Kandidaten offen im Projekt ab. Kommt nur aus der Suche.
    Vormerken {
        scan: String,
        bezug: Frame,
        toleranz: f64,
        kandidaten: Vec<Kandidat>,
    },
    /// Bestätigt einen Kandidaten. Stütze und Unterzug brauchen einen Typ,
    /// weil der Baustoff nicht messbar ist. Der Querschnitt kommt aus der
    /// Messung.
    Bestaetigen {
        kandidat: u32,
        #[serde(default)]
        typ: Option<String>,
    },
    Uebernehmen {
        kandidat: u32,
        angabe: Angabe,
    },
    Verwerfen {
        kandidat: u32,
        grund: String,
    },
    /// Setzt einen Kandidaten wieder auf offen.
    Oeffnen {
        kandidat: u32,
    },
}
/// Neuer Projektstand, Meldung und das angelegte Bauteil.
type Ergebnis = (Book, String, Option<Teil>);

impl Vorgang {
    /// Einstieg für Agenten. Gemessene Kandidaten entstehen nur in der Suche,
    /// ein Agent kann sie bestätigen oder verwerfen, aber nicht erfinden.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn aus_json(text: &str) -> Result<Self> {
        match serde_json::from_str(text) {
            Ok(Self::Vormerken { .. } | Self::Uebernehmen { .. }) => {
                Err("Kandidaten entstehen nur bei der Suche im Scan.".into())
            }
            Ok(v) => Ok(v),
            Err(e) => Err(format!("Kandidatenauftrag unlesbar: {e}")),
        }
    }
    /// Reine Fachoperation ohne Seiteneffekt, zugleich die Vorschau.
    pub fn anwenden(&self, alt: &Book) -> Result<Ergebnis> {
        self.mit_zeichnung(alt, None)
    }
    pub fn mit_zeichnung(&self, alt: &Book, doc: Option<&crate::kern::Doc>) -> Result<Ergebnis> {
        let mut neu = alt.clone();
        let (text, teil) = match self {
            Self::Vormerken {
                scan,
                bezug,
                toleranz,
                kandidaten,
            } => {
                let text = vormerken(&mut neu, scan, bezug, *toleranz, kandidaten)?;
                (text, None)
            }
            Self::Bestaetigen { kandidat, typ } => {
                let e = offen(alt, *kandidat)?;
                let (text, teil) = match e.kandidat.klasse {
                    Klasse::Leitung if typ.is_some() => {
                        return Err("Eine Leitung hat keinen Tragwerkstyp.".into())
                    }
                    Klasse::Leitung => (leitung(e), None),
                    Klasse::Stuetze => stuetze_anlegen(&mut neu, e, typ.as_deref())?,
                    Klasse::Unterzug => traeger_anlegen(&mut neu, e, typ.as_deref())?,
                    _ => return Err("Die Fachangaben im Scan ergänzen.".into()),
                };
                for v in neu.kandidaten.eintraege.values_mut() {
                    // Eine Bauteilnummer kann nach dem Löschen neu vergeben sein.
                    if teil.is_some() && v.stand == (Stand::Bestaetigt { teil }) {
                        v.stand = Stand::Bestaetigt { teil: None };
                    }
                }
                setze(&mut neu, *kandidat, Stand::Bestaetigt { teil })?;
                (text, teil)
            }
            Self::Uebernehmen { kandidat, angabe } => {
                let e = offen(alt, *kandidat)?;
                let (ziel, text) =
                    angabe.uebernehmen(&mut neu, doc.ok_or("Zeichnung fehlt.")?, e)?;
                setze(&mut neu, *kandidat, Stand::Bestaetigt { teil: None })?;
                neu.kandidaten.eintraege.get_mut(kandidat).unwrap().ziel = Some(ziel);
                (text, None)
            }
            Self::Verwerfen { kandidat, grund } => {
                let e = offen(alt, *kandidat)?;
                if !grund_gueltig(grund) {
                    return Err("Bitte kurz angeben, warum der Kandidat entfällt.".into());
                }
                let grund = grund.trim().to_owned();
                let text = format!("{} verworfen · {grund}", e.kennung());
                setze(&mut neu, *kandidat, Stand::Verworfen { grund })?;
                (text, None)
            }
            Self::Oeffnen { kandidat } => {
                let e = eintrag(alt, *kandidat)?;
                if e.stand == Stand::Offen {
                    return Err(format!("{} ist bereits offen.", e.kennung()));
                }
                if let Stand::Bestaetigt { teil: Some(t) } = &e.stand {
                    if vorhanden(&alt.tragwerk, *t) {
                        return Err(format!(
                            "{} gehört noch zu {}. Zuerst das Bauteil entfernen.",
                            e.kennung(),
                            t.kennung()
                        ));
                    }
                }
                if e.ziel.as_ref().is_some_and(|z| z.vorhanden(alt)) {
                    return Err("Zuerst die verknüpften Fachobjekte entfernen.".into());
                }
                setze(&mut neu, *kandidat, Stand::Offen)?;
                neu.kandidaten.eintraege.get_mut(kandidat).unwrap().ziel = None;
                (format!("{} wieder offen", e.kennung()), None)
            }
        };
        neu.kandidaten.pruefe(&neu.scans)?;
        Ok((neu, text, teil))
    }
    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> Result<String> {
        let (book, text, teil) = self.mit_zeichnung(&p.book, Some(&p.doc))?;
        if matches!(self, Self::Uebernehmen { .. }) {
            p.try_commit_all(p.doc.clone(), book, false)?;
        } else {
            p.install_ready(p.doc.clone(), book, false);
        }
        if teil.is_some() {
            p.sel = None;
            p.decke.gewaehlt = None;
            p.stuetze.gewaehlt = teil;
        }
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
fn eintrag(b: &Book, id: u32) -> Result<&Eintrag> {
    b.kandidaten
        .eintraege
        .get(&id)
        .ok_or_else(|| format!("Scankandidat K-{id:02} gibt es nicht."))
}
fn offen(b: &Book, id: u32) -> Result<&Eintrag> {
    let e = eintrag(b, id)?;
    match &e.stand {
        Stand::Offen => Ok(e),
        Stand::Bestaetigt { .. } => Err(format!("{} ist schon bestätigt.", e.kennung())),
        Stand::Verworfen { .. } => Err(format!(
            "{} ist verworfen. Zuerst wieder öffnen.",
            e.kennung()
        )),
    }
}
fn setze(b: &mut Book, id: u32, stand: Stand) -> Result<()> {
    let e = b.kandidaten.eintraege.get_mut(&id);
    e.ok_or_else(|| format!("Scankandidat K-{id:02} gibt es nicht."))?
        .stand = stand;
    Ok(())
}
fn vorhanden(t: &Tragwerk, teil: Teil) -> bool {
    match teil {
        Teil::Stuetze(id) => t.stuetzen.contains_key(&id),
        Teil::Traeger(id) => t.traeger.contains_key(&id),
    }
}
fn vormerken(
    b: &mut Book,
    scan: &str,
    bezug: &Frame,
    toleranz: f64,
    kandidaten: &[Kandidat],
) -> Result<String> {
    let bekannt = |r: &super::super::Record| r.reference.hash == scan && r.frame == *bezug;
    if !b.scans.0.iter().any(bekannt) {
        return Err(
            "Zuerst diesen Scan mit seiner Lage als Bezug A ins Projekt übernehmen.".into(),
        );
    }
    let mut id = b
        .kandidaten
        .eintraege
        .keys()
        .next_back()
        .map_or(1, |k| k + 1);
    let (mut neu, mut doppelt) = (0, 0);
    for k in kandidaten {
        k.pruefe()?;
        if b.kandidaten
            .zum_scan(scan)
            .any(|e| dieselben_punkte(&e.kandidat, k))
        {
            doppelt += 1;
            continue;
        }
        let e = Eintrag {
            id,
            scan: scan.into(),
            bezug: bezug.clone(),
            toleranz,
            kandidat: k.clone(),
            stand: Stand::Offen,
            ziel: None,
        };
        b.kandidaten.eintraege.insert(id, e);
        id += 1;
        neu += 1;
    }
    match (neu, doppelt) {
        (0, 0) => Err("Keine Kandidaten zum Vormerken.".into()),
        (0, _) => Err("Diese Kandidaten sind schon im Projekt.".into()),
        (n, 0) => Ok(format!("{n} Scankandidaten vorgemerkt")),
        (n, d) => Ok(format!(
            "{n} Scankandidaten vorgemerkt · {d} schon im Projekt"
        )),
    }
}
fn leitung(e: &Eintrag) -> String {
    let mut s = format!("{} als Bestand bestätigt", e.text());
    if e.kandidat.angenommen() > 0. {
        s.push_str(" · verdeckte Abschnitte bleiben Annahme");
    }
    s
}

/// Messkoordinate im Zeichenmaß. Ein übernommener Raum desselben Scans geht
/// vor, weil die Wände dort bereits im Plan liegen.
pub(super) fn im_plan(b: &Book, e: &Eintrag, p: Xyz) -> Result<Xyz> {
    if let Frame::Grid {
        code,
        height,
        placement,
    } = &e.bezug
    {
        let gleich = b
            .coordinates
            .as_ref()
            .is_some_and(|s| &s.crs == code && &s.height == height && &s.placement == placement);
        if !gleich {
            return Err("Der Projektbezug wurde seit der Messung geändert.".into());
        }
    }
    b.stock
        .lage(&e.scan, &e.bezug, b, p)
        .or_else(|| e.bezug.plan(p))
        .ok_or_else(|| {
            "Die Lage des Scans im Plan ist offen. Zuerst einen Raum daraus übernehmen oder den Bezug festlegen.".into()
        })
}
/// Unterkante der Decke, gemessen gegenüber dem aktiven Geschoss. Prüft dabei,
/// dass der gemessene Boden auf der Geschosshöhe liegt.
fn deckenmass(b: &Book, e: &Eintrag, h: &Hoehen) -> Result<f64> {
    let k = &e.kandidat;
    let (Some(boden), Some(decke)) = (k.boden, k.decke) else {
        return Err("Boden und Decke am Bauteil sind nicht gemessen.".into());
    };
    let [x, y, _] = k.anfang();
    let ebene = b.index();
    let dz = im_plan(b, e, [x, y, boden])?[2] - h.z(ebene);
    if dz.abs() > HOEHE + 1e-6 {
        return Err(format!(
            "Der gemessene Boden liegt {:+.0} mm zum aktiven Geschoss versetzt. Geschoss oder Höhenbezug prüfen.",
            dz * 1000.
        ));
    }
    let dz = im_plan(b, e, [x, y, decke])?[2] - h.decke_unten(ebene);
    Ok(if dz.abs() <= HOEHE + 1e-6 { 0. } else { mm(dz) })
}
fn typ_noetig(typ: Option<&str>) -> Result<String> {
    typ.map(str::to_owned)
        .ok_or_else(|| "Der Baustoff ist nicht messbar. Bitte einen Typ auswählen.".into())
}
fn stuetze_anlegen(b: &mut Book, e: &Eintrag, typ: Option<&str>) -> Result<(String, Option<Teil>)> {
    let typ = typ_noetig(typ)?;
    let h = Hoehen::aus(b);
    let versatz = deckenmass(b, e, &h)?;
    let k = &e.kandidat;
    let p = k.anfang();
    let a = im_plan(b, e, p)?;
    // Im Plan zeigt Y nach unten. Die Drehung folgt deshalb aus zwei Punkten.
    let r = im_plan(b, e, [p[0] + k.richtung[0], p[1] + k.richtung[1], p[2]])?;
    let drehung = match &k.querschnitt {
        Querschnitt::Rechteck { .. } => (r[1] - a[1]).atan2(r[0] - a[0]).to_degrees(),
        Querschnitt::Rund { .. } => 0.,
    };
    let id = b.tragwerk.naechste_stuetze();
    let teil = Teil::Stuetze(id);
    let mut schritte = vec![
        Auftrag::Stuetzen {
            ebene: b.index(),
            typ,
            punkte: vec![Pt::new(a[0], a[1])],
            drehung,
        },
        Auftrag::Querschnitt {
            teil,
            querschnitt: bauquerschnitt(k),
        },
    ];
    let mut text = format!(
        "{} aus {} angelegt · {} gemessen",
        teil.kennung(),
        e.kennung(),
        bauquerschnitt(k).text()
    );
    if versatz != 0. {
        let mut oben = Kante::DECKE;
        oben.versatz = versatz;
        text.push_str(&format!(" · Oberkante {}", oben.text()));
        schritte.push(Auftrag::Hoehe {
            stuetze: id,
            unten: Kante::GESCHOSS,
            oben,
        });
    }
    tragwerk(b, &h, &schritte)?;
    annahme(&mut text, k);
    Ok((text, Some(teil)))
}
fn traeger_anlegen(b: &mut Book, e: &Eintrag, typ: Option<&str>) -> Result<(String, Option<Teil>)> {
    let typ = typ_noetig(typ)?;
    let h = Hoehen::aus(b);
    let versatz = deckenmass(b, e, &h)?;
    if versatz > 0. {
        return Err(format!(
            "Die gemessene Decke liegt {:.0} mm über der lichten Höhe des Geschosses. Geschosshöhe prüfen.",
            versatz * 1000.
        ));
    }
    let k = &e.kandidat;
    let ebene = b.index();
    let [von, bis] = [k.anfang(), k.ende()].map(|p| im_plan(b, e, p));
    // Ein Ende auf einer Stütze wird mit ihr verbunden, wenn der Unterschied
    // innerhalb der Messgenauigkeit liegt.
    let ende = |[x, y, _]: Xyz| {
        let p = Pt::new(x, y);
        b.tragwerk.stuetze_an(ebene, p, HOEHE).map_or(p, |s| s.fuss)
    };
    let (von, bis) = (ende(von?), ende(bis?));
    let id = b.tragwerk.naechster_traeger();
    let teil = Teil::Traeger(id);
    let schritte = [
        Auftrag::Traeger {
            ebene,
            typ,
            a: von,
            b: bis,
            unter_decke: -versatz,
        },
        Auftrag::Querschnitt {
            teil,
            querschnitt: bauquerschnitt(k),
        },
    ];
    let mut text = format!(
        "{} aus {} angelegt · {} gemessen",
        teil.kennung(),
        e.kennung(),
        bauquerschnitt(k).text()
    );
    tragwerk(b, &h, &schritte)?;
    annahme(&mut text, k);
    Ok((text, Some(teil)))
}
fn annahme(text: &mut String, k: &Kandidat) {
    if k.angenommen() > 0. {
        text.push_str(&format!(
            " · {} verdeckt und angenommen",
            meter(k.angenommen())
        ));
    }
}
/// Dieselben Aufträge, die Werkzeug und Eigenschaften senden.
fn tragwerk(b: &mut Book, h: &Hoehen, schritte: &[Auftrag]) -> Result<()> {
    for s in schritte {
        b.tragwerk = s.anwenden(&b.tragwerk, h)?.0;
    }
    Ok(())
}
