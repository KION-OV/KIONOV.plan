//! Vergleicht die drei Zustände und sagt in einfachen Worten, was fehlt.
use super::{kennung, Angabe, R};
use crate::{
    detail::Book,
    erschliessung::zahl,
    kern::Pt,
    mitrechnung::{
        tragwerk::eingaben::{self, Eingaben},
        Kennwert, Meldung, Modellstand, Stand, Stufe,
    },
    phasen::lastabtrag,
};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};
use tragwerk::{
    ueberschlag::{Decke, Speicher},
    umbau::{self, Art, Luecke, Umbau, Vergleich, Zustand},
    Plan,
};

type P2 = [f64; 2];
/// Ab dieser Länge in m gilt eine Abfangung als nicht weitergeführt.
const OHNE_AUFLAGER: f64 = 0.3;
/// Darüber sagt die genaue Zahl nichts mehr.
const HOECHSTENS: f64 = 999.;

/// Auflagerkräfte eines Bauteils vor, während und nach dem Umbau, G und Q in kN.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub name: String,
    pub kraft: [Option<P2>; 3],
}
/// Kräftebild einer betroffenen Decke.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deckenbild {
    pub name: String,
    pub zeilen: Vec<Zeile>,
    /// Summe der Lasten je Zustand. Sie gleicht der Summe der Zeilen.
    pub last: [Option<P2>; 3],
    pub spannweite: [Option<f64>; 3],
}
pub(crate) struct Auswertung {
    pub vergleich: Vergleich,
    pub waende: Vec<String>,
    pub decken: Vec<Deckenbild>,
    pub meldungen: Vec<Meldung>,
    pub offen: Vec<String>,
    pub werte: Vec<Kennwert>,
}

pub(crate) fn zustandsname(z: Zustand) -> &'static str {
    match z {
        Zustand::Vorher => "vor dem Umbau",
        Zustand::Waehrend => "während des Umbaus",
        Zustand::Nachher => "nach dem Umbau",
    }
}
fn deckenname(b: &Book, geschoss: usize) -> String {
    let oben = b.house.as_ref().is_none_or(|h| geschoss + 1 >= h.levels.len());
    if oben {
        "Dachdecke".into()
    } else {
        format!("Decke über {}", b.level_name(geschoss))
    }
}
fn lesen(m: &Modellstand, stop: &AtomicBool) -> R<Plan> {
    crate::modellkern::tragwerksabbild(&m.doc, &m.book).and_then(|b| Plan::lesen(&b, stop))
}

/// Alle drei Zustände für das Fenster und den Agenten. `Ok(None)` heißt ohne
/// festgehaltenen Bestand, ohne Eingriff ins Tragwerk oder abgebrochen.
pub(crate) fn auswerten(
    m: &Modellstand,
    speicher: Option<&Speicher>,
    stop: &AtomicBool,
) -> R<Option<Auswertung>> {
    if m.book.phases.is_empty() || m.book.house.is_none() {
        return Ok(None);
    }
    vergleichen(m, &lesen(m, stop)?, &eingaben::sammeln(m), speicher, stop)
}

