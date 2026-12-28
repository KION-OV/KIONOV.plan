//! Flächen, Schichtvolumen, Eigenlasten, Höhe gegen die Attika und Befunde.
//!
//! Volumen und Lasten gehen über die wahre Dachfläche, die Rückhaltung über
//! die Grundfläche. Ein Ergebnis ohne belegten Wert ist offen, nicht null.
use super::*;
use crate::trinkwasser::block::{ordne, Kennfeld, Meldung, Stufe};

/// Kleinere Flächen in m² sind Rechenreste.
const REST: f64 = 1e-4;

/// Eine Schicht mit Dicke in mm und Volumen in m³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lage {
    pub name: &'static str,
    pub mm: f64,
    pub volumen: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Feldwerte {
    pub id: String,
    pub name: String,
    pub art: Art,
    /// Begrünte Fläche im Grundriss in m².
    pub grund: f64,
    /// Dieselbe Fläche in der Dachneigung in m².
    pub dach: f64,
    pub neigung: f64,
    /// Aufbauhöhe in Metern.
    pub dicke: f64,
    pub lagen: Vec<Lage>,
    /// Eigenlast in kN.
    pub trocken: Option<f64>,
    pub nass: Option<f64>,
    /// Rückhaltung in m³.
    pub rueckhaltung: Option<f64>,
    /// Attika über der höchsten Stelle der Fläche in Metern.
    pub attika: Option<f64>,
    pub schwellen: Option<Schwellenwerte>,
}

/// Schubschwellen einer Fläche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Schwellenwerte {
    pub anzahl: usize,
    /// Gesamte Länge in Metern.
    pub laenge: f64,
    /// Hangabtrieb des wassergesättigten Aufbaus je Meter Schwelle in kN/m,
    /// ohne Reibung und ohne Teilsicherheitsbeiwert. Angabe für das Tragwerk.
    pub hangabtrieb: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ergebnis {
    pub name: String,
    /// Grundflächen in m².
    pub gesamt: f64,
    pub gruen: f64,
    pub kies: f64,
    pub durchdringung: f64,
    pub gaube: f64,
    /// Nicht begrünt, einschließlich Wartungswegen und Freiräumen.
    pub rest: f64,
    /// Freie Dachkante an Begrünung und Kies ohne Attika, in Metern.
    pub dachkante: f64,
    pub felder: Vec<Feldwerte>,
    pub kies_volumen: f64,
    pub kies_trocken: Option<f64>,
    pub kies_nass: Option<f64>,
    /// Kleinster Überstand der Attika über Begrünung und Kies in Metern.
    pub attika: Option<f64>,
    pub meldungen: Vec<Meldung>,
    pub aufteilung: Aufteilung,
}
impl Ergebnis {
    /// Gesamte Eigenlast in kN. Fehlt ein Teil, ist die Summe offen.
    pub fn last(&self, nass: bool) -> Option<f64> {
        let felder = self.felder.iter().map(|f| if nass { f.nass } else { f.trocken });
        let kies = if self.kies > REST {
            if nass { self.kies_nass } else { self.kies_trocken }
        } else {
            Some(0.)
        };
        felder.chain([kies]).sum()
    }
    pub fn offen(&self) -> usize {
        self.meldungen.iter().filter(|m| m.stufe == Stufe::Offen).count()
    }
}

