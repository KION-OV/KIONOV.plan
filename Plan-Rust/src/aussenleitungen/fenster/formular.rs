//! Eingabeformulare für genau eine Änderung, mit Vorschau. Zahlen bleiben
//! Text, bis sie lesbar sind. Leere Höhen und Vorgaben bleiben offen, das
//! Formular schlägt dafür keine Werte vor.
use super::super::auftrag::Messung;
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use super::super::vorlage::{vorlagen, Vorlage};
use crate::netze::uebergabe::uebergaben;

/// Raster für Klicks im Lageplan.
const RASTER: f64 = 0.05;
/// Fang an Schacht und Übergabepunkt in m.
const FANG: f64 = 0.6;
/// Längste Liste mit Linien aus einem eingelesenen Plan.
const VORLAGEN: usize = 200;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim().replace('−', "-");
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}
fn wahlweise(t: &str, name: &str) -> R<Option<f64>> {
    if t.trim().is_empty() { Ok(None) } else { zahl_lesen(t, name).map(Some) }
}
/// Kürzeste Schreibweise, mindestens zwei Nachkommastellen.
fn komma(v: f64) -> String {
    let kurz = zahl(v, 6);
    let kurz = kurz.trim_end_matches('0');
    let stellen = kurz.split(',').nth(1).map_or(0, str::len).max(2);
    zahl(v, stellen)
}
/// Unveränderter Text behält den genauen Wert.
fn genau(t: &str, alt: Option<f64>, name: &str) -> R<f64> {
    match alt {
        Some(v) if komma(v) == t.trim() => Ok(v),
        _ => zahl_lesen(t, name),
    }
}
fn raster(p: Pt) -> Pt {
    let r = |v: f64| ((v / RASTER).round() * RASTER * 1e3).round() / 1e3;
    Pt::new(r(p.x), r(p.y))
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Belegform {
    herkunft: Herkunft,
    genau: String,
    titel: String,
    stand: String,
    fundstelle: String,
}
impl Belegform {
    fn aus(b: &Beleg) -> Self {
        Self {
            herkunft: b.herkunft,
            genau: b.genauigkeit.map_or(String::new(), komma),
            titel: b.quelle.titel.clone(),
            stand: b.quelle.stand.clone(),
            fundstelle: b.quelle.fundstelle.clone(),
        }
    }
    fn quelle(&self) -> Quelle {
        let t = |t: &str| t.trim().to_owned();
        Quelle { titel: t(&self.titel), stand: t(&self.stand), fundstelle: t(&self.fundstelle) }
    }
    fn lesen(&self) -> R<Beleg> {
        Ok(Beleg {
            herkunft: self.herkunft,
            genauigkeit: wahlweise(&self.genau, "Genauigkeit")?,
            quelle: self.quelle(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Punktform {
    x: String,
    y: String,
    z: String,
    bezug: Bezug,
    an: Option<Anschluss>,
    /// Punkt vor der Bearbeitung. Er behält Beleg und genauen Wert.
    alt: Option<Punkt>,
}
impl Punktform {
    fn aus(p: &Punkt) -> Self {
        Self {
            x: komma(p.ort.x),
            y: komma(p.ort.y),
            z: p.hoehe.as_ref().map_or(String::new(), |h| komma(h.z)),
            bezug: p.hoehe.as_ref().map_or(Bezug::Sohle, |h| h.bezug),
            an: p.an.clone(),
            alt: Some(p.clone()),
        }
    }
    fn ort(&self, i: usize) -> R<Pt> {
        let alt = self.alt.as_ref();
        Ok(Pt::new(
            genau(&self.x, alt.map(|p| p.ort.x), &format!("Punkt {} · X", i + 1))?,
            genau(&self.y, alt.map(|p| p.ort.y), &format!("Punkt {} · Y", i + 1))?,
        ))
    }
    /// Hat die Höhe seit der letzten Übernahme gewechselt?
    fn neue_hoehe(&self) -> bool {
        let alt = self.alt.as_ref().and_then(|p| p.hoehe.as_ref());
        !self.z.trim().is_empty() && !alt.is_some_and(|h| komma(h.z) == self.z.trim() && h.bezug == self.bezug)
    }
    fn lesen(&self, i: usize, hoehen: &Belegform) -> R<Punkt> {
        let ort = self.ort(i)?;
        let alt = self.alt.as_ref();
        let hoehe = if self.z.trim().is_empty() {
            None
        } else if self.neue_hoehe() {
            let z = zahl_lesen(&self.z, &format!("Punkt {} · Höhe", i + 1))?;
            Some(Kote { z, bezug: self.bezug, beleg: hoehen.lesen()? })
        } else {
            alt.and_then(|p| p.hoehe.clone())
        };
        // Ein verschobener Punkt verliert seinen eigenen Lagebeleg.
        let lage = alt.filter(|p| p.ort == ort).and_then(|p| p.lage.clone());
        Ok(Punkt { ort, hoehe, an: self.an.clone(), lage })
    }
}

/// Wert, Quelle und Stand.
type Vorgabeform = [String; 3];

#[derive(Clone, Debug, Default, PartialEq)]
struct Leitungsform {
    id: Option<u32>,
    name: String,
    sparte: Sparte,
    zustand: Zustand,
    betreiber: String,
    baustoff: String,
    /// Durchmesser in mm.
    aussen: String,
    innen: String,
    lage: Belegform,
    hoehen: Belegform,
    punkte: Vec<Punktform>,
    vorgaben: [Vorgabeform; 4],
    /// Fundstellen der vorhandenen Vorgaben.
    fundstellen: [String; 4],
    graben: bool,
    breite: String,
    bettung: String,
    trasse: String,
}
impl Leitungsform {
    /// Verlauf aus einem eingelesenen Plan. Höhen stehen dort nicht.
    fn uebernehmen(&mut self, v: &Vorlage) {
        let punkt = |p: &Pt| Punktform::aus(&Punkt { ort: *p, hoehe: None, an: None, lage: None });
        self.punkte = v.punkte.iter().map(punkt).collect();
        self.lage = Belegform::aus(&Beleg { herkunft: Herkunft::Plan, genauigkeit: None, quelle: v.quelle.clone() });
    }
    fn lesen(&self) -> R<Leitung> {
        if self.punkte.len() < 2 {
            return Err("Den Verlauf im Lageplan anklicken, Abwasser in Fließrichtung.".into());
        }
        let punkte = self.punkte.iter().enumerate().map(|(i, p)| p.lesen(i, &self.hoehen)).collect::<R<Vec<_>>>()?;
        let mm = |t: &str, name: &str| Ok::<_, String>(wahlweise(t, name)?.map(|v| v / 1000.));
        let vorgabe = |i: usize| -> R<Option<Angabe>> {
            let [wert, titel, stand] = &self.vorgaben[i];
            let name = Vorgaben::default().liste()[i].0;
            Ok(wahlweise(wert, name)?.map(|wert| Angabe {
                wert,
                quelle: Quelle {
                    titel: titel.trim().into(),
                    stand: stand.trim().into(),
                    fundstelle: self.fundstellen[i].clone(),
                },
            }))
        };
        Ok(Leitung {
            name: self.name.clone(),
            sparte: self.sparte,
            zustand: self.zustand,
            betreiber: self.betreiber.clone(),
            baustoff: self.baustoff.clone(),
            aussen: mm(&self.aussen, "Außendurchmesser")?,
            innen: mm(&self.innen, "Innendurchmesser")?,
            lage: self.lage.lesen()?,
            punkte,
            vorgaben: Vorgaben {
                ueberdeckung: vorgabe(0)?,
                gefaelle: vorgabe(1)?,
                abstand: vorgabe(2)?,
                schutzraum: vorgabe(3)?,
            },
            graben: if self.graben {
                Some(Graben {
                    breite: zahl_lesen(&self.breite, "Grabenbreite")?,
                    bettung: zahl_lesen(&self.bettung, "Bettung")?,
                })
            } else {
                None
            },
            trasse: self.trasse.clone(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Schachtform {
    id: Option<u32>,
    name: String,
    sparte: Sparte,
    zustand: Zustand,
    betreiber: String,
    baustoff: String,
    x: String,
    y: String,
    durchmesser: String,
    deckel: String,
    sohle: String,
    lage: Belegform,
    alt: Option<Schacht>,
}
impl Schachtform {
    fn lesen(&self) -> R<Schacht> {
        if self.x.trim().is_empty() && self.y.trim().is_empty() {
            return Err("Die Mitte des Schachts im Lageplan anklicken.".into());
        }
        let alt = self.alt.as_ref();
        let beleg = self.lage.lesen()?;
        let kote = |t: &str, k: Option<&Kote>, name: &str| -> R<Option<Kote>> {
            match k {
                Some(k) if komma(k.z) == t.trim() => Ok(Some(k.clone())),
                _ => Ok(wahlweise(t, name)?.map(|z| Kote { z, bezug: Bezug::Sohle, beleg: beleg.clone() })),
            }
        };
        Ok(Schacht {
            name: self.name.clone(),
            sparte: self.sparte,
            zustand: self.zustand,
            betreiber: self.betreiber.clone(),
            baustoff: self.baustoff.clone(),
            ort: Pt::new(genau(&self.x, alt.map(|s| s.ort.x), "X")?, genau(&self.y, alt.map(|s| s.ort.y), "Y")?),
            durchmesser: wahlweise(&self.durchmesser, "Durchmesser")?.map(|v| v / 1000.),
            deckel: kote(&self.deckel, alt.and_then(|s| s.deckel.as_ref()), "Deckelhöhe")?,
            sohle: kote(&self.sohle, alt.and_then(|s| s.sohle.as_ref()), "Sohlhöhe")?,
            lage: beleg,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Art {
    #[default]
    Ueberdeckung,
    Scheitel,
    Sohle,
}
#[derive(Clone, Debug, PartialEq)]
struct Messform {
    leitung: u32,
    x: String,
    y: String,
    art: Art,
    wert: String,
    beleg: Belegform,
}
impl Messform {
    fn lesen(&self) -> R<Vorgang> {
        if self.x.trim().is_empty() && self.y.trim().is_empty() {
            return Err("Die gemessene Stelle im Lageplan anklicken.".into());
        }
        let ort = Pt::new(zahl_lesen(&self.x, "X")?, zahl_lesen(&self.y, "Y")?);
        let messung = match self.art {
            Art::Ueberdeckung => Messung::Ueberdeckung(zahl_lesen(&self.wert, "Gemessene Überdeckung")?),
            Art::Scheitel => Messung::Scheitel(zahl_lesen(&self.wert, "Gemessene Höhe")?),
            Art::Sohle => Messung::Sohle(zahl_lesen(&self.wert, "Gemessene Höhe")?),
        };
        Ok(Vorgang::OrtungEintragen {
            teil: Teil::Leitung(self.leitung),
            ort,
            messung,
            genauigkeit: wahlweise(&self.beleg.genau, "Genauigkeit")?,
            quelle: self.beleg.quelle(),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Leitung(Box<Leitungsform>),
    Schacht(Box<Schachtform>),
    Messung(Box<Messform>),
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
    pub(super) fn bestaetigen(titel: String, aktion: &'static str, vorgang: Vorgang) -> Self {
        Self::neu(Eingabe::Vorgang { titel, aktion, vorgang })
    }
    pub(super) fn leitung_neu(zustand: Zustand) -> Self {
        Self::neu(Eingabe::Leitung(Box::new(Leitungsform { zustand, ..Default::default() })))
    }
    pub(super) fn schacht_neu() -> Self {
        Self::neu(Eingabe::Schacht(Box::default()))
    }
    pub(super) fn messung(leitung: u32, ort: Option<Pt>) -> Self {
        let ort = ort.map(raster_fein);
        let text = |v: Option<f64>| v.map_or(String::new(), komma);
        Self::neu(Eingabe::Messung(Box::new(Messform {
            leitung,
            x: text(ort.map(|p| p.x)),
            y: text(ort.map(|p| p.y)),
            art: Art::Ueberdeckung,
            wert: String::new(),
            beleg: Belegform { herkunft: Herkunft::Gemessen, ..Default::default() },
        })))
    }
    /// Ausgefüllte Messung für die Prüfbilder.
    pub(super) fn mit_messwert(mut self, wert: &str, quelle: &Quelle) -> Self {
        if let Eingabe::Messung(f) = &mut self.eingabe {
            f.wert = wert.into();
            (f.beleg.titel, f.beleg.stand) = (quelle.titel.clone(), quelle.stand.clone());
        }
        self
    }
    /// Formular mit den Angaben eines vorhandenen Teils.
    pub(super) fn vorhanden(e: &Aussenleitungen, t: Teil) -> Option<Self> {
        let mm = |v: Option<f64>| v.map_or(String::new(), |v| {
            let t = zahl(v * 1000., 3);
            t.trim_end_matches('0').trim_end_matches(',').to_owned()
        });
        Some(Self::neu(match t {
            Teil::Leitung(id) => {
                let l = e.leitungen.get(&id)?;
                let v = l.vorgaben.liste().map(|x| x.2.cloned());
                let hoehen = l.punkte.iter().find_map(|p| p.hoehe.as_ref()).map_or(&l.lage, |h| &h.beleg);
                Eingabe::Leitung(Box::new(Leitungsform {
                    id: Some(id),
                    name: l.name.clone(),
                    sparte: l.sparte,
                    zustand: l.zustand,
                    betreiber: l.betreiber.clone(),
                    baustoff: l.baustoff.clone(),
                    aussen: mm(l.aussen),
                    innen: mm(l.innen),
                    lage: Belegform::aus(&l.lage),
                    hoehen: Belegform::aus(hoehen),
                    punkte: l.punkte.iter().map(Punktform::aus).collect(),
                    fundstellen: v.clone().map(|a| a.map_or(String::new(), |a| a.quelle.fundstelle)),
                    vorgaben: v.map(|a| {
                        a.map_or(Default::default(), |a| [komma(a.wert), a.quelle.titel, a.quelle.stand])
                    }),
                    graben: l.graben.is_some(),
                    breite: l.graben.map_or(String::new(), |g| komma(g.breite)),
                    bettung: l.graben.map_or(String::new(), |g| komma(g.bettung)),
                    trasse: l.trasse.clone(),
                }))
            }
            Teil::Schacht(id) => {
                let s = e.schaechte.get(&id)?;
                let z = |k: &Option<Kote>| k.as_ref().map_or(String::new(), |k| komma(k.z));
                Eingabe::Schacht(Box::new(Schachtform {
                    id: Some(id),
                    name: s.name.clone(),
                    sparte: s.sparte,
                    zustand: s.zustand,
                    betreiber: s.betreiber.clone(),
                    baustoff: s.baustoff.clone(),
                    x: komma(s.ort.x),
                    y: komma(s.ort.y),
                    durchmesser: mm(s.durchmesser),
                    deckel: z(&s.deckel),
                    sohle: z(&s.sohle),
                    lage: Belegform::aus(&s.lage),
                    alt: Some(s.clone()),
                }))
            }
        }))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self, _: &Book) -> R<Vorgang> {
        Ok(match &self.eingabe {
            Eingabe::Leitung(f) => {
                Vorgang::LeitungSetzen { teil: f.id.map(Teil::Leitung), angabe: f.lesen()? }
            }
            Eingabe::Schacht(f) => {
                Vorgang::SchachtSetzen { teil: f.id.map(Teil::Schacht), angabe: f.lesen()? }
            }
            Eingabe::Messung(f) => f.lesen()?,
            Eingabe::Vorgang { vorgang, .. } => vorgang.clone(),
        })
    }
    /// Teil, zu dem das Formular gehört.
    pub(super) fn teil(&self) -> Option<Teil> {
        match &self.eingabe {
            Eingabe::Leitung(f) => f.id.map(Teil::Leitung),
            Eingabe::Schacht(f) => f.id.map(Teil::Schacht),
            Eingabe::Messung(f) => Some(Teil::Leitung(f.leitung)),
            Eingabe::Vorgang { .. } => None,
        }
    }
    /// Gesetzte Punkte für die Zeichnung.
    pub(in crate::aussenleitungen) fn punkte(&self) -> Vec<Pt> {
        let einer = |x: &str, y: &str| {
            zahl_lesen(x, "X").and_then(|x| Ok(vec![Pt::new(x, zahl_lesen(y, "Y")?)])).unwrap_or_default()
        };
        match &self.eingabe {
            Eingabe::Leitung(f) => f.punkte.iter().enumerate().filter_map(|(i, p)| p.ort(i).ok()).collect(),
            Eingabe::Schacht(f) => einer(&f.x, &f.y),
            Eingabe::Messung(f) => einer(&f.x, &f.y),
            Eingabe::Vorgang { .. } => Vec::new(),
        }
    }
    pub(super) fn klickhinweis(&self) -> &'static str {
        match &self.eingabe {
            Eingabe::Leitung(_) => "Klick setzt den nächsten Punkt und fängt Schächte und Übergabepunkte.",
            Eingabe::Schacht(_) => "Klick setzt die Mitte des Schachts.",
            Eingabe::Messung(_) => "Klick setzt die Messstelle auf die Leitung.",
            Eingabe::Vorgang { .. } => "",
        }
    }
    pub(super) fn klick(&mut self, p: Pt, d: &Doc, b: &Book, laeufe: &[Lauf]) {
        match &mut self.eingabe {
            Eingabe::Leitung(f) => {
                let schacht = b.aussenleitungen.schaechte.iter().map(|(i, s)| (s.ort, Anschluss::Schacht(*i)));
                let haus = uebergaben(d, b).into_iter().map(|u| (u.ort, Anschluss::Haus(u.kennung)));
                let fang = schacht
                    .chain(haus)
                    .filter(|x| x.0.dist(p) <= FANG)
                    .min_by(|a, b| a.0.dist(p).total_cmp(&b.0.dist(p)));
                let (ort, an) = fang.map_or((raster(p), None), |(o, a)| (o, Some(a)));
                let letzter = f.punkte.len().checked_sub(1).and_then(|i| f.punkte[i].ort(i).ok());
                if letzter.is_none_or(|l| l.dist(ort) > 0.01) {
                    let bezug = f.punkte.last().map_or(Bezug::Sohle, |p| p.bezug);
                    f.punkte.push(Punktform { x: komma(ort.x), y: komma(ort.y), an, bezug, ..Default::default() });
                }
            }
            Eingabe::Schacht(f) => {
                let p = raster(p);
                (f.x, f.y) = (komma(p.x), komma(p.y));
            }
            Eingabe::Messung(f) => {
                if let Some(l) = laeufe.iter().find(|l| l.id == f.leitung) {
                    let q = raster_fein(l.ort(l.naechste(p).0));
                    (f.x, f.y) = (komma(q.x), komma(q.y));
                }
            }
            Eingabe::Vorgang { .. } => {}
        }
    }
}
fn raster_fein(p: Pt) -> Pt {
    let r = |v: f64| (v * 100.).round() / 100.;
    Pt::new(r(p.x), r(p.y))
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
        .id_salt("leitungen-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Leitung(x) => leitungsfelder(ui, u, x),
                Eingabe::Schacht(x) => schachtfelder(ui, x),
                Eingabe::Messung(x) => messfelder(ui, x),
                Eingabe::Vorgang { titel, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(v)) => {
                    ui.label(txt(format!("Vorschau: {}", v.text)).size(13.).color(TEAL));
                    if let Some(t) = v.teil {
                        for (name, wert) in spalte::werte(&v.leitungen, &v.ergebnis, t) {
                            ui.label(txt(format!("{name}: {wert}")).color(SUB));
                        }
                        for b in v.ergebnis.zu(t) {
                            spalte::befund(ui, b);
                        }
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

/// Feld mit Beschriftung darüber. Ein Klick auf die Beschriftung setzt den
/// Cursor in das Feld.
fn beschriftet(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String, breite: f32) {
    let l = ui.label(bold(name, 13.));
    let feld = ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(breite)).labelled_by(l.id);
    if l.clicked() {
        feld.request_focus();
    }
}
fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    beschriftet(ui, name, hinweis, wert, 300.);
}
/// Zwei kurze Felder nebeneinander.
fn paar(ui: &mut Ui, a: (&str, &mut String), b: (&str, &mut String)) {
    ui.horizontal(|ui| {
        for (name, wert) in [a, b] {
            ui.vertical(|ui| {
                ui.set_width(180.);
                beschriftet(ui, name, name, wert, 150.);
            });
        }
    });
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 15.));
}
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, id: &str, name: &str, wert: &mut T, alle: &[T], titel: fn(T) -> &'static str) {
    ui.label(bold(name, 13.));
    ComboBox::from_id_salt(id).selected_text(titel(*wert)).width(300.).show_ui(ui, |ui| {
        for t in alle {
            ui.selectable_value(wert, *t, titel(*t));
        }
    });
}
fn belegfelder(ui: &mut Ui, id: &str, b: &mut Belegform) {
    ui.horizontal_wrapped(|ui| {
        for h in Herkunft::ALLE {
            ui.radio_value(&mut b.herkunft, h, h.titel());
        }
    });
    ui.push_id(id, |ui| {
        textfeld(ui, "Quelle", "Bestandsplan, Aufmaß oder Auskunft", &mut b.titel);
        paar(ui, ("Stand der Quelle", &mut b.stand), ("Abweichung bis zu m", &mut b.genau));
    });
}

fn leitungsfelder(ui: &mut Ui, u: &Umfeld, f: &mut Leitungsform) {
    let titel = match (f.id, f.zustand) {
        (Some(_), _) => "Leitung ändern",
        (_, Zustand::Geplant) => "Neue Leitung",
        _ => "Vorhandene Leitung",
    };
    ui.label(bold(titel, 18.));
    auswahl(ui, "sparte", "Sparte", &mut f.sparte, &Sparte::ALLE, Sparte::titel);
    ui.horizontal_wrapped(|ui| {
        for z in Zustand::ALLE {
            ui.radio_value(&mut f.zustand, z, z.titel());
        }
    });
    textfeld(ui, "Name", "Name der Leitung, wahlweise", &mut f.name);
    paar(ui, ("Betreiber", &mut f.betreiber), ("Baustoff", &mut f.baustoff));
    paar(ui, ("Außen ⌀ in mm", &mut f.aussen), ("Innen ⌀ in mm", &mut f.innen));

    abschnitt(ui, "Lage im Grundriss");
    belegfelder(ui, "beleg-lage", &mut f.lage);

    abschnitt(ui, "Verlauf");
    ui.label(txt("Punkte im Lageplan anklicken, Abwasser in Fließrichtung. Unbekannte Höhen leer lassen."));
    if vorlagen(u.book).next().is_some() {
        ui.label(bold("Aus eingelesenem Plan", 13.));
        ComboBox::from_id_salt("vorlage").selected_text("Linie wählen …").width(300.).show_ui(ui, |ui| {
            for v in vorlagen(u.book).take(VORLAGEN) {
                if ui.selectable_label(false, format!("{} · {}", v.name, v.quelle.titel)).clicked() {
                    f.uebernehmen(&v);
                }
            }
            if vorlagen(u.book).nth(VORLAGEN).is_some() {
                ui.label("Weitere Linien passen nicht in die Liste. Nur den Leitungsplan einlesen.");
            }
        });
    }
    let haus = uebergaben(u.doc, u.book);
    let mut weg = None;
    for (i, p) in f.punkte.iter_mut().enumerate() {
        ui.push_id(("punkt", i), |ui| {
            ui.horizontal(|ui| {
                ui.label(bold(format!("{}", i + 1), 13.));
                for (hinweis, wert) in [("X in m", &mut p.x), ("Y in m", &mut p.y), ("Höhe in m", &mut p.z)] {
                    ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(78.)).on_hover_text(hinweis);
                }
                if ui.small_button("×").on_hover_text("Punkt entfernen").clicked() {
                    weg = Some(i);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("bezug").selected_text(p.bezug.titel()).width(120.).show_ui(ui, |ui| {
                    for b in Bezug::ALLE {
                        ui.selectable_value(&mut p.bezug, b, b.titel());
                    }
                });
                let name = match &p.an {
                    None => "frei".to_owned(),
                    Some(Anschluss::Schacht(s)) => Teil::Schacht(*s).kennung(),
                    Some(Anschluss::Haus(k)) => {
                        haus.iter().find(|u| u.kennung == *k).map_or("Übergabepunkt fehlt".into(), |u| u.name.clone())
                    }
                };
                ComboBox::from_id_salt("an").selected_text(name).width(170.).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.an, None, "frei");
                    for (id, s) in &u.book.aussenleitungen.schaechte {
                        let t = format!("{} · {}", Teil::Schacht(*id).kennung(), s.name());
                        if ui.selectable_value(&mut p.an, Some(Anschluss::Schacht(*id)), t).clicked() {
                            (p.x, p.y) = (komma(s.ort.x), komma(s.ort.y));
                        }
                    }
                    for h in &haus {
                        let an = Some(Anschluss::Haus(h.kennung.clone()));
                        if ui.selectable_value(&mut p.an, an, h.name.as_str()).clicked() {
                            (p.x, p.y) = (komma(h.ort.x), komma(h.ort.y));
                        }
                    }
                });
            });
        });
    }
    if let Some(i) = weg {
        f.punkte.remove(i);
    }
    if f.punkte.iter().any(Punktform::neue_hoehe) {
        abschnitt(ui, "Herkunft der neuen Höhen");
        if ui.button("Wie die Lage").clicked() {
            f.hoehen = f.lage.clone();
        }
        belegfelder(ui, "beleg-hoehe", &mut f.hoehen);
    }

    abschnitt(ui, "Vorgaben");
    ui.label(txt("Jeder Wert braucht eine Quelle. Leere Vorgaben bleiben offen."));
    for (i, ((name, einheit, _), [wert, titel, stand])) in
        Vorgaben::default().liste().into_iter().zip(&mut f.vorgaben).enumerate()
    {
        ui.push_id(("vorgabe", i), |ui| {
            textfeld(ui, &format!("{name} in {einheit}"), name, wert);
            if !wert.trim().is_empty() {
                paar(ui, ("Quelle", titel), ("Stand", stand));
            }
        });
    }
    if f.zustand == Zustand::Geplant {
        abschnitt(ui, "Rohrgraben");
        ui.checkbox(&mut f.graben, "Graben mit senkrechten Wänden");
        if f.graben {
            paar(ui, ("Grabenbreite in m", &mut f.breite), ("Bettung in m", &mut f.bettung));
        }
        textfeld(ui, "Trasse", "Gleicher Name bei gemeinsamem Graben", &mut f.trasse);
    }
}

fn schachtfelder(ui: &mut Ui, f: &mut Schachtform) {
    ui.label(bold(if f.id.is_some() { "Schacht ändern" } else { "Schacht" }, 18.));
    auswahl(ui, "sparte", "Sparte", &mut f.sparte, &Sparte::ALLE, Sparte::titel);
    ui.horizontal_wrapped(|ui| {
        for z in Zustand::ALLE {
            ui.radio_value(&mut f.zustand, z, z.titel());
        }
    });
    textfeld(ui, "Name", "Name des Schachts, wahlweise", &mut f.name);
    paar(ui, ("Betreiber", &mut f.betreiber), ("Baustoff", &mut f.baustoff));
    paar(ui, ("X in m", &mut f.x), ("Y in m", &mut f.y));
    textfeld(ui, "Außendurchmesser in mm", "Durchmesser", &mut f.durchmesser);
    ui.label(txt("Absolute Höhen wie im Gelände. Unbekannte leer lassen."));
    paar(ui, ("Deckelhöhe in m", &mut f.deckel), ("Sohlhöhe in m", &mut f.sohle));
    abschnitt(ui, "Herkunft von Lage und neuen Höhen");
    belegfelder(ui, "beleg", &mut f.lage);
}

fn messfelder(ui: &mut Ui, f: &mut Messform) {
    ui.label(bold(format!("Messung an {}", Teil::Leitung(f.leitung).kennung()), 18.));
    ui.label(txt("Nur bestätigte Ergebnisse einer Ortung oder Suchschachtung eintragen. Die Leitung folgt der gemessenen Lage."));
    paar(ui, ("X in m", &mut f.x), ("Y in m", &mut f.y));
    for (art, text) in [
        (Art::Ueberdeckung, "Überdeckung ab Bestandsgelände"),
        (Art::Scheitel, "Höhe des Scheitels, absolut"),
        (Art::Sohle, "Höhe der Sohle, absolut"),
    ] {
        ui.radio_value(&mut f.art, art, text);
    }
    let name = if f.art == Art::Ueberdeckung { "Überdeckung in m" } else { "Absolute Höhe in m" };
    textfeld(ui, name, "Gemessener Wert", &mut f.wert);
    textfeld(ui, "Quelle", "Ortungsprotokoll", &mut f.beleg.titel);
    paar(ui, ("Stand der Quelle", &mut f.beleg.stand), ("Abweichung bis zu m", &mut f.beleg.genau));
}
