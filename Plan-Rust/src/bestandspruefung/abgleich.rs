//! Abgleich der Kandidaten mit den Messungen.
use super::{
    bauteilscan,
    kandidat::{Offen, Scan, Scans},
    rangfolge::luecken,
    *,
};
use crate::{
    aufmass::belege::auskunft::{auskunft, gemessen, Auskunft, Messung},
    bestand::{Seite, Wandbefund},
    folgen::checksum,
};

/// Rechenrest beim Vergleich von Millimetern, wie bei den Bauteilquellen.
pub(super) const REST: f64 = 0.0005;
/// Messpunkte beider Wandseiten gelten bis zu diesem Abstand als Paar.
const PAAR: f64 = 0.010;

/// Zwischenergebnis für ein Merkmal, noch ohne Bauteilbezug.
pub(super) struct Urteil {
    pub stand: Stand,
    pub ziel: Option<f64>,
    pub grund: String,
    pub belege: Vec<String>,
}

pub(super) fn bericht(d: &Doc, b: &Book, scans: &Scans, bauteile: &[u32]) -> R<Bericht> {
    let kandidaten = kandidaten(d, b, scans, bauteile)?;
    let mut vorschlaege = Vec::new();
    for (&id, merkmale) in &kandidaten {
        let doc = b.plan(d, id);
        let Some(item) = find(doc, id) else {
            continue;
        };
        let scan = scans.teile.get(&id);
        for &m in merkmale {
            let Some(a) = m.mass().and_then(|mass| auskunft(d, b, id, mass)) else {
                continue;
            };
            let u = urteilen(&a, m, scan, b.bestand.befund(id));
            let schritt = schritt(&u, item, m, doc);
            // Die Laibungstiefen hängen an der Wandstärke, nicht am eigenen Maß.
            if m == Merkmal::Wandstaerke {
                for o in doc.items.iter().filter(|o| oeffnung_in(o, id)) {
                    vorschlaege.push(laibung(b, item, o, &a, &u)?);
                }
            }
            vorschlaege.push(fertig(
                b,
                item,
                Stelle::neu(id, m),
                Some(a.plan_mm),
                u,
                schritt,
                None,
            )?);
        }
        for o in scan.into_iter().flat_map(|s| &s.offen) {
            vorschlaege.push(einordnen(b, doc, item, scan, o)?);
        }
    }
    vorschlaege.extend(bauteilscan::vorschlaege(b)?);
    vorschlaege.sort_by(|a, b| a.stelle.cmp(&b.stelle));
    let marken: Vec<_> = vorschlaege.iter().map(|v| (&v.stelle, &v.marke)).collect();
    let stand = checksum(&marken)?;
    Ok(Bericht {
        stand,
        luecken: luecken(d, b, &vorschlaege),
        vorschlaege,
        hinweise: scans.hinweise.clone(),
    })
}

fn oeffnung_in(o: &Item, wand: u32) -> bool {
    o.kind.is_opening() && o.host == wand
}

/// Scan, Wandbefund und ausdrücklich genannte Bauteile werden vollständig
/// geprüft. Liegt nur eine Messung vor, zählt nur das gemessene Merkmal.
fn kandidaten(
    d: &Doc,
    b: &Book,
    scans: &Scans,
    bauteile: &[u32],
) -> R<BTreeMap<u32, BTreeSet<Merkmal>>> {
    let art = |id: u32| find(b.plan(d, id), id).map(|i| i.kind);
    for &id in bauteile {
        if art(id).is_none_or(|k| Merkmal::an(k).is_empty()) {
            return Err(format!(
                "Bauteil #{id} ist keine Wand, kein Fenster und keine Tür."
            ));
        }
    }
    let mut out: BTreeMap<u32, BTreeSet<Merkmal>> = BTreeMap::new();
    let voll = scans
        .teile
        .keys()
        .chain(b.bestand.waende.keys())
        .chain(bauteile);
    for &id in voll {
        if let Some(k) = art(id) {
            out.entry(id).or_default().extend(Merkmal::an(k));
        }
    }
    for (id, mass) in gemessen(b) {
        if let Some(m) = art(id).and_then(|k| Merkmal::aus_mass(mass, k)) {
            out.entry(id).or_default().insert(m);
        }
    }
    Ok(out)
}

fn trifft(plan: f64, m: &Messung) -> bool {
    (plan - m.mm).abs() <= m.sigma_mm + REST
}
fn messwert(m: &Messung) -> String {
    format!("{} ± {} mm", zahl(m.mm), zahl(m.sigma_mm))
}

