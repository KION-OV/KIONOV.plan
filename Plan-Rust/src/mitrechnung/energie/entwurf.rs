//! LIVE-03 · Gemeinsamer Überschlag für Energie und Raumluft.
//!
//! Heizlast (HEI-01) und Luftbilanz (LUE-03) rechnen mit ihren eigenen Kernen.
//! Dieses Modul ergänzt auf einer Kopie nur die Eingaben, die im Projekt noch
//! fehlen, und nennt jede davon. Das Projekt selbst bleibt unverändert.
//!
//! Beide Fächer brauchen dasselbe Ergebnis. Es entsteht deshalb einmal je
//! Inhalt des Projekts. Räume ohne Änderung übernimmt der Rechenstand.
use super::annahmen::{self as an, Annahme, Belegt, Nutzung};
use crate::{
    analyse::raumhuelle::{Art, Aufbau, Nach, Raumhuelle, Teil, Ueberschlag},
    baukoerper::dach::{daecher, Dachtyp},
    detail::Book,
    heizlast::{self, Bauteilwerte, Groesse, Heizung, Kennwert, Luft, Raumwerte},
    library::components::Spec,
    lueftung::{self, Befundart, Ort, Raumluft, Sollwert},
    mitrechnung::{Abbruch, Modellstand},
    rechnung::{pruefsumme, Rechenstand},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

type R<T> = Result<T, String>;

/// Außentemperatur für den Rechenkern, solange das Projekt keine nennt. Sie
/// dient nur dazu, U-Werte und Luftströme zu ermitteln. Watt erscheinen dann
/// nirgends.
const BEZUG: f64 = 0.;
const STAND: &str = "Startannahme";
/// Zusätzliche Dämmung für den Rat in mm.
pub(crate) const MEHR: f64 = 40.;

/// Fläche an Außenluft, Erdreich oder einem unbeheizten Raum.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aussenteil {
    pub raum: String,
    pub ix: usize,
    pub key: String,
    pub art: Art,
    /// Gegenseite. Eine Wand kann an mehrere grenzen, etwa an ein Nachbarhaus
    /// und an Außenluft. Bei Räumen steht der Schlüssel.
    pub gegen: String,
    pub flaeche: f64,
    pub u: f64,
    /// Kennung des Aufbaus. Der U-Wert eines Fensters hängt auch von seiner
    /// Größe ab, der Aufbau bleibt dabei derselbe.
    pub aufbau: String,
    /// Temperaturdifferenz in K. Ohne Außentemperatur die Abminderung
    /// gegenüber Außenluft.
    pub faktor: f64,
}
impl Aussenteil {
    /// Wärmeverlust in W, ohne Außentemperatur in W/K.
    pub fn verlust(&self) -> f64 {
        self.flaeche * self.u * self.faktor
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raum {
    pub key: String,
    pub ix: usize,
    pub name: String,
    /// Heizlast in W, ohne Außentemperatur Wärmeverlust in W/K.
    pub bedarf: f64,
}

/// Was dickere Dämmung an einer Bauteilgruppe ändert.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Daemmung {
    pub art: Art,
    pub vorher: f64,
    pub nachher: f64,
}

/// Zerlegt die Änderung der Hüllverluste gegenüber dem vorigen Stand:
/// Δ(A·U·f) = ΔA·U₀·f + A₁·ΔU·f + Rest aus anderen Temperaturen. Bleibt der
/// Aufbau derselbe, zählt auch ΔU zur geänderten Größe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wirkung {
    pub flaeche: f64,
    pub aufbau: f64,
    pub temperatur: f64,
}
pub(crate) fn wirkung(alt: &[Aussenteil], neu: &[Aussenteil]) -> Wirkung {
    let name = |t: &Aussenteil| (t.raum.clone(), t.key.clone(), t.art, t.gegen.clone());
    let mut alt: BTreeMap<_, &Aussenteil> = alt.iter().map(|t| (name(t), t)).collect();
    let mut w = Wirkung::default();
    for t in neu {
        let Some(a) = alt.remove(&name(t)) else {
            w.flaeche += t.verlust();
            continue;
        };
        let mut flaeche = (t.flaeche - a.flaeche) * a.u * t.faktor;
        let mut aufbau = t.flaeche * (t.u - a.u) * t.faktor;
        if a.aufbau == t.aufbau {
            flaeche += std::mem::take(&mut aufbau);
        }
        w.flaeche += flaeche;
        w.aufbau += aufbau;
        w.temperatur += t.verlust() - a.verlust() - flaeche - aufbau;
    }
    w.flaeche -= alt.values().map(|a| a.verlust()).sum::<f64>();
    w
}

