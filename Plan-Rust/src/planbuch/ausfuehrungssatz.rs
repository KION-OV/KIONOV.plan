//! PLN-18 · Ausführungspläne anlegen, auf das Papier setzen und den Plankopf
//! ausfüllen. Von Hand und vom Agenten laufen dieselben Funktionen über den
//! [`Auftrag`].
use super::ausfuehrungsblatt::{self, Ausfuehrung};
use super::blattangaben::Blattangaben;
use super::format::{self, Papier, FORMATE};
use super::*;

type R<T> = Result<T, String>;

/// Zeichnungen eines Blatts mit ihrer Größe auf dem Papier.
fn messen(doc: &Doc, b: &Book, s: &Sheets, p: &Sheet) -> R<(Vec<Vec2>, Vec<Blattangaben>)> {
    let modell = stand::modell(s, p, b)?;
    let (dz, bz) = modell.as_ref().map_or((doc, b), |m| (&m.0, &m.1));
    let mut out = (Vec::new(), Vec::new());
    for v in &p.views {
        let v = if modell.is_some() { stand::ansicht(v, bz) } else { v.clone() };
        let (g, a) = layout::bedarf(dz, bz, &v, s).map_err(|e| format!("{} · {e}", v.source.label(&b.meta, bz)))?;
        out.0.push(g);
        out.1.push(a);
    }
    Ok(out)
}
/// Setzt die Zeichnungen in die Mitte des Papiers. Ohne `papier` gilt das
/// kleinste, auf dem auch Legende und Aufbauten Platz haben.
fn einrichten(doc: &Doc, b: &Book, s: &Sheets, p: &mut Sheet, papier: Option<Papier>) -> R<()> {
    let (groessen, angaben) = messen(doc, b, s, p)?;
    let mut m = b.meta.clone();
    m.lang = s.terms.unwrap_or(m.lang);
    let (papier, orte) = match papier {
        Some(x) => {
            let orte = format::verteilen(&groessen, x.zeichenflaeche());
            (x, orte.ok_or_else(|| format!("{} · Auf {} ist nicht genug Platz. Bitte ein größeres Blatt wählen.", p.nr, x.name()))?)
        }
        None => {
            let spalte = |x: Papier| ausfuehrungsblatt::spalte_reicht(x, &angaben, &s.kopf, b.ausfuehrung.schreibweise, &m);
            format::einpassen(&groessen, spalte).ok_or("Die Zeichnung passt auf kein Blatt bis A0.")?
        }
    };
    for (v, ort) in p.views.iter_mut().zip(orte) {
        (v.x, v.y) = (ort.x, ort.y);
    }
    match &mut p.ausfuehrung {
        Some(a) => a.papier = papier,
        None => p.ausfuehrung = Some(Ausfuehrung { papier, freigabe: None }),
    }
    Ok(())
}
/// Neues Blatt mit einer Quelle. Reicht A0 im üblichen Maßstab nicht, folgt der
/// nächstkleinere, den die Blattart zulässt.
fn blatt(doc: &Doc, b: &Book, s: &Sheets, kuerzel: &str, q: Source, stand: Option<u32>) -> R<Sheet> {
    let start = q.startmassstab(doc, b);
    let mut stufen: Vec<u32> = q.scales().iter().copied().filter(|m| *m >= start).collect();
    stufen.sort_unstable();
    let nr = (1..1000)
        .map(|i| format!("{kuerzel}-{i:02}"))
        .find(|nr| !s.pages.iter().any(|p| p.nr.trim().eq_ignore_ascii_case(nr)))
        .ok_or("Keine freie Blattnummer.")?;
    let mut fehler = "Für diese Zeichnung gibt es keinen passenden Maßstab.".to_owned();
    for massstab in stufen {
        let mut p = Sheet {
            nr: nr.clone(),
            name: auftrag::blattname(&q.label(&b.meta, b)),
            index: b.meta.revision.clone(),
            views: vec![View::new(q.clone(), b, 0., 0., massstab)],
            stand,
            ..Default::default()
        };
        match einrichten(doc, b, s, &mut p, None) {
            Ok(()) => return Ok(p),
            Err(e) => fehler = e,
        }
    }
    Err(fehler)
}

