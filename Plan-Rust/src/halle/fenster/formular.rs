//! Eingabeformulare für genau eine Änderung, mit Vorschau. Zahlen bleiben
//! Text, bis sie lesbar sind. Startwerte sind Vorschläge, keine Normwerte.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::stuetze::Profilreihe;

/// Raster für Klicks im Grundriss.
const RASTER: f64 = 0.05;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}
fn anzahl_lesen(t: &str, name: &str) -> R<usize> {
    t.trim().parse().map_err(|_| format!("{name} als ganze Zahl eingeben."))
}
/// Kürzeste Schreibweise, mindestens zwei Nachkommastellen.
fn komma(v: f64) -> String {
    let kurz = zahl(v, 6);
    let kurz = kurz.trim_end_matches('0');
    let stellen = kurz.split(',').nth(1).map_or(0, str::len).max(2);
    zahl(v, stellen)
}
fn punkt_text(p: Pt) -> String {
    format!("{}; {}", komma(p.x), komma(p.y))
}
/// Ein Punkt, x und y durch Strichpunkt getrennt.
fn punkt_lesen(t: &str, name: &str) -> R<Pt> {
    if t.trim().is_empty() {
        return Err(format!("{name} im Grundriss anklicken oder als „x; y“ eingeben."));
    }
    let (x, y) = t.split_once(';').ok_or_else(|| format!("{name} als „x; y“ in Metern eingeben."))?;
    Ok(Pt::new(zahl_lesen(x, name)?, zahl_lesen(y, name)?))
}
fn raster(p: Pt) -> Pt {
    let r = |v: f64| ((v / RASTER).round() * RASTER * 1e3).round() / 1e3;
    Pt::new(r(p.x), r(p.y))
}

/// Querschnitt als Text: „40 × 40“ in cm, „Ø 30“ oder „HEB 300“.
fn querschnitt_lesen(t: &str, name: &str) -> R<Querschnitt> {
    let klein = t.trim().trim_end_matches("cm").trim().to_lowercase();
    let fehler = || format!("{name} als „40 × 40“ oder „Ø 30“ in cm oder als „HEB 300“ eingeben.");
    let cm = |t: &str| zahl_lesen(t, name).map(|v| v / 100.).map_err(|_| fehler());
    for (wort, reihe) in [("hea", Profilreihe::Hea), ("heb", Profilreihe::Heb)] {
        if let Some(n) = klein.strip_prefix(wort) {
            return Ok(Querschnitt::Profil { reihe, nenn: n.trim().parse().map_err(|_| fehler())? });
        }
    }
    if let Some(d) = klein.strip_prefix('ø') {
        return Ok(Querschnitt::Rund { durchmesser: cm(d)? });
    }
    let (b, h) = klein.split_once(['×', 'x', '*']).ok_or_else(fehler)?;
    Ok(Querschnitt::Rechteck { breite: cm(b)?, tiefe: cm(h)? })
}

/// Querschnitt und Baustoff. Ein unveränderter Text behält das genaue Maß.
#[derive(Clone, Debug, PartialEq)]
struct Stabform {
    text: String,
    stoff: String,
    genau: Querschnitt,
}
impl Stabform {
    fn aus(s: &Stab) -> Self {
        Self { text: s.querschnitt.text(), stoff: s.stoff.clone(), genau: s.querschnitt.clone() }
    }
    fn neu(breite: f64, tiefe: f64) -> Self {
        Self::aus(&Stab { querschnitt: Querschnitt::Rechteck { breite, tiefe }, stoff: "B".into() })
    }
    fn lesen(&self, name: &str) -> R<Stab> {
        let querschnitt =
            if self.text == self.genau.text() { self.genau.clone() } else { querschnitt_lesen(&self.text, name)? };
        Ok(Stab { querschnitt, stoff: self.stoff.clone() })
    }
}