/// Luftmengen in m³/h. `None` heißt offen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mengen {
    pub zu: Option<f64>,
    pub ab: Option<f64>,
    /// Unwucht aus Angaben des Projekts.
    pub warnungen: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Entwurf {
    projekt: String,
    /// Neu gerechnete Schritte der Heizlast. Alle übrigen kamen aus dem
    /// Rechenstand.
    pub gerechnet: usize,
    pub aussen: Option<f64>,
    pub raeume: Vec<Raum>,
    pub teile: Vec<Aussenteil>,
    /// Name je Raumschlüssel ohne Geschoss.
    pub namen: BTreeMap<String, String>,
    /// Himmelsrichtung der Außenseite in Grad ab Nord, nur mit Nordwinkel.
    pub azimut: BTreeMap<String, f64>,
    pub huelle: f64,
    /// Lüftungsverlust des Gebäudes.
    pub lueftung: f64,
    /// ENE-03: Wärmebrücken. In `summe` nicht enthalten.
    pub bruecken: super::bruecken::Bruecken,
    pub daemmung: Vec<Daemmung>,
    pub wirkung: Option<Wirkung>,
    pub mengen: Mengen,
    pub annahmen_waerme: Vec<String>,
    pub annahmen_luft: Vec<String>,
    pub offen_waerme: Vec<String>,
    pub offen_luft: Vec<String>,
}
impl Entwurf {
    pub fn summe(&self) -> f64 {
        self.huelle + self.lueftung
    }
    /// ENE-03: Hülle, Lüftung und Wärmebrücken.
    pub fn gesamt(&self) -> f64 {
        self.summe() + self.bruecken.verlust
    }
}

/// Rechenstände beider Kerne und das letzte Ergebnis.
#[derive(Default)]
struct Innen {
    schluessel: String,
    heizung: Rechenstand,
    luft: Rechenstand,
    letzter: Option<Arc<Entwurf>>,
}
pub(crate) struct Speicher(Mutex<Option<Innen>>);
/// Speicher der laufenden Anwendung. Prüfungen verwenden eigene.
pub(crate) static SPEICHER: Speicher = Speicher::neu();

impl Speicher {
    pub const fn neu() -> Self {
        Self(Mutex::new(None))
    }
    /// Rechnet einen neuen Projektstand oder gibt das fertige Ergebnis zurück.
    /// Fragt das zweite Fach während der Rechnung, wartet es darauf.
    pub fn hole(&self, m: &Modellstand, abbruch: &Abbruch) -> R<Option<Arc<Entwurf>>> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        let schluessel = schluessel(m);
        let mut platz = self.0.lock().unwrap_or_else(|e| {
            // Nach einem Absturz ist der Rechenstand unbrauchbar.
            self.0.clear_poison();
            let mut p = e.into_inner();
            *p = None;
            p
        });
        let innen = platz.get_or_insert_with(Default::default);
        if let Some(e) = innen.letzter.as_ref().filter(|_| innen.schluessel == schluessel) {
            return Ok(Some(e.clone()));
        }
        let Some(mut neu) = rechne(m, &mut innen.heizung, &mut innen.luft, abbruch)? else {
            return Ok(None);
        };
        neu.wirkung = (innen.letzter.as_ref())
            .filter(|a| !a.projekt.is_empty() && a.projekt == neu.projekt && a.aussen == neu.aussen)
            .map(|a| wirkung(&a.teile, &neu.teile));
        let neu = Arc::new(neu);
        innen.schluessel = schluessel;
        innen.letzter = Some(neu.clone());
        Ok(Some(neu))
    }
}

/// Prüfsumme aller Angaben, die in die Rechnung eingehen. Die Bearbeitungsuhr
/// genügt nicht, sie beginnt mit jedem geladenen Projekt von vorn.
fn schluessel(m: &Modellstand) -> String {
    let b = &m.book;
    pruefsumme(&(
        (&m.doc, &b.house, &b.meta.uid, &b.meta.revision, format!("{:?}", b.identity)),
        (&b.walls, &b.windows, &b.volumes, &b.rooms, &b.teilebenen),
        (&b.physics, &b.analysis, &b.heizung, &b.lueftung),
        b.zonen.beheizte_raeume(), // ENE-01
        (&b.waermebruecken, &b.balkone), // ENE-03
    ))
}