// Standzeiten sind einschließlich des letzten Tages definiert. Auch eine
// Lücke zwischen zwei Standzeiten ist ein eigener Lastzustand.
pub(super) fn abschnitte(liste: &[super::Abfangung], termine: &BTreeMap<String, u32>) -> Vec<Option<[u32; 2]>> {
    let mut grenzen: std::collections::BTreeSet<_> =
        liste.iter().filter_map(|a| a.angabe.bautage).flat_map(|[von, bis]| [von, bis + 1]).collect();
    grenzen.extend(termine.values().copied());
    if let Some(&letzter) = termine.values().max() {
        if grenzen.last() == Some(&letzter) {
            grenzen.insert(letzter + 1);
        }
    }
    if grenzen.is_empty() {
        return vec![None];
    }
    grenzen.iter().zip(grenzen.iter().skip(1)).map(|(&a, &b)| Some([a, b - 1])).collect()
}
fn vergleichen(
    m: &Modellstand,
    plan: &Plan,
    e: &Eingaben,
    speicher: Option<&Speicher>,
    stop: &AtomicBool,
) -> R<Option<Auswertung>> {
    let Some(b) = lastabtrag::bestand(&m.doc, &m.book)? else {
        return Ok(None);
    };
    let alt = Modellstand { doc: b.doc, book: b.book, revision: m.revision };
    let mut vorher = lesen(&alt, stop)?;
    let ea = eingaben::sammeln(&alt);
    if !b.vollstaendig {
        ersatz_entfernen(&mut vorher, b.reste.keys());
    }
    let liste = &m.book.abfangungen.liste;
    m.book.abfangungen.pruefe(m.book.house.as_ref().map_or(1, |h| h.levels.len()))?;
    let mut bild: Option<Vergleich> = None;
    let mut meldungen = vec![];
    let mut werte = vec![];
    let mut offen = vec![];
    let mut angezeigt = String::new();
    let durchbrueche: std::collections::BTreeSet<usize> = b
        .durchbrueche
        .iter()
        .filter(|(_, id)| e.vorgaben.tragend.contains(&crate::tragangaben::wand(&m.book, *id)))
        .map(|(geschoss, _)| *geschoss)
        .collect();
    let mut termine = BTreeMap::new();
    for (wand, termin) in &m.book.abfangungen.abbruch {
        if b.reste.get(wand) == Some(&termin.reste) {
            termine.insert(wand.clone(), termin.tag);
        } else {
            offen.push(format!("{wand} · Abbruchgeometrie geändert. Bautag neu zuordnen oder entfernen."));
        }
    }
    for wand in b.reste.keys().filter(|w| !termine.contains_key(*w)) {
        offen.push(format!("{wand} · Ohne Abbruchtag fehlt dieser Wandabschnitt in jedem Bauzustand."));
    }
    for zeit in abschnitte(liste, &termine) {
        let aktiv = liste.iter().filter(|a| match (zeit, a.angabe.bautage) {
            (None, None) => true,
            (Some([tag, _]), Some([von, bis])) => (von..=bis).contains(&tag),
            _ => false,
        });
        let abfangungen = aktiv.map(|a| umbau::Abfangung {
            kennung: kennung(a.id),
            eigengewicht_kn_m: a.angabe.eigengewicht.as_ref().map(|g| g.kn_m),
            geschoss: a.angabe.ebene,
            linie: [[a.angabe.a.x, a.angabe.a.y], [a.angabe.b.x, a.angabe.b.y]],
        });
        let u = Umbau {
            vorher: (&vorher, &ea.vorgaben),
            nachher: (plan, &e.vorgaben),
            reste: b
                .reste
                .iter()
                .filter(|(w, _)| termine.get(*w).is_none_or(|tag| zeit.is_some_and(|[von, _]| von >= *tag)))
                .map(|(w, r)| (w.clone(), r.clone()))
                .collect(),
            abfangungen: abfangungen.collect(),
        };
        let Some(v) = umbau::mit_durchbruechen(&u, speicher, stop, &durchbrueche)? else {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(None);
            }
            if u.reste.is_empty() && u.abfangungen.is_empty() {
                continue;
            }
            return Err("Bauabschnitt nicht auswertbar. Abbruch und Abfangungen prüfen.".into());
        };
        let t = Texte { m, e, alt: &ea, v: &v };
        let tag = zeit.map_or_else(String::new, |[a, b]| format!("Bautage {a}–{b} · "));
        for mut h in t.meldungen(speicher.is_some()) {
            h.text = format!("{tag}{}", h.text);
            meldungen.push(h);
        }
        for mut w in t.werte() {
            w.name = format!("{tag}{}", w.name);
            werte.push(w);
        }
        for st in &v.staende {
            for d in &st.ergebnis.decken {
                if v.geschosse.contains(&d.geschoss) {
                    if let Some(grund) = &d.offen {
                        offen.push(format!("{tag}{} · {} · {grund}", d.token, zustandsname(st.zustand)));
                    }
                }
            }
        }
        for h in t.offen() {
            if !offen.contains(&h) {
                offen.push(h);
            }
        }
        let rang = |x: &Vergleich| (x.luecken.len(), x.staende[1].auslastung.unwrap_or(0.), x.staende[1].spannweite);
        if bild.as_ref().is_none_or(|x| rang(&v) > rang(x)) {
            angezeigt = tag;
            bild = Some(v);
        }
    }
    let Some(v) = bild else { return Ok(None) };
    if !angezeigt.is_empty() {
        meldungen.insert(0,Meldung {stufe: Stufe::Info, text: format!("{angezeigt}Die Deckenansicht zeigt den Abschnitt mit den meisten Auflagerlücken, bei Gleichstand nach Auslastung und Spannweite."), rat: None, ort: None});
        if liste.iter().any(|a| a.angabe.bautage.is_none()) {
            offen.push("Abfangungen ohne Standzeit sind in den datierten Abschnitten nicht angesetzt. Standzeiten und Eigengewicht vollständig zuordnen.".into());
        }
    }
    let waende = b.reste.keys().cloned().collect();
    let t = Texte { m, e, alt: &ea, v: &v };
    if !b.vollstaendig {
        offen.push("Zum Bestand fehlt der Stand in der Umbauakte. Bekannt sind nur Wände und Öffnungen, Decken und Aufbauten gelten wie heute.".into());
    }
    offen.extend(v.eingriffe.iter().cloned());
    for (g, id) in &b.durchbrueche {
        if durchbrueche.contains(g) && e.vorgaben.tragend.contains(&crate::tragangaben::wand(&m.book, *id)) {
            offen.push(format!("Neue Durchbrüche in tragenden Wänden · {} · Wand {id}. Das Linienlager im Überschlag enthält die Öffnung nicht. Sturz, Lastumlagerung und Abfangung separat nachweisen.",m.book.level_name(*g)));
        }
    }
    let decken = t.decken();
    Ok(Some(Auswertung { decken, meldungen, offen, werte, vergleich: v, waende }))
}
/// Ohne vollständigen Bestand ist unklar, seit wann ein Träger da ist. Liegt er
/// in der Achse einer veränderten Wand, ersetzt er sie und zählt erst danach.
fn ersatz_entfernen<'a>(p: &mut Plan, waende: impl Iterator<Item = &'a String>) {
    let achsen: Vec<_> = waende
        .filter_map(|k| p.index(k))
        .map(|i| (p.teile[i].geschoss, p.teile[i].a, p.teile[i].b))
        .collect();
    p.teile.retain(|t| {
        !matches!(t.art.as_str(), "Träger" | "Stütze")
            || !achsen.iter().any(|(g, a, b)| {
                let (x, y) = ((t.a.x + t.b.x) / 2., (t.a.y + t.b.y) / 2.);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let l = dx.hypot(dy).max(1e-6);
                let laengs = ((x - a.x) * dx + (y - a.y) * dy) / l;
                let quer = ((x - a.x) * dy - (y - a.y) * dx) / l;
                *g == t.geschoss && quer.abs() <= 0.35 && (0. ..=l).contains(&laengs)
            })
    });
}