pub(super) fn planlistenblatt(doc: &Doc, b: &Book, s: &Sheets) -> R<Sheet> {
    blatt(doc, b, s, planliste::BLATTART.kuerzel, planliste::quelle(), None)
}
/// Alle Ausführungspläne aus dem heutigen Modell. Ein Blatt, das sich nicht
/// zeichnen lässt, hält die übrigen nicht auf und steht in der Meldung.
pub(super) fn anlegen(doc: &Doc, b: &Book, s: &mut Sheets) -> R<String> {
    let mut quellen = Vec::new();
    for art in blattarten::BLATTARTEN.iter().filter(|a| a.ausfuehrung) {
        for x in (art.angebot)(doc, b).into_iter().filter(|x| x.im_satz) {
            let q = Source::Fach(art.name.into(), x.objekt);
            if !s.pages.iter().filter(|p| p.ausfuehrung.is_some()).flat_map(|p| &p.views)
                .any(|v| super::offenliste::heutige(doc, b, &v.source) == q) {
                quellen.push((art.kuerzel, q));
            }
        }
    }
    hinzufuegen(doc, b, s, quellen)
}
fn vorhanden(s: &Sheets, q: &Source) -> bool {
    s.pages.iter().filter(|p| p.ausfuehrung.is_some()).flat_map(|p| &p.views).any(|v| v.source == *q)
}
/// Ausführungspläne, die es noch nicht als Blatt gibt: Kennung der Blattart,
/// Gegenstand und Name.
pub(super) fn auswahl(doc: &Doc, b: &Book, s: &Sheets, m: &Meta) -> Vec<(&'static str, String, String)> {
    let arten = blattarten::BLATTARTEN.iter().filter(|a| a.ausfuehrung);
    arten
        .flat_map(|a| (a.angebot)(doc, b).into_iter().map(move |x| (*a, x.objekt)))
        .filter(|(a, o)| !vorhanden(s, &Source::Fach(a.name.into(), o.clone())))
        .map(|(a, o)| {
            let name = (a.titel)(m, b, &o);
            (a.name, o, name)
        })
        .collect()
}
/// Ein einzelner Ausführungsplan, auch wenn er nicht zum Satz gehört.
pub(super) fn einzeln(doc: &Doc, b: &Book, s: &mut Sheets, zeichnung: &str, gegenstand: &str) -> R<String> {
    let art = blattarten::finden(zeichnung).filter(|a| a.ausfuehrung).ok_or_else(|| format!("Den Ausführungsplan „{zeichnung}“ gibt es nicht."))?;
    if !(art.angebot)(doc, b).iter().any(|x| x.objekt == gegenstand) {
        return Err(format!("{}: Dieser Gegenstand fehlt im Modell.", (art.titel)(&b.meta, b, gegenstand)));
    }
    let q = Source::Fach(art.name.into(), gegenstand.into());
    if vorhanden(s, &q) {
        return Err(format!("{} liegt schon auf einem Blatt.", q.label(&b.meta, b)));
    }
    if planliste::ist(&q) {
        let p = planlistenblatt(doc, b, s)?;
        let text = format!("Planliste angelegt · {}.", p.nr);
        s.pages.push(p);
        return Ok(text);
    }
    hinzufuegen(doc, b, s, vec![(art.kuerzel, q)])
}
pub(super) fn hinzufuegen(doc: &Doc, b: &Book, s: &mut Sheets, quellen: Vec<(&'static str, Source)>) -> R<String> {
    let (mut neu, mut offen) = (Vec::new(), Vec::new());
    if !quellen.is_empty() {
        let stand = stand::festhalten(s, doc, b)?;
        for (kuerzel, q) in quellen {
            let name = q.label(&b.meta, b);
            if s.pages.len() >= BLAETTER {
                offen.push(format!("{name}: Das Planbuch ist voll."));
                continue;
            }
            match blatt(doc, b, s, kuerzel, q, Some(stand)) {
                Ok(p) => {
                    neu.push(p.nr.clone());
                    s.pages.push(p);
                }
                Err(e) => offen.push(format!("{name}: {e}")),
            }
        }
    }
    let da = |p: &Sheet| p.ausfuehrung.is_some();
    if !s.pages.iter().any(planliste::auf) && s.pages.iter().any(da) && s.pages.len() < BLAETTER {
        // Die Planliste steht vor den Blättern, die sie nennt. Sie folgt dem
        // Planbuch und hat keinen Modellstand.
        let p = planlistenblatt(doc, b, s)?;
        let vorn = s.pages.iter().position(da).unwrap_or(s.pages.len());
        neu.insert(0, p.nr.clone());
        s.pages.insert(vorn, p);
    }
    let offen = if offen.is_empty() { String::new() } else { format!(" Nicht angelegt: {}", offen.join(" · ")) };
    if neu.is_empty() {
        return Err(if offen.is_empty() {
            "Für dieses Modell gibt es keine weiteren Ausführungspläne.".into()
        } else {
            offen.trim().to_owned()
        });
    }
    let was = if neu.len() == 1 { "Ausführungsplan" } else { "Ausführungspläne" };
    Ok(format!("{} {was} angelegt · {}.{offen}", neu.len(), neu.join(", ")))
}

fn finden(s: &Sheets, nr: &str) -> R<usize> {
    let da = s.pages.iter().position(|p| p.nr.trim().eq_ignore_ascii_case(nr.trim()));
    da.ok_or_else(|| format!("Das Blatt {} fehlt im Planbuch.", nr.trim()))
}
pub(super) fn blattformat(doc: &Doc, b: &Book, s: &mut Sheets, nr: &str, name: Option<&str>, laenger: u32) -> R<String> {
    let ix = finden(s, nr)?;
    if s.pages[ix].ausfuehrung.is_none() {
        return Err(format!("{} ist kein Ausführungsplan. Das Format eines Entwurfs wählst du am Blatt.", s.pages[ix].nr));
    }
    let papier = match name {
        None if laenger > 0 => return Err("Für ein verlängertes Blatt bitte auch das Format nennen.".into()),
        None => None,
        Some(t) => {
            let format = FORMATE.iter().position(|f| f.0.eq_ignore_ascii_case(t.trim())).ok_or("Format A3, A2, A1 oder A0 wählen.")?;
            let p = Papier { format, laenger };
            if !p.gueltig() {
                return Err(format!("A3 bleibt fest. A2 bis A0 lassen sich um höchstens {} Felder verlängern.", format::STUFEN));
            }
            Some(p)
        }
    };
    let mut p = s.pages[ix].clone();
    einrichten(doc, b, s, &mut p, papier)?;
    if p == s.pages[ix] {
        return Err(format!("{} liegt schon so auf {}.", p.nr, p.formatname()));
    }
    let text = format!("{} liegt auf {}.", p.nr, p.formatname());
    s.pages[ix] = p;
    Ok(text)
}
pub(super) fn plankopf(s: &mut Sheets, bauherrschaft: Option<&str>, gezeichnet: Option<&str>, hinweise: Option<&[String]>) -> R<String> {
    let mut neu = s.kopf.clone();
    if let Some(t) = bauherrschaft {
        neu.bauherrschaft = t.trim().into();
    }
    if let Some(t) = gezeichnet {
        neu.gezeichnet = t.trim().into();
    }
    if let Some(h) = hinweise {
        neu.hinweise = h.iter().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()).collect();
    }
    neu.pruefen()?;
    if neu == s.kopf {
        return Err("Diese Angaben stehen schon im Plankopf.".into());
    }
    s.kopf = neu;
    Ok("Plankopf der Ausführungspläne geändert.".into())
}