/// Grenzmaß oder Herstellerangabe. Leer bleibt sie offen.
#[derive(Clone, Debug, Default, PartialEq)]
struct Vorgabeform {
    wert: String,
    quelle: String,
    stand: String,
}
impl Vorgabeform {
    fn aus(v: Option<&Vorgabe>) -> Self {
        v.map_or_else(Self::default, |v| Self { wert: komma(v.wert), quelle: v.quelle.clone(), stand: v.stand.clone() })
    }
    fn lesen(&self, name: &str) -> R<Option<Vorgabe>> {
        if [&self.wert, &self.quelle, &self.stand].iter().all(|t| t.trim().is_empty()) {
            return Ok(None);
        }
        Ok(Some(Vorgabe {
            wert: zahl_lesen(&self.wert, name)?,
            quelle: self.quelle.trim().into(),
            stand: self.stand.trim().into(),
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Art {
    Offen,
    Sandwich,
    Trapezblech,
    /// Wandtafel in der Wand, Hohldiele im Dach.
    Beton,
}

#[derive(Clone, Debug, PartialEq)]
struct Huellenform {
    art: Art,
    dicke: String,
    aussen: String,
    innen: String,
    kern: String,
    ueberdeckung: String,
    /// Flächengewicht oder Hohlraumanteil nach Hersteller.
    vorgabe: Vorgabeform,
    breite: String,
    laenge: String,
    fuge: String,
    stehend: bool,
}
impl Huellenform {
    /// Vorschlag zur gewählten Art, keine Herstellerangabe.
    fn neu(art: Art, dach: bool) -> Self {
        let [dicke, breite, laenge, fuge] = match (art, dach) {
            (Art::Sandwich | Art::Offen, _) => ["0,12", "1,00", "12,00", "0,00"],
            (Art::Trapezblech, false) => ["0,04", "1,00", "12,00", "0,00"],
            (Art::Trapezblech, true) => ["0,135", "1,00", "12,50", "0,00"],
            (Art::Beton, false) => ["0,20", "2,50", "8,00", "0,02"],
            (Art::Beton, true) => ["0,20", "1,20", "8,00", "0,02"],
        };
        Self {
            art,
            dicke: dicke.into(),
            aussen: if art == Art::Trapezblech { "0,75" } else { "0,60" }.into(),
            innen: "0,50".into(),
            kern: "M".into(),
            ueberdeckung: if dach { "0,20" } else { "0,00" }.into(),
            vorgabe: Vorgabeform::default(),
            breite: breite.into(),
            laenge: laenge.into(),
            fuge: fuge.into(),
            stehend: art == Art::Beton && !dach,
        }
    }
    fn aus(h: Option<&Huelle>, dach: bool) -> Self {
        let Some(h) = h else { return Self::neu(Art::Offen, dach) };
        let mut f = Self::neu(Art::Offen, dach);
        f.dicke = komma(h.aufbau.dicke());
        match &h.aufbau {
            Aufbau::Sandwich { blech_aussen_mm, blech_innen_mm, kern, .. } => {
                f.art = Art::Sandwich;
                (f.aussen, f.innen, f.kern) = (komma(*blech_aussen_mm), komma(*blech_innen_mm), kern.clone());
            }
            Aufbau::Trapezblech { blech_mm, ueberdeckung, gewicht, .. } => {
                f.art = Art::Trapezblech;
                (f.aussen, f.ueberdeckung) = (komma(*blech_mm), komma(*ueberdeckung));
                f.vorgabe = Vorgabeform::aus(gewicht.as_ref());
            }
            Aufbau::Wandtafel { .. } => f.art = Art::Beton,
            Aufbau::Hohldiele { hohlanteil, .. } => {
                f.art = Art::Beton;
                f.vorgabe = Vorgabeform::aus(hohlanteil.as_ref());
            }
        }
        (f.breite, f.laenge, f.fuge) = (komma(h.breite), komma(h.laenge), komma(h.fuge));
        f.stehend = h.verlegung == Verlegung::Stehend;
        f
    }
    fn lesen(&self, dach: bool) -> R<Option<Huelle>> {
        let wo = if dach { "Dach" } else { "Wand" };
        let z = |t: &str, name: &str| zahl_lesen(t, &format!("{wo}: {name}"));
        let dicke = || z(&self.dicke, "Dicke");
        let aufbau = match self.art {
            Art::Offen => return Ok(None),
            Art::Sandwich => Aufbau::Sandwich {
                dicke: dicke()?,
                blech_aussen_mm: z(&self.aussen, "Blechdicke außen")?,
                blech_innen_mm: z(&self.innen, "Blechdicke innen")?,
                kern: self.kern.clone(),
            },
            Art::Trapezblech => Aufbau::Trapezblech {
                profilhoehe: z(&self.dicke, "Profilhöhe")?,
                blech_mm: z(&self.aussen, "Blechdicke")?,
                ueberdeckung: z(&self.ueberdeckung, "Überdeckung")?,
                gewicht: self.vorgabe.lesen(&format!("{wo}: Flächengewicht"))?,
            },
            Art::Beton if dach => {
                Aufbau::Hohldiele { dicke: dicke()?, hohlanteil: self.vorgabe.lesen("Dach: Hohlraumanteil")? }
            }
            Art::Beton => Aufbau::Wandtafel { dicke: dicke()? },
        };
        Ok(Some(Huelle {
            aufbau,
            breite: z(&self.breite, "Baubreite")?,
            laenge: z(&self.laenge, "Größte Länge")?,
            fuge: z(&self.fuge, "Fuge")?,
            verlegung: if self.stehend && !dach { Verlegung::Stehend } else { Verlegung::Liegend },
        }))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Oeffnungsform {
    seite: Seite,
    /// Abstand, Unterkante, Breite, Höhe.
    zahlen: [String; 4],
}

#[derive(Clone, Debug, PartialEq)]
struct Hallenform {
    id: Option<u32>,
    name: String,
    ebene: usize,
    ursprung: String,
    drehung: String,
    anzahl: String,
    abstand: String,
    breite: String,
    hoehe: String,
    giebelfelder: String,
    stuetze: Stabform,
    binder: Stabform,
    wand: Huellenform,
    dach: Huellenform,
    oeffnungen: Vec<Oeffnungsform>,
}
impl Hallenform {
    fn aus(id: u32, a: &Hallenangabe) -> Self {
        let Achsfolge::Abstand { anzahl, abstand } = &a.achsen;
        Self {
            id: Some(id),
            name: a.name.clone(),
            ebene: a.ebene,
            ursprung: punkt_text(a.ursprung),
            drehung: komma(a.drehung),
            anzahl: anzahl.to_string(),
            abstand: komma(*abstand),
            breite: komma(a.breite),
            hoehe: komma(a.hoehe),
            giebelfelder: a.giebelfelder.to_string(),
            stuetze: Stabform::aus(&a.stuetze),
            binder: Stabform::aus(&a.binder),
            wand: Huellenform::aus(a.wand.as_ref(), false),
            dach: Huellenform::aus(a.dach.as_ref(), true),
            oeffnungen: a
                .oeffnungen
                .iter()
                .map(|o| Oeffnungsform { seite: o.seite, zahlen: [o.von, o.unten, o.breite, o.hoehe].map(komma) })
                .collect(),
        }
    }
    fn angabe(&self) -> R<Hallenangabe> {
        let mut oeffnungen = Vec::new();
        for (i, o) in self.oeffnungen.iter().enumerate() {
            let z = |k: usize, was: &str| zahl_lesen(&o.zahlen[k], &format!("Öffnung {}: {was}", i + 1));
            oeffnungen.push(Oeffnung {
                seite: o.seite,
                von: z(0, "Abstand")?,
                unten: z(1, "Unterkante")?,
                breite: z(2, "Breite")?,
                hoehe: z(3, "Höhe")?,
            });
        }
        Ok(Hallenangabe {
            name: self.name.trim().into(),
            ebene: self.ebene,
            ursprung: punkt_lesen(&self.ursprung, "Achspunkt der ersten Stütze")?,
            drehung: zahl_lesen(&self.drehung, "Drehung")?,
            achsen: Achsfolge::Abstand {
                anzahl: anzahl_lesen(&self.anzahl, "Anzahl der Rahmen")?,
                abstand: zahl_lesen(&self.abstand, "Rahmenabstand")?,
            },
            breite: zahl_lesen(&self.breite, "Spannweite")?,
            hoehe: zahl_lesen(&self.hoehe, "Stützenhöhe")?,
            stuetze: self.stuetze.lesen("Stütze")?,
            binder: self.binder.lesen("Binder")?,
            giebelfelder: anzahl_lesen(&self.giebelfelder, "Giebelfelder")?,
            wand: self.wand.lesen(false)?,
            dach: self.dach.lesen(true)?,
            oeffnungen,
        })
    }
}

/// Reihe von Stellplätzen: Anfang, Richtung, Anzahl, Breite, Länge.
type Reihenform = [String; 5];
/// Fahrgasse: von, bis, Breite.
type Gassenform = [String; 3];
#[derive(Clone, Debug, PartialEq)]
struct Stuetzenform {
    /// Anfang, Richtung, Anzahl, Abstand.
    zahlen: [String; 4],
    stab: Stabform,
}

/// Welches Punktfeld der nächste Klick füllt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ziel {
    Reihe(usize),
    GasseVon(usize),
    GasseBis(usize),
    Stuetze(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct Garagenform {
    id: Option<u32>,
    name: String,
    ebene: usize,
    reihen: Vec<Reihenform>,
    gassen: Vec<Gassenform>,
    stuetzen: Vec<Stuetzenform>,
    rampe: Option<crate::erschliessung::Bauteil>,
    abhaengung: String,
    /// In der Reihenfolge von [`Vorgaben::liste`].
    vorgaben: [Vorgabeform; 4],
    ziel: Ziel,
}
impl Garagenform {
    fn aus(id: u32, a: &Garagenangabe) -> Self {
        Self {
            id: Some(id),
            name: a.name.clone(),
            ebene: a.ebene,
            reihen: a
                .reihen
                .iter()
                .map(|r| [punkt_text(r.anfang), komma(r.richtung), r.anzahl.to_string(), komma(r.breite), komma(r.laenge)])
                .collect(),
            gassen: a.gassen.iter().map(|g| [punkt_text(g.von), punkt_text(g.bis), komma(g.breite)]).collect(),
            stuetzen: a
                .stuetzen
                .iter()
                .map(|s| Stuetzenform {
                    zahlen: [punkt_text(s.anfang), komma(s.richtung), s.anzahl.to_string(), komma(s.abstand)],
                    stab: Stabform::aus(&s.stab),
                })
                .collect(),
            rampe: a.rampe,
            abhaengung: komma(a.abhaengung),
            vorgaben: a.vorgaben.liste().map(|x| Vorgabeform::aus(x.1)),
            ziel: Ziel::Reihe(0),
        }
    }
    fn angabe(&self) -> R<Garagenangabe> {
        let mut reihen = Vec::new();
        for (i, [anfang, richtung, anzahl, breite, laenge]) in self.reihen.iter().enumerate() {
            let n = |t: &str| format!("Stellplatzreihe {}: {t}", i + 1);
            reihen.push(Stellplatzreihe {
                anfang: punkt_lesen(anfang, &n("Anfang"))?,
                richtung: zahl_lesen(richtung, &n("Richtung"))?,
                anzahl: anzahl_lesen(anzahl, &n("Anzahl"))?,
                breite: zahl_lesen(breite, &n("Breite"))?,
                laenge: zahl_lesen(laenge, &n("Länge"))?,
            });
        }
        let mut gassen = Vec::new();
        for (i, [von, bis, breite]) in self.gassen.iter().enumerate() {
            let n = |t: &str| format!("Fahrgasse {}: {t}", i + 1);
            gassen.push(Fahrgasse {
                von: punkt_lesen(von, &n("Anfang"))?,
                bis: punkt_lesen(bis, &n("Ende"))?,
                breite: zahl_lesen(breite, &n("Breite"))?,
            });
        }
        let mut stuetzen = Vec::new();
        for (i, s) in self.stuetzen.iter().enumerate() {
            let n = |t: &str| format!("Stützenreihe {}: {t}", i + 1);
            let [anfang, richtung, anzahl, abstand] = &s.zahlen;
            stuetzen.push(Stuetzenreihe {
                anfang: punkt_lesen(anfang, &n("Anfang"))?,
                richtung: zahl_lesen(richtung, &n("Richtung"))?,
                anzahl: anzahl_lesen(anzahl, &n("Anzahl"))?,
                abstand: zahl_lesen(abstand, &n("Achsabstand"))?,
                stab: s.stab.lesen(&n("Querschnitt"))?,
            });
        }
        let namen = Vorgaben::default().liste().map(|x| x.0);
        let v = |i: usize| self.vorgaben[i].lesen(namen[i]);
        Ok(Garagenangabe {
            name: self.name.trim().into(),
            ebene: self.ebene,
            reihen,
            gassen,
            stuetzen,
            rampe: self.rampe,
            abhaengung: zahl_lesen(&self.abhaengung, "Höhe für Leitungen")?,
            vorgaben: Vorgaben { platzbreite: v(0)?, platzlaenge: v(1)?, gassenbreite: v(2)?, lichte_hoehe: v(3)? },
        })
    }
    fn zielfeld(&mut self) -> Option<&mut String> {
        match self.ziel {
            Ziel::Reihe(i) => self.reihen.get_mut(i).map(|r| &mut r[0]),
            Ziel::GasseVon(i) => self.gassen.get_mut(i).map(|g| &mut g[0]),
            Ziel::GasseBis(i) => self.gassen.get_mut(i).map(|g| &mut g[1]),
            Ziel::Stuetze(i) => self.stuetzen.get_mut(i).map(|s| &mut s.zahlen[0]),
        }
    }
    fn zielpunkt(&self) -> Option<&String> {
        match self.ziel {
            Ziel::Reihe(i) => self.reihen.get(i).map(|r| &r[0]),
            Ziel::GasseVon(i) => self.gassen.get(i).map(|g| &g[0]),
            Ziel::GasseBis(i) => self.gassen.get(i).map(|g| &g[1]),
            Ziel::Stuetze(i) => self.stuetzen.get(i).map(|s| &s.zahlen[0]),
        }
    }
    fn zielname(&self) -> String {
        match self.ziel {
            Ziel::Reihe(i) => format!("den Anfang der Stellplatzreihe {}", i + 1),
            Ziel::GasseVon(i) => format!("den Anfang der Fahrgasse {}", i + 1),
            Ziel::GasseBis(i) => format!("das Ende der Fahrgasse {}", i + 1),
            Ziel::Stuetze(i) => format!("die erste Stütze der Reihe {}", i + 1),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Halle(Box<Hallenform>),
    Garage(Box<Garagenform>),
    /// Nur Bestätigung mit Vorschau.
    Auftrag { titel: String, aktion: &'static str, auftrag: Auftrag },
}

pub(crate) struct Formular {
    eingabe: Eingabe,
    start: Eingabe,
}
impl Formular {
    fn neu(eingabe: Eingabe) -> Self {
        Self { start: eingabe.clone(), eingabe }
    }
    pub(super) fn auftrag(titel: String, aktion: &'static str, auftrag: Auftrag) -> Self {
        Self::neu(Eingabe::Auftrag { titel, aktion, auftrag })
    }
    pub(super) fn halle_neu(ebene: usize, punkt: Option<Pt>) -> Self {
        let t = String::from;
        let mut f = Self::neu(Eingabe::Halle(Box::new(Hallenform {
            id: None,
            name: String::new(),
            ebene,
            ursprung: String::new(),
            drehung: t("0,00"),
            anzahl: t("6"),
            abstand: t("6,00"),
            breite: t("15,00"),
            hoehe: t("6,00"),
            giebelfelder: t("3"),
            stuetze: Stabform::neu(0.4, 0.4),
            binder: Stabform::neu(0.3, 0.9),
            wand: Huellenform::neu(Art::Sandwich, false),
            dach: Huellenform::neu(Art::Trapezblech, true),
            oeffnungen: Vec::new(),
        })));
        if let Some(p) = punkt {
            f.klick(p);
        }
        f
    }
    pub(super) fn garage_neu(ebene: usize, punkt: Option<Pt>) -> Self {
        let mut f = Self::neu(Eingabe::Garage(Box::new(Garagenform {
            id: None,
            name: String::new(),
            ebene,
            reihen: vec![neue_reihe()],
            gassen: Vec::new(),
            stuetzen: Vec::new(),
            rampe: None,
            abhaengung: "0,00".into(),
            vorgaben: Default::default(),
            ziel: Ziel::Reihe(0),
        })));
        if let Some(p) = punkt {
            f.klick(p);
        }
        f
    }
    /// Formular mit den Angaben eines vorhandenen Bauteils.
    pub(super) fn vorhanden(b: &Book, bauteil: Bauteil) -> Option<Self> {
        let h = &b.hallenbau;
        Some(Self::neu(match bauteil {
            Bauteil::Halle(id) => Eingabe::Halle(Box::new(Hallenform::aus(id, &h.hallen.get(&id)?.angabe))),
            Bauteil::Garage(id) => Eingabe::Garage(Box::new(Garagenform::aus(id, &h.garagen.get(&id)?.angabe))),
        }))
    }

    pub(super) fn geaendert(&self) -> bool {
        match (&self.eingabe, &self.start) {
            // Das Ziel des nächsten Klicks ist keine Eingabe.
            (Eingabe::Garage(a), Eingabe::Garage(b)) => {
                Garagenform { ziel: b.ziel, ..(**a).clone() } != **b
            }
            (a, b) => a != b,
        }
    }
    pub(super) fn gelesen(&self) -> R<Auftrag> {
        match &self.eingabe {
            Eingabe::Halle(f) => Ok(Auftrag::Halle { bauteil: f.id.map(Bauteil::Halle), angabe: f.angabe()? }),
            Eingabe::Garage(f) => Ok(Auftrag::Garage { bauteil: f.id.map(Bauteil::Garage), angabe: f.angabe()? }),
            Eingabe::Auftrag { auftrag, .. } => Ok(auftrag.clone()),
        }
    }
    pub(super) fn ebene(&self) -> Option<usize> {
        match &self.eingabe {
            Eingabe::Halle(f) => Some(f.ebene),
            Eingabe::Garage(f) => Some(f.ebene),
            Eingabe::Auftrag { .. } => None,
        }
    }
    /// Punkt, den der nächste Klick versetzt.
    pub(super) fn punkt(&self) -> Option<Pt> {
        match &self.eingabe {
            Eingabe::Halle(f) => punkt_lesen(&f.ursprung, "").ok(),
            Eingabe::Garage(f) => punkt_lesen(f.zielpunkt()?, "").ok(),
            Eingabe::Auftrag { .. } => None,
        }
    }
    pub(super) fn klickhinweis(&self) -> String {
        match &self.eingabe {
            Eingabe::Halle(_) => "Klick setzt den Achspunkt der ersten Stütze im Raster von 5 cm.".into(),
            Eingabe::Garage(f) => format!("Klick setzt {} im Raster von 5 cm.", f.zielname()),
            Eingabe::Auftrag { .. } => String::new(),
        }
    }
    pub(super) fn klick(&mut self, p: Pt) {
        let t = punkt_text(raster(p));
        match &mut self.eingabe {
            Eingabe::Halle(f) => f.ursprung = t,
            Eingabe::Garage(f) => {
                if let Some(x) = f.zielfeld() {
                    *x = t;
                }
                // Nach dem Anfang einer Fahrgasse folgt ihr Ende.
                if let Ziel::GasseVon(i) = f.ziel {
                    f.ziel = Ziel::GasseBis(i);
                }
            }
            Eingabe::Auftrag { .. } => {}
        }
    }
}
fn neue_reihe() -> Reihenform {
    ["", "0,00", "5", "2,50", "5,00"].map(String::from)
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Auftrag { aktion, .. } => *aktion,
        _ => "Übernehmen",
    };
    ScrollArea::vertical()
        .id_salt("halle-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Halle(x) => hallenfelder(ui, u.book, x),
                Eingabe::Garage(x) => garagenfelder(ui, u.book, x),
                Eingabe::Auftrag { titel, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(v)) => {
                    ui.label(txt(format!("Vorschau: {}", v.text)).size(13.).color(TEAL));
                    if let Some(b) = v.bauteil {
                        spalte::kennwerte(ui, &v.book, b);
                    }
                    for b in &v.befunde {
                        ui.label(txt(format!("{}.", b.text)).size(13.).color(WARNUNG));
                    }
                }
                Some(Err(g)) => {
                    // Ein eben geöffnetes Formular ist noch kein Fehler.
                    let farbe = if f.geaendert() { WARNUNG } else { SUB };
                    ui.label(txt(g.as_str()).size(13.).color(farbe));
                }
                None => {}
            }
        });
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        if *verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            return;
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
        let bereit = matches!(bild.vorschau, Some(Ok(_)));
        if ui.add_enabled(bereit, knopf(aktion, true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
    });
    tat
}

fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(300.)).labelled_by(l.id);
}
/// Zwei kurze Felder nebeneinander.
fn paar(ui: &mut Ui, a: (&str, &mut String), b: (&str, &mut String)) {
    ui.horizontal(|ui| {
        for (name, wert) in [a, b] {
            ui.vertical(|ui| {
                ui.set_width(180.);
                let l = ui.label(bold(name, 13.));
                ui.add(TextEdit::singleline(wert).hint_text(name).desired_width(150.)).labelled_by(l.id);
            });
        }
    });
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 15.));
}
fn vorschlag(ui: &mut Ui) {
    ui.label(txt("Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.").color(SUB));
}
fn geschosswahl(ui: &mut Ui, b: &Book, id: &str, wert: &mut usize) {
    let n = b.house.as_ref().map_or(1, |h| h.levels.len());
    ui.label(bold("Geschoss", 13.));
    ComboBox::from_id_salt(id).selected_text(befund::geschoss(b, *wert)).width(300.).show_ui(ui, |ui| {
        for i in 0..n {
            ui.selectable_value(wert, i, befund::geschoss(b, i));
        }
    });
}
fn stoffwahl(ui: &mut Ui, id: &str, wert: &mut String, liste: Vec<(String, String)>) {
    ui.push_id(id, |ui| {
        ComboBox::from_id_salt("stoff").selected_text(stoffname(wert)).width(300.).show_ui(ui, |ui| {
            for (k, name) in liste {
                ui.selectable_value(wert, k, name);
            }
        });
    });
}
fn stabfeld(ui: &mut Ui, id: &str, name: &str, f: &mut Stabform) {
    textfeld(ui, &format!("{name}, Querschnitt in cm oder Profil"), "40 × 40, Ø 30 oder HEB 300", &mut f.text);
    stoffwahl(ui, id, &mut f.stoff, crate::stuetze::tragstoffe().into_iter().map(|s| (s.schluessel, s.name)).collect());
}
fn vorgabefeld(ui: &mut Ui, id: &str, name: &str, f: &mut Vorgabeform) {
    ui.push_id(id, |ui| {
        textfeld(ui, name, "offen", &mut f.wert);
        if !f.wert.trim().is_empty() || !f.quelle.trim().is_empty() || !f.stand.trim().is_empty() {
            paar(ui, ("Quelle", &mut f.quelle), ("Stand der Quelle", &mut f.stand));
        }
    });
}

fn hallenfelder(ui: &mut Ui, b: &Book, f: &mut Hallenform) {
    ui.label(bold(if f.id.is_some() { "Halle ändern" } else { "Neue Halle" }, 18.));
    vorschlag(ui);
    textfeld(ui, "Name", "Name der Halle, wahlweise", &mut f.name);
    geschosswahl(ui, b, "halle-geschoss", &mut f.ebene);
    abschnitt(ui, "Rahmen");
    ui.label(txt("Ein Klick im Grundriss setzt den Achspunkt der ersten Stütze."));
    paar(ui, ("Erste Stütze in m", &mut f.ursprung), ("Drehung in °", &mut f.drehung));
    paar(ui, ("Anzahl der Rahmen", &mut f.anzahl), ("Rahmenabstand in m", &mut f.abstand));
    paar(ui, ("Spannweite in m", &mut f.breite), ("Stützenhöhe in m", &mut f.hoehe));
    ui.label(txt("Die Spannweite zählt zwischen den Stützenachsen, die Höhe bis zur Unterkante der Binder."));
    stabfeld(ui, "halle-stuetze", "Stütze", &mut f.stuetze);
    stabfeld(ui, "halle-binder", "Binder", &mut f.binder);
    textfeld(ui, "Felder je Giebel, dazwischen Giebelstützen", "Anzahl", &mut f.giebelfelder);
    huellenfelder(ui, "Wand", false, &mut f.wand);
    huellenfelder(ui, "Dach", true, &mut f.dach);
    abschnitt(ui, "Tore und Öffnungen");
    let mut weg = None;
    for (i, o) in f.oeffnungen.iter_mut().enumerate() {
        ui.push_id(("oeffnung", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(format!("Öffnung {}", i + 1), 13.));
                ComboBox::from_id_salt("seite").selected_text(o.seite.name()).show_ui(ui, |ui| {
                    for s in Seite::ALLE {
                        ui.selectable_value(&mut o.seite, s, s.name());
                    }
                });
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
            });
            let [von, unten, breite, hoehe] = &mut o.zahlen;
            paar(ui, ("Abstand vom Rand in m", von), ("Unterkante in m", unten));
            paar(ui, ("Breite in m", breite), ("Höhe in m", hoehe));
        });
    }
    if let Some(i) = weg {
        f.oeffnungen.remove(i);
    }
    if ui.button("Öffnung hinzufügen").clicked() {
        f.oeffnungen.push(Oeffnungsform { seite: Seite::Giebel1, zahlen: ["1,00", "0,00", "4,00", "4,50"].map(String::from) });
    }
}

fn huellenfelder(ui: &mut Ui, name: &str, dach: bool, f: &mut Huellenform) {
    abschnitt(ui, name);
    ui.push_id(name, |ui| {
        let mut art = f.art;
        let beton = if dach { "Hohldielen" } else { "Wandtafeln" };
        ui.horizontal_wrapped(|ui| {
            for (a, t) in [
                (Art::Offen, "Noch offen"),
                (Art::Sandwich, "Sandwichpaneel"),
                (Art::Trapezblech, "Trapezblech"),
                (Art::Beton, beton),
            ] {
                ui.radio_value(&mut art, a, t);
            }
        });
        if art != f.art {
            // Eine andere Bauart beginnt mit ihren eigenen Vorschlägen.
            *f = Huellenform::neu(art, dach);
        }
        match f.art {
            Art::Offen => return,
            Art::Sandwich => {
                paar(ui, ("Dicke in m", &mut f.dicke), ("Baubreite in m", &mut f.breite));
                paar(ui, ("Blech außen in mm", &mut f.aussen), ("Blech innen in mm", &mut f.innen));
                ui.label(bold("Dämmkern", 13.));
                let kerne = ["M", "X"].into_iter().map(|k| (k.to_owned(), stoffname(k))).collect();
                stoffwahl(ui, "kern", &mut f.kern, kerne);
            }
            Art::Trapezblech => {
                paar(ui, ("Profilhöhe in m", &mut f.dicke), ("Baubreite in m", &mut f.breite));
                paar(ui, ("Blechdicke in mm", &mut f.aussen), ("Überdeckung am Stoß in m", &mut f.ueberdeckung));
                vorgabefeld(ui, "gewicht", "Flächengewicht in kg/m² nach Hersteller", &mut f.vorgabe);
            }
            Art::Beton => {
                paar(ui, ("Dicke in m", &mut f.dicke), ("Baubreite in m", &mut f.breite));
                if dach {
                    vorgabefeld(ui, "hohl", "Hohlraumanteil in % nach Hersteller", &mut f.vorgabe);
                }
            }
        }
        paar(ui, ("Größte Länge in m", &mut f.laenge), ("Fuge in m", &mut f.fuge));
        if !dach {
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut f.stehend, false, "Liegend");
                ui.radio_value(&mut f.stehend, true, "Stehend");
            });
        }
        ui.label(txt("Die Baubreite reicht von Fuge zu Fuge. Liegende Platten stoßen nur auf einer Stütze oder einem Binder."));
    });
}

