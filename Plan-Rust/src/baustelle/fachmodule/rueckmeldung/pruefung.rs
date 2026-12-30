//! Synthetische Nachaufnahme eines von zwei vorhandenen Fenstern.
//! Das persönliche Auftragsregister bleibt geschlossen.
use super::*;
use crate::{baustelle::scanimport, modellkern};
use serde_json::json;

pub(in crate::baustelle) fn pruefablauf(p: &super::super::Plan, teil: &Value) -> Res<()> {
    let pfad = std::env::var_os("PLAN_TEST_SURVEY").map(std::path::PathBuf::from);
    let ordner = pfad.clone().unwrap_or_else(|| {
        let jetzt = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("plan-survey-{}-{jetzt}", std::process::id()))
    });
    std::fs::create_dir(&ordner).map_err(err)?;
    let projekt = ordner.join("Nachaufnahme.kplan");
    let speichern = |d: &Doc, b: &Book, r: Option<&modellkern::Revision>| -> Res<_> {
        let rev = modellkern::save(&projekt, d, b, r)?.revision;
        let (d, b, gelesen) = modellkern::load(&projekt)?;
        assert_eq!(rev, gelesen);
        if pfad.is_some() {
            let kopie = ordner.join(format!("Stand-{}.kplan", rev.number));
            std::fs::copy(&projekt, &kopie).map_err(err)?;
            assert_eq!(rev, modellkern::load(&kopie)?.2);
        }
        let s = Source {
            project: b.meta.uid.clone(),
            revision: format!("{} · Stand {}", b.meta.revision, rev.number),
            digest: rev.digest.clone(),
        };
        Ok((s, d, b, rev))
    };
    let (a, d, b, r1) = speichern(&p.doc, &p.book, None)?;
    let mut db = Connection::open_in_memory().map_err(err)?;
    super::super::tabellen(&db)?;
    let modell = a.project.as_str();
    let name = "plan-00000000000000000000000000000001";
    let run = "b".repeat(64);
    let mut paket = teil.clone();
    paket["request"] = json!({"schemaVersion":"kionov.plan-handoff/1","source":"KIONOV.plan",
        "appId":"survey","scope":"surveyArea","tool":"proposeElements","projectId":a.project,
        "modelId":modell,"revisionId":a.revision,"snapshotHash":api::snapshot(&a.project,modell,&a.revision,&a.digest),
        "focus":teil["request"]["focus"],"operationId":name});
    let mut daten = teil["result"]["payload"].clone();
    daten["base"] =
        json!({"projekt_id":a.project,"revision":a.revision,"beispiel":false,"digest":a.digest});
    daten["runs"] = json!({(run.clone()):{"consent":true}});
    daten["items"][0]["run"] = json!(run);
    daten["items"][0]["witness"] = json!("Synthetische Nachaufnahme");
    daten["items"][0]["source"] = json!({"geom":[0.,0.9,0.,0.,8.,3.,null]});
    daten["items"][0]["supplements"] = json!({});
    paket["result"] = json!({"type":"survey.candidates","baseRevision":a.revision,"undoRef":name,
        "automaticApproval":false,"automaticPublication":false,"payload":daten});
    let text = serde_json::to_string_pretty(&paket).map_err(err)?;
    let eingang = serde_json::from_str::<Value>(&text).map_err(err)?;
    db.execute(
        "INSERT INTO grants(op,app,project,model,revision,digest,focus,state,result)
        VALUES(?1,'survey',?2,?3,?4,?5,?6,'active',?7)",
        rusqlite::params![
            name,
            a.project,
            modell,
            a.revision,
            a.digest,
            paket["request"]["focus"].to_string(),
            text
        ],
    )
    .map_err(err)?;
    let schritt = scanimport::prepare(p, &eingang)?;
    let tx = db.transaction().map_err(err)?;
    ablegen(&tx, name, &schritt)?;
    tx.commit().map_err(err)?;
    // Ein zweiter Import desselben Vorgangs ist auch nach erneutem Einlesen gesperrt.
    {
        let tx = db.transaction().map_err(err)?;
        assert!(ablegen(&tx, name, &schritt).is_err());
    }
    assert!(lesen(&db, name, &a, &d, &b).is_err());
    let (s, d2, b2, r2) = speichern(&schritt.doc, &schritt.book, Some(&r1))?;
    let gespeichert = lesen(&db, name, &s, &d2, &b2)?;
    assert_eq!(
        gespeichert.objects.len(),
        2,
        "Wand und genau ein Messfenster"
    );
    assert!(gespeichert
        .objects
        .iter()
        .all(|o| o.state == Status::Applied));
    assert_eq!(
        gespeichert.objects[1].token,
        daten["items"][0]["holes"][0]["target"]
    );
    assert!((d2.items[1].sill - 0.90).abs() < 1e-8);
    assert_eq!(d2.items[2].sill, d.items[2].sill);
    assert_eq!(d2.items[2].a.x, d.items[2].a.x);
    assert!(lesen(&db, "anderer-auftrag", &s, &d2, &b2).is_err());
    gespeichert.speichern(&ordner)?;
    assert!(gespeichert.speichern(&ordner).is_err());
    let ausgabe = ordner.join("survey.receipt.json");
    let gelesen: Value =
        serde_json::from_slice(&std::fs::read(&ausgabe).map_err(err)?).map_err(err)?;
    assert_eq!(gelesen["objects"][1]["state"], "applied");
    assert_eq!(gelesen["objects"][1].as_object().unwrap().len(), 3);
    assert!(gelesen.get("payload").is_none());
    let mut geaendert = d2.clone();
    geaendert.items[1].sill += 0.1;
    let (s3, d3, b3, r3) = speichern(&geaendert, &b2, Some(&r2))?;
    let bericht = lesen(&db, name, &s3, &d3, &b3)?;
    assert_eq!(bericht.objects[1].state, Status::Changed);
    assert_ne!(
        bericht.current_snapshot_hash,
        gespeichert.current_snapshot_hash
    );
    let mut fehlt = d3.clone();
    fehlt.items.remove(1);
    assert_eq!(
        lesen(&db, name, &s3, &fehlt, &b3)?.objects[1].state,
        Status::Missing
    );
    let mut plan = Box::new(super::super::Plan::new(&Default::default()));
    plan.load_project(d3, b3, "Geändert");
    assert!(scanimport::restore(&plan, &schritt.receipt).is_err());
    plan.load_project(d2, b2, "Nachaufnahme");
    let (vorher, buch) = scanimport::restore(&plan, &schritt.receipt)?;
    let (ende, d4, b4, _) = speichern(&vorher, &buch, Some(&r3))?;
    db.execute("UPDATE survey_links SET restored=1 WHERE op=?1", [name])
        .map_err(err)?;
    let zuletzt = lesen(&db, name, &ende, &d4, &b4)?;
    assert!(zuletzt.objects.iter().all(|o| o.state == Status::Undone));
    assert_eq!(d4, d);
    if pfad.is_some() {
        std::fs::write(ordner.join("survey.candidates.json"), text).map_err(err)?;
        for (teil, v) in [("Aenderung", bericht), ("Ruecknahme", zuletzt)] {
            let ziel = ordner.join(teil);
            std::fs::create_dir(&ziel).map_err(err)?;
            v.speichern(&ziel)?;
        }
    } else {
        for f in [projekt, ausgabe] {
            std::fs::remove_file(f).map_err(err)?;
        }
        std::fs::remove_dir(&ordner).map_err(err)?;
    }
    Ok(())
}
