//! Vollständigkeit vor dem Vernetzen. Prüft nur Eingaben, keine Tragfähigkeit.
use super::*;
use crate::{bilanz::Rolle, design::WARNUNG, plan::Plan};
use eframe::egui::Ui;

#[derive(Default)]
pub(crate) struct Vorlauf {
    pub(crate) waende: std::collections::BTreeMap<String, String>,
    pub(crate) sprung: Option<(String, String, Vec<String>)>,
    pub(crate) material_fokus: Option<String>,
    ursachen: std::collections::BTreeMap<String, Vec<String>>,
    suche: String,
    grund: String,
    stand: String,
    luecken: Vec<(usize, Option<String>, String)>,
    abgleich: Vec<String>,
    lastfaelle: String,
    umfang: String,
    lager: String,
}
impl Vorlauf {
    fn neu(s: &System, p: &Plan, key: &str) -> Self {
        let mut a = Self { stand: key.into(), ..Default::default() };
        let mut ids = BTreeSet::new();
        let tragend = s.teile.iter().filter(|t| t.rolle == Rolle::Tragend).collect::<Vec<_>>();
        let tragteile = tragend.iter().map(|t| t.id.as_str()).collect::<BTreeSet<_>>();
        let schalen = tragend.iter().filter(|t| t.flaeche).count();
        let geschosse = tragend.iter().map(|t| &t.geschoss).collect::<BTreeSet<_>>();
        let gewichte = s
            .lasten
            .iter()
            .filter(|q| q.manuelles_gewicht || q.eigengewicht)
            .map(|q| q.id.as_str())
            .collect::<BTreeSet<_>>();
        let mut problem = |seite, id: Option<&str>, text: String| a.luecken.push((seite, id.map(str::to_string), text));
        if s.name.trim().is_empty() || s.revision.trim().is_empty() {
            problem(0, None, "Projektname und Revision ergänzen.".into())
        }
        if tragend.is_empty() {
            problem(0, None, "Keine tragenden Bauteile.".into())
        }
        for t in &s.teile {
            let mut l = Vec::<&str>::new();
            if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
                l.push("Kennung")
            }
            if t.rolle == Rolle::Offen {
                l.push("Tragfunktion")
            }
            if !t.offen.trim().is_empty() {
                l.push(&t.offen)
            }
            if t.rolle == Rolle::Ersetzt && !tragteile.contains(t.ersatz.as_str()) {
                l.push("tragender Ersatz")
            }
            if t.rolle == Rolle::Tragend {
                if t.grenzen().is_none() {
                    l.push("Geometrie")
                }
                if t.versatz.is_none() {
                    l.push("Versatz")
                }
                if t.gelenke.is_none() || t.flaeche && t.gelenke != Some([false; 2]) {
                    l.push("Verbindung")
                }
                if t.material.trim().is_empty()
                    || !t.e_gpa.is_finite()
                    || t.e_gpa <= 0.
                    || !t.nu.is_some_and(|v| (-0.99..0.5).contains(&v))
                {
                    l.push("Material oder Steifigkeit")
                }
                if t.b <= 0. || !t.b.is_finite() || !t.flaeche && (t.h <= 0. || !t.h.is_finite()) {
                    l.push("Querschnitt")
                }
                if !gewichte.contains(t.id.as_str()) {
                    a.abgleich.push(t.id.clone())
                }
                if s.lasten.iter().any(|q| q.id == t.id && q.eigengewicht)
                    && t.wichte.is_none_or(|x| !x.is_finite() || x <= 0.)
                {
                    l.push("Wichte")
                }
            }
            if !l.is_empty() {
                for u in &l {
                    a.ursachen.entry((*u).to_owned()).or_default().push(t.id.clone());
                }
                problem(0, Some(&t.id), l.join(" · "));
            }
        }
        for q in &p.teile {
            if !ids.contains(q.token.as_str()) {
                problem(0, None, format!("{} · PLAN-Objekt fehlt in der Bilanz", q.token));
            }
        }
        let boden = tragend.iter().filter(|t| t.bettung.is_some()).count();
        if s.lager.is_empty() && s.linienlager.is_empty() && s.auflagerflaechen.is_empty() && boden == 0 {
            problem(1, None, "Keine Lagerung oder Bettung angesetzt.".into())
        }
        if s.faelle().is_empty() {
            problem(2, None, "Keine Basislasten vorhanden.".into())
        }
        if let Err(e) = crate::lastmanager::pruefen(s, p) {
            problem(2, None, e)
        }
        if let Err(e) = crate::lastmodelle::pruefen(s, p) {
            problem(2, None, e)
        }
        let klassiert = match &s.norm {
            None => "keine GZT-/GZG-Zuordnung".into(),
            Some(n) => match n.bilden(s) {
                Err(e) => {
                    problem(2, None, e);
                    "Kombinationen offen".into()
                }
                Ok(v) => format!(
                    "{} STR · {} GZG · {} weitere",
                    v.iter().filter(|f| f.kind == "ULS_STR").count(),
                    v.iter().filter(|f| f.kind.starts_with("SLS_")).count(),
                    v.iter().filter(|f| !f.kind.starts_with("SLS_") && f.kind != "ULS_STR").count()
                ),
            },
        };
        a.umfang = format!("{} Geschosse · {} Stäbe · {schalen} Flächen", geschosse.len(), tragend.len() - schalen);
        // STR-17: Vor der Bestätigung sichtbar.
        let annahmen = crate::vorgabe::annahmen(s);
        if annahmen > 0 {
            a.umfang.push_str(&format!(" · Annahmen aus PLAN: {annahmen}"));
        }
        a.lager = format!(
            "{} Punktlager · {} Linienlager · {boden} Bettungen · {} Versatzarme",
            s.lager.len(),
            s.linienlager.len(),
            s.arme.len()
        );
        a.lastfaelle =
            format!("{} Basisfälle · {} freie Kombinationen · {klassiert}", s.faelle().len(), s.kombinationen.len());
        a
    }
    pub(crate) fn aktualisieren(&mut self, s: &System, p: &Plan, key: &str) {
        if self.stand != key {
            let mut neu = Self::neu(s, p, key);
            neu.waende = std::mem::take(&mut self.waende);
            *self = neu;
        }
    }

    pub(crate) fn befund(&self, id: &str) -> Option<(String, String, Vec<String>)> {
        let gruppe = |grund: &str| {
            let ids = self.ursachen.get(grund)?;
            if !self.waende.contains_key(id) || !ids.iter().any(|k| k == id) {
                return None;
            }
            let keys = ids.iter().filter(|k| self.waende.contains_key(*k)).cloned().collect();
            Some((id.into(), grund.into(), keys))
        };
        if !self.grund.is_empty() {
            return gruppe(&self.grund);
        }
        gruppe("Tragfunktion").or_else(|| self.ursachen.keys().find_map(|g| gruppe(g)))
    }

    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        p: &Plan,
        key: &str,
        wahl: &mut Option<String>,
    ) -> Option<usize> {
        self.aktualisieren(s, p, key);
        let mut ziel = None;
        ui.strong("Gesamtmodell prüfen");
        for (seite, text) in [(0, &self.umfang), (1, &self.lager), (2, &self.lastfaelle)] {
            if ui.link(text).clicked() {
                ziel = Some(seite);
            }
        }
        if !self.luecken.is_empty() {
            ui.colored_label(WARNUNG, format!("{} offene Eingaben · zum Bearbeiten auswählen", self.luecken.len()));
            if !self.waende.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    use eframe::egui::{ComboBox, TextEdit};
                    ui.add(TextEdit::singleline(&mut self.suche).desired_width(118.).hint_text("z. B. W42"));
                    ComboBox::from_id_salt("Wandbefunde")
                        .selected_text(if self.grund.is_empty() { "Alle Befunde" } else { &self.grund })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.grund, String::new(), "Alle Befunde");
                            for (grund, ids) in &self.ursachen {
                                let n = ids.iter().filter(|k| self.waende.contains_key(*k)).count();
                                if n > 0 {
                                    ui.selectable_value(&mut self.grund, grund.clone(), format!("{grund} · {n} Wände"));
                                }
                            }
                        });
                    if ui.small_button("Zurücksetzen").clicked() {
                        self.grund.clear();
                        self.suche.clear();
                    }
                });
            }
            let suche = self.suche.trim().to_lowercase();
            eframe::egui::ScrollArea::vertical().id_salt("vorab-fehler").max_height(139.).show(ui, |ui| {
                let mut treffer = false;
                let mut sprung = None;
                for (i, id, text) in &self.luecken {
                    let wand = id.as_ref().and_then(|k| self.waende.get(k));
                    let name = wand.or(id.as_ref()).map_or("", String::as_str);
                    if !suche.is_empty()
                        && !name.to_lowercase().contains(&suche)
                        && !text.to_lowercase().contains(&suche)
                    {
                        continue;
                    }
                    if !self.grund.is_empty()
                        && (wand.is_none() || !self.ursachen[&self.grund].iter().any(|k| Some(k) == id.as_ref()))
                    {
                        continue;
                    }
                    treffer = true;
                    ui.horizontal_wrapped(|ui| {
                        if let (Some(w), Some(k)) = (wand, id) {
                            if ui.button(format!("{w} im Plan")).clicked() {
                                sprung = Some(k);
                            }
                        }
                        let label =
                            if name.is_empty() || wand.is_some() { text.clone() } else { format!("{name} · {text}") };
                        if ui.link(label).clicked() {
                            ziel = Some(*i);
                            if let Some(id) = id {
                                *wahl = Some(id.clone());
                            }
                        }
                    });
                }
                if let Some(k) = sprung {
                    self.sprung = self.befund(k);
                }
                if !treffer {
                    ui.label("Kein Treffer im Filter. Weitere Befunde bleiben offen.");
                }
            });
        }
        if !self.abgleich.is_empty() {
            ui.collapsing(format!("{} Teile ohne eigene Gewichtszeile",self.abgleich.len()),|ui|{
                ui.small("Eigengewicht, pauschale Lastansätze und Ausnahmen prüfen. Ein anderer Ansatz kann das Gewicht bereits enthalten.");
                for id in &self.abgleich{
                    if ui.link(id).clicked(){*wahl=Some(id.clone());ziel=Some(2)}
                }
            });
        }
        ui.small("Lager, Steifigkeiten, Lastpfade, Anschlussdetails und Stabilität am Bauwerk prüfen. Eine vollständige Eingabe allein bestätigt das Tragmodell nicht.");
        ui.separator();
        ziel
    }
}
