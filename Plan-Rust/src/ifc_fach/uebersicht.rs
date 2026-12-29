//! IFC-10 · Was aus jeder Eigenschaft der Quelldatei geworden ist. Die
//! Übersicht folgt dem heutigen Stand: Ändert jemand ein Maß, gelten Mengen
//! und Profilangaben der Datei nicht mehr.
use super::*;
use crate::ifc_schema::Schema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stand {
    Uebernommen,
    Extern,
    Offen,
    Verloren,
}
impl Stand {
    pub const ALLE: [Self; 4] = [Self::Uebernommen, Self::Extern, Self::Offen, Self::Verloren];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Uebernommen => "übernommen",
            Self::Extern => "extern geführt",
            Self::Offen => "offen",
            Self::Verloren => "verloren",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Angabe {
    pub eigenschaft: String,
    pub wert: String,
    pub stand: Stand,
    pub grund: String,
}
/// Eine Gruppe der Übersicht: ein übernommenes oder offenes Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub guid: String,
    pub titel: String,
    /// Exportschlüssel, bei offenen Bauteilen leer.
    pub schluessel: String,
    pub angaben: Vec<Angabe>,
}
impl Teil {
    pub fn anzahl(&self, s: Stand) -> usize {
        self.angaben.iter().filter(|a| a.stand == s).count()
    }
}

#[derive(Default)]
struct Liste(Vec<Angabe>);
impl Liste {
    fn neu(&mut self, stand: Stand, eigenschaft: impl Into<String>, wert: impl Into<String>, grund: impl Into<String>) {
        self.0.push(Angabe { eigenschaft: eigenschaft.into(), wert: wert.into(), stand, grund: grund.into() });
    }
    fn ja(&mut self, eigenschaft: &str, wert: impl Into<String>) {
        self.neu(Stand::Uebernommen, eigenschaft, wert, "");
    }
    fn aussen(&mut self, eigenschaft: &str, wert: &Option<String>) {
        if let Some(w) = wert.as_ref().filter(|w| !w.is_empty()) {
            self.neu(Stand::Extern, eigenschaft, w, "");
        }
    }
    /// Extern geführter Inhalt. Fehlt ihm ein Schema, steht das dabei.
    fn inhalt(&mut self, gilt: bool, eigenschaft: String, wert: String, inhalt: &Ausschnitt, sonst: &str) {
        if !gilt {
            return self.neu(Stand::Verloren, eigenschaft, wert, sonst);
        }
        let fehlt: Vec<&str> = Schema::ALLE.into_iter().filter(|s| !inhalt.passt(s.kennung())).map(Schema::titel).collect();
        match fehlt.as_slice() {
            [] => self.neu(Stand::Extern, eigenschaft, wert, ""),
            f if f.len() == Schema::ALLE.len() => self.neu(Stand::Verloren, eigenschaft, wert, "Kein Exportschema kennt diesen Inhalt"),
            f => self.neu(Stand::Extern, eigenschaft, wert, format!("Geht in {} nicht hinaus", f.join(" und "))),
        }
    }
}

