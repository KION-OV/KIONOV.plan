//! Platz für Tore und in der Wand laufende Schiebetüren. Vorhandene Maße
//! kommen aus dem Modell: Rauminnenkante, Unterkante der Rohdecke oder der
//! abgehängten Decke, Wandlänge und Nachbaröffnungen. Der Bedarf steht mit
//! seiner Quelle an der Tür. Ein Hinweis nennt immer das vorhandene Maß, das
//! gebrauchte Maß und eine Abhilfe.
use super::{besonders, raumbedarf, Raumbedarf};
use crate::ausbau::geometrie as bau;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::oeffnung::{anschlag, kennung, masse, Ausstattung, Fluegelart, Lage, Richtung, Seite};

/// Abweichungen darunter entstehen nur aus Rundung.
const TOLERANZ: f64 = 0.0005;

/// Vorhandenes und gebrauchtes Maß in m. `None` bleibt offen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mass {
    pub name: &'static str,
    pub vorhanden: Option<f64>,
    pub gebraucht: f64,
}
impl Mass {
    pub fn fehlt(&self) -> Option<f64> {
        self.vorhanden.map(|v| self.gebraucht - v).filter(|f| *f > TOLERANZ)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Befund {
    pub masse: Vec<Mass>,
    /// Verständliche Hinweise, der wichtigste zuerst.
    pub hinweise: Vec<String>,
    /// Warum ein Teil nicht geprüft ist.
    pub offen: Option<String>,
}
impl Befund {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn mass(&self, name: &str) -> &Mass {
        self.masse.iter().find(|m| m.name == name).expect("Maß")
    }
}

/// Länge in Worten: unter einem Meter in Zentimetern.
pub(crate) fn laenge(v: f64) -> String {
    if v.abs() < 0.9995 {
        let cm = format!("{:.1}", v * 100.).replace('.', ",");
        return format!("{} cm", cm.strip_suffix(",0").unwrap_or(&cm));
    }
    format!("{v:.2} m").replace('.', ",")
}

fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Strecke auf den Bereich `[lo, hi]` der Koordinate `k` gekürzt.
fn kuerzen(p: [f64; 2], q: [f64; 2], k: usize, [lo, hi]: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    let d = q[k] - p[k];
    if d.abs() < 1e-12 {
        return (lo..=hi).contains(&p[k]).then_some((p, q));
    }
    let (s, e) = ((lo - p[k]) / d, (hi - p[k]) / d);
    let (s, e) = (s.min(e).max(0.), s.max(e).min(1.));
    let bei = |f: f64| [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
    (e - s > 1e-12).then(|| (bei(s), bei(e)))
}

/// Tiefe des Einlaufs ab Wandfläche.
pub(crate) fn einlauf(art: Fluegelart, item: &Item, r: &Raumbedarf) -> f64 {
    if art == Fluegelart::Roll {
        r.tiefe
    } else {
        item.height + r.tiefe
    }
}

/// Prüft den Platz an einer Tür. `None`, wenn ihre Flügelart keinen
/// besonderen Platz braucht.
pub(crate) fn pruefe(doc: &Doc, book: &Book, id: u32) -> Option<Befund> {
    let a = book.oeffnungen.zu(id)?;
    let art = besonders(a).filter(|f| raumbedarf(*f).is_some())?;
    let plan = book.plan(doc, id);
    let item = plan.items.iter().find(|i| i.id == id)?;
    let wand = plan.items.iter().find(|w| w.id == item.host && w.kind == Kind::Wall)?;
    let Some(r) = &a.tuer.raumbedarf else {
        return Some(Befund {
            offen: Some("Der Raumbedarf ist offen. Maße aus den Unterlagen des Herstellers eintragen.".into()),
            ..Befund::default()
        });
    };
    if art == Fluegelart::Tasche {
        return Some(tasche(plan, item, wand, a, r));
    }
    Some(tor(doc, book, plan, item, wand, a, art, r))
}

#[allow(clippy::too_many_arguments)]
fn tor(doc: &Doc, book: &Book, plan: &Doc, item: &Item, wand: &Item, a: &Ausstattung, art: Fluegelart, r: &Raumbedarf) -> Befund {
    let wer = format!("{} {}", art.titel(), kennung(item));
    let lage = Lage::neu(item, wand, a.aussen);
    let auf = if anschlag(item, wand, a).1 == Richtung::Aussen { 1. } else { -1. };
    let n = lage.aussen * auf;
    let b = item.a.dist(item.b) / 2.;
    let gebraucht = einlauf(art, item, r);
    // Koordinaten: x nach rechts von innen gesehen, t ab der Wandfläche in den Raum.
    let lokal = |p: Pt| [skalar(p - lage.mitte, lage.rechts), skalar(p - lage.mitte, n) - lage.dicke / 2.];
    let ix = book.level(item.id);
    let h = bau::hoehen(doc, book, ix);
    let lagen = bau::ebene(doc, book, ix);
    let decke = [-b, 0., b]
        .iter()
        .map(|x| lage.mitte + lage.rechts * (x * 0.9) + n * (lage.dicke / 2. + 0.05))
        .map(|p| bau::raumhoehe(&lagen, h, p).ukfd)
        .fold(f64::INFINITY, f64::min);
    let sturz = decke - h.ffb - item.sill - item.height;
    let mut f = Befund::default();
    f.masse.push(Mass { name: "Über dem Sturz", vorhanden: Some(sturz), gebraucht: r.sturz });
    if let Some(fehlt) = f.masse[0].fehlt() {
        let hoch = item.height + sturz - r.sturz;
        let anders = match art {
            Fluegelart::Sektional => "einen Beschlag für niedrigen Sturz mit seinem Maß eintragen",
            Fluegelart::Roll => "ein Sektionaltor wählen",
            _ => "ein Tor mit weniger Platzbedarf wählen",
        };
        let hilfe = if hoch > 1. {
            format!("Öffnung auf höchstens {} Höhe verkleinern oder {anders}", laenge(hoch))
        } else {
            anders.into()
        };
        f.hinweise.push(format!(
            "{wer}: Über dem Sturz fehlen {}. Vorhanden sind {}, gebraucht werden {}. Das hilft: {hilfe}.",
            laenge(fehlt),
            laenge(sturz.max(0.)),
            laenge(r.sturz)
        ));
    }
    let innen = lage.mitte + n * (lage.dicke / 2. + 0.3);
    let Some(raum) = bau::raum(plan, innen) else {
        f.masse.push(Mass { name: "Links", vorhanden: None, gebraucht: r.seite });
        f.masse.push(Mass { name: "Rechts", vorhanden: None, gebraucht: r.seite });
        f.masse.push(Mass { name: "Tiefe", vorhanden: None, gebraucht });
        f.offen = Some("Auf der Laufseite ist kein geschlossener Raum. Seitenraum und Tiefe sind nicht geprüft.".into());
        return f;
    };
    let kanten: Vec<_> = raum.kanten.iter().map(|k| (lokal(k.a), lokal(k.b))).collect();
    // Tiefe: nächste Kante vor der Öffnung.
    let tiefe = kanten
        .iter()
        .filter_map(|(p, q)| kuerzen(*p, *q, 0, [-b + 1e-6, b - 1e-6]))
        .map(|(p, q)| p[1].min(q[1]))
        .filter(|t| *t > 1e-4)
        .fold(f64::INFINITY, f64::min);
    let bis = gebraucht.min(tiefe - 1e-4);
    // Seite: engste Stelle neben der Öffnung über die Länge des Einlaufs.
    let mut seiten = [f64::INFINITY; 2];
    for (p, q) in kanten.iter().filter_map(|(p, q)| kuerzen(*p, *q, 1, [1e-4, bis.max(2e-4)])) {
        if p[0].max(q[0]) <= -b + 1e-6 {
            seiten[0] = seiten[0].min(-b - p[0].max(q[0]));
        } else if p[0].min(q[0]) >= b - 1e-6 {
            seiten[1] = seiten[1].min(p[0].min(q[0]) - b);
        }
    }
    let endlich = |v: f64| v.is_finite().then_some(v);
    for (k, name) in [(0, "Links"), (1, "Rechts")] {
        f.masse.push(Mass { name, vorhanden: endlich(seiten[k]), gebraucht: r.seite });
    }
    f.masse.push(Mass { name: "Tiefe", vorhanden: endlich(tiefe), gebraucht });
    let fehlt = [f.masse[1].fehlt(), f.masse[2].fehlt()];
    let verschieben = seiten.iter().sum::<f64>() >= 2. * r.seite - TOLERANZ;
    if fehlt.iter().any(Option::is_some) {
        let wo = match fehlt {
            [Some(_), Some(_)] => "Links und rechts",
            [Some(_), None] => "Links",
            _ => "Rechts",
        };
        let eng = seiten[0].min(seiten[1]).max(0.);
        let hilfe = if verschieben { "Tor zur anderen Seite verschieben" } else { "Öffnung schmaler wählen" };
        f.hinweise.push(format!(
            "{wer}: {wo} neben der Öffnung fehlen {}. Vorhanden sind {}, gebraucht werden {} je Seite. Das hilft: {hilfe}.",
            laenge(r.seite - eng),
            laenge(eng),
            laenge(r.seite)
        ));
    }
    if let Some(x) = f.masse[3].fehlt() {
        let hilfe = if art == Fluegelart::Roll { "Raum vertiefen oder ein anderes Tor wählen" } else { "ein Rolltor wählen oder den Raum vertiefen" };
        f.hinweise.push(format!(
            "{wer}: Für den Einlauf unter der Decke fehlen {}. Vorhanden sind {}, gebraucht werden {}. Das hilft: {hilfe}.",
            laenge(x),
            laenge(tiefe),
            laenge(gebraucht)
        ));
    }
    f
}

/// Freie Wandlänge neben der Öffnung in Richtung `vorwaerts` und die Öffnung,
/// die sie begrenzt.
fn wandfrei(plan: &Doc, item: &Item, wand: &Item, vorwaerts: bool) -> (f64, Option<String>) {
    let l = wand.a.dist(wand.b).max(1e-12);
    let u = (wand.b - wand.a) * (1. / l);
    let bereich = |o: &Item| {
        let (x, y) = (skalar(o.a - wand.a, u), skalar(o.b - wand.a, u));
        [x.min(y), x.max(y)]
    };
    let ich = bereich(item);
    let mut frei = if vorwaerts { l - ich[1] } else { ich[0] };
    let mut grund = None;
    for o in plan.items.iter().filter(|o| o.host == wand.id && o.id != item.id && o.kind.is_opening()) {
        // Eine Öffnung über der Tür stört die Tasche nicht.
        if o.sill >= item.sill + item.height {
            continue;
        }
        let x = bereich(o);
        let platz = if vorwaerts { x[0] - ich[1] } else { ich[0] - x[1] };
        if platz > -1e-9 && platz < frei {
            frei = platz;
            grund = Some(kennung(o));
        }
    }
    (frei.max(0.), grund)
}

fn tasche(plan: &Doc, item: &Item, wand: &Item, a: &Ausstattung, r: &Raumbedarf) -> Befund {
    let wer = format!("Schiebetür {}", kennung(item));
    let lage = Lage::neu(item, wand, a.aussen);
    let gleich = skalar(lage.rechts, wand.b - wand.a) > 0.;
    let m = masse(item, a);
    let mut f = Befund::default();
    for (k, fl) in a.fluegel.iter().enumerate().filter(|(_, f)| f.art == Fluegelart::Tasche) {
        let vor = (fl.band == Seite::Rechts) == gleich;
        let gebraucht = m.fluegel[k].1 + r.seite;
        let (frei, grund) = wandfrei(plan, item, wand, vor);
        let mass = Mass { name: "Tasche", vorhanden: Some(frei), gebraucht };
        if let Some(fehlt) = mass.fehlt() {
            let hilfe = if a.fluegel.len() == 1 && wandfrei(plan, item, wand, !vor).0 + TOLERANZ >= gebraucht {
                "Flügel zur anderen Seite laufen lassen"
            } else {
                "Öffnung verschieben oder eine Schiebetür vor der Wand wählen"
            };
            let grund = grund.map_or_else(|| "bis zum Wandende".into(), |g| format!("bis {g}"));
            f.hinweise.push(format!(
                "{wer}: Neben der Öffnung fehlen {} Wand für den offenen Flügel. Vorhanden sind {} {grund}, gebraucht werden {}. Das hilft: {hilfe}.",
                laenge(fehlt),
                laenge(frei),
                laenge(gebraucht)
            ));
        }
        f.masse.push(mass);
    }
    let dicke = Mass { name: "Wanddicke", vorhanden: Some(wand.thick), gebraucht: r.tiefe };
    if dicke.fehlt().is_some() {
        f.hinweise.push(format!(
            "{wer}: Wand {} ist mit {} zu dünn. Gebraucht werden {}. Das hilft: dickere Wand oder eine Schiebetür vor der Wand wählen.",
            wand.id,
            laenge(wand.thick),
            laenge(r.tiefe)
        ));
    }
    f.masse.push(dicke);
    f
}
