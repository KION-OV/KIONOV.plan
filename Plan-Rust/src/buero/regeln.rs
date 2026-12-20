use super::*;
// Ein lokaler Eintrag ist nur eine Arbeitsnotiz. Es gibt bewusst weder
// ein "bestätigt"-Bit noch ein aus solchen Angaben aktivierbares Prüfprofil.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Source {
    jurisdiction: String,
    source: String,
    licence: String,
    edition: String,
    start: String,
    end: String,
    exceptions: String,
    role: String,
}
const LABELS: [(&str, &str); 8] = [
    ("Geltungsbereich", "Ambito territoriale"),
    ("Quelle und Stelle", "Fonte e riferimento"),
    ("Lizenz", "Licenza"),
    ("Fassung", "Edizione"),
    ("Gültig ab", "Valida dal"),
    ("Gültig bis", "Valida fino al"),
    ("Ausnahmen", "Eccezioni"),
    ("Prüferrolle", "Ruolo del revisore"),
];
pub(super) fn title(i: usize, it: bool) -> &'static str {
    if i == 0 {
        if it {
            "Foro grezzo porta"
        } else {
            "Türrohöffnung"
        }
    } else if it {
        "Davanzale da pavimento finito"
    } else {
        "Brüstung ab Fertigboden"
    }
}
impl Source {
    pub(super) fn fields(&self) -> [(&'static str, &'static str, &str); 8] {
        let v = [
            &self.jurisdiction,
            &self.source,
            &self.licence,
            &self.edition,
            &self.start,
            &self.end,
            &self.exceptions,
            &self.role,
        ];
        std::array::from_fn(|i| (LABELS[i].0, LABELS[i].1, v[i].as_str()))
    }
    pub(super) fn validate(&self) -> Result<(), String> {
        for (_, _, s) in self.fields() {
            check(s, 220)?;
        }
        for d in [&self.start, &self.end] {
            if !d.is_empty() && !date_ok(d) {
                return Err("Datum als JJJJ-MM-TT / Data AAAA-MM-GG.".into());
            }
        }
        if !self.start.is_empty() && !self.end.is_empty() && self.end < self.start {
            return Err("Zeitraum prüfen / Verificare le date.".into());
        }
        Ok(())
    }
    pub(super) fn missing(&self) -> usize {
        self.fields()
            .into_iter()
            .filter(|(_, _, s)| s.trim().is_empty())
            .count()
    }
    pub(super) fn form(&mut self, ui: &mut Ui, it: bool) {
        Grid::new("source-meta")
            .num_columns(2)
            .spacing(vec2(7., 6.))
            .show(ui, |ui| {
                for (i, s) in [
                    &mut self.jurisdiction,
                    &mut self.source,
                    &mut self.licence,
                    &mut self.edition,
                    &mut self.start,
                    &mut self.end,
                    &mut self.exceptions,
                    &mut self.role,
                ]
                .into_iter()
                .enumerate()
                {
                    ui.label(txt(if it { LABELS[i].1 } else { LABELS[i].0 }));
                    let date = i == 4 || i == 5;
                    let tip = match (it, date) {
                        (true, true) => "AAAA-MM-GG",
                        (false, true) => "JJJJ-MM-TT",
                        (true, false) => "da verificare",
                        (false, false) => "offen",
                    };
                    ui.add(
                        TextEdit::singleline(s)
                            .desired_width(234.)
                            .char_limit(if date { 10 } else { 220 })
                            .hint_text(tip),
                    );
                    ui.end_row();
                }
            });
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Resultat {
    Above,
    Equal,
    Below,
    Unknown,
}
pub(super) fn compare(mm: Option<f64>, target: u32) -> Resultat {
    match mm {
        Some(v) if v.is_finite() && v >= 0. && target > 0 => {
            let gap = v - f64::from(target);
            if gap.abs() <= 1e-6 {
                Resultat::Equal
            } else if gap < 0. {
                Resultat::Below
            } else {
                Resultat::Above
            }
        }
        _ => Resultat::Unknown,
    }
}
pub(super) fn summary(ui: &mut Ui, doc: &Doc, b: &Book, d: &Draft, i: usize, it: bool) {
    let target = if i == 0 {
        d.meta.door_mm
    } else {
        d.meta.sill_mm
    };
    let mut total = 0;
    let mut under = 0;
    let mut equal = 0;
    let mut unknown = 0;
    let mut examples = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        for obj in &floor.items {
            let value = match (obj.kind, i) {
                (Kind::Door, 0) => obj.a.dist(obj.b) * 1000.,
                (Kind::Window, 1) => obj.sill * 1000.,
                _ => continue,
            };
            total += 1;
            match compare(Some(value), target) {
                Resultat::Below => {
                    under += 1;
                    if examples.len() < 3 {
                        examples.push(format!(
                            "{}-{:02}   {} < {}",
                            if i == 0 { "T" } else { "F" },
                            obj.id,
                            d.office.length(value),
                            d.office.length(target as f64)
                        ));
                    }
                }
                Resultat::Equal => equal += 1,
                Resultat::Unknown => unknown += 1,
                Resultat::Above => (),
            }
        }
    }
    ui.label(bold(title(i, it), 14.));
    if total == 0 || unknown > 0 || target == 0 {
        ui.label(txt(if it {
            "Non verificabile · manca la misura o l'obiettivo."
        } else {
            "Nicht prüfbar · Bezug oder Ziel fehlt."
        }));
    } else {
        ui.label(txt(if it {
            format!("{total} elementi · {under} sotto · {equal} al limite")
        } else {
            format!("{total} Bauteile · {under} darunter · {equal} am Zielwert")
        }));
        for s in examples {
            ui.label(txt(s).color(RED));
        }
    }
}