/// Fehlende Abfangungen als neue Angaben, auf Millimeter gerundet.
pub(super) fn vorschlag(m: &Modellstand) -> R<Vec<Angabe>> {
    if m.book.phases.is_empty() {
        return Err("Zuerst im Umbau den Bestand festhalten.".into());
    }
    let Some(a) = auswerten(m, None, &AtomicBool::new(false))? else {
        return Ok(vec![]);
    };
    let rund = |q: P2| {
        let [x, y] = q.map(|v| (v * 1000.).round() / 1000.);
        Pt { x, y }
    };
    let aus = a.vergleich.luecken.iter().flat_map(|l| {
        l.vorschlag.iter().map(|s| Angabe {
            ebene: l.geschoss,
            a: rund(s[0]),
            b: rund(s[1]),
            abstand: None,
            tragkraft: None,
            eigengewicht: None,
            bautage: None,
        })
    });
    Ok(aus.filter(|a| a.laenge() >= 0.3).collect())
}

/// Ergänzt den Überschlag beim Zeichnen um den Umbau.
pub(crate) fn ergaenzen(
    stand: &mut Stand,
    m: &Modellstand,
    plan: &Plan,
    e: &Eingaben,
    speicher: Option<&Speicher>,
    stop: &AtomicBool,
) {
    if m.book.phases.is_empty() {
        if !m.book.abfangungen.is_empty() {
            stand.offen.push("Abfangungen sind eingetragen, aber es ist kein Bestand festgehalten. Ohne Bestand lässt sich der Umbau nicht vergleichen.".into());
        }
        return;
    }
    match vergleichen(m, plan, e, speicher, stop) {
        Ok(Some(a)) => {
            stand.meldungen.extend(a.meldungen);
            stand.meldungen.sort_by_key(|x| std::cmp::Reverse(x.stufe));
            stand.offen.extend(a.offen);
            if !stand.werte.is_empty() {
                stand.werte.extend(a.werte);
            }
        }
        Ok(None) => {}
        Err(grund) => stand.offen.push(format!("Die Umbauzustände sind nicht verglichen. {grund}")),
    }
}

