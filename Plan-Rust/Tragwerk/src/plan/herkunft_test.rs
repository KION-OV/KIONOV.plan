//! STR-11 · Dasselbe synthetische Projekt einmal als Datei geöffnet und einmal
//! aus dem Speicher gelesen. Beide Wege müssen sich gleich verhalten.
use super::*;
use crate::{
    bilanz::Rolle,
    gebaeude::{Ansatz, Art, Eingabe},
    plan::{uebergabe_test, Plan},
    planpunkt::{Punkt, Zuordnung},
    system::{Lager, Last, System},
    Abbild,
};
use rusqlite::params;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

const BELEG: &str = "Synthetische Prüfannahme zum Softwarevergleich.";

/// Schreibt ein Projekt im Format von PLAN. Nur für diese Tests.
fn schreiben(path: &Path, bild: &Abbild) {
    let img = Image {
        project: bild.project.clone(),
        rows: bild.rows.clone(),
    };
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
        .unwrap();
    for (token, r) in &img.rows {
        db.execute(
            "INSERT INTO objects VALUES(?1,?2,?3,?4,?5,?6)",
            params![token, r.floor, r.local, r.class, r.host, r.payload],
        )
        .unwrap();
    }
    let (content, n) = (img.content(), img.rows.len());
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,?3,?3,0)",
        params![content, digest(1, "", &content, n, n, 0), n],
    )
    .unwrap();
}
/// Beide Betriebsarten mit gleichem Inhalt. Die Datei verschwindet am Ende.
pub(crate) struct Paar {
    pub datei: Plan,
    pub speicher: Plan,
    weg: PathBuf,
}
impl Paar {
    pub fn neu() -> Self {
        static NUMMER: AtomicUsize = AtomicUsize::new(0);
        let mut bild = uebergabe_test::bild(json!({}));
        let mut projekt: Value = serde_json::from_slice(&bild.project).unwrap();
        projekt["levels"] = json!([[1, 3, 4], [2]]);
        bild.project = serde_json::to_vec(&projekt).unwrap();
        for (id, art) in [(3_u32, "line"), (4, "circle")] {
            let payload = json!({"item":{"id":id,"kind":art,"a":{"x":1,"y":1},"b":{"x":2,"y":2},"thick":0,"height":0,"sill":0,"host":0}});
            bild.rows.insert(
                format!("item/{id}"),
                Row {
                    floor: 0,
                    local: id,
                    class: art.to_uppercase(),
                    host: None,
                    payload: serde_json::to_vec(&payload).unwrap(),
                },
            );
        }
        let weg = std::env::temp_dir().join(format!(
            "tragwerk-herkunft-{}-{}.kplan",
            std::process::id(),
            NUMMER.fetch_add(1, Ordering::Relaxed)
        ));
        // Rest eines abgebrochenen Laufs mit derselben Prozessnummer.
        let _ = fs::remove_file(&weg);
        schreiben(&weg, &bild);
        let stop = AtomicBool::new(false);
        let datei = Plan::oeffnen(&weg, &stop).unwrap();
        (bild.nummer, bild.digest) = (1, datei.bezug.digest.clone());
        let speicher = Plan::lesen(&bild, &stop).unwrap();
        Self {
            datei,
            speicher,
            weg,
        }
    }
    fn beide(&self) -> [&Plan; 2] {
        [&self.datei, &self.speicher]
    }
}
impl Drop for Paar {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.weg);
    }
}
/// Rechenfähiger Stand: Decke über dem EG auf vier Ecklagern, sonst nichts.
pub(crate) fn decke(p: &Plan) -> System {
    let mut s = System::quelle(p);
    s.teilung = 1;
    for t in &mut s.teile {
        t.rolle = Rolle::Nichttragend;
        t.offen.clear();
    }
    let t = s.teile.iter_mut().find(|t| t.id == "slab/1").unwrap();
    t.rolle = Rolle::Tragend;
    t.versatz = Some([0.; 3]);
    t.gelenke = Some([false; 2]);
    t.material = "Rechenprobe".into();
    (t.e_gpa, t.nu, t.wichte) = (30., Some(0.2), Some(25.));
    s.lager = t
        .kontur
        .iter()
        .map(|&ort| Lager {
            ort,
            fix: [true, true, true, false, false, false],
            ..Default::default()
        })
        .collect();
    s.lasten = vec![Last {
        fall: "G".into(),
        id: "slab/1".into(),
        v: [0., 0., -2.],
        ..Default::default()
    }];
    s
}
/// Kein PLAN-Modell: eigenes Tragwerk, Beispiel und ein Stand ohne Quelle.
fn fremde(p: &Plan) -> [Plan; 4] {
    let mut ohne = p.clone();
    (ohne.pfad, ohne.bild) = (None, None);
    let mut beispiel = p.clone();
    beispiel.bezug.beispiel = true;
    [Plan::neu(), Plan::beispiel(), ohne, beispiel]
}
fn texte(mut f: impl FnMut(&mut eframe::egui::Ui)) -> Vec<String> {
    use eframe::egui::*;
    let c = Context::default();
    crate::design::style(&c);
    let mut lauf = || {
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 4000.))),
            ..Default::default()
        };
        c.run(eingabe, |c| {
            CentralPanel::default().show(c, |ui| f(ui));
        })
    };
    lauf();
    lauf()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn abfrage_kennt_datei_und_speicherbild() {
    let paar = Paar::neu();
    let [d, s] = paar.beide();
    assert!(d.pfad.is_some() && s.pfad.is_none() && s.bild.is_some());
    assert!(d.aus_plan() && s.aus_plan());
    assert!(d.bezug == s.bezug && d.teile == s.teile && d.geschosse == s.geschosse);
    assert!(System::quelle(d) == System::quelle(s));
    d.aktuell().unwrap();
    s.aktuell().unwrap();
    assert!(fremde(s).iter().all(|p| !p.aus_plan()));
    let mut eigen = s.clone();
    eigen.bezug.projekt_id = "struct-local-1".into();
    assert!(eigen.lokal() && !eigen.aus_plan());
}
#[test]
fn gebaeudelasten_gleich() {
    let paar = Paar::neu();
    let vorschau = |p: &Plan| {
        let mut blatt = Eingabe::neu(p);
        for id in ["slab/0", "slab/1"] {
            let ansatz = Ansatz {
                art: Art::Schale,
                beleg: BELEG.into(),
                material: "Rechenprobe".into(),
                e_gpa: 30.,
                nu: 0.2,
                wichte: 25.,
                g: 1.,
                q: 2.,
                ..Default::default()
            };
            blatt.ansaetze.insert(id.into(), ansatz);
        }
        blatt.vorbereiten(p, &System::quelle(p))
    };
    let [d, s] = paar.beide().map(|p| vorschau(p).unwrap());
    assert!(!d.system.lasten.is_empty());
    assert!(d.system == s.system && d.frei == s.frei);
    for p in fremde(&paar.speicher) {
        assert!(vorschau(&p).is_err());
    }
}
#[test]
fn eigene_modellkennung_gleich() {
    let paar = Paar::neu();
    for p in paar.beide() {
        assert!(p.modell.is_none());
        let mut s = decke(p);
        s.modellkennung = "Modell-1".into();
        assert_eq!(s.modell(p, None).unwrap(), Some("Modell-1"));
        s.netz(p).unwrap();
        // Ein Auftrag mit anderer Kennung bleibt gesperrt.
        let auftrag = json!({"modelId":"Modell-2"});
        assert!(s.modell(p, Some(&auftrag)).is_err());
        for q in fremde(p) {
            assert!(s.modell(&q, None).is_err());
        }
    }
}
#[test]
fn auftrag_und_gebaeudeeingabe_gleich() {
    const SPERRE: &str = "Zuerst das zugehörige Projekt aus PLAN öffnen";
    let paar = Paar::neu();
    let seite = |p: &Plan| {
        let mut stand = crate::entwurf::Stand::neu(p);
        let mut platz = crate::arbeit::Platz::default();
        texte(|ui| platz.zeigen(ui, p, &mut stand, &mut None))
    };
    let [d, s] = paar.beide().map(|p| {
        // Für dieses Projekt gibt es keinen Auftrag. Gesperrt ist es nicht.
        assert_ne!(crate::arbeit::auftrag(p).unwrap_err(), SPERRE);
        seite(p)
    });
    assert_eq!(d, s);
    let knopf = "PLAN-Auftrag verknüpfen";
    let kennung = "Modellkennung für die Bewehrung";
    for t in [knopf, kennung] {
        assert!(d.iter().any(|x| x == t), "{t} fehlt");
    }
    for p in fremde(&paar.speicher) {
        assert_eq!(crate::arbeit::auftrag(&p).unwrap_err(), SPERRE);
        assert!(seite(&p).iter().all(|x| x != knopf && x != kennung));
    }
}
#[test]
fn stuetze_an_planpunkt_gleich() {
    let paar = Paar::neu();
    for p in paar.beide() {
        for (id, punkt, [x, y]) in [
            ("item/3", Punkt::Ende, [2., 2.]),
            ("item/4", Punkt::Mitte, [1., 1.]),
        ] {
            let s = System::quelle(p);
            let mut t = s.teile.iter().find(|t| t.id == id).unwrap().clone();
            let kopf = "Stütze an einem PLAN-Punkt";
            let sichtbar = |p: &Plan, t: &crate::system::Körper| {
                let mut t = t.clone();
                texte(|ui| crate::planpunkt::eingabe(ui, p, &mut t))
                    .iter()
                    .any(|x| x == kopf)
            };
            assert!(sichtbar(p, &t));
            t.rolle = Rolle::Tragend;
            t.flaeche = false;
            t.punkte = Some([[x, y, 0.], [x, y, 3.]]);
            t.versatz = Some([0.; 3]);
            (t.b, t.h) = (0.3, 0.3);
            let q = Zuordnung {
                punkt,
                annahme: BELEG.into(),
            };
            q.pruefen(&t, p).unwrap();
            for f in fremde(p) {
                assert!(q.pruefen(&t, &f).is_err());
                assert!(!sichtbar(&f, &t));
            }
        }
    }
}
/// Reine Oberflächenstellen fallen sonst erst im Betrieb auf. Die Herkunft
/// wird deshalb nur über `Plan::aus_plan` abgefragt.
#[test]
fn herkunft_nur_ueber_eine_abfrage() {
    fn dateien(ordner: &Path, aus: &mut Vec<PathBuf>) {
        for e in fs::read_dir(ordner).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dateien(&p, aus);
            } else if p.extension().is_some_and(|x| x == "rs") {
                aus.push(p);
            }
        }
    }
    let quelle = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut alle = vec![];
    dateien(&quelle, &mut alle);
    assert!(alle.len() > 100);
    let mut treffer = vec![];
    for d in alle {
        let name = d.strip_prefix(&quelle).unwrap().display().to_string();
        if name.contains("test") || name == "plan.rs" {
            continue;
        }
        for (i, zeile) in fs::read_to_string(&d).unwrap().lines().enumerate() {
            for muster in ["p.pfad.is_", "plan.pfad.is_"] {
                let direkt = zeile
                    .match_indices(muster)
                    .any(|(j, _)| !zeile[..j].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
                if direkt {
                    treffer.push(format!("{name}:{}", i + 1));
                }
            }
        }
    }
    assert!(treffer.is_empty(), "{treffer:?}");
}

/// Die Projektseite nennt Bauteile, die nicht im Tragwerk ankommen.
#[test]
fn nicht_uebernommene_bauteile_auf_der_projektseite() {
    let paar = Paar::neu();
    let sichtbar = |p: &Plan, t: &str| {
        let texte = texte(|ui| {
            crate::auswertung::zeigen(ui, p);
        });
        texte.iter().any(|x| x.contains(t))
    };
    for p in paar.beide() {
        let mut p = p.clone();
        p.meldungen.clear();
        assert!(sichtbar(&p, "Alle Tragwerksbauteile sind übernommen."));
        p.meldungen.push(crate::Meldung {
            kennung: "fundament/3".into(),
            titel: "Einzelfundament F-03".into(),
            grund: "Im Tragwerk nicht hinterlegt".into(),
        });
        for t in [
            "1 Eintrag · fehlen",
            "Einzelfundament F-03",
            "Im Tragwerk nicht hinterlegt · fundament/3",
        ] {
            assert!(sichtbar(&p, t), "{t}");
        }
        assert!(!sichtbar(&p, "Alle Tragwerksbauteile"));
    }
    for p in fremde(paar.beide()[1]) {
        assert!(!sichtbar(&p, "Nicht aus PLAN übernommen"));
    }
}
