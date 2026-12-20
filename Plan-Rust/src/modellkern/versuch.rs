//! Lokaler Vergleich mit den synthetischen Büropark-Projekten. Pro Fall
//! eine Messung pro Schritt, kein Leistungsversprechen und keine Hochrechnung.
use super::{load, migrate, save, Book, BuildingModel, Doc, Kind, Result};
use crate::{app::Plan, detail};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

fn checked(value: bool, reason: &str) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(reason.to_owned())
    }
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn source_bytes(path: &Path) -> Result<Vec<u8>> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 256 * 1024 * 1024 {
        return Err("Die Quelldatei ist größer als 256 MiB.".into());
    }
    fs::read(path).map_err(|e| format!("{} · {e}", path.display()))
}
fn identities(doc: &Doc, book: &Book) -> Result<(usize, String)> {
    let ids = book.identity.entries(doc, book);
    let bytes = serde_json::to_vec(&ids).map_err(|e| e.to_string())?;
    Ok((ids.len(), hash(&bytes)))
}
fn elapsed(t: Instant) -> f64 {
    (t.elapsed().as_secs_f64() * 100000.).round() / 100.
}
fn free(out: &Path, size: &str) -> Result<PathBuf> {
    for n in 0..10000 {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("-{n:02}")
        };
        let p = out.join(format!("Bueropark-{size}{suffix}.kplan"));
        if !p.try_exists().map_err(|e| e.to_string())? {
            return Ok(p);
        }
    }
    Err("Keine freie Projektdatei für die Probe gefunden.".into())
}
fn case(input: &Path, out: &Path, size: &str, expect: usize, r: &mut Value) -> Result<()> {
    let src = input.join(format!("Bueropark-{size}.json"));
    let target = free(out, size)?;
    r["datei"] = json!(target.file_name().unwrap().to_string_lossy());
    let bytes = source_bytes(&src)?;
    r["json_bytes"] = json!(bytes.len());
    r["quelle_sha256"] = json!(hash(&bytes));
    let t = Instant::now();
    let (d, b) = detail::decode(&bytes)?;
    r["json_lesen_ms"] = json!(elapsed(t));
    let id0 = identities(&d, &b)?;
    let h = b
        .house
        .as_ref()
        .ok_or("Das Beispiel hat keine Geschosse.")?;
    let count = (0..h.levels.len())
        .map(|n| h.doc(&d, n).items.len())
        .sum::<usize>();
    r["geschosse"] = json!(h.levels.len());
    r["objekte"] = json!(count);
    r["kennungen"] = json!(id0.0);
    r["kennungen_sha256"] = json!(id0.1);
    checked(
        count == expect,
        "Die Objektzahl weicht vom synthetischen Büropark ab.",
    )?;
    let t = Instant::now();
    let first = migrate(&src, &target)?;
    r["migration_ms"] = json!(elapsed(t));
    r["migration"] = json!(first);
    r["kplan_bytes"] = json!(fs::metadata(&target).map_err(|e| e.to_string())?.len());
    checked(
        first.written == count && first.objects == count && first.revision.number == 1,
        "Migration unvollständig.",
    )?;
    let mut plan = Plan::new(&eframe::egui::Context::default());
    let t = Instant::now();
    plan.request_path(target.clone());
    r["oeffnen_im_editor_ms"] = json!(elapsed(t));
    if plan.files.revision() != Some(&first.revision) {
        return Err(format!(
            "Öffnen im Editor fehlgeschlagen. {:?}",
            plan.notice
        ));
    }
    checked(
        d == plan.doc && b == plan.book && identities(&plan.doc, &plan.book)? == id0,
        "Abweichung nach dem Öffnen im Editor.",
    )?;
    r["erste_rueckpruefung"] = json!(true);
    let window = d
        .items
        .iter()
        .rev()
        .find(|i| i.kind == Kind::Window && (i.a.y - i.b.y).abs() < 1e-8)
        .ok_or("Kein horizontales Fenster im Beispiel.")?;
    let t = Instant::now();
    let mut model = BuildingModel::new(&plan.doc, &plan.book)?;
    r["modell_aufbauen_ms"] = json!(elapsed(t));
    let key = model.reference(window.id)?;
    let opening = model.opening(&key)?;
    let wall = model.wall(&opening.host)?;
    let slab = model.plate(h.active)?;
    checked(
        slab.volume() > 0. && wall.net_volume() > 0. && wall.net_volume() < wall.gross_volume(),
        "Ungültige Bauteilvolumina.",
    )?;
    let volume = wall.net_volume();
    let delta = wall.frame.tangent * 0.125;
    r["wand"] = json!({"referenz":opening.host,"profil":wall.profile,"z_m":wall.z,"brutto_m3":wall.gross_volume(),"netto_m3":volume});
    r["platte"] = json!({"z_m":slab.z,"netto_m2":slab.area(),"volumen_m3":slab.volume()});
    let mut shift = model.begin();
    let mut stale = model.begin();
    shift.shift(&key, 0.125)?;
    stale.shift(&key, -0.125)?;
    let t = Instant::now();
    let changed = model.commit(shift)?;
    r["modelltransaktion_ms"] = json!(elapsed(t));
    let after = model.opening(&key)?;
    let moved = model.item(&key)?;
    checked(
        moved.a.dist(window.a + delta) < 1e-8
            && moved.b.dist(window.b + delta) < 1e-8
            && (after.center - opening.center - 0.125).abs() < 1e-8
            && after.host == opening.host
            && (after.width - opening.width).abs() < 1e-8
            && after.sill == opening.sill
            && after.height == opening.height
            && (model.wall(&opening.host)?.net_volume() - volume).abs() < 1e-8,
        "Die Verschiebung stimmt nicht mit dem Soll überein.",
    )?;
    r["fenster"] =
        json!({"referenz":key,"vorher":opening,"nachher":after,"delta_m":delta,"soll_m":0.125});
    let conflict = model
        .commit(stale)
        .err()
        .ok_or("Veraltete Modelltransaktion angenommen.")?;
    checked(
        conflict.contains("Revisionskonflikt") && model.revision() == &changed,
        "Die Modellrevision wurde überschrieben.",
    )?;
    r["modellkonflikt"] = json!(conflict);
    let (next, book) = model.into_parts();
    let t = Instant::now();
    plan.try_commit_all(next, book, true)?;
    r["editor_uebernahme_ms"] = json!(elapsed(t));
    checked(
        plan.dirty()
            && crate::ausschnitt::only_target(&d, &plan.doc, Some(window.id))
            && identities(&plan.doc, &plan.book)? == id0,
        "Die Übernahme hat andere Bauteile verändert.",
    )?;
    let t = Instant::now();
    let second = save(&target, &plan.doc, &plan.book, Some(&first.revision))?;
    r["inkrementell_ms"] = json!(elapsed(t));
    r["versatz"] = json!(second);
    checked(
        second.revision.number == 2 && second.written == 1 && second.removed == 0,
        "Es wurde mehr als eine Objektzeile geschrieben.",
    )?;
    let t = Instant::now();
    {
        let (doc, book, rev) = load(&target)?;
        checked(
            doc == plan.doc
                && book == plan.book
                && rev == second.revision
                && identities(&doc, &book)? == id0,
            "Die zweite Revision ist unvollständig.",
        )?;
    }
    r["zweite_revision_laden_ms"] = json!(elapsed(t));
    let t = Instant::now();
    plan.history(false);
    r["ruecknahme_ms"] = json!(elapsed(t));
    checked(
        d == plan.doc && b == plan.book && !plan.dirty(),
        "Die Rücknahme hat das ursprüngliche Modell nicht wiederhergestellt.",
    )?;
    let t = Instant::now();
    let conflict = plan
        .save_to(&target, "kplan")
        .err()
        .ok_or("Veraltete Dateirevision angenommen.")?;
    checked(
        conflict.contains("Revisionskonflikt") && plan.files.revision() == Some(&first.revision),
        "Speicherfehler anstelle einer Konfliktprüfung.",
    )?;
    r["konfliktpruefung_ms"] = json!(elapsed(t));
    r["dateikonflikt"] = json!(conflict);
    let t = Instant::now();
    let third = save(&target, &plan.doc, &plan.book, Some(&second.revision))?;
    r["speichern_nach_ruecknahme_ms"] = json!(elapsed(t));
    r["ruecknahme"] = json!(third);
    checked(
        third.revision.number == 3 && third.written == 1 && third.removed == 0,
        "Beim Zurücksetzen wurde mehr als eine Objektzeile geschrieben.",
    )?;
    let t = Instant::now();
    let same = save(&target, &d, &b, Some(&third.revision))?;
    r["unveraendert_speichern_ms"] = json!(elapsed(t));
    r["unveraendert"] = json!(same);
    checked(
        same.written == 0 && same.removed == 0 && same.revision == third.revision,
        "Ein unveränderter Stand erhielt eine neue Revision.",
    )?;
    let t = Instant::now();
    let (last, final_book, revision) = load(&target)?;
    r["abschliessend_laden_ms"] = json!(elapsed(t));
    let id1 = identities(&last, &final_book)?;
    checked(
        last == d && final_book == b && revision == third.revision && id1 == id0,
        "Beim Wiederöffnen ist eine Abweichung aufgetreten.",
    )?;
    let from_native = detail::encode(&last, &final_book);
    let (old_doc, old_book) = detail::decode(from_native.as_bytes())?;
    checked(
        d == old_doc && b == old_book,
        "Der Rückweg in das Austauschformat hat Daten verloren.",
    )?;
    r["kennungen_final_sha256"] = json!(id1.1);
    r["json_rueckweg_bytegleich"] = json!(from_native.as_bytes() == bytes);
    r["json_rueckweg_modellgleich"] = json!(true);
    r["kplan_final_bytes"] = json!(fs::metadata(&target).map_err(|e| e.to_string())?.len());
    checked(
        source_bytes(&src)? == bytes,
        "Die Quelldatei wurde verändert.",
    )?;
    r["quelle_unveraendert"] = json!(true);
    Ok(())
}
fn report(out: &Path, r: &Value) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?;
    crate::dateien::publish(&out.join("Messwerte.json"), &bytes, |_| Ok(()))?;
    let mut text=String::from("# KER-03 · Projektdatei und parametrische Änderungen\n\nSynthetische Büroparkmodelle aus Test/Campus. Jeder Wert beschreibt einen lokalen Durchlauf in Millisekunden. Die Migrationszeit umfasst auch das Lesen des JSON-Projekts und die Prüfung vor dem Speichern. Das inkrementelle Speichern prüft weiterhin den vollständigen Stand.\n\n| Modell | Objekte | JSON in Byte | KPLAN in Byte | Migration | Öffnen im Editor | Modelländerung | Speichern | Objektzeilen | Erneut laden | Ergebnis |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|\n");
    for row in r["faelle"].as_array().unwrap() {
        let v = |name: &str| row[name].to_string().replace('.', ",");
        text.push_str(&format!(
            "| [{}]({}) | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row["modell"].as_str().unwrap(),
            row["datei"].as_str().unwrap_or("Messwerte.json"),
            v("objekte"),
            v("json_bytes"),
            v("kplan_bytes"),
            v("migration_ms"),
            v("oeffnen_im_editor_ms"),
            v("modelltransaktion_ms"),
            v("inkrementell_ms"),
            row["versatz"]["written"],
            v("abschliessend_laden_ms"),
            if row["ok"] == true {
                "Bestanden"
            } else {
                "Fehler"
            }
        ));
    }
    text.push_str("\nGeprüft werden alle Geschosse, Projektinformationen, Kennungen und die Rückkehr zum Format 1. Das letzte waagerechte Fenster der aktiven Ebene wird um 125 mm entlang seiner Wand versetzt. Der Plan prüft die Änderung und nimmt sie anschließend zurück. Veraltete Transaktionen und Schreibzugriffe müssen scheitern. Die dritte Dateirevision muss das ursprüngliche Modell enthalten. Erneutes Speichern ohne Änderung darf keine Objektzeile schreiben.\n\n[Prüfwerte, Revisionen und etwaige Fehler](Messwerte.json)\n");
    crate::dateien::publish(&out.join("Messwerte.md"), text.as_bytes(), |_| Ok(()))
}
fn geometry_check() -> Result<Value> {
    use super::{Item, ModelTransaction, Pt};
    let axis = Item {
        id: 1,
        kind: Kind::Wall,
        b: Pt::new(8., 6.),
        thick: 0.25,
        ..Default::default()
    };
    let mut d = Doc { items: vec![axis] };
    let mut win = crate::kern::opening(&d, 1, Pt::new(4., 3.), Kind::Window, 2.)?;
    win.id = 2;
    d.items.push(win);
    let mut m = BuildingModel::new(&d, &Book::default())?;
    let wall = m.reference(1)?;
    let cut = m.reference(2)?;
    let mut p = m.opening(&cut)?;
    let old = m.wall(&wall)?.net_volume();
    p.width = 1.5;
    p.sill = 1.;
    let mut tx: ModelTransaction = m.begin();
    tx.wall(&wall, Pt::new(1., 1.), Pt::new(7., 9.), 0.3, 3.)?;
    tx.opening(&cut, p)?;
    m.commit(tx)?;
    let w = m.wall(&wall)?;
    let local = m.opening(&cut)?;
    let moved = m.item(&cut)?;
    checked(
        (old - 6.75).abs() < 1e-8
            && (w.net_volume() - 8.325).abs() < 1e-8
            && (local.center - 5.).abs() < 1e-8
            && moved.a.dist(Pt::new(3.55, 4.4)) < 1e-8
            && moved.b.dist(Pt::new(4.45, 5.6)) < 1e-8,
        "Die parametrische Änderung des schrägen Profils ist ungenau.",
    )?;
    let mut blocked = m.begin();
    blocked.wall(&wall, Pt::new(0., 0.), Pt::new(1., 0.), 0.3, 3.)?;
    let rev = m.revision().clone();
    checked(
        m.commit(blocked).is_err() && m.revision() == &rev,
        "Eine zu kurze Wand wurde übernommen.",
    )?;
    Ok(
        json!({"netto_vorher_m3":old,"netto_nachher_m3":w.net_volume(),"profil":w.profile,"fenster":local,"kuerzung_abgewiesen":true}),
    )
}

