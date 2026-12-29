//! ENT-04 · Aus angenommenen Teilen werden normale Wände, Öffnungen, Räume und
//! Treppen im Bestand. Alles geschieht in einem Schritt. Was offen ist, bleibt
//! in der Akte und wird genannt.
use super::pruefung::{ins_modell, wandabstand};
use super::*;
use crate::{
    gebaeude::House,
    kern,
    phasen::Baseline,
    querschnitt::Axis,
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    treppe::{auftrag::Auftrag as Treppenauftrag, Stair},
};

/// So nah an einer vorhandenen Wand gilt dieselbe Wand als doppelt.
const DOPPELT: f64 = 0.10;

/// Legt fehlende Geschosse über dem Gebäude an. Der Deckenaufbau ist die
/// Vorgabe des Programms, er steht in keinem Grundriss.
fn geschoss_bereitstellen(doc: &Doc, book: &mut Book, ix: usize, hoehe: Option<f64>) -> R<bool> {
    let vorhanden = book.house.as_ref().map_or(1, |h| h.levels.len());
    if ix < vorhanden {
        return Ok(false);
    }
    if ix > vorhanden {
        return Err(format!("Zuerst das Geschoss darunter übernehmen: {}.", book.level_name(ix - 1)));
    }
    let hoehe = hoehe.ok_or("Für das neue Geschoss die lichte Höhe angeben. Der Grundriss nennt sie nicht.")?;
    if book.house.is_none() {
        let mut h = House::new(&crate::vorbau::ohne_vorbau(doc, book))
            .map_err(|e| format!("Für ein weiteres Geschoss braucht das untere geschlossene Außenwände. {e}"))?;
        if let Some(erste) = book.walls.values().next() {
            h.levels[0].plate.assign(erste);
        }
        book.house = Some(h);
        book.section.get_or_insert_with(|| Axis::middle(doc, false));
    }
    let h = book.house.as_mut().ok_or("Das Gebäude fehlt.")?;
    h.add(doc, false)?;
    h.levels[ix].clear = hoehe;
    Ok(true)
}

struct Neu {
    /// Teil im Blatt und Kennungen der Bauteile.
    waende: BTreeMap<u32, Vec<u32>>,
    oeffnungen: BTreeMap<u32, u32>,
}

/// Vor der Übernahme muss jede Öffnung einer angenommenen Wand entschieden
/// sein. Sonst entstünde dort still eine durchgehende Wand.
fn offene_oeffnungen(b: &Blatt) -> R<()> {
    let angenommen = |nr: u32| b.teil(nr).is_ok_and(|w| w.stand == Stand::Angenommen);
    let offen: Vec<String> = b
        .teile
        .iter()
        .filter(|t| matches!(&t.was, Was::Oeffnung { wand, .. } if angenommen(*wand)) && t.stand == Stand::Vorschlag)
        .map(Teil::name)
        .collect();
    if !offen.is_empty() {
        return Err(format!("Zuerst entscheiden: {}. Jede Öffnung annehmen oder verwerfen.", offen.join(", ")));
    }
    let ohne_wand: Vec<String> = b
        .teile
        .iter()
        .filter(|t| t.stand == Stand::Angenommen)
        .filter_map(|t| match &t.was {
            Was::Oeffnung { wand, .. } if b.teil(*wand).is_ok_and(|w| w.stand == Stand::Vorschlag) => {
                Some(format!("{} braucht W{wand}", t.name()))
            }
            _ => None,
        })
        .collect();
    if !ohne_wand.is_empty() {
        return Err(format!("Zuerst die Wände annehmen: {}.", ohne_wand.join(", ")));
    }
    Ok(())
}

