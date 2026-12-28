//! Eingaben zu einem Auftrag. Solange eine Angabe fehlt, gibt es keine
//! Vorschau und nichts zu übernehmen.
use super::*;
use crate::app::WARNUNG;
use crate::gelaende::contains_path;

/// Lage einer Reihe gleicher Vorkommen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reihe {
    /// Ecke mit den kleinsten Koordinaten in der Zeichnung.
    x: String,
    y: String,
    winkel: String,
    gespiegelt: bool,
    anzahl: String,
    schritt_x: String,
    schritt_y: String,
    /// Jedes zweite Vorkommen gespiegelt.
    wechsel: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Formular {
    Anlegen { name: String, geschoss: bool, punkte: Vec<Pt> },
    Einsetzen { typ: u32, reihe: Reihe },
    Geschosse { typ: u32, ziele: BTreeSet<usize>, neue: String },
    Teil { typ: u32, teil: u32, breite: String, hoehe: String, bruestung: String, mitte: String },
    Versetzen { vorkommen: u32, reihe: Reihe },
    Umbenennen { typ: u32, name: String },
    /// Auftrag ohne weitere Angaben, nur Vorschau und Übernahme.
    Fest(Auftrag),
}

fn lesen(text: &str, was: &str) -> R<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Err(format!("{was} fehlt noch."));
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{was}: „{}“ ist keine Zahl.", text.trim()))
}
fn ganz(text: &str, was: &str) -> R<usize> {
    text.trim().parse().map_err(|_| format!("{was}: eine ganze Zahl eingeben."))
}
fn kurz(v: f64) -> String {
    zahl(v, 3).trim_end_matches('0').trim_end_matches(',').to_owned()
}

impl Reihe {
    fn neu(breite: f64) -> Self {
        Self {
            x: String::new(),
            y: String::new(),
            winkel: "0".into(),
            gespiegelt: false,
            anzahl: "1".into(),
            schritt_x: kurz(breite),
            schritt_y: "0".into(),
            wechsel: false,
        }
    }
    fn lagen(&self, typ: &Typ) -> R<Vec<Lage>> {
        let ecke = Pt::new(lesen(&self.x, "Ecke x")?, lesen(&self.y, "Ecke y")?);
        let winkel = lesen(&self.winkel, "Drehung")?;
        let n = ganz(&self.anzahl, "Anzahl")?;
        if n == 0 || n > 100 {
            return Err("Anzahl: 1 bis 100 eingeben.".into());
        }
        let schritt = if n > 1 {
            Pt::new(lesen(&self.schritt_x, "Abstand x")?, lesen(&self.schritt_y, "Abstand y")?)
        } else {
            Pt::default()
        };
        let lage = |k: usize| {
            let gespiegelt = self.gespiegelt != (self.wechsel && k % 2 == 1);
            Lage::an_ecke(typ, ecke + schritt * k as f64, winkel, gespiegelt)
        };
        Ok((0..n).map(lage).collect())
    }
}

