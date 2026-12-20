//! Lesbare Angaben zu Konstruktion, Höhenbezug, Mengen und Preisen.
//! Die Anzeige wird erst beim Öffnen des ausgewählten Schritts aufgebaut.
use super::*;
type Details = Vec<(String, String)>;
const LIMIT: usize = 512;
fn changed<T: PartialEq>(
    out: &mut Details,
    kind: &str,
    a: Option<&T>,
    b: Option<&T>,
    text: impl Fn(&T) -> String,
) {
    if a == b || out.len() > LIMIT {
        return;
    }
    let one = |v: Option<&T>| v.map(&text).unwrap_or_else(|| "—".into());
    let left = one(a);
    let right = one(b);
    let note = if left == right {
        format!("{left}  ·  weitere Felder geändert")
    } else {
        format!("{left}  →  {right}")
    };
    out.push((kind.into(), note))
}
fn spec(out: &mut Details, rows: &[Entry<u32, Spec>], wall: bool) {
    let label = if wall {
        "Wandaufbau"
    } else {
        "Fensteranschluss"
    };
    for q in rows {
        if out.len() > LIMIT {
            break;
        }
        let title = format!("{label}  #{}", q.key);
        if let [Some(a), Some(b)] = &q.data {
            let parts = a.changes(b);
            if !parts.is_empty() {
                for v in parts {
                    out.push((title.clone(), v.replace('.', ",")))
                }
                continue;
            }
        }
        changed(out, &title, q.data[0].as_ref(), q.data[1].as_ref(), |s| {
            if wall {
                format!(
                    "{} {} mm  ·  {} {} mm  ·  gesamt {} mm",
                    s.core_name(),
                    s.core,
                    s.insulation_name(),
                    s.insulation,
                    s.total()
                )
            } else {
                format!(
                    "Rahmen {} mm   ·   Rücksprung {} mm   ·   Fuge {} mm",
                    s.frame, s.recess, s.gap
                )
            }
            .replace('.', ",")
        })
    }
}
fn levels(out: &mut Details, values: &[Option<House>; 2]) {
    let n = values
        .iter()
        .flatten()
        .map(|h| h.levels.len())
        .max()
        .unwrap_or_default();
    for i in 0..n {
        let at = |h: &House| {
            h.levels.get(i).map(|f|{
            format!("{}   ·   OK FFB {}   ·   lichte Höhe {:.0} mm   ·   Platte {:.0} mm   ·   Aufbau {:.0} mm",h.name(i),crate::gebaeude::elevation(h.z(i)),f.clear*1000.,f.plate.slab*1000.,f.plate.finish*1000.)
        })
        };
        let a = values[0].as_ref().and_then(at);
        let b = values[1].as_ref().and_then(at);
        changed(
            out,
            &format!("Geschoss an Position {}", i + 1),
            a.as_ref(),
            b.as_ref(),
            Clone::clone,
        );
    }
    changed(
        out,
        "Dachplatte",
        values[0].as_ref().map(|h| &h.roof),
        values[1].as_ref().map(|h| &h.roof),
        |p| {
            format!(
                "{} Ecken  ·  {:.0} mm  ·  {:.3} m³",
                p.outline.len(),
                p.slab * 1000.,
                p.volume()
            )
            .replace('.', ",")
        },
    )
}
impl Meta {
    pub(in crate::journal) fn details(&self) -> Details {
        let mut out = vec![];
        spec(&mut out, &self.walls, true);
        spec(&mut out, &self.windows, false);
        for q in &self.sketches {
            if out.len() > LIMIT {
                break;
            }
            changed(
                &mut out,
                "Profil",
                q.data[0].as_ref(),
                q.data[1].as_ref(),
                |v| v.report(),
            )
        }
        for q in &self.solids {
            if out.len() > LIMIT {
                break;
            }
            changed(
                &mut out,
                "Profilkörper",
                q.data[0].as_ref(),
                q.data[1].as_ref(),
                |v| v.report(),
            )
        }
        for q in &self.cuts {
            if out.len() > LIMIT {
                break;
            }
            changed(
                &mut out,
                "Verschneidung",
                q.data[0].as_ref(),
                q.data[1].as_ref(),
                |v| v.report(),
            )
        }
        if let Some(pair) = &self.storeys {
            levels(&mut out, pair)
        }
        for e in &self.fields {
            if out.len() > LIMIT {
                break;
            }
            match e {
                Section::Costs(v) => {
                    let a = v[0].rates();
                    let b = v[1].rates();
                    for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                        changed(
                            &mut out,
                            &format!("Preis  ·  {key}"),
                            a.get(key),
                            b.get(key),
                            |r| {
                                let n = r
                                    .unit
                                    .map(|x| format!("{x:.2}").replace('.', ","))
                                    .unwrap_or_else(|| "offen".into());
                                let cut = format!("{:.2}", r.threshold).replace('.', ",");
                                format!(
                                    "{n} {}  ·  Grenzfläche {cut} m²  ·  {}  ·  {}",
                                    r.currency, r.date, r.source
                                )
                            },
                        );
                    }
                }
                Section::Volumes(v) => {
                    let a = &v[0].bodies;
                    let b = &v[1].bodies;
                    let old = a
                        .iter()
                        .map(|v| (v.id.as_str(), v))
                        .collect::<BTreeMap<_, _>>();
                    let new = b
                        .iter()
                        .map(|v| (v.id.as_str(), v))
                        .collect::<BTreeMap<_, _>>();
                    for key in old
                        .keys()
                        .chain(new.keys().filter(|k| !old.contains_key(*k)))
                    {
                        let prev = old.get(key).copied();
                        let next = new.get(key).copied();
                        let Some(f) = next.or(prev) else { continue };
                        changed(
                            &mut out,
                            &format!("Baukörper  ·  {}", f.label),
                            prev,
                            next,
                            |q| {
                                format!("Versatz {:.0} mm  ·  Dicke {:.0} mm  ·  Fläche {:.3} m²  ·  {} Aussparungen",q.z*1000.,q.depth*1000.,q.net(),q.cuts.len()).replace('.',",")
                            },
                        )
                    }
                }
                _ => {}
            }
        }
        if out.len() > LIMIT {
            out.truncate(LIMIT);
            out.push(("Weitere Fachdaten".into(),"Die Vorschau zeigt die ersten 512 Feldänderungen. Die Rücknahme umfasst den vollständigen Auftrag.".into()))
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_zeigt_auch_ohne_geometrieaenderung_die_alten_und_neuen_werte() {
        let mut a = Book::default();
        a.walls.insert(12, Spec::default());
        let mut b = a.clone();
        b.walls.get_mut(&12).unwrap().core += 20.;
        crate::kosten::set_price(&mut a.costs, "Außenwand", 38.5);
        crate::kosten::set_price(&mut b.costs, "Außenwand", 39.99);
        let q = Meta::new(&a, &b);
        let values = q.details();
        assert_eq!(values.len(), 2);
        assert!(values[0].0.contains("#12") && values[0].1.contains("175 → 195"));
        assert!(
            values[1].0.contains("Außenwand")
                && values[1].1.contains("38,50 EUR")
                && values[1].1.contains("39,99 EUR")
        );
        let mut doc = crate::kern::Doc::default();
        q.set(&mut doc, &mut b, 0);
        assert_eq!(a, b)
    }
}
