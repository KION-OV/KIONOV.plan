//! REG-02 · Rückhaltung mit begrenztem Ablauf.
//!
//! Jede Zeile der Regenreihe ist ein Blockregen: Die Regenspende bleibt über
//! ihre Dauer gleich, der Drosselabfluss auch. Daraus folgen je Dauer das
//! erforderliche Volumen und, mit einem vorhandenen Speicher, die Bilanz aus
//! Zulauf, Ablauf, Speicher und Überlauf. Maßgebend ist die Dauer mit dem
//! größten Volumen.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `rueck-flaeche` | abflusswirksame Fläche der Fallrohre und weitere Flächen |
//! | `rueck-dauer-NNN` | erforderliches Volumen für eine Regendauer |
//! | `rueck-bilanz-NNN` | Zulauf = Ablauf + Speicher + Überlauf |
//! | `rueck-volumen` | größtes Volumen der Reihe, Vergleich mit dem Speicher |
//! | `rueck-entleerung` | Volumen durch Drosselabfluss |
use super::netz::ermitteln;
use super::rechenstand::{self, meldung, modell};
use super::*;
use crate::detail::Book;
use crate::kern::Doc;
use crate::rechnung::{Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte};
use crate::trinkwasser::block::{
    feld, meldungen, merke_angaben, merke_posten, ordne, pflicht, rechne, vor, Block, Form,
    Kennfeld, Meldung, Stufe,
};
use crate::trinkwasser::inhalt::kurz;

mod fachauftrag; // KI-10
pub(crate) use fachauftrag::FACHAUFTRAG;

const REGEL: (&str, &str) = (
    "KIONOV.plan Rückhaltung · Blockregen und gleichbleibender Drosselabfluss",
    "kionov.rueckhaltung.v1",
);
const FLAECHE: (&str, u32) = ("Angeschlossene abflusswirksame Fläche", 1);
const DAUERSTUFE: (&str, u32) = ("Rückhaltevolumen je Regendauer", 1);
const BILANZ: (&str, u32) = ("Bilanz über Speicher und Überlauf", 1);
const VOLUMEN: (&str, u32) = ("Maßgebendes Rückhaltevolumen", 1);
const ENTLEERUNG: (&str, u32) = ("Entleerung über den Drosselabfluss", 1);

