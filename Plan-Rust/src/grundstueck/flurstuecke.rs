//! LAND-03 · Flurstücke verbinden, teilen und Grenzpunkte versetzen.
//!
//! Das Kataster bleibt, wie es eingelesen wurde. Gespeichert werden nur die
//! Eingriffe. Der Entwurf entsteht daraus jedes Mal neu, deshalb liefert das
//! Trennen genau die amtlichen Punkte zurück und nicht eine Nachbildung.
use super::pruefung::{bezugspunkt, form, m, rahmen, schnitt};
use super::*;
use i_overlay::{core::fill_rule::FillRule, float::slice::FloatSlice};

/// Zwei Punkte gelten als derselbe Grenzpunkt.
pub(super) const GLEICH: f64 = 1e-3;
/// Rundung der Flächenrechnung.
const RUND: f64 = 1e-5;
/// Suchweite für klaffende Grenzpunkte. Keine amtliche Toleranz.
const SUCHE: f64 = 0.1;
const MAX_EINGRIFFE: usize = 64;

/// Ein Entwurfsschritt auf dem Kataster, in Gitterkoordinaten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Eingriff {
    Verbinden { parzellen: Vec<String>, kennung: String },
    /// Die erste Kennung bekommt der westliche Teil, bei gleicher Lage der
    /// südliche.
    Teilen { parzelle: String, linie: Vec<XY>, kennungen: [String; 2] },
    /// Versetzt den Grenzpunkt in allen Flurstücken, die ihn berühren.
    Grenzpunkt { von: XY, nach: XY },
}

/// Fläche laut Grundbuch oder Vermessung zum Vergleich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Flaechenangabe {
    pub flurstueck: String,
    pub m2: f64,
    pub quelle: String,
    pub stand: String,
    /// Zulässige Abweichung laut Quelle. Ohne Angabe bleibt der Vergleich
    /// ohne Urteil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toleranz_m2: Option<f64>,
}

/// Fachoperationen für Hand und Agent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Vorgang {
    Eingriff(Eingriff),
    /// Nimmt die Verbindung mit dieser Kennung zurück.
    Trennen { kennung: String },
    /// Hebt einen Entwurfsschritt auf, gezählt ab 1.
    Aufheben { nummer: usize },
    Flaeche(Flaechenangabe),
    FlaecheEntfernen { flurstueck: String },
}

/// Flurstück im aktuellen Stand aus Kataster und Entwurf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Parzelle {
    pub flurstueck: Flurstueck,
    pub entwurf: bool,
    /// Amtliche Flurstücke, aus denen der Entwurf entstanden ist.
    pub herkunft: Vec<String>,
}

pub(super) fn weg(a: XY, b: XY) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// Abstand zur Strecke und Lage des Lotfußpunkts zwischen 0 und 1.
pub(super) fn lot(p: XY, a: XY, b: XY) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0. { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0., 1.) } else { 0. };
    ((p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1]), t)
}
pub(super) fn kanten(r: &[XY]) -> impl Iterator<Item = (XY, XY)> + '_ {
    (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))
}
impl Flurstueck {
    pub(super) fn ringe(&self) -> impl Iterator<Item = &Vec<XY>> {
        std::iter::once(&self.aussen).chain(self.innen.iter())
    }
}

