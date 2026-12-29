//! Schallschritte eines Strangs im Rechenmodell. Hier wird nichts gerechnet.
//! Fehlt eine Angabe, entsteht der Schritt für dieses Oktavband nicht und der
//! Grund steht in den Befunden.
use super::rechnen::{AUSLASS, DAEMPFUNG, GERAET, PEGEL, STRECKE, TEILUNG, WEG};
use super::*;
use crate::lueftung::kanaele::aufbau::{eingabe, pname, sname};
use crate::lueftung::kanaele::auswertung::{Befund, Ort};
use crate::lueftung::kanaele::netz::{Baum, Lage};
use crate::lueftung::kanaele::rechnen::LUFT;
use crate::rechnung::{Art, Eingabe, Rechenmodell};
use std::collections::VecDeque;

const REGEL: (&str, &str) = (
    "KIONOV.plan Schall im Luftnetz aus Herstellerangaben je Oktave, Vorbemessung ohne Nachweis",
    "LUE-08 v1",
);
const LEER: Vorhanden = [false; 8];

pub(in crate::lueftung::kanaele) struct Schallaufbau {
    pub befunde: Vec<Befund>,
    /// Auslasspaare je Raumpaar, eintretender Auslass zuerst.
    pub wege: Vec<(u32, [u32; 2])>,
}

pub(super) fn wegname(nr: u32, [a, c]: [u32; 2]) -> String {
    format!("schallweg_{nr}_{}_{}", pname(a), pname(c))
}
/// Strecken von einem Auslass zum anderen in der Richtung des Schalls.
fn verlauf(netz: &Kanalnetz, b: &Baum, [a, c]: [u32; 2]) -> Vec<u32> {
    let (mut auf, mut ab) = (netz.weg(b, a), netz.weg(b, c));
    while auf.first().is_some() && auf.first() == ab.first() {
        auf.remove(0);
        ab.remove(0);
    }
    auf.reverse();
    auf.extend(ab);
    auf
}
/// Auslässe des Strangs in diesem Raum.
pub(super) fn auslaesse_in(lage: &Lage, netz: &Kanalnetz, raum: &str) -> Vec<u32> {
    (netz.punkte.iter())
        .filter(|(_, p)| p.art == Punktart::Auslass)
        .filter(|(_, p)| lage.raum(p).is_some_and(|r| r.key == raum))
        .map(|(id, _)| *id)
        .collect()
}

struct Bau<'a> {
    r: &'a mut Rechenmodell,
    s: &'a Schall,
    lage: &'a Lage,
    netz: &'a Kanalnetz,
    baum: &'a Baum,
    befunde: Vec<Befund>,
    /// Bänder der Schallleistung am Ende und der Dämpfung je Strecke.
    leistung: BTreeMap<u32, Vorhanden>,
    daempfung: BTreeMap<u32, Vorhanden>,
}

fn bezuege(schritt: &str, v: Vorhanden) -> Vec<String> {
    (0..8)
        .filter(|i| v[*i])
        .map(|i| format!("{schritt}.{}", band(i)))
        .collect()
}

