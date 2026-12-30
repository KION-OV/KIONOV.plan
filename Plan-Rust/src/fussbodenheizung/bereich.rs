//! Arbeitsbereich „Fußbodenheizung“: Übersicht, Masken und Klicks im Grundriss.
use super::leistung::{leistungen, Raumleistung};
use super::stand::Raumstand;
use super::*;
use crate::app::Plan;
use crate::ausbau::geometrie::{ebenen_doc, raum};
use crate::erschliessung::ansicht::Form;
use crate::moebel::Piece;
use crate::platte::decke::werkzeug::innen;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Bericht, Editor, Eintrag, Fach, Maske};

/// Marke für den gemeinsamen Arbeitsbereich.
pub(crate) struct Bereich;

const VORSCHLAG: &str = "Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.";

impl Fach for Bereich {
    type Auftrag = Vorgang;
    const ID: &'static str = "arbeitsbereich.fussbodenheizung";
    const TITEL: &'static str = "Fußbodenheizung";
    const HINWEIS: &'static str = "Grenzwerte sind Vorgaben mit Quelle. Hydraulischer Abgleich und Rohrnetz sind nicht enthalten.";

    fn leer(b: &Book) -> bool {
        b.fussbodenheizung.is_empty()
    }
    fn bericht(d: &Doc, b: &Book) -> Bericht<Vorgang> {
        bericht(d, b)
    }
    fn lesen(m: &Maske, d: &Doc, b: &Book) -> R<Vorgang> {
        lesen(m, d, b)
    }
    fn anwenden(a: &Vorgang, d: &Doc, b: &Book) -> R<(Book, String)> {
        a.anwenden(d, b)
    }
    fn formen(d: &Doc, b: &Book, ebene: usize) -> Vec<Form> {
        ansicht::formen(&verlegung(d, b), ebene)
    }
    fn klick(m: &mut Maske, d: &Doc, b: &Book, ebene: usize, p: Pt) {
        if m.art == "punkt" {
            return punkt_klick(m, d, b, ebene, p);
        }
        m.ort(p);
        m.setzen("ebene", ebene.to_string());
    }
    fn editor(p: &mut Plan) -> &mut Editor<Self> {
        &mut p.fussbodenheizung
    }
    fn editor_ref(p: &Plan) -> &Editor<Self> {
        &p.fussbodenheizung
    }
}

type Auswahl = Vec<(String, String)>;
fn geschossliste(b: &Book) -> Auswahl {
    (0..geschosse(b)).map(|i| (i.to_string(), b.level_label(i, 0, true))).collect()
}
fn mit_leer(leer: &str, liste: Auswahl) -> Auswahl {
    std::iter::once((String::new(), leer.to_owned())).chain(liste).collect()
}
macro_rules! arten {
    ($t:ident) => {
        $t::ALLE.iter().map(|a| (a.kurz().to_owned(), a.titel().to_owned())).collect::<Auswahl>()
    };
}
/// Wert mit Quelle. Alle drei Felder leer heißt offen.
fn wertfeld(m: Maske, key: &str, name: &str, w: Option<&Wert>) -> Maske {
    m.zahl(key, name, w.map(|w| w.wert)).beleg(key, w.map(|w| &w.beleg))
}
fn wert_lesen(m: &Maske, key: &str) -> R<Option<Wert>> {
    let beleg = m.beleg_lesen(key);
    if !m.an(key) && beleg.quelle.is_empty() && beleg.stand.is_empty() {
        return Ok(None);
    }
    Ok(Some(Wert { wert: m.z(key)?, beleg }))
}

/// Möbel und Einbauten im Raum, in fester Reihenfolge.
fn moebel<'a>(d: &Doc, b: &'a Book, r: &Raumheizung) -> Vec<&'a Piece> {
    let kontur = ebenen_doc(d, b, r.ebene).and_then(|x| raum(x, r.punkt)).map(|x| x.kontur);
    let Some(kontur) = kontur else { return Vec::new() };
    let drin = |m: &&Piece| {
        let mitte = m.umriss().iter().fold(Pt::default(), |a, p| a + *p) * 0.25;
        m.ix(b) == Some(r.ebene) && innen(&kontur, mitte)
    };
    b.volumes.furniture.iter().filter(drin).collect()
}