/// Knopf, der den nächsten Klick auf dieses Punktfeld lenkt.
fn zielknopf(ui: &mut Ui, text: &str, ziel: &mut Ziel, neu: Ziel) {
    if ui.add(SelectableLabel::new(*ziel == neu, text)).clicked() {
        *ziel = neu;
    }
}

fn garagenfelder(ui: &mut Ui, b: &Book, f: &mut Garagenform) {
    ui.label(bold(if f.id.is_some() { "Tiefgarage ändern" } else { "Neue Tiefgarage" }, 18.));
    vorschlag(ui);
    textfeld(ui, "Name", "Name der Tiefgarage, wahlweise", &mut f.name);
    geschosswahl(ui, b, "garage-geschoss", &mut f.ebene);

    abschnitt(ui, "Stellplätze");
    ui.label(txt("Eine Reihe läuft vom Anfang in ihre Richtung, die Plätze liegen rechts davon. 0° zeigt nach rechts, 90° nach unten."));
    let mut weg = None;
    for (i, [anfang, richtung, anzahl, breite, laenge]) in f.reihen.iter_mut().enumerate() {
        ui.push_id(("reihe", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(format!("Reihe {}", i + 1), 13.));
                zielknopf(ui, "Anfang im Plan setzen", &mut f.ziel, Ziel::Reihe(i));
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
            });
            paar(ui, ("Anfang in m", anfang), ("Richtung in °", richtung));
            paar(ui, ("Breite je Platz in m", breite), ("Länge je Platz in m", laenge));
            textfeld(ui, "Anzahl der Plätze", "Anzahl", anzahl);
        });
    }
    if let Some(i) = weg {
        f.reihen.remove(i);
    }
    if ui.button("Reihe hinzufügen").clicked() {
        // Eine weitere Reihe übernimmt die Maße der letzten.
        let mut neu = f.reihen.last().cloned().unwrap_or_else(neue_reihe);
        neu[0].clear();
        f.reihen.push(neu);
        f.ziel = Ziel::Reihe(f.reihen.len() - 1);
    }

    abschnitt(ui, "Fahrgassen");
    let mut weg = None;
    for (i, [von, bis, breite]) in f.gassen.iter_mut().enumerate() {
        ui.push_id(("gasse", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(format!("Fahrgasse {}", i + 1), 13.));
                zielknopf(ui, "Anfang setzen", &mut f.ziel, Ziel::GasseVon(i));
                zielknopf(ui, "Ende setzen", &mut f.ziel, Ziel::GasseBis(i));
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
            });
            paar(ui, ("Mittellinie von", von), ("Mittellinie bis", bis));
            textfeld(ui, "Breite der Fahrgasse in m", "Breite in m", breite);
        });
    }
    if let Some(i) = weg {
        f.gassen.remove(i);
    }
    if ui.button("Fahrgasse hinzufügen").clicked() {
        f.gassen.push(["", "", "6,00"].map(String::from));
        f.ziel = Ziel::GasseVon(f.gassen.len() - 1);
    }

    abschnitt(ui, "Stützen");
    let mut weg = None;
    for (i, s) in f.stuetzen.iter_mut().enumerate() {
        ui.push_id(("stuetzen", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(format!("Stützenreihe {}", i + 1), 13.));
                zielknopf(ui, "Erste Stütze setzen", &mut f.ziel, Ziel::Stuetze(i));
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
            });
            let [anfang, richtung, anzahl, abstand] = &mut s.zahlen;
            paar(ui, ("Erste Stütze in m", anfang), ("Richtung in °", richtung));
            paar(ui, ("Anzahl der Stützen", anzahl), ("Achsabstand in m", abstand));
            stabfeld(ui, "stab", "Stütze", &mut s.stab);
        });
    }
    if let Some(i) = weg {
        f.stuetzen.remove(i);
    }
    if ui.button("Stützenreihe hinzufügen").clicked() {
        f.stuetzen.push(Stuetzenform { zahlen: ["", "0,00", "1", "5,00"].map(String::from), stab: Stabform::neu(0.3, 0.3) });
        f.ziel = Ziel::Stuetze(f.stuetzen.len() - 1);
    }

    abschnitt(ui, "Zufahrt und Höhe");
    let name = |r: Option<crate::erschliessung::Bauteil>| r.map_or("Noch offen".to_owned(), |r| r.kennung());
    ui.label(bold("Rampe", 13.));
    ComboBox::from_id_salt("garage-rampe").selected_text(name(f.rampe)).width(300.).show_ui(ui, |ui| {
        ui.selectable_value(&mut f.rampe, None, name(None));
        for id in b.erschliessung.rampen.keys() {
            let r = Some(crate::erschliessung::Bauteil::Rampe(*id));
            ui.selectable_value(&mut f.rampe, r, name(r));
        }
    });
    if b.erschliessung.rampen.is_empty() {
        ui.label(txt("Rampen entstehen unter „Erschließung“.").color(SUB));
    }
    textfeld(ui, "Höhe für Leitungen unter der Decke in m", "Höhe in m", &mut f.abhaengung);

    abschnitt(ui, "Projektvorgaben");
    ui.label(txt("Grenzmaße nur mit Quelle eintragen. Ohne Vorgabe vergleicht die Prüfung mit den geplanten Maßen."));
    let namen = Vorgaben::default().liste().map(|x| x.0);
    for (i, v) in f.vorgaben.iter_mut().enumerate() {
        vorgabefeld(ui, &format!("vorgabe-{i}"), &format!("{} in m", namen[i]), v);
    }
}
