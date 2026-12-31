//! Kennwerte aus der Gebäudehülle. Ein PLAN-Typ gruppiert nach Konstruktion,
//! ein Fachtyp zusätzlich nach Materialdaten und Randbedingungen. Deshalb wird
//! jede einzelne Linie geprüft, bevor ein Typ verknüpft werden kann.
use super::{gleiche_strecke, planstrecke, Book, Doc};
use crate::gebaeudehuelle::{bilanz::Kennwert, stand::auswerten};
use bp::junctions::{Inventory, Rule};
use bp::model::Case;
use bp::store::fingerprint;
use std::collections::BTreeMap;

#[test]
fn vier_ecken_aus_plan_nur_mit_passendem_massbezug() -> Result<(), String> {
    use super::daten::Daten;
    use crate::gebaeudehuelle::{anschluesse::Anschlussart, Auftrag, Bezug};
    use crate::zonen::pruefhaus::{quelle, zwei_raeume};
    let mut p = zwei_raeume()?;
    let h = auswerten(&p.doc, &p.book)?;
    let typ = h
        .typen
        .iter()
        .find(|t| t.art == Anschlussart::Aussenecke)
        .ok_or("Außenecken fehlen")?
        .kennung
        .clone();
    let wert = |bezug, wert| Auftrag::Kennwert {
        typ: typ.clone(),
        wert,
        bezug,
        quelle: quelle(),
    };
    wert(Bezug::Plan, 0.08).ausfuehren(&mut p)?;
    let mut d = Daten::laden(&p)?;
    let c = &mut d.studie.project.cases[0];
    let inv = c.junctions();
    let i = inv
        .graph
        .lines
        .iter()
        .position(|l| l.kind == bp::library::joints::Kind::Corner)
        .ok_or("Außenecken im Fachmodell fehlen")?;
    let key = inv.keys[i].clone();
    let (plan_typ, regel) = d.planwerte.angebot(&inv, &key)?;
    assert_eq!(plan_typ, typ);
    assert!(c.bridges.values.is_empty());
    c.bridges.active = true;
    c.bridges.values.insert(key.clone(), regel.clone());
    d.stand.plan_psi[0].insert(key.clone(), plan_typ.to_owned());
    // Vier senkrechte Strecken von 2,50 m, kein zusätzlicher Flächenzuschlag.
    assert!((c.junctions().known_h - 0.80).abs() < 1e-8);
    assert!(c.bridge_h().is_err(), "Die übrigen Anschlüsse sind offen");
    d.stand.quelle[0] = "Prüfhaus".into();
    d.stand.ausgabe[0] = "Eckanschluss".into();
    d.speichern(&mut p, None)?;
    wert(Bezug::Plan, 0.12).ausfuehren(&mut p)?;
    let d = Daten::laden(&p)?;
    let c = &d.studie.project.cases[0];
    assert!((c.junctions().known_h - 1.20).abs() < 1e-8);
    assert!(d.studie.project.cases[1].bridges.values.is_empty());
    wert(Bezug::Aussenmass, 0.12).ausfuehren(&mut p)?;
    let d = Daten::laden(&p)?;
    assert!(!d.studie.case().bridges.values.contains_key(&key));
    assert!(d.studie.case().bridge_h().is_err());
    assert!(!d.stand.plan_psi[0].contains_key(&key));
    Ok(())
}

/// Schlüssel im Fachmodell → Typ der Gebäudehülle, je Variante.
pub(super) type Bindungen = BTreeMap<String, String>;

#[derive(Clone)]
struct Quelle {
    typ: String,
    regel: Rule,
    strecken: Vec<String>,
}

#[derive(Clone, Default)]
pub(super) struct Planwerte {
    pub text: String,
    gruppen: BTreeMap<String, Result<Quelle, &'static str>>,
}

