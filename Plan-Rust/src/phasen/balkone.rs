//! BIM-47 · Balkone, Loggien und Terrassen in Bestand, Rückbau und Neubau.
//!
//! Der festgehaltene Bestand nennt je Geschoss seine Balkone. Ein Bestand aus
//! einer älteren Datei tut das nicht. Dann bleibt offen, ob ein Balkon schon
//! steht, und er zählt weder als Rückbau noch als Neubau.
use super::*;
use crate::balkon::{Angabe, Balkon, Lage};

pub(super) const HINWEIS: &str =
    "Dieser Bestand wurde ohne Balkone festgehalten. Ob sie schon stehen oder neu sind, ist offen.";

/// Eine Zeile je Balkon und Zustand. Ein geänderter Balkon gilt wie eine
/// geänderte Wand als Rückbau und Neubau.
#[derive(Debug)]
pub(super) struct Zeile {
    pub stage: Stage,
    pub ix: usize,
    pub balkon: Balkon,
    pub reason: &'static str,
}
impl Zeile {
    pub fn label(&self) -> String {
        format!("{} · {}", self.balkon.titel(), self.reason)
    }
    pub fn amount(&self) -> String {
        format!("{:.3} m³", self.balkon.angabe.plattenvolumen())
    }
    fn gezeigt(&self, stage: Stage, mit_bestand: bool) -> bool {
        let bleibt = self.stage == Stock && self.reason == "bleibt";
        match stage {
            Compare => self.stage != Stock || mit_bestand && bleibt,
            Final => self.stage == Added || bleibt,
            _ => self.stage == stage || mit_bestand && stage != Stock && bleibt,
        }
    }
}

/// Gleicher Bau. Name, Lasten und das Ziel der Entwässerung ändern nichts am
/// Bauteil. Eine Angabe, die auf einer Seite noch offen ist, gilt nicht als
/// Änderung.
fn gleich(a: &Angabe, b: &Angabe) -> bool {
    fn passt<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
        a.is_none() || b.is_none() || a == b
    }
    let nah = |a: f64, b: f64| (a - b).abs() < 1e-7;
    let lage = |a: &Option<Lage>, b: &Option<Lage>| match (a, b) {
        (Some(Lage::Schicht { stoff: s, dicke: d }), Some(Lage::Schicht { stoff: t, dicke: e })) => {
            s == t && passt(*d, *e)
        }
        (a, b) => passt(a.as_ref(), b.as_ref()),
    };
    a.umriss.len() == b.umriss.len()
        && a.umriss.iter().zip(&b.umriss).all(|(p, q)| p.dist(*q) < 1e-7)
        && nah(a.oberkante, b.oberkante)
        && nah(a.dicke, b.dicke)
        && a.gefaelle == b.gefaelle
        && lage(&a.abdichtung, &b.abdichtung)
        && lage(&a.belag, &b.belag)
        && passt(a.gelaender.as_ref(), b.gelaender.as_ref())
        && passt(a.lagerung, b.lagerung)
        && passt(a.trennung, b.trennung)
        && passt(a.entwaesserung.as_ref().map(|e| e.weg), b.entwaesserung.as_ref().map(|e| e.weg))
}

impl Baseline {
    fn balkone(&self) -> BTreeMap<u32, (usize, &Floor, &Balkon)> {
        let je_geschoss = self.0.iter().enumerate();
        je_geschoss.flat_map(|(ix, f)| f.balkone.iter().flatten().map(move |b| (b.id, (ix, f, b)))).collect()
    }
    /// Das Geschoss steht im Stand, seine Balkone wurden aber nicht erfasst.
    fn balkone_offen(&self, uid: &str) -> bool {
        self.0.iter().any(|f| f.uid == uid && f.balkone.is_none())
    }
    pub(super) fn balkone_pruefen(&self) -> Result<(), String> {
        let mut nummern = BTreeSet::new();
        for b in self.0.iter().flat_map(|f| f.balkone.iter().flatten()) {
            if b.id == 0 || !nummern.insert(b.id) {
                return Err("Ein Balkon im Bestand ist doppelt oder ohne Kennung.".into());
            }
            b.angabe.pruefe(gebaeude::MAX_LEVELS).map_err(|e| format!("Bestand, {}: {e}", b.titel()))?;
        }
        Ok(())
    }
}