struct Texte<'a> {
    m: &'a Modellstand,
    e: &'a Eingaben,
    alt: &'a Eingaben,
    v: &'a Vergleich,
}
impl Texte<'_> {
    fn bauteil(&self, token: &str) -> String {
        if let Some(k) = umbau::abfangung(token) {
            return format!("Abfangung {k}");
        }
        let stamm = umbau::stamm(token);
        if let Some((_, id)) = self.alt.orte.get(stamm).or_else(|| self.e.orte.get(stamm)) {
            return format!("Wand {id:02}");
        }
        let staebe = self.v.staende.iter().flat_map(|s| &s.ergebnis.staebe);
        staebe
            .filter(|s| s.token == token)
            .map(|s| s.titel.clone())
            .next()
            .unwrap_or_else(|| "Weiteres Auflager".into())
    }
    /// Betroffene Decken mit ihren Auflagerkräften.
    fn decken(&self) -> Vec<Deckenbild> {
        let decke = |s: usize, g: usize| -> Option<&Decke> {
            self.v.staende[s].ergebnis.decken.iter().find(|d| d.geschoss == g)
        };
        // Vor der Rechnung gibt es Spannweiten, aber noch keine Kräfte.
        let gerechnet = |d: &&Decke| d.last[0] > 0.;
        let bild = |&g: &usize| {
            let mut zeilen: BTreeMap<String, [Option<P2>; 3]> = BTreeMap::new();
            for s in 0..3 {
                let Some(d) = decke(s, g).filter(gerechnet) else { continue };
                for (token, f) in umbau::auflagerkraefte(d) {
                    let ziel = &mut zeilen.entry(self.bauteil(&token)).or_default()[s];
                    let bisher = ziel.unwrap_or_default();
                    *ziel = Some([bisher[0] + f[0], bisher[1] + f[1]]);
                }
            }
            let weite = |d: &Decke| d.felder.iter().map(|f| f.spannweite).max_by(f64::total_cmp);
            (0..3).any(|s| decke(s, g).is_some()).then(|| Deckenbild {
                name: deckenname(&self.m.book, g),
                zeilen: zeilen.into_iter().map(|(name, kraft)| Zeile { name, kraft }).collect(),
                last: [0, 1, 2].map(|s| decke(s, g).filter(gerechnet).map(|d| d.last)),
                spannweite: [0, 1, 2].map(|s| decke(s, g).and_then(weite)),
            })
        };
        self.v.geschosse.iter().filter_map(bild).collect()
    }
    fn luecke(&self, l: &Luecke) -> Meldung {
        let decke = deckenname(&self.m.book, l.geschoss);
        let was = match l.art {
            Art::Wand => "Wand",
            Art::Traeger => "Träger",
            Art::Stuetze => "Stütze",
        };
        let strecke = if l.art == Art::Stuetze {
            "an einer Stütze".to_string()
        } else {
            format!("auf {} m", zahl(l.laenge, 2))
        };
        let last = match l.last {
            Some([g, q]) if l.laenge > 0. => {
                format!(" Dort lagen bisher rund {} kN je Meter.", zahl((g + q) / l.laenge, 0))
            }
            Some([g, q]) => format!(" Dort lagen bisher rund {} kN.", zahl(g + q, 0)),
            None => String::new(),
        };
        let (text, rat) = if l.einseitig {
            (
                format!("Die {decke} ist während des Umbaus {strecke} nur auf einer Seite abgefangen.{last}"),
                "Auch auf der anderen Seite abfangen. Sind die Balken über dem alten Auflager gestoßen, haben sie dort sonst keinen Halt.".to_string(),
            )
        } else {
            (
                format!("Die {decke} verliert während des Umbaus {strecke} ihr Auflager, eine Abfangung fehlt.{last}"),
                format!("Vor dem Abbruch auf beiden Seiten abfangen ({was} im {}). Unter Umbau · Lastabtrag schlägt das Programm die Lage vor.", self.m.book.level_name(l.geschoss)),
            )
        };
        Meldung {
            stufe: Stufe::Problem,
            text,
            rat: Some(rat),
            // Von einer abgebrochenen Wand bleibt oft ein Rest mit ihrer Kennung.
            ort: self.e.orte.get(&l.token).copied(),
        }
    }
    /// Der ungünstigste Zustand in einem Satz mit Grund.
    fn fazit(&self) -> Meldung {
        let s = &self.v.staende[self.v.unguenstig as usize];
        let bau = s.zustand == Zustand::Waehrend;
        let ueberlastet = s.auslastung.is_some_and(|a| a > 1.);
        let grund = if bau && !self.v.luecken.is_empty() {
            "Dann fehlt einer Decke ein Auflager.".into()
        } else if let Some(a) = s.auslastung {
            format!(
                "Das am stärksten beanspruchte Bauteil ist dann im Überschlag zu {} % ausgelastet.",
                zahl((a * 100.).min(HOECHSTENS), 0)
            )
        } else {
            format!("Die betroffene Decke spannt dann bis {} m.", zahl(s.spannweite, 2))
        };
        Meldung {
            stufe: if bau && ueberlastet { Stufe::Warnung } else { Stufe::Info },
            text: format!("Am ungünstigsten ist der Zustand {}. {grund}", zustandsname(s.zustand)),
            rat: (bau && ueberlastet)
                .then(|| "Abfangungen ergänzen oder näher an die alte Auflagerlinie setzen.".into()),
            ort: None,
        }
    }
    fn meldungen(&self, gerechnet: bool) -> Vec<Meldung> {
        let mut aus: Vec<Meldung> = self.v.luecken.iter().map(|l| self.luecke(l)).collect();
        aus.push(self.fazit());
        for a in &self.v.abfangungen {
            let Some(e) = self.m.book.abfangungen.liste.iter().find(|e| kennung(e.id) == a.kennung) else {
                continue;
            };
            if a.ohne_auflager > OHNE_AUFLAGER {
                aus.push(Meldung {
                    stufe: Stufe::Warnung,
                    text: format!(
                        "Die Abfangung {} im {} steht auf {} m ohne tragendes Bauteil darunter.",
                        a.kennung,
                        self.m.book.level_name(e.angabe.ebene),
                        zahl(a.ohne_auflager, 2)
                    ),
                    rat: Some("Auch in den Geschossen darunter abstützen, bis die Last sicher ankommt.".into()),
                    ort: None,
                });
            }
            let (Some(abstand), Some(t), Some(je_meter)) =
                (e.angabe.abstand, &e.angabe.tragkraft, bemessungslast(a).filter(|_| gerechnet))
            else {
                continue;
            };
            if je_meter * abstand > t.kn {
                aus.push(Meldung {
                    stufe: Stufe::Warnung,
                    text: format!(
                        "Die Stützen der Abfangung {} müssen im Überschlag je {} kN tragen, angegeben sind {} kN.",
                        a.kennung,
                        zahl(je_meter * abstand, 0),
                        zahl(t.kn, 0)
                    ),
                    rat: Some("Die Stützen enger stellen oder stärkere Stützen vorsehen.".into()),
                    ort: None,
                });
            }
        }
        aus
    }
    fn offen(&self) -> Vec<String> {
        let mut o = vec![];
        let decken = |holz: bool| -> Vec<String> {
            let vorher = &self.v.staende[0].ergebnis.decken;
            let da = vorher.iter().filter(|d| d.holz == holz && self.v.geschosse.contains(&d.geschoss));
            da.map(|d| deckenname(&self.m.book, d.geschoss)).collect()
        };
        let (beton, holz) = (decken(false), decken(true));
        if !beton.is_empty() {
            o.push(format!(
                "Umbau, {}: Betongüte und Bewehrung des Bestands sind unbekannt. Der Nachweis bleibt offen.",
                beton.join(", ")
            ));
        }
        if !holz.is_empty() {
            o.push(format!(
                "Umbau, {}: Festigkeit und Zustand der alten Balken sind nicht belegt. Der Nachweis bleibt offen.",
                holz.join(", ")
            ));
        }
        for e in &self.m.book.abfangungen.liste {
            let mut fehlt = vec![];
            if e.angabe.abstand.is_none() {
                fehlt.push("Abstand der Stützen");
            }
            if e.angabe.tragkraft.is_none() {
                fehlt.push("Tragkraft je Stütze mit Quelle");
            }
            if e.angabe.eigengewicht.is_none() {
                fehlt.push("Eigengewicht mit Quelle");
            }
            if e.angabe.bautage.is_none() {
                fehlt.push("Standzeit");
            }
            if !fehlt.is_empty() {
                o.push(format!("Abfangung {}: {} fehlt.", kennung(e.id), fehlt.join(" und ")));
            }
        }
        if self.m.book.abfangungen.liste.iter().any(|e| e.angabe.ebene == 0) {
            o.push("Die Aufstandsfläche der Abfangung im untersten Geschoss ist nicht geprüft.".into());
        }
        if !self.v.luecken.is_empty() || !self.v.abfangungen.is_empty() {
            o.push("Die Bauabschnitte berücksichtigen nur Wandabbruch und Standzeiten. Änderungen der Stäbe, Einbau des endgültigen Ersatzes und horizontale Aussteifung gesondert prüfen.".into());
        }
        o
    }
    fn werte(&self) -> Vec<Kennwert> {
        let wert = |name: String, wert, einheit: &str| Kennwert { name, wert, einheit: einheit.into() };
        let mut w = vec![];
        for (s, name) in self.v.staende.iter().zip(["Vor dem Umbau", "Während des Umbaus"]) {
            if let Some(a) = s.auslastung {
                w.push(wert(format!("{name}: Auslastung"), (a * 100.).min(HOECHSTENS), "%"));
            }
        }
        for a in &self.v.abfangungen {
            if let Some(n) = bemessungslast(a) {
                w.push(wert(format!("Abfangung {}: Bemessungslast", a.kennung), n, "kN/m"));
            }
        }
        w
    }
}
/// Bemessungslast je Meter Abfangung in kN mit den Beiwerten des Überschlags.
pub(super) fn bemessungslast(a: &umbau::Abfanglast) -> Option<f64> {
    let [g, q] = a.kraft?;
    let [gg, gq] = tragwerk::ueberschlag::GAMMA;
    (a.laenge > 0.).then(|| (gg * g + gq * q) / a.laenge)
}
