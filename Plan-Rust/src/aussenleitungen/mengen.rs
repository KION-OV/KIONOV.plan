//! Mengen der geplanten Leitungen, Schächte und Gräben. Jeder Posten hat eine
//! dauerhafte Kennung, eine Einheit und seinen Baustoff. Vorhandene Leitungen
//! sind keine Bauleistung und stehen nur mit ihrer Länge in der Liste.
use super::lauf::UNTEN;
use super::pruefung::{hoehe, Ergebnis, Profil};
use super::*;
use crate::ausgabe::Meta;
use crate::kern::Doc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Rohr,
    Schacht,
    Schachttiefe,
    Graben,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    /// Bleibt über Änderungen gleich, etwa „AL-03/graben“.
    pub schluessel: String,
    pub teil: Teil,
    pub art: Art,
    pub zustand: Zustand,
    pub baustoff: String,
    pub einheit: &'static str,
    /// Leer, solange eine Angabe fehlt.
    pub menge: Option<f64>,
    /// Was fehlt oder wie gerechnet ist.
    pub hinweis: String,
}

/// Aushub des Rohrgrabens in m³. Wo eine Baugrube schon tiefer liegt, zählt der
/// Boden dort. Ohne vollständige Höhen gibt es keine Zahl.
fn graben(l: &Lauf, p: &Profil, g: &Graben) -> R<f64> {
    let boden = &p.planung;
    let mut s: Vec<f64> = boden.iter().chain(&p.aushub).flatten().map(|p| p[0]).collect();
    let [von, bis] = l.aussen;
    s.extend(l.stellen.iter().map(|p| p.station).chain([von, bis]));
    s.retain(|s| (von..=bis).contains(s));
    s.sort_by(f64::total_cmp);
    s.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let mut flaeche = 0.;
    for w in s.windows(2) {
        // Zwei Werte innerhalb der Strecke bestimmen die Gerade. An einem Sprung
        // des Aushubs gehört der Rand sonst zur falschen Seite.
        let mut t = [0.; 2];
        for (t, u) in t.iter_mut().zip([0.25, 0.75]) {
            let x = w[0] + (w[1] - w[0]) * u;
            let sohle = l.kote(UNTEN, x).ok_or("Höhen oder Durchmesser fehlen")? - g.bettung;
            let oben = hoehe(boden, x).ok_or("Gelände nicht durchgehend aufgenommen")?;
            *t = hoehe(&p.aushub, x).map_or(oben, |a| a.min(oben)) - sohle;
        }
        let tiefe = [1.5 * t[0] - 0.5 * t[1], 1.5 * t[1] - 0.5 * t[0]];
        let lang = w[1] - w[0];
        flaeche += match (tiefe[0] > 0., tiefe[1] > 0.) {
            (true, true) => lang * (tiefe[0] + tiefe[1]) / 2.,
            (true, false) => lang * tiefe[0] * tiefe[0] / (tiefe[0] - tiefe[1]) / 2.,
            (false, true) => lang * tiefe[1] * tiefe[1] / (tiefe[1] - tiefe[0]) / 2.,
            _ => 0.,
        };
    }
    Ok(flaeche * g.breite)
}

pub(crate) fn mengen(b: &Book, r: &Ergebnis) -> Vec<Menge> {
    let e = &b.aussenleitungen;
    let mut out = Vec::new();
    for l in &r.laeufe {
        let Some(d) = e.leitungen.get(&l.id) else { continue };
        let teil = Teil::Leitung(l.id);
        let (lang, ganz) = l.rohrlaenge();
        let neu = |art, wort: &str, baustoff: &str, einheit, menge, hinweis: String| Menge {
            schluessel: format!("{}/{wort}", teil.kennung()),
            teil,
            art,
            zustand: d.zustand,
            baustoff: baustoff.into(),
            einheit,
            menge,
            hinweis,
        };
        let hinweis = if ganz { String::new() } else { "Länge im Grundriss, Höhen fehlen".into() };
        out.push(neu(Art::Rohr, "rohr", &d.baustoff, "m", Some(lang), hinweis));
        if let (Zustand::Geplant, Some(g)) = (d.zustand, &d.graben) {
            let v = r.profile.get(&l.id).ok_or_else(|| "Gelände fehlt".to_owned()).and_then(|p| graben(l, p, g));
            let hinweis = match &v {
                Ok(_) => format!("Breite {} m, Bettung {} m, ohne Aushub der Baugrube", zahl(g.breite, 2), zahl(g.bettung, 2)),
                Err(e) => e.clone(),
            };
            out.push(neu(Art::Graben, "graben", "Boden", "m³", v.ok(), hinweis));
        }
    }
    for (&i, s) in &e.schaechte {
        let teil = Teil::Schacht(i);
        let neu = |art, wort: &str, einheit, menge: Option<f64>, hinweis: &str| Menge {
            schluessel: format!("{}/{wort}", teil.kennung()),
            teil,
            art,
            zustand: s.zustand,
            baustoff: s.baustoff.clone(),
            einheit,
            menge,
            hinweis: hinweis.into(),
        };
        out.push(neu(Art::Schacht, "schacht", "Stück", Some(1.), ""));
        let hinweis = if s.tiefe().is_none() { "Deckel oder Sohle fehlt" } else { "" };
        out.push(neu(Art::Schachttiefe, "tiefe", "m", s.tiefe(), hinweis));
    }
    out
}