fn raummaske(id: Option<u32>, r: &Raumheizung, d: &Doc, b: &Book) -> Maske {
    let f = &b.fussbodenheizung;
    let verteiler: Auswahl = f.verteiler.iter().map(|(id, v)| (id.to_string(), v.titel(*id))).collect();
    let kreise: Auswahl = b.heizung.kreise.iter().map(|(nr, k)| (nr.to_string(), k.titel())).collect();
    // Gibt es nur einen, ist er bei einem neuen Raum gemeint.
    let gewaehlt = |v: Option<u32>, liste: &Auswahl| match (v, id, liste.as_slice()) {
        (Some(v), ..) => v.to_string(),
        (None, None, [x]) => x.0.clone(),
        _ => String::new(),
    };
    let (v, k) = (gewaehlt(r.verteiler, &verteiler), gewaehlt(r.heizkreis, &kreise));
    let z = r.randzone.as_ref();
    let waende = z.map_or(String::new(), |z| z.waende.iter().map(u32::to_string).collect::<Vec<_>>().join(", "));
    let hinweis = format!("{VORSCHLAG} Ein Klick im Grundriss wählt den Raum.");
    let mut m = Maske::neu("raum", id.map_or("Neuer beheizter Raum".to_owned(), |id| r.titel(id)), hinweis)
        .text("name", "Name, wahlweise", &r.name)
        .wahl("ebene", "Geschoss", geschossliste(b), &r.ebene.to_string())
        .zahl("x", "Stelle im Raum x in m", id.map(|_| r.punkt.x))
        .zahl("y", "Stelle im Raum y in m", id.map(|_| r.punkt.y))
        .wahl("nutzung", "Nutzung", arten!(Nutzung), r.nutzung.kurz())
        .wahl("verteiler", "Verteiler", mit_leer("Noch offen", verteiler), &v)
        .wahl("heizkreis", "Vorlauf und Rücklauf", mit_leer("Noch offen", kreise), &k)
        .abschnitt("Verlegung")
        .zahl("abstand", "Verlegeabstand in cm", Some(r.abstand * 100.))
        .zahl("randabstand", "Abstand zu Wand und Einbauten in cm", Some(r.randabstand * 100.))
        .schalter("randzone", "Randzone vor Außenwänden", z.is_some())
        .zahl("rand_breite", "Breite der Randzone in m", z.map(|z| z.breite))
        .zahl("rand_abstand", "Verlegeabstand der Randzone in cm", z.map(|z| z.abstand * 100.))
        .text("rand_waende", "Nur vor den Wänden mit Nummer, durch Komma getrennt", &waende)
        .wenn(3, "randzone", &["ja"])
        .abschnitt("Eigene Bewegungsfugen");
    for i in 0..(r.fugen.len() + 1).clamp(2, 32) {
        let g = r.fugen.get(i);
        let k = format!("fuge{i}");
        m = m
            .schalter(&k, &format!("Fuge {}", i + 1), g.is_some())
            .zahl(&format!("{k}_ax"), "Von x in m", g.map(|g| g[0].x))
            .zahl(&format!("{k}_ay"), "Von y in m", g.map(|g| g[0].y))
            .zahl(&format!("{k}_bx"), "Bis x in m", g.map(|g| g[1].x))
            .zahl(&format!("{k}_by"), "Bis y in m", g.map(|g| g[1].y))
            .wenn(4, &k, &["ja"]);
    }
    let stuecke = if id.is_some() { moebel(d, b, r) } else { Vec::new() };
    if !stuecke.is_empty() {
        m = m.abschnitt("Möbel und Einbauten");
    }
    for (i, s) in stuecke.iter().enumerate() {
        let (fest, frei) = (format!("fest|{}", s.id), format!("frei|{}", s.id));
        let jetzt = if r.fest.contains(&s.id) {
            fest.clone()
        } else if r.frei.contains(&s.id) {
            frei.clone()
        } else {
            String::new()
        };
        let art = if s.fest_verbaut() { "Fester Einbau nach seiner Art" } else { "Darunter heizen, weil beweglich" };
        let liste = vec![
            (String::new(), art.to_owned()),
            (fest, "Fester Einbau, kein Rohr darunter".into()),
            (frei, "Darunter heizen".into()),
        ];
        m = m.wahl(&format!("moebel{i}"), s.name(), liste, &jetzt);
    }
    m = m.abschnitt("Kennwerte des Herstellers, wahlweise");
    m = wertfeld(m, "kennwert", "K_H in W/(m²K), leer rechnet mit dem Bodenaufbau", r.kennwert.as_ref());
    m = wertfeld(m, "kennwert_rand", "K_H der Randzone in W/(m²K)", r.kennwert_rand.as_ref()).wenn(3, "randzone", &["ja"]);
    m = wertfeld(m, "grenzstrom", "Grenzwärmestromdichte in W/m²", r.grenzstrom.as_ref());
    match id {
        Some(id) => m.fuer(raumkennung(id)),
        None => m,
    }
}
fn neuer_raum(b: &Book) -> Raumheizung {
    Raumheizung {
        name: String::new(),
        ebene: b.index(),
        punkt: Pt::default(),
        verteiler: None,
        heizkreis: None,
        nutzung: Nutzung::Aufenthalt,
        abstand: 0.15,
        randabstand: 0.1,
        randzone: None,
        fugen: Vec::new(),
        fest: Vec::new(),
        frei: Vec::new(),
        kennwert: None,
        kennwert_rand: None,
        grenzstrom: None,
        hand: None,
    }
}
fn verteilermaske(v: Option<(u32, &Verteiler)>, b: &Book) -> Maske {
    let start = Verteiler {
        name: String::new(),
        ebene: b.index(),
        ort: Pt::default(),
        drehung: 0.,
        breite: 0.6,
        tiefe: 0.12,
        hoehe: 0.7,
    };
    let (id, x) = v.map_or((None, &start), |(id, v)| (Some(id), v));
    let hinweis = format!("{VORSCHLAG} Ein Klick im Grundriss setzt die Mitte. Die Rohre kommen an der Vorderseite an.");
    let m = Maske::neu("verteiler", id.map_or("Neuer Verteiler".to_owned(), |id| x.titel(id)), hinweis)
        .text("name", "Name, wahlweise", &x.name)
        .wahl("ebene", "Geschoss", geschossliste(b), &x.ebene.to_string())
        .zahl("x", "Mitte x in m", id.map(|_| x.ort.x))
        .zahl("y", "Mitte y in m", id.map(|_| x.ort.y))
        .zahl("drehung", "Drehung in Grad, 0 zeigt im Plan nach unten", Some(x.drehung))
        .zahl("breite", "Breite in cm", Some(x.breite * 100.))
        .zahl("tiefe", "Tiefe in cm", Some(x.tiefe * 100.))
        .zahl("hoehe", "Höhe in cm", Some(x.hoehe * 100.));
    match id {
        Some(id) => m.fuer(verteilerkennung(id)),
        None => m,
    }
}

