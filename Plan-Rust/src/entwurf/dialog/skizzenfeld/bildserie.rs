//! Freiwillige Wiederholungsprüfung mit unveränderten, separat entpackten
//! Handzeichnungen. Eingaben aus dem Prüfblatt erreichen die Erkennung
//! ausschließlich als Pixel bzw. als zwei dokumentierte Auswahlen.
use super::*;
use crate::entwurf::skizze::zugang;
use sha2::{Digest, Sha256};
use std::path::Path;
mod croydon;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Blatt {
    datei: String,
    sha256: String,
    raeume: usize,
    auswahl: Option<[XY; 2]>,
}

fn uebernehmen(p: &mut Plan, pad: &mut Pad) -> R<()> {
    let v = pad.state.0.prepare(p, pad.state.1.as_deref(), None)?;
    if !v.doc.items.starts_with(&p.doc.items) {
        return Err("Bereits vorhandene Bauteile wurden geändert.".into());
    }
    pad.preview = Some(v);
    pad.uebernehmen(p)
}

fn pruefen(quelle: &Path, fall: &Blatt) -> R<(usize, usize, usize)> {
    let pfad = Path::new(&fall.datei);
    if pfad
        .components()
        .any(|k| !matches!(k, std::path::Component::Normal(_)))
    {
        return Err("Relativen Archivpfad prüfen.".into());
    }
    let bytes = std::fs::read(quelle.join(pfad)).map_err(|e| e.to_string())?;
    if format!("{:x}", Sha256::digest(&bytes)) != fall.sha256 {
        return Err("Prüfsumme der Vorlage weicht ab.".into());
    }
    let bild = Arc::new(Photo::load(&bytes)?);
    let g = &bild.gray;
    // Unbemaßte Serie. Das Bezugsmaß umfasst auch den weißen Blattrand.
    let mut pad = Pad::default();
    pad.state.1 = Some(Arc::clone(&bild));
    pad.state.0 = Sketch {
        room: false,
        length: 12.,
        reference: vec![[0., 0.], [g.width().max(g.height()) as f64, 0.]],
        assumed: true,
        ..Default::default()
    };
    let mut p = Plan::new(&Default::default());
    p.replace(Doc::default(), "Bildserie");
    let treffer = linien::detect(g, false);
    if let Some([oben, unten]) = fall.auswahl {
        if treffer.is_ok() {
            return Err("Die zwei Teile wurden ohne Auswahl zusammengefasst.".into());
        }
        pad.reset_tool(Tool::Teil);
        pad.gefunden(linien::waehlen(g, oben, false)?);
        pad.state.0.angle = 13.;
        pad.state.0.shift = [2.50, -1.30];
        let vor = pad.state.0.placement()?;
        uebernehmen(&mut p, &mut pad)?;
        if crate::raeume::erkennen(&p.doc).len() != 2 {
            return Err("Erste Auswahl hat keine zwei Räume.".into());
        }
        pad.weiterer_teil();
        pad.gefunden(linien::waehlen(g, unten, false)?);
        let nach = pad.state.0.placement()?;
        for punkt in [oben, unten, [0., 0.]] {
            let versatz = vor.world(punkt).dist(nach.world(punkt));
            if !versatz.is_finite() || versatz > 1e-8 {
                return Err(format!("Bildversatz von {versatz} m."));
            }
        }
    } else {
        pad.gefunden(treffer?);
    }
    uebernehmen(&mut p, &mut pad)?;
    if p.book.skizzen.len() != 1 || !p.book.skizzen[0].assumed || p.book.skizzen[0].png.is_empty() {
        return Err("Eine Bildvorlage mit sichtbarer Maßannahme erwartet.".into());
    }
    let raeume = crate::raeume::erkennen(&p.doc);
    if raeume.len() != fall.raeume
        || raeume
            .iter()
            .any(|r| !r.innen || !r.flaeche.is_finite() || r.flaeche <= 0.)
    {
        return Err(format!(
            "{} Räume statt {} oder Innenfläche prüfen.",
            raeume.len(),
            fall.raeume
        ));
    }
    let tueren = p.doc.items.iter().filter(|x| x.kind == Kind::Door).count();
    let offen = zugang::verbindungen(&p.doc, &raeume)
        .into_iter()
        .filter(|art| *art != zugang::Verbindung::Zugang)
        .count();
    if offen > 0 {
        // Der Befund bleibt ein Befund. Nur in einer gesonderten Kopie
        // eine vorgeschlagene, in der Zeichnung fehlende Verbindung prüfen.
        let s = &pad.state.0;
        let namen = vec![""; raeume.len()];
        let orte = s.innentueren(&p.doc, &Doc::default(), &raeume, &namen, 0.9)?;
        let t = orte.first().ok_or("Zusätzliche Verbindung fehlt.")?;
        let mut neu = s.clone();
        neu.lines.cuts.push(t.schnitt);
        let original = p.doc.clone();
        if !p.apply_step(false)? || !p.doc.items.is_empty() {
            return Err("Rücknahme des Ausgangsstands prüfen.".into());
        }
        let b = neu.prepare(&p, None, None)?;
        if !p.apply_step(true)? || p.doc != original {
            return Err("Wiederholung des Ausgangsstands prüfen.".into());
        }
        let nach = crate::raeume::erkennen(&b.doc);
        if t.zusaetzlich != offen
            || t.laengster != 4
            || b.doc.items.len() != p.doc.items.len() + 1
            || nach.len() != raeume.len()
            || zugang::verbindungen(&b.doc, &nach)
                .iter()
                .any(|a| *a != zugang::Verbindung::Zugang)
            || raeume
                .iter()
                .zip(&nach)
                .any(|(a, b)| (a.flaeche - b.flaeche).abs() > 1e-6)
        {
            return Err("Raumaufteilung und Innentür vergleichen.".into());
        }
        println!(
            "Ergänzung separat · {} Orte · {} weitere Räume erreichbar",
            orte.len(),
            t.zusaetzlich
        );
    }
    Ok((raeume.len(), tueren, offen))
}