/// Zeilen aller Balkone und die Geschosse, in denen der Vergleich offen ist.
pub(super) fn vergleichen(old: &Baseline, new: &Baseline) -> (Vec<Zeile>, BTreeSet<usize>) {
    let (alt, neu) = (old.balkone(), new.balkone());
    let (mut rows, mut offen) = (Vec::new(), BTreeSet::new());
    for (seite, andere, gegen, stage) in [(&alt, &neu, new, Removed), (&neu, &alt, old, Added)] {
        for (id, &(ix, f, b)) in seite {
            if gegen.balkone_offen(&f.uid) {
                offen.insert(ix);
                continue;
            }
            let aehnlich = andere.get(id);
            let bleibt = aehnlich.is_some_and(|(_, g, x)| {
                f.uid == g.uid && (f.z - g.z).abs() < 1e-7 && gleich(&b.angabe, &x.angabe)
            });
            let mut zeile = |stage, reason| rows.push(Zeile { stage, ix, balkon: b.clone(), reason });
            if stage == Removed {
                let grund = match aehnlich {
                    Some(_) if bleibt => "bleibt",
                    Some(_) => "geändert",
                    None => "entfällt",
                };
                zeile(Stock, grund);
            }
            if !bleibt {
                let grund = match (aehnlich, stage) {
                    (Some(_), _) => "geändert",
                    (None, Added) => "neu",
                    (None, _) => "entfernt",
                };
                zeile(stage, grund);
            }
        }
    }
    rows.sort_by_key(|r| (r.ix, r.stage as u8, r.balkon.id));
    (rows, offen)
}