impl Bau<'_> {
    fn befund(&mut self, ort: Ort, offen: bool, text: String) {
        self.befunde.push(Befund { ort, offen, text });
    }
    /// Nennt Bänder, für die der Hersteller nichts angibt.
    fn vollstaendig(&mut self, ort: Ort, was: &str, o: &Oktaven) {
        if let Some(b) = luecken(o) {
            self.befund(ort, true, format!("{was} · Kein Wert bei {b}."));
        }
    }
    fn spektrum(
        &mut self,
        kopf: &str,
        o: &Oktaven,
        einheit: &str,
        obj: &str,
        b: &Beleg,
    ) -> Vec<String> {
        let mut keys = Vec::new();
        for (i, v) in o.iter().enumerate() {
            if let Some(v) = v {
                let key = format!("{kopf}/{}", band(i));
                self.r
                    .eingabe(&key, eingabe(Art::Kennwert, *v, einheit, obj, b));
                keys.push(key);
            }
        }
        keys
    }
    fn wert(&mut self, key: String, v: f64, einheit: &str, obj: &str, b: &Beleg) -> String {
        self.r
            .eingabe(&key, eingabe(Art::Kennwert, v, einheit, obj, b));
        key
    }
    /// Schritt mit einem Ergebnis je Band. Ohne Band entsteht keiner.
    fn schritt(&mut self, name: &str, methode: (&str, u32), keys: Vec<String>, v: Vorhanden) {
        let namen: Vec<String> = (0..8).filter(|i| v[*i]).map(band).collect();
        if namen.is_empty() {
            return;
        }
        let ergebnisse: Vec<(&str, &str)> = namen.iter().map(|n| (n.as_str(), "dB")).collect();
        self.r.schritt(name, methode, REGEL, keys, &ergebnisse);
    }
    /// Aufteilung am gemeinsamen Punkt. `None`, wenn es dort nur weitergeht.
    fn teilung(&mut self, von: Option<u32>, nach: u32, punkt: u32) -> Option<String> {
        let alle = (self.baum.zu.get(&punkt).into_iter())
            .chain(self.baum.ab.get(&punkt).into_iter().flatten());
        let ziele: Vec<u32> = alle.copied().filter(|s| Some(*s) != von).collect();
        if ziele.len() < 2 {
            return None;
        }
        let quelle = von.map_or_else(|| "geraet".into(), sname);
        let name = format!("schallteilung_{quelle}_{}", sname(nach));
        if !self.r.schritte.contains_key(&name) {
            let ziel = format!("schall/ziel/{}", sname(nach));
            let obj = format!("Leitungsnetz Strecke {nach}");
            let stand = format!("ab Punkt {punkt}");
            self.r
                .eingabe(&ziel, Eingabe::neu(Art::Geometrie, 1., "1", &obj, &stand));
            let mut keys = vec![ziel];
            keys.extend(
                ziele
                    .iter()
                    .map(|s| format!("querschnitt_{}.frei", sname(*s))),
            );
            self.r
                .schritt(&name, TEILUNG, REGEL, keys, &[("teilung", "dB")]);
        }
        Some(format!("{name}.teilung"))
    }

    fn geraet(&mut self) -> Vorhanden {
        let Some(g) = self.s.geraete.get(&self.netz.kennung) else {
            let text = "Die Schallleistung des Geräts am Kanalanschluss fehlt.".into();
            self.befund(Ort::Strang, true, text);
            return LEER;
        };
        let (obj, o) = (self.netz.name.clone(), g.geraeusch.werte);
        self.vollstaendig(Ort::Strang, "Schallleistung des Geräts", &o);
        let mut keys = self.spektrum("schall/geraet", &o, "dB", &obj, &g.beleg);
        let menge = "schall/geraet/menge".to_string();
        keys.push(self.wert(menge, g.geraeusch.menge, LUFT, &obj, &g.beleg));
        let geraet = (self.netz.punkte.iter()).find(|(_, p)| p.art == Punktart::Geraet);
        for s in geraet
            .and_then(|(id, _)| self.baum.ab.get(id))
            .into_iter()
            .flatten()
        {
            keys.push(format!("luft_{}.menge", sname(*s)));
        }
        self.schritt("schallgeraet", GERAET, keys, vorhanden(&o));
        vorhanden(&o)
    }

    /// Umlenkung ohne Abzweig, für die eine Schallangabe fehlt.
    fn umlenkung(&self, id: u32) -> Option<u32> {
        let p = self.netz.formteilstelle(self.baum, id)?;
        // Am Abzweig rechnet die Aufteilung.
        if self.baum.ab.get(&p).is_some_and(|v| v.len() > 1) {
            return None;
        }
        let hat = |s: &u32| {
            (self.s.strecken.get(s)).is_some_and(|k| k.teile.values().any(|t| t.punkt == Some(p)))
        };
        (!hat(&id) && !self.baum.zu.get(&p).is_some_and(hat)).then_some(p)
    }

    /// `davor`: Schritt mit der Schallleistung am Anfang der Strecke.
    fn strecke(&mut self, id: u32, davor: &str, v: Vorhanden, von: Option<u32>, k: &Kanaele) {
        let (n, ort) = (sname(id), Ort::Strecke(id));
        let s = &self.netz.strecken[&id];
        let teilung = self.teilung(von, id, s.von);
        let Some(e) = self.s.strecken.get(&id) else {
            return;
        };
        let obj = format!("Leitungsnetz Strecke {id}");
        let passt = format!("schall/{n}/passt");
        let ja = if e.enden == s.enden() { 1. } else { 0. };
        let stand = format!("Punkte {} und {}", s.von, s.nach);
        self.r
            .eingabe(&passt, Eingabe::neu(Art::Geometrie, ja, "1", &obj, &stand));
        let mut keys = vec![passt, format!("strecke/{n}/laenge")];
        let mut hat_d = if let Some(d) = &e.kanal {
            let was = format!("Strecke {id} · Dämpfung des Kanals");
            self.vollstaendig(ort, &was, &d.werte);
            keys.extend(self.spektrum(
                &format!("schall/{n}/kanal"),
                &d.werte,
                "dB/m",
                &obj,
                &d.beleg,
            ));
            vorhanden(&d.werte)
        } else {
            let text = format!("Strecke {id} · Dämpfung des Kanals fehlt. Auch 0 dB/m braucht eine belegte Angabe.");
            self.befund(ort, true, text);
            LEER
        };
        if let Some(p) = self.umlenkung(id) {
            let text = format!("Strecke {id} · An der Umlenkung bei Punkt {p} fehlt die Schallangabe. Auch 0 dB braucht eine belegte Angabe.");
            self.befund(ort, true, text);
            hat_d = LEER;
        }
        let druckteile =
            (k.strecken.get(&id)).is_some_and(|k| k.formteile.values().any(|f| f.beiwert != 0.));
        if druckteile && e.teile.is_empty() {
            let text = format!("Strecke {id} · Einzelwiderstände sind erfasst, Schallangaben zu Formteilen nicht. Ihre Dämpfung und ihr Strömungsgeräusch sind nicht enthalten.");
            self.befund(ort, false, text);
        }
        let mut hat_l = hat_d;
        for (nr, t) in &e.teile {
            let was = format!("Strecke {id} · {}", t.name);
            let pfad = format!("schall/{n}/t{nr}");
            self.vollstaendig(ort, &format!("{was} · Dämpfung"), &t.daempfung);
            keys.extend(self.spektrum(
                &format!("{pfad}/daempfung"),
                &t.daempfung,
                "dB",
                &obj,
                &t.beleg,
            ));
            hat_d = beide(hat_d, vorhanden(&t.daempfung));
            hat_l = beide(hat_l, vorhanden(&t.daempfung));
            match &t.geraeusch {
                Some(g) => {
                    self.vollstaendig(ort, &format!("{was} · Strömungsgeräusch"), &g.werte);
                    hat_l = beide(hat_l, vorhanden(&g.werte));
                }
                None if t.teilart == Teilart::Schalldaempfer => {
                    let text = format!("{was} · Das Strömungsgeräusch des Schalldämpfers fehlt.");
                    self.befund(ort, true, text);
                    hat_l = LEER;
                }
                None => {
                    let text = format!("{was} · Ohne Strömungsgeräusch gerechnet.");
                    self.befund(ort, false, text);
                }
            }
        }
        let name = format!("schalldaempfung_{n}");
        self.schritt(&name, DAEMPFUNG, keys.clone(), hat_d);
        self.daempfung.insert(id, hat_d);

        hat_l = beide(hat_l, v);
        for (nr, t) in &e.teile {
            if let Some(g) = &t.geraeusch {
                let pfad = format!("schall/{n}/t{nr}");
                keys.extend(self.spektrum(
                    &format!("{pfad}/geraeusch"),
                    &g.werte,
                    "dB",
                    &obj,
                    &t.beleg,
                ));
                keys.push(self.wert(format!("{pfad}/menge"), g.menge, LUFT, &obj, &t.beleg));
            }
        }
        if e.teile.values().any(|t| t.geraeusch.is_some()) {
            keys.push(format!("luft_{n}.menge"));
        }
        keys.extend(teilung);
        keys.extend(bezuege(davor, v));
        self.schritt(&format!("schall_{n}"), STRECKE, keys, hat_l);
        self.leistung.insert(id, hat_l);
    }

    /// Absorptionsfläche eines Raums mit ihren Bändern.
    fn absorption(&mut self, key: &str, kurz: &str) -> Option<(Vec<String>, Vorhanden)> {
        let a = self.s.raeume.get(key)?.absorption.as_ref()?;
        let kopf = format!("schall/{kurz}/absorption");
        let keys = self.spektrum(&kopf, &a.werte, "m²", &format!("Raum {kurz}"), &a.beleg);
        Some((keys, vorhanden(&a.werte)))
    }

    fn auslass(&mut self, id: u32, luft: Option<&String>) {
        let (n, ort) = (pname(id), Ort::Punkt(id));
        let punkt = &self.netz.punkte[&id];
        let Some(a) = self.s.auslaesse.get(&id) else {
            let text = format!("{} · Schallangaben des Auslasses fehlen.", punkt.name);
            self.befund(ort, true, text);
            return;
        };
        let was = format!("{} · {}", punkt.name, a.name);
        let obj = format!("Leitungsnetz Punkt {id}");
        self.vollstaendig(ort, &format!("{was} · Dämpfung"), &a.daempfung);
        let kopf = format!("schall/{n}/daempfung");
        let mut keys = self.spektrum(&kopf, &a.daempfung, "dB", &obj, &a.beleg);
        let Some(g) = &a.geraeusch else {
            let text = format!("{was} · Das Strömungsgeräusch fehlt.");
            self.befund(ort, true, text);
            return;
        };
        self.vollstaendig(ort, &format!("{was} · Strömungsgeräusch"), &g.werte);
        let (Some(luft), Some(s)) = (luft, self.baum.zu.get(&id).copied()) else {
            return;
        };
        keys.extend(self.spektrum(
            &format!("schall/{n}/geraeusch"),
            &g.werte,
            "dB",
            &obj,
            &a.beleg,
        ));
        keys.push(self.wert(format!("schall/{n}/menge"), g.menge, LUFT, &obj, &a.beleg));
        keys.push(format!("{luft}.{n}"));
        let davor = self.leistung.get(&s).copied().unwrap_or(LEER);
        keys.extend(bezuege(&format!("schall_{}", sname(s)), davor));
        let hat = beide(davor, beide(vorhanden(&a.daempfung), vorhanden(&g.werte)));
        self.schritt(&format!("schallauslass_{n}"), AUSLASS, keys, hat);

        let Some(raum) = self.lage.raum(punkt) else {
            self.befund(
                ort,
                true,
                format!("{was} · Der Auslass liegt in keinem Raum."),
            );
            return;
        };
        let flaeche = self.absorption(&raum.key, &raum.kurz);
        if flaeche.is_none() {
            let text = format!("{} · Die Absorptionsfläche fehlt.", raum.name);
            self.befund(ort, true, text);
        }
        let (r, q) = (a.abstand, a.richtfaktor);
        if r.is_none() || q.is_none() {
            let text = format!("{was} · Abstand zum Hörort und Richtfaktor eintragen.");
            self.befund(ort, true, text);
        }
        let (Some((mut keys, hat_a)), Some(r), Some(q)) = (flaeche, r, q) else {
            return;
        };
        if let Some(b) = luecken(&hat_a.map(|h| h.then_some(0.))) {
            let text = format!("{} · Absorptionsfläche · Kein Wert bei {b}.", raum.name);
            self.befund(ort, true, text);
        }
        keys.push(self.wert(format!("schall/{n}/abstand"), r, "m", &obj, &a.beleg));
        keys.push(self.wert(format!("schall/{n}/richtfaktor"), q, "1", &obj, &a.beleg));
        keys.extend(bezuege(&format!("schallauslass_{n}"), hat));
        self.schritt(&format!("schallpegel_{n}"), PEGEL, keys, beide(hat, hat_a));
    }

    /// Schallweg zwischen zwei Räumen über ein Paar von Auslässen.
    fn weg(&mut self, nr: u32, titel: &str, nach: (&str, &str, &str), enden: [u32; 2]) {
        let (key, kurz, raum) = nach;
        let ort = Ort::Punkt(enden[0]);
        let strecken = verlauf(self.netz, self.baum, enden);
        let mut keys = Vec::new();
        let mut hat = [true; 8];
        for (i, p) in enden.into_iter().enumerate() {
            let name = &self.netz.punkte[&p].name;
            // Ohne Schallangaben des Auslasses gibt es dazu schon einen Befund.
            let Some(a) = self.s.auslaesse.get(&p) else {
                return;
            };
            let obj = format!("Leitungsnetz Punkt {p}");
            let kopf = format!("schall/{}/daempfung", pname(p));
            keys.extend(self.spektrum(&kopf, &a.daempfung, "dB", &obj, &a.beleg));
            hat = beide(hat, vorhanden(&a.daempfung));
            if i == 0 {
                let Some(s) = a.oeffnung else {
                    let text = format!("Schallweg {titel} · Die Öffnungsfläche von {name} fehlt.");
                    self.befund(ort, true, text);
                    return;
                };
                let key = format!("schall/{}/oeffnung", pname(p));
                keys.push(self.wert(key, s, "m²", &obj, &a.beleg));
            }
        }
        let Some((flaeche, hat_a)) = self.absorption(key, kurz) else {
            let text = format!("Schallweg {titel} · Die Absorptionsfläche von {raum} fehlt.");
            self.befund(ort, true, text);
            return;
        };
        keys.extend(flaeche);
        hat = beide(hat, hat_a);
        for (i, id) in strecken.iter().enumerate() {
            let d = self.daempfung.get(id).copied().unwrap_or(LEER);
            keys.extend(bezuege(&format!("schalldaempfung_{}", sname(*id)), d));
            hat = beide(hat, d);
            if let Some(naechste) = strecken.get(i + 1) {
                let (a, b) = (
                    self.netz.strecken[id].enden(),
                    self.netz.strecken[naechste].enden(),
                );
                if let Some(p) = a.into_iter().find(|p| b.contains(p)) {
                    keys.extend(self.teilung(Some(*id), *naechste, p));
                }
            }
        }
        self.schritt(&wegname(nr, enden), WEG, keys, hat);
    }
}