/// Derselbe Fensterwechsel abwechselnd vor und zurück. Die vollständige
/// Variante und der schnelle Weg müssen die gleichen Inhaltsprüfwerte liefern.
pub(super) fn storage(big: bool) -> Result<()> {
    use super::{load_active, save_active};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test");
    let source = root.join("Campus/Bueropark-xxl.json");
    let (label, count, repeats) = if big {
        ("Komplex", 500_000, 2)
    } else {
        ("Speicher", 107_904, 10)
    };
    let dir = crate::ausgabe::save_folder(
        &root.join("KER-09"),
        &format!("{label}-{}", env!("CARGO_PKG_VERSION")),
        vec![(
            "Hinweis.txt".into(),
            format!("Synthetischer Büropark mit {count} Objekten. {repeats} einzelne Änderungen am selben Fenster.").into_bytes(),
        )],
    )?;
    let path = dir.join("Bueropark.kplan");
    let (initial, source_hash) = if big {
        let (doc, mut book) = crate::messung::campus::complex()?;
        book.media = crate::aufnahme::dialog::probe::photo_sample(&path)?;
        let result = save(&path, &doc, &book, None)?;
        checked(
            fs::metadata(&path).map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024,
            "Testdatei unter 64 MiB.",
        )?;
        (result, None)
    } else {
        (
            migrate(&source, &path)?,
            Some(hash(&source_bytes(&source)?)),
        )
    };
    checked(
        initial.objects == count && initial.revision.number == 1,
        "Der Büropark ist unvollständig.",
    )?;
    let t = Instant::now();
    let (doc, book, mut base, mut session) = load_active(&path)?;
    let open_ms = elapsed(t);
    let start = session.as_ref().ok_or("Keine lokale Sitzung verfügbar.")?;
    checked(
        start.rows_read == initial.objects && base == initial.revision,
        "Das Ausgangsmodell ist nicht vollständig.",
    )?;
    let window = doc
        .items
        .iter()
        .rev()
        .find(|i| i.kind == Kind::Window && (i.a.y - i.b.y).abs() < 1e-8)
        .ok_or("Das Referenzfenster fehlt.")?;
    let mut m = BuildingModel::new(&doc, &book)?;
    let key = m.reference(window.id)?;
    let from = m.opening(&key)?;
    let mut tx = m.begin();
    tx.shift(&key, 0.125)?;
    m.commit(tx)?;
    let to = m.opening(&key)?;
    let (modified, b) = m.into_parts();
    checked(
        b == book
            && (to.center - from.center - 0.125).abs() < 1e-9
            && crate::ausschnitt::only_target(&doc, &modified, Some(window.id)),
        "Es wurde mehr als ein Fenster verändert.",
    )?;
    let mut entries = Vec::new();
    for index in 0..repeats {
        let d = if index % 2 == 0 { &modified } else { &doc };
        let full = index >= 8;
        if full {
            session = None;
        }
        let t = Instant::now();
        let v = save_active(&path, d, &book, Some(&base), &mut session)?;
        let ms = elapsed(t);
        let s = session
            .as_ref()
            .ok_or("Die Datenbanksitzung wechselte im Versuch.")?;
        checked(
            v.objects == initial.objects
                && v.written == 1
                && v.removed == 0
                && v.revision.number == base.number + 1
                && s.reused != full
                && s.rows_read == if full { initial.objects * 2 } else { 1 }
                && s.encoded == if full { initial.objects } else { 1 },
            "Abweichende Objektstatistik beim Fensterversatz.",
        )?;
        entries.push(json!({"stand":v.revision,"mit_sitzung":s.reused,"ms":ms,"gelesen":s.rows_read,"codiert":s.encoded,"geschrieben":v.written,"mit_versatz":index%2==0}));
        base = v.revision;
    }
    let t = Instant::now();
    let same = save_active(&path, &doc, &book, Some(&base), &mut session)?;
    let noop = elapsed(t);
    checked(
        same.written == 0
            && same.revision == base
            && session
                .as_ref()
                .is_some_and(|s| s.encoded == 0 && s.rows_read == 0 && s.reused),
        "Der unveränderte Stand wurde neu geschrieben.",
    )?;
    drop(session);
    let t = Instant::now();
    let (a, b, revision) = load(&path)?;
    let final_ms = elapsed(t);
    checked(
        a == doc
            && b == book
            && revision == base
            && (big || Some(hash(&source_bytes(&source)?)) == source_hash),
        "Der Schlussstand entspricht nicht dem Original.",
    )?;
    let out = json!({"version":env!("CARGO_PKG_VERSION"),"quelle":source_hash,"objekte":initial.objects,
        "fenster":key,"id":window.id,"vorher":from,"nachher":to,"oeffnen_ms":open_ms,
        "schritte":entries,"ohne_aenderung_ms":noop,"erneut_oeffnen_ms":final_ms,"rueckpruefung":true});
    fs::write(
        dir.join("Vergleich.json"),
        serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn run() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test");
    let out = root.join("KER-03");
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut results =
        json!({"version":env!("CARGO_PKG_VERSION"),"format":2,"faelle":[],"ok":false});
    let mut failed = Vec::new();
    results["schraeges_profil"] = geometry_check()?;
    for (name, count) in [
        ("klein", 688),
        ("mittel", 10176),
        ("gross", 54144),
        ("xxl", 107904),
    ] {
        let mut row = json!({"modell":name,"soll":count});
        let t = Instant::now();
        let result = case(&root.join("Campus"), &out, name, count, &mut row);
        row["ok"] = json!(result.is_ok());
        row["gesamt_ms"] = json!(elapsed(t));
        if let Err(e) = result {
            row["fehler"] = json!(e);
            failed.push(format!("{name} · {e}"));
        }
        results["faelle"].as_array_mut().unwrap().push(row);
        report(&out, &results)?;
    }
    if !failed.is_empty() {
        return Err(failed.join("\n"));
    }
    results["ok"] = json!(true);
    report(&out, &results)
}
