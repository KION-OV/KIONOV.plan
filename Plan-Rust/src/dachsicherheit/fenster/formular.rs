//! Eingabeformulare für genau eine Änderung, mit Vorschau. Zahlen bleiben
//! Text, bis sie lesbar sind. Es gibt keine Vorgabewerte für Abstände, Höhen
//! und Breiten. Stellen setzt ein Klick in der Aufsicht.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};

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
fn beleg_lesen(b: &Beleg, was: &str) -> R<Beleg> {
    if b.quelle.trim().is_empty() {
        return Err(format!("{was}: Quelle eingeben."));
    }
    if b.stand.trim().is_empty() {
        return Err(format!("{was}: Stand der Quelle eingeben."));
    }
    Ok(Beleg { quelle: b.quelle.trim().into(), stand: b.stand.trim().into() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Art {
    Anschlagpunkt,
    Seilsystem,
    Gelaender,
    Wartungsweg,
    Schneefang,
}
impl Art {
    pub const ALLE: [Self; 5] =
        [Self::Anschlagpunkt, Self::Seilsystem, Self::Gelaender, Self::Wartungsweg, Self::Schneefang];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Anschlagpunkt => "Anschlagpunkt",
            Self::Seilsystem => "Seilsystem",
            Self::Gelaender => "Geländer",
            Self::Wartungsweg => "Wartungsweg",
            Self::Schneefang => "Schneefang",
        }
    }
    /// Kurzform für den vorgeschlagenen Namen.
    fn kurz(self) -> &'static str {
        match self {
            Self::Anschlagpunkt => "AP",
            Self::Seilsystem => "Seil",
            Self::Wartungsweg => "Weg",
            a => a.titel(),
        }
    }
    fn anleitung(self) -> &'static str {
        match self {
            Self::Anschlagpunkt => "Ort in der Aufsicht anklicken.",
            Self::Seilsystem => "Anschlagpunkte nacheinander anklicken. Ein Klick auf den letzten nimmt ihn weg.",
            Self::Gelaender => "Dachränder anklicken. Ein zweiter Klick nimmt den Rand weg.",
            Self::Wartungsweg => "Wegpunkte nacheinander anklicken.",
            Self::Schneefang => "Anfang und Ende anklicken. Das Ende folgt der Traufe.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Teilform {
    id: String,
    name: String,
    dach: String,
    art: Art,
    /// Höhe des Geländers oder Breite des Wegs.
    mass: String,
    /// Stellen als x und y in Metern.
    orte: Vec<[String; 2]>,
    /// Anschlagpunkte des Seils.
    punkte: Vec<String>,
    strecken: Vec<Strecke>,
}
impl Teilform {
    fn lesen(&self) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name eingeben.".into());
        }
        let ort = |i: usize, name: &str| {
            let o = self.orte.get(i).ok_or_else(|| self.art.anleitung().to_owned())?;
            let p = Pt::new(zahl_lesen(&o[0], &format!("{name}x"))?, zahl_lesen(&o[1], &format!("{name}y"))?);
            // Die Dachfläche ordnet der Vorgang nach der Lage zu.
            Ok::<Ort, String>(Ort::neu((0, 0), p))
        };
        let lage = match self.art {
            Art::Anschlagpunkt => Lage::Anschlagpunkt { ort: ort(0, "Lage ")? },
            Art::Seilsystem => {
                if self.punkte.len() < 2 {
                    return Err("Mindestens zwei Anschlagpunkte anklicken.".into());
                }
                Lage::Seilsystem { punkte: self.punkte.clone() }
            }
            Art::Gelaender => {
                if self.strecken.is_empty() {
                    return Err("Mindestens einen Dachrand anklicken.".into());
                }
                Lage::Gelaender { hoehe: zahl_lesen(&self.mass, "Höhe des Geländers")?, strecken: self.strecken.clone() }
            }
            Art::Wartungsweg => {
                if self.orte.len() < 2 {
                    return Err("Mindestens zwei Wegpunkte anklicken.".into());
                }
                let punkte = (0..self.orte.len()).map(|i| ort(i, &format!("Punkt {} · ", i + 1))).collect::<R<_>>()?;
                Lage::Wartungsweg { breite: zahl_lesen(&self.mass, "Breite des Wegs")?, punkte }
            }
            Art::Schneefang => Lage::Schneefang { von: ort(0, "Anfang ")?, bis: ort(1, "Ende ")? },
        };
        Ok(Vorgang::Bauteil {
            bauteil: Bauteil { id: self.id.clone(), name: self.name.trim().into(), dach: self.dach.clone(), lage },
        })
    }
    fn stelle(p: Pt) -> [String; 2] {
        // Auf Zehntelmillimeter, damit keine langen Zahlen im Feld stehen.
        [p.x, p.y].map(|v| komma((v * 1e4).round() / 1e4 + 0.))
    }
    fn klick(&mut self, bild: &Bild, p: Pt, nah: f64) {
        let Some(d) = bild.daecher.iter().find(|d| d.dach.id == self.dach) else { return };
        let raster = |v: f64| (v * 20.).round() / 20.;
        let q = Pt::new(raster(p.x), raster(p.y));
        // Am Rand kann das Raster neben dem Dach liegen.
        let q = if d.haut.flaeche_an(q).is_some() { q } else { p };
        match self.art {
            Art::Anschlagpunkt => self.orte = vec![Self::stelle(q)],
            Art::Wartungsweg => self.orte.push(Self::stelle(q)),
            Art::Schneefang => {
                if self.orte.len() != 1 {
                    self.orte = vec![Self::stelle(q)];
                    return;
                }
                let von = zahl_lesen(&self.orte[0][0], "").and_then(|x| Ok(Pt::new(x, zahl_lesen(&self.orte[0][1], "")?)));
                let Ok(von) = von else { return };
                // Das Ende liegt im selben Abstand zur Traufe wie der Anfang.
                let rahmen = |f: &crate::baukoerper::dach::Flaeche| {
                    let r = Rahmen::neu(&d.dach, &d.haut.f, f.teil, f.kante).ok()?;
                    Some(r.punkt(r.lokal(q).0, r.lokal(von).1))
                };
                let ende = d.haut.flaeche_an(von).and_then(rahmen).unwrap_or(q);
                self.orte.push(Self::stelle(ende));
            }
            Art::Seilsystem => {
                let punkte = bild.bisher.dach(&self.dach).map_or(&[][..], |d| &d.punkte[..]);
                let treffer = punkte
                    .iter()
                    .filter(|x| x.ort.dist(p) <= nah.max(0.3))
                    .min_by(|a, b| a.ort.dist(p).total_cmp(&b.ort.dist(p)));
                if let Some(x) = treffer {
                    if self.punkte.last() == Some(&x.id) {
                        self.punkte.pop();
                    } else {
                        self.punkte.push(x.id.clone());
                    }
                }
            }
            Art::Gelaender => {
                let mitte = |s: &Strecke| abstand_plan(p, s.von, s.bis);
                if let Some(i) = self.strecken.iter().position(|s| mitte(s) <= nah.max(0.3)) {
                    self.strecken.remove(i);
                    return;
                }
                let rand = d.haut.rand.iter().map(|r| Strecke { von: r.a, bis: r.b });
                let treffer = rand.min_by(|a, b| mitte(a).total_cmp(&mitte(b))).filter(|s| mitte(s) <= nah.max(0.3));
                self.strecken.extend(treffer);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Grenzwerte { dach: String, werte: [(String, Beleg); 4] },
    Bauteil(Box<Teilform>),
    /// Schneefang aus Abstand zur Traufe und zu den Seiten.
    Schneefang { id: String, dach: String, teil: usize, kante: usize, abstand: String, seite: String },
    /// Nur Bestätigung mit Vorschau.
    Vorgang { titel: String, aktion: &'static str, vorgang: Vorgang },
}

pub(crate) struct Formular {
    eingabe: Eingabe,
    start: Eingabe,
}
impl Formular {
    fn neu(eingabe: Eingabe) -> Self {
        Self { start: eingabe.clone(), eingabe }
    }
    pub(super) fn vorgang(titel: String, aktion: &'static str, vorgang: Vorgang) -> Self {
        Self::neu(Eingabe::Vorgang { titel, aktion, vorgang })
    }
    pub(super) fn grenzwerte(b: &Book, dach: &str) -> Self {
        let v = b.dachsicherheit.vorgabe(dach);
        let werte = Grenze::ALLE.map(|g| {
            v.and_then(|v| v.wert(g)).map_or_else(Default::default, |w| (komma(w.wert), w.beleg.clone()))
        });
        Self::neu(Eingabe::Grenzwerte { dach: dach.into(), werte })
    }
    pub(super) fn schneefang(id: String, (dach, teil, kante): (String, usize, usize)) -> Self {
        Self::neu(Eingabe::Schneefang { id, dach, teil, kante, abstand: String::new(), seite: String::new() })
    }
    pub(super) fn bauteil_neu(b: &Book, dach: &str, art: Art) -> Self {
        Self::neu(Eingabe::Bauteil(Box::new(Teilform {
            id: crate::baukoerper::uid(),
            name: super::super::vorschlag::neuer_name(&b.dachsicherheit, art.kurz()),
            dach: dach.into(),
            art,
            mass: String::new(),
            orte: Vec::new(),
            punkte: Vec::new(),
            strecken: Vec::new(),
        })))
    }
    pub(super) fn bauteil(t: &Bauteil) -> Self {
        let stellen = |v: &[&Ort]| v.iter().map(|o| [komma(o.ort.x), komma(o.ort.y)]).collect::<Vec<_>>();
        let mut f = Teilform {
            id: t.id.clone(),
            name: t.name.clone(),
            dach: t.dach.clone(),
            art: Art::Anschlagpunkt,
            mass: String::new(),
            orte: Vec::new(),
            punkte: Vec::new(),
            strecken: Vec::new(),
        };
        match &t.lage {
            Lage::Anschlagpunkt { ort } => f.orte = stellen(&[ort]),
            Lage::Seilsystem { punkte } => (f.art, f.punkte) = (Art::Seilsystem, punkte.clone()),
            Lage::Gelaender { hoehe, strecken } => {
                (f.art, f.mass, f.strecken) = (Art::Gelaender, komma(*hoehe), strecken.clone());
            }
            Lage::Wartungsweg { breite, punkte } => {
                (f.art, f.mass) = (Art::Wartungsweg, komma(*breite));
                f.orte = stellen(&punkte.iter().collect::<Vec<_>>());
            }
            Lage::Schneefang { von, bis } => (f.art, f.orte) = (Art::Schneefang, stellen(&[von, bis])),
        }
        Self::neu(Eingabe::Bauteil(Box::new(f)))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self) -> R<Vorgang> {
        match &self.eingabe {
            Eingabe::Grenzwerte { dach, werte } => {
                let mut v = Vorgabe { dach: dach.clone(), ..Default::default() };
                for (g, (wert, beleg)) in Grenze::ALLE.into_iter().zip(werte) {
                    // Leer heißt offen. Eine Quelle ohne Wert ist unvollständig.
                    if wert.trim().is_empty() && beleg.quelle.trim().is_empty() && beleg.stand.trim().is_empty() {
                        continue;
                    }
                    let wert = zahl_lesen(wert, g.titel())?;
                    v.setzen(g, Some(Wert { wert, beleg: beleg_lesen(beleg, g.titel())? }));
                }
                Ok(Vorgang::Grenzwerte { grenzwerte: v })
            }
            Eingabe::Bauteil(f) => f.lesen(),
            Eingabe::Schneefang { id, dach, teil, kante, abstand, seite } => Ok(Vorgang::SchneefangVorschlagen {
                id: id.clone(),
                dach: dach.clone(),
                teil: *teil,
                kante: *kante,
                abstand: zahl_lesen(abstand, "Abstand zur Traufe")?,
                seite: zahl_lesen(seite, "Abstand zu den Seiten")?,
            }),
            Eingabe::Vorgang { vorgang, .. } => Ok(vorgang.clone()),
        }
    }
    /// Kennung des bearbeiteten Bauteils.
    pub(super) fn bauteil_id(&self) -> Option<&str> {
        match &self.eingabe {
            Eingabe::Bauteil(f) => Some(&f.id),
            _ => None,
        }
    }
    pub(super) fn flaeche(&self) -> Option<(String, usize, usize)> {
        match &self.eingabe {
            Eingabe::Schneefang { dach, teil, kante, .. }
            | Eingabe::Vorgang { vorgang: Vorgang::PunkteVorschlagen { dach, teil, kante, .. }, .. } => {
                Some((dach.clone(), *teil, *kante))
            }
            _ => None,
        }
    }
    /// Bereits gesetzte Stellen, solange die Vorschau noch nicht steht.
    pub(super) fn stellen(&self) -> Vec<Pt> {
        let Eingabe::Bauteil(f) = &self.eingabe else { return Vec::new() };
        f.orte.iter().filter_map(|o| Some(Pt::new(zahl_lesen(&o[0], "").ok()?, zahl_lesen(&o[1], "").ok()?))).collect()
    }
    pub(super) fn strecken(&self) -> &[Strecke] {
        match &self.eingabe {
            Eingabe::Bauteil(f) => &f.strecken,
            _ => &[],
        }
    }
    pub(super) fn seilpunkte(&self) -> &[String] {
        match &self.eingabe {
            Eingabe::Bauteil(f) => &f.punkte,
            _ => &[],
        }
    }
    pub(super) fn klick(&mut self, bild: &Bild, p: Pt, nah: f64) {
        match &mut self.eingabe {
            Eingabe::Bauteil(f) => f.klick(bild, p, nah),
            Eingabe::Schneefang { dach, teil, kante, .. }
            | Eingabe::Vorgang { vorgang: Vorgang::PunkteVorschlagen { dach, teil, kante, .. }, .. } => {
                if let Some(f) = bild.flaeche(p) {
                    (*dach, *teil, *kante) = f;
                }
            }
            _ => {}
        }
    }
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Vorgang { aktion, .. } => *aktion,
        _ => "Übernehmen",
    };
    ScrollArea::vertical()
        .id_salt("dachsicherheit-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Grenzwerte { dach, werte } => grenzfelder(ui, u.book, dach, werte),
                Eingabe::Bauteil(t) => teilfelder(ui, u.book, bild, t),
                Eingabe::Schneefang { dach, teil, kante, abstand, seite, .. } => {
                    ui.label(bold("Schneefang vorschlagen", 18.));
                    ui.label(txt(flaechenname(u.book, dach, (*teil, *kante))));
                    textfeld(ui, "Abstand zur Traufe, in der Dachfläche gemessen", "Abstand zur Traufe in m", abstand);
                    textfeld(ui, "Abstand zu Dachkanten, Gauben und Modulen", "Abstand zu den Seiten in m", seite);
                    ui.label(txt("Ein Klick in der Aufsicht wählt eine andere Dachfläche."));
                }
                Eingabe::Vorgang { titel, vorgang, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                    if let Vorgang::PunkteVorschlagen { dach, teil, kante, .. } = vorgang {
                        ui.label(txt(flaechenname(u.book, dach, (*teil, *kante))));
                        ui.label(txt("Die Punkte liegen im belegten Randabstand. Ihr Abstand folgt aus der Seillänge."));
                        ui.label(txt("Ein Klick in der Aufsicht wählt eine andere Dachfläche."));
                    }
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(w)) => {
                    ui.label(txt(format!("Vorschau: {}", w.text)).size(13.).color(TEAL));
                    let dach = match &bild.vorgang {
                        Some(Ok(v)) => dach_von(u.book, v),
                        _ => None,
                    };
                    if let Some(d) = dach.and_then(|d| w.ergebnis.dach(&d)) {
                        spalte::ergebnis(ui, d);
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

/// Dach, das ein Vorgang betrifft.
fn dach_von(b: &Book, v: &Vorgang) -> Option<String> {
    match v {
        Vorgang::Grenzwerte { grenzwerte } => Some(grenzwerte.dach.clone()),
        Vorgang::Bauteil { bauteil } => Some(bauteil.dach.clone()),
        Vorgang::Entfernen { id } => b.dachsicherheit.bauteil(id).map(|t| t.dach.clone()),
        Vorgang::PunkteVorschlagen { dach, .. } | Vorgang::SchneefangVorschlagen { dach, .. } => Some(dach.clone()),
    }
}
fn flaechenname(b: &Book, dach: &str, k: (usize, usize)) -> String {
    daecher(b).iter().find(|d| d.id == dach).map_or("Dach fehlt".into(), |d| format!("{} · {}", d.name, d.teilname(k)))
}

fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(300.)).labelled_by(l.id);
}

fn grenzfelder(ui: &mut Ui, b: &Book, dach: &str, werte: &mut [(String, Beleg); 4]) {
    ui.label(bold("Grenzwerte", 18.));
    let name = daecher(b).iter().find(|d| d.id == dach).map_or("Dach fehlt", |d| d.name.as_str());
    ui.label(txt(format!("{name} · Leere Felder bleiben offen.")));
    for i in 0..werte.len() {
        let g = Grenze::ALLE[i];
        ui.add_space(10.);
        ui.push_id(g.key(), |ui| {
            // Oft gilt eine Quelle für mehrere Werte.
            let vorher = (i > 0).then(|| werte[i - 1].1.clone()).filter(|q| !q.quelle.trim().is_empty());
            let (wert, beleg) = &mut werte[i];
            textfeld(ui, g.titel(), &format!("{} in m", g.titel()), wert);
            if let Some(q) = vorher.filter(|_| beleg.quelle.is_empty() && beleg.stand.is_empty()) {
                if ui.button(format!("Quelle übernehmen für {}", g.titel())).clicked() {
                    *beleg = q;
                }
            }
            textfeld(ui, "Quelle", &format!("Quelle zu {}", g.titel()), &mut beleg.quelle);
            textfeld(ui, "Stand der Quelle", &format!("Stand zu {}", g.titel()), &mut beleg.stand);
        });
    }
}

fn teilfelder(ui: &mut Ui, b: &Book, bild: &Bild, t: &mut Teilform) {
    ui.label(bold(t.art.titel(), 18.));
    textfeld(ui, "Name", "Name des Bauteils", &mut t.name);
    match t.art {
        Art::Gelaender => textfeld(ui, "Höhe über der Dachhaut", "Höhe in m", &mut t.mass),
        Art::Wartungsweg => textfeld(ui, "Breite in der Dachfläche", "Breite in m", &mut t.mass),
        _ => {}
    }
    ui.add_space(6.);
    ui.label(txt(t.art.anleitung()).size(13.).color(INK));
    let mut weg = None;
    for (i, o) in t.orte.iter_mut().enumerate() {
        ui.push_id(("ort", i), |ui| {
            ui.horizontal(|ui| {
                let name = match (t.art, i) {
                    (Art::Schneefang, 0) => "Anfang".into(),
                    (Art::Schneefang, _) => "Ende".into(),
                    (Art::Wartungsweg, _) => format!("Punkt {}", i + 1),
                    _ => "Lage".to_owned(),
                };
                ui.add_sized(vec2(56., 20.), Label::new(txt(name)));
                for (achse, wert) in ["x", "y"].into_iter().zip(o.iter_mut()) {
                    let l = ui.label(txt(achse));
                    ui.add(TextEdit::singleline(wert).desired_width(72.)).labelled_by(l.id);
                }
                ui.label(txt("m"));
                if t.art == Art::Wartungsweg && ui.small_button("×").on_hover_text("Wegpunkt entfernen").clicked() {
                    weg = Some(i);
                }
            });
        });
    }
    if let Some(i) = weg {
        t.orte.remove(i);
    }
    if !t.punkte.is_empty() {
        let namen: Vec<_> =
            t.punkte.iter().map(|p| b.dachsicherheit.bauteil(p).map_or("fehlt", |x| x.name.as_str())).collect();
        ui.label(txt(format!("Verlauf: {}", namen.join(" – "))));
        if ui.button("Verlauf leeren").clicked() {
            t.punkte.clear();
        }
    }
    if t.art == Art::Gelaender {
        let summe: f64 = t.strecken.iter().map(|s| s.von.dist(s.bis)).sum();
        let n = match t.strecken.len() {
            0 => return offene_raender(ui, bild, t),
            1 => "1 Abschnitt".to_owned(),
            n => format!("{n} Abschnitte"),
        };
        ui.label(txt(format!("{n}, im Grundriss {} m", zahl(summe, 2))));
        if ui.button("Abschnitte leeren").clicked() {
            t.strecken.clear();
        }
    }
}
/// Was noch niemand abdeckt, lässt sich in einem Zug mit Geländer schließen.
fn offene_raender(ui: &mut Ui, bild: &Bild, t: &mut Teilform) {
    let Some(d) = bild.bisher.dach(&t.dach).filter(|d| d.geprueft && d.rand_offen() > 0.) else { return };
    if ui.button("Offene Dachränder übernehmen").clicked() {
        let offen = d.rand.iter().flat_map(|r| &r.offen).filter(|o| o.0.dist(o.1) >= 0.05);
        t.strecken = offen.map(|o| Strecke { von: o.0, bis: o.1 }).collect();
    }
}