impl Planwerte {
    pub fn aus(doc: &Doc, book: &Book, basis: &Case) -> Self {
        let w = &book.waermebruecken;
        let mut stand = Self::default();
        if w.is_empty() {
            return stand;
        }
        let s = match auswerten(doc, book) {
            Ok(s) if s.projekt == book.meta.uid && s.index == basis.model.revision => s,
            _ => {
                stand.text =
                    "Die Hüllflächen sind nicht aktuell. Bitte die Zuordnung in PLAN prüfen."
                        .into();
                return stand;
            }
        };
        stand.text = if s.ansatz.einzeln {
            format!("Gebäudehülle in PLAN · Einzelwerte · {:.4} W/K", s.belegt)
        } else {
            let quelle = if s.ansatz.zuschlag.annahme {
                "Annahme"
            } else {
                "Eingabe"
            };
            format!("Gebäudehülle in PLAN · {quelle} · {:.4} W/(m²K) auf die Hüllfläche · {:.4} W/K. Der Flächenzuschlag wird nicht als Linienwert übernommen.",
                s.ansatz.zuschlag.wert, s.pauschal)
        };
        if w.kennwerte.is_empty() {
            return stand;
        }
        let inv = basis.junctions();
        let mut stellen = BTreeMap::new();
        for a in &s.anschluesse {
            stellen
                .entry((a.ix, &a.bauteile))
                .or_insert_with(Vec::new)
                .push(a);
        }
        let typen: BTreeMap<_, _> = s.typen.iter().map(|t| (&t.kennung, t)).collect();
        let mut gruppen = BTreeMap::<&String, Vec<usize>>::new();
        for (i, key) in inv.keys.iter().enumerate() {
            gruppen.entry(key).or_default().push(i);
        }
        for (key, zeilen) in gruppen {
            let pruefe = || -> Result<Quelle, &'static str> {
                let mut typ = None;
                let mut strecken = Vec::new();
                for &j in &zeilen {
                    let l = &inv.graph.lines[j];
                    let mut treffer = stellen
                        .get(&(l.floor, &l.parts))
                        .into_iter()
                        .flatten()
                        .filter(|a| {
                            !a.raeume.is_empty()
                                && a.raeume.len() == l.zones.len()
                                && a.raeume.iter().all(|&i| {
                                    s.raeume.get(i).is_some_and(|r| {
                                        l.zones.iter().any(|&v| {
                                            basis.model.zones.get(v).is_some_and(|z| z.id == r.key)
                                        })
                                    })
                                })
                                && gleiche_strecke((a.a, a.b, a.laenge), planstrecke(l))
                        });
                    let a = treffer.next().ok_or("Mindestens eine Linie hat keine deckungsgleiche, beheizte Entsprechung in PLAN.")?;
                    if treffer.next().is_some() || typ.is_some_and(|id| id != &a.typ) {
                        return Err("Diese Gruppe umfasst unterschiedliche oder mehrdeutige PLAN-Anschlüsse.");
                    }
                    typ = Some(&a.typ);
                    strecken.push(fingerprint(l));
                }
                let t = typen
                    .get(typ.ok_or("Gruppe ohne Linien.")?)
                    .ok_or("Aufbau fehlt.")?;
                let psi = match Kennwert::von(t, w) {
                    Kennwert::Nutzbar(k) => k,
                    Kennwert::AndererBezug(_) => {
                        return Err("Der Maßbezug des PLAN-Kennwerts weicht ab.")
                    }
                    Kennwert::Offen => {
                        return Err("In PLAN ist für diesen Typ noch kein ψ-Wert belegt.")
                    }
                };
                let regel = Rule {
                    psi: psi.wert,
                    source: format!("PLAN · {} · {}", t.kennung, psi.stand()),
                };
                let mut probe = bp::junctions::Schedule::default();
                probe.values.insert(key.clone(), regel.clone());
                probe
                    .check()
                    .map_err(|_| "Kennwert oder Quelle im Fachmodell nicht zulässig.")?;
                strecken.sort_unstable();
                if strecken.windows(2).any(|p| p[0] == p[1]) {
                    return Err("Mehrfach erfasste Strecke.");
                }
                Ok(Quelle {
                    typ: t.kennung.clone(),
                    regel,
                    strecken,
                })
            };
            stand.gruppen.insert(key.clone(), pruefe());
        }
        stand
    }

    pub fn angebot<'a>(
        &'a self,
        inv: &Inventory,
        key: &str,
    ) -> Result<(&'a str, &'a Rule), &'static str> {
        let angebot = self
            .gruppen
            .get(key)
            .ok_or("Kein passender Kennwert der Gebäudehülle für diesen Aufbau.")?;
        let q = angebot.as_ref().map_err(|e| *e)?;
        let mut strecken: Vec<_> = inv
            .keys
            .iter()
            .zip(&inv.graph.lines)
            .filter(|(k, _)| k.as_str() == key)
            .map(|(_, l)| fingerprint(l))
            .collect();
        strecken.sort_unstable();
        if strecken != q.strecken {
            return Err("Linien und Maßbezug dieser Variante weichen von PLAN ab.");
        }
        Ok((&q.typ, &q.regel))
    }

    /// Erneut auflösen, bevor gespeicherte Berechnungen eingelesen werden.
    /// Bei einer weggefallenen Quelle bleibt der Typ offen. Die ursprüngliche
    /// Datei ändert sich erst beim ausdrücklichen Übernehmen des Entwurfs.
    pub fn abgleichen(&self, c: &mut Case, links: &mut Bindungen, hinweise: &mut Vec<String>) {
        if links.is_empty() {
            return;
        }
        let inv = c.junctions();
        links.retain(|key, typ| {
            let alt = c.bridges.values.remove(key);
            if let Ok((id, regel)) = self.angebot(&inv, key) {
                if id == typ.as_str() {
                    if alt.as_ref() != Some(regel) {
                        hinweise.push(format!("{} · {typ} · Geänderter PLAN-Wert {:.4} W/(mK). Betroffene Ergebnisse prüfen.", c.name, regel.psi));
                    }
                    c.bridges.values.insert(key.clone(), regel.clone());
                    return true;
                }
            }
            hinweise.push(format!("{} · {typ} · Der verknüpfte PLAN-Wert ist nicht mehr zugeordnet. Anschluss erneut prüfen.", c.name));
            false
        });
    }
}
