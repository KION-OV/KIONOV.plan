//! STR-17 · Übernommene Angaben aus PLAN als Vorbelegung.
//!
//! PLAN übergibt, was eine Person dort aus Vorschlägen des KI-Agenten
//! übernommen hat. Hier wählt eine Person einzeln aus und sieht das Ergebnis
//! in der gewöhnlichen Vorschau. Gefüllt werden nur leere Felder. Kennwerte
//! entstehen dabei keine, ein Materialname bleibt ein Name.
//!
//! Am Bauteil bleibt stehen, welche Eingabe so entstanden ist. Ändert eine
//! Person den Wert, gilt der Vermerk nicht mehr.
use crate::{
    anzeige::band,
    bilanz::Rolle,
    design::*,
    system::{Körper, System},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Mehr Zeilen zeigt die Liste nicht auf einmal.
const ZEILEN: usize = 100;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", content = "wert")]
pub enum Angabe {
    /// `true` heißt tragend.
    Tragfunktion(bool),
    Material(String),
    /// Beide Stabenden: `true` gelenkig, `false` biegesteif.
    Gelenkig(bool),
    Frage(String),
    /// Flächig auf dem Baugrund.
    Bodenplatte,
    Nutzungskategorie(String),
    /// kN/m², ständig, zusätzlich zum Eigengewicht.
    Auflast(f64),
}
impl Angabe {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Tragfunktion(true) => "Tragfunktion tragend".into(),
            Self::Tragfunktion(false) => "Tragfunktion nicht tragend".into(),
            Self::Material(m) => format!("Material {m}"),
            Self::Gelenkig(true) => "Lagerung gelenkig".into(),
            Self::Gelenkig(false) => "Lagerung eingespannt".into(),
            Self::Frage(t) => format!("Offene Frage: {t}"),
            Self::Bodenplatte => "Lagerung flächig auf dem Baugrund".into(),
            Self::Nutzungskategorie(k) => format!("Nutzungskategorie {k}"),
            Self::Auflast(v) => format!("Auflast {v} kN/m²").replace('.', ","),
        }
    }
    /// Was die Übernahme im Tragwerk bewirkt und was offen bleibt.
    fn folge(&self) -> &'static str {
        match self {
            Self::Material(_) => {
                "Nur der Name. E-Modul, Querdehnzahl und Wichte trägst du am Bauteil ein."
            }
            Self::Gelenkig(true) => "Biegegelenke an beiden Stabenden.",
            Self::Gelenkig(false) => {
                "Biegesteif an beiden Stabenden. Auflager legst du gesondert fest."
            }
            Self::Frage(_) => "Bleibt offener Punkt. Gerechnet wird erst nach der Klärung.",
            _ => "",
        }
    }
    /// Steht genau diese Angabe am Bauteil?
    fn steht(&self, k: &Körper) -> bool {
        match self {
            Self::Tragfunktion(true) => k.rolle == Rolle::Tragend,
            Self::Tragfunktion(false) => k.rolle == Rolle::Nichttragend,
            Self::Material(m) => k.material.trim() == m,
            Self::Gelenkig(g) => !k.flaeche && k.gelenke == Some([*g; 2]),
            Self::Frage(t) => k.offen.contains(t.as_str()),
            Self::Bodenplatte | Self::Nutzungskategorie(_) | Self::Auflast(_) => false,
        }
    }
}

/// Eine in PLAN übernommene Angabe zu einem Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub struct Vorgabe {
    /// Kennung, in PLAN und im Tragwerk dieselbe.
    pub bauteil: String,
    pub titel: String,
    pub angabe: Angabe,
    pub begruendung: String,
    /// Ohne Quelle ist die Angabe eine Annahme.
    pub quelle: Option<String>,
    /// Gehört sie noch zum heutigen Bauteil in PLAN?
    pub gilt: bool,
}

/// Vermerk am Bauteil: Diese Eingabe stammt aus einer Angabe in PLAN.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Herkunft {
    pub(crate) angabe: Angabe,
    pub(crate) begruendung: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) quelle: Option<String>,
}
fn herkunft(q: Option<&String>) -> String {
    q.map_or_else(
        || "Annahme ohne Quelle".into(),
        |q| format!("Quelle: {q}, am Original prüfen"),
    )
}

