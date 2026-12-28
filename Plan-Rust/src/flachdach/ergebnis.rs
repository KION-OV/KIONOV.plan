//! Auswertung eines Flachdachs: Höhe gegen die Attika, Notwege je Teilfläche,
//! Rechenweg, Befunde und Bericht.
use super::anstau::{wasser, Becken};
use super::*;
use crate::baukoerper::dach::Ebene;
use crate::trinkwasser::block::{ordne, Meldung, Stufe};

#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub name: String,
    /// Namen der Abläufe in der Reihenfolge des Dachs.
    pub ablaeufe: Vec<String>,
    pub stand: Arc<Stand>,
    /// Mengen ohne die Öffnungen der Dacheinbauten.
    pub netto: luecken::Netto,
    /// Anschlusshöhe am höchsten Punkt des Dachrands in Metern: Oberkante
    /// Attika über Oberkante Belag. `None` ohne Attika.
    pub anschluss: Option<f64>,
    /// Dieselbe Höhe über der Abdichtung.
    pub ueber_abdichtung: Option<f64>,
    pub meldungen: Vec<Meldung>,
}
impl Ergebnis {
    pub fn offen(&self) -> usize {
        self.meldungen.iter().filter(|m| m.stufe == Stufe::Offen).count()
    }
    /// Größter Anstau am Ablauf und das ganze Wasser bis zum Überlaufen.
    /// `None`, solange eine Teilfläche keinen Notweg hat.
    pub fn anstau(&self) -> Option<(f64, f64)> {
        let s = &self.stand.stau;
        if s.gebiete.iter().any(|g| g.spiegel.is_none()) {
            return None;
        }
        Some((s.becken.iter().map(|b| b.anstau).fold(0., f64::max), s.becken.iter().map(|b| b.volumen).sum()))
    }
    pub fn becken_name(&self, b: &Becken) -> String {
        b.gebiete.iter().map(|&i| self.ablaeufe[i].as_str()).collect::<Vec<_>>().join(" und ")
    }
}

pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    // Rechenreste sollen nicht als „−0,00“ erscheinen.
    let null = 0.5 * 10f64.powi(-(stellen as i32));
    format!("{:.stellen$}", if v.abs() < null { 0. } else { v }).replace('.', ",").replace('-', "−")
}
/// Meter als ganze Millimeter.
pub(super) fn mm(v: f64) -> String {
    zahl(v * 1000., 0)
}
/// Gefälle ohne überflüssige Nullen.
pub(super) fn prozent(v: f64) -> String {
    let t = zahl(v, 2);
    let t = t.trim_end_matches('0').trim_end_matches(',');
    format!("{t} %")
}

/// Der Überlauf liegt mit seiner ganzen Breite an einer geraden Attika.
fn passt_an_kante(k: &Keil, w: &Notweg, aussen: Pt) -> bool {
    let laengs = Pt::new(-aussen.y, aussen.x) * (w.breite / 2000.);
    [w.ort + laengs, w.ort - laengs].into_iter().all(|p| {
        k.rand.iter().any(|&(_, a, b)| {
            let u = (b - a) * (1. / a.dist(b));
            (u.y - aussen.x).abs() < 1e-3 && (u.x + aussen.y).abs() < 1e-3 && crate::baukoerper::dach::werkzeug::abstand(p, a, b) < 0.05
        })
    })
}