#[test]
#[ignore = "Erfordert die separat entpackten ROBIN++-Vorlagen. Siehe Test/ENT-03/Skizzen.md."]
fn handzeichnungen_aus_dem_archiv_ins_modell() {
    let ordner = std::env::var_os("PLAN_TEST_ROBIN")
        .expect("PLAN_TEST_ROBIN auf das Verzeichnis mit ROBIN++ setzen.");
    let alle: Vec<Blatt> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/Test/ENT-03/Bildserie.json"
    )))
    .unwrap();
    assert_eq!(alle.len(), 51);
    let (mut zimmer, mut tueren, mut unklar, mut auswahl) = (0, 0, 0, 0);
    let mut fehler = Vec::new();
    for blatt in &alle {
        match pruefen(Path::new(&ordner), blatt) {
            Ok((n, t, u)) => {
                zimmer += n;
                tueren += t;
                unklar += u;
                auswahl += usize::from(blatt.auswahl.is_some());
                println!(
                    "{} · {n} Räume · {t} Türen · {u} Zugänge offen",
                    blatt.datei
                );
            }
            Err(e) => fehler.push(format!("{} · {e}", blatt.datei)),
        }
    }
    println!("{} Zeichnungen · {auswahl} mit Auswahl · {zimmer} Räume · {tueren} Türen · {unklar} Zugänge offen", alle.len());
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    assert_eq!((zimmer, auswahl, tueren, unklar), (204, 3, 223, 9));
}

#[test]
fn raster_allein_ergibt_keinen_raum() {
    // Das Raster ist in horizontaler und vertikaler Richtung unterschiedlich.
    let mut blatt = image::GrayImage::from_fn(540, 422, |x, y| {
        image::Luma([if x % 17 == 8 || y % 21 == 9 { 179 } else { 255 }])
    });
    for einzeln in [true, false] {
        assert!(linien::detect(&blatt, einzeln).is_err());
        assert!(linien::waehlen(&blatt, [212., 212.], einzeln).is_err());
    }
    for x in 68..=462 {
        for y in 73..=351 {
            if x < 71 || x > 459 || y < 76 || (y > 348 && !(158..187).contains(&x)) {
                blatt.put_pixel(x, y, image::Luma([33]));
            }
        }
    }
    let l = linien::waehlen(&blatt, [212., 212.], true).unwrap();
    assert_eq!((l.ring.len(), l.luecken.len(), l.cuts.len()), (4, 1, 0));
}

