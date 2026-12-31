#![cfg_attr(windows, windows_subsystem = "windows")]
#[path="../../Bibliothek/bibliothek.rs"]
mod library;
mod achsen; // BIM-33
mod agent;
mod analyse;
mod anschluss;
mod anschlussdetail; // DET-03
mod anschlusskante; // DET-02
mod anschlussserie;
mod app;
mod begleitung;
mod arbeitsplatz;
mod assistenz;
mod aufmass;
mod aufnahme;
mod ausbau; // BIM-17
mod ausfuehrung; // PLN-13
mod barrierefrei; // BAA-01
mod bestand; // BIM-18
mod bestandspruefung; // KI-09
mod brandschutz; // BRA-01
mod auftraege;
mod ausgabe;
mod ausgabe_ki;
mod ausgabe_ui;
#[cfg(test)]
mod ausgabetest;
mod ausschnitt;
mod baukoerper;
mod baustelle;
mod bcf; // IFC-11
mod bedienung;
mod beispiel;
mod bereich;
mod bildserie;
mod bindungen;
mod blatt;
mod blender; // CAD-12
mod buero;
mod dateien;
mod detail;
mod detailauftrag; // DET-01
mod detailstufe; // DET-05
mod detail_ui;
mod direkt;
mod ebenen;
mod einstieg;
mod elektro; // ELT-04
mod entwurf;
mod export;
mod fassade; // BIM-15
mod fachformate; // IFC-13
mod fachmodelle; // KOD-02
mod fensterprobe;
mod flaeche;
mod folgen;
mod gebaeude;
mod gelaende;
mod geschossende;
// UX-05 · Geschosse und Werkzeugmodi über die Tastatur.
mod geschosstasten;
mod gliederung;
mod grundstueck;
mod gruppe;
mod gruppenauftrag;
#[cfg(test)]
mod haustest;
mod heizlast; // HEI-01
mod hinweis;
mod identitaet;
mod ids;
mod ifc;
mod ifc_fach; // IFC-10
mod ifc_check;
mod ifc_modell;
mod ifc_schema;
mod inspektor;
#[cfg(test)]
mod interaktion;
mod journal;
mod kamera;
mod kern;
mod kontext;
mod konto;
mod kontrolle;
mod korrektur;
mod korrektur_ui;
mod kosten;
mod kostenfortschreibung; // PLN-10
mod laserscan;
mod leistungsverzeichnis; // PLN-09
mod listen; // PLN-08
mod lokal;
mod lueftung; // LUE-03
mod masszahl;
mod mengen;
mod menue;
mod mitrechnung; // LIVE-01
mod agentenlauf; // KI-15
mod messung;
mod mikro;
mod modellkern;
mod moebel;
mod netze;
mod neu;
mod papier;
mod phasen;
mod planbild;
mod planblatt;
mod planbuch;
mod platte;
mod probe;
mod profil;
mod profilbau;
mod prueflauf;
mod querschnitt;
mod raeume;
mod rahmen;
mod raum;
mod raumdaten;
mod raumstempel;
mod rechnung;
mod referenzbuero; // BIM-29
mod referenzen;
mod referenzgebaeude; // BIM-20
mod referenzumbau; // BIM-31
mod referenzhotel; // BIM-28
mod referenzmehrfamilienhaus; // BIM-30
mod referenzwohnhaus; // BIM-20
mod regelwerk; // EUR-03
mod regenwasser; // REG-01
mod richtpreise; // KOS-01
mod gruendach; // BIM-23
mod flachdach; // BIM-25
mod solar; // BIM-22
mod dacheinbau; // BIM-24
mod vorbau; // BIM-38
mod dachsicherheit; // BIM-26
mod tragwerksumbau; // STR-09
mod stabmodell; // STR-02, STR-05
mod einheiten; // BIM-34
mod zonen; // ENE-01, KUE-01
mod gebaeudehuelle; // ENE-02, ENE-03
mod hausgruppe; // BIM-40
mod erschliessung; // BIM-16
mod raumtypen; // BIM-35
mod halle; // BIM-42
mod stellplatz; // BIM-42
mod balkon; // BIM-32
mod aussenleitungen; // LAND-10
mod kollision; // KOD-05
mod offenliste; // KI-16
mod durchbruch; // KOD-06
mod uebergabe; // PLN-12, KOD-07
mod papierplan; // ENT-04
mod keller; // BIM-37
mod schornstein; // BIM-37
mod fussbodenheizung; // HEI-03
mod werkbereich; // BIM-37
mod schichten;
mod schnitt;
mod schnitt_ui;
mod schnittbild;
mod schnittplan;
mod serie;
mod sprache;
mod stapel;
mod studio;
#[cfg(test)]
mod studiotest;
mod stuetze;
// BIM-14: Öffnung und Verschattung.
mod oeffnung;
mod tuer; // BIM-39
mod glaswand; // BIM-39
mod teilgeschoss;
mod textentwurf; // KI-08
mod stufen;
mod symbol;
mod technik;
mod text;
mod treppe;
mod treppen_ui;
#[cfg(test)]
mod treppentest;
mod tragangaben; // STR-01
mod tragwerksbereich; // STR-12
mod tragwerkslauf; // STR-10
mod tragwerksstand; // STR-13
mod trinkwasser; // SAN-01
mod abwasser; // SAN-04
mod strangschema; // SAN-06
mod typen;
mod typwahl;
mod uebergaenge;
mod greifen;
mod atelier;
mod umformen;
mod verbinden;
mod vermessung;
mod versatz;
mod wandblatt;
mod wegsuche; // BRA-03, BAA-03
mod werkstatt;
mod wohnhaus;
use eframe::egui;
fn design_capture_arg(arg: &str) -> bool {
    matches!(arg, "--entwurf-bilder" | "--entwurf-ki")
}