/// Alle übernommenen und offenen Bauteile, sortiert nach Schlüssel.
pub(crate) fn alle(d: &Doc, b: &Book) -> Vec<Teil> {
    let mut out: Vec<Teil> = b.fachbauteile.herkunft.keys().filter_map(|k| teil(d, b, k)).collect();
    out.extend(b.fachbauteile.offen.values().map(offenes));
    out
}
pub(crate) fn teil(d: &Doc, b: &Book, k: &str) -> Option<Teil> {
    let h = b.fachbauteile.herkunft.get(k)?;
    let j = jetzt(d, b, k, h)?;
    let m = masse(d, b, k)?;
    let (art, nr) = schluessel(k)?;
    let t = &h.teil;
    let mut l = Liste::default();
    l.ja("GlobalId", &t.guid);
    // Geräte haben im Netz keine Maße, ihren Namen führt PLAN selbst.
    if art == "net" && m.is_empty() {
        match (&t.name, j.umbenannt) {
            (Some(n), true) => l.neu(Stand::Verloren, "Name", n, "In PLAN umbenannt"),
            (Some(n), false) => l.ja("Name", n),
            _ => {}
        }
    } else {
        l.aussen("Name", &t.name);
    }
    kopf(&mut l, t, !j.eigener_typ);
    let mm = |v: f64| format!("{} mm", zahl(v * 1000., 2));
    match art {
        "item" if m.len() == 4 => {
            l.ja("Lage und Länge", mm(m[0]));
            l.ja("Dicke", mm(m[1]));
            l.ja("Höhe", mm(m[2]));
            schichten(&mut l, t, &j);
        }
        "item" | "cut" => {
            l.ja("Breite", mm(m[0]));
            l.ja("Höhe", mm(m[1]));
            l.ja("Unterkante", mm(m[2]));
        }
        "column" | "beam" => {
            let q = match art {
                "column" => b.tragwerk.stuetzen.get(&nr).map(|s| s.querschnitt.text()),
                _ => b.tragwerk.traeger.get(&nr).map(|s| s.querschnitt.text()),
            };
            l.ja("Querschnitt", q.unwrap_or_default());
            l.ja("Lage und Länge", mm(*m.last()?));
            profilname(&mut l, t, &j);
            let alt = t.stoffe.first().map_or("", |s| s.name.as_str());
            match (&j.stoffname, j.stoff) {
                (Some(n), true) => {
                    l.ja("Baustoff", n);
                    if n != alt {
                        l.neu(Stand::Extern, "Baustoffname der Datei", alt, "");
                    }
                }
                (n, _) => l.neu(Stand::Verloren, "Baustoffname der Datei", alt, format!("In PLAN durch {} ersetzt", n.as_deref().unwrap_or("einen anderen Baustoff"))),
            }
        }
        _ => {
            if let [breite, hoehe, laenge] = m.as_slice() {
                l.ja("Verlauf und Länge", mm(*laenge));
                let rund = matches!(t.form.as_ref().map(|f| &f.profil), Some(Profil::Kreis { .. } | Profil::Rohr { .. }));
                if rund && breite == hoehe {
                    l.ja("Außendurchmesser", mm(*breite));
                    l.neu(Stand::Extern, "Runder Querschnitt", "", "PLAN rechnet und zeichnet mit Breite und Höhe");
                } else {
                    l.ja("Breite und Höhe", format!("{} × {}", zahl(breite * 1000., 2), mm(*hoehe)));
                }
                if let Some(Profil::Rohr { wand, .. }) = t.form.as_ref().map(|f| &f.profil) {
                    let grund = if j.querschnitt { "" } else { "Gilt nur für den Durchmesser der Datei" };
                    l.neu(if j.querschnitt { Stand::Extern } else { Stand::Verloren }, "Wandstärke", mm(*wand), grund);
                }
                profilname(&mut l, t, &j);
                l.neu(Stand::Offen, "Fließrichtung", "", "Die Datei nennt nur Anfang und Ende. In PLAN prüfen.");
            } else {
                l.ja("Lage", "");
                if t.koerper.is_some() {
                    l.neu(Stand::Extern, "Gestalt", "", "PLAN zeichnet ein Symbol, der Export behält den Körper");
                }
            }
            stoffe(&mut l, t, true);
            if let (Some(a), Some(s)) = (t.anlagen.first(), b.network.fremd_strang(nr)) {
                l.ja("Anlage", format!("Strang {s}"));
                if a.name != s {
                    l.neu(Stand::Extern, "Anlagenname der Datei", a.titel(), "");
                }
            }
        }
    }
    // Fenster und Tür: Maße stehen im Modell, die Teilung zeichnet PLAN.
    for (name, wert) in &t.weitere {
        if !matches!(name.as_str(), "OverallHeight" | "OverallWidth") {
            l.neu(Stand::Verloren, name, step::wert(wert), "PLAN schreibt diese Angabe aus dem eigenen Bauteil");
        }
    }
    rest(&mut l, t, j.masse, !j.eigener_typ);
    Some(Teil { guid: t.guid.clone(), titel: t.titel(), schluessel: k.into(), angaben: l.0 })
}
pub(crate) fn offenes(o: &Offen) -> Teil {
    let t = &o.teil;
    let mut l = Liste::default();
    for g in &o.gruende {
        l.neu(Stand::Offen, "Zuordnung", "", g);
    }
    l.neu(Stand::Extern, "GlobalId", &t.guid, "");
    l.aussen("Name", &t.name);
    kopf(&mut l, t, true);
    l.neu(Stand::Extern, "Lage und Körper", t.form.as_ref().map_or(String::new(), |f| f.profil.text()), "Erscheint im Export, nicht im Grundriss");
    stoffe(&mut l, t, true);
    for a in &t.anlagen {
        l.neu(Stand::Extern, "Anlage", a.titel(), "");
    }
    for (name, wert) in &t.weitere {
        l.neu(Stand::Extern, name, step::wert(wert), "");
    }
    rest(&mut l, t, true, true);
    Teil { guid: t.guid.clone(), titel: t.titel(), schluessel: String::new(), angaben: l.0 }
}