pub(super) const fn eintrag(
    (name, version): (&'static str, u32),
    rechne: crate::rechnung::Rechnung,
) -> Verfahren {
    Verfahren {
        name,
        version,
        rechne,
    }
}
const VERFAHREN: &[Verfahren] = &[
    eintrag(FLAECHE, flaeche),
    eintrag(DAUERSTUFE, dauerstufe),
    eintrag(BILANZ, bilanz),
    eintrag(VOLUMEN, volumen),
    eintrag(ENTLEERUNG, entleerung),
];

pub(super) const ZUSATZ: Kennfeld = feld(
    "zusatz",
    "Weitere abflusswirksame Fläche",
    "m²",
    0.,
    10_000_000.,
);
pub(super) const ZUSCHLAG: Kennfeld = feld("zuschlag", "Zuschlagsfaktor", "1", 0.5, 5.);
pub(super) const LEERZEIT: Kennfeld = feld(
    "entleerung",
    "Zulässige Entleerungszeit",
    "h",
    0.01,
    10_000.,
);
pub(super) const REIHE: &str = "Regenreihe";
pub(super) const REIHENSPALTEN: &[Kennfeld] = &[
    feld("dauer", "Regendauer", "min", 1., 10_080.),
    feld("spende", "Regenspende", "l/(s·ha)", 0.01, 5000.),
];
pub(super) const ORT: (&str, &str) = ("ort", "Ort der Regenreihe");
pub(super) const HAEUFIGKEIT: (&str, &str) = ("haeufigkeit", "Häufigkeit oder Wiederkehrzeit");
pub(super) const FALLROHRE: &str = "Angeschlossene Fallrohre";
/// REG-03: Woher die Versickerung ihre Regenreihe nimmt. Ohne Wahl gilt die
/// eigene.
pub(super) const REIHENWAHL: (&str, &str) = ("reihe", "Herkunft der Regenreihe");
pub(crate) const HERKUNFT: [(&str, &str); 2] = [
    ("eigen", "Eigene Regenreihe"),
    ("rueckhaltung", "Wie bei der Rückhaltung"),
];

pub(crate) const RUECKHALTUNG: Form = Form {
    titel: "Angaben zur Rückhaltung",
    felder: &[
        feld("drossel", "Drosselabfluss", "l/s", 0., 100_000.),
        ZUSCHLAG,
        ZUSATZ,
        feld("speicher", "Vorhandener Speicher", "m³", 0., 1_000_000.),
        LEERZEIT,
    ],
    liste: REIHE,
    spalten: REIHENSPALTEN,
    wahl: &[ORT, HAEUFIGKEIT],
    bezug: FALLROHRE,
};

/// Anlage mit eigener Regenreihe und eigenen Flächen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anlage {
    Rueckhaltung,
    Versickerung, // REG-03
}
impl Anlage {
    pub const ALLE: &'static [Self] = &[Self::Rueckhaltung, Self::Versickerung];
    pub fn name(self) -> &'static str {
        match self {
            Self::Rueckhaltung => "Rückhaltung",
            Self::Versickerung => "Versickerung",
        }
    }
    /// Anfang aller Schritte und Eingaben dieser Anlage.
    pub fn key(self) -> &'static str {
        match self {
            Self::Rueckhaltung => "rueck",
            Self::Versickerung => "sicker",
        }
    }
    pub fn form(self) -> &'static Form {
        match self {
            Self::Rueckhaltung => &RUECKHALTUNG,
            Self::Versickerung => &versickerung::VERSICKERUNG,
        }
    }
    pub fn angaben(self, e: &Entwaesserung) -> &Block {
        match self {
            Self::Rueckhaltung => &e.rueckhaltung,
            Self::Versickerung => &e.versickerung,
        }
    }
    /// Übernimmt die Versickerung die Regenreihe der Rückhaltung?
    pub fn geteilt(self, e: &Entwaesserung) -> bool {
        self == Self::Versickerung && e.versickerung.text(REIHENWAHL.0) == Some(HERKUNFT[1].0)
    }
    /// Angaben, mit denen gerechnet wird. Eine geteilte Regenreihe steht nur
    /// bei der Rückhaltung und kommt samt Ort, Häufigkeit und Quellen dorther.
    pub fn wirksam(self, e: &Entwaesserung) -> Block {
        let mut b = self.angaben(e).clone();
        if self.geteilt(e) {
            b.posten = e.rueckhaltung.posten.clone();
            for key in [ORT.0, HAEUFIGKEIT.0] {
                b.wahl.remove(key);
                if let Some(t) = e.rueckhaltung.text(key) {
                    b.wahl.insert(key.to_string(), t.to_string());
                }
            }
        }
        b
    }
    pub fn vorgang(self, angabe: Block) -> Vorgang {
        match self {
            Self::Rueckhaltung => Vorgang::Rueckhaltung { angabe },
            Self::Versickerung => Vorgang::Versickerung { angabe },
        }
    }
    fn schritte(self, r: &mut Rechenmodell, b: &Block, gruen: &[begruenung::Speicher]) {
        match self {
            Self::Rueckhaltung => rueckhaltung(r, b, gruen),
            Self::Versickerung => versickerung::schritte(r, b),
        }
    }
    /// Überschrift eines Schritts, `None` für Schritte anderer Teile.
    pub fn titel(self, schritt: &str, b: &Block) -> Option<String> {
        let rest = schritt.strip_prefix(self.key())?.strip_prefix('-')?;
        let stufe = |nr: &str| {
            let i: usize = nr.parse().ok()?;
            let p = b.posten.get(i)?;
            Some(format!("{} min", zahl(*p.werte.get("dauer")?, 0)))
        };
        if let Some(nr) = rest.strip_prefix("dauer-") {
            return Some(format!("Regendauer {}", stufe(nr)?));
        }
        if let Some(nr) = rest.strip_prefix("bilanz-") {
            return Some(format!("Bilanz für {}", stufe(nr)?));
        }
        let name = match rest {
            "flaeche" => "Angeschlossene Fläche",
            "volumen" => "Maßgebendes Volumen",
            "entleerung" => "Entleerung",
            "boden" => "Versickerungsrate des Bodens",
            "grundwasser" => "Abstand zum Grundwasser",
            "laenge" => "Maßgebende Rigolenlänge",
            _ => return None,
        };
        Some(name.into())
    }
}