/// Setzt die Punkte der Quelle wieder ein. Die Flächenrechnung lässt Punkte
/// auf geraden Strecken weg und rundet, ein Grenzpunkt darf beides nicht.
fn nachziehen(ring: &[XY], quelle: &[XY]) -> Vec<XY> {
    let ecken: Vec<XY> = ring
        .iter()
        .map(|&p| {
            quelle
                .iter()
                .copied()
                .filter(|&q| weg(p, q) <= RUND)
                .min_by(|&a, &b| weg(p, a).total_cmp(&weg(p, b)))
                .unwrap_or(p)
        })
        .collect();
    let mut out: Vec<XY> = Vec::new();
    for (a, b) in kanten(&ecken) {
        out.push(a);
        let mut dazwischen: Vec<(f64, XY)> = quelle
            .iter()
            .filter(|&&q| weg(q, a) > RUND && weg(q, b) > RUND)
            .filter_map(|&q| {
                let (d, t) = lot(q, a, b);
                (d <= RUND && t > 0. && t < 1.).then_some((t, q))
            })
            .collect();
        dazwischen.sort_by(|x, y| x.0.total_cmp(&y.0));
        dazwischen.dedup_by(|x, y| weg(x.1, y.1) <= RUND);
        out.extend(dazwischen.into_iter().map(|x| x.1));
    }
    out
}
fn aus_form(kennung: &str, form: &[Vec<XY>], quelle: &[XY]) -> R<Flurstueck> {
    let mut ringe = form.iter().map(|r| nachziehen(r, quelle));
    Ok(Flurstueck {
        kennung: kennung.into(),
        aussen: ringe.next().ok_or("Flurstück ohne Grenze.")?,
        innen: ringe.collect(),
    })
}
/// Länge der gemeinsamen Grenze zweier Flurstücke.
fn gemeinsam(a: &Flurstueck, b: &Flurstueck) -> f64 {
    let mut l = 0.;
    for (p, q) in a.ringe().flat_map(|r| kanten(r)) {
        for (u, v) in b.ringe().flat_map(|r| kanten(r)) {
            let d = weg(p, q);
            if d < GLEICH {
                continue;
            }
            // Abstand und Lage von u und v auf der Geraden durch p und q.
            let auf = |x: XY| {
                let (dx, dy) = ((q[0] - p[0]) / d, (q[1] - p[1]) / d);
                let (ex, ey) = (x[0] - p[0], x[1] - p[1]);
                ((ex * dy - ey * dx).abs(), ex * dx + ey * dy)
            };
            let ((du, su), (dv, sv)) = (auf(u), auf(v));
            if du <= GLEICH && dv <= GLEICH {
                l += (su.max(sv).min(d) - su.min(sv).max(0.)).max(0.);
            }
        }
    }
    l
}
fn schwerpunkt(r: &[XY]) -> XY {
    let o = r[0];
    let (mut f, mut x, mut y) = (0., 0., 0.);
    for (a, b) in kanten(r) {
        let (a, b) = ([a[0] - o[0], a[1] - o[1]], [b[0] - o[0], b[1] - o[1]]);
        let k = a[0] * b[1] - b[0] * a[1];
        f += k;
        x += k * (a[0] + b[0]);
        y += k * (a[1] + b[1]);
    }
    [o[0] + x / (3. * f), o[1] + y / (3. * f)]
}

pub(crate) fn finden<'a>(stand: &'a [Parzelle], k: &str) -> Option<&'a Parzelle> {
    stand.iter().find(|p| p.flurstueck.kennung == k)
}
fn stelle(stand: &[Parzelle], k: &str) -> R<usize> {
    stand
        .iter()
        .position(|p| p.flurstueck.kennung == k)
        .ok_or_else(|| format!("Flurstück {k} ist im aktuellen Stand nicht vorhanden."))
}

impl Eingriff {
    pub(crate) fn titel(&self) -> String {
        match self {
            Self::Verbinden { parzellen, kennung } => format!("{} zu {kennung} verbinden", parzellen.join(" und ")),
            Self::Teilen { parzelle, kennungen: [a, b], .. } => format!("{parzelle} in {a} und {b} teilen"),
            Self::Grenzpunkt { von, nach } => format!("Grenzpunkt um {} m versetzen", de(weg(*von, *nach), 3)),
        }
    }
    fn rechnen(&self, k: &Kataster, stand: &mut Vec<Parzelle>) -> R<()> {
        // Eine Entwurfskennung darf nie mit einer amtlichen verwechselt werden.
        let frei = |stand: &[Parzelle], n: &str| -> R<()> {
            if n.is_empty() || n != sauber(n, 80) {
                return Err("Für den Entwurf eine Kennung mit höchstens 80 Zeichen angeben.".into());
            }
            if k.finden(n).is_some() || finden(stand, n).is_some() {
                return Err(format!("Die Kennung {n} ist bereits vergeben."));
            }
            Ok(())
        };
        match self {
            Self::Verbinden { parzellen, kennung } => {
                frei(stand, kennung)?;
                verbinden(k.bezug, stand, parzellen, kennung)
            }
            Self::Teilen { parzelle, linie, kennungen } => {
                for n in kennungen {
                    frei(stand, n)?;
                }
                if kennungen[0] == kennungen[1] {
                    return Err("Die beiden Teile brauchen verschiedene Kennungen.".into());
                }
                teilen(k.bezug, stand, parzelle, linie, kennungen)
            }
            Self::Grenzpunkt { von, nach } => versetzen(k.bezug, stand, *von, *nach),
        }
    }
}