const GRENZEN: [(&str, &str); 7] = [
    ("kreislaenge", "Höchste Kreislänge samt Anbindung in m"),
    ("boden_aufenthalt", "Bodentemperatur im Aufenthaltsraum in °C"),
    ("boden_bad", "Bodentemperatur im Bad in °C"),
    ("boden_rand", "Bodentemperatur in der Randzone in °C"),
    ("feldlaenge", "Seitenlänge eines Estrichfelds in m"),
    ("feldflaeche", "Fläche eines Estrichfelds in m²"),
    ("schornstein", "Abstand der Rohre zum Schornstein in m"),
];
impl Vorgaben {
    /// Die Grenzwerte in der Reihenfolge von [`GRENZEN`].
    fn grenzen(&self) -> [&Option<Wert>; 7] {
        [
            &self.kreislaenge,
            &self.boden_aufenthalt,
            &self.boden_bad,
            &self.boden_rand,
            &self.feldlaenge,
            &self.feldflaeche,
            &self.schornstein,
        ]
    }
}
/// Baustoffe der beheizten Böden, danach alle weiteren mit Wert.
pub(super) fn stoffliste(v: &Verlegung, vorgaben: &Vorgaben) -> Vec<String> {
    let aufbauten = v.raeume.iter().filter_map(|r| r.aufbau.as_ref());
    let im_boden = aufbauten.flat_map(|a| std::iter::once(&a.estrich).chain(a.belag.iter().map(|b| &b.0)));
    let mut out: Vec<String> = Vec::new();
    for s in im_boden.chain(vorgaben.stoffe.iter().map(|s| &s.stoff)) {
        if !s.trim().is_empty() && !out.iter().any(|o| o == s.trim()) {
            out.push(s.trim().to_owned());
        }
    }
    out
}
fn vorgabenmaske(x: &Vorgaben, v: &Verlegung) -> Maske {
    let hinweis = "PLAN schlägt hier nichts vor. Trage die Werte aus Planung, Norm oder Datenblatt mit Quelle ein. Leere Felder bleiben offen.";
    let mut m = Maske::neu("vorgaben", "Vorgaben", hinweis).abschnitt("Grenzwerte");
    for ((key, name), w) in GRENZEN.iter().zip(x.grenzen()) {
        m = wertfeld(m, key, name, w.as_ref());
    }
    let r = x.rohr.as_ref();
    m = m
        .abschnitt("Heizrohr")
        .text("rohr", "Bezeichnung", r.map_or("", |r| &r.bezeichnung))
        .zahl("rohr_aussen", "Außendurchmesser in mm", r.map(|r| r.aussen * 1000.))
        .zahl("rohr_wand", "Wanddicke in mm", r.map(|r| r.wand * 1000.))
        .zahl("rohr_lambda", "Wärmeleitfähigkeit in W/(mK)", r.map(|r| r.lambda))
        .zahl("radius_mm", "Mindestbiegeradius der Rohrachse im Feld in mm", r.and_then(|r| r.radius_mm))
        .beleg("rohr", r.map(|r| &r.beleg))
        .abschnitt("Wärmeleitfähigkeit der Bodenschichten");
    let stoffe = stoffliste(v, x);
    for i in 0..(stoffe.len() + 1).min(100) {
        let name = stoffe.get(i).map_or("", String::as_str);
        let alt = x.stoffe.iter().find(|s| s.stoff.trim() == name);
        let key = format!("stoff{i}");
        m = m
            .text(&key, "Baustoff wie im Bodenaufbau", name)
            .zahl(&format!("{key}_lambda"), "Wärmeleitfähigkeit in W/(mK)", alt.map(|s| s.wert))
            .beleg(&key, alt.map(|s| &s.beleg));
    }
    m.abschnitt("Darstellung").schalter("rohre_in_3d", "Rohre in 3D zeigen, ohne Estrich und Belag darüber", x.rohre_in_3d)
}
fn vorgaben_lesen(m: &Maske, alt: &Vorgaben) -> R<Vorgaben> {
    let w = |key: &str| wert_lesen(m, key);
    let mut stoffe = Vec::new();
    for key in (0..100).map(|i| format!("stoff{i}")).take_while(|k| m.hat(k)) {
        let beleg = m.beleg_lesen(&key);
        let lambda = format!("{key}_lambda");
        if m.an(&lambda) || !beleg.quelle.is_empty() || !beleg.stand.is_empty() {
            stoffe.push(Leitwert { stoff: m.roh(&key).to_owned(), wert: m.z(&lambda)?, beleg });
        }
    }
    // Die Maske beginnt mit den Stoffen im Boden. Gespeichert bleibt die
    // bisherige Reihenfolge, neue Stoffe stehen am Ende.
    stoffe.sort_by_key(|s| alt.stoffe.iter().position(|a| a.stoff.trim() == s.stoff.trim()).unwrap_or(usize::MAX));
    let beleg = m.beleg_lesen("rohr");
    let rohr_da = ["rohr", "rohr_aussen", "rohr_wand", "rohr_lambda", "radius_mm", "rohr_quelle", "rohr_stand"].iter().any(|k| m.an(k));
    let rohr = if rohr_da {
        Some(Rohr {
            bezeichnung: m.roh("rohr").to_owned(),
            aussen: m.z("rohr_aussen")? / 1000.,
            wand: m.z("rohr_wand")? / 1000.,
            lambda: m.z("rohr_lambda")?,
            radius_mm: m.zo("radius_mm")?,
            beleg,
        })
    } else {
        None
    };
    Ok(Vorgaben {
        kreislaenge: w("kreislaenge")?,
        boden_aufenthalt: w("boden_aufenthalt")?,
        boden_bad: w("boden_bad")?,
        boden_rand: w("boden_rand")?,
        feldlaenge: w("feldlaenge")?,
        feldflaeche: w("feldflaeche")?,
        schornstein: w("schornstein")?,
        rohr,
        stoffe,
        rohre_in_3d: m.an("rohre_in_3d"),
    })
}