/// Zählt gleiche Angaben, damit jede nur einmal in der Liste steht.
#[derive(Default)]
struct Liste(BTreeMap<String, usize>);
impl Liste {
    fn dazu(&mut self, text: impl Into<String>) {
        *self.0.entry(text.into()).or_default() += 1;
    }
    fn texte(self, einzahl: &str, mehrzahl: &str) -> impl Iterator<Item = String> {
        let (e, m) = (einzahl.to_owned(), mehrzahl.to_owned());
        (self.0.into_iter()).map(move |(t, n)| format!("{t} ({n} {})", if n == 1 { &e } else { &m }))
    }
}

/// Zahl ohne überflüssige Nullen mit Dezimalkomma.
pub(crate) fn zahl(v: f64) -> String {
    ((v * 100.).round() / 100. + 0.).to_string().replace('.', ",").replace('-', "−")
}
fn kennwert(wert: f64, titel: &str) -> Kennwert {
    let quelle = heizlast::Quelle { titel: titel.into(), stand: STAND.into() };
    // Unabhängig von der Eingaberevision des Projekts, sonst würde jede fremde
    // Eingabe alle Räume neu rechnen lassen.
    Kennwert { wert, quelle, eingabe: 1 }
}

fn rechne(
    m: &Modellstand,
    heizstand: &mut Rechenstand,
    luftstand: &mut Rechenstand,
    abbruch: &Abbruch,
) -> R<Option<Entwurf>> {
    let mut u = Raumhuelle::ueberschlag(&m.doc, &m.book);
    if abbruch.gesetzt() {
        return Ok(None);
    }
    let mut e = Entwurf { projekt: m.book.meta.uid.clone(), ..Default::default() };
    if u.huelle.zonen.is_empty() {
        let text = "Noch kein geschlossener Raum. Sobald Wände einen Raum bilden, beginnt die Rechnung.";
        e.offen_waerme.push(text.into());
        e.offen_luft.push(text.into());
        return Ok(Some(e));
    }
    let nutzung: BTreeMap<String, Nutzung> =
        u.raeume.iter().map(|(k, (name, n))| (k.clone(), Nutzung::aus(name, n))).collect();
    e.namen = u.raeume.iter().map(|(k, (name, _))| (k.clone(), name.clone())).collect();

    let mut h = m.book.heizung.clone();
    // ENE-01, KUE-01: In einer beheizten Zone gilt kein Raum nur wegen seines
    // Namens als unbeheizt. Ohne Zonen bleibt alles unverändert.
    let beheizt = m.book.zonen.beheizte_raeume();
    for z in u.huelle.zonen.iter().filter(|z| beheizt.contains(z.key.as_str())) {
        h.raeume.entry(z.key.clone()).or_insert_with(|| Raumwerte { name: z.name.clone(), ..Default::default() });
    }
    e.aussen = h.projekt.get(&Groesse::Aussentemperatur).map(|k| k.wert);
    let angenommen = heizung_ergaenzen(&mut h, &u, &nutzung, &mut e);
    let aufbauten = aufbauten_ergaenzen(&mut u, &mut h, &m.book, &mut e);
    let bilanz = heizlast::Bilanz::neu(&u.huelle, &m.book.lueftung, &h, heizstand)?;
    // Das Archiv dient Freigaben. Hier würde es nur Speicher belegen.
    e.gerechnet = heizstand.archiv.len();
    heizstand.archiv.clear();
    if abbruch.gesetzt() {
        return Ok(None);
    }
    auswerten(&u, &h, &bilanz, &angenommen, &aufbauten, &mut e);
    super::bruecken::auswerten(&u, &h, &m.book.waermebruecken, &mut e); // ENE-03
    if let Some(nord) = m.book.analysis.nordwinkel() {
        e.azimut = u.richtung.iter().map(|(k, w)| (k.clone(), (w - nord).rem_euclid(360.))).collect();
    }
    luftmengen(m, &nutzung, luftstand, &mut e)?;
    luftstand.archiv.clear();
    if abbruch.gesetzt() {
        return Ok(None);
    }
    Ok(Some(e))
}