fn verbinden(bezug: Bezug, stand: &mut Vec<Parzelle>, namen: &[String], kennung: &str) -> R<()> {
    if !(2..=MAX_AUSWAHL).contains(&namen.len()) || namen.iter().collect::<BTreeSet<_>>().len() != namen.len() {
        return Err(format!("Zum Verbinden 2 bis {MAX_AUSWAHL} verschiedene Flurstücke angeben."));
    }
    let orte = namen.iter().map(|n| stelle(stand, n)).collect::<R<Vec<_>>>()?;
    let teile: Vec<&Flurstueck> = orte.iter().map(|&i| &stand[i].flurstueck).collect();
    let o = bezugspunkt(&teile);
    for (i, a) in teile.iter().enumerate() {
        for b in &teile[i + 1..] {
            let x = schnitt(a, b, o);
            if x > 0.01 {
                return Err(format!("{} und {} überlappen um {} m². Zuerst die Grenze klären.", a.kennung, b.kennung, de(x, 2)));
            }
        }
    }
    let mut dabei = vec![false; teile.len()];
    dabei[0] = true;
    while let Some(i) = (0..teile.len()).find(|&i| !dabei[i] && (0..teile.len()).any(|j| dabei[j] && gemeinsam(teile[i], teile[j]) > 0.01)) {
        dabei[i] = true;
    }
    if let Some(i) = dabei.iter().position(|d| !d) {
        return Err(format!("{} hat keine gemeinsame Grenze mit den anderen Flurstücken. Ein gemeinsamer Punkt genügt nicht.", teile[i].kennung));
    }
    let form = pruefung::vereinigung(&teile);
    if form.len() != 1 {
        return Err("Die Flurstücke bilden keine zusammenhängende Fläche.".into());
    }
    let punkte: Vec<XY> = teile.iter().flat_map(|f| f.punkte()).copied().collect();
    let neu = aus_form(kennung, &form[0], &punkte)?;
    // Ein schmaler Innenring ist kein Loch, sondern eine klaffende Grenze.
    for r in &neu.innen {
        let umfang: f64 = kanten(r).map(|(a, b)| weg(a, b)).sum();
        let breite = 2. * einlesen::flaeche_signiert(r).abs() / umfang;
        if breite < SUCHE {
            return Err(format!("Zwischen den Flurstücken klafft die Grenze um rund {} cm. Zuerst die Grenzpunkte klären.", de(breite * 100., 1)));
        }
    }
    let summe: f64 = teile.iter().map(|f| f.flaeche()).sum();
    if (neu.flaeche() - summe).abs() > 0.01 {
        return Err(format!("Die verbundene Fläche weicht um {} m² von der Summe ab.", de(neu.flaeche() - summe, 2)));
    }
    neu.pruefen(bezug)?;
    let mut herkunft: Vec<String> = Vec::new();
    for h in orte.iter().flat_map(|&i| &stand[i].herkunft) {
        if !herkunft.contains(h) {
            herkunft.push(h.clone());
        }
    }
    let platz = orte.iter().min().copied().unwrap_or(0);
    stand.retain(|p| !namen.contains(&p.flurstueck.kennung));
    stand.insert(platz, Parzelle { flurstueck: neu, entwurf: true, herkunft });
    Ok(())
}