/// Ergebnis einer Anlage mit Befunden.
#[derive(Clone, Debug)]
pub(crate) struct Bilanz {
    pub stand: Rechenstand,
    pub meldungen: Vec<Meldung>,
}
impl Bilanz {
    pub fn wert(&self, bezug: &str) -> Option<f64> {
        self.stand.wert(bezug)
    }
}

/// Rechenmodell der Dachentwässerung. Ohne Dach bleibt es leer.
pub(super) fn basismodell(b: &Book, n: &Netz) -> R<Rechenmodell> {
    if !n.teilflaechen.is_empty() {
        return modell(b, n);
    }
    let index = b.meta.revision.trim();
    Ok(Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: "Regenwasser ohne Dachmodell".into(),
            stand: format!(
                "Planindex {} · Eingaberevision {}",
                if index.is_empty() { "offen" } else { index },
                b.regenwasser.revision
            ),
        }),
        ..Default::default()
    })
}

/// Rechenmodell einer Anlage samt Dachentwässerung, dazu Befunde, die sich
/// schon ohne Rechnung ergeben. Mit unklarer Zuordnung entstehen keine
/// Schritte, sonst wäre die Fläche still zu klein oder doppelt.
#[cfg(test)]
pub(super) fn grundlage(b: &Book, a: Anlage) -> R<(Rechenmodell, Vec<Meldung>)> {
    grundlage_mit(&Doc::default(), b, a)
}
/// Der Grundriss liefert die Flächen der Wintergärten (REG-04).
fn grundlage_mit(d: &Doc, b: &Book, a: Anlage) -> R<(Rechenmodell, Vec<Meldung>)> {
    let e = &b.regenwasser;
    let angaben = &a.wirksam(e);
    let n = ermitteln(b)?;
    let dach = !n.teilflaechen.is_empty();
    let mut r = basismodell(b, &n)?;
    let mut befunde = Vec::new();
    for id in &angaben.bezug {
        let rohr = e.fallrohre.iter().find(|f| f.id == *id);
        let grund = match rohr {
            None => "Ein zugeordnetes Fallrohr fehlt inzwischen. Zuordnung prüfen.".to_string(),
            Some(f) if !dach => format!("{} · Das Dach dazu fehlt.", f.name),
            Some(f) if matches!(f.ziel, Some(Ziel::Dach { .. })) => format!(
                "{} entwässert auf ein tieferes Dach. Dort das letzte Fallrohr zuordnen, sonst zählt die Fläche doppelt.",
                f.name
            ),
            Some(_) => continue,
        };
        befunde.push(Meldung::neu(Stufe::Offen, None, grund));
    }
    let zulaeufe = oberflaeche::zulaeufe(d, b, a, &mut befunde); // LAND-11, REG-04
    if befunde.is_empty() {
        // BIM-23: Retentionsdächer vor der Rückhaltung.
        let (gruen, sonst) = match a {
            Anlage::Rueckhaltung if dach => begruenung::speicher(b, &n, &angaben.bezug)?,
            _ => Default::default(),
        };
        a.schritte(&mut r, angaben, &gruen);
        oberflaeche::eintragen(&mut r, b, a, &zulaeufe);
        for s in &gruen {
            let text = format!(
                "{} · {} m³ Rückhaltung auf dem Dach zählen als vorhandener Speicher. Der Abflussbeiwert dieser Fläche enthält sie nach Eingabe nicht.",
                s.name,
                zahl(s.volumen, 2)
            );
            befunde.push(Meldung::neu(Stufe::Hinweis, None, text));
        }
        befunde.extend(sonst);
    }
    let eigene = a.angaben(e);
    let ungenutzt = !eigene.posten.is_empty()
        || eigene.text(ORT.0).is_some()
        || eigene.text(HAEUFIGKEIT.0).is_some();
    if a.geteilt(e) && ungenutzt {
        let text = "Es gilt die Regenreihe der Rückhaltung. Die eigenen Zeilen, der eigene Ort und die eigene Häufigkeit bleiben ungenutzt.";
        befunde.push(Meldung::neu(Stufe::Hinweis, None, text));
    }
    for &(key, name) in a.form().wahl {
        if key != REIHENWAHL.0 && angaben.text(key).is_none() {
            let text = format!("{name} ist nicht eingetragen.");
            befunde.push(Meldung::neu(Stufe::Offen, None, text));
        }
    }
    // Dasselbe Wasser kann nicht zweimal voll ankommen.
    for &andere in Anlage::ALLE.iter().filter(|x| **x != a) {
        let auch = &andere.angaben(e).bezug;
        for f in &e.fallrohre {
            if angaben.bezug.contains(&f.id) && auch.contains(&f.id) {
                let text = format!(
                    "{} ist auch bei {} zugeordnet. Beide Anlagen rechnen mit der vollen Fläche.",
                    f.name,
                    andere.name()
                );
                befunde.push(Meldung::neu(Stufe::Hinweis, None, text));
            }
        }
    }
    Ok((r, befunde))
}
/// Verfahren der Dachentwässerung und der Anlagen.
pub(super) fn verfahren() -> Vec<Verfahren> {
    let mut alle = rechenstand::VERFAHREN.to_vec();
    alle.extend_from_slice(VERFAHREN);
    alle.extend_from_slice(versickerung::VERFAHREN);
    alle.extend_from_slice(verbund::VERFAHREN);
    alle
}