fn urteilen(a: &Auskunft, m: Merkmal, scan: Option<&Scan>, befund: Option<&Wandbefund>) -> Urteil {
    let plan = zahl(a.plan_mm);
    let gueltig: Vec<&Messung> = a.messungen.iter().filter(|x| x.lage_gleich).collect();
    let mut belege: Vec<String> = a
        .messungen
        .iter()
        .map(|x| {
            let alt = if x.lage_gleich {
                ""
            } else {
                " · frühere Lage"
            };
            format!("{} · {}{alt}", x.quelle, messwert(x))
        })
        .collect();
    let uneins = gueltig.iter().enumerate().find_map(|(i, x)| {
        gueltig[i + 1..]
            .iter()
            .find(|y| (x.mm - y.mm).abs() > x.sigma_mm + y.sigma_mm + REST)
            .map(|y| (*x, *y))
    });
    let (stand, ziel, mut grund) = if let Some((x, y)) = uneins {
        (
            Stand::Widerspruch,
            None,
            format!(
                "Zwei Messungen passen nicht zusammen: {} und {}. Im Plan stehen {plan} mm.",
                messwert(x),
                messwert(y)
            ),
        )
    } else if let Some(x) = gueltig.iter().find(|x| !trifft(a.plan_mm, x)) {
        (
            Stand::Widerspruch,
            Some(x.mm),
            format!(
                "Im Plan stehen {plan} mm, gemessen sind {}. Die Abweichung ist größer als die Messunsicherheit.",
                messwert(x)
            ),
        )
    } else if let Some(x) = gueltig.iter().find(|x| x.unabhaengig) {
        (
            Stand::Belegt,
            Some(a.plan_mm),
            format!("Planwert {plan} mm durch Messung {} gestützt.", messwert(x)),
        )
    } else if let Some(x) = gueltig.first() {
        (
            Stand::Gestuetzt,
            Some(a.plan_mm),
            format!(
                "Der Planwert {plan} mm folgt der Messung {}. Eine unabhängige Kontrolle fehlt.",
                messwert(x)
            ),
        )
    } else if let Some(x) = a.messungen.first() {
        (
            Stand::Veraltet,
            None,
            format!(
                "Die Messung {} gehört zu einer früheren Lage des Bauteils oder ihre Messpunkte sind nicht mehr gesichert.",
                messwert(x)
            ),
        )
    } else {
        if let Some(s) = scan {
            belege.push(s.quelle.clone());
        }
        aus_scan(a.plan_mm, m, scan)
    };
    if stand.ungeklaert() {
        if let Some(t) = &a.aussage {
            grund.push_str(&format!(" Die Aussage „{t}“ ersetzt keine Messung."));
        }
        if m == Merkmal::Wandstaerke {
            if let Some((min, max)) = befund.and_then(beidseitig) {
                grund.push_str(&format!(
                    " Messpunkte beider Wandseiten ergeben {} bis {} mm, allerdings ohne angegebene Messunsicherheit.",
                    zahl(min.round()),
                    zahl(max.round())
                ));
            }
        }
    }
    Urteil {
        stand,
        ziel,
        grund,
        belege,
    }
}

/// Ohne Handmessung zählt, was der Scan hergibt.
fn aus_scan(plan_mm: f64, m: Merkmal, scan: Option<&Scan>) -> (Stand, Option<f64>, String) {
    let plan = zahl(plan_mm);
    let offen = |grund: String| (Stand::Angenommen, None, grund);
    let Some(s) = scan else {
        return offen(format!("Für {plan} mm im Plan liegt keine Messung vor."));
    };
    if m == Merkmal::Wandstaerke {
        let mut t = format!(
            "{plan} mm sind eine Annahme. Der Scan zeigt nur eine Wandseite und belegt keine Wandstärke."
        );
        if let Some(alt) = s.dicke.filter(|x| (x - plan_mm).abs() > REST) {
            t.push_str(&format!(
                " Bei der Übernahme waren {} mm angesetzt.",
                zahl(alt)
            ));
        }
        return offen(t);
    }
    // Die Achslänge steht nicht im Scan. Sie entsteht aus der Innenkante und
    // den angesetzten Wandstärken der Nachbarwände.
    let (wert, was) = if m == Merkmal::Laenge {
        (
            s.laenge,
            "Die Achslänge kommt aus der gemessenen Innenkante und den angesetzten Stärken der Nachbarwände.",
        )
    } else {
        (
            s.werte.get(&m).copied(),
            "Der Planwert entspricht dem Scan auf den Millimeter.",
        )
    };
    match wert {
        None => offen(format!(
            "Für {plan} mm im Plan gibt der Scan kein Maß her."
        )),
        Some(w) if (w - plan_mm).abs() <= 0.5 => (
            Stand::Gestuetzt,
            Some(plan_mm),
            format!("{was} Eine unabhängige Kontrolle fehlt."),
        ),
        Some(w) => offen(format!(
            "Im Plan stehen {plan} mm, aus dem Scan stammen {} mm. Für die Änderung fehlt ein Messbeleg.",
            zahl(w)
        )),
    }
}

/// Kleinste und größte Wandstärke aus Messpunkten, die sich auf beiden Seiten
/// gegenüberliegen. Mindestens zwei Paare.
fn beidseitig(b: &Wandbefund) -> Option<(f64, f64)> {
    let seite = |s: Seite| b.messpunkte.iter().filter(move |p| p.seite == s);
    let dicken: Vec<f64> = seite(Seite::Links)
        .flat_map(|l| {
            seite(Seite::Rechts)
                .filter(move |r| {
                    (l.station - r.station).abs() <= PAAR && (l.hoehe - r.hoehe).abs() <= PAAR
                })
                .map(move |r| (l.lage - r.lage) * 1000.)
        })
        .collect();
    (dicken.len() >= 2).then(|| {
        dicken
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), &v| {
                (a.min(v), z.max(v))
            })
    })
}