#[derive(Clone, Debug, PartialEq)]
enum Lage {
    Frei,
    Uebernommen,
    /// Steht schon so im Tragwerk, unabhängig von dieser Angabe.
    Gleich,
    /// Lässt sich nicht einsetzen. Der Text nennt den Grund.
    Hinweis(String),
}
fn lage(v: &Vorgabe, k: Option<&Körper>) -> Lage {
    let hinweis = |t: &str| Lage::Hinweis(t.into());
    let Some(k) = k else {
        return hinweis("Dieses Bauteil gibt es im Tragwerk nicht.");
    };
    if !v.gilt {
        return hinweis("Das Bauteil wurde in PLAN geändert. Prüfe die Angabe dort neu.");
    }
    let vermerkt = k.vorgaben.iter().any(|h| h.angabe == v.angabe);
    if v.angabe.steht(k) {
        return if vermerkt {
            Lage::Uebernommen
        } else {
            Lage::Gleich
        };
    }
    match &v.angabe {
        Angabe::Nutzungskategorie(_) => {
            return hinweis("Die Nutzlast dazu legst du im Lastmanager fest.")
        }
        Angabe::Auflast(_) => return hinweis(
            "Setze die Last im Lastmanager an. Prüfe vorher, ob sie im Aufbau schon enthalten ist.",
        ),
        Angabe::Bodenplatte => {
            return hinweis("Die Bettung braucht einen belegten Bettungsmodul am Bauteil.")
        }
        Angabe::Gelenkig(_) if k.flaeche => {
            return hinweis("Anschlüsse von Wänden legst du bei den Lagern fest.")
        }
        Angabe::Frage(_) if vermerkt => return hinweis("Im Tragwerk geklärt."),
        _ => {}
    }
    if k.gesperrt {
        return hinweis("Für den KI-Agenten gesperrt. Löse zuerst die Sperre am Bauteil.");
    }
    if k.rolle == Rolle::Ersetzt {
        return hinweis("Das Bauteil ist im Tragwerk ersetzt.");
    }
    let kennwerte = k.e_gpa != 0. || k.nu.is_some() || k.wichte.is_some();
    match &v.angabe {
        Angabe::Tragfunktion(_) if k.rolle != Rolle::Offen => {
            Lage::Hinweis(format!("Im Tragwerk steht {:?}. Das bleibt so.", k.rolle))
        }
        Angabe::Material(_) if !k.material.trim().is_empty() => {
            Lage::Hinweis(format!("Im Tragwerk steht {}. Das bleibt so.", k.material))
        }
        Angabe::Material(_) if kennwerte => {
            hinweis("Am Bauteil stehen schon Kennwerte. Trage den Namen dazu von Hand ein.")
        }
        Angabe::Gelenkig(_) if k.gelenke.is_some() => {
            hinweis("Die Stabenden sind im Tragwerk schon festgelegt. Das bleibt so.")
        }
        _ => Lage::Frei,
    }
}

/// Setzt freie Angaben ein und vermerkt ihre Herkunft. Alles andere bleibt
/// unverändert. Liefert die Zahl der gefüllten Felder.
fn eintragen<'a>(s: &mut System, liste: impl IntoIterator<Item = &'a Vorgabe>) -> usize {
    let mut anzahl = 0;
    for v in liste {
        let Some(k) = s.teile.iter_mut().find(|k| k.id == v.bauteil) else {
            continue;
        };
        if lage(v, Some(k)) != Lage::Frei {
            continue;
        }
        match &v.angabe {
            Angabe::Tragfunktion(true) => k.rolle = Rolle::Tragend,
            Angabe::Tragfunktion(false) => k.rolle = Rolle::Nichttragend,
            Angabe::Material(m) => k.material.clone_from(m),
            Angabe::Gelenkig(g) => k.gelenke = Some([*g; 2]),
            Angabe::Frage(t) => fragen_halten(std::slice::from_ref(t), k),
            Angabe::Bodenplatte | Angabe::Nutzungskategorie(_) | Angabe::Auflast(_) => continue,
        }
        k.vorgaben.retain(|h| {
            matches!(h.angabe, Angabe::Frage(_))
                || std::mem::discriminant(&h.angabe) != std::mem::discriminant(&v.angabe)
        });
        k.vorgaben.push(Herkunft {
            angabe: v.angabe.clone(),
            begruendung: v.begruendung.clone(),
            quelle: v.quelle.clone(),
        });
        anzahl += 1;
    }
    if anzahl > 0 {
        s.bestaetigt.clear();
    }
    anzahl
}