impl Formular {
    pub fn anlegen(punkt: Option<Pt>) -> Self {
        Self::Anlegen { name: String::new(), geschoss: false, punkte: punkt.into_iter().collect() }
    }
    pub fn einsetzen(rt: &Raumtypen, typ: u32) -> Self {
        let breite = rt.typen.get(&typ).map_or(0., |t| t.rahmen().1.x - t.rahmen().0.x);
        Self::Einsetzen { typ, reihe: Reihe::neu(breite) }
    }
    pub fn teil(rt: &Raumtypen, typ: u32, teil: u32) -> Option<Self> {
        let t = rt.typen.get(&typ)?;
        let b = t.bauteil(teil)?;
        let m = t.wirt(b).map(|w| b.item.opening_center(w));
        Some(Self::Teil {
            typ,
            teil,
            breite: kurz(b.item.a.dist(b.item.b)),
            hoehe: kurz(b.item.height),
            bruestung: kurz(b.item.sill),
            mitte: m.map(kurz).unwrap_or_default(),
        })
    }
    pub fn versetzen(rt: &Raumtypen, vorkommen: u32) -> Option<Self> {
        let v = rt.vorkommen.get(&vorkommen)?;
        let (lo, _) = v.lage.rahmen(rt.typen.get(&v.typ)?);
        let reihe = Reihe {
            x: kurz(lo.x),
            y: kurz(lo.y),
            winkel: kurz(v.lage.winkel),
            gespiegelt: v.lage.gespiegelt,
            ..Reihe::neu(0.)
        };
        Some(Self::Versetzen { vorkommen, reihe })
    }
    pub fn vorkommen(&self) -> Option<u32> {
        match self {
            Self::Versetzen { vorkommen, .. }
            | Self::Fest(
                Auftrag::Uebernehmen { vorkommen, .. }
                | Auftrag::Zuruecksetzen { vorkommen, .. }
                | Auftrag::Loesen { vorkommen }
                | Auftrag::Entfernen { vorkommen },
            ) => Some(*vorkommen),
            _ => None,
        }
    }
    fn titel(&self) -> &'static str {
        match self {
            Self::Anlegen { geschoss: false, .. } => "Raumtyp anlegen",
            Self::Anlegen { .. } => "Geschosstyp anlegen",
            Self::Einsetzen { .. } => "Raumtyp einsetzen",
            Self::Geschosse { .. } => "Geschosstyp einsetzen",
            Self::Teil { .. } => "Teil am Typ ändern",
            Self::Versetzen { .. } => "Vorkommen versetzen",
            Self::Umbenennen { .. } => "Typ umbenennen",
            Self::Fest(a) => match a {
                Auftrag::Uebernehmen { .. } => "In den Typ übernehmen",
                Auftrag::Zuruecksetzen { .. } => "Auf den Typ zurücksetzen",
                Auftrag::Loesen { .. } => "Vom Typ lösen",
                Auftrag::Entfernen { .. } => "Vorkommen entfernen",
                Auftrag::TypEntfernen { .. } => "Typ entfernen",
                _ => "Änderung prüfen",
            },
        }
    }
    pub(super) fn hinweis(&self) -> &'static str {
        match self {
            Self::Anlegen { geschoss: false, .. } => "Klick wählt Räume, die zum Typ gehören.",
            Self::Einsetzen { .. } | Self::Versetzen { .. } => "Klick setzt die obere linke Ecke der Wandachsen.",
            _ => "Der Grundriss zeigt die Vorschau.",
        }
    }

    /// Liest die Eingaben. Ein Fehler nennt die fehlende Angabe.
    pub(super) fn auftrag(&self, b: &Book, ix: usize) -> R<Auftrag> {
        let rt = &b.raumtypen;
        Ok(match self {
            Self::Anlegen { name, geschoss, punkte } => {
                if !geschoss && punkte.is_empty() {
                    return Err("Im Grundriss mindestens einen Raum wählen.".into());
                }
                if name.trim().is_empty() {
                    return Err("Name fehlt noch.".into());
                }
                let quelle = if *geschoss { Quelle::Geschoss {} } else { Quelle::Raeume { punkte: punkte.clone() } };
                Auftrag::Anlegen { name: name.trim().into(), geschoss: Some(ix), quelle }
            }
            Self::Einsetzen { typ, reihe } => {
                Auftrag::Einsetzen { typ: *typ, geschoss: Some(ix), lagen: reihe.lagen(rt.typ(*typ)?)? }
            }
            Self::Geschosse { typ, ziele, neue } => {
                Auftrag::GeschossEinsetzen { typ: *typ, geschosse: ziele.iter().copied().collect(), neue: ganz(neue, "Neue Geschosse")? }
            }
            Self::Teil { typ, teil, breite, hoehe, bruestung, mitte } => {
                let vorher = Self::teil(rt, *typ, *teil).ok_or("Dieses Teil gibt es nicht mehr.")?;
                let Self::Teil { breite: b0, hoehe: h0, bruestung: s0, mitte: m0, .. } = vorher else {
                    return Err("Dieses Teil gibt es nicht mehr.".into());
                };
                // Nur geänderte Felder gehen in den Auftrag.
                let neu = |t: &str, alt: &str, was: &str| if t.trim() == alt { Ok(None) } else { lesen(t, was).map(Some) };
                let werte = Teilwerte {
                    breite: neu(breite, &b0, "Breite")?,
                    hoehe: neu(hoehe, &h0, "Höhe")?,
                    bruestung: neu(bruestung, &s0, "Brüstung")?,
                    mitte: neu(mitte, &m0, "Lage auf der Wand")?,
                };
                if werte == Teilwerte::default() {
                    return Err("Mindestens ein Maß ändern.".into());
                }
                Auftrag::TeilAendern { typ: *typ, teil: *teil, werte }
            }
            Self::Versetzen { vorkommen, reihe } => {
                let v = rt.stelle(*vorkommen)?;
                let lagen = reihe.lagen(rt.typ(v.typ)?)?;
                Auftrag::Versetzen { vorkommen: *vorkommen, lage: lagen[0] }
            }
            Self::Umbenennen { typ, name } => Auftrag::Umbenennen { typ: *typ, name: name.trim().into() },
            Self::Fest(a) => a.clone(),
        })
    }

    pub(super) fn klick(&mut self, doc: &Doc, p: Pt, scale: f32) {
        match self {
            Self::Anlegen { geschoss: false, punkte, .. } => {
                let raeume = crate::raeume::erkennen(doc);
                let Some(r) = raeume.iter().find(|r| r.innen && contains_path(&r.punkte, &[p])) else { return };
                let vorher = punkte.len();
                punkte.retain(|q| !contains_path(&r.punkte, &[*q]));
                if punkte.len() == vorher {
                    punkte.push(r.mitte);
                }
            }
            Self::Einsetzen { reihe, .. } | Self::Versetzen { reihe, .. } => {
                // Wandenden fangen, sonst im Raster von 5 cm.
                let enden = doc.items.iter().filter(|i| i.kind == Kind::Wall).flat_map(|i| [i.a, i.b]);
                let nah = enden.min_by(|a, b| a.dist(p).total_cmp(&b.dist(p))).filter(|q| q.dist(p) * f64::from(scale) < 14.);
                let q = nah.unwrap_or(Pt::new((p.x * 20.).round() / 20., (p.y * 20.).round() / 20.));
                (reihe.x, reihe.y) = (kurz(q.x), kurz(q.y));
            }
            _ => {}
        }
    }

    pub(super) fn malen(&self, p: &Painter, doc: &Doc, map: impl Fn(Pt) -> Pos2) {
        let Self::Anlegen { geschoss: false, punkte, .. } = self else { return };
        for r in crate::raeume::erkennen(doc).iter().filter(|r| r.innen && punkte.iter().any(|q| contains_path(&r.punkte, &[*q]))) {
            let mut ring: Vec<Pos2> = r.punkte.iter().map(|q| map(*q)).collect();
            ring.extend(ring.first().copied());
            p.add(Shape::line(ring, Stroke::new(3_f32, TEAL)));
            p.text(map(r.mitte), Align2::CENTER_CENTER, "gewählt", sem(12.), TEAL);
        }
    }
}