fn schritt(u: &Urteil, item: &Item, m: Merkmal, doc: &Doc) -> String {
    let ort = bauteil(item);
    let was = m.name();
    let an_laibung = || {
        doc.items
            .iter()
            .find(|o| m == Merkmal::Wandstaerke && oeffnung_in(o, item.id))
            .map_or_else(String::new, |o| {
                format!(" Zugänglich ist sie an der Laibung von {}.", bauteil(o))
            })
    };
    match (u.stand, u.ziel) {
        (Stand::Belegt, _) => "Kein weiterer Schritt nötig.".into(),
        (Stand::Gestuetzt, _) => format!("{was} an {ort} bei Gelegenheit unabhängig nachmessen."),
        (Stand::Widerspruch, Some(z)) => format!(
            "{} mm für {was} an {ort} prüfen. Danach den Planwert anpassen oder die Messung verwerfen.",
            zahl(z)
        ),
        (Stand::Widerspruch, None) => format!(
            "{was} an {ort} erneut messen und die falsche Messung verwerfen."
        ),
        (Stand::Veraltet, _) => format!("{was} an {ort} in der heutigen Lage neu messen."),
        _ => format!("{was} an {ort} vor Ort messen.{}", an_laibung()),
    }
}

fn laibung(b: &Book, wand: &Item, o: &Item, a: &Auskunft, u: &Urteil) -> R<Vorschlag> {
    let schritt = if u.stand.ungeklaert() {
        format!("Klärt sich mit der Wandstärke von {}.", bauteil(wand))
    } else {
        "Folgt der Wandstärke, kein eigener Schritt nötig.".into()
    };
    let folge = Urteil {
        stand: u.stand,
        ziel: u.ziel,
        grund: format!("Folgt aus {}. {}", bauteil(wand), u.grund),
        belege: u.belege.clone(),
    };
    fertig(
        b,
        o,
        Stelle::neu(o.id, Merkmal::Laibungstiefe),
        Some(a.plan_mm),
        folge,
        schritt,
        Some(Stelle::neu(wand.id, Merkmal::Wandstaerke)),
    )
}

fn einordnen(b: &Book, doc: &Doc, wand: &Item, scan: Option<&Scan>, o: &Offen) -> R<Vorschlag> {
    let lage = format!(
        "{} × {} mm, {} mm ab Wandanfang, Unterkante {} mm",
        zahl(o.breite),
        zahl(o.hoehe),
        zahl(o.start),
        zahl(o.bruestung)
    );
    // Inzwischen von Hand eingezeichnet: Die Öffnung liegt über der Lücke.
    let gezeichnet = o.mitte.and_then(|p| {
        let l = wand.a.dist(wand.b);
        let achse = (wand.b - wand.a) * (1. / l.max(1e-9));
        let station = |q: crate::kern::Pt| {
            let v = q - wand.a;
            v.x * achse.x + v.y * achse.y
        };
        doc.items
            .iter()
            .filter(|x| oeffnung_in(x, wand.id))
            .find(|x| {
                let (s, e) = (station(x.a), station(x.b));
                (s.min(e)..=s.max(e)).contains(&station(p))
            })
    });
    let (stand, grund, schritt) = match gezeichnet {
        Some(x) => (
            Stand::Gestuetzt,
            format!("Im Modell als {} geführt. Lücke im Scan: {lage}.", bauteil(x)),
            format!("Maße von {} bei Gelegenheit nachmessen.", bauteil(x)),
        ),
        None => (
            Stand::Unklar,
            format!("Die Lücke ist {}. {lage}.", o.klasse.text()),
            format!(
                "Lücke {} an {} vor Ort ansehen und als Fenster, Tür oder geschlossene Wand eintragen.",
                o.nummer,
                bauteil(wand)
            ),
        ),
    };
    let u = Urteil {
        stand,
        ziel: None,
        grund,
        belege: scan.map(|s| s.quelle.clone()).into_iter().collect(),
    };
    let stelle = Stelle {
        nummer: Some(o.nummer.clone()),
        ..Stelle::neu(wand.id, Merkmal::Einordnung)
    };
    fertig(b, wand, stelle, None, u, schritt, None)
}

fn fertig(
    b: &Book,
    item: &Item,
    stelle: Stelle,
    plan_mm: Option<f64>,
    u: Urteil,
    schritt: String,
    folgt_aus: Option<Stelle>,
) -> R<Vorschlag> {
    let mut v = Vorschlag {
        stelle,
        kennung: b.identity.key(&format!("item/{}", item.id)),
        bauteil: bauteil(item),
        geschoss: b.level_name(b.level(item.id)),
        stand: u.stand,
        plan_mm,
        ziel_mm: u.ziel,
        grund: u.grund,
        schritt,
        belege: u.belege,
        folgt_aus,
        marke: String::new(),
    };
    v.marke = checksum(&v)?;
    Ok(v)
}