fn punktmaske(v: &Verlegung) -> Maske {
    let kreise: Auswahl = v.raeume.iter().flat_map(|r| {
        r.kreise.iter().map(|k| (k.kennung.clone(), format!("{} · {}", k.kennung, r.name)))
    }).collect();
    let hinweis = "Der erste Klick wählt den nächsten Punkt eines Rohrs, der zweite setzt ihn neu. Danach gilt der Raum als von Hand geführt.";
    Maske::neu("punkt", "Rohr verschieben", hinweis)
        .wahl("griff", "Was tun", arten!(Handgriff), Handgriff::Verschieben.kurz())
        .wahl("kreis", "Kreis", kreise, "")
        .wahl("teil", "Leitung", arten!(Leitungsteil), Leitungsteil::Feld.kurz())
        .text("nr", "Punkt, gezählt ab 0", "")
        .zahl("x", "Neue Lage x in m", None)
        .zahl("y", "Neue Lage y in m", None)
        .wenn(2, "griff", &[Handgriff::Verschieben.kurz(), Handgriff::Einfuegen.kurz()])
}
/// Der erste Klick wählt den nächsten Punkt, beim Einfügen das nächste Stück.
fn punkt_klick(m: &mut Maske, d: &Doc, b: &Book, ebene: usize, p: Pt) {
    let griff = Handgriff::aus(m.roh("griff")).unwrap_or(Handgriff::Verschieben);
    if griff != Handgriff::Entfernen && m.an("nr") {
        return m.ort(p);
    }
    let v = verlegung(d, b);
    let mut bester: Option<(f64, String, Leitungsteil, usize)> = None;
    for k in v.raeume.iter().filter(|r| r.ebene == ebene).flat_map(|r| &r.kreise) {
        let leer = Vec::new();
        for (teil, punkte) in [(Leitungsteil::Feld, &k.rohr), (Leitungsteil::Anbindung, k.anbindung.as_ref().unwrap_or(&leer))] {
            for (i, q) in punkte.iter().enumerate() {
                let weit = match (griff, punkte.get(i + 1)) {
                    (Handgriff::Einfuegen, Some(n)) => abstand(p, *q, *n),
                    (Handgriff::Einfuegen, None) => continue,
                    _ => p.dist(*q),
                };
                if bester.as_ref().is_none_or(|x| weit < x.0) {
                    bester = Some((weit, k.kennung.clone(), teil, i));
                }
            }
        }
    }
    let Some((_, kreis, teil, nr)) = bester else { return };
    m.bauteil = kreis.split('.').next().map(str::to_owned);
    m.setzen("kreis", kreis);
    m.setzen("teil", teil.kurz());
    m.setzen("nr", nr.to_string());
}
/// Abstand eines Punkts zu einer Strecke.
fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let (u, w) = (b - a, p - a);
    let t = ((u.x * w.x + u.y * w.y) / (u.x * u.x + u.y * u.y).max(1e-12)).clamp(0., 1.);
    p.dist(a + u * t)
}
fn fuehrungsmaske(b: &Book) -> Maske {
    let raeume: Auswahl = b.fussbodenheizung.raeume.iter().map(|(id, r)| (raumkennung(*id), r.titel(*id))).collect();
    let erster = raeume.first().map_or(String::new(), |r| r.0.clone());
    let hinweis = "Automatisch verlegte Kreise folgen dem Raum. Festgehaltene Kreise bleiben liegen und gelten als veraltet, sobald sich der Raum ändert.";
    Maske::neu("fuehrung", "Rohrführung", hinweis)
        .wahl("raum", "Raum", raeume, &erster)
        .wahl("art", "Kreise", arten!(Fuehrungsart), "")
}