/// Fügt Wände und Öffnungen in den Grundriss eines Geschosses ein.
fn bauen(b: &Blatt, plan: &mut Doc, frei: &mut u32, hoehe: f64, schluessel: &BTreeMap<String, u32>) -> R<Neu> {
    let mut neu = Neu { waende: BTreeMap::new(), oeffnungen: BTreeMap::new() };
    let vorhanden: Vec<Item> = plan.items.iter().filter(|i| i.kind == Kind::Wall).cloned().collect();
    let mut nummer = || {
        *frei += 1;
        *frei
    };
    for t in b.teile.iter().filter(|t| t.stand == Stand::Angenommen) {
        let Was::Wand { a, b: e, dicke } = ins_modell(&t.was, &b.lage) else { continue };
        let u = richtung(a, e);
        let luecken = b
            .teile
            .iter()
            .filter(|o| o.stand == Stand::Angenommen)
            .filter_map(|o| match ins_modell(&o.was, &b.lage) {
                Was::Oeffnung { wand, mitte, breite, typ: Typ::Luecke, .. } if wand == t.nr => {
                    let s = skalar(mitte - a, u);
                    Some((s - breite / 2., s + breite / 2.))
                }
                _ => None,
            })
            .collect();
        for (von, bis) in stuecke(a.dist(e), luecken) {
            let (p, q) = (a + u * von, a + u * bis);
            if let Some(w) = vorhanden.iter().find(|w| wandabstand((p, q), (w.a, w.b)).is_some_and(|d| d <= DOPPELT)) {
                return Err(format!(
                    "{} liegt auf der vorhandenen Wand {}. Das Teil verwerfen oder die Lage des Blatts prüfen.",
                    t.name(),
                    w.id
                ));
            }
            let id = nummer();
            plan.items.push(Item { id, kind: Kind::Wall, a: p, b: q, thick: dicke, height: hoehe, ..Item::default() });
            neu.waende.entry(t.nr).or_default().push(id);
        }
    }
    for t in b.teile.iter().filter(|t| t.stand == Stand::Angenommen) {
        let Was::Oeffnung { wand, mitte, breite, typ, anschlag } = ins_modell(&t.was, &b.lage) else { continue };
        let art = match typ {
            Typ::Tuer => Kind::Door,
            Typ::Fenster => Kind::Window,
            Typ::Luecke if neu.waende.contains_key(&wand) => continue,
            Typ::Luecke => return Err(format!("{}: Die Wand W{wand} steht schon im Modell. Bitte dort teilen.", t.name())),
            Typ::Offen => return Err(format!("{}: Die Art der Öffnung ist offen.", t.name())),
        };
        let traeger: Vec<u32> = match (neu.waende.get(&wand), &b.teil(wand)?.stand) {
            (Some(ids), _) => ids.clone(),
            (None, Stand::Uebernommen(k)) => k.iter().filter_map(|k| schluessel.get(k).copied()).collect(),
            _ => Vec::new(),
        };
        let passt = |w: &&Item| {
            let u = richtung(w.a, w.b);
            let s = skalar(mitte - w.a, u);
            s - breite / 2. >= -1e-6 && s + breite / 2. <= w.a.dist(w.b) + 1e-6
        };
        let host = plan
            .items
            .iter()
            .filter(|w| traeger.contains(&w.id))
            .find(passt)
            .ok_or_else(|| format!("{} passt in kein Stück der Wand W{wand}.", t.name()))?;
        // Höhen stehen nicht im Grundriss. Die Vorgaben des Zeichenwerkzeugs
        // gelten, soweit sie nicht über die Wand ragen.
        let (sill, height) = if art == Kind::Door { (0., 2.1) } else { (0.9, 1.5) };
        let u = richtung(host.a, host.b);
        let m = host.a + u * skalar(mitte - host.a, u);
        let mut o = Item {
            kind: art,
            host: host.id,
            a: m - u * (breite / 2.),
            b: m + u * (breite / 2.),
            thick: host.thick,
            sill,
            height: f64::min(height, host.height - sill),
            ..Item::default()
        };
        if o.height < 0.1 {
            return Err(format!("{}: Die Wand ist für die Vorgabe zu niedrig.", t.name()));
        }
        if let (Kind::Door, Some(s)) = (art, anschlag) {
            if !s.anfang {
                std::mem::swap(&mut o.a, &mut o.b);
            }
            o.back_swing = s.anfang != s.seite;
        }
        o.id = nummer();
        neu.oeffnungen.insert(t.nr, o.id);
        plan.items.push(o);
    }
    Ok(neu)
}