/// Kurzform für Prüfungen ohne Grundriss.
#[cfg(test)]
pub(crate) fn auswerten(b: &Book, a: Anlage) -> R<Bilanz> {
    auswerten_mit(&Doc::default(), b, a)
}
pub(crate) fn auswerten_mit(d: &Doc, b: &Book, a: Anlage) -> R<Bilanz> {
    let (r, mut befunde) = grundlage_mit(d, b, a)?;
    let stand = rechne(r, &verfahren())?;
    let anfang = format!("{}-", a.key());
    let mut eigene = stand.clone();
    eigene.ergebnisse.retain(|k, _| k.starts_with(&anfang));
    befunde.extend(meldungen(&eigene));
    // Warum die Fläche eines Fallrohrs fehlt, steht im Weg vom Dach her.
    let e = &b.regenwasser;
    let n = ermitteln(b)?;
    for (i, f) in e.fallrohre.iter().enumerate() {
        let fehlt = stand
            .wert(&format!("wirksam-fallrohr/{}.wirksam", f.id))
            .is_none();
        if !a.angaben(e).bezug.contains(&f.id) || !fehlt {
            continue;
        }
        if let Some(grund) = meldung(&stand, &n, i, &f.id) {
            let text = format!("{} · {grund}", f.name);
            befunde.push(Meldung::neu(Stufe::Offen, None, text));
        }
    }
    ordne(&mut befunde);
    Ok(Bilanz {
        stand,
        meldungen: befunde,
    })
}

/// Fläche der Anlage als Schritt `<key>-flaeche`.
pub(super) fn flaechenschritt(r: &mut Rechenmodell, a: Anlage, b: &Block) {
    let key = a.key();
    let mut ein: Vec<String> = b
        .bezug
        .iter()
        .map(|id| format!("wirksam-fallrohr/{id}.wirksam"))
        .collect();
    merke_angaben(r, &mut ein, key, (a.name(), Some(b), a.form()), &["zusatz"]);
    let name = format!("{key}-flaeche");
    r.schritt(&name, FLAECHE, REGEL, ein, &[("wirksam", "m²")]);
}
/// Regenreihe als Eingaben. Ort und Häufigkeit stehen in der Herkunft.
pub(super) fn reihe(r: &mut Rechenmodell, a: Anlage, b: &Block) -> Vec<String> {
    let teil = |key: &str| kurz(b.text(key).unwrap_or("offen"), 36);
    let was = format!("{REIHE} {}, {}", teil(ORT.0), teil(HAEUFIGKEIT.0));
    let mut ein = Vec::new();
    merke_posten(r, &mut ein, a.key(), (was.as_str(), b, a.form()));
    ein
}
/// Eingaben einer Dauerstufe: Fläche, Dauer und Spende.
pub(super) fn stufe(a: Anlage, i: usize) -> Vec<String> {
    let key = a.key();
    vec![
        format!("{key}-flaeche.wirksam"),
        format!("{key}/p{i:03}/dauer"),
        format!("{key}/p{i:03}/spende"),
    ]
}