/// Ergänzt Temperaturen, Luftwechsel und Stoffwerte. Liefert die Räume, deren
/// Luftwechsel angenommen ist.
fn heizung_ergaenzen(
    h: &mut Heizung,
    u: &Ueberschlag,
    nutzung: &BTreeMap<String, Nutzung>,
    e: &mut Entwurf,
) -> BTreeSet<String> {
    let mut raeume = Liste::default();
    let mut angenommen = BTreeSet::new();
    if e.aussen.is_none() {
        h.projekt.insert(Groesse::Aussentemperatur, kennwert(BEZUG, "Rechenbezug ohne Außentemperatur"));
        e.offen_waerme.push(
            "Außentemperatur fehlt. Bis sie im Fenster „Heizlast“ steht, gelten die Verluste je Grad Temperaturunterschied."
                .into(),
        );
    }
    let aussen = e.aussen.unwrap_or(BEZUG);
    let gemindert = |fx: f64| an::INNEN - fx * (an::INNEN - aussen);
    for z in &u.huelle.zonen {
        let art = nutzung.get(&z.key).copied().unwrap_or(Nutzung::Unbekannt);
        let vorhanden = h.raeume.contains_key(&z.key);
        let r = h.raeume.entry(z.key.clone()).or_insert_with(|| Raumwerte { name: z.name.clone(), ..Default::default() });
        if u.unbeheizt.contains(&z.key) {
            r.unbeheizt = true;
        } else if !vorhanden && art == Nutzung::Unbeheizt {
            r.unbeheizt = true;
            raeume.dazu(format!("{} gelten als unbeheizt. Annahme ohne Beleg", art.name()));
        }
        if r.unbeheizt {
            if r.temperatur.is_none() {
                let (fx, quelle) = an::FX_UNBEHEIZT;
                r.temperatur = Some(kennwert(gemindert(fx), quelle));
                raeume.dazu(format!("Unbeheizte Räume: {} der Temperaturdifferenz nach außen. {quelle}", zahl(fx)));
            }
            continue;
        }
        if r.temperatur.is_none() {
            // Als unbeheizt erkannt, aber im Projekt mit eigenen Angaben geführt.
            let (grad, quelle) = art.temperatur().unwrap_or((an::INNEN, "wie Wohnräume, ohne eigenen Beleg"));
            r.temperatur = Some(kennwert(grad, quelle));
            raeume.dazu(format!("{}: {} °C, {quelle}", art.name(), zahl(grad)));
        }
        if r.luft.is_none() {
            let (n, quelle) = an::LUFTWECHSEL;
            r.luft = Some(Luft::Luftwechsel { wert: kennwert(n, quelle) });
            angenommen.insert(z.key.clone());
            let (g, _) = an::LUFTWECHSEL_GEBAEUDE;
            raeume.dazu(format!(
                "Luftwechsel {} je Stunde im Raum, {} für das ganze Gebäude. Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020",
                zahl(n),
                zahl(g)
            ));
        }
    }
    e.annahmen_waerme.extend(raeume.texte("Raum", "Räume"));
    if let std::collections::btree_map::Entry::Vacant(platz) = h.projekt.entry(Groesse::Luftwaerme) {
        let (wert, quelle) = an::LUFTWAERME;
        platz.insert(kennwert(wert, quelle));
        e.annahmen_waerme.push(format!("Wärmekapazität der Luft {} Wh/(m³·K). {quelle}", zahl(wert)));
    }
    let boden = u.huelle.zonen.iter().flat_map(|z| &z.teile).any(|t| t.nach == Nach::Erdreich);
    if boden && !h.projekt.contains_key(&Groesse::Erdreichtemperatur) {
        let (fx, quelle) = an::FX_ERDREICH;
        h.projekt.insert(Groesse::Erdreichtemperatur, kennwert(gemindert(fx), quelle));
        e.annahmen_waerme.push(format!("Boden zum Erdreich: {} der Temperaturdifferenz nach außen. {quelle}", zahl(fx)));
    }
    angenommen
}