fn teilen(bezug: Bezug, stand: &mut Vec<Parzelle>, name: &str, linie: &[XY], kennungen: &[String; 2]) -> R<()> {
    let ort = stelle(stand, name)?;
    if !(2..=50).contains(&linie.len()) || !linie.iter().all(|&p| endlich(p) && bezug.plausibel(p)) || linie.windows(2).any(|w| weg(w[0], w[1]) < 0.01) {
        return Err("Für die Teilung eine Linie mit 2 bis 50 verschiedenen Punkten angeben.".into());
    }
    let alt = stand[ort].clone();
    let f = &alt.flurstueck;
    // Endet die Linie auf der Grenze, reicht sie 2 cm darüber hinaus.
    let mut l = linie.to_vec();
    let n = l.len();
    for (ende, innen) in [(0, 1), (n - 1, n - 2)] {
        let (p, q) = (l[ende], l[innen]);
        if f.ringe().flat_map(|r| kanten(r)).any(|(a, b)| lot(p, a, b).0 <= 0.01) {
            let d = weg(p, q);
            l[ende] = [p[0] + (p[0] - q[0]) / d * 0.02, p[1] + (p[1] - q[1]) / d * 0.02];
        }
    }
    let o = bezugspunkt(&[f]);
    let l: Vec<XY> = l.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect();
    let teile: Vec<Vec<Vec<XY>>> = form(f, o).slice_by_as::<i64>(&l, FillRule::EvenOdd);
    if teile.len() != 2 {
        return Err(format!("Die Linie muss {name} in genau zwei Teile schneiden. Sie ergibt {}.", if teile.len() < 2 { "keinen Schnitt".to_owned() } else { format!("{} Teile", teile.len()) }));
    }
    let mut teile = pruefung::zurueck(teile, o);
    teile.sort_by(|a, b| {
        let (a, b) = (schwerpunkt(&a[0]), schwerpunkt(&b[0]));
        let d = a[0] - b[0];
        if d.abs() > GLEICH { a[0].total_cmp(&b[0]) } else { a[1].total_cmp(&b[1]) }
    });
    let punkte: Vec<XY> = f.punkte().copied().chain(linie.iter().copied()).collect();
    let mut neu = Vec::new();
    for (form, kennung) in teile.iter().zip(kennungen) {
        let flurstueck = aus_form(kennung, form, &punkte)?;
        flurstueck.pruefen(bezug)?;
        neu.push(Parzelle { flurstueck, entwurf: true, herkunft: alt.herkunft.clone() });
    }
    let summe: f64 = neu.iter().map(|p| p.flurstueck.flaeche()).sum();
    if (summe - f.flaeche()).abs() > 0.01 {
        return Err(format!("Die Teilflächen weichen um {} m² vom Ganzen ab.", de(summe - f.flaeche(), 2)));
    }
    stand.splice(ort..=ort, neu);
    Ok(())
}