/// Vorhandener Speicher aus der Eingabe und von Retentionsdächern.
fn vorhanden(w: &Werte) -> R<Option<f64>> {
    let mut summe = w.optional("rueck/speicher", "m³")?;
    for k in w.schluessel().filter(|k| k.starts_with("rueck/gruendach/")) {
        summe = Some(summe.unwrap_or(0.) + w.get(k, "m³")?);
    }
    Ok(summe)
}

fn rueckhaltung(r: &mut Rechenmodell, b: &Block, gruen: &[begruenung::Speicher]) {
    for s in gruen {
        let objekt = format!("{} · {} l/m²", s.name, zahl(s.angabe.wert, 1));
        let e = Eingabe::neu(Art::Kennwert, s.volumen, "m³", &objekt, &s.angabe.quelle.kurz());
        r.eingabe(s.key.clone(), e);
    }
    let dachspeicher = || gruen.iter().map(|s| s.key.clone());
    let a = Anlage::Rueckhaltung;
    let q = (a.name(), Some(b), a.form());
    flaechenschritt(r, a, b);
    let mut alle = reihe(r, a, b);
    for i in 0..b.posten.len() {
        let mut ein = stufe(a, i);
        merke_angaben(r, &mut ein, a.key(), q, &["drossel", "zuschlag"]);
        let name = format!("rueck-dauer-{i:03}");
        r.schritt(&name, DAUERSTUFE, REGEL, ein, &[("erforderlich", "m³")]);
        alle.push(format!("{name}.erforderlich"));
        if b.wert("speicher").is_some() || !gruen.is_empty() {
            let mut ein = stufe(a, i);
            merke_angaben(r, &mut ein, a.key(), q, &["drossel", "speicher"]);
            ein.extend(dachspeicher());
            r.schritt(
                &format!("rueck-bilanz-{i:03}"),
                BILANZ,
                REGEL,
                ein,
                &[
                    ("zulauf", "m³"),
                    ("ablauf", "m³"),
                    ("speicher", "m³"),
                    ("ueberlauf", "m³"),
                ],
            );
        }
    }
    merke_angaben(r, &mut alle, a.key(), q, &["speicher"]);
    alle.extend(dachspeicher());
    r.schritt("rueck-volumen", VOLUMEN, REGEL, alle, &[("volumen", "m³")]);
    let mut ein = vec!["rueck-volumen.volumen".to_string()];
    merke_angaben(r, &mut ein, a.key(), q, &["drossel", "entleerung"]);
    r.schritt(
        "rueck-entleerung",
        ENTLEERUNG,
        REGEL,
        ein,
        &[("dauer", "h")],
    );
}

fn flaeche(w: &Werte) -> R<Ausgabe> {
    let mut summe = 0.;
    let mut leer = 0;
    for k in w.schluessel() {
        let a = w.get(k, "m²")?;
        if a <= 0. && k.starts_with("wirksam-fallrohr/") {
            leer += 1;
        }
        summe += a;
    }
    if summe <= 0. {
        return Err(
            "Keine Fläche angeschlossen. Fallrohre zuordnen oder weitere abflusswirksame Fläche eintragen."
                .into(),
        );
    }
    let mut out = Ausgabe::default();
    out.wert("wirksam", summe);
    if leer > 0 {
        out.warnung("Mindestens ein zugeordnetes Fallrohr hat keine angeschlossene Dachfläche.");
    }
    Ok(out)
}