#[test]
#[ignore = "Erfordert die beiden separat gerenderten Blätter von New Westminster. Siehe ENT-03."]
fn karopapier_fuenf_raeume_und_leeres_blatt() {
    let quelle = std::env::var_os("PLAN_TEST_SKIZZEN").expect("Eingangsordner fehlt");
    let laden = |nr: u8, erwartet: &str| {
        let datei = Path::new(&quelle).join(format!("New-Westminster-120-{nr}.png"));
        let bytes = std::fs::read(datei).expect("Gerenderte Seite");
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), erwartet);
        Arc::new(Photo::load(&bytes).unwrap())
    };
    let leer = laden(
        4,
        "d7493ba2626928ec36e4732e9d90014c1ed2b7c738fa5880a2f788b8d48825b3",
    );
    let ohne_text = image::imageops::crop_imm(&leer.gray, 110, 110, 768, 696).to_image();
    for g in [&leer.gray, &ohne_text] {
        assert!(linien::detect(g, true).is_err());
        assert!(linien::detect(g, false).is_err());
        assert!(linien::waehlen(g, [299., 377.], true).is_err());
    }
    let cafe = laden(
        3,
        "e1386109fa26dc5cad48922f11c56298974dad482de59b7b67e98618109af248",
    );
    assert!(linien::detect(&cafe.gray, false).is_err());
    for punkt in [[480., 885.], [216., 881.]] {
        assert!(linien::waehlen(&cafe.gray, punkt, true).is_err());
    }
    // Die Testmaße sind bewusst vorgegeben. Sie stammen nicht aus dem Raster.
    for (p, masse, soll) in [
        ([450., 356.], ["6", "3,5"], 21.),
        ([682., 409.], ["4", "2,50"], 10.),
        ([732., 478.], ["4", "1,5"], 6.),
        ([711., 586.], ["3", "2,5"], 7.5),
        ([727., 1011.], ["3,5", "2,50"], 8.75),
    ] {
        let mut pad = Pad::default();
        pad.state.1 = Some(cafe.clone());
        pad.state.0 = Sketch {
            room: true,
            innen: true,
            assumed: true,
            ..Default::default()
        };
        pad.reset_tool(Tool::Teil);
        pad.gefunden(linien::waehlen(&cafe.gray, p, true).unwrap());
        let s = &mut pad.state.0;
        assert_eq!(
            (
                s.lines.ring.len(),
                s.lines.luecken.len(),
                s.lines.cuts.len()
            ),
            (4, 1, 0)
        );
        assert!(s.bemassen(masse, "m").is_err());
        s.zuordnen(Some(false)).unwrap();
        *s = s.bemassen(masse, "m").unwrap();
        let mut plan = Plan::new(&Default::default());
        plan.replace(Doc::default(), "Einzelraum");
        uebernehmen(&mut plan, &mut pad).unwrap();
        let raeume = crate::raeume::erkennen(&plan.doc);
        assert_eq!(raeume.len(), 1);
        assert!((raeume[0].flaeche - soll).abs() < 1e-6);
        assert_eq!(plan.doc.items.len(), 5);
        assert_eq!(
            plan.doc
                .items
                .iter()
                .filter(|o| o.kind == Kind::Door)
                .count(),
            1
        );
        assert!(plan.book.skizzen[0].assumed && plan.book.skizzen[0].innen);
        println!(
            "Klick {p:?} · {:.2} m² · eine bestätigte Tür",
            raeume[0].flaeche
        );
    }
    for (x, y, w, h) in [(275, 296, 344, 211), (620, 930, 234, 184)] {
        let bild = image::imageops::crop_imm(&cafe.gray, x, y, w, h).to_image();
        let linien = linien::detect(&bild, true).unwrap();
        assert_eq!(
            (linien.ring.len(), linien.luecken.len(), linien.cuts.len()),
            (4, 1, 0)
        );
    }
}