fn raum_lesen(m: &Maske, d: &Doc, b: &Book) -> R<Vorgang> {
    let cm = |key: &str| m.z(key).map(|v| v / 100.);
    let nummer = |key: &str| if m.an(key) { m.n(key).map(|v| Some(v as u32)) } else { Ok(None) };
    let randzone = if m.an("randzone") {
        let mut waende = Vec::new();
        for t in m.roh("rand_waende").split(',').map(str::trim).filter(|t| !t.is_empty()) {
            waende.push(t.parse().map_err(|_| "Die Nummern der Wände durch Komma trennen.")?);
        }
        Some(Randzone { breite: m.z("rand_breite")?, abstand: cm("rand_abstand")?, waende })
    } else {
        None
    };
    let mut fugen = Vec::new();
    for k in (0..32).map(|i| format!("fuge{i}")).filter(|k| m.an(k)) {
        let z = |teil: &str| m.z(&format!("{k}_{teil}"));
        fugen.push([Pt::new(z("ax")?, z("ay")?), Pt::new(z("bx")?, z("by")?)]);
    }
    let (mut fest, mut frei) = (Vec::new(), Vec::new());
    for k in (0..).map(|i| format!("moebel{i}")).take_while(|k| m.hat(k)) {
        match m.roh(&k).split_once('|') {
            Some(("fest", id)) => fest.push(id.to_owned()),
            Some((_, id)) => frei.push(id.to_owned()),
            None => {}
        }
    }
    // Stücke, die gerade nicht im Raum stehen, behalten ihre Angabe.
    let alt = m.bauteil.as_ref().and_then(|t| finde(&b.fussbodenheizung.raeume, t, raumkennung).ok());
    if let Some(alt) = alt.and_then(|id| b.fussbodenheizung.raeume.get(&id)) {
        let gezeigt: Vec<&str> = moebel(d, b, alt).iter().map(|s| s.id.as_str()).collect();
        let weg = |id: &&String| !gezeigt.contains(&id.as_str());
        fest.extend(alt.fest.iter().filter(weg).cloned());
        frei.extend(alt.frei.iter().filter(weg).cloned());
    }
    let angabe = Raumheizung {
        name: m.roh("name").to_owned(),
        ebene: m.n("ebene")?,
        punkt: m.ort_lesen()?,
        verteiler: nummer("verteiler")?,
        heizkreis: nummer("heizkreis")?,
        nutzung: Nutzung::aus(m.roh("nutzung")).ok_or("Die Nutzung wählen.")?,
        abstand: cm("abstand")?,
        randabstand: cm("randabstand")?,
        kennwert_rand: if randzone.is_some() { wert_lesen(m, "kennwert_rand")? } else { None },
        randzone,
        fugen,
        fest,
        frei,
        kennwert: wert_lesen(m, "kennwert")?,
        grenzstrom: wert_lesen(m, "grenzstrom")?,
        hand: None,
    };
    Ok(Vorgang::Raum { bauteil: m.bauteil.clone(), angabe })
}