/// Zulauf in l/s, Dauer in s und Regenspende in l/(s·ha) einer Zeile.
pub(super) fn regen(w: &Werte) -> R<[f64; 3]> {
    let p = vor(w, "/spende")
        .first()
        .cloned()
        .ok_or("Regenspende fehlt.")?;
    let a = vor(w, "-flaeche.wirksam")
        .first()
        .cloned()
        .ok_or("Angeschlossene Fläche fehlt.")?;
    let a = w.get(&format!("{a}-flaeche.wirksam"), "m²")?;
    let spende = w.get(&format!("{p}/spende"), "l/(s·ha)")?;
    let dauer = w.get(&format!("{p}/dauer"), "min")?;
    // 1 ha sind 10 000 m².
    Ok([a * spende / 10_000., dauer * 60., spende])
}

fn dauerstufe(w: &Werte) -> R<Ausgabe> {
    let [zulauf, dauer, _] = regen(w)?;
    let drossel = pflicht(w, "rueck/drossel", "l/s", "Drosselabfluss")?;
    let zuschlag = pflicht(w, "rueck/zuschlag", "1", "Zuschlagsfaktor")?;
    let rest = (zulauf - drossel).max(0.);
    let mut out = Ausgabe::default();
    out.wert("erforderlich", rest * dauer / 1000. * zuschlag)
        .zwischenwert("Zulauf", zulauf, "l/s")
        .zwischenwert("Überschuss", rest, "l/s")
        .zwischenwert("Volumen ohne Zuschlag", rest * dauer / 1000., "m³");
    Ok(out)
}

/// Bei gleichbleibendem Regen füllt sich der Speicher gleichmäßig. Was nach
/// dem Füllen noch über dem Drosselabfluss liegt, läuft über. Der Zuschlag
/// gehört nicht zur Bilanz.
fn bilanz(w: &Werte) -> R<Ausgabe> {
    let [zulauf, dauer, _] = regen(w)?;
    let drossel = pflicht(w, "rueck/drossel", "l/s", "Drosselabfluss")?;
    let vorhanden = vorhanden(w)?.ok_or("Der vorhandene Speicher fehlt.")?;
    let ablauf = zulauf.min(drossel) * dauer / 1000.;
    let rest = (zulauf - drossel).max(0.) * dauer / 1000.;
    let speicher = rest.min(vorhanden);
    let mut out = Ausgabe::default();
    out.wert("zulauf", zulauf * dauer / 1000.)
        .wert("ablauf", ablauf)
        .wert("speicher", speicher)
        .wert("ueberlauf", rest - speicher);
    if rest > vorhanden {
        out.zwischenwert("Überlaufspitze", zulauf - drossel, "l/s");
        let bis = vorhanden * 1000. / (zulauf - drossel) / 60.;
        out.zwischenwert("Zeit bis zum Überlauf", bis, "min");
    }
    Ok(out)
}

/// Größter Wert der Regenreihe. Doppelte Dauern sind ein Fehler, eine mit der
/// Dauer steigende Regenspende und ein Größtwert am Ende eine Warnung.
pub(super) fn groesster(w: &Werte, endung: &str, einheit: &str, out: &mut Ausgabe) -> R<f64> {
    let mut reihe: Vec<[f64; 3]> = Vec::new();
    for s in vor(w, endung) {
        let (key, nr) = s
            .split_once("-dauer-")
            .ok_or("Bezug auf die Regenreihe fehlt.")?;
        reihe.push([
            w.get(&format!("{key}/p{nr}/dauer"), "min")?,
            w.get(&format!("{key}/p{nr}/spende"), "l/(s·ha)")?,
            w.get(&format!("{s}{endung}"), einheit)?,
        ]);
    }
    if reihe.is_empty() {
        return Err("Regenreihe fehlt. Regendauern und Regenspenden mit Quelle eintragen.".into());
    }
    reihe.sort_by(|a, b| a[0].total_cmp(&b[0]));
    for x in reihe.windows(2) {
        let (a, b) = (x[0], x[1]);
        if a[0] == b[0] {
            return Err(format!(
                "Regendauer {} min steht mehrfach in der Regenreihe.",
                zahl(a[0], 0)
            ));
        }
        if b[1] > a[1] {
            out.warnung(format!(
                "Regenspende für {} min ist größer als für {} min. Regenreihe prüfen.",
                zahl(b[0], 0),
                zahl(a[0], 0)
            ));
        }
    }
    let mut max = 0;
    for i in 1..reihe.len() {
        if reihe[i][2] > reihe[max][2] {
            max = i;
        }
    }
    let [dauer, spende, wert] = reihe[max];
    if wert > 0. {
        out.zwischenwert("Maßgebende Regendauer", dauer, "min")
            .zwischenwert("Maßgebende Regenspende", spende, "l/(s·ha)");
        if max + 1 == reihe.len() {
            out.warnung(format!(
                "Der größte Wert liegt bei der längsten eingetragenen Regendauer von {} min. Längere Regendauern ergänzen.",
                zahl(dauer, 0)
            ));
        }
    }
    Ok(wert)
}

