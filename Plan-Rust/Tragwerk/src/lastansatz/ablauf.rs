//! Reihenfolge der Übernahme. Es entsteht immer eine Kopie des Fachmodells,
//! erst die Oberfläche setzt sie nach der Vorschau ein.
use super::{
    klima::WARTUNG,
    nutzung::Fallansatz,
    vorschau::{doppelt, Vorschau},
    *,
};
use crate::{
    einwirkung::vorgabe::{self, Vorgabe},
    lastmanager::{self, Buch},
    lastmodelle::wetter::gebaeude::vorlage,
    norm::{Ansatz, Art, Muster},
};

pub(super) struct Lauf<'a> {
    pub e: &'a Eingabe,
    pub p: &'a Plan,
    pub s: System,
    /// Eigene Lasten, die nicht aus diesem Ansatz stammen.
    pub fremd: Vec<Last>,
    pub basis: String,
    pub offen: Vec<Offen>,
    pub hinweise: Vec<String>,
    /// Prüfwert der Lastzeile und Name der Modulreihe.
    pub dachlasten: BTreeMap<String, String>,
}
/// Frühere Übernahme entfernen. Eigene Lasten bleiben unverändert.
fn bereinigen(s: &mut System) -> R<()> {
    let Some(a) = s.lastansatz.take() else {
        if s.raumlasten.is_some() || s.wetter.is_some() {
            return Err("Im Entwurf gibt es bereits ein Lastbuch oder Wetterbilder. Diese weiter pflegen oder vor dem Lastansatz entfernen.".into());
        }
        return Ok(());
    };
    if a.raumbuch != raumbuch(s) || a.wetterbuch != wetterbuch(s) {
        return Err("Lastbuch oder Wetterbilder wurden einzeln geändert. Änderung zurücknehmen oder den Lastansatz lösen und von Hand weiterführen.".into());
    }
    s.raumlasten = None;
    s.wetter = None;
    let mut zeilen = a.zeilen;
    s.lasten.retain(|l| {
        if let Some(n) = zeilen.get_mut(&hash(l)).filter(|n| **n > 0) {
            *n -= 1;
            return false;
        }
        l.raum.is_none()
    });
    for t in &mut s.teile {
        if t.wichte.is_some() && t.wichte == a.wichten.get(&t.id).copied() {
            t.wichte = None;
        }
    }
    let faelle: BTreeSet<_> = s.faelle().into_iter().collect();
    if let Some(n) = &mut s.norm {
        n.aktionen
            .retain(|k, _| !a.aktionen.contains(k) || faelle.contains(k));
        if n.aktionen.is_empty() {
            s.norm = None;
        }
    }
    Ok(())
}
impl Lauf<'_> {
    pub(super) fn melden(&mut self, kennung: &str, text: String, sperre: bool) {
        self.offen.push(Offen {
            kennung: kennung.into(),
            text,
            sperre,
        });
    }
    fn aktion(&mut self, fall: &str, v: &Vorgabe, gruppe: &str) {
        let e = self.e;
        let Some(n) = &mut self.s.norm else { return };
        let mut alt = n.aktionen.get(fall).cloned().unwrap_or_default();
        if !gruppe.is_empty() {
            alt.gruppe = gruppe.into();
            alt.muster = Muster::Alternativ;
        }
        match vorgabe::ansetzen(fall, &e.rahmen(&self.basis), v, &alt) {
            Ok(a) => {
                n.aktionen.insert(fall.into(), a.aktion);
            }
            Err(x) => self.melden(&format!("faktoren/{fall}"), format!("{fall} · {x}"), true),
        }
    }
    fn staendig(&mut self, summe: f64) {
        let beleg = format!("{} · {}", self.e.teil11(), self.e.beleg);
        let v = Vorgabe {
            code: "G",
            wert: Some(summe),
            einheit: "kN",
            beleg: &beleg,
            faktor: self.e.faktoren.get("G"),
            ..Default::default()
        };
        self.aktion(G, &v, "");
    }
    fn lastbuch(&mut self, mut buch: Buch) {
        if buch.eigen.is_empty() && buch.raeume.is_empty() {
            return;
        }
        buch.land = self.e.land.clone();
        buch.beleg = self.e.beleg.clone();
        buch.abgrenzung =
            "Flächen außerhalb der Räume und offene Räume stehen im Lastansatz.".into();
        buch.abgleich =
            "Schichten, Trennwände und Raumlasten haben im Lastansatz getrennte Quellen.".into();
        let x = match buch.vorschau(&self.s, self.p) {
            Ok(x) => x,
            Err(e) => return self.melden("lastbuch", e, true),
        };
        if !x.konflikt.is_empty() {
            for k in &x.konflikt {
                self.melden("lastbuch", k.clone(), true);
            }
            return;
        }
        for (id, d) in &x.decken {
            if d.frei > 1e-3 {
                self.hinweise.push(format!(
                    "{id} · {:.2} m² der Platte liegen außerhalb der Räume, meist unter Wänden.",
                    d.frei
                ));
            }
        }
        self.hinweise.extend(x.hinweise.iter().cloned());
        self.s.raumlasten = Some(Box::new(buch));
        if let Err(e) = lastmanager::uebernehmen(&mut self.s, self.p, &x.stand) {
            self.s.raumlasten = None;
            self.melden("lastbuch", e, true);
        }
    }
    /// Jede tragende Platte braucht einen Aufbau oder eine Begründung.
    fn ohne_aufbau(&mut self) {
        let mut offen = vec![];
        for t in self.s.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            let id = format!("aufbau/{}", t.id);
            if lastmanager::feld::Platte::neu(t).is_ok()
                && !self.offen.iter().any(|o| o.kennung == id)
                && !self.s.lasten.iter().any(|l| {
                    l.id == t.id
                        && (l.modell.as_ref().is_some_and(|m| {
                            matches!(m.ansatz, crate::lastmodelle::Ansatz::Schichten { .. })
                        }) || l
                            .raum
                            .as_ref()
                            .is_some_and(|r| r.art == Art::G && !l.eigengewicht)
                            || l.raum.is_none()
                                && l.modell.is_none()
                                && l.linie.is_none()
                                && !l.eigengewicht
                                && self
                                    .s
                                    .norm
                                    .as_ref()
                                    .and_then(|n| n.aktionen.get(&l.fall))
                                    .is_some_and(|a| a.art == Art::G))
                })
            {
                offen.push(id);
            }
        }
        for id in offen {
            self.melden(&id, "Kein Boden- oder Dachaufbau angesetzt.".into(), false);
        }
    }
}
/// Lasten, Einwirkungen und Kombinationen zusammenstellen. Das Ergebnis ist
/// unbestätigt und wird nicht gerechnet.
pub(crate) fn ansetzen(alt: &System, p: &Plan, e: &Eingabe) -> R<Vorschau> {
    e.kopf()?;
    p.aktuell()?;
    let mut s = alt.clone();
    bereinigen(&mut s)?;
    s.bestaetigt.clear();
    let n = s.norm.get_or_insert_with(|| Ansatz {
        country: e.land.clone(),
        region: e.region.clone(),
        basis: e.basis().into(),
        geltung: e.beleg.clone(),
        generation: 1,
        ..Default::default()
    });
    if n.country != e.land || n.region != e.region || n.generation != 1 {
        return Err(
            "Land, Bundesland oder Normgeneration weichen von den vorhandenen Kombinationen ab."
                .into(),
        );
    }
    let basis = n.basis.clone();
    let bekannt: BTreeSet<String> = n.aktionen.keys().cloned().collect();
    let wichten: BTreeSet<String> = s
        .teile
        .iter()
        .filter(|t| t.wichte.is_none())
        .map(|t| t.id.clone())
        .collect();
    let mut l = Lauf {
        e,
        p,
        fremd: s.lasten.clone(),
        s,
        basis,
        offen: vec![],
        hinweise: vec![],
        dachlasten: BTreeMap::new(),
    };
    let hinweise = lastmanager::vorbelegen(&mut l.s, p)?;
    l.hinweise
        .extend(hinweise.into_iter().filter(|h| h.contains(" · ")));
    let mut buch = l.s.raumlasten.take().map(|b| *b).unwrap_or_default();
    l.tragwerk(&mut buch);
    let zuschlag = l.trennwaende();
    let mut faelle: BTreeMap<String, (Fallansatz, &str)> = l
        .raeume(&mut buch, &zuschlag)
        .into_iter()
        .map(|(k, a)| (k, (a, "")))
        .collect();
    l.schichten();
    l.solaranlage();
    l.knoten();
    faelle.extend(l.wartung().into_iter().map(|(k, a)| (k, (a, WARTUNG))));
    let eigenes_g = bekannt.contains(G);
    if !eigenes_g {
        // Vorläufig, die Summe steht erst nach dem Lastbuch fest.
        l.staendig(1.);
        l.offen.retain(|o| o.kennung != "faktoren/G");
    }
    l.klima();
    l.lastbuch(buch);
    l.ohne_aufbau();
    if !eigenes_g {
        let summe: f64 = vorschau::zeilen(&l.s, p)
            .iter()
            .filter(|z| z.fall == G)
            .map(|z| -z.kraft[2])
            .sum();
        if summe > 1e-9 {
            l.staendig((summe * 1e3).round().max(1.) / 1e3);
        } else if let Some(n) = &mut l.s.norm {
            n.aktionen.remove(G);
        }
    }
    let vorhanden: BTreeSet<_> = l.s.faelle().into_iter().collect();
    for (fall, (a, gruppe)) in &faelle {
        if vorhanden.contains(fall) {
            l.aktion(fall, &a.vorgabe(e), gruppe);
        }
    }
    if let Some(n) = &mut l.s.norm {
        // Wartung und Schnee wirken nicht gleichzeitig, siehe Katalogzeile H.
        let schnee: BTreeSet<_> = n
            .aktionen
            .iter()
            .filter(|(_, a)| a.gruppe == vorlage(false))
            .map(|(k, _)| k.clone())
            .collect();
        for a in n.aktionen.values_mut().filter(|a| a.gruppe == WARTUNG) {
            a.ausschluss.extend(schnee.iter().cloned());
        }
        for (k, a) in &n.aktionen {
            if bekannt.contains(k) && a.art == Art::Q && !a.nutzlast {
                l.hinweise.push(format!("{k} · Führt getrennt von den Nutzlasten aus dem Lastansatz. Ist es selbst eine Nutzlast, in den Kombinationen so kennzeichnen."));
            }
        }
    }
    for (kennung, text) in doppelt(&l.s, p) {
        l.melden(&kennung, text, true);
    }
    let kombinationen = match l.s.norm.as_ref().map(|n| n.bilden(&l.s)) {
        Some(Ok(f)) => f.len(),
        Some(Err(x)) => {
            l.melden("kombinationen", x, true);
            0
        }
        None => 0,
    };
    let pruefung = lastmanager::pruefen(&l.s, p).and_then(|_| crate::lastmodelle::pruefen(&l.s, p));
    if let Err(x) = pruefung {
        l.melden("pruefung", x, true);
    }
    let mut zeilen = BTreeMap::<String, usize>::new();
    for z in &l.s.lasten {
        *zeilen.entry(hash(z)).or_default() += 1;
    }
    for z in &l.fremd {
        if let Some(n) = zeilen.get_mut(&hash(z)) {
            *n -= 1;
        }
    }
    zeilen.retain(|_, n| *n > 0);
    let aktionen =
        l.s.norm
            .iter()
            .flat_map(|n| n.aktionen.keys())
            .filter(|k| !bekannt.contains(*k))
            .cloned()
            .collect();
    let gesetzt =
        l.s.teile
            .iter()
            .filter(|t| wichten.contains(&t.id))
            .filter_map(|t| Some((t.id.clone(), t.wichte?)))
            .collect();
    let mut stand = Stand {
        eingabe: e.clone(),
        offen: l.offen,
        hinweise: l.hinweise,
        zeilen,
        aktionen,
        wichten: gesetzt,
        dachlasten: l.dachlasten,
        raumbuch: raumbuch(&l.s),
        wetterbuch: wetterbuch(&l.s),
        ..Default::default()
    };
    stand.offen.sort_by(|a, b| a.kennung.cmp(&b.kennung));
    l.s.lastansatz = Some(Box::new(stand));
    Ok(Vorschau::neu(l.s, p, kombinationen))
}
/// Verknüpfung lösen. Die Lasten bleiben als eigene Lasten im Entwurf.
pub(crate) fn loesen(s: &mut System) {
    s.lastansatz = None;
    s.bestaetigt.clear();
}