/// Offene Fragen aus PLAN, die am Bauteil noch stehen.
pub(crate) fn fragen(k: &Körper) -> Vec<String> {
    let offen = k.vorgaben.iter().filter(|h| h.angabe.steht(k));
    offen
        .filter_map(|h| match &h.angabe {
            Angabe::Frage(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}
/// Schreibt Fragen wieder an, wenn ein neuer Vorschlag die offenen Punkte
/// ersetzt hat.
pub(crate) fn fragen_halten(fragen: &[String], k: &mut Körper) {
    for t in fragen {
        if !k.offen.contains(t.as_str()) {
            if !k.offen.trim().is_empty() {
                k.offen.push(' ');
            }
            k.offen.push_str(&format!("Frage aus PLAN · {t}"));
        }
    }
}
/// Nach einer Eingabe von Hand: Vermerke zu ersetzten Werten entfallen. Eine
/// geklärte Frage bleibt vermerkt, damit sie nicht wieder erscheint.
pub(crate) fn aufraeumen(k: &mut Körper) {
    let mut v = std::mem::take(&mut k.vorgaben);
    v.retain(|h| matches!(h.angabe, Angabe::Frage(_)) || h.angabe.steht(k));
    k.vorgaben = v;
}
/// Vermerke in Worten, soweit der Wert noch am Bauteil steht.
pub(crate) fn texte(k: &Körper) -> Vec<String> {
    let gueltig = k.vorgaben.iter().filter(|h| h.angabe.steht(k));
    gueltig
        .map(|h| {
            format!(
                "Aus PLAN · {} · {} · {}",
                h.angabe.text(),
                herkunft(h.quelle.as_ref()),
                h.begruendung
            )
        })
        .collect()
}
pub(crate) fn hinweise(ui: &mut Ui, k: &Körper) {
    for t in texte(k) {
        ui.label(txt(t).color(WARNUNG));
    }
}
/// Eingaben im System, die auf einer Annahme ohne Quelle beruhen.
pub(crate) fn annahmen(s: &System) -> usize {
    let teile = s.teile.iter();
    teile
        .map(|k| {
            let v = k.vorgaben.iter();
            v.filter(|h| h.quelle.is_none() && h.angabe.steht(k))
                .count()
        })
        .sum()
}

struct Pruefung {
    key: String,
    lagen: Vec<Lage>,
    /// Im Tragwerk vermerkt, in PLAN inzwischen zurückgenommen.
    verwaist: Vec<(String, String)>,
}
/// Liste „Angaben aus PLAN“ beim KI-Agenten.
#[derive(Default)]
pub(crate) struct Sicht {
    liste: Vec<Vorgabe>,
    wahl: BTreeSet<usize>,
    pruefung: Option<Pruefung>,
}
impl Sicht {
    pub fn setzen(&mut self, liste: Vec<Vorgabe>) {
        if self.liste != liste {
            self.liste = liste;
            self.wahl.clear();
            self.pruefung = None;
        }
    }
    fn pruefen(&mut self, s: &System, key: &str) {
        if self.pruefung.as_ref().is_some_and(|p| p.key == key) {
            return;
        }
        let teile: BTreeMap<&str, &Körper> = s.teile.iter().map(|k| (k.id.as_str(), k)).collect();
        let lagen: Vec<Lage> = self
            .liste
            .iter()
            .map(|v| lage(v, teile.get(v.bauteil.as_str()).copied()))
            .collect();
        let mut da: BTreeMap<&str, Vec<&Angabe>> = BTreeMap::new();
        for v in &self.liste {
            da.entry(&v.bauteil).or_default().push(&v.angabe);
        }
        let mut verwaist = Vec::new();
        for k in &s.teile {
            for h in k.vorgaben.iter().filter(|h| h.angabe.steht(k)) {
                if !da
                    .get(k.id.as_str())
                    .is_some_and(|v| v.contains(&&h.angabe))
                {
                    verwaist.push((k.id.clone(), h.angabe.text()));
                }
            }
        }
        self.wahl
            .retain(|i| lagen.get(*i).is_some_and(|l| *l == Lage::Frei));
        self.pruefung = Some(Pruefung {
            key: key.into(),
            lagen,
            verwaist,
        });
    }
    /// Zeigt die Angaben, bei `fokus` nur die des Bauteils. Liefert das
    /// System mit der Auswahl für die Vorschau. `s` bleibt unverändert.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        key: &str,
        fokus: Option<&str>,
    ) -> Option<System> {
        self.pruefen(s, key);
        let (liste, wahl) = (&self.liste, &mut self.wahl);
        let p = self.pruefung.as_ref()?;
        if liste.is_empty() && p.verwaist.is_empty() {
            return None;
        }
        band(ui, "Angaben aus PLAN");
        let passt = |id: &str| fokus.is_none_or(|f| f == id);
        let mut zeilen: Vec<usize> = (0..liste.len())
            .filter(|i| passt(&liste[*i].bauteil))
            .collect();
        zeilen.sort_by_key(|i| p.lagen[*i] != Lage::Frei);
        let verwaist: Vec<_> = p.verwaist.iter().filter(|(id, _)| passt(id)).collect();
        if zeilen.is_empty() && verwaist.is_empty() {
            ui.label(txt(format!(
                "Keine zur Auswahl. Unter „Gesamtmodell“ stehen {}.",
                liste.len() + p.verwaist.len()
            )));
            return None;
        }
        ui.label(txt(
            "In PLAN übernommene Vorschläge des KI-Agenten. Sie füllen nur leere Felder.",
        ));
        let weitere = zeilen.len().saturating_sub(ZEILEN);
        zeilen.truncate(ZEILEN);
        ScrollArea::vertical()
            .id_salt("vorgaben-aus-plan")
            .max_height(260.)
            .show(ui, |ui| {
                for &i in &zeilen {
                    let v = &liste[i];
                    let titel = format!("{} · {}", v.titel, v.angabe.text());
                    let grund = txt(format!(
                        "{} · {}",
                        herkunft(v.quelle.as_ref()),
                        v.begruendung
                    ));
                    match &p.lagen[i] {
                        Lage::Frei => {
                            let mut an = wahl.contains(&i);
                            if ui.checkbox(&mut an, titel).changed() {
                                if an {
                                    wahl.insert(i);
                                } else {
                                    wahl.remove(&i);
                                }
                            }
                            ui.label(grund);
                            if !v.angabe.folge().is_empty() {
                                ui.label(txt(v.angabe.folge()));
                            }
                        }
                        Lage::Uebernommen => {
                            ui.label(titel);
                            ui.label(txt("Übernommen.").color(GUT));
                        }
                        Lage::Gleich => {
                            ui.label(titel);
                            ui.label(txt("Steht schon so im Tragwerk."));
                        }
                        Lage::Hinweis(t) => {
                            ui.label(titel);
                            ui.label(txt(t));
                        }
                    }
                    ui.add_space(4.);
                }
                for (id, t) in verwaist.iter().take(ZEILEN) {
                    ui.label(format!("{id} · {t}"));
                    ui.label(
                        txt("In PLAN nicht mehr vorhanden. Prüfe die Eingabe am Bauteil.")
                            .color(WARNUNG),
                    );
                    ui.add_space(4.);
                }
            });
        if weitere > 0 {
            ui.label(txt(format!(
                "{weitere} weitere Angaben. Wähle ein Bauteil, um seine Angaben zu sehen."
            )));
        }
        let frei: Vec<usize> = zeilen
            .into_iter()
            .filter(|i| p.lagen[*i] == Lage::Frei)
            .collect();
        if frei.is_empty() {
            return None;
        }
        // Es gilt nur, was in dieser Ansicht zu sehen ist.
        let gewaehlt: Vec<usize> = frei.iter().copied().filter(|i| wahl.contains(i)).collect();
        let mut vorschau = false;
        ui.horizontal_wrapped(|ui| {
            if gewaehlt.len() < frei.len() {
                if ui.button("Alle auswählen").clicked() {
                    wahl.extend(&frei);
                }
            } else if ui.button("Auswahl aufheben").clicked() {
                wahl.clear();
            }
            vorschau = ui
                .add_enabled(!gewaehlt.is_empty(), Button::new("In der Vorschau prüfen"))
                .clicked();
        });
        if !vorschau {
            return None;
        }
        let mut neu = s.clone();
        let anzahl = eintragen(&mut neu, gewaehlt.iter().map(|i| &liste[*i]));
        wahl.clear();
        (anzahl > 0).then_some(neu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vorgabe(id: &str, angabe: Angabe) -> Vorgabe {
        Vorgabe {
            bauteil: id.into(),
            titel: format!("Bauteil {id}"),
            angabe,
            begruendung: "Synthetische Begründung.".into(),
            quelle: None,
            gilt: true,
        }
    }
    fn material(id: &str) -> Vorgabe {
        vorgabe(id, Angabe::Material("C30/37".into()))
    }
    fn system() -> System {
        let teil = |id: &str, flaeche| Körper {
            id: id.into(),
            flaeche,
            ..Default::default()
        };
        System {
            teile: vec![teil("S", false), teil("W", true)],
            bestaetigt: "alt".into(),
            ..Default::default()
        }
    }
    fn grund(v: &Vorgabe, k: &Körper) -> String {
        match lage(v, Some(k)) {
            Lage::Hinweis(t) => t,
            l => panic!("{l:?}"),
        }
    }

    #[test]
    fn fuellt_leere_felder_und_vermerkt_die_herkunft() {
        let mut s = system();
        let frage = "Trägt die Stütze die Treppe?";
        let mut belegt = vorgabe("S", Angabe::Gelenkig(true));
        belegt.quelle = Some("Synthetischer Plan, Index A".into());
        let liste = [
            vorgabe("S", Angabe::Tragfunktion(true)),
            material("S"),
            belegt,
            vorgabe("S", Angabe::Frage(frage.into())),
        ];
        assert_eq!(eintragen(&mut s, &liste), 4);
        let k = &s.teile[0];
        assert_eq!((k.rolle, k.gelenke), (Rolle::Tragend, Some([true; 2])));
        assert_eq!(k.material, "C30/37");
        // Aus einem Namen entstehen keine Rechenwerte.
        assert!(k.e_gpa == 0. && k.nu.is_none() && k.wichte.is_none());
        assert!(k.offen.contains(frage), "Die Frage sperrt die Rechnung");
        assert!(s.bestaetigt.is_empty() && s.lasten.is_empty());
        assert_eq!(annahmen(&s), 3);
        let t = texte(k);
        assert_eq!(t.len(), 4);
        assert!(t[1].contains("Annahme ohne Quelle"));
        assert!(t[2].contains("Index A") && t[2].contains("am Original prüfen"));
        assert!(liste.iter().all(|v| lage(v, Some(k)) == Lage::Uebernommen));
        // Ein zweites Mal ändert nichts.
        let vorher = s.clone();
        assert_eq!(eintragen(&mut s, &liste), 0);
        assert!(s == vorher);
    }

    #[test]
    fn vorhandene_eingaben_und_sperren_bleiben() {
        let mut s = system();
        let k = &mut s.teile[0];
        k.rolle = Rolle::Nichttragend;
        k.material = "GL24h".into();
        k.gelenke = Some([false; 2]);
        let liste = [
            vorgabe("S", Angabe::Tragfunktion(true)),
            material("S"),
            vorgabe("S", Angabe::Gelenkig(true)),
        ];
        let vorher = s.clone();
        assert_eq!(eintragen(&mut s, &liste), 0);
        assert!(s == vorher, "Auch die Bestätigung bleibt");
        assert!(grund(&liste[0], &s.teile[0]).contains("Nichttragend"));
        assert!(grund(&liste[1], &s.teile[0]).contains("GL24h"));

        // Kennwerte ohne Namen gehören vielleicht zu einem anderen Material.
        s.teile[1].e_gpa = 11.;
        assert!(grund(&material("W"), &s.teile[1]).contains("Kennwerte"));
        s.teile[1].e_gpa = 0.;
        s.teile[1].gesperrt = true;
        assert!(grund(&material("W"), &s.teile[1]).contains("gesperrt"));
        s.teile[1].gesperrt = false;
        let mut alt = material("W");
        alt.gilt = false;
        assert!(grund(&alt, &s.teile[1]).contains("in PLAN geändert"));
        assert!(matches!(lage(&material("X"), None), Lage::Hinweis(_)));
        assert_eq!(lage(&material("W"), Some(&s.teile[1])), Lage::Frei);
    }

    /// Lasten, Bettung und Wandanschlüsse brauchen Werte, die hier fehlen.
    #[test]
    fn was_kennwerte_braucht_bleibt_handarbeit() {
        let mut s = system();
        let liste = [
            vorgabe("W", Angabe::Auflast(1.5)),
            vorgabe("W", Angabe::Nutzungskategorie("A".into())),
            vorgabe("W", Angabe::Bodenplatte),
            vorgabe("W", Angabe::Gelenkig(true)),
        ];
        let vorher = s.clone();
        assert_eq!(eintragen(&mut s, &liste), 0);
        assert!(s == vorher);
        for v in &liste {
            assert!(!grund(v, &s.teile[1]).is_empty());
        }
        assert_eq!(liste[0].angabe.text(), "Auflast 1,5 kN/m²");
    }

    #[test]
    fn eigene_eingabe_loest_den_vermerk_ab() {
        let mut s = system();
        let frage = vorgabe("S", Angabe::Frage("Gibt es einen Bestandsplan?".into()));
        eintragen(&mut s, [&material("S"), &frage]);
        let k = &mut s.teile[0];
        k.material = "C25/30".into();
        assert!(!texte(k).iter().any(|t| t.contains("C30/37")));
        k.offen.clear();
        aufraeumen(k);
        assert_eq!(k.vorgaben.len(), 1, "Die geklärte Frage bleibt vermerkt");
        assert!(texte(k).is_empty() && fragen(k).is_empty());
        assert!(grund(&frage, k).contains("geklärt"));
        assert_eq!(annahmen(&s), 0);
    }

    /// Ohne Vermerk bleiben Speicherform und Prüfwert wie bisher.
    #[test]
    fn speicherform_ohne_vermerk_unveraendert() {
        let mut s = system();
        assert!(!serde_json::to_string(&s).unwrap().contains("vorgaben"));
        eintragen(&mut s, &[material("S")]);
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["teile"][0]["vorgaben"][0]["angabe"]["wert"], "C30/37");
        assert!(serde_json::from_value::<System>(v).unwrap() == s);
    }

    /// „System vorbereiten“ ersetzt offene Punkte, die Frage bleibt stehen.
    #[test]
    fn regeln_behalten_fragen_und_vermerke() {
        let p = crate::plan::Plan::beispiel();
        let mut s = System::quelle(&p);
        let ids: Vec<String> = s.teile.iter().map(|k| k.id.clone()).collect();
        let frage = "Ist die Lage am Bestand gemessen?";
        let liste: Vec<Vorgabe> = ids
            .iter()
            .map(|id| vorgabe(id, Angabe::Frage(frage.into())))
            .collect();
        assert_eq!(eintragen(&mut s, &liste), ids.len());
        s.regeln(&p);
        for k in &s.teile {
            assert!(k.offen.contains(frage), "{}", k.id);
            assert_eq!(k.vorgaben.len(), 1);
        }
    }

    #[test]
    fn zurueckgenommenes_wird_genannt() {
        let mut s = system();
        let mut sicht = Sicht::default();
        sicht.setzen(vec![material("S"), material("W")]);
        eintragen(&mut s, &sicht.liste.clone());
        sicht.pruefen(&s, "a");
        assert!(sicht.pruefung.as_ref().unwrap().verwaist.is_empty());
        sicht.setzen(vec![material("S")]);
        sicht.pruefen(&s, "a");
        let p = sicht.pruefung.as_ref().unwrap();
        assert_eq!(p.verwaist, [("W".to_owned(), "Material C30/37".to_owned())]);
        assert_eq!(p.lagen, [Lage::Uebernommen]);
    }
}