/// Alle bekannten Schichten je Bauteil und die Decken, über denen das Dach
/// selbst gedämmt ist.
struct Aufbauten {
    schichten: BTreeMap<String, Spec>,
    unter_dachhuelle: BTreeSet<String>,
}
/// Ergänzt fehlende Aufbauten in der Raumhülle.
fn aufbauten_ergaenzen(
    u: &mut Ueberschlag,
    h: &mut Heizung,
    book: &Book,
    e: &mut Entwurf,
) -> Aufbauten {
    let aussen = e.aussen.unwrap_or(BEZUG);
    let dachtyp = daecher(book).iter().find_map(|d| an::dach(Dachtyp::finden(&d.typ)?));
    let mut schichten = u.aufbauten.clone();
    let mut unter_dachhuelle = BTreeSet::new();
    let mut bauteile: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut offen = BTreeSet::new();
    let grad = |h: &Heizung, key: &str| h.raeume.get(key).and_then(|r| r.temperatur.as_ref()).map(|k| k.wert);
    let schluessel: Vec<String> = u.huelle.zonen.iter().map(|z| z.key.clone()).collect();
    let mut innen_schichten = false;
    // Die Gegentemperatur gilt je Wand. Grenzt eine Wand auch an ein
    // Nachbarhaus, gehört sie diesem Teil.
    let am_nachbarhaus: BTreeSet<String> = (u.huelle.zonen.iter().flat_map(|z| &z.teile))
        .filter(|t| t.nach == Nach::Nachbarhaus)
        .map(|t| t.key.clone())
        .collect();
    for z in &mut u.huelle.zonen {
        // Ein unbeheizter Raum hat keine Heizlast, seine Hülle zählt nicht.
        if h.raeume.get(&z.key).is_some_and(|r| r.unbeheizt) {
            continue;
        }
        for t in &mut z.teile {
            if let Nach::Zone(i) = t.nach {
                if grad(h, &z.key) == grad(h, &schluessel[i]) {
                    continue;
                }
            }
            let eingegeben = h.bauteile.get(&t.key).is_some_and(|b| b.u.is_some());
            if let Some(Aufbau::Unpassend(grund)) = &t.aufbau {
                offen.insert(format!("{}: Der zugeordnete Aufbau passt nicht. {grund}", t.name()));
            }
            match &t.aufbau {
                Some(Aufbau::U { .. }) => {}
                Some(Aufbau::Schichten { .. }) => innen_schichten = true,
                None | Some(Aufbau::Unpassend(_)) if eingegeben => {}
                // BIM-36: Für das Shedglas gilt kein Startwert der Fenster.
                None if t.glas.is_some() => {
                    offen.insert(format!("{}: Der U-Wert der Shedverglasung fehlt.", t.name()));
                }
                None | Some(Aufbau::Unpassend(_)) => {
                    if let Some((wert, quelle, version)) = analysewert(u.huellwerte.as_ref(), t.art) {
                        t.aufbau = Some(Aufbau::U { wert, kennung: "Analyse".into(), version, quelle });
                    } else {
                        let slot = u.inventar.0.get(&t.key);
                        let dicke = slot.and_then(|s| s.mm).unwrap_or(0.);
                        match annahme(t, dicke, book, dachtyp.as_ref()).and_then(|a| {
                            let wert = match (t.art, slot) {
                                (Art::Fenster, Some(s)) => a.spec.u(s)?,
                                _ => a.spec.opaque_u(),
                            };
                            Ok((a, wert))
                        }) {
                            Ok((a, wert)) => {
                                if t.nach == Nach::Dachraum && dachtyp.is_some() {
                                    unter_dachhuelle.insert(t.key.clone());
                                }
                                bauteile.entry(format!("{}: {}", t.art.name(), a.quelle)).or_default().insert(t.key.clone());
                                t.aufbau = Some(Aufbau::U {
                                    wert,
                                    kennung: STAND.into(),
                                    version: pruefsumme(&a.spec)[..16].into(),
                                    quelle: a.quelle.chars().take(90).collect(),
                                });
                                if t.art != Art::Fenster && t.art != Art::Tuer {
                                    schichten.insert(t.key.clone(), a.spec);
                                }
                            }
                            Err(grund) => {
                                offen.insert(format!("{}: {}.", t.name(), grund.trim_end_matches('.')));
                            }
                        }
                    }
                }
            }
            let (fx, quelle) = match t.nach {
                // Die Dämmung liegt im Dach, der Dachraum darunter bleibt warm.
                Nach::Dachraum if unter_dachhuelle.contains(&t.key) => (1., "Die Dämmung liegt in der Dachfläche, gerechnet mit der waagerechten Fläche"),
                Nach::Dachraum => an::FX_DACHRAUM,
                // Der übrige Teil bleibt offen, das meldet die Heizlast.
                Nach::Untergeschoss if am_nachbarhaus.contains(&t.key) => continue,
                Nach::Untergeschoss => an::FX_ERDREICH,
                Nach::Nachbarhaus => an::FX_NACHBARHAUS, // BIM-40
                _ => continue,
            };
            let b = h.bauteile.entry(t.key.clone()).or_insert_with(|| Bauteilwerte { name: t.name(), ..Default::default() });
            if b.rand.is_none() {
                b.rand = Some(kennwert(an::INNEN - fx * (an::INNEN - aussen), quelle));
                let wo = match t.nach {
                    Nach::Dachraum => "Decke unter dem Dach",
                    Nach::Nachbarhaus => "Wand zum Nachbarhaus",
                    _ => "Wand im Untergeschoss",
                };
                let text = format!("{wo}: {} der Temperaturdifferenz nach außen. {quelle}", zahl(fx));
                bauteile.entry(text).or_default().insert(t.key.clone());
            }
        }
    }
    if innen_schichten && !h.projekt.contains_key(&Groesse::Uebergang) {
        let (wert, quelle) = an::UEBERGANG;
        h.projekt.insert(Groesse::Uebergang, kennwert(wert, quelle));
        e.annahmen_waerme.push(format!("Übergangswiderstand {} m²K/W je Seite einer Innenwand. {quelle}", zahl(wert)));
    }
    let text = |(t, k): (String, BTreeSet<String>)| {
        format!("{t} ({} {})", k.len(), if k.len() == 1 { "Bauteil" } else { "Bauteile" })
    };
    e.annahmen_waerme.extend(bauteile.into_iter().map(text));
    e.offen_waerme.extend(offen);
    // Diese Zeilen machen sichtbar, wo der Überschlag großzügiger liest als
    // die Fachfenster.
    if !u.vorlaeufig.is_empty() {
        const ZEIGEN: usize = 4;
        let n = u.vorlaeufig.len();
        let rest = if n > ZEIGEN { format!(" und {} weitere", n - ZEIGEN) } else { String::new() };
        e.annahmen_waerme.push(format!(
            "Nur für den Überschlag: Offene Stellen der Raumhülle gelten als geschlossen. Heizlast und Analyse bleiben dort offen. {}{rest}",
            u.vorlaeufig[..n.min(ZEIGEN)].join("; ")
        ));
    }
    Aufbauten { schichten, unter_dachhuelle }
}