impl Report {
    /// Balkone zur Liste einer Phase.
    pub(super) fn balkonliste(&self, ix: usize, stage: Stage) -> impl Iterator<Item = &Zeile> {
        self.balkone.iter().filter(move |z| z.ix == ix && z.gezeigt(stage, false))
    }
    /// Umrisse der Balkone im Plan einer Phase. Der erste Punkt steht auch am Ende.
    pub(super) fn balkonumrisse(&self, ix: usize, stage: Stage) -> impl Iterator<Item = (Stage, &Zeile, Vec<Pt>)> {
        let hier = self.balkone.iter().filter(move |z| z.ix == ix && z.gezeigt(stage, true));
        hier.map(move |z| {
            let u = &z.balkon.angabe.umriss;
            (if stage == Final { Stock } else { z.stage }, z, u.iter().chain(u.first()).copied().collect())
        })
    }
    /// `None`, solange es in keinem Stand Balkone gibt.
    pub(super) fn balkon_csv(&self, book: &Book) -> Option<String> {
        if self.balkone.is_empty() && self.balkone_offen.is_empty() {
            return None;
        }
        let mut s = String::from("\u{feff}Phase;Ebene;Kennung;Name;Vorgang;Flaeche_m2;Dicke_m;Beton_m3\r\n");
        let zahl = |v: f64| format!("{v:.6}").replace('.', ",");
        for z in &self.balkone {
            let a = &z.balkon.angabe;
            let _ = write!(
                s,
                "{};{};{};{};{};{};{};{}\r\n",
                z.stage.title(),
                crate::kosten::quote(&book.level_name(z.ix)),
                z.balkon.kennung().text(),
                crate::kosten::quote(&a.name),
                z.reason,
                zahl(a.flaeche()),
                zahl(a.dicke),
                zahl(a.plattenvolumen())
            );
        }
        for ix in &self.balkone_offen {
            let _ = write!(s, "Offen;{};;;{};;;\r\n", crate::kosten::quote(&book.level_name(*ix)), crate::kosten::quote(HINWEIS));
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{detail, fensterprobe::balkonbild as probe};
    use serde_json::{json, Value};

    fn tu(p: &mut Plan, v: &Value) {
        probe::auftrag(v).ausfuehren(p).unwrap();
    }
    fn mit(mut v: Value, bauteil: Option<&str>, werte: &[(&str, Value)]) -> Value {
        if let Some(b) = bauteil {
            v["bauteil"] = json!(b);
        }
        for (k, w) in werte {
            v["angabe"][*k] = w.clone();
        }
        v
    }
    /// BK-01 im Erdgeschoss und BK-02 darüber stehen im Bestand.
    fn bestand() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        probe::laden(&mut p);
        tu(&mut p, &probe::sued());
        tu(&mut p, &probe::knapp());
        p.record_stock("Aufnahme").unwrap();
        p
    }
    /// BK-01 wird dicker, BK-03 kommt dazu, BK-02 entfällt.
    fn umbauen(p: &mut Plan) {
        tu(p, &mit(probe::sued(), Some("BK-01"), &[("dicke", json!(0.25))]));
        let umriss = json!([{"x": 12.0, "y": 12.15}, {"x": 15.0, "y": 12.15}, {"x": 15.0, "y": 13.65}, {"x": 12.0, "y": 13.65}]);
        tu(p, &mit(probe::knapp(), None, &[("name", json!("Neu")), ("ebene", json!(1)), ("umriss", umriss)]));
        tu(p, &json!({"auftrag": "entfernen", "bauteil": "BK-02"}));
    }
    fn vergleich(p: &Plan) -> Report {
        Report::compare(&p.book.phases, &Baseline::read(&p.doc, &p.book))
    }
    #[track_caller]
    fn zeilen(q: &Report, soll: &[(Stage, usize, u32, &str, f64)]) {
        let ist: Vec<_> = q.balkone.iter().map(|z| (z.stage, z.ix, z.balkon.id, z.reason)).collect();
        assert_eq!(ist, soll.iter().map(|s| (s.0, s.1, s.2, s.3)).collect::<Vec<_>>());
        for (z, s) in q.balkone.iter().zip(soll) {
            let v = z.balkon.angabe.plattenvolumen();
            assert!((v - s.4).abs() < 1e-9, "{}: {v} statt {}", z.label(), s.4);
        }
    }
    const UMBAU: [(Stage, usize, u32, &str, f64); 6] = [
        (Stock, 1, 1, "geändert", 1.3104),
        (Removed, 1, 1, "geändert", 1.3104),
        (Added, 1, 1, "geändert", 1.6704),
        (Added, 1, 3, "neu", 0.9),
        (Stock, 2, 2, "entfällt", 1.44),
        (Removed, 2, 2, "entfernt", 1.44),
    ];

    #[test]
    fn balkone_in_bestand_rueckbau_und_neubau() {
        let mut p = bestand();
        zeilen(&vergleich(&p), &[(Stock, 1, 1, "bleibt", 1.3104), (Stock, 2, 2, "bleibt", 1.44)]);
        umbauen(&mut p);
        let q = vergleich(&p);
        zeilen(&q, &UMBAU);
        assert!(q.balkone_offen.is_empty());
        // Wände und Öffnungen sind davon nicht berührt.
        assert!(q.rows.iter().all(|r| r.stage == Stock && r.reason == "bleibt"));

        // Pläne und Liste.
        let bunt = q.svg(1, Compare, &p.book);
        assert!(bunt.contains("BK-01") && bunt.contains("BK-03") && bunt.contains("#ffd000") && bunt.contains("#cf1e25"));
        let fertig = q.svg(2, Final, &p.book);
        assert!(!fertig.contains("BK-02"));
        let csv = q.balkon_csv(&p.book).unwrap();
        assert_eq!(csv.lines().count(), 7);
        assert!(csv.contains("7,200000;0,250000;1,670400"), "{csv}");
        assert!(q.files(&p.book).iter().any(|f| f.0 == "Balkone.csv"));

        // Speichern und Öffnen, danach die letzte Änderung zurück.
        let (d, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert!(b.phases == p.book.phases);
        zeilen(&Report::compare(&b.phases, &Baseline::read(&d, &b)), &UMBAU);
        p.history(false);
        let q = vergleich(&p);
        assert!(q.balkone.iter().any(|z| z.balkon.id == 2 && z.reason == "bleibt"));
    }

    #[test]
    fn nachgetragene_angaben_sind_kein_umbau() {
        let mut p = bestand();
        let belag = json!({"art": "schicht", "stoff": "Prüfplatten", "dicke": 0.04});
        tu(&mut p, &mit(probe::knapp(), Some("BK-02"), &[("name", json!("Hof")), ("belag", belag.clone())]));
        zeilen(&vergleich(&p), &[(Stock, 1, 1, "bleibt", 1.3104), (Stock, 2, 2, "bleibt", 1.44)]);
        // Mit dem Belag im Bestand ist ein anderer Belag eine Änderung.
        p.record_stock("Aufnahme 2").unwrap();
        let mut anders = belag;
        anders["stoff"] = json!("Holzrost");
        tu(&mut p, &mit(probe::knapp(), Some("BK-02"), &[("belag", anders)]));
        assert!(vergleich(&p).balkone.iter().any(|z| z.balkon.id == 2 && z.stage == Added));
    }

    #[test]
    fn aelterer_bestand_laesst_die_balkone_offen() {
        let mut p = bestand();
        p.book.phases.0.iter_mut().for_each(|f| f.balkone = None);
        let (d, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert!(b.phases == p.book.phases);
        let q = Report::compare(&b.phases, &Baseline::read(&d, &b));
        assert!(q.balkone.is_empty());
        assert_eq!(q.balkone_offen, BTreeSet::from([1, 2]));
        assert!(q.balkon_csv(&b).unwrap().contains(HINWEIS));
    }

    #[test]
    fn variante_bringt_ihre_balkone_mit() {
        let mut p = bestand();
        let nummer = p.variante_merken("Mit zwei Balkonen").unwrap();
        umbauen(&mut p);
        p.variante_uebernehmen(nummer).unwrap();
        assert_eq!(p.book.balkone.liste.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert!((p.book.balkone.liste[&1].angabe.dicke - 0.2).abs() < 1e-9);
        p.history(false);
        assert_eq!(p.book.balkone.liste.keys().copied().collect::<Vec<_>>(), [1, 3]);
        // Ein älterer Stand nennt keine Balkone, die heutigen bleiben stehen.
        p.book.renovation.as_mut().unwrap().states[0].balkone = None;
        p.variante_uebernehmen(nummer).unwrap();
        assert_eq!(p.book.balkone.liste.keys().copied().collect::<Vec<_>>(), [1, 3]);
    }
}