#[test]
fn interactive_design_does_not_run_capture() {
    assert!(!design_capture_arg("--entwurf"));
    assert!(!design_capture_arg("--handskizze"));
    assert!(design_capture_arg("--entwurf-bilder"));
    assert!(design_capture_arg("--entwurf-ki"));
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--version" || a == "-V")
    {
        println!("KIONOV.plan {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if std::env::args_os().any(|a| a == "--plan-3d") && std::env::args_os().any(|a| a == "--check") {
        if let Err(e) = modellkern::fachansicht::start(std::env::args_os().skip(1)) {
            eprintln!("{e}");
            std::process::exit(2)
        }
        return;
    }
    if std::env::args_os().nth(1).as_deref()==Some(std::ffi::OsStr::new("--bp-feldvergleich")){
        let lauf=std::thread::Builder::new().stack_size(32*1024*1024).spawn(analyse::bauphysik::probe::feldvergleich).expect("Feldvergleich");
        if let Err(e)=lauf.join().expect("Feldvergleich"){eprintln!("{e}");std::process::exit(2);}
        return;
    }
    if std::env::args_os().nth(1).as_deref()==Some(std::ffi::OsStr::new("--bp-components-test")){
        if let Err(e)=analyse::bauphysik::assembly_test(){eprintln!("{e}");std::process::exit(2);}
        return;
    }
    if std::env::args_os().nth(1).as_deref()==Some(std::ffi::OsStr::new("--bp-library-test")){
        if let Err(e)=analyse::bauphysik::library_test(){eprintln!("{e}");std::process::exit(2);}
        return;
    }
    if std::env::args_os().nth(1).as_deref()==Some(std::ffi::OsStr::new("--bp-snapshot")){
        if let Err(e)=analyse::bauphysik::run(){eprintln!("{e}");std::process::exit(2);}
        return;
    }
    if std::env::args_os().any(|a| a == "--wandtyp-ki-test") {
        if let Err(e) = typen::auftrag::live() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-05");
            let _ = std::fs::write(dir.join("KI-Fehler.txt"), &e);
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--wandtyp-test") {
        if let Err(e) = typen::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-05");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--fang-test") {
        if let Err(e) = profil::praxis::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-06");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--familie-test" || a == "--familie-ki-test") {
        if let Err(e) = typen::familie::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| {
        a == "--render-test"
            || a == "--render-ki-test"
            || a == "--render-cycles-test"
            || a == "--render-galerie-test"
            || a == "--render-gpu-test"
            || a == "--render-standpunkt-test"
            || a == "--feld-test"
            || a == "--feld-ki-test"
            || a == "--feld-cycles-test"
            || a == "--feld-seite-test"
    }) {
        if let Err(e) = atelier::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--gruendung-test" || a == "--gruendung-ki-test") {
        if let Err(e) = baukoerper::gruendung::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--giebel-test") {
        if let Err(e) = baukoerper::giebelprobe::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--griff-test" || a == "--griff-ki-test") {
        if let Err(e) = greifen::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--schacht-test" || a == "--schacht-ki-test") {
        if let Err(e) = profilbau::schnitt::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-09");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--umformen-test" || a == "--umformen-ki-test") {
        if let Err(e) = umformen::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-07");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--profilbau-test" || a == "--profilbau-ki-test") {
        if let Err(e) = profilbau::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-08");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--gelaende-test") {
        if let Err(e) = gelaende::erdarbeit::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/BIM-08");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--profil-test" || a == "--profil-ki-test") {
        let ai = std::env::args_os().any(|a| a == "--profil-ki-test");
        if let Err(e) = profil::run(ai) {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-05");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--journal-test") {
        if let Err(e) = journal::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-07");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--bildbefund-test" || a == "--bildbefund-ki-test") {
        let live = std::env::args_os().any(|a| a == "--bildbefund-ki-test");
        if let Err(e) = laserscan::modell::bild::probe::run(live) {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-13");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--bestandsraum-test") {
        if let Err(e) = laserscan::modell::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-14");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--masskontrolle-test") {
        if let Err(e) = aufmass::kontrollstand::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-16");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--folgen-test") {
        if let Err(e) = folgen::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-06");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--quellen-test") {
        if let Err(e) = aufmass::belege::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-12");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--rundgang-test") {
        if let Err(e) = uebergaenge::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-10");
            let _ = std::fs::write(dir.join("Fehler-Rundgang.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--tiefenkarte-test") {
        if let Err(e) = bildserie::oberflaeche::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-10");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--ausgleich-test" || a == "--spur-test") {
        if let Err(e) = bildserie::messprobe::run(std::env::args_os().any(|a| a == "--spur-test")) {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-08");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--raumtiefe-test") {
        if let Err(e) = bildserie::raum::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-07");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--flaechen-test") {
        if let Err(e) = laserscan::befund::probe() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-11");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--bildfolge-test") {
        if let Err(e) = bildserie::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-06");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--scan-test") {
        if let Err(e) = laserscan::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-09");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--bezug-test") {
        if let Err(e) = vermessung::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-08");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--kamera-test") {
        if let Err(e) = kamera::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-05");
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let complex_storage = std::env::args_os().any(|a| a == "--speicher-komplex");
    if complex_storage || std::env::args_os().any(|a| a == "--speicher-test") {
        if let Err(e) = modellkern::storage_probe(complex_storage) {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-09");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("Speicherfehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--aufnahme-test") {
        if let Err(e) = aufnahme::dialog::probe::run() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-09");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--wohnhaus-test") {
        if let Err(e) = wohnhaus::export() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Wohnhaus");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--mitrechnung-test") {
        // LIVE-01: Messung am Referenzwohnhaus
        if let Err(e) = mitrechnung::messlauf::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().any(|a| a == "--kern-probe") {
        if let Err(e) = modellkern::probe() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-03");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("Fehler.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if let Some(size) = std::env::args()
        .skip(1)
        .find_map(|s| s.strip_prefix("--campus-test=").map(str::to_owned))
    {
        std::process::exit(messung::campus::cli(&size));
    }
    if let Some(size) = std::env::args().skip(1).find_map(|s| {
        s.strip_prefix("--messung=")
            .and_then(|n| n.parse::<usize>().ok())
    }) {
        if matches!(size, 1000 | 10000 | 50000) {
            messung::run(size);
            return;
        }
        std::process::exit(2)
    }
    if std::env::args().any(|a| a == "--detail-test") {
        let result = assistenz::probe();
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Detail-KI.json");
        std::fs::write(path, serde_json::to_string_pretty(&result).unwrap()).unwrap();
        if result.is_err() {
            std::process::exit(1)
        }
        return;
    }
    if std::env::args().any(|a| a == "--diktat-test") {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let result = std::fs::read(root.join("Teststimme.wav"))
            .map_err(|e| e.to_string())
            .and_then(sprache::transkript);
        std::fs::write(root.join("Diktat.txt"), format!("{result:?}")).unwrap();
        if result.is_err() {
            std::process::exit(1)
        }
        return;
    }
    if std::env::args().any(|a| a == "--ki-test") {
        let r = probe::ai();
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/KIONOV.plan.png")).unwrap();
    let aufnahme3d = std::env::args_os().any(|a| a == "--plan-3d")
        .then(|| std::env::args_os().skip_while(|a| a != "--capture").nth(1))
        .flatten().map(std::path::PathBuf::from);
    let groesse = if aufnahme3d.is_some() {
        modellkern::fachansicht::probe::groesse().unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2)
        })
    } else {
        fensterprobe::size().unwrap_or([1440., 900.])
    };
    let settings = eframe::NativeOptions {
        renderer: if std::env::args_os().any(|arg| arg == "--cpu") {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        depth_buffer: 32,
        stencil_buffer: 0,
        multisampling: 0,
        viewport: if aufnahme3d.is_some() || raum::einstieg::probe::enabled()
            || laserscan::wolken::probe::enabled()
            || raum::messfenster::work()
            || raum::messfenster::changes()
            || fensterprobe::size().is_some()
        {
            egui::ViewportBuilder::default()
                .with_active(false)
                .with_position([-8192., 0.])
                .with_taskbar(false)
        } else {
            egui::ViewportBuilder::default()
        }
        .with_icon(icon)
        .with_maximized(std::env::args_os().any(|a| a == "--geteilt"))
        .with_inner_size(groesse)
        .with_decorations(
            !raum::einstieg::probe::enabled()
                && !laserscan::wolken::probe::enabled()
                && !raum::messfenster::full()
                && !fensterprobe::scaled(),
        )
        .with_min_inner_size([720., 620.]),
        persist_window: false,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        concat!("KIONOV.plan  ·  CAD NG  ·  ", env!("CARGO_PKG_VERSION")),
        settings,
        Box::new(move |cc| {
            crate::raum::gpu_init(cc);
            crate::atelier::install(cc);
            let mut p = Box::new(app::Plan::new(&cc.egui_ctx));
            let skizzenstart = entwurf::Skizzenstart::aus(std::env::args_os().skip(1));
            let entry = std::env::args_os()
                .skip(1)
                .map(std::path::PathBuf::from)
                .find(|path| {
                    path.extension().and_then(|v| v.to_str()).is_some_and(|s| {
                        s.eq_ignore_ascii_case("json") || s.eq_ignore_ascii_case("kplan")
                    })
                });
            if let Some(png) = aufnahme3d {
                let projekt = entry.ok_or("Bitte eine .kplan-Datei angeben.")?;
                let probe = modellkern::fachansicht::probe::Probe::starten(p, projekt, png)?;
                return Ok(Box::new(probe));
            }
            if let Some([width, _]) = fensterprobe::size() {
                fensterprobe::setup(&mut p, &cc.egui_ctx, width as u32);
            } else if laserscan::wolken::probe::enabled() {
                laserscan::wolken::probe::setup(cc);
            } else if raum::einstieg::probe::enabled() {
                raum::einstieg::probe::setup(&mut p, cc);
            } else if raum::messfenster::enabled() {
                crate::raum::messfenster::setup(&mut p, cc);
            } else if entry.is_none()
                && !std::env::args().any(|a| {
                    matches!(
                        a.as_str(),
                        "--studio" | "--parallel" | "--bilder" | "--ablauf" | "--entwurf" | "--handskizze" | "--raumentwurf" | "--moebel"
                    )
                })
            {
                if std::env::args().any(|a| matches!(a.as_str(), "--schnitt" | "--schnitt-ki")) {
                    p.open_section();
                } else {
                    if std::env::args().any(|a| matches!(a.as_str(), "--haus" | "--haus-ki")) {
                        p.sample_house();
                    } else if std::env::args()
                        .any(|a| matches!(a.as_str(), "--treppe" | "--treppe-ki"))
                    {
                        p.sample_stair();
                    } else if std::env::args().any(|a| a == "--europa-ki") {
                        p.sample_output();
                    } else {
                        p.sample_workshop();
                        // UX-05: Der Startzustand trägt dieselben Wandtypen wie „Beispiel öffnen“.
                        p.beispiel_typen();
                        if std::env::args()
                            .any(|a| design_capture_arg(&a))
                        {
                            p.start_group(&[1, 2, 4, 20, 24]);
                        }
                    }
                    p.back.clear();
                    p.future.clear();
                }
            }
            if std::env::args().any(|a| a == "--drehbilder") {
                let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("Test/Campus/Bueropark-xxl.json");
                let (doc, book) =
                    detail::decode(&std::fs::read(path).expect("XXL-Projekt")).expect("XXL-Inhalt");
                assert_eq!(doc.items.len(), 13488);
                p.load_project(doc, book, "Büropark XXL");
                p.perspective = true;
                p.bau.gap = 0.;
                p.bau.cap = true;
                p.notice = None;
            } else if std::env::args().any(|a| a == "--campus-bilder") {
                p.open_entry();
            } else if entry.is_none() && std::env::args_os().any(|a| a == "--moebel") {
                if std::env::args_os().any(|a|a=="--bibliothek-3d"){
                    if let Err(e)=p.asset_demo(){p.note(&e,true);}
                }
                else if let Err(e) = p.furniture_demo() { p.note(&e,true); }
                else if std::env::args_os().any(|a|a=="--holzschubkaesten") {
                    if let Err(e)=p.drawer_demo(){p.note(&e,true);}
                }
                else if std::env::args_os().any(|a|a=="--tischlerei") { p.open_joinery(); }
            } else if entry.is_none() && std::env::args_os().any(|a| a == "--raumentwurf") {
                let result = if std::env::args_os().any(|a|a=="--wohnhaus-h1") {
                    p.furnished_house_case()
                }else if std::env::args_os().any(|a|a=="--kuechentuer" || a=="--kuehlschrank") {
                    p.kitchen_wall_case().and_then(|_|{
                        let host=p.section_wall().ok_or("Küchenwand fehlt.")?.id;
                        let report=p.kitchen_door(900)?;
                        let door=p.doc.items.iter().find(|o|o.host==host && o.kind==crate::kern::Kind::Door)
                            .ok_or("Küchentür fehlt.")?.clone();
                        if std::env::args_os().any(|a|a=="--kuehlschrank"){
                            p.fridge_command(true)?;
                        }else{
                            p.section_at(&door);
                        }
                        p.select(None);
                        p.note(&report,false);
                        Ok(())
                    })
                }else if std::env::args_os().any(|a|a=="--kuechenwand") {
                    p.kitchen_wall_case()
                }else if std::env::args_os().any(|a|a=="--schrank-3d") {
                    p.cabinet_perspective(std::env::args_os().any(|a|a=="--italiano"))
                }else if std::env::args_os().any(|a|a=="--schrankdialog") {
                    p.cabinet_case(std::env::args_os().any(|a|a=="--italiano"))
                }else if std::env::args_os().any(|a|a=="--werkstattfolge") {
                    p.furnished_sequence(std::env::args_os().any(|a|a=="--italiano"))
                }else if std::env::args_os().any(|a|a=="--sturz") {
                    p.lintel_case(&cc.egui_ctx)
                }else if std::env::args_os().any(|a|a=="--abfolge") {
                    p.coordinated_design_case(std::env::args_os().any(|a|a=="--italiano"))
                }else{p.room_design_case()};
                if let Err(e) = result {
                    p.note(&e,true);
                }
            } else if entry.is_none() && std::env::args_os().any(|a| a == "--leitungsprobe") {
                let multiple = std::env::args_os().any(|a| a == "--mehrfach");
                let result = if std::env::args_os().any(|a| a == "--abfolge") {
                    p.sequence_case(std::env::args_os().any(|a| a == "--italiano"))
                } else {p.service_case(&cc.egui_ctx, multiple)};
                if let Err(e) = result {
                    p.note(&e,true);
                }
            } else if entry.is_some() || skizzenstart.is_some()
                || std::env::args_os()
                    .skip(1)
                    .all(|a| a == "--cpu" || a == "--geteilt" || a == "--hanghaus" || a == "--wohnhaus" || a == "--rendern" || a == "--entwurf" || a == "--handskizze")
            {
                p.enable_files(
                    std::env::current_exe()
                        .ok()
                        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")))
                        .join("Lokal/Arbeitsstaende"),
                );
                p.open_entry();
                p.start_render = std::env::args_os().any(|a| a == "--rendern");
                if let Some(start) = skizzenstart {
                    start.oeffnen(&mut p);
                } else if let Some(path) = entry {
                    p.start_fachansicht = std::env::args_os().any(|a| a == "--plan-3d");
                    p.request_path(path);
                } else if std::env::args_os().any(|a| a == "--handskizze") {
                    p.request_sketch();
                } else if std::env::args_os().any(|a| a == "--entwurf") {
                    p.request_concept();
                } else if std::env::args_os().any(|a| a == "--hanghaus") {
                    p.request_hill();
                    if std::env::args_os().any(|a| a == "--geteilt") && p.book.house.is_some() {
                        p.workspace.inspector = None;
                        p.split_section();
                    }
                } else if p.start_render || std::env::args_os().any(|a| a == "--wohnhaus") {
                    p.request_residence();
                }
            } else if std::env::args().any(|a| matches!(a.as_str(), "--alltag" | "--alltag-stopp"))
            {
                p.enable_files(
                    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Alltag-Arbeit"),
                );
                if std::env::args().any(|a| a == "--alltag") {
                    p.open_entry();
                }
            }
            p.konto.starten(fensterprobe::size().is_some());
            if std::env::args_os().any(|a| a == "--konto") {
                p.konto.show();
            }
            Ok(p)
        }),
    ) {
        if std::env::args_os().any(|a| a == "--plan-3d") && std::env::args_os().any(|a| a == "--capture") {
            eprintln!("{e}");
            std::process::exit(2)
        }
        rfd::MessageDialog::new()
            .set_title("KIONOV.plan")
            .set_description(e.to_string())
            .show();
        std::process::exit(1)
    }
}

pub(crate) use eframe::egui as library_egui;