/// Mengenliste mit denselben acht Spalten wie die übrigen Bauteile.
pub(crate) fn tabelle(d: &Doc, b: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    if b.aussenleitungen.leer() {
        return None;
    }
    let n = |v: f64, stellen| if m.lang == 2 { format!("{v:.stellen$}") } else { zahl(v, stellen) };
    let e = &b.aussenleitungen;
    let rows = mengen(b, &pruefen(d, b))
        .into_iter()
        .map(|x| {
            let art = match x.art {
                Art::Rohr => m.t("Rohrlänge", "Lunghezza tubo", "Pipe length", "Longueur de tuyau"),
                Art::Schacht => m.t("Schacht", "Pozzetto", "Manhole", "Regard"),
                Art::Schachttiefe => m.t("Schachttiefe", "Profondità pozzetto", "Manhole depth", "Profondeur du regard"),
                Art::Graben => m.t("Grabenaushub", "Scavo di trincea", "Trench excavation", "Terrassement de tranchée"),
            };
            let zustand = match x.zustand {
                Zustand::Bestand => m.t("Bestand", "Esistente", "Existing", "Existant"),
                Zustand::Geplant => m.t("Geplant", "Progetto", "Planned", "Projeté"),
                Zustand::Stillgelegt => m.t("Stillgelegt", "Dismesso", "Abandoned", "Hors service"),
            };
            let stellen = if x.einheit == "Stück" { 0 } else { 2 };
            let einheit = if x.einheit == "Stück" { m.t("Stück", "pz.", "pcs", "pce") } else { x.einheit };
            vec![
                x.schluessel,
                e.titel(x.teil),
                art.into(),
                zustand.into(),
                x.baustoff,
                x.menge.map_or_else(|| m.t("offen", "aperto", "open", "à définir").into(), |v| n(v, stellen)),
                einheit.into(),
                x.hinweis,
            ]
        })
        .collect();
    let spalten = [
        m.t("Kennung", "Codice", "ID", "Identifiant"),
        m.t("Bauteil", "Elemento", "Element", "Élément"),
        m.t("Leistung", "Voce", "Item", "Poste"),
        m.t("Zustand", "Stato", "Status", "État"),
        m.t("Baustoff", "Materiale", "Material", "Matériau"),
        m.t("Menge", "Quantità", "Quantity", "Quantité"),
        m.t("Einheit", "Unità", "Unit", "Unité"),
        m.t("Hinweis", "Nota", "Note", "Remarque"),
    ];
    Some(crate::mengen::Table {
        title: m.t("Leitungen im Außenbereich", "Reti esterne", "External utilities", "Réseaux extérieurs").into(),
        columns: spalten.into_iter().map(str::to_owned).collect(),
        rows,
        info: m
            .t(
                "Rohrlängen räumlich ab der Außenwand. Gräben mit senkrechten Wänden gegen das geplante Gelände.",
                "Lunghezze nello spazio dalla parete esterna. Trincee a pareti verticali rispetto al terreno di progetto.",
                "Lengths in space from the external wall. Trenches with vertical sides against the planned ground.",
                "Longueurs dans l’espace depuis le mur extérieur. Tranchées à parois verticales par rapport au terrain projeté.",
            )
            .into(),
    })
}
