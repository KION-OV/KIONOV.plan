//! Aufnahmepunkte immer aus der gespeicherten Quelle neu lesen. Die
//! reduzierte Bildschirmdarstellung ist keine Quelle für Passkoordinaten.
use super::*;
use crate::uebergaenge::{Binding, InputSet, Points};
pub(crate) fn attachments(book: &crate::detail::Book, out: &mut Vec<InputSet>) {
    for src in book.scans.0.iter().flat_map(Record::sources) {
        let Some(file) = lokal::find(&book.media, &src.hash) else {
            continue;
        };
        let binding = Binding::Scan {
            hash: src.hash.clone(),
            unit: src.info.unit,
        };
        if out.iter().any(|q| q.binding == binding) {
            continue;
        }
        out.push(InputSet {
            binding,
            title: format!("Scan · {} · {}", file.name, src.info.unit.label()),
            relative: false,
            points: Points::Scan(src.clone()),
        });
    }
}
/// Die Nummer entspricht der Originalzeile des Punktwolkenfensters.
/// Signatur und Einheiten werden auch nach der Decodierung kontrolliert.
pub(crate) fn points_for_join(
    project: &std::path::Path,
    media: &Library,
    scan: &Scan,
    numbers: &std::collections::BTreeSet<u32>,
    pr: &Progress,
) -> Result<(std::collections::BTreeMap<u32, Xyz>, Vec<Point>)> {
    scan.validate(media)?;
    let f = lokal::find(media, &scan.hash).ok_or("Aufnahme nicht im Projekt.")?;
    let input = Input::existing(project, f, &scan.hash);
    let mut map = std::collections::BTreeMap::new();
    let mut sample = Sample::new(BUDGET);
    let mut last = 0;
    let info = wolke::read(
        input.reader()?,
        scan.info.format,
        scan.info.unit,
        |n, all| {
            if n == 0 || pr.counts().1 != all {
                last = 0;
                pr.start(all);
            }
            pr.add(n.saturating_sub(last) as usize);
            last = n;
            pr.check()
        },
        |p| {
            let k = p.row as u32;
            if numbers.contains(&k) {
                map.insert(k, p.xyz);
            }
            sample.offer(p);
            Ok(())
        },
    )?;
    if info != scan.info || input.inspect(pr, crate::aufnahme::MAX_MEDIA)?.hash != scan.hash {
        return Err("Der Scan weicht vom gespeicherten Original ab.".into());
    }
    if numbers.len() != map.len() {
        return Err("Die angegebenen Punktnummern sind im Scan nicht vollständig vorhanden.".into());
    }
    Ok((map, sample.finish()))
}