/// U-Wert aus den Hüllwerten der Analyse, nur mit Quelle und Version.
fn analysewert(w: Option<&([f64; 4], String, String)>, art: Art) -> Option<(f64, String, String)> {
    let (w, quelle, version) = w?;
    let i = match art {
        Art::Fenster => 0,
        Art::Tuer => 1,
        Art::Boden => 2,
        Art::Dach => 3,
        _ => return None,
    };
    Some((w[i], quelle.clone(), version.clone()))
}

fn annahme(t: &Teil, dicke: f64, book: &Book, dach: Option<&Annahme>) -> R<Annahme> {
    let aus = |id: &str| an::bibliothek(id).ok_or_else(|| "Startaufbau fehlt".to_owned());
    let nummer = t.key.split_once('-').and_then(|(_, n)| n.parse::<u32>().ok());
    if matches!(t.art, Art::Aussenwand | Art::Innenwand) && dicke <= 0. {
        return Err("Die Wand ist nicht überall gleich dick".into());
    }
    match t.art {
        Art::Aussenwand => an::aussenwand(nummer.and_then(|n| book.walls.get(&n)), dicke),
        Art::Innenwand => an::innenwand(dicke),
        Art::Fenster => aus("FE01"),
        Art::Tuer if matches!(t.nach, Nach::Zone(_)) => aus("TI01"),
        Art::Tuer => aus("TE01"),
        Art::DeckeOben | Art::DeckeUnten => aus("GD01"),
        Art::Dach => dach.cloned().map_or_else(|| aus("DA01"), Ok),
        Art::Boden => aus("BP01"),
        // BIM-38: Verglasung bekommt keinen Startwert, sonst wirkt sie belegt.
        Art::Glasdach | Art::Lichtband => Err("Der U-Wert der Verglasung fehlt".into()),
        Art::Giebel => Err("Der U-Wert der Giebelfläche fehlt".into()),
    }
}

/// Abminderung gegenüber Außenluft, solange die Außentemperatur fehlt.
fn abminderung(nach: Nach, dach_huellt: bool) -> f64 {
    let (fx, _): Belegt = match nach {
        Nach::Dachraum if !dach_huellt => an::FX_DACHRAUM,
        Nach::Aussen | Nach::Dachraum => return 1.,
        Nach::Erdreich | Nach::Untergeschoss => an::FX_ERDREICH,
        Nach::Zone(_) => an::FX_UNBEHEIZT,
        Nach::Nachbarhaus => an::FX_NACHBARHAUS,
    };
    fx
}