pub(super) fn uebernehmen(doc: &Doc, book: &Book, nr: u32) -> R<Folge> {
    let akte = book.papierplaene.blatt(nr)?.clone();
    let ix = akte.geschoss;
    offene_oeffnungen(&akte)?;
    let faellig = |f: fn(&Was) -> bool| akte.teile.iter().filter(|t| t.stand == Stand::Angenommen && f(&t.was)).count();
    if faellig(|w| !matches!(w, Was::Mass { .. })) == 0 {
        return Err("Es ist noch nichts angenommen. Zuerst Teile des Vorschlags annehmen.".into());
    }
    // Zeigt das Kontrollmaß einen falschen Maßstab, wäre jede Wand falsch.
    if let Some(p) = pruefung::kontrollen(&akte).into_iter().find(|p| !p.stimmt()) {
        return Err(format!("Der Maßstab stimmt nicht. {}. Blatt neu skalieren oder das Kontrollmaß berichtigen.", p.text()));
    }

    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let plan_von = |d: &Doc, b: &Book, i: usize| b.house.as_ref().map_or_else(|| d.clone(), |h| h.doc(d, i).clone());
    let hat_waende = |d: &Doc| d.items.iter().any(|i| i.kind == Kind::Wall);
    let vorher_leer = !(0..ebenen).any(|i| hat_waende(&plan_von(doc, book, i)));

    // Neben vorhandenen Bauteilen braucht das Blatt eine geprüfte Lage.
    if !vorher_leer && !akte.uebernommen() && akte.passpunkte.is_empty() {
        return Err("Das Blatt zuerst über gemeinsame Punkte am Modell ausrichten.".into());
    }

    let (mut d, mut b) = (doc.clone(), book.clone());
    let neues_geschoss = geschoss_bereitstellen(&d, &mut b, ix, akte.hoehe)?;
    let waende = faellig(|w| matches!(w, Was::Wand { .. }));
    let licht = b.house.as_ref().map(|h| h.levels[ix].clear);
    let hoehe = match (akte.hoehe, licht) {
        (Some(h), Some(l)) if h > l + 1e-6 => {
            return Err(format!(
                "Die lichte Höhe {} m ist größer als im Geschoss mit {} m. Eine der beiden Angaben anpassen.",
                masse::meter(h),
                masse::meter(l)
            ));
        }
        (Some(h), _) | (None, Some(h)) => h,
        (None, None) if waende == 0 => 0.,
        (None, None) => return Err("Die lichte Höhe angeben. Der Grundriss nennt sie nicht.".into()),
    };

    // Kennungen sind im ganzen Gebäude eindeutig.
    let mut frei = (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
        .flat_map(|i| plan_von(&d, &b, i).items.into_iter().map(|i| i.id))
        .max()
        .unwrap_or(0);
    let schluessel: BTreeMap<String, u32> =
        plan_von(&d, &b, ix).items.iter().map(|i| (b.identity.key(&format!("item/{}", i.id)), i.id)).collect();
    let neu = match b.house.as_mut().filter(|h| h.active != ix) {
        Some(h) => bauen(&akte, &mut h.levels[ix].plan, &mut frei, hoehe, &schluessel)?,
        None => bauen(&akte, &mut d, &mut frei, hoehe, &schluessel)?,
    };

    // Treppen brauchen das Geschoss darüber und eine geklärte Laufrichtung.
    let mut hinweise = Vec::new();
    let mut treppen: BTreeMap<u32, u32> = BTreeMap::new();
    for t in akte.teile.iter().filter(|t| t.stand == Stand::Angenommen) {
        let Was::Treppe { start, ende, breite, linien, aufwaerts } = ins_modell(&t.was, &akte.lage) else { continue };
        let Some(auf) = aufwaerts else { continue };
        let oben = b.house.as_ref().is_some_and(|h| ix + 1 < h.levels.len());
        if !oben {
            hinweise.push(format!("{} folgt, sobald das Geschoss darüber da ist", t.name()));
            continue;
        }
        let frei = b.house.as_ref().map_or(0, |h| h.freie_nr(ix));
        let (start, end) = if auf { (start, ende) } else { (ende, start) };
        let treppe = Stair {
            lower: ix,
            nr: frei,
            start,
            end,
            width: breite,
            rises: linien,
            covered: linien.saturating_sub(2).min(4),
            margin: 0.04,
            art: Default::default(),
        };
        match (Treppenauftrag::Setzen { treppe }).anwenden(&b, &d) {
            Ok((mit, _)) => {
                b = mit;
                treppen.insert(t.nr, frei);
            }
            Err(e) => hinweise.push(format!("{} bleibt offen: {}", t.name(), e.trim_end_matches('.'))),
        }
    }

    if let Some(h) = &b.house {
        h.check(&d)?;
    }
    kern::validate(&d)?;
    crate::identitaet::reconcile(doc, book, &d, &mut b);
    crate::raumtypen::kopie::festlegen(&d, &mut b);

    // Raumnamen gelten nur für geschlossene Räume.
    let raeume = raeume::erkennen(&plan_von(&d, &b, ix));
    let mut benannt = Vec::new();
    let mut angaben = Vec::new();
    for t in akte.teile.iter().filter(|t| t.stand == Stand::Angenommen) {
        let Was::Raum { punkt, name } = ins_modell(&t.was, &akte.lage) else { continue };
        if raeume.iter().any(|r| crate::gelaende::contains_path(&r.punkte, &[punkt])) {
            angaben.push(Angabe { name: Some(name), ..Angabe::neu(ix, Bezug::Punkt(punkt)) });
            benannt.push(t.nr);
        } else {
            hinweise.push(format!("Raum „{name}“ ist im Modell nicht geschlossen und bleibt offen"));
        }
    }
    if !angaben.is_empty() {
        b.rooms = Raumauftrag::Benennen { raeume: angaben }.anwenden(&d, &b)?.0;
    }

    // Was der Papierplan zeigt, steht schon. Es ist Bestand, kein Neubau.
    let ids: BTreeSet<u32> = neu.waende.values().flatten().chain(neu.oeffnungen.values()).copied().collect();
    if vorher_leer && b.phases.is_empty() {
        let quelle: String = format!("Papierplan {}", akte.name).chars().take(64).collect();
        b.phases = Baseline::aus_papierplan(&d, &b, &quelle);
        b.phases.validate()?;
    } else if !b.phases.is_empty() {
        let mut p = b.phases.clone();
        p.ergaenzen(&d, &b, ix, &ids)?;
        b.phases = p;
    } else if !ids.is_empty() {
        hinweise.push("Für dieses Projekt ist noch kein Bestand festgehalten. Das geht unter „Umbau“".into());
    }

    // Die Akte merkt sich, welches Bauteil aus welchem Teil entstand.
    let kennung = |id: &u32| b.identity.key(&format!("item/{id}"));
    let mut fertig: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (t, i) in &neu.waende {
        fertig.insert(*t, i.iter().map(kennung).collect());
    }
    for (t, i) in &neu.oeffnungen {
        fertig.insert(*t, vec![kennung(i)]);
    }
    for (t, i) in &treppen {
        fertig.insert(*t, vec![format!("treppe/{ix}/{i}")]);
    }
    for t in benannt {
        fertig.insert(t, vec![b.identity.key(&format!("storey/{ix}"))]);
    }
    let mut zahl = (0, 0);
    let blatt = b.papierplaene.blatt_mut(nr)?;
    for t in &mut blatt.teile {
        let luecke = matches!(&t.was, Was::Oeffnung { typ: Typ::Luecke, wand, .. } if neu.waende.contains_key(wand));
        if let Some(k) = fertig.remove(&t.nr) {
            zahl.0 += 1;
            zahl.1 += usize::from(t.geprueft.is_none());
            t.stand = Stand::Uebernommen(k);
        } else if luecke && t.stand == Stand::Angenommen {
            t.stand = Stand::Uebernommen(Vec::new());
        }
    }
    b.papierplaene.pruefe()?;
    b.sync(&d);
    crate::modellkern::BuildingModel::new(&d, &b)?;

    if !neu.oeffnungen.is_empty() {
        hinweise.push("Höhen und Brüstungen der Öffnungen sind Vorgaben und nicht aus dem Plan".into());
    }
    if neues_geschoss {
        hinweise.push("Der Deckenaufbau ist eine Vorgabe".into());
    }
    if zahl.1 > 0 {
        hinweise.push(format!("{} noch unbestätigt", anzahl(zahl.1, "Teil ist", "Teile sind")));
    }
    let text = format!(
        "„{}“ übernommen · {} · {}",
        akte.name,
        anzahl(neu.waende.len(), "Wand", "Wände"),
        anzahl(neu.oeffnungen.len(), "Öffnung", "Öffnungen")
    );
    Ok(Folge { doc: d, book: Box::new(b), text, hinweise, ziel: Some(ix) })
}