fn zeile(ui: &mut Ui, name: &str, wert: &mut String, einheit: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([150., 36.], Label::new(RichText::new(name).size(14.)));
        ui.add_sized([110., 36.], TextEdit::singleline(wert).vertical_align(Align::Center));
        ui.label(txt(einheit));
    });
}
fn lage(ui: &mut Ui, r: &mut Reihe, mehrere: bool) {
    zeile(ui, "Ecke x", &mut r.x, "m");
    zeile(ui, "Ecke y", &mut r.y, "m");
    ui.horizontal(|ui| {
        ui.add_sized([150., 36.], Label::new(RichText::new("Drehung").size(14.)));
        for w in ["0", "90", "180", "270"] {
            if ui.selectable_label(r.winkel.trim() == w, format!("{w}°")).clicked() {
                r.winkel = w.into();
            }
        }
        ui.add_sized([60., 36.], TextEdit::singleline(&mut r.winkel).vertical_align(Align::Center));
        ui.label(txt("°"));
    });
    ui.checkbox(&mut r.gespiegelt, "Gespiegelt");
    if mehrere {
        ui.add_space(8.);
        ui.label(bold("Reihe", 14.));
        zeile(ui, "Anzahl", &mut r.anzahl, "Stück");
        if r.anzahl.trim() != "1" {
            zeile(ui, "Abstand x", &mut r.schritt_x, "m");
            zeile(ui, "Abstand y", &mut r.schritt_y, "m");
            ui.checkbox(&mut r.wechsel, "Jedes zweite gespiegelt");
        }
    }
}