fn kennfeld(form: &'static Form, key: &str) -> &'static Kennfeld {
    form.felder.iter().find(|f| f.key == key).expect("Schlüssel der Form")
}
pub(super) fn zahl(v: f64, stellen: usize) -> String {
    // Rechenreste sollen nicht als „−0,00“ erscheinen.
    let null = 0.5 * 10f64.powi(-(stellen as i32));
    format!("{:.stellen$}", if v.abs() < null { 0. } else { v }).replace('.', ",").replace('-', "−")
}

pub(crate) fn auswerten(b: &Book, g: &Gruendach) -> R<Ergebnis> {
    let d = dach(b, &g.dach)?;
    let a = aufteilen(b, d, g)?;
    let oben = d.attika_oben();
    let mut m: Vec<Meldung> = Vec::new();
    let mut melde = |stufe: Stufe, text: String| m.push(Meldung::neu(stufe, None, text));

    let attika = |bereich: Bereich, dicke: f64| -> Option<f64> {
        let hoch = a.in_bereich(bereich).flat_map(|s| {
            let e = a.dach[s.flaeche].ebene;
            let t = dicke / a.cos(s);
            s.ring.iter().map(move |p| e.at(*p) + t)
        });
        Some(oben? - hoch.reduce(f64::max)?)
    };

    let mut felder = Vec::new();
    for (i, f) in g.felder.iter().enumerate() {
        let bereich = Bereich::Feld(i);
        let (grund, flaeche) = (a.grund(bereich), a.dachflaeche(bereich));
        let neigung = a.in_bereich(bereich).map(|s| a.dach[s.flaeche].neigung).fold(0., f64::max);
        let w = |key: &str| f.angaben.wert(key);
        let n = &f.name;
        for key in ["trocken", "nass", "beiwert", "neigung", "substrat", "rueckhaltung"] {
            if w(key).is_none() && (key != "rueckhaltung" || f.art == Art::Retention) {
                melde(Stufe::Offen, format!("{n} · {} fehlt.", kennfeld(&FELD, key).name));
            }
        }
        if grund <= REST {
            melde(Stufe::Warnung, format!("{n} · Es bleibt keine begrünte Fläche. Umriss und Streifen prüfen."));
        }
        if let Some(max) = w("neigung").filter(|x| neigung > x + 1e-6) {
            melde(
                Stufe::Warnung,
                format!("{n} · Die Dachfläche ist mit {}° zu steil. Zulässig sind nach Eingabe {}°.", zahl(neigung, 1), zahl(max, 1)),
            );
        }
        if let Some(min) = w("substrat").filter(|x| f.schichten.substrat < x - 1e-9) {
            melde(
                Stufe::Warnung,
                format!("{n} · Das Substrat ist mit {} mm zu dünn. Nötig sind nach Eingabe {} mm.", zahl(f.schichten.substrat, 0), zahl(min, 0)),
            );
        }
        if f.art == Art::Retention && f.schichten.retention <= 0. {
            melde(Stufe::Offen, format!("{n} · Die Dicke der Retentionslage fehlt."));
        }
        if f.schichten.wurzelschutz <= 0. && !wurzelfest(d.dachtyp()) {
            melde(Stufe::Offen, format!("{n} · Der Wurzelschutz fehlt. Weder der Dachtyp noch der Aufbau enthält ihn."));
        }
        // Schubsicherung: Der Grenzwert ist eine Eingabe. Ein Flachdach braucht
        // die Angabe nicht.
        let noetig = w("schub").map(|x| neigung > x + 1e-6);
        match (noetig, f.schwellen) {
            (None, None) if d.form != crate::baukoerper::dach::Form::Flach => melde(
                Stufe::Offen,
                format!("{n} · Schubsicherung: Die Dachneigung, ab der sie nötig ist, fehlt."),
            ),
            (Some(true), None) => melde(
                Stufe::Warnung,
                format!("{n} · Bei {}° ist nach Eingabe eine Schubsicherung nötig. Schubschwellen eintragen.", zahl(neigung, 1)),
            ),
            _ => {}
        }
        let schwellen = f.schwellen.map(|s| {
            if s.hoehe > f.schichten.dicke() * 1000. + 1e-6 {
                melde(
                    Stufe::Warnung,
                    format!("{n} · Die Schubschwellen sind mit {} mm höher als der Aufbau mit {} mm.", zahl(s.hoehe, 0), zahl(f.schichten.dicke() * 1000., 0)),
                );
            }
            let liste = a.schwellen(i, s.abstand);
            if liste.is_empty() && grund > REST {
                melde(Stufe::Hinweis, format!("{n} · Bei diesem Abstand liegt keine Schubschwelle in der Fläche."));
            }
            Schwellenwerte {
                anzahl: liste.len(),
                laenge: liste.iter().map(|x| x.a.dist(x.b)).sum(),
                hangabtrieb: w("nass").map(|g| g * s.abstand * neigung.to_radians().sin()),
            }
        });
        if f.art == Art::Retention && f.angaben.text(SPEICHERWAHL.0).is_none() {
            melde(
                Stufe::Offen,
                format!("{n} · Es fehlt, ob der Abflussbeiwert die Rückhaltung schon enthält. Bis dahin zählt sie nicht als Speicher."),
            );
        }
        felder.push(Feldwerte {
            id: f.id.clone(),
            name: n.clone(),
            art: f.art,
            grund,
            dach: flaeche,
            neigung,
            dicke: f.schichten.dicke(),
            lagen: f.schichten.geplant().into_iter().map(|(name, mm)| Lage { name, mm, volumen: flaeche * mm / 1000. }).collect(),
            trocken: w("trocken").map(|x| x * flaeche),
            nass: w("nass").map(|x| x * flaeche),
            rueckhaltung: w("rueckhaltung").map(|x| x * grund / 1000.),
            attika: attika(bereich, f.schichten.dicke()),
            schwellen,
        });
    }

    let (kies, kies_dach) = (a.grund(Bereich::Kies), a.dachflaeche(Bereich::Kies));
    let w = |key: &str| g.angaben.wert(key);
    if !g.felder.is_empty() {
        for (key, noetig) in [
            ("rand", true),
            ("ablauf", !d.ablaeufe.is_empty()),
            ("durchdringung", !g.durchdringungen.is_empty() || !d.gauben.is_empty() || a.fremd.iter().any(|x| x.einbau)),
        ] {
            if noetig && w(key).is_none() {
                let name = kennfeld(&DACH, key).name;
                melde(Stufe::Offen, format!("{name}: Die Breite fehlt. Die begrünte Fläche ist vorläufig."));
            }
        }
    }
    let ohne = d.ablaeufe.iter().filter(|a| a.durchmesser.is_none()).count();
    if ohne > 0 && !g.felder.is_empty() && w("ablauf").is_some() {
        let was = if ohne == 1 { "Ein Ablauf hat".to_string() } else { format!("{ohne} Abläufe haben") };
        melde(Stufe::Hinweis, format!("{was} keinen Durchmesser. Dort zählt der Streifen ab der Ablaufmitte."));
    }
    if kies > REST {
        if g.kies <= 0. {
            melde(Stufe::Offen, "Die Dicke der Kiesschüttung fehlt.".into());
        }
        for key in ["kies_trocken", "kies_nass", "kies_beiwert"] {
            if w(key).is_none() {
                melde(Stufe::Offen, format!("{} fehlt.", kennfeld(&DACH, key).name));
            }
        }
    }

    // Aufbauhöhe gegen die Attika, je Fläche und am Kiesstreifen.
    let kies_attika = attika(Bereich::Kies, g.kies / 1000.);
    if d.attika.is_some() {
        let min = w("attika");
        if min.is_none() && !g.felder.is_empty() {
            melde(Stufe::Offen, "Mindestüberstand der Attika fehlt.".into());
        }
        let teile = felder.iter().map(|f| (f.name.as_str(), f.attika));
        for (name, frei) in teile.chain([("Kiesstreifen", kies_attika)]) {
            let Some(frei) = frei else { continue };
            if frei < -1e-6 {
                melde(Stufe::Warnung, format!("{name} · Der Aufbau überragt die Attika um {} cm.", zahl(-frei * 100., 1)));
            } else if let Some(min) = min.filter(|x| frei < x - 1e-6) {
                melde(
                    Stufe::Warnung,
                    format!("{name} · Die Attika steht nur {} cm über. Nötig sind nach Eingabe {} cm.", zahl(frei * 100., 1), zahl(min * 100., 1)),
                );
            }
        }
    }
    let kanten = if d.attika.is_some() { Vec::new() } else { a.dachkanten() };
    let dachkante = kanten.iter().map(|&(_, i, p, q)| a.laenge(i, p, q)).sum::<f64>();
    match g.rand {
        Some(_) if d.attika.is_some() => {
            melde(Stufe::Hinweis, "Das Dach hat eine Attika. Das Randprofil entfällt.".into());
        }
        None if dachkante > 1e-3 => melde(
            Stufe::Offen,
            format!("Das Dach hat keine Attika. Für {} m Dachkante fehlt das Randprofil.", zahl(dachkante, 2)),
        ),
        Some(r) => {
            let dicke = |b: Bereich| if let Bereich::Feld(i) = b { g.felder[i].schichten.dicke() * 1000. } else { g.kies };
            let hoch = kanten.iter().map(|k| dicke(k.0)).fold(0., f64::max);
            if hoch > r.hoehe + 1e-6 {
                melde(
                    Stufe::Warnung,
                    format!("Das Randprofil ist mit {} mm niedriger als der Aufbau an der Dachkante mit {} mm.", zahl(r.hoehe, 0), zahl(hoch, 0)),
                );
            }
        }
        None => {}
    }

    if !geeignet(d.dachtyp()) && !g.felder.is_empty() {
        let (jetzt, neu) = (d.dachtyp(), passender_typ(&d.typ));
        melde(
            Stufe::Warnung,
            format!("Der Dachtyp „{}“ hat schon eine eigene Deckschicht. Für die Begrünung passt „{}“.", jetzt.name, neu.name),
        );
    }
    // BIM-22: Module über der Begrünung.
    for (name, anzahl, flaeche, parallel) in uebergabe::solar_ueber(b, d, &a) {
        let was = format!("{name} · {anzahl} Module stehen auf {} m² über der Begrünung", zahl(flaeche, 2));
        if parallel {
            melde(Stufe::Warnung, format!("{was} und liegen parallel zum Dach. Dort die Begrünung aussparen."));
        } else {
            melde(Stufe::Hinweis, format!("{was}. Ihre Eigenlast ist hier nicht enthalten."));
        }
    }
    // BIM-26: Wartungswege und Freiräume bleiben ohne Begrünung.
    let weg = a.grund(Bereich::Weg);
    if weg > REST && !g.felder.is_empty() {
        melde(
            Stufe::Hinweis,
            format!("{} m² bleiben für Wartungswege und Anschlagpunkte frei. Ihr Belag ist hier nicht enthalten.", zahl(weg, 2)),
        );
    }
    let rest = a.grund(Bereich::Rest);
    if rest > REST && !g.felder.is_empty() {
        melde(Stufe::Hinweis, format!("{} m² Dachfläche sind nicht begrünt.", zahl(rest, 2)));
    }
    for x in &g.durchdringungen {
        let soll = x.breite * x.tiefe;
        let da: f64 = a
            .in_bereich(Bereich::Durchdringung)
            .map(|s| crate::baukoerper::dach::signed(&crate::baukoerper::dach::wand::und(s.ring.clone(), &x.ring(0.))).abs())
            .sum();
        if da < soll - REST {
            melde(Stufe::Warnung, format!("{} liegt nicht ganz in der Dachfläche.", x.name));
        }
    }
    ordne(&mut m);
    Ok(Ergebnis {
        name: d.name.clone(),
        gesamt: a.gesamt(),
        gruen: felder.iter().map(|f| f.grund).sum(),
        kies,
        durchdringung: a.grund(Bereich::Durchdringung),
        gaube: a.grund(Bereich::Gaube),
        rest: rest + weg,
        dachkante,
        attika: felder.iter().map(|f| f.attika).chain([kies_attika]).flatten().reduce(f64::min),
        felder,
        kies_volumen: kies_dach * g.kies / 1000.,
        kies_trocken: w("kies_trocken").map(|x| x * kies_dach),
        kies_nass: w("kies_nass").map(|x| x * kies_dach),
        meldungen: m,
        aufteilung: a,
    })
}

/// Bericht für das Ausgabepaket: Flächen, Mengen und Eigenlast als Angabe für
/// das Tragwerk, jeweils mit den Quellen. Leer ohne Begrünung.
pub(crate) fn dateien(b: &Book) -> crate::ausgabe::Files {
    use crate::trinkwasser::block::auftrag::{eintraege, Namen};
    if alle(b).is_empty() {
        return vec![];
    }
    let mut t = format!("Gründach · {} · Planindex {}\n\n", b.meta.project, b.meta.revision);
    for g in alle(b) {
        match auswerten(b, g) {
            Ok(e) => t += &bericht(g, &e),
            Err(e) => t += &format!("Noch kein Ergebnis. {e}\n"),
        }
        let namen = feldnamen();
        let felder = g.felder.iter().flat_map(|f| eintraege(&f.angaben, &FELD, &namen, &f.name));
        for (_, titel, text) in felder.chain(eintraege(&g.angaben, &DACH, &Namen::default(), "Gründach")) {
            t += &format!("{titel} · {text}\n");
        }
        t.push('\n');
    }
    t += "Geometrie und eingetragene Kennwerte. Keine fachliche Freigabe, kein Nachweis der Tragfähigkeit.\n";
    let mut out = vec![("Gruendach.txt".to_string(), Vec::new())];
    match blatt::pdf(b) {
        Ok(Some(pdf)) => out.push(("Gruendach.pdf".into(), pdf)),
        Ok(None) => {}
        Err(e) => t += &format!("Das Planblatt fehlt. {e}\n"),
    }
    out[0].1 = t.into_bytes();
    out
}

fn bericht(g: &Gruendach, e: &Ergebnis) -> String {
    let wert = |v: Option<f64>, n: usize, einheit: &str| v.map_or("offen".to_string(), |v| format!("{} {einheit}", zahl(v, n)));
    let mut s = format!(
        "{} · Dachfläche {} m² · begrünt {} m² · Kiesstreifen {} m² · Durchdringungen {} m² · Gauben {} m² · übrig {} m²\n",
        e.name,
        zahl(e.gesamt, 2),
        zahl(e.gruen, 2),
        zahl(e.kies, 2),
        zahl(e.durchdringung, 2),
        zahl(e.gaube, 2),
        zahl(e.rest, 2)
    );
    for (f, plan) in e.felder.iter().zip(&g.felder) {
        s += &format!(
            "{} · {} · {} m² · Aufbau {} mm · trocken {} · wassergesättigt {} · Rückhaltung {}\n",
            f.name,
            f.art.name(),
            zahl(f.grund, 2),
            zahl(f.dicke * 1000., 0),
            wert(f.trocken, 2, "kN"),
            wert(f.nass, 2, "kN"),
            wert(f.rueckhaltung, 2, "m³")
        );
        for l in &f.lagen {
            s += &format!("  {} · {} mm · {} m³\n", l.name, zahl(l.mm, 0), zahl(l.volumen, 3));
        }
        if let (Some(w), Some(p)) = (&f.schwellen, &plan.schwellen) {
            s += &format!(
                "  Schubschwellen {} × {} mm · Abstand {} m · {} Stück · {} m · Hangabtrieb ohne Reibung {}\n",
                zahl(p.breite, 0),
                zahl(p.hoehe, 0),
                zahl(p.abstand, 2),
                w.anzahl,
                zahl(w.laenge, 2),
                wert(w.hangabtrieb, 2, "kN/m")
            );
        }
    }
    if let Some(r) = g.rand.filter(|_| e.dachkante > 0.) {
        s += &format!("Randprofil {} × {} mm · {} m\n", zahl(r.breite, 1), zahl(r.hoehe, 0), zahl(e.dachkante, 2));
    }
    s += &format!(
        "Kies · {} m³ · trocken {} · wassergesättigt {}\n",
        zahl(e.kies_volumen, 3),
        wert(e.kies_trocken, 2, "kN"),
        wert(e.kies_nass, 2, "kN")
    );
    s += &format!("Eigenlast gesamt · trocken {} · wassergesättigt {}\n", wert(e.last(false), 2, "kN"), wert(e.last(true), 2, "kN"));
    if let Some(a) = e.attika {
        s += &format!("Attika über Aufbau · {} cm\n", zahl(a * 100., 1));
    }
    for x in &e.meldungen {
        s += &format!("{} · {}\n", x.stufe.name(), x.text);
    }
    s
}