fn versetzen(bezug: Bezug, stand: &mut [Parzelle], von: XY, nach: XY) -> R<()> {
    if !endlich(von) || !endlich(nach) || weg(von, nach) < GLEICH {
        return Err("Der Grenzpunkt braucht eine neue Lage, mindestens 1 mm entfernt.".into());
    }
    let alt = stand.to_vec();
    let mut neu = Vec::new();
    for (i, p) in stand.iter_mut().enumerate() {
        let f = &mut p.flurstueck;
        let mut hier = false;
        for r in std::iter::once(&mut f.aussen).chain(f.innen.iter_mut()) {
            if let Some(k) = r.iter().position(|&q| weg(q, von) <= GLEICH) {
                r[k] = nach;
                hier = true;
            } else if let Some(k) = (0..r.len()).find(|&k| lot(von, r[k], r[(k + 1) % r.len()]).0 <= GLEICH) {
                // Auf der geraden Strecke des Nachbarn fehlt der Punkt noch.
                r.insert(k + 1, nach);
                hier = true;
            }
        }
        if hier {
            p.entwurf = true;
            f.pruefen(bezug)?;
            neu.push(i);
        }
    }
    if neu.is_empty() {
        return Err("Dort liegt kein Grenzpunkt.".into());
    }
    for &i in &neu {
        let f = &stand[i].flurstueck;
        let Some(ra) = rahmen(f.aussen.iter()) else { continue };
        for (j, q) in stand.iter().enumerate() {
            if i == j || rahmen(q.flurstueck.aussen.iter()).is_none_or(|rb| pruefung::abstand(ra, rb) > 0.) {
                continue;
            }
            let o = bezugspunkt(&[f]);
            let x = schnitt(f, &q.flurstueck, o);
            if x > 0.01 && x > schnitt(&alt[i].flurstueck, &alt[j].flurstueck, o) + 0.01 {
                return Err(format!("Mit dem versetzten Grenzpunkt überlappen {} und {} um {} m².", f.kennung, q.flurstueck.kennung, de(x, 2)));
            }
        }
    }
    Ok(())
}

pub(super) fn rechnen(k: &Kataster, schritte: &[Eingriff]) -> R<Vec<Parzelle>> {
    if schritte.len() > MAX_EINGRIFFE {
        return Err(format!("Höchstens {MAX_EINGRIFFE} Entwurfsschritte."));
    }
    let mut stand: Vec<Parzelle> = k
        .flurstuecke
        .iter()
        .map(|f| Parzelle { flurstueck: f.clone(), entwurf: false, herkunft: vec![f.kennung.clone()] })
        .collect();
    for (i, e) in schritte.iter().enumerate() {
        e.rechnen(k, &mut stand).map_err(|t| if i + 1 == schritte.len() { t } else { format!("Entwurfsschritt {}: {t}", i + 1) })?;
    }
    Ok(stand)
}

impl Flaechenangabe {
    pub(super) fn pruefen(&self) -> R<()> {
        if !(0.01..=1e9).contains(&self.m2) || self.toleranz_m2.is_some_and(|t| !(0.0..=1e6).contains(&t)) {
            return Err(format!("{}: Fläche in m² größer als 0 angeben.", self.flurstueck));
        }
        for (t, was) in [(&self.flurstueck, "Flurstück"), (&self.quelle, "Quelle der Fläche")] {
            if t.trim().is_empty() || t.chars().count() > 160 || t.chars().any(char::is_control) {
                return Err(format!("{was} mit höchstens 160 Zeichen angeben."));
            }
        }
        stand_pruefen(&self.stand, "Stand der Fläche")
    }
}