fn volumen(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let v = groesster(w, ".erforderlich", "m³", &mut out)?;
    out.wert("volumen", v);
    if let Some(da) = vorhanden(w)? {
        if da < v - 1e-9 {
            out.warnung(format!(
                "Vorhandener Speicher mit {} m³ ist zu klein. Erforderlich sind {} m³.",
                zahl(da, 2),
                zahl(v, 2)
            ));
        }
    }
    Ok(out)
}

fn entleerung(w: &Werte) -> R<Ausgabe> {
    let v = w.get("rueck-volumen.volumen", "m³")?;
    let drossel = pflicht(w, "rueck/drossel", "l/s", "Drosselabfluss")?;
    if drossel <= 0. {
        return Err("Ohne Drosselabfluss entleert sich der Speicher nicht.".into());
    }
    let mut out = Ausgabe::default();
    leerzeit(w, "rueck", v * 1000. / drossel / 3600., &mut out)?;
    Ok(out)
}
/// Entleerungszeit in h mit Vergleich, falls eine Grenze eingetragen ist.
pub(super) fn leerzeit(w: &Werte, key: &str, h: f64, out: &mut Ausgabe) -> R<()> {
    out.wert("dauer", h);
    if let Some(max) = w.optional(&format!("{key}/entleerung"), "h")? {
        if h > max + 1e-9 {
            out.warnung(format!(
                "Entleerung dauert {} h. Zulässig sind nach Eingabe {} h.",
                zahl(h, 1),
                zahl(max, 1)
            ));
        }
    }
    Ok(())
}

/// Bericht für das Ausgabepaket. Leer, solange nichts eingetragen ist.
#[cfg(test)]
pub(crate) fn dateien(b: &Book) -> crate::ausgabe::Files {
    dateien_mit(&Doc::default(), b)
}
pub(crate) fn dateien_mit(d: &Doc, b: &Book) -> crate::ausgabe::Files {
    let mut t = verbund::bericht(d, b);
    for &a in Anlage::ALLE {
        let angaben = a.wirksam(&b.regenwasser);
        if angaben.is_empty() {
            continue;
        }
        t += &format!("{}\n", a.name());
        if a.geteilt(&b.regenwasser) {
            t += "Regenreihe: wie bei der Rückhaltung\n";
        }
        for (key, name) in a.form().wahl {
            if *key == REIHENWAHL.0 {
                continue;
            }
            let wert = angaben.text(key).unwrap_or("offen");
            t += &format!("{name}: {wert}\n");
        }
        match auswerten_mit(d, b, a) {
            Ok(x) => {
                let text = crate::trinkwasser::nachweis::text(Some(&x.stand), &x.meldungen);
                t += &text;
            }
            Err(e) => t += &format!("Noch kein Ergebnis. {e}\n"),
        }
        t.push('\n');
    }
    if t.is_empty() {
        return vec![];
    }
    let kopf = format!(
        "Regenwasser · {} · Planindex {} · Eingaben r{}\n\n",
        b.meta.project, b.meta.revision, b.regenwasser.revision
    );
    let fuss = "Vorbemessung mit eingetragenen Kennwerten. Keine fachliche Freigabe und kein Nachweis nach einer bestimmten Norm.\n";
    vec![("Regenwasser.txt".into(), (kopf + &t + fuss).into_bytes())]
}