fn kopf(l: &mut Liste, t: &Rohteil, typ: bool) {
    l.aussen("Beschreibung", &t.beschreibung);
    if typ {
        l.aussen("Objekttyp", &t.objekttyp);
    } else if let Some(o) = &t.objekttyp {
        l.neu(Stand::Verloren, "Objekttyp", o, "Der in PLAN gewählte Typ gilt");
    }
    l.aussen("Kennzeichen", &t.tag);
    l.aussen("Vordefinierter Typ", &t.predefined);
}
fn profilname(l: &mut Liste, t: &Rohteil, j: &Jetzt) {
    if let Some(f) = t.form.as_ref().filter(|f| !f.name.is_empty()) {
        let grund = if j.querschnitt { "" } else { "Der Querschnitt wurde geändert" };
        l.neu(if j.querschnitt { Stand::Extern } else { Stand::Verloren }, "Profilname", &f.name, grund);
    }
}
fn lage(s: &Lagenstoff) -> String {
    let mut t = s.name.clone();
    if let Some(d) = s.dicke {
        t.push_str(&format!(" {} mm", zahl(d * 1000., 2)));
    }
    if !s.beschreibung.is_empty() {
        t.push_str(&format!(" ({})", s.beschreibung));
    }
    t
}
fn stoffe(l: &mut Liste, t: &Rohteil, gilt: bool) {
    let Some(m) = &t.material else { return };
    let text = t.stoffe.iter().map(lage).collect::<Vec<_>>().join(", ");
    l.inhalt(gilt, "Baustoff".into(), text, m, "Passt nicht mehr zum Bauteil");
}
fn schichten(l: &mut Liste, t: &Rohteil, j: &Jetzt) {
    if t.stoffe.is_empty() {
        return;
    }
    if t.stoffe.iter().any(|s| s.code.is_empty()) {
        // PLAN deutet den Aufbau nicht, er bleibt eine Angabe zur Wand.
        return match &t.material {
            Some(m) => {
                let text = t.stoffe.iter().map(lage).collect::<Vec<_>>().join(", ");
                l.inhalt(j.querschnitt && !j.geschichtet, "Schichtaufbau".into(), text, m, "Die Wand hat jetzt einen anderen Aufbau");
            }
            None => {}
        };
    }
    for (i, s) in t.stoffe.iter().enumerate() {
        let titel = format!("Schicht {}", i + 1);
        if !j.geschichtet {
            l.neu(Stand::Verloren, titel, lage(s), "Dicke und Schichten der Wand passen nicht zusammen");
            continue;
        }
        l.neu(Stand::Uebernommen, &titel, lage(s), "");
        if !s.schicht.is_empty() {
            l.neu(Stand::Extern, format!("{titel}, Name"), &s.schicht, "");
        }
    }
    if !t.aufbau.is_empty() {
        l.neu(Stand::Extern, "Name des Aufbaus", &t.aufbau, "");
    }
}
fn rest(l: &mut Liste, t: &Rohteil, masse: bool, typ: bool) {
    for s in &t.saetze {
        let gilt = masse || !s.mengen;
        for (name, wert) in &s.werte {
            l.inhalt(gilt, format!("{} · {name}", s.name), wert.clone(), &s.inhalt, "Die Maße wurden geändert, PLAN schreibt eigene Mengen");
        }
    }
    if let Some(v) = &t.typ {
        l.inhalt(typ, "Bauteiltyp".into(), v.name.clone(), &v.inhalt, "Der in PLAN gewählte Typ gilt");
    }
    for b in &t.bezuege {
        let art = match b.art.as_str() {
            "RELASSOCIATESCLASSIFICATION" => "Klassifikation",
            "RELASSOCIATESDOCUMENT" => "Dokument",
            _ => "Bibliothek",
        };
        l.inhalt(true, art.into(), b.text.clone(), &b.inhalt, "");
    }
    for (name, grund) in &t.verluste {
        l.neu(Stand::Verloren, name, "", grund);
    }
}

/// Übersicht als Tabelle mit Semikolon, etwa für eine Prüfung.
pub(crate) fn csv(teile: &[Teil]) -> String {
    let feld = |s: &str| {
        // Tabellenprogramme lesen führende Rechenzeichen als Formel.
        let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_owned() };
        format!("\"{}\"", s.replace('"', "\"\""))
    };
    let mut out = String::from("\u{feff}GlobalId;Bauteil;Eigenschaft;Wert;Stand;Grund\r\n");
    for t in teile {
        for a in &t.angaben {
            let zeile = [&t.guid, &t.titel, &a.eigenschaft, &a.wert, a.stand.titel(), &a.grund].map(|s| feld(s));
            out.push_str(&zeile.join(";"));
            out.push_str("\r\n");
        }
    }
    out
}