/// Führt eine Fachoperation aus. Die Auswahl folgt den Flurstücken.
pub(super) fn anwenden(g: &mut Grundstueck, v: Vorgang) -> R<String> {
    let vorher = g.parzellen()?;
    if vorher.is_empty() {
        return Err("Zuerst ein Kataster einlesen.".into());
    }
    let mut spaeter = false;
    let text = match v {
        Vorgang::Eingriff(e) => {
            let t = e.titel();
            g.entwurf.push(e);
            format!("Entwurf: {t}.")
        }
        Vorgang::Trennen { kennung } => {
            let i = g
                .entwurf
                .iter()
                .rposition(|e| matches!(e, Eingriff::Verbinden { kennung: k, .. } if *k == kennung))
                .ok_or_else(|| format!("{kennung} ist kein verbundenes Flurstück."))?;
            spaeter = i + 1 < g.entwurf.len();
            g.entwurf.remove(i);
            format!("{kennung} wieder getrennt.")
        }
        Vorgang::Aufheben { nummer } => {
            if nummer == 0 || nummer > g.entwurf.len() {
                return Err("Diesen Entwurfsschritt gibt es nicht.".into());
            }
            spaeter = nummer < g.entwurf.len();
            format!("Aufgehoben: {}.", g.entwurf.remove(nummer - 1).titel())
        }
        Vorgang::Flaeche(a) => {
            a.pruefen()?;
            if finden(&vorher, &a.flurstueck).is_none() {
                return Err(format!("Flurstück {} ist im aktuellen Stand nicht vorhanden.", a.flurstueck));
            }
            let t = format!("Fläche {} m² für {} eingetragen.", de(a.m2, 2), a.flurstueck);
            g.flaechen.retain(|b| b.flurstueck != a.flurstueck);
            g.flaechen.push(a);
            t
        }
        Vorgang::FlaecheEntfernen { flurstueck } => {
            let n = g.flaechen.len();
            g.flaechen.retain(|a| a.flurstueck != flurstueck);
            if n == g.flaechen.len() {
                return Err(format!("Für {flurstueck} ist keine Fläche eingetragen."));
            }
            format!("Eingetragene Fläche für {flurstueck} entfernt.")
        }
    };
    let nachher = g.parzellen().map_err(|e| if spaeter { format!("Spätere Entwurfsschritte bauen darauf auf. Diese zuerst aufheben. {e}") } else { e })?;
    auswahl_folgt(g, &vorher, &nachher);
    Ok(text)
}
/// Ersetzt Kennungen, die es nicht mehr gibt, durch die Flurstücke an
/// derselben Stelle.
fn auswahl_folgt(g: &mut Grundstueck, vorher: &[Parzelle], nachher: &[Parzelle]) {
    let mut neu: Vec<String> = Vec::new();
    for a in &g.auswahl {
        let ziele: Vec<String> = if finden(nachher, a).is_some() {
            vec![a.clone()]
        } else if let Some(alt) = finden(vorher, a) {
            let o = bezugspunkt(&[&alt.flurstueck]);
            nachher
                .iter()
                .filter(|p| finden(vorher, &p.flurstueck.kennung).is_none() && schnitt(&alt.flurstueck, &p.flurstueck, o) > 0.01)
                .map(|p| p.flurstueck.kennung.clone())
                .collect()
        } else {
            vec![]
        };
        for z in ziele {
            if !neu.contains(&z) {
                neu.push(z);
            }
        }
    }
    g.auswahl = neu;
}

impl Grundstueck {
    /// Aktueller Stand aus Kataster und Entwurf. Leer ohne Kataster.
    pub(crate) fn parzellen(&self) -> R<Vec<Parzelle>> {
        self.kataster.as_ref().map_or(Ok(vec![]), |k| rechnen(k, &self.entwurf))
    }

    /// Prüft Entwurf, Grenzpunkte und eingetragene Flächen.
    pub(super) fn flurstuecke_pruefen(&self, out: &mut Vec<Meldung>) {
        if self.kataster.is_none() {
            return;
        }
        let stand = match self.parzellen() {
            Ok(s) => s,
            Err(e) => return out.push(m(Stufe::Fehler, Thema::Entwurf, e)),
        };
        for p in stand.iter().filter(|p| p.entwurf) {
            let f = &p.flurstueck;
            out.push(m(Stufe::Hinweis, Thema::Entwurf, format!(
                "{} ist ein Entwurf aus {} mit {} m², kein amtliches Flurstück. Wirksam wird die Änderung erst mit Vermessung und Eintrag im Kataster.",
                f.kennung,
                p.herkunft.join(", "),
                de(f.flaeche(), 2)
            )));
        }
        let pruefen: Vec<usize> = (0..stand.len())
            .filter(|&i| stand[i].entwurf || self.auswahl.contains(&stand[i].flurstueck.kennung))
            .collect();
        for t in grenzpunkte(&stand, &pruefen) {
            out.push(m(Stufe::Hinweis, Thema::Grenze, t.text()));
        }
        for a in &self.flaechen {
            out.push(flaeche_vergleichen(self.bezug, &stand, a));
        }
    }
}