fn auswerten(
    u: &Ueberschlag,
    h: &Heizung,
    b: &heizlast::Bilanz,
    angenommen: &BTreeSet<String>,
    aufbauten: &Aufbauten,
    e: &mut Entwurf,
) {
    let unbeheizt = |key: &str| h.raeume.get(key).is_some_and(|r| r.unbeheizt);
    let rc = h.projekt.get(&Groesse::Luftwaerme).map_or(0., |k| k.wert);
    let anteil = an::LUFTWECHSEL_GEBAEUDE.0 / an::LUFTWECHSEL.0;
    let mut zuluft = false;
    for z in &u.huelle.zonen {
        if unbeheizt(&z.key) {
            continue;
        }
        let Some(r) = b.raum(&z.key) else { continue };
        let name = e.namen.get(&z.key).cloned().unwrap_or_else(|| z.name.clone());
        let Some(summe) = r.summe else {
            let grund = r.offen.first().map_or("Ergebnis fehlt", String::as_str);
            e.offen_waerme.push(format!("{name} fehlt in der Summe. {grund}"));
            continue;
        };
        let mut huelle = 0.;
        // Die Bilanz führt die Teile in der Reihenfolge der Raumhülle.
        for (t, zeile) in z.teile.iter().zip(&r.teile) {
            if matches!(t.nach, Nach::Zone(i) if !unbeheizt(&u.huelle.zonen[i].key)) {
                continue;
            }
            let (Some(wert), Some(dt)) = (zeile.u, zeile.dt) else { continue };
            let huellt = aufbauten.unter_dachhuelle.contains(&t.key);
            let teil = Aussenteil {
                raum: z.key.clone(),
                ix: z.ix,
                key: t.key.clone(),
                art: t.art,
                gegen: match t.nach {
                    Nach::Zone(i) => u.huelle.zonen[i].key.clone(),
                    nach => format!("{nach:?}"),
                },
                flaeche: t.flaeche,
                u: wert,
                aufbau: match &t.aufbau {
                    Some(Aufbau::U { version, .. } | Aufbau::Schichten { version, .. }) => version.clone(),
                    _ => format!("Eingabe {wert}"),
                },
                faktor: if e.aussen.is_some() { dt } else { abminderung(t.nach, huellt) },
            };
            huelle += teil.verlust();
            e.teile.push(teil);
        }
        // Überströmung aus Nachbarräumen hebt sich im Gebäude auf.
        let mut luft = 0.;
        for l in &r.stroeme {
            let von_aussen = l.name.starts_with("Außenluft");
            match (e.aussen, l.strom, l.phi) {
                (Some(_), _, Some(phi)) if von_aussen || l.name.starts_with("Zuluft") => luft += phi,
                (None, Some(v), _) if von_aussen => luft += v * rc,
                (None, Some(v), _) if v > 0. && l.name.starts_with("Zuluft") => zuluft = true,
                _ => {}
            }
        }
        e.huelle += huelle;
        e.lueftung += if angenommen.contains(&z.key) { luft * anteil } else { luft };
        let bedarf = if e.aussen.is_some() { summe.max(0.) } else { huelle + luft };
        e.raeume.push(Raum { key: z.key.clone(), ix: z.ix, name, bedarf });
    }
    if zuluft {
        e.offen_waerme.push("Die Zuluft aus dem Projekt zählt erst mit einer Außentemperatur.".into());
    }
    if e.raeume.is_empty() && e.offen_waerme.is_empty() {
        e.offen_waerme.push("Kein beheizter Raum. Im Raumbuch Name oder Nutzung eintragen.".into());
    }
    for art in [Art::Aussenwand, Art::Dach, Art::Boden] {
        let (mut vorher, mut nachher) = (0., 0.);
        for t in e.teile.iter().filter(|t| t.art == art) {
            let besser = aufbauten.schichten.get(&t.key).and_then(|s| an::mehr_daemmung(s, MEHR));
            vorher += t.verlust();
            nachher += t.flaeche * t.faktor * besser.map_or(t.u, |s| s.opaque_u().min(t.u));
        }
        if vorher - nachher > 1e-6 {
            e.daemmung.push(Daemmung { art, vorher, nachher });
        }
    }
    e.daemmung.sort_by(|a, b| (b.vorher - b.nachher).total_cmp(&(a.vorher - a.nachher)));
}