/// Eingaben, darunter die Wirkung und genau eine Hauptaktion.
pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let ebene = e.ebene;
    let f = e.formular.as_mut()?;
    let rt = &u.book.raumtypen;
    ui.label(bold(f.titel(), 18.));
    ui.add_space(6.);
    match f {
        Formular::Anlegen { name, geschoss, punkte } => {
            ui.horizontal(|ui| {
                ui.selectable_value(geschoss, false, "Räume");
                ui.selectable_value(geschoss, true, "Ganzes Geschoss");
            });
            zeile(ui, "Name", name, "");
            if *geschoss {
                ui.label(txt("Alle Wände, Öffnungen, Möbel und Raumtypen dieses Geschosses gehören zum Typ."));
            } else {
                ui.label(txt(match punkte.len() {
                    0 => "Im Grundriss die Räume anklicken, etwa Zimmer und Bad.".into(),
                    1 => "1 Raum gewählt".to_owned(),
                    n => format!("{n} Räume gewählt"),
                }));
            }
        }
        Formular::Einsetzen { typ, reihe } => {
            if let Some(t) = rt.typen.get(typ) {
                ui.label(bold(format!("{} in {}", t.name, u.book.level_name(ebene)), 14.));
            }
            lage(ui, reihe, true);
        }
        Formular::Versetzen { vorkommen, reihe } => {
            if let Some(v) = rt.vorkommen.get(vorkommen) {
                ui.label(bold(v.name.as_str(), 14.));
            }
            lage(ui, reihe, false);
        }
        Formular::Geschosse { typ, ziele, neue } => {
            let art = |v: &Vorkommen| rt.typen.get(&v.typ).map(|t| t.art);
            let belegt = |ix: usize| {
                let token = u.book.identity.part("storey", ix);
                rt.vorkommen.values().any(|v| v.geschoss == token && art(v) == Some(Art::Geschoss))
            };
            if let Some(t) = rt.typen.get(typ) {
                ui.label(bold(t.name.as_str(), 14.));
            }
            ui.label(txt("Vorhandene Geschosse, die dem Typ folgen sollen"));
            for ix in (0..ebenen(u.book)).filter(|ix| !belegt(*ix)) {
                let mut an = ziele.contains(&ix);
                if ui.checkbox(&mut an, u.book.level_name(ix)).changed() {
                    if an {
                        ziele.insert(ix);
                    } else {
                        ziele.remove(&ix);
                    }
                }
            }
            zeile(ui, "Neue Geschosse", neue, "obenauf");
        }
        Formular::Teil { typ, teil, breite, hoehe, bruestung, mitte } => {
            if let Some((t, p)) = rt.typen.get(typ).and_then(|t| Some((t, t.teile.get(teil)?))) {
                ui.label(bold(format!("{} · {}", t.name, p.titel(*teil)), 14.));
                if p.oeffnung() {
                    zeile(ui, "Breite", breite, "m");
                }
                zeile(ui, "Höhe", hoehe, "m");
                if p.oeffnung() {
                    zeile(ui, "Brüstung", bruestung, "m");
                }
                if t.bauteil(*teil).is_some_and(|b| t.wirt(b).is_some()) {
                    zeile(ui, "Mitte ab Wandanfang", mitte, "m");
                }
            }
        }
        Formular::Umbenennen { name, .. } => zeile(ui, "Name", name, ""),
        Formular::Fest(a) => {
            let text = match a {
                Auftrag::Uebernehmen { .. } => "Der Stand dieses Vorkommens gilt danach für alle Vorkommen. Ihre eigenen Abweichungen bleiben.",
                Auftrag::Zuruecksetzen { .. } => "Das Vorkommen folgt danach wieder dem Typ.",
                Auftrag::Loesen { .. } => "Die Bauteile bleiben stehen und folgen dem Typ nicht mehr.",
                Auftrag::Entfernen { .. } => "Das Vorkommen und seine eigenen Bauteile entfallen. Gemeinsame Wände bleiben beim Nachbarn.",
                Auftrag::TypEntfernen { .. } => "Alle Vorkommen werden gelöst. Ihre Bauteile bleiben stehen.",
                _ => "Die Vorschau zeigt den Stand nach der Übernahme.",
            };
            ui.label(RichText::new(text).size(14.));
        }
    }
    ui.add_space(10.);
    ui.separator();
    let mut bereit = false;
    match e.vorschau.as_ref().map(|v| (&v.auftrag, &v.ergebnis)) {
        Some((Err(offen), _)) => {
            ui.label(txt(offen.as_str()).size(14.));
        }
        Some((_, Err(fehler))) => {
            ui.label(RichText::new(fehler.as_str()).size(14.).color(RED));
        }
        Some((_, Ok(v))) => {
            bereit = true;
            wirkung(ui, v);
        }
        None => {}
    }
    ui.add_space(8.);
    let mut tat = None;
    if e.verwerfen {
        ui.label(RichText::new("Die Eingabe ist noch nicht übernommen.").size(14.).color(WARNUNG));
        ui.horizontal(|ui| {
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            if ui.add(knopf("Eingabe verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    } else {
        ui.horizontal(|ui| {
            if ui.add_enabled(bereit, knopf("Übernehmen", true)).clicked() {
                tat = Some(Tat::Uebernehmen);
            }
            if ui.add(knopf("Abbrechen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    }
    tat
}

fn wirkung(ui: &mut Ui, v: &Ergebnis) {
    ui.label(bold("Wirkung", 14.));
    ui.label(RichText::new(v.folge()).size(14.));
    for (titel, a, b) in v.masse.iter().take(8) {
        ui.label(RichText::new(format!("{titel}: {a} → {b}")).size(14.));
    }
    if !v.folgen.is_empty() {
        ui.label(txt(format!("Folgen: {}", liste(&v.folgen, 6))));
    }
    if !v.abweichend.is_empty() {
        ui.label(bold("Bewusste Abweichungen bleiben", 13.).color(WARNUNG));
        for a in v.abweichend.iter().take(8) {
            ui.label(txt(a.as_str()).color(WARNUNG));
        }
        if v.abweichend.len() > 8 {
            ui.label(txt(format!("und {} weitere", v.abweichend.len() - 8)));
        }
    }
    for h in &v.hinweise {
        ui.label(txt(format!("Hinweis: {h}")).color(WARNUNG));
    }
}