/// Angaben der Maske als Auftrag.
fn lesen(m: &Maske, d: &Doc, b: &Book) -> R<Vorgang> {
    let cm = |key: &str| m.z(key).map(|v| v / 100.);
    match m.art {
        "raum" => raum_lesen(m, d, b),
        "verteiler" => Ok(Vorgang::Verteiler {
            bauteil: m.bauteil.clone(),
            angabe: Verteiler {
                name: m.roh("name").to_owned(),
                ebene: m.n("ebene")?,
                ort: m.ort_lesen()?,
                drehung: m.z("drehung")?,
                breite: cm("breite")?,
                tiefe: cm("tiefe")?,
                hoehe: cm("hoehe")?,
            },
        }),
        "vorgaben" => Ok(Vorgang::Vorgaben { angabe: vorgaben_lesen(m, &b.fussbodenheizung.vorgaben)? }),
        "punkt" => {
            let griff = Handgriff::aus(m.roh("griff")).ok_or("Wählen, was mit dem Punkt geschehen soll.")?;
            if !m.an("kreis") || !m.an("nr") {
                return Err("Zuerst im Grundriss auf ein Rohr klicken.".into());
            }
            if griff != Handgriff::Entfernen && !m.an("x") && !m.an("y") {
                return Err("Jetzt auf die neue Lage klicken.".into());
            }
            Ok(Vorgang::Punkt {
                kreis: m.roh("kreis").to_owned(),
                teil: Leitungsteil::aus(m.roh("teil")).ok_or("Die Leitung wählen.")?,
                griff,
                nr: m.roh("nr").parse().map_err(|_| "Den Punkt als ganze Zahl eingeben.")?,
                ort: if griff == Handgriff::Entfernen { None } else { Some(m.ort_lesen()?) },
            })
        }
        "fuehrung" => Ok(Vorgang::Fuehrung {
            bauteil: m.roh("raum").to_owned(),
            art: Fuehrungsart::aus(m.roh("art")).ok_or("Wählen, wie die Kreise geführt werden.")?,
        }),
        _ => Err("Diese Maske gehört nicht zur Fußbodenheizung.".into()),
    }
}