/// Zu- und Abluft. Räume mit eigenen Angaben im Projekt bleiben, wie sie sind.
fn luftmengen(
    m: &Modellstand,
    nutzung: &BTreeMap<String, Nutzung>,
    stand: &mut Rechenstand,
    e: &mut Entwurf,
) -> R<()> {
    let modell = lueftung::Modell::lesen(&m.doc, &m.book);
    let projekt = &m.book.lueftung;
    let mut l = projekt.clone();
    let soll = |wert: f64, titel: &str| {
        let quelle = lueftung::Quelle { titel: titel.into(), stand: STAND.into() };
        Some(Sollwert { wert, quelle, eingabe: 1, flaeche: None })
    };
    let mut wohnen = vec![];
    let mut ohne = Liste::default();
    let mut abluft = false;
    for r in &modell.raeume {
        if projekt.raeume.contains_key(&r.key) {
            continue;
        }
        let art = nutzung.get(&r.key).copied().unwrap_or(Nutzung::Unbekannt);
        let (zu, ab) = match (art, art.abluft()) {
            (_, Some(ab)) => {
                abluft = true;
                (0., ab)
            }
            (Nutzung::Wohnen, _) => {
                wohnen.push((r.key.clone(), r.flaeche));
                (0., 0.)
            }
            (Nutzung::Neben | Nutzung::Treppenhaus, _) => (0., 0.),
            (Nutzung::Unbeheizt, _) => continue,
            _ => {
                ohne.dazu(match art {
                    Nutzung::Buero => "Luftmengen für Büros und Gasträume fehlen. Dafür braucht es die Personenzahl",
                    _ => "Luftmengen fehlen, weil die Nutzung nicht erkennbar ist. Im Raumbuch Name oder Nutzung eintragen",
                });
                continue;
            }
        };
        let eintrag = Raumluft { name: r.name.clone(), zuluft: soll(zu, "Startannahme Zuluft"), abluft: soll(ab, "Startannahme Abluft") };
        l.raeume.insert(r.key.clone(), eintrag);
    }
    e.offen_luft.extend(ohne.texte("Raum", "Räume"));
    let summe = |l: &lueftung::Lueftung, zu: bool| -> f64 {
        (l.raeume.iter())
            .filter(|(k, _)| modell.raum(k).is_some())
            .filter_map(|(_, r)| if zu { r.zuluft.as_ref() } else { r.abluft.as_ref() })
            .map(|s| s.wert)
            .sum()
    };
    // Was abgesaugt wird, muss als frische Luft wieder hinein.
    let bedarf = (summe(&l, false) - summe(&l, true)).max(0.);
    let flaeche: f64 = wohnen.iter().map(|w| w.1).sum();
    for (key, f) in &wohnen {
        if let Some(r) = l.raeume.get_mut(key).filter(|_| flaeche > 0.) {
            r.zuluft = soll(bedarf * f / flaeche, "Startannahme Zuluft");
        }
    }
    if abluft {
        e.annahmen_luft.push(an::ABLUFT.into());
    }
    if bedarf > 0. && !wohnen.is_empty() {
        e.annahmen_luft.push(an::ZULUFT.into());
    }
    let b = lueftung::Bilanz::neu(&modell, &l, stand)?;
    let (mut zu, mut ab) = (0., 0.);
    for z in b.raeume.iter().filter(|z| modell.raum(&z.key).is_some()) {
        zu += z.mengen.zu.unwrap_or(0.);
        ab += z.mengen.ab.unwrap_or(0.);
    }
    let belegt = |v: f64| Some(v).filter(|v| *v > 0.);
    (e.mengen.zu, e.mengen.ab) = (belegt(zu), belegt(ab));
    match (e.mengen.zu, e.mengen.ab) {
        (None, None) => e.offen_luft.push("Luftmengen fehlen. Küche, Bad oder WC im Raumbuch eintragen oder Mengen im Fenster „Luftmengen“ angeben.".into()),
        (None, Some(_)) => e.offen_luft.push("Kein Wohn- oder Schlafraum für die Zuluft gefunden.".into()),
        _ => {}
    }
    // Eine Unwucht meldet nur, wer die Mengen selbst eingetragen hat.
    let eigene = |k: &String| projekt.raeume.contains_key(k);
    e.mengen.warnungen = (b.befunde.iter())
        .filter(|f| f.art == Befundart::Unwucht)
        .filter(|f| match &f.ort {
            Ort::Raum(k) => eigene(k),
            Ort::Verbund(v) => v.iter().all(eigene),
            Ort::Weg(_) | Ort::Geschoss(_) => false,
        })
        .map(|f| f.text.clone())
        .collect();
    Ok(())
}