pub(crate) fn auswerten(b: &Book, g: &Flachdach) -> R<Ergebnis> {
    let d = dach(b, &g.dach)?;
    let stand = super::stand(d, g)?;
    let (k, s) = (&stand.keil, &stand.stau);
    let ablaeufe: Vec<String> = d.ablaeufe.iter().map(|a| a.name.clone()).collect();
    let mut m: Vec<Meldung> = Vec::new();
    let mut melde = |stufe: Stufe, text: String| m.push(Meldung::neu(stufe, None, text));

    let attika = d.attika_oben();
    let ueber_abdichtung = attika.map(|a| a - k.abdichtung(k.am_rand));
    let anschluss = attika.map(|a| a - k.unten() - k.am_rand - k.deckung());
    match anschluss {
        Some(h) => {
            let min = g.angaben.wert("anschluss");
            if min.is_none() {
                melde(Stufe::Offen, "Mindestanschlusshöhe fehlt.".into());
            }
            if h < -1e-6 {
                melde(Stufe::Warnung, format!("Der Aufbau überragt die Attika am höchsten Randpunkt um {} mm.", mm(-h)));
            } else if let Some(min) = min.filter(|x| h * 1000. < x - 1e-3) {
                melde(
                    Stufe::Warnung,
                    format!("Am höchsten Randpunkt bleiben {} mm Anschlusshöhe über dem Belag. Nötig sind nach Eingabe {} mm.", mm(h), zahl(min, 0)),
                );
            }
        }
        None => melde(
            Stufe::Hinweis,
            "Das Dach hat keine Attika. Das Notwasser läuft über den Rand ab, der Randabschluss mit wechselnder Dicke ist noch zu planen.".into(),
        ),
    }
    if !k.stau.is_empty() && attika.is_some() {
        let l: f64 = k.stau.iter().map(|(a, b)| a.dist(*b)).sum();
        melde(
            Stufe::Warnung,
            format!("Das Gefälle läuft auf {} m gegen die Attika. Dort bleibt Wasser stehen, bis ein weiterer Ablauf gesetzt ist.", zahl(l, 2)),
        );
    }

    // Jeder Notweg für sich.
    for (w, lage) in g.notwege.iter().zip(&s.wege) {
        let n = &w.name;
        if let Some(f) = &lage.fehler {
            melde(Stufe::Warnung, f.clone());
            continue;
        }
        for (key, was) in [("leistung", "Abflussleistung"), ("druckhoehe", "Druckhöhe")] {
            if w.angaben.wert(key).is_none() {
                melde(Stufe::Offen, format!("{n} · {was} fehlt."));
            }
        }
        if w.art == Wegart::Ueberlauf {
            if !passt_an_kante(k, w, lage.aussen) {
                melde(Stufe::Warnung, format!("{n} reicht über das Ende der geraden Attika hinaus."));
            }
            let oben = k.abdichtung(lage.spiegel) + w.hoehe / 1000.;
            if attika.is_some_and(|a| oben > a + 1e-6) {
                melde(Stufe::Warnung, format!("{n} ragt über die Oberkante der Attika."));
            }
            if w.angaben.wert("druckhoehe").is_some_and(|h| h > w.hoehe + 1e-6) {
                melde(Stufe::Warnung, format!("{n} · Die Druckhöhe ist größer als die Öffnung hoch ist. Leistung und Maß prüfen."));
            }
        }
    }
    // Jede Teilfläche braucht einen Weg nach draußen.
    for (i, x) in s.gebiete.iter().enumerate() {
        let n = &ablaeufe[i];
        match (x.eigen, x.nachbar) {
            (None, None) => melde(Stufe::Warnung, format!("Teilfläche {n} hat keinen Notweg.")),
            (None, Some(j)) => melde(
                Stufe::Warnung,
                format!("Teilfläche {n} hat keinen eigenen Notweg. Das Wasser läuft erst über die Hochlinie zu {}.", ablaeufe[j]),
            ),
            (Some(_), Some(j)) => {
                melde(Stufe::Hinweis, format!("Teilfläche {n} läuft über die Hochlinie zu {} ab, bevor der eigene Notweg wirkt.", ablaeufe[j]))
            }
            (Some(_), None) => {}
        }
    }
    let mit_wegen = s.wege.iter().any(|w| w.fehler.is_none());
    if mit_wegen && g.angaben.wert("spende").is_none() {
        melde(Stufe::Offen, "Regenspende für den Notweg fehlt.".into());
    }
    for x in &s.becken {
        let teile = x.gebiete.iter().map(|&i| ablaeufe[i].as_str()).collect::<Vec<_>>().join(" und ");
        if attika.is_some_and(|a| k.abdichtung(x.spiegel) > a + 1e-6) {
            melde(Stufe::Warnung, format!("{teile} · Das Wasser läuft über die Attika, bevor der Notweg wirkt."));
        } else if attika.zip(x.betrieb).is_some_and(|(a, h)| k.abdichtung(k.kleinste + h) > a + 1e-6) {
            melde(Stufe::Warnung, format!("{teile} · Mit der Druckhöhe steigt das Wasser über die Attika."));
        }
        if let (Some(q), Some(l)) = (x.bedarf, x.leistung) {
            if l < q - 1e-9 {
                melde(
                    Stufe::Warnung,
                    format!("{teile} · Die Notwege leiten {} l/s ab. Nötig sind {} l/s.", zahl(l, 2), zahl(q, 2)),
                );
            }
        }
    }

    // Andere Fachbereiche lesen noch die gleichmäßig dicke Dachfläche.
    let gruen = b.volumes.fit.as_ref().is_some_and(|f| f.gruendaecher.iter().any(|x| x.dach == d.id));
    let solar = b.solar.felder.iter().any(|x| x.angabe.dach == d.id);
    let wer: Vec<&str> = [(gruen, "Gründach"), (solar, "Solaranlage")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    if !wer.is_empty() {
        melde(
            Stufe::Hinweis,
            format!("{} auf diesem Dach: Höhen und Aufbau folgen der Gefälledämmung noch nicht. Anschlusshöhe dort gesondert prüfen.", wer.join(" und ")),
        );
    }
    ordne(&mut m);
    let netto = luecken::netto(k, &luecken::ringe(b, d));
    Ok(Ergebnis { name: d.name.clone(), ablaeufe, anschluss, ueber_abdichtung, meldungen: m, netto, stand })
}

/// Zusatz zum Bericht einer Dachänderung, wenn danach etwas Neues nicht passt.
pub(crate) fn pruefhinweis(alt: &Book, neu: &Book) -> String {
    let mut s = String::new();
    for g in &neu.flachdach.daecher {
        let warnungen = |b: &Book| -> Vec<String> {
            match finden(b, &g.dach).map(|g| auswerten(b, g)) {
                Some(Ok(e)) => e.meldungen.into_iter().filter(|m| m.stufe == Stufe::Warnung).map(|m| m.text).collect(),
                Some(Err(f)) => vec![f],
                None => Vec::new(),
            }
        };
        let vorher = warnungen(alt);
        if let Some(t) = warnungen(neu).into_iter().find(|t| !vorher.contains(t)) {
            s += &format!(" · Flachdachgefälle prüfen: {t}");
        }
    }
    s
}

/// Anstau eines zusammenhängenden Wasserbeckens. Das ist die Übergabe an
/// Tragwerk und Regenwasser. Eine Last rechnet erst der Empfänger daraus.
#[derive(Clone, Debug)]
#[allow(dead_code)] // Übergabe: Lage und Kennungen liest erst der Empfänger.
pub(crate) struct Anstau {
    /// Kennungen und Namen der Abläufe unter dem Wasserspiegel.
    pub ablaeufe: Vec<(String, String)>,
    /// Grundfläche in m², deren Wasser über die Notwege dieses Beckens abläuft.
    pub grund: f64,
    /// Wassertiefe am Ablauf bis zum Überlaufen in Metern.
    pub tiefe: f64,
    /// Wassertiefe am Ablauf, während die Notwege arbeiten. `None`, solange
    /// Regenspende, Leistung oder Druckhöhe fehlen oder die Leistung nicht reicht.
    pub betrieb: Option<f64>,
    /// Benetzte Fläche in m² und Wassermenge in m³ bis zum Überlaufen.
    pub wasserflaeche: f64,
    pub volumen: f64,
    /// Konvexe Ringe mit der Wassertiefe in Metern als Ebene.
    pub flaechen: Vec<(Vec<Pt>, Ebene)>,
}
/// Anstau eines Dachs. Fehler ohne Gefälleangabe oder solange eine Teilfläche
/// keinen Notweg hat.
pub(crate) fn anstau(b: &Book, id: &str) -> R<Vec<Anstau>> {
    let d = dach(b, id)?;
    let g = finden(b, id).ok_or_else(|| format!("{} hat keine Angabe zum Flachdachgefälle.", d.name))?;
    let s = super::stand(d, g)?;
    if let Some(i) = s.stau.gebiete.iter().position(|x| x.spiegel.is_none()) {
        return Err(format!("Teilfläche {} hat keinen Notweg.", d.ablaeufe[i].name));
    }
    let eintrag = |x: &Becken| Anstau {
        ablaeufe: x.gebiete.iter().map(|&i| (d.ablaeufe[i].id.clone(), d.ablaeufe[i].name.clone())).collect(),
        grund: x.grund,
        tiefe: x.anstau,
        betrieb: x.betrieb,
        wasserflaeche: x.wasserflaeche,
        volumen: x.volumen,
        flaechen: wasser(&s.keil, x),
    };
    Ok(s.stau.becken.iter().map(eintrag).collect())
}
/// Lesbare Übergabe für die Tragangaben. Leer ohne Gefälleangaben.
pub(crate) fn anstautexte(b: &Book) -> Vec<String> {
    let mut out = Vec::new();
    for g in &b.flachdach.daecher {
        let Ok(d) = dach(b, &g.dach) else { continue };
        match anstau(b, &g.dach) {
            Err(e) => out.push(format!("{} · Anstau offen: {e}", d.name)),
            Ok(liste) => out.extend(liste.iter().map(|x| {
                let namen: Vec<&str> = x.ablaeufe.iter().map(|a| a.1.as_str()).collect();
                format!(
                    "{} · {} · Regenwasser bei verschlossenen Abläufen bis {} mm tief, {} m³ auf {} m² · im Betrieb {}",
                    d.name,
                    namen.join(" und "),
                    mm(x.tiefe),
                    zahl(x.volumen, 2),
                    zahl(x.wasserflaeche, 2),
                    x.betrieb.map_or("offen".into(), |h| format!("{} mm", mm(h)))
                )
            })),
        }
    }
    out
}

/// Rechenweg eines Beckens, je Zeile ein Schritt.
pub(crate) fn rechenweg(e: &Ergebnis, g: &Flachdach, b: &Becken) -> Vec<String> {
    let (k, s) = (&e.stand.keil, &e.stand.stau);
    let tief = mm(k.kleinste);
    let mut out = Vec::new();
    out.push(match b.notweg.map(|i| (&g.notwege[i], &s.wege[i])) {
        Some((w, lage)) => format!(
            "Anstau am Ablauf = {} Dämmung am {} + {} über Abdichtung − {tief} am Ablauf = {} mm",
            mm(lage.spiegel - w.ueber / 1000.),
            w.name,
            zahl(w.ueber, 0),
            mm(b.anstau)
        ),
        None => {
            let ueber = b.gebiete.iter().find_map(|&i| s.gebiete[i].nachbar);
            let wo = ueber.map_or("tiefsten Dachrand".to_string(), |j| format!("Hochlinie zu {}", e.ablaeufe[j]));
            format!("Anstau am Ablauf = {} Dämmung am Überlaufpunkt ({wo}) − {tief} am Ablauf = {} mm", mm(b.spiegel), mm(b.anstau))
        }
    });
    let mittel = if b.wasserflaeche > 0. { b.volumen / b.wasserflaeche } else { 0. };
    out.push(format!(
        "Wassermenge = {} m² benetzte Fläche × {} mm mittlere Tiefe = {} m³",
        zahl(b.wasserflaeche, 2),
        zahl(mittel * 1000., 1),
        zahl(b.volumen, 3)
    ));
    if let (Some(q), Some(r)) = (b.bedarf, g.angaben.wert("spende")) {
        out.push(format!("Regenwasser = {} l/(s·ha) × {} m² ÷ 10 000 = {} l/s", zahl(r, 1), zahl(b.grund, 2), zahl(q, 2)));
    }
    if let Some(l) = b.leistung {
        out.push(format!("Abflussleistung der Notwege = {} l/s", zahl(l, 2)));
    }
    if let Some(h) = b.betrieb {
        out.push(format!(
            "Anstau im Betrieb = {} + {} Druckhöhe = {} mm am Ablauf",
            mm(b.anstau),
            mm(h - b.anstau),
            mm(h)
        ));
    }
    out
}

/// Bericht für das Ausgabepaket. Leer ohne Gefälleangaben.
pub(crate) fn dateien(b: &Book) -> crate::ausgabe::Files {
    use crate::trinkwasser::block::auftrag::{eintraege, Namen};
    if b.flachdach.is_empty() {
        return vec![];
    }
    let mut t = format!("Flachdachgefälle und Notentwässerung · {} · Planindex {}\n\n", b.meta.project, b.meta.revision);
    for g in &b.flachdach.daecher {
        match auswerten(b, g) {
            Ok(e) => t += &bericht(&e, g),
            Err(e) => t += &format!("Noch kein Ergebnis. {e}\n"),
        }
        let namen = Namen::default();
        let wege = g.notwege.iter().flat_map(|w| eintraege(&w.angaben, &WEG, &namen, &w.name));
        for (_, titel, text) in wege.chain(eintraege(&g.angaben, &DACH, &namen, "Flachdach")) {
            t += &format!("{titel} · {text}\n");
        }
        t.push('\n');
    }
    t += "Annahme für den Anstau: Alle Abläufe sind verschlossen, Kies wird nicht abgezogen. Keine fachliche Freigabe, kein Nachweis der Tragfähigkeit.\n";
    vec![("Flachdachgefaelle.txt".into(), t.into_bytes())]
}

fn bericht(e: &Ergebnis, g: &Flachdach) -> String {
    let k = &e.stand.keil;
    let mut s = format!(
        "{} · {} m² · Gefälle {} · {} {} bis {} mm, im Mittel {} mm · {} m³\n",
        e.name,
        zahl(e.netto.grund, 2),
        prozent(g.gefaelle),
        k.daemmung,
        mm(k.kleinste),
        mm(k.groesste),
        zahl(e.netto.mittlere() * 1000., 1),
        zahl(e.netto.volumen, 3)
    );
    for (i, n) in e.ablaeufe.iter().enumerate() {
        s += &format!("Teilfläche {n} · {} m²\n", zahl(e.stand.stau.gebiete[i].grund, 2));
    }
    if let (Some(a), Some(u)) = (e.anschluss, e.ueber_abdichtung) {
        s += &format!("Anschlusshöhe am höchsten Randpunkt · {} mm über Belag · {} mm über Abdichtung\n", mm(a), mm(u));
    }
    for w in &g.notwege {
        s += &format!("{} · {}\n", w.name, ansicht::wegtext(w));
    }
    for b in &e.stand.stau.becken {
        s += &format!("Anstau {}\n", e.becken_name(b));
        for z in rechenweg(e, g, b) {
            s += &format!("  {z}\n");
        }
    }
    for x in &e.meldungen {
        s += &format!("{} · {}\n", x.stufe.name(), x.text);
    }
    s
}