/// Text zu einem Wert, der fehlen darf.
fn oder_offen(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    v.map_or("offen".into(), |v| format!("{} {einheit}", zahl(v, stellen)))
}
fn raumwerte(s: &Raumstand, r: &Raumheizung, l: Option<&Raumleistung>, b: &Book) -> Vec<String> {
    let cm = |v: f64| format!("{} cm", zahl(v * 100., 1));
    let mut out = vec![
        format!("{} · {} · {}", s.name, b.level_label(s.ebene, 0, false), r.nutzung.titel()),
        format!(
            "Raum {} m² · belegbar {} m² · belegt {} m²",
            zahl(s.raumflaeche, 2),
            zahl(s.belegbar, 2),
            zahl(s.belegt, 2)
        ),
    ];
    if !s.einbauten.is_empty() {
        let mut namen: Vec<&str> = s.einbauten.iter().map(|e| e.name.as_str()).collect();
        namen.dedup();
        out.push(format!("Ohne Rohr: {}", namen.join(", ")));
    }
    let rand = r.randzone.as_ref().map_or(String::new(), |z| format!(" · Randzone {} m mit {}", zahl(z.breite, 2), cm(z.abstand)));
    out.push(format!("Verlegeabstand {}{rand}", cm(r.abstand)));
    if !s.fugen.is_empty() {
        let laenge: f64 = s.fugen.iter().map(|f| f[0].dist(f[1])).sum();
        out.push(format!("Bewegungsfugen {} m", zahl(laenge, 2)));
    }
    for k in &s.kreise {
        let nr = k.nummer.as_ref().map_or(String::new(), |n| format!(" · Nr. {n}"));
        let art = match (k.veraltet, k.von_hand) {
            (true, _) => " · veraltet",
            (_, true) => " · von Hand geführt",
            _ => "",
        };
        out.push(format!(
            "{}{nr}: {} · {} m² · {}{art}",
            k.kennung,
            if k.bogenfehler { "Biegeradius nicht möglich".to_owned() } else { k.gesamtlaenge.map_or_else(|| format!("{} m im Raum, Anbindung offen", zahl(k.feldlaenge, 1)), |l| format!("{} m", zahl(l, 1))) },
            zahl(k.flaeche, 2),
            cm(k.abstand)
        ));
    }
    if let Some(a) = &s.aufbau {
        let belag: Vec<String> = a.belag.iter().map(|(n, d)| format!("{n} {} mm", zahl(d * 1000., 0))).collect();
        let darueber = if belag.is_empty() { String::new() } else { format!(" · darüber {}", belag.join(", ")) };
        out.push(format!("Boden {}: {} {} mm{darueber}", a.typ, a.estrich, zahl(a.dicke * 1000., 0)));
    }
    let Some(l) = l else { return out };
    for z in &l.zonen {
        let zone = if z.zone == Zone::Rand { "Randzone: " } else { "" };
        let woher = if z.gerechnet { "aus dem Bodenaufbau" } else { "vom Hersteller" };
        let kennwert = z.kennwert.map_or("K_H offen".into(), |k| format!("K_H {} W/(m²K) {woher}", zahl(k, 2)));
        let boden = match (z.boden, z.boden_max) {
            (Some(t), Some(max)) => format!("Boden im Mittel {} °C, zulässig {} °C", zahl(t, 1), zahl(max, 1)),
            (t, _) => format!("Boden im Mittel {}", oder_offen(t, 1, "°C")),
        };
        out.push(format!("{zone}{kennwert} · {} · {boden}", oder_offen(z.stromdichte, 1, "W/m²")));
    }
    let anteil = l.deckung.as_ref().and_then(|d| d.anteil).map_or(String::new(), |a| format!(" · Deckung {} %", zahl(a, 0)));
    out.push(format!(
        "Leistung {} · Heizlast {}{anteil}",
        oder_offen(l.leistung(), 1, "W"),
        oder_offen(l.heizlast, 1, "W")
    ));
    out
}

