//! Eingabeformulare für genau eine Änderung, mit Vorschau. Zahlen bleiben
//! Text, bis sie lesbar sind. Es gibt keine Vorgabewerte für Maße, Massen und
//! Abstände.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::baukoerper::dach::Kante;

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
fn wahlweise(t: &str, name: &str) -> R<Option<f64>> {
    if t.trim().is_empty() {
        Ok(None)
    } else {
        zahl_lesen(t, name).map(Some)
    }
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

#[derive(Clone, Debug, Default, PartialEq)]
struct Modulform {
    id: String,
    name: String,
    art: Art,
    /// Breite, Länge, Dicke, Masse, Leistung.
    zahlen: [String; 5],
    apertur: String,
    /// Leerlaufspannung, MPP-Spannung, Kurzschlussstrom, MPP-Strom und die
    /// Temperaturkoeffizienten von Leerlauf und MPP.
    strom: Option<[String; 6]>,
    beleg: Beleg,
}
impl Modulform {
    fn lesen(&self) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name des Moduls eingeben.".into());
        }
        let [b, l, d, m, w] = &self.zahlen;
        let pv = self.art == Art::Photovoltaik;
        let strom = match &self.strom {
            Some([uoc, umpp, isc, impp, tk, tk_mpp]) if pv => Some(Strom {
                uoc: zahl_lesen(uoc, "Leerlaufspannung")?,
                umpp: zahl_lesen(umpp, "MPP-Spannung")?,
                isc: zahl_lesen(isc, "Kurzschlussstrom")?,
                impp: zahl_lesen(impp, "MPP-Strom")?,
                tk_uoc: zahl_lesen(tk, "Temperaturkoeffizient der Leerlaufspannung")?,
                tk_umpp: wahlweise(tk_mpp, "Temperaturkoeffizient der MPP-Spannung")?,
            }),
            _ => None,
        };
        Ok(Vorgang::Modul {
            modul: Modul {
                id: self.id.clone(),
                name: self.name.trim().into(),
                art: self.art,
                breite: zahl_lesen(b, "Breite")?,
                laenge: zahl_lesen(l, "Länge")?,
                dicke: wahlweise(d, "Dicke")?,
                masse: wahlweise(m, "Masse")?,
                leistung: if pv { wahlweise(w, "Nennleistung")? } else { None },
                apertur: if pv { None } else { wahlweise(&self.apertur, "Aperturfläche")? },
                strom,
                beleg: beleg_lesen(&self.beleg, "Datenblatt")?,
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Wechselform {
    id: String,
    name: String,
    /// Höchste Spannung, MPP von und bis, Betriebs- und Kurzschlussstrom,
    /// Zahl der Eingänge.
    zahlen: [String; 6],
    beleg: Beleg,
}
/// Ganze Zahl ab 1.
fn anzahl_lesen(t: &str, name: &str) -> R<u32> {
    let v = t.trim().parse::<u32>().ok().filter(|v| *v > 0);
    v.ok_or_else(|| if t.trim().is_empty() { format!("{name} eingeben.") } else { format!("{name} als ganze Zahl ab 1 eingeben.") })
}
impl Wechselform {
    fn lesen(&self) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name des Wechselrichters eingeben.".into());
        }
        let [umax, von, bis, imax, iscmax, eingaenge] = &self.zahlen;
        Ok(Vorgang::Wechselrichter {
            wechselrichter: Wechselrichter {
                id: self.id.clone(),
                name: self.name.trim().into(),
                umax: zahl_lesen(umax, "Höchste Eingangsspannung")?,
                mpp: [zahl_lesen(von, "Unteren Rand des MPP-Bereichs")?, zahl_lesen(bis, "Oberen Rand des MPP-Bereichs")?],
                imax: zahl_lesen(imax, "Größten Betriebsstrom")?,
                iscmax: zahl_lesen(iscmax, "Größten Kurzschlussstrom")?,
                eingaenge: anzahl_lesen(eingaenge, "Zahl der MPP-Eingänge")?,
                beleg: beleg_lesen(&self.beleg, "Datenblatt")?,
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Strangform {
    id: String,
    name: String,
    feld: String,
    seite: usize,
    module: String,
    parallel: String,
    wechselrichter: String,
    eingang: u32,
}
impl Strangform {
    fn lesen(&self) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name des Strangs eingeben.".into());
        }
        if self.feld.is_empty() {
            return Err("Modulfeld wählen.".into());
        }
        if self.wechselrichter.is_empty() {
            return Err("Wechselrichter wählen.".into());
        }
        Ok(Vorgang::Strang {
            strang: Strang {
                id: self.id.clone(),
                name: self.name.trim().into(),
                feld: self.feld.clone(),
                seite: self.seite,
                module: anzahl_lesen(&self.module, "Module in Reihe")?,
                parallel: anzahl_lesen(&self.parallel, "Parallele Stränge")?,
                wechselrichter: self.wechselrichter.clone(),
                eingang: self.eingang,
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Temperaturform {
    min: String,
    max: String,
    beleg: Beleg,
}
impl Temperaturform {
    fn lesen(&self) -> R<Vorgang> {
        Ok(Vorgang::Temperatur {
            temperatur: Temperatur {
                min: zahl_lesen(&self.min, "Niedrigste Zelltemperatur")?,
                max: zahl_lesen(&self.max, "Höchste Zelltemperatur")?,
                beleg: beleg_lesen(&self.beleg, "Zelltemperaturen")?,
            },
        })
    }
}

/// Stand der Angabe zum Brandschutz.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Brand {
    #[default]
    Offen,
    Keiner,
    Abstand,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Feldform {
    id: String,
    name: String,
    dach: String,
    teil: usize,
    kante: usize,
    modul: String,
    format: Format,
    fuge: String,
    /// Modulneigung, Ausrichtung, Sonnenhöhe.
    staender: [String; 3],
    /// Doppelreihen Rücken an Rücken.
    ost_west: bool,
    /// Abstand der Oberkanten und freie Gasse.
    doppel: [String; 2],
    rand: String,
    hindernis: String,
    beleg: Beleg,
    brand: Brand,
    brandabstand: String,
    brandkanten: Vec<Dachkante>,
    brandbeleg: Beleg,
    unterbau: Option<(String, Beleg)>,
}
impl Feldform {
    fn neigung(&self, b: &Book) -> Option<f64> {
        let d = daecher(b).iter().find(|d| d.id == self.dach)?;
        d.teile.get(self.teil).map(|t| t.neigung_von(self.kante))
    }
    fn lesen(&self, b: &Book) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name des Modulfelds eingeben.".into());
        }
        let neigung = self.neigung(b).ok_or("Dachfläche wählen, auch per Klick in der Aufsicht.")?;
        if self.modul.is_empty() {
            return Err("Modul wählen.".into());
        }
        let aufstellung = if neigung > FLACH_BIS {
            Aufstellung::Dachparallel {}
        } else {
            let [n, a, s] = &self.staender;
            let [spalt, gasse] = &self.doppel;
            let (neigung, ausrichtung) = (zahl_lesen(n, "Modulneigung")?, zahl_lesen(a, "Ausrichtung im Plan")?);
            if self.ost_west {
                let spalt = zahl_lesen(spalt, "Abstand der Oberkanten")?;
                Aufstellung::OstWest { neigung, ausrichtung, spalt, gasse: zahl_lesen(gasse, "Gasse")? }
            } else {
                Aufstellung::Aufgestaendert { neigung, ausrichtung, sonnenhoehe: zahl_lesen(s, "Sonnenhöhe")? }
            }
        };
        let brandschutz = match self.brand {
            Brand::Offen => None,
            Brand::Keiner => Some(Brandschutz {
                abstand: 0.,
                kanten: Vec::new(),
                beleg: beleg_lesen(&self.brandbeleg, "Brandschutz")?,
            }),
            Brand::Abstand => Some(Brandschutz {
                abstand: zahl_lesen(&self.brandabstand, "Brandschutzabstand")
                    .and_then(|v| if v > 0. { Ok(v) } else { Err("Brandschutzabstand über 0 m eingeben.".into()) })?,
                kanten: self.brandkanten.clone(),
                beleg: beleg_lesen(&self.brandbeleg, "Brandschutz")?,
            }),
        };
        let unterbau = match &self.unterbau {
            None => None,
            Some((m, q)) => Some(Wert {
                wert: zahl_lesen(m, "Masse der Unterkonstruktion")?,
                beleg: beleg_lesen(q, "Unterkonstruktion")?,
            }),
        };
        Ok(Vorgang::Feld {
            id: self.id.clone(),
            name: self.name.trim().into(),
            angabe: Angabe {
                dach: self.dach.clone(),
                teil: self.teil,
                kante: self.kante,
                modul: self.modul.clone(),
                format: self.format,
                fuge: zahl_lesen(&self.fuge, "Fuge")?,
                aufstellung,
                abstand: Abstand {
                    rand: zahl_lesen(&self.rand, "Randabstand")?,
                    hindernis: zahl_lesen(&self.hindernis, "Abstand zu Hindernissen")?,
                    beleg: beleg_lesen(&self.beleg, "Abstände")?,
                },
                brandschutz,
                unterbau,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Modul(Modulform),
    Feld(Box<Feldform>),
    Wechselrichter(Wechselform),
    Strang(Strangform),
    Temperatur(Temperaturform),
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
    /// Neues Modul mit leeren Feldern oder Änderung eines vorhandenen.
    pub(super) fn modul(id: String, m: Option<&Modul>) -> Self {
        let mut f = Modulform { id, ..Default::default() };
        if let Some(m) = m {
            let t = |v: Option<f64>| v.map_or(String::new(), komma);
            f.name = m.name.clone();
            f.art = m.art;
            f.zahlen = [komma(m.breite), komma(m.laenge), t(m.dicke), t(m.masse), t(m.leistung)];
            f.apertur = t(m.apertur);
            f.strom = m.strom.as_ref().map(|s| {
                [komma(s.uoc), komma(s.umpp), komma(s.isc), komma(s.impp), komma(s.tk_uoc), t(s.tk_umpp)]
            });
            f.beleg = m.beleg.clone();
        }
        Self::neu(Eingabe::Modul(f))
    }
    pub(super) fn wechselrichter(id: String, w: Option<&Wechselrichter>) -> Self {
        let mut f = Wechselform { id, ..Default::default() };
        if let Some(w) = w {
            f.name = w.name.clone();
            let werte = [w.umax, w.mpp[0], w.mpp[1], w.imax, w.iscmax].map(komma);
            let [a, b, c, d, e] = werte;
            f.zahlen = [a, b, c, d, e, w.eingaenge.to_string()];
            f.beleg = w.beleg.clone();
        }
        Self::neu(Eingabe::Wechselrichter(f))
    }
    pub(super) fn strang_neu(id: String, name: String, b: &Book) -> Self {
        let mut f = Strangform { id, name, eingang: 1, ..Default::default() };
        let pv: Vec<_> = pv_felder(b).collect();
        if let [x] = pv[..] {
            f.feld = x.id.clone();
        }
        if let [w] = b.solar.wechselrichter.as_slice() {
            f.wechselrichter = w.id.clone();
        }
        Self::neu(Eingabe::Strang(f))
    }
    pub(super) fn strang(x: &Strang) -> Self {
        Self::neu(Eingabe::Strang(Strangform {
            id: x.id.clone(),
            name: x.name.clone(),
            feld: x.feld.clone(),
            seite: x.seite,
            module: x.module.to_string(),
            parallel: x.parallel.to_string(),
            wechselrichter: x.wechselrichter.clone(),
            eingang: x.eingang,
        }))
    }
    pub(super) fn temperatur(t: Option<&Temperatur>) -> Self {
        let f = t.map(|t| Temperaturform { min: komma(t.min), max: komma(t.max), beleg: t.beleg.clone() });
        Self::neu(Eingabe::Temperatur(f.unwrap_or_default()))
    }
    pub(super) fn feld_neu(id: String, name: String, b: &Book, ort: Option<(String, usize, usize)>) -> Self {
        let mut f = Feldform { id, name, ..Default::default() };
        // Was eindeutig ist, muss niemand wählen.
        if let [m] = b.solar.module.as_slice() {
            f.modul = m.id.clone();
        }
        if let Some((dach, teil, kante)) = ort {
            (f.dach, f.teil, f.kante) = (dach, teil, kante);
        } else if let [d] = daecher(b) {
            if let [(k, _)] = d.benannte_flaechen(&d.flaechen().unwrap_or_default())[..] {
                (f.dach, f.teil, f.kante) = (d.id.clone(), k.0, k.1);
            }
        }
        Self::neu(Eingabe::Feld(Box::new(f)))
    }
    pub(super) fn feld(x: &Feld) -> Self {
        let a = &x.angabe;
        let (staender, doppel) = match a.aufstellung {
            Aufstellung::Dachparallel {} => Default::default(),
            Aufstellung::Aufgestaendert { neigung, ausrichtung, sonnenhoehe } => {
                ([neigung, ausrichtung, sonnenhoehe].map(komma), Default::default())
            }
            Aufstellung::OstWest { neigung, ausrichtung, spalt, gasse } => {
                ([komma(neigung), komma(ausrichtung), String::new()], [spalt, gasse].map(komma))
            }
        };
        let (brand, brandabstand, brandkanten, brandbeleg) = match &a.brandschutz {
            None => (Brand::Offen, String::new(), Vec::new(), Beleg::default()),
            Some(b) if b.abstand > 0. => (Brand::Abstand, komma(b.abstand), b.kanten.clone(), b.beleg.clone()),
            Some(b) => (Brand::Keiner, String::new(), Vec::new(), b.beleg.clone()),
        };
        Self::neu(Eingabe::Feld(Box::new(Feldform {
            id: x.id.clone(),
            name: x.name.clone(),
            dach: a.dach.clone(),
            teil: a.teil,
            kante: a.kante,
            modul: a.modul.clone(),
            format: a.format,
            fuge: komma(a.fuge),
            staender,
            ost_west: matches!(a.aufstellung, Aufstellung::OstWest { .. }),
            doppel,
            rand: komma(a.abstand.rand),
            hindernis: komma(a.abstand.hindernis),
            beleg: a.abstand.beleg.clone(),
            brand,
            brandabstand,
            brandkanten,
            brandbeleg,
            unterbau: a.unterbau.as_ref().map(|u| (komma(u.wert), u.beleg.clone())),
        })))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self, b: &Book) -> R<Vorgang> {
        match &self.eingabe {
            Eingabe::Modul(f) => f.lesen(),
            Eingabe::Feld(f) => f.lesen(b),
            Eingabe::Wechselrichter(f) => f.lesen(),
            Eingabe::Strang(f) => f.lesen(),
            Eingabe::Temperatur(f) => f.lesen(),
            Eingabe::Vorgang { vorgang, .. } => Ok(vorgang.clone()),
        }
    }
    /// Kennung des bearbeiteten Felds.
    pub(super) fn feld_id(&self) -> Option<&String> {
        match &self.eingabe {
            Eingabe::Feld(f) => Some(&f.id),
            Eingabe::Strang(f) => Some(&f.feld),
            Eingabe::Vorgang {
                vorgang: Vorgang::Belegen { id } | Vorgang::Bereinigen { id } | Vorgang::FeldEntfernen { id },
                ..
            } => Some(id),
            _ => None,
        }
    }
    /// Kennung des bearbeiteten Strangs. Seine Werte erscheinen vollständig.
    fn strang_id(&self) -> Option<&String> {
        match &self.eingabe {
            Eingabe::Strang(f) => Some(&f.id),
            _ => None,
        }
    }
    pub(super) fn flaeche(&self) -> Option<(String, usize, usize)> {
        match &self.eingabe {
            Eingabe::Feld(f) if !f.dach.is_empty() => Some((f.dach.clone(), f.teil, f.kante)),
            _ => None,
        }
    }
    pub(super) fn flaeche_waehlen(&mut self, dach: String, teil: usize, kante: usize) {
        if let Eingabe::Feld(f) = &mut self.eingabe {
            if f.dach != dach {
                f.brandkanten.clear();
            }
            (f.dach, f.teil, f.kante) = (dach, teil, kante);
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
        .id_salt("solar-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Modul(m) => modulfelder(ui, m),
                Eingabe::Feld(x) => feldfelder(ui, u.book, x),
                Eingabe::Wechselrichter(w) => wechselfelder(ui, w),
                Eingabe::Strang(x) => strangfelder(ui, u.book, &bild.bisher, x),
                Eingabe::Temperatur(t) => temperaturfelder(ui, t),
                Eingabe::Vorgang { titel, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(w)) => {
                    ui.label(txt(format!("Vorschau: {}", w.text)).size(13.).color(TEAL));
                    let id = f.feld_id().filter(|_| !matches!(f.eingabe, Eingabe::Strang(_)));
                    for x in w.ergebnis.felder.iter().filter(|x| Some(&x.id) == id) {
                        match &x.fehler {
                            Some(g) => {
                                ui.label(txt(format!("Nicht prüfbar: {g}")).size(13.).color(RED));
                            }
                            None => spalte::ergebnis(ui, x),
                        }
                    }
                    // Ein geändertes Modul wirkt auf alle Felder, die es verwenden.
                    if matches!(f.eingabe, Eingabe::Modul(_)) {
                        for t in w.ergebnis.felder.iter().filter_map(Feldstand::meldung) {
                            ui.label(txt(t).size(13.).color(RED));
                        }
                    }
                    if !matches!(f.eingabe, Eingabe::Feld(_)) {
                        spalte::strangbefunde(ui, &w.book, &w.ergebnis, f.strang_id());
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
fn belegfelder(ui: &mut Ui, was: &str, b: &mut Beleg) {
    textfeld(ui, &format!("Quelle {was}"), "Datenblatt, Regelwerk oder Festlegung", &mut b.quelle);
    textfeld(ui, &format!("Stand der Quelle {was}"), "Ausgabe oder Datum", &mut b.stand);
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 15.));
}

fn modulfelder(ui: &mut Ui, m: &mut Modulform) {
    ui.label(bold("Modul nach Datenblatt", 18.));
    ui.horizontal_wrapped(|ui| {
        for art in Art::ALLE {
            ui.radio_value(&mut m.art, art, art.titel());
        }
    });
    textfeld(ui, "Name", "Bezeichnung laut Datenblatt", &mut m.name);
    let [b, l, d, masse, w] = &mut m.zahlen;
    textfeld(ui, "Breite in mm, kurze Seite", "Breite in mm", b);
    textfeld(ui, "Länge in mm, lange Seite", "Länge in mm", l);
    textfeld(ui, "Dicke in mm", "Dicke, sonst offen", d);
    textfeld(ui, "Masse in kg", "Masse, sonst offen", masse);
    if m.art == Art::Photovoltaik {
        textfeld(ui, "Nennleistung in W", "Leistung, sonst offen", w);
        let mut an = m.strom.is_some();
        if ui.checkbox(&mut an, "Elektrische Kennwerte für Stränge").changed() {
            m.strom = an.then(Default::default);
        }
        if let Some([uoc, umpp, isc, impp, tk, tk_mpp]) = &mut m.strom {
            ui.label(txt("Werte bei Standardprüfbedingungen"));
            textfeld(ui, "Leerlaufspannung in V", "Uoc in V", uoc);
            textfeld(ui, "MPP-Spannung in V", "Umpp in V", umpp);
            textfeld(ui, "Kurzschlussstrom in A", "Isc in A", isc);
            textfeld(ui, "MPP-Strom in A", "Impp in A", impp);
            textfeld(ui, "Temperaturkoeffizient Leerlaufspannung in % je K", "negativer Wert, Uoc", tk);
            textfeld(ui, "Temperaturkoeffizient MPP-Spannung in % je K", "negativer Wert, sonst offen", tk_mpp);
        }
    } else {
        textfeld(ui, "Aperturfläche in m²", "Aperturfläche, sonst offen", &mut m.apertur);
    }
    belegfelder(ui, "der Moduldaten", &mut m.beleg);
}

fn wechselfelder(ui: &mut Ui, w: &mut Wechselform) {
    ui.label(bold("Wechselrichter nach Datenblatt", 18.));
    textfeld(ui, "Name", "Bezeichnung laut Datenblatt", &mut w.name);
    let [umax, von, bis, imax, iscmax, n] = &mut w.zahlen;
    ui.label(txt("Spannungen und Ströme gelten je MPP-Eingang."));
    textfeld(ui, "Höchste Eingangsspannung in V", "Umax in V", umax);
    textfeld(ui, "MPP-Bereich ab V", "MPP von", von);
    textfeld(ui, "MPP-Bereich bis V", "MPP bis", bis);
    textfeld(ui, "Größter Betriebsstrom in A", "Imax in A", imax);
    textfeld(ui, "Größter Kurzschlussstrom in A", "Isc,max in A", iscmax);
    textfeld(ui, "Zahl der MPP-Eingänge", "Anzahl", n);
    belegfelder(ui, "des Wechselrichters", &mut w.beleg);
}

fn pv_felder(b: &Book) -> impl Iterator<Item = &Feld> {
    b.solar.felder.iter().filter(|f| b.solar.modul(&f.angabe.modul).is_some_and(|m| m.art == Art::Photovoltaik))
}
fn strangfelder(ui: &mut Ui, b: &Book, a: &Auswertung, f: &mut Strangform) {
    ui.label(bold("Strang", 18.));
    textfeld(ui, "Name", "Name des Strangs", &mut f.name);
    ui.label(bold("Modulfeld", 13.));
    let name = b.solar.feld(&f.feld).map_or("Modulfeld wählen", |x| x.name.as_str());
    ComboBox::from_id_salt("solar-strangfeld").selected_text(name).width(300.).show_ui(ui, |ui| {
        for x in pv_felder(b) {
            ui.selectable_value(&mut f.feld, x.id.clone(), x.name.as_str());
        }
    });
    match a.felder.iter().find(|x| x.id == f.feld) {
        Some(x) if x.doppelt() => {
            for (i, s) in x.seiten.iter().enumerate() {
                ui.radio_value(&mut f.seite, i, format!("{} · {} Module", s.text(), s.anzahl));
            }
        }
        Some(x) => {
            f.seite = 0;
            ui.label(txt(format!("Gültige Module im Feld: {}", x.anzahl)));
        }
        None => {}
    }
    textfeld(ui, "Module in Reihe", "Module je Strang", &mut f.module);
    textfeld(ui, "Gleiche Stränge parallel", "Anzahl parallel", &mut f.parallel);
    ui.label(bold("Wechselrichter", 13.));
    let w = b.solar.wechselrichter.iter().find(|w| w.id == f.wechselrichter);
    let name = w.map_or("Wechselrichter wählen", |w| w.name.as_str());
    ComboBox::from_id_salt("solar-strangwechselrichter").selected_text(name).width(300.).show_ui(ui, |ui| {
        for x in &b.solar.wechselrichter {
            ui.selectable_value(&mut f.wechselrichter, x.id.clone(), x.name.as_str());
        }
    });
    if let Some(w) = w {
        f.eingang = f.eingang.clamp(1, w.eingaenge);
        ui.horizontal(|ui| {
            ui.label(bold("MPP-Eingang", 13.));
            ui.add(DragValue::new(&mut f.eingang).range(1..=w.eingaenge));
            ui.label(txt(format!("von {}", w.eingaenge)));
        });
    }
}
fn temperaturfelder(ui: &mut Ui, t: &mut Temperaturform) {
    ui.label(bold("Zelltemperaturen für Stränge", 18.));
    ui.label(txt("Die niedrigste bestimmt die Leerlaufspannung, die höchste den unteren Rand des MPP-Bereichs."));
    textfeld(ui, "Niedrigste Zelltemperatur in °C", "Tiefstwert in °C", &mut t.min);
    textfeld(ui, "Höchste Zelltemperatur in °C", "Höchstwert in °C", &mut t.max);
    belegfelder(ui, "der Zelltemperaturen", &mut t.beleg);
}

fn feldfelder(ui: &mut Ui, b: &Book, f: &mut Feldform) {
    ui.label(bold("Modulfeld", 18.));
    textfeld(ui, "Name", "Name des Felds", &mut f.name);
    flaechenwahl(ui, b, f);
    let name = b.solar.modul(&f.modul).map_or("Modul wählen", |m| m.name.as_str());
    ui.label(bold("Modul", 13.));
    ComboBox::from_id_salt("solar-modul").selected_text(name).width(300.).show_ui(ui, |ui| {
        for m in &b.solar.module {
            ui.selectable_value(&mut f.modul, m.id.clone(), format!("{} · {}", m.name, m.art.titel()));
        }
    });
    ui.horizontal_wrapped(|ui| {
        for x in Format::ALLE {
            ui.radio_value(&mut f.format, x, x.titel());
        }
    });
    textfeld(ui, "Fuge zwischen Modulen in mm", "Fuge in mm", &mut f.fuge);
    if f.neigung(b).is_some_and(|n| n <= FLACH_BIS) {
        abschnitt(ui, "Aufständerung");
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut f.ost_west, false, "Nach einer Seite");
            ui.radio_value(&mut f.ost_west, true, "Ost-West, Rücken an Rücken");
        });
        let doppelt = f.ost_west;
        let [n, a, s] = &mut f.staender;
        textfeld(ui, "Modulneigung in °", "gegen die Waagerechte", n);
        textfeld(ui, "Ausrichtung im Plan in °", "0 oben, 90 rechts, 180 unten", a);
        if let (Some(nord), Ok(a)) = (b.analysis.nordwinkel(), zahl_lesen(a, "")) {
            let azimut = (a - nord).rem_euclid(360.);
            let mut t = format!("Himmelsrichtung {} ({}°)", crate::solar::belegung::himmelsrichtung(azimut), zahl(azimut, 0));
            if doppelt {
                let g = (azimut + 180.).rem_euclid(360.);
                t += &format!(" und {} ({}°)", crate::solar::belegung::himmelsrichtung(g), zahl(g, 0));
            }
            ui.label(txt(t));
        }
        if doppelt {
            let [spalt, gasse] = &mut f.doppel;
            textfeld(ui, "Abstand der beiden Oberkanten in mm", "Oberkanten in mm", spalt);
            textfeld(ui, "Freie Gasse zwischen Doppelreihen in m", "Gasse in m", gasse);
        } else {
            textfeld(ui, "Sonnenhöhe für den Reihenabstand in °", "Sonnenhöhe in °", s);
            ui.label(txt("Bei dieser Sonnenhöhe von vorn verschattet keine Reihe die nächste."));
        }
    }
    abschnitt(ui, "Abstände");
    if let Some(x) = b.solar.felder.iter().rev().find(|x| x.id != f.id) {
        if f.rand.is_empty() && f.hindernis.is_empty() && ui.button(format!("Aus „{}“ übernehmen", x.name)).clicked() {
            let a = &x.angabe.abstand;
            (f.rand, f.hindernis, f.beleg) = (komma(a.rand), komma(a.hindernis), a.beleg.clone());
        }
    }
    textfeld(ui, "Zu Dachrand, First, Grat und Kehle in m", "Randabstand in m", &mut f.rand);
    textfeld(ui, "Zu Gauben und Abläufen in m", "Abstand zu Hindernissen in m", &mut f.hindernis);
    belegfelder(ui, "der Abstände", &mut f.beleg);

    abschnitt(ui, "Brandschutzabstand");
    ui.radio_value(&mut f.brand, Brand::Offen, "Noch offen");
    ui.radio_value(&mut f.brand, Brand::Keiner, "Laut Quelle nicht nötig");
    ui.radio_value(&mut f.brand, Brand::Abstand, "Abstand zu Dachkanten");
    if f.brand == Brand::Abstand {
        textfeld(ui, "Abstand ab Außenwandflucht in m", "Brandschutzabstand in m", &mut f.brandabstand);
        kantenwahl(ui, b, f);
    }
    if f.brand != Brand::Offen {
        belegfelder(ui, "zum Brandschutz", &mut f.brandbeleg);
    }

    abschnitt(ui, "Unterkonstruktion");
    let mut an = f.unterbau.is_some();
    if ui.checkbox(&mut an, "Masse je Modul ist belegt").changed() {
        f.unterbau = an.then(Default::default);
    }
    if let Some((m, q)) = &mut f.unterbau {
        textfeld(ui, "Masse je Modul in kg, mit Ballast", "Masse der Unterkonstruktion in kg", m);
        belegfelder(ui, "der Unterkonstruktion", q);
    }
}

fn flaechenwahl(ui: &mut Ui, b: &Book, f: &mut Feldform) {
    let text = |d: &Dach, (t, k): (usize, usize)| format!("{} · {}", d.name, d.teilname((t, k)));
    let jetzt = daecher(b).iter().find(|d| d.id == f.dach).map(|d| text(d, (f.teil, f.kante)));
    ui.label(bold("Dachfläche", 13.));
    let mut neu = None;
    ComboBox::from_id_salt("solar-flaeche")
        .selected_text(jetzt.unwrap_or("Dachfläche wählen".into()))
        .width(300.)
        .show_ui(ui, |ui| {
            for d in daecher(b) {
                for (k, _) in d.benannte_flaechen(&d.flaechen().unwrap_or_default()) {
                    let an = f.dach == d.id && (f.teil, f.kante) == k;
                    if ui.selectable_label(an, text(d, k)).clicked() {
                        neu = Some((d.id.clone(), k));
                    }
                }
            }
        });
    if let Some((dach, k)) = neu {
        if f.dach != dach {
            f.brandkanten.clear();
        }
        (f.dach, f.teil, f.kante) = (dach, k.0, k.1);
    }
    match f.neigung(b) {
        Some(n) if n <= FLACH_BIS => ui.label(txt(format!("Neigung {}°, Module stehen aufgeständert", zahl(n, 1)))),
        Some(n) => ui.label(txt(format!("Neigung {}°, Module liegen dachparallel", zahl(n, 1)))),
        None => ui.label(txt("Auch per Klick in der Aufsicht")),
    };
}

fn kantenwahl(ui: &mut Ui, b: &Book, f: &mut Feldform) {
    let Some(d) = daecher(b).iter().find(|d| d.id == f.dach) else { return };
    ui.label(bold("Gilt an", 13.));
    for (teil, t) in d.teile.iter().enumerate() {
        for (kante, rolle) in t.kanten.iter().enumerate().filter(|(_, r)| **r != Kante::Anschluss) {
            let k = Dachkante { teil, kante };
            let mut an = f.brandkanten.contains(&k);
            if ui.checkbox(&mut an, format!("{} · {}", k.name(), rolle.titel())).changed() {
                match f.brandkanten.iter().position(|x| *x == k) {
                    Some(i) => {
                        f.brandkanten.remove(i);
                    }
                    None => f.brandkanten.push(k),
                }
            }
        }
    }
}
