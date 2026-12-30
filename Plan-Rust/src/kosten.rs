//! Bereich „Baukosten“ mit der Übersicht über das ganze Gebäude (KOS-02) und
//! den Einzelpreisen für Wandmaterial, Öffnungen und Rückbau (MEN-01).
//! Projektregel zum Übermessen kleiner Öffnungen, kein normativer Rechenansatz.
use crate::{app::*, ausgabe, detail::Book, detail_ui::button, kern::Doc, kostenfortschreibung, leistungsverzeichnis::Angaben, mitrechnung::kosten::{Ansaetze, Dienst, Uebersicht}};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Costs {
    rates: BTreeMap<String, Rate>,
    /// KOS-02 · Zuordnung zu Preispositionen je Bauteiltyp und Aufschläge.
    #[serde(skip_serializing_if = "Ansaetze::is_empty")]
    pub(crate) gebaeude: Ansaetze,
    /// PLN-09 · Eigene Texte, Gewerke und Stände des Leistungsverzeichnisses.
    #[serde(skip_serializing_if = "Angaben::is_empty")]
    pub(crate) leistungen: Angaben,
    /// PLN-10 · Budget und eingetragene Wechselkurse.
    #[serde(skip_serializing_if = "kostenfortschreibung::Angaben::is_empty")]
    pub(crate) fortschreibung: kostenfortschreibung::Angaben,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rate {
    pub unit: Option<f64>,
    pub currency: String,
    pub date: String,
    pub source: String,
    pub threshold: f64,
}
fn date_ok(v: &str) -> bool {
    let b = v.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y = v[..4].parse::<usize>().unwrap();
    let m = v[5..7].parse::<usize>().unwrap();
    let d = v[8..].parse::<usize>().unwrap();
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    y >= 1900
        && m > 0
        && m <= 12
        && d >= 1
        && d <= [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][m - 1]
}
/// Abrechnungsmenge: Geometrie plus übermessene Öffnungen mal Schichtdicke.
pub(crate) fn abrechnung(basis: f64, oeffnungen: &[(u32, f64)], tiefe: f64, r: &Rate) -> f64 {
    basis + oeffnungen.iter().filter(|(_, a)| *a <= r.threshold).map(|(_, a)| a * tiefe).sum::<f64>()
}
/// Dauerhafte Schlüssel der Einzelpreise. Die Mengenliste (KOS-02) nutzt dieselben.
pub(crate) fn oeffnungsschluessel(b: &Book, id: u32) -> String {
    format!("open/{}", b.identity.key(&format!("item/{id}")))
}
pub(crate) fn schichtschluessel(b: &Book, m: &crate::schichten::Menge, seen: &mut BTreeMap<String, u32>) -> String {
    let k = format!("{}/{}/{:.3}", b.identity.key(&format!("item/{}", m.wall)), m.material, m.mm);
    let occurrence = seen.entry(k.clone()).or_insert(0_u32);
    *occurrence += 1;
    format!("layer/{k}/{occurrence}")
}
pub(crate) fn rueckbauschluessel(kennung: &str, id: u32) -> String {
    format!("remove/{kennung}/{id}")
}
impl Rate {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.unit.is_some_and(|v| !(0.0..=1e8).contains(&v))
            || !(0.0..=1000.).contains(&self.threshold)
        {
            return Err("Preis oder Öffnungsgrenze prüfen.".into());
        }
        if self.source.len() > 500
            || self.source.chars().any(char::is_control)
            || self.date.len() > 10
            || self.currency.len() > 3
        {
            return Err("Quellenangabe prüfen.".into());
        }
        if self.unit.is_some()
            && (self.source.trim().is_empty()
                || !date_ok(&self.date)
                || self.currency.len() != 3
                || !self.currency.bytes().all(|x| x.is_ascii_uppercase()))
        {
            return Err(
                "Für den Preis fehlen Quelle, Währung oder gültiges Datum (JJJJ-MM-TT).".into(),
            );
        }
        Ok(())
    }
}
impl Costs {
    pub(crate) fn rates(&self) -> &BTreeMap<String, Rate> {
        &self.rates
    }
    pub fn is_empty(&self) -> bool {
        self.rates.is_empty() && self.gebaeude.is_empty() && self.leistungen.is_empty() && self.fortschreibung.is_empty()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.rates.len() > 50000 {
            return Err("Zu viele Preispositionen.".into());
        }
        for (k, v) in &self.rates {
            if k.len() > 500 || k.is_empty() {
                return Err("Ungültige Preisposition.".into());
            }
            v.check()?;
        }
        self.gebaeude.pruefe()?;
        self.leistungen.pruefe()?;
        self.fortschreibung.pruefe()
    }
}
#[derive(Clone, Debug)]
struct Row {
    key: String,
    ix: usize,
    id: u32,
    label: String,
    unit: &'static str,
    base: f64,
    openings: Vec<(u32, f64)>,
    depth: f64,
    phase: usize,
    note: String,
}
impl Row {
    fn billed(&self, r: &Rate) -> f64 {
        abrechnung(self.base, &self.openings, self.depth, r)
    }
    fn charge(&self, r: &Rate) -> Option<f64> {
        r.check().ok()?;
        Some((self.billed(r) * r.unit? * 100.).round() / 100.)
    }
    fn rate(&self, c: &Costs) -> Rate {
        c.rates.get(&self.key).cloned().unwrap_or_else(|| Rate {
            currency: "EUR".into(),
            ..Default::default()
        })
    }
}
const PHASE: [&str; 3] = ["Wandschichten", "Öffnungen", "Rückbau"];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Position {
    pub key: String,
    pub id: u32,
    pub label: String,
    pub volume: f64,
    pub mm: f64,
    pub area: f64,
    pub edge: bool,
    pub opening: bool,
    pub billed: f64,
    pub rate: Rate,
    pub charge: Option<f64>,
}
impl Position {
    fn new(row: &Row, b: &Book, area: f64) -> Self {
        let rate = row.rate(&b.costs);
        Self {
            key: row.key.clone(),
            id: row.id,
            label: row.label.clone(),
            volume: if row.phase == 0 { row.base } else { 0. },
            mm: row.depth * 1000.,
            area,
            edge: row.phase == 0 && row.openings.is_empty(),
            opening: row.phase == 1,
            billed: row.billed(&rate),
            charge: row.charge(&rate),
            rate,
        }
    }
    pub fn valid(&self) -> bool {
        self.key.len() <= 500
            && self.label.len() <= 200
            && self.rate.check().is_ok()
            && [self.mm, self.area, self.billed, self.volume]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.)
    }
    pub fn priced(&self, c: &Costs) -> bool {
        c.rates.get(&self.key).map_or_else(
            || {
                self.rate
                    == Rate {
                        currency: "EUR".into(),
                        ..Default::default()
                    }
            },
            |r| r == &self.rate,
        )
    }
    pub fn adjust(&mut self, c: &Costs, holes: &[(u32, f64)]) {
        let row = Row {
            key: self.key.clone(),
            ix: 0,
            id: self.id,
            label: self.label.clone(),
            unit: if self.opening { "Stk." } else { "m³" },
            base: if self.opening { 1. } else { self.volume },
            depth: self.mm / 1000.,
            openings: if self.edge || self.opening {
                vec![]
            } else {
                holes.to_vec()
            },
            phase: usize::from(self.opening),
            note: String::new(),
        };
        self.rate = row.rate(c);
        self.billed = row.billed(&self.rate);
        self.charge = row.charge(&self.rate);
    }
}
fn opening_row(v: &crate::kern::Item, b: &Book, ix: usize, area: f64) -> Row {
    Row {
        key: oeffnungsschluessel(b, v.id),
        ix,
        id: v.id,
        label: name(v.kind).into(),
        unit: "Stk.",
        base: 1.,
        openings: vec![],
        depth: 0.,
        phase: 1,
        note: format!("Wand {} · {:.3} m²", v.host, area),
    }
}
fn layer_row(
    m: &crate::schichten::Menge,
    b: &Book,
    ix: usize,
    seen: &mut BTreeMap<String, u32>,
    holes: &[(u32, f64)],
) -> Row {
    let edge = m.edge_band;
    Row {
        key: schichtschluessel(b, m, seen),
        ix,
        id: m.wall,
        label: if matches!(m.material, "Stahlständer" | "Holz-Beton-Verbund") {
            format!("{} · Systemvolumen", m.material)
        } else {
            m.material.into()
        },
        unit: "m³",
        base: m.volume,
        openings: if edge { vec![] } else { holes.to_vec() },
        depth: m.mm / 1000.,
        phase: 0,
        note: format!(
            "{} mm · {:.3} m² · {}",
            m.mm,
            m.area,
            if m.confirmed { "Detail" } else { "Entwurf" }
        ),
    }
}
pub(crate) fn for_wall(
    b: &Book,
    ix: usize,
    openings: &[&crate::kern::Item],
    layers: &[crate::schichten::Menge],
) -> Vec<Position> {
    let mut list = Vec::new();
    let mut holes = Vec::new();
    for v in openings {
        let area = v.a.dist(v.b) * v.height;
        holes.push((v.id, area));
        list.push(Position::new(&opening_row(v, b, ix, area), b, area));
    }
    let mut seen = BTreeMap::new();
    for m in layers {
        let mut p = Position::new(&layer_row(m, b, ix, &mut seen, &holes), b, m.area);
        p.edge = m.edge_band;
        list.push(p);
    }
    list
}
#[cfg(test)]
pub(crate) fn check_wall(d: &Doc, b: &Book, rows_seen: &[Position]) {
    let all = rows(d, b)
        .into_iter()
        .map(|r| (r.key.clone(), r))
        .collect::<BTreeMap<_, _>>();
    for p in rows_seen {
        let item = &all[&p.key];
        let rate = item.rate(&b.costs);
        assert_eq!(item.billed(&rate), p.billed);
        assert_eq!(item.charge(&rate), p.charge);
        assert_eq!(rate, p.rate);
    }
}
pub(crate) fn set_price(c: &mut Costs, key: &str, v: f64) {
    c.rates.insert(
        key.into(),
        Rate {
            unit: Some(v),
            threshold: 2.5,
            currency: "EUR".into(),
            source: "Interne Rechenprobe".into(),
            date: "2026-12-12".into(),
        },
    );
}
fn rows(d: &Doc, b: &Book) -> Vec<Row> {
    let mut list = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        let mut holes = BTreeMap::<u32, Vec<_>>::new();
        for v in floor.items.iter().filter(|v| v.kind.is_opening()) {
            let area = v.a.dist(v.b) * v.height;
            holes.entry(v.host).or_default().push((v.id, area));
            list.push(opening_row(v, b, ix, area));
        }
        let mut seen = BTreeMap::new();
        for m in crate::schichten::mengen(floor, b) {
            list.push(layer_row(
                &m,
                b,
                ix,
                &mut seen,
                holes.get(&m.wall).map_or(&[], Vec::as_slice),
            ));
        }
    }
    for (ix, id, key, label, base) in crate::phasen::demolition(d, b) {
        list.push(Row {
            key: rueckbauschluessel(&key, id),
            ix,
            id,
            label,
            unit: "m³",
            base,
            openings: vec![],
            depth: 0.,
            phase: 2,
            note: "Rückbau auf Wandachse".into(),
        });
    }
    list.sort_by_key(|r| (r.phase, r.ix, r.id));
    list
}
fn number(v: f64) -> String {
    format!("{v:.5}").replace('.', ",")
}
pub(crate) fn quote(v: &str) -> String {
    format!(
        "\"{}{}\"",
        if v.trim_start().starts_with(['=', '+', '-', '@']) {
            "'"
        } else {
            ""
        },
        v.replace('"', "\"\"")
    )
}
fn publish(items: &[Row], costs: &Costs, book: &Book) -> Result<ausgabe::Files, String> {
    costs.validate()?;
    let mut csv=String::from("\u{feff}Gruppe;Geschoss;Nr;Position;Einheit;Geometrie;Abrechnung;Übermessung_bis_m2;Einzelpreis;Währung;Summe;Quelle;Datum;Objektschlüssel;Öffnungen;Basis\r\n");
    for r in items {
        let v = r.rate(costs);
        let inputs = r
            .openings
            .iter()
            .map(|(id, a)| format!("{id} = {} m²", number(*a)))
            .collect::<Vec<_>>()
            .join(" | ");
        let _ = write!(
            csv,
            "{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}\r\n",
            PHASE[r.phase],
            quote(&book.level_name(r.ix)),
            r.id,
            quote(&r.label),
            r.unit,
            number(r.base),
            number(r.billed(&v)),
            number(v.threshold),
            v.unit.map(number).unwrap_or_else(|| "offen".into()),
            quote(&v.currency),
            r.charge(&v).map(number).unwrap_or_default(),
            quote(&v.source),
            quote(&v.date),
            quote(&r.key),
            quote(&inputs),
            quote(&r.note)
        );
    }
    Ok(vec![("Kosten.csv".into(),csv.into_bytes()),("Mengenansatz.txt".into(),"Die Wandschichten zeigen den gesamten aktuellen Modellstand, nicht ausschließlich neu errichtete Wände. Schichtvolumen einschließlich modellierter Stöße und Rücksprünge. Bei aktivierter Projektregel wird je betroffener Schicht für Öffnungen bis zur erfassten Grenze die Rechteckfläche mal Nennstärke zum geometrischen Volumen addiert. Die Geometrie bleibt unverändert. Rückbau separat nach Wandachse. Beträge werden je Position auf zwei Dezimalstellen gerundet. Keine Währungsumrechnung. Ohne Preis bleibt der Betrag offen.".as_bytes().to_vec())])
}
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    base: Option<(Doc, Book)>,
    draft: Costs,
    items: Vec<Row>,
    sel: usize,
    phase: usize,
    note: String,
    /// KOS-02 · Übersicht über das ganze Gebäude statt der Einzelpreise.
    gebaeude: bool,
    uebersicht: Uebersicht,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.base
            .as_ref()
            .is_some_and(|(_, b)| self.draft != b.costs)
    }
}
impl Plan {
    pub fn open_costs(&mut self) {
        *self.costs = Editor {
            open: true,
            base: Some((self.doc.clone(), self.book.clone())),
            draft: self.book.costs.clone(),
            items: rows(&self.doc, &self.book),
            gebaeude: true,
            uebersicht: Uebersicht::neu(&self.doc, &self.book),
            ..Default::default()
        };
    }
    /// KI-15: Öffnet die Baukosten mit einem Entwurf zum Prüfen und Ändern.
    pub(crate) fn kosten_entwurf(&mut self, f: impl FnOnce(&mut Costs) -> Result<(), String>) -> Result<(), String> {
        let mut entwurf = self.book.costs.clone();
        f(&mut entwurf)?;
        self.open_costs();
        self.costs.draft = entwurf;
        Ok(())
    }
    pub fn sample_costs(&mut self) {
        self.sample_workshop();
        self.open_costs();
        self.costs.gebaeude = false;
        if let Some(first) = self.costs.items.iter().find(|r| r.phase == 0) {
            let id = first.id;
            for (k, r) in self
                .costs
                .items
                .iter()
                .filter(|r| r.phase == 0 && r.id == id)
                .enumerate()
            {
                self.costs.draft.rates.insert(
                    r.key.clone(),
                    Rate {
                        unit: Some(88. + k as f64 * 14.),
                        currency: "EUR".into(),
                        date: "2026-12-12".into(),
                        source: "Synthetischer Übungspreis".into(),
                        threshold: 0.,
                    },
                );
            }
        }
    }
    pub fn costs_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.costs);
        let mut close = false;
        let mut save = false;
        let mut export = false;
        let mut sprung = None;
        let width = crate::bereich::breite(c, 676.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("prices"), 246., 284.);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("prices"),|ui|{
            ui.set_width(width);
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, "Baukosten"));ui.separator();
                if ui.selectable_label(e.gebaeude,"Übersicht").clicked(){e.gebaeude=true;}
                for (i,t) in PHASE.iter().enumerate(){if ui.selectable_label(!e.gebaeude&&e.phase==i,*t).clicked(){e.gebaeude=false;e.phase=i;e.sel=e.items.iter().position(|v|v.phase==i).unwrap_or(usize::MAX);}}
            });
            ui.separator();
            if e.gebaeude{
                let mut dienst=Dienst{konto:&self.konto,server:&mut self.server};
                sprung=e.uebersicht.zeigen(ui,&mut e.draft,&self.book,&mut dienst,(width,h));
            }else{
            let mut missing=0;let mut totals=BTreeMap::new();
            for row in e.items.iter().filter(|r|r.phase==e.phase){let rate=row.rate(&e.draft);if let Some(value)=row.charge(&rate){*totals.entry(rate.currency).or_insert(0.)+=value;}else{missing+=1;}}
            let summary=totals.iter().map(|(k,v)|format!("{v:.2} {k}")).collect::<Vec<_>>().join("   ·   ");
            ui.horizontal(|ui|{
                ui.label(bold(format!("{} offene Preise",missing),15.).color(if missing>0{RED}else{TEAL}));
                if !summary.is_empty(){ui.label(bold(format!("    Teilsummen    {summary}"),15.));}
            });
            ui.horizontal(|ui|{
                ui.allocate_ui_with_layout(vec2(width-352.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::both().id_salt(("prices",e.phase)).max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        Grid::new("costs.rows").min_col_width(32.).striped(true).spacing(vec2(12.,9.)).show(ui,|ui|{
                            for label in ["Objekt","Position","Geometrie","Abrechnung","Betrag"]{ui.label(bold(label,13.));}ui.end_row();
                            for(i,r)in e.items.iter().enumerate().filter(|(_,v)|v.phase==e.phase){
                                let rate=r.rate(&e.draft);
                                let id=format!("{} · {}",self.book.level_name(r.ix),r.id);
                                if ui.selectable_label(i==e.sel,txt(id)).clicked(){e.sel=i;}
                                if ui.selectable_label(i==e.sel,txt(&r.label)).clicked(){e.sel=i;}
                                ui.label(txt(format!("{:.3} {}",r.base,r.unit)));
                                ui.label(txt(format!("{:.3}",r.billed(&rate))));
                                ui.label(match r.charge(&rate){Some(v)=>bold(format!("{v:.2} {}",rate.currency),13.).color(TEAL),None=>txt("offen").color(RED)});
                                ui.end_row();
                            }
                        });
                    });
                });
                ui.allocate_ui_with_layout(vec2(338.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt("price.one").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        let Some(r)=e.items.get(e.sel).filter(|r|r.phase==e.phase)else{ui.label(txt(if e.phase==2{"Einen Bestand festhalten und den Entwurf ändern."}else{"Keine Positionen."}));return};
                        ui.label(bold(format!("{} · Nr. {} · {}",self.book.level_name(r.ix),r.id,r.label),16.));
                        ui.label(txt(&r.note));ui.separator();
                        let mut v=r.rate(&e.draft);let prior=v.clone();
                        let mut active=v.unit.is_some();
                        if ui.checkbox(&mut active,"Preis ansetzen").changed(){v.unit=active.then_some(0.);}
                        if let Some(unit)=&mut v.unit{
                            ui.horizontal(|ui|{ui.add(DragValue::new(unit).speed(0.1).range(0.0..=1e8).suffix(format!(" je {}",r.unit)));ui.add(TextEdit::singleline(&mut v.currency).char_limit(3).desired_width(46.));});
                            ui.label(txt("Quelle und Preisstand"));
                            ui.add(TextEdit::singleline(&mut v.source).desired_width(302.).hint_text("z. B. Angebot und Position"));
                            ui.add(TextEdit::singleline(&mut v.date).desired_width(138.).hint_text("JJJJ-MM-TT"));
                        }
                        if !r.openings.is_empty(){
                            ui.separator();ui.label(bold("Öffnungen übermessen bis",14.));
                            ui.add(DragValue::new(&mut v.threshold).range(0.0..=1000.).speed(0.01).suffix(" m²"));
                            for(id,a)in &r.openings{ui.label(txt(format!("Nr. {id}   ·   {a:.3} m²    {}",if *a<=v.threshold{"übermessen"}else{"abgezogen"})));}
                        }
                        ui.label(bold(format!("Abrechnung   {:.3} {}",r.billed(&v),r.unit),15.).color(TEAL));
                        if let Err(m)=v.check(){ui.label(txt(m).color(RED));}
                        if v!=prior{e.draft.rates.insert(r.key.clone(),v.clone());}
                        if ui.button("Preis für gleiches Material übernehmen").clicked(){
                            let mut count=0;
                            for x in e.items.iter().filter(|x|x.label==r.label&&x.phase==r.phase&&x.unit==r.unit&&x.depth==r.depth){let mut old=x.rate(&e.draft);old.unit=v.unit;old.source=v.source.clone();old.date=v.date.clone();old.currency=v.currency.clone();e.draft.rates.insert(x.key.clone(),old);count+=1;}
                            e.note=format!("{count} Positionen im Entwurf. Die Regeln für Öffnungen bleiben einzeln erhalten.");
                        }
                    });
                });
            });
            }
            ui.separator();
            ui.add(Label::new(txt(if e.note.is_empty()&&e.gebaeude{"Schätzung aus dem Modell. Sie ersetzt kein Angebot."}else if e.note.is_empty(){"Wandschichten zeigen den gesamten aktuellen Stand. Alle Preise und Öffnungsgrenzen sind eigene Projektannahmen."}else{&e.note})).truncate()).on_hover_text(&e.note);
            ui.horizontal(|ui|{
                export=button(ui,196.,"Einzelpreise als CSV",false).clicked();
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    save=ui.add_enabled_ui(e.pending(),|ui|button(ui,168.,"Übernehmen",true)).inner.clicked();
                    close=button(ui,125.,if e.pending(){"Verwerfen"}else{"Schließen"},false).clicked();
                });
            });
        });
        if export {
            match publish(&e.items, &e.draft, &self.book) {
                Err(err) => e.note = err,
                Ok(files) => {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        e.note = match ausgabe::save_folder(&p, "Kosten", files) {
                            Ok(p) => format!("Gesichert in {}", p.display()),
                            Err(err) => err,
                        }
                    }
                }
            }
        }
        if save {
            let result = e.draft.validate().and_then(|_| {
                if !e
                    .base
                    .as_ref()
                    .is_some_and(|(d, b)| d == &self.doc && b == &self.book)
                {
                    return Err("Modell geändert. Mengen neu öffnen.".into());
                }
                let mut b = self.book.clone();
                b.costs = e.draft.clone();
                self.try_commit_all(self.doc.clone(), b, false)
            });
            match result {
                Ok(()) => {
                    self.note("Kostenansätze übernommen.", false);
                    return;
                }
                Err(err) => e.note = err,
            }
        }
        if !close && (!modal.should_close() || e.pending()) {
            self.costs = e;
        }
        if let Some((ix, id)) = sprung {
            self.gehe_zu(c, crate::einstieg::Action::Focus(ix, id));
        }
    }
}
#[cfg(test)]
mod tests;
