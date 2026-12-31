//! Freiwillige Wiederholungsprüfung mit unveränderten, separat entpackten
//! Handzeichnungen. Eingaben aus dem Prüfblatt erreichen die Erkennung
//! ausschließlich als Pixel bzw. als zwei dokumentierte Auswahlen.
use super::*;
use crate::entwurf::skizze::zugang;
use sha2::{Digest, Sha256};
use std::path::Path;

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
    assert_eq!((zimmer, auswahl), (204, 3));
}