/// Übersicht mit Kennzahlen, Bauteilen und offenen Punkten.
fn bericht(d: &Doc, b: &Book) -> Bericht<Vorgang> {
    let f = &b.fussbodenheizung;
    let v = verlegung(d, b);
    let l = leistungen(d, b, &v);
    let mut out = Bericht { befunde: v.befunde(), ..Bericht::default() };
    out.befunde.extend(l.iter().flat_map(|l| l.befunde.iter().cloned()));
    out.befunde.sort_by_key(|b| b.stufe);
    if !v.raeume.is_empty() {
        let kreise: usize = v.raeume.iter().map(|r| r.kreise.len()).sum();
        out.kopf.push(match v.raeume.len() {
            1 => "1 Raum".into(),
            n => format!("{n} Räume"),
        });
        out.kopf.push(if kreise == 1 { "1 Kreis".into() } else { format!("{kreise} Kreise") });
        out.kopf.push(format!("Belegt {} m²", zahl(v.raeume.iter().map(|r| r.belegt).sum(), 2)));
        let rohr: Option<f64> = v.raeume.iter().map(Raumstand::rohrlaenge).sum();
        out.kopf.push(format!("Rohr {}", oder_offen(rohr, 1, "m")));
        let leistung: Option<f64> = l.iter().map(Raumleistung::leistung).sum();
        out.kopf.push(format!("Leistung {}", oder_offen(leistung, 0, "W")));
    }
    let mut neu = |kennung: String, titel: String, werte: Vec<String>, aendern: Maske| {
        let entfernen = Some(Vorgang::Entfernen { bauteil: kennung.clone() });
        out.bauteile.push(Eintrag { kennung, titel, werte, aendern: Some(aendern), entfernen });
    };
    for s in &v.raeume {
        let Some(r) = f.raeume.get(&s.id) else { continue };
        let l = l.iter().find(|l| l.id == s.id);
        neu(s.kennung.clone(), r.titel(s.id), raumwerte(s, r, l, b), raummaske(Some(s.id), r, d, b));
    }
    for (id, x) in &f.verteiler {
        let kreise = v.verteiler.iter().find(|s| s.id == *id).map_or(0, |s| s.kreise);
        let masse = format!(
            "{} · {} × {} × {} cm · {}",
            b.level_label(x.ebene, 0, false),
            zahl(x.breite * 100., 1),
            zahl(x.tiefe * 100., 1),
            zahl(x.hoehe * 100., 1),
            if kreise == 1 { "1 Kreis".to_owned() } else { format!("{kreise} Kreise") }
        );
        neu(verteilerkennung(*id), x.titel(*id), vec![masse], verteilermaske(Some((*id, x)), b));
    }
    let vorgaben = vorgabenmaske(&f.vorgaben, &v);
    if f.vorgaben != Vorgaben::default() {
        let mut werte: Vec<String> = Vec::new();
        for ((_, name), w) in GRENZEN.iter().zip(f.vorgaben.grenzen()) {
            if let Some(w) = w {
                werte.push(format!("{name}: {} · Quelle: {}", komma(w.wert), w.beleg.text()));
            }
        }
        if let Some(r) = &f.vorgaben.rohr {
            let masse = format!("{} × {} mm", zahl(r.aussen * 1000., 1), zahl(r.wand * 1000., 1));
            let radius = oder_offen(r.radius_mm, 2, "mm");
            werte.push(format!("Feldbögen mit Mindestbiegeradius {radius}. Anbindung als Achslänge, Übergänge separat prüfen."));
            werte.push(format!("Heizrohr {} {masse} · Quelle: {}", r.bezeichnung.trim(), r.beleg.text()));
        }
        for s in &f.vorgaben.stoffe {
            werte.push(format!("{}: {} W/(mK) · Quelle: {}", s.stoff.trim(), komma(s.wert), s.beleg.text()));
        }
        let (kennung, titel) = ("Vorgaben".to_owned(), "Vorgaben".to_owned());
        out.bauteile.push(Eintrag { kennung: kennung.clone(), titel, werte, aendern: Some(vorgaben.clone().fuer(kennung)), entfernen: None });
    }
    out.neu.push(("Raum beheizen …", raummaske(None, &neuer_raum(b), d, b)));
    out.neu.push(("Neuer Verteiler …", verteilermaske(None, b)));
    out.neu.push(("Vorgaben …", vorgaben));
    if v.raeume.iter().any(|r| !r.kreise.is_empty()) {
        out.neu.push(("Rohr verschieben …", punktmaske(&v)));
        out.neu.push(("Rohrführung …", fuehrungsmaske(b)));
    }
    out
}