/// Auffälliger Grenzpunkt zwischen zwei Flurstücken.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Auffaellig {
    pub ort: XY,
    /// Flurstück mit dem Grenzpunkt und Nachbar ohne ihn.
    pub von: String,
    pub bei: String,
    /// 0, wenn der Punkt auf der geraden Grenze liegt und dort nur fehlt.
    pub klafft: f64,
}
impl Auffaellig {
    fn text(&self) -> String {
        if self.klafft > 0. {
            format!("Die Grenze zwischen {} und {} klafft um {} cm.", self.von, self.bei, de(self.klafft * 100., 1))
        } else {
            format!("Ein Grenzpunkt von {} liegt auf der Grenze von {}, fehlt dort aber.", self.von, self.bei)
        }
    }
}
pub(super) fn grenzpunkte(stand: &[Parzelle], pruefen: &[usize]) -> Vec<Auffaellig> {
    let mut out: Vec<(Auffaellig, XY)> = Vec::new();
    let mut paar = |a: &Flurstueck, b: &Flurstueck| {
        for &p in a.punkte() {
            let naechster = b.punkte().copied().min_by(|&x, &y| weg(p, x).total_cmp(&weg(p, y)));
            let Some(q) = naechster else { continue };
            let d = weg(p, q);
            let (klafft, q) = if d <= GLEICH {
                continue;
            } else if d <= SUCHE {
                (d, q)
            } else {
                let s = b.ringe().flat_map(|r| kanten(r)).map(|(u, v)| lot(p, u, v).0).fold(f64::INFINITY, f64::min);
                if s > SUCHE {
                    continue;
                }
                (if s <= GLEICH { 0. } else { s }, p)
            };
            // Von beiden Seiten gesehen ist es dieselbe Stelle.
            let bekannt = out.iter().any(|(x, y)| {
                let selbe = weg(x.ort, p) <= GLEICH && weg(*y, q) <= GLEICH || weg(x.ort, q) <= GLEICH && weg(*y, p) <= GLEICH;
                selbe && (x.klafft > 0. || x.bei == b.kennung)
            });
            if !bekannt {
                out.push((Auffaellig { ort: p, von: a.kennung.clone(), bei: b.kennung.clone(), klafft }, q));
            }
        }
    };
    for &i in pruefen {
        let a = &stand[i].flurstueck;
        let Some(ra) = rahmen(a.aussen.iter()) else { continue };
        for (j, p) in stand.iter().enumerate() {
            let b = &p.flurstueck;
            if i == j || rahmen(b.aussen.iter()).is_none_or(|rb| pruefung::abstand(ra, rb) > SUCHE) {
                continue;
            }
            paar(a, b);
            paar(b, a);
        }
    }
    out.into_iter().map(|x| x.0).collect()
}

fn flaeche_vergleichen(bezug: Bezug, stand: &[Parzelle], a: &Flaechenangabe) -> Meldung {
    let Some(p) = finden(stand, &a.flurstueck) else {
        return m(Stufe::Hinweis, Thema::Flaeche, format!("Eingetragene Fläche für {}: Das Flurstück ist im aktuellen Stand nicht enthalten.", a.flurstueck));
    };
    let f = &p.flurstueck;
    // Das Gitter ist gegenüber der Örtlichkeit um den Abbildungsfaktor verzerrt.
    let k = bezug::abbildung_bei(bezug, pruefung::mitte(f.aussen.iter())).map_or(1., |x| x.faktor);
    let ort = f.flaeche() / (k * k);
    let d = ort - a.m2;
    let basis = format!("{}: {} m² aus den Grenzpunkten, {} m² laut {}, Abweichung {} m²", f.kennung, de(ort, 2), de(a.m2, 2), a.quelle, de(d, 2));
    match a.toleranz_m2 {
        Some(t) if d.abs() <= t => m(Stufe::Ok, Thema::Flaeche, format!("{basis}, zulässig {} m².", de(t, 2))),
        Some(t) => m(Stufe::Fehler, Thema::Flaeche, format!("{basis}, zulässig {} m².", de(t, 2))),
        None => m(Stufe::Hinweis, Thema::Flaeche, format!("{basis}. Ohne belegte Toleranz kein Urteil.")),
    }
}