/// Schallschritte des Strangs. `None`, wenn es zu ihm keine Schallangaben gibt.
pub(in crate::lueftung::kanaele) fn eintragen(
    r: &mut Rechenmodell,
    lage: &Lage,
    netz: &Kanalnetz,
    baum: &Baum,
    k: &Kanaele,
    luft: &BTreeMap<u32, String>,
) -> Option<Schallaufbau> {
    let s = &k.schall;
    if !s.betrifft(netz) {
        return None;
    }
    let geraet = *(netz.punkte.iter())
        .find(|(_, p)| p.art == Punktart::Geraet)?
        .0;
    let mut b = Bau {
        r,
        s,
        lage,
        netz,
        baum,
        befunde: Vec::new(),
        leistung: BTreeMap::new(),
        daempfung: BTreeMap::new(),
    };
    let am_geraet = b.geraet();
    // Vom Gerät nach außen, damit die Strecke davor schon bekannt ist.
    let mut offen = VecDeque::from([(geraet, None::<u32>)]);
    while let Some((punkt, von)) = offen.pop_front() {
        let (davor, v) = match von {
            Some(s) => (
                format!("schall_{}", sname(s)),
                b.leistung.get(&s).copied().unwrap_or(LEER),
            ),
            None => ("schallgeraet".into(), am_geraet),
        };
        for id in baum.ab.get(&punkt).into_iter().flatten() {
            b.strecke(*id, &davor, v, von, k);
            offen.push_back((netz.strecken[id].nach, Some(*id)));
        }
    }
    let ohne: Vec<u32> = (netz.strecken.keys().copied())
        .filter(|id| !s.strecken.contains_key(id))
        .collect();
    if let Some(erste) = ohne.first() {
        let alle: Vec<String> = ohne.iter().take(12).map(|i| i.to_string()).collect();
        let mehr = if ohne.len() > 12 { " …" } else { "" };
        let text = format!("Noch ohne Schallangaben: Strecke {}{mehr}", alle.join(", "));
        b.befund(Ort::Strecke(*erste), true, text);
    }
    for (id, p) in &netz.punkte {
        if p.art == Punktart::Auslass {
            b.auslass(*id, luft.get(id));
        }
    }
    let mut wege = Vec::new();
    for (nr, paar) in &s.paare {
        let ziel = lage.modell.raeume.iter().find(|r| r.key == paar.nach);
        let Some(ziel) = ziel else { continue };
        for a in auslaesse_in(lage, netz, &paar.von) {
            for c in auslaesse_in(lage, netz, &paar.nach) {
                b.weg(
                    *nr,
                    &paar.titel(),
                    (&ziel.key, &ziel.kurz, &ziel.name),
                    [a, c],
                );
                wege.push((*nr, [a, c]));
            }
        }
    }
    Some(Schallaufbau {
        befunde: b.befunde,
        wege,
    })
}