/// Wächst eine Zeichnung über ihr Papier hinaus, bekommt das Blatt ein
/// größeres. Sonst bleiben Papier und Platz, wie sie sind.
pub(super) fn nachziehen(doc: &Doc, b: &Book, s: &mut Sheets, ix: usize) {
    let Some(papier) = s.pages[ix].ausfuehrung.as_ref().map(|a| a.papier) else { return };
    let mut p = s.pages[ix].clone();
    let Ok((groessen, _)) = messen(doc, b, s, &p) else { return };
    let flaeche = papier.zeichenflaeche().expand(0.1);
    let platz: Vec<Rect> = p.views.iter().zip(&groessen).map(|(v, g)| Rect::from_min_size(pos2(v.x, v.y), *g)).collect();
    let frei = |i: usize| platz[..i].iter().all(|o| !o.intersects(platz[i]));
    if (0..platz.len()).all(|i| flaeche.contains_rect(platz[i]) && frei(i)) {
        return;
    }
    // Passt es nirgends, nennt das Blatt den Fehler selbst.
    if einrichten(doc, b, s, &mut p, None).is_ok() {
        s.pages[ix] = p;
    }
}
/// Die Planliste wächst mit jedem Blatt.
pub(super) fn planliste_nachziehen(doc: &Doc, b: &Book, s: &mut Sheets) {
    for ix in 0..s.pages.len() {
        if planliste::auf(&s.pages[ix]) {
            nachziehen(doc, b, s, ix);
        }
    }
}
