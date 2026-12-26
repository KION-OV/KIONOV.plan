//! Ausschließlich eigene Testdaten. Die Routine wird nur über die lokalen
//! Prüfparameter und die automatisierten Tests aufgerufen.
use super::*;
use std::fs;
use std::time::Instant;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
fn fixture(name: &str) -> PathBuf {
    root().join("Test/AUF-02/Referenz").join(name)
}
fn draft(path: &Path) -> Result<Preview> {
    transfer::preview(
        path,
        Zeroizing::new("Nur für die lokale Probe · 3941".into()),
        &Progress::default(),
    )
}
fn attach(p: &mut Plan, path: &Path) -> Result<usize> {
    let s = draft(path)?;
    let result = s.stage(
        p.files.project_path().ok_or("Dateiziel fehlt.")?,
        &Progress::default(),
    )?;
    p.apply_receipt(result)
}
pub(crate) fn photo_sample(project: &Path) -> Result<Library> {
    let receipt =
        draft(&fixture("Chromium-Probe.kaufnahme"))?.stage(project, &Progress::default())?;
    let (library, _) = Library::default().with(receipt.entry)?;
    receipt.stage.publish()?;
    require(
        depot::audit(project, &library, &Progress::default())?.clear(),
        "Belegprüfung ist fehlgeschlagen.",
    )?;
    Ok(library)
}
fn verify(p: &mut Plan) -> Result<()> {
    let project = p.files.project_path().ok_or("Dateiziel fehlt.")?.to_owned();
    let media = p.book.media.clone();
    let check = depot::audit(&project, &media, &Progress::default())?;
    p.recordings.verified = Some(Proof {
        project,
        media,
        check,
    });
    p.require_evidence()
}
fn fresh(dir: &Path) -> Result<()> {
    fs::create_dir(dir).map_err(depot::io)
}
fn require(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn export(p: &mut Plan, project: &Path) -> Result<()> {
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.select(Some(124));
    p.save_to(project, "kplan")
}
fn exercise(folder: &Path, large: bool) -> Result<serde_json::Value> {
    let project = folder.join("Wohnhaus.kplan");
    let mut p = Plan::new(&Context::default());
    export(&mut p, &project)?;
    let original = p.doc.clone();
    let survey = p.book.survey.clone();
    let room = if large {
        root().join("target/Aufnahmeproben/Raum-gross.kaufnahme")
    } else {
        fixture("Raum.kaufnahme")
    };
    let now = Instant::now();
    let ix = attach(&mut p, &room)?;
    let import_ms = now.elapsed().as_secs_f64() * 1000.;
    let first = p.book.media.entries()[ix].clone();
    require(
        p.doc == original && p.book.survey == survey,
        "Ein Import hat Modell oder Feldbuch ohne Bestätigung verändert.",
    )?;
    require(
        p.require_evidence().is_err(),
        "Belege ohne Prüfung freigegeben.",
    )?;
    p.history(false);
    require(
        p.book.media.is_empty(),
        "Rücknahme des Imports fehlgeschlagen.",
    )?;
    p.history(true);
    require(
        p.book.media.len() == 1,
        "Wiederholen des Imports fehlgeschlagen.",
    )?;
    let count = p.book.media.len();
    attach(&mut p, &room)?;
    require(p.book.media.len() == count, "Doppelte Medienrevision.")?;
    let photo = attach(&mut p, &fixture("Chromium-Probe.kaufnahme"))?;
    verify(&mut p)?;
    let s = p.book.media.entries()[photo].clone();
    let f = &s.data.captures[0];
    let hash = &s.hashes[&f.id];
    let img = read_image(&project, f, hash, &Progress::default())?;
    require(img.size == [640, 480], "Bildabmessungen stimmen nicht.")?;
    let mut panel = std::mem::take(&mut p.recordings);
    panel.index = ix;
    require(
        panel.bind(&mut p, 0, 124).is_err(),
        "Skalierung am metrischen Bauteil möglich.",
    )?;
    panel.bind(&mut p, 2, 124)?;
    require(
        p.doc == original && p.book.survey != survey,
        "Die Zuordnung hat den Plan verändert oder das Feldbuch nicht ergänzt.",
    )?;
    require(panel.bind(&mut p, 2, 124).is_err(), "Doppelte Zuordnung.")?;
    p.recordings = panel;
    let linked = p.book.survey.clone();
    p.history(false);
    require(
        p.book.survey == survey,
        "Rücknahme des Maßes fehlgeschlagen.",
    )?;
    p.history(true);
    require(p.book.survey == linked, "Erneute Zuordnung fehlgeschlagen.")?;
    p.save_to(&project, "kplan")?;
    let version = p.files.revision().ok_or("Dateistand fehlt.")?.clone();
    let encoded = p
        .files
        .encoded_objects()
        .ok_or("Angabe zur Codierung fehlt.")?;
    let (reused, rows_read) = p
        .files
        .io_stats()
        .ok_or("Keine überprüfte Sitzung nach dem Import.")?;
    require(
        reused && rows_read == 0,
        "Der Medienimport hat Geometrie aus der Datenbank erneut geladen.",
    )?;
    let now = Instant::now();
    let (d, b, r) = crate::modellkern::load(&project)?;
    let open_ms = now.elapsed().as_secs_f64() * 1000.;
    require(
        d == p.doc && b == p.book && r == version,
        "Medien oder Feldbuch nach Öffnen verändert.",
    )?;
    let copy = folder.join("Kopie.kplan");
    p.save_to(&copy, "kplan")?;
    require(
        p.require_evidence().is_err(),
        "Die Prüffreigabe wurde in einen anderen Ordner mitgenommen.",
    )?;
    verify(&mut p)?;
    // Nur Medien der neu erzeugten Testkopie manipulieren. Der erste Stand bleibt unangetastet.
    let media = depot::path(&copy, hash)?;
    let bytes = fs::read(&media).map_err(depot::io)?;
    let mut corrupt = bytes.clone();
    corrupt[9] ^= 1;
    fs::write(&media, &corrupt).map_err(depot::io)?;
    require(verify(&mut p).is_err(), "Manipulation blieb unbemerkt.")?;
    fs::remove_file(&media).map_err(depot::io)?;
    require(verify(&mut p).is_err(), "Fehlende Datei blieb unbemerkt.")?;
    require(
        crate::modellkern::load(&copy)?.1 == p.book,
        "KPLAN ohne Beleg unlesbar.",
    )?;
    require(
        p.execute(&[crate::kern::Op::Delete { id: 125 }]),
        "Zeichnen bei fehlendem Original gesperrt.",
    )?;
    p.save_to(&copy, "kplan")?;
    p.history(false);
    require(
        p.doc == original,
        "Rücknahme der Bauteilbearbeitung fehlgeschlagen.",
    )?;
    attach(&mut p, &fixture("Chromium-Probe.kaufnahme"))?;
    verify(&mut p)?;
    p.save_to(&copy, "kplan")?;
    require(
        fs::read(&media).map_err(depot::io)? == bytes,
        "Dateiwiederherstellung weicht ab.",
    )?;
    let csv = p.book.survey.report_csv(&p.doc, &p.book);
    fs::write(folder.join("Feldbuch.csv"), csv).map_err(depot::io)?;
    let n = fs::metadata(&project).map_err(depot::io)?.len();
    let scan = &first.data.captures[0];
    Ok(
        serde_json::json!({"sql_geometriezeilen_gelesen":rows_read,"satz_wiederverwendet":reused,"geometriezeilen_codiert":encoded,"version":env!("CARGO_PKG_VERSION"),"kplan_bytes":n,"scan_bytes":scan.bytes,"scan_sha256":first.hashes[&scan.id],"aufnahmestaende":p.book.media.len(),"bild_px":img.size,"revision":version.number,"import_ms":import_ms,"oeffnen_ms_ohne_medienpruefung":open_ms,
        "pruefungen":["einfuegen","doppelimport","ruecknahme","wiederholen","skalierung_getrennt","detail_124","bild_aus_depot","kopie","manipulation","fehlend","weiterzeichnen","wiederherstellen"]}),
    )
}
pub(crate) fn run() -> Result<()> {
    let base = root().join("Test/KER-09");
    fs::create_dir_all(&base).map_err(depot::io)?;
    let out = crate::ausgabe::save_folder(
        &base,
        env!("CARGO_PKG_VERSION"),
        vec![(
            "Hinweis.txt".into(),
            b"Synthetischer Raum und synthetisches Wohnhaus".to_vec(),
        )],
    )?;
    let result = exercise(&out, true)?;
    let record = serde_json::to_vec_pretty(&result).map_err(|e| e.to_string())?;
    fs::write(out.join("Ergebnis.json"), record).map_err(depot::io)?;
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, c: &Context, index: usize) -> Result<()> {
    if index == 10 {
        p.survey = Default::default();
        p.open_recordings(c);
        p.recordings.file = Some(fixture("Chromium-Probe.kaufnahme"));
        p.recordings.preview = Some(draft(&fixture("Chromium-Probe.kaufnahme"))?);
    } else if index == 11 {
        p.recordings = Default::default();
        // Bei gemeinsamem Bauordner fehlt „target“ im frischen Arbeitsordner.
        let target = root().join("target");
        fs::create_dir_all(&target).map_err(depot::io)?;
        let base = target.join(format!("aufnahme-bild-{}", crate::ausgabe::uid()));
        fresh(&base)?;
        let project = base.join("Fenster.kplan");
        export(p, &project)?;
        attach(p, &fixture("Chromium-Probe.kaufnahme"))?;
        attach(p, &fixture("Raum.kaufnahme"))?;
        verify(p)?;
        let r = &mut p.recordings;
        r.open = true;
        r.index = 0;
        r.tab = 1;
        r.pick = 0;
        r.target = "124".into();
        let s = &p.book.media.entries()[0];
        let f = &s.data.captures[0];
        let hash = &s.hashes[&f.id];
        let img = read_image(&project, f, hash, &Progress::default())?;
        r.image = Some((
            hash.clone(),
            c.load_texture("Belegprobe", img, egui::TextureOptions::LINEAR),
        ));
    } else {
        let r = &mut p.recordings;
        r.index = 1;
        r.tab = 2;
        r.pick = 2;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aufnahme_bleibt_mit_feldbuch_und_zeichnungen_verbunden() {
        let dir = std::env::temp_dir().join(format!("aufnahme-{}", crate::ausgabe::uid()));
        fresh(&dir).unwrap();
        let result = exercise(&dir, false);
        let _ = fs::remove_dir_all(&dir);
        result.unwrap();
    }
    #[test]
    fn nur_ein_bestaetigtes_bild_aus_einem_unveraenderten_depot() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let dir = std::env::temp_dir().join(format!("aufnahme-{}", crate::ausgabe::uid()));
        fresh(&dir).unwrap();
        let project = dir.join("Test.kplan");
        export(&mut p, &project).unwrap();
        attach(&mut p, &fixture("Edge-Kamera.kaufnahme")).unwrap();
        verify(&mut p).unwrap();
        let s = &p.book.media.entries()[0];
        let f = &s.data.captures[0];
        let hash = &s.hashes[&f.id];
        let img = read_image(&project, f, hash, &Progress::default()).unwrap();
        assert_eq!(img.size, [640, 480]);
        let out = dir.join("Ansicht.jpg");
        depot::copy_one(&project, f, hash, &out, &Progress::default()).unwrap();
        assert_eq!(depot::digest(&fs::read(&out).unwrap()), *hash);
        assert!(depot::copy_one(&project, f, hash, &out, &Progress::default()).is_err());
        assert!(depot::copy_one(
            &project,
            f,
            hash,
            &dir.join("Ansicht.exe"),
            &Progress::default()
        )
        .is_err());
        drop(p);
        fs::remove_dir_all(dir).unwrap();
    }
}
