//! LAND-13 · Luftbilder lagerichtig im Lageplan. Das Bild bleibt eine externe
//! Datei. Es wird im Hintergrund gelesen, gegen Prüfsumme und Pixelzahl der
//! Zuordnung geprüft, verkleinert und bis zum nächsten Wechsel behalten. Es
//! gibt keinen Netzabruf, und der Dateipfad kommt nicht ins Projekt.
use super::*;
use crate::grundstueck::umgebung::{Ebene, Luftbild};
use std::collections::BTreeMap;
use std::path::{Component, PathBuf};
use std::sync::{
    mpsc::{sync_channel, Receiver, TryRecvError},
    Arc, Mutex,
};

/// Längste Seite im Grafikspeicher.
const KANTE: usize = 4096;
/// So viele Bilder liegen gleichzeitig im Grafikspeicher.
const GLEICHZEITIG: usize = 4;
const MEGAPIXEL: u64 = 64;
const DECKKRAFT: f32 = 0.85;

/// In dieser Sitzung gewählte Dateien, geordnet nach Prüfsumme.
static PFADE: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());

pub(super) fn merken(summe: &str, pfad: PathBuf) {
    if let Ok(mut p) = PFADE.lock() {
        p.insert(summe.into(), pfad);
    }
}
fn gemerkt(summe: &str) -> Option<PathBuf> {
    PFADE.lock().ok()?.get(summe).cloned()
}
/// Der Dateiname stammt aus dem Projekt. Er darf nur im Projektordner suchen.
fn im_ordner(ordner: &Path, datei: &str) -> Option<PathBuf> {
    let mut teile = Path::new(datei).components();
    match (teile.next(), teile.next()) {
        (Some(Component::Normal(n)), None) if !datei.contains(['/', '\\', ':']) => Some(ordner.join(n)),
        _ => None,
    }
}

/// Liest und prüft ein Bild. Größere Bilder werden auf `kante` verkleinert.
pub(super) fn laden(pfade: &[PathBuf], summe: &str, karte: &Karte, kante: usize) -> R<ColorImage> {
    let mut fehler = "Die Bilddatei liegt nicht im Projektordner. Bitte das Bild wählen.".to_owned();
    for pfad in pfade {
        let bytes = match lesen_lokal(pfad) {
            Ok(b) => b,
            // Nicht vorhanden ist der Normalfall, zu groß dagegen nicht.
            Err(e) if pfad.is_file() => {
                fehler = e;
                continue;
            }
            Err(_) => continue,
        };
        if sha(&bytes) != summe {
            fehler = "Die Datei ist nicht das zugeordnete Bild. Die Prüfsumme weicht ab.".into();
            continue;
        }
        return bild_lesen(&bytes, karte, kante);
    }
    Err(fehler)
}
fn bild_lesen(bytes: &[u8], karte: &Karte, kante: usize) -> R<ColorImage> {
    let leser = || image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string());
    let (b, h) = leser()?.into_dimensions().map_err(|_| "Bildgröße nicht lesbar.".to_owned())?;
    if (b, h) != (karte.breite_px, karte.hoehe_px) {
        return Err(format!("Das Bild hat {b} × {h} Pixel, zugeordnet sind {} × {}.", karte.breite_px, karte.hoehe_px));
    }
    if b == 0 || h == 0 || b as u64 * h as u64 > MEGAPIXEL * 1_000_000 {
        return Err(format!("Das Bild hat mehr als {MEGAPIXEL} Megapixel. Bitte zuschneiden oder verkleinern."));
    }
    let mut leser = leser()?;
    let mut grenzen = image::Limits::default();
    grenzen.max_alloc = Some(768 << 20);
    leser.limits(grenzen);
    let bild = leser.decode().map_err(|_| "Das Bild ist nicht lesbar.".to_owned())?;
    let k = (kante as f64 / b.max(h) as f64).min(1.);
    let bild = if k < 1. {
        let seite = |x: u32| ((x as f64 * k).round() as u32).max(1);
        bild.thumbnail_exact(seite(b), seite(h))
    } else {
        bild
    }
    .into_rgba8();
    let [w, h] = [bild.width() as usize, bild.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied([w, h], bild.as_raw()))
}

/// Verzerrungsfreies Viereck: Jede Bildecke liegt auf ihrer Gitterkoordinate.
pub(super) fn viereck(b: &Luftbild, textur: TextureId, bild: &impl Fn(XY) -> Pos2) -> epaint::Mesh {
    let mut m = epaint::Mesh::with_texture(textur);
    let uv = [pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)];
    for (p, uv) in b.ecken().into_iter().zip(uv) {
        m.vertices.push(epaint::Vertex { pos: bild(p), uv, color: Color32::WHITE.gamma_multiply(DECKKRAFT) });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    m
}

enum Eintrag {
    Laedt(Receiver<R<ColorImage>>),
    Fertig(TextureHandle),
    Fehler(String),
}
#[derive(Default)]
struct Speicher(BTreeMap<String, Eintrag>);

pub(super) enum Zustand {
    Bild(TextureId),
    Laedt,
    Offen(String),
}

fn speicher(c: &Context) -> Arc<Mutex<Speicher>> {
    c.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Speicher>>>(Id::new("grundstueck.luftbilder")).clone())
}
/// Nach einer neuen Dateiwahl noch einmal versuchen.
fn vergessen(c: &Context, summe: &str) {
    if let Ok(mut s) = speicher(c).lock() {
        s.0.remove(summe);
    }
}

/// Zustand der sichtbaren Luftbilder in der Reihenfolge der Ebenen. Startet
/// höchstens einen Ladevorgang zur gleichen Zeit.
pub(super) fn zustaende(c: &Context, g: &Grundstueck, ordner: Option<&Path>) -> Vec<Zustand> {
    let gesucht: Vec<(&Quelle, &Karte)> = sichtbare(g).filter_map(|e| Some((e.datei.as_ref()?, &e.bild.as_ref()?.karte))).collect();
    let speicher = speicher(c);
    let Ok(mut s) = speicher.lock() else { return vec![] };
    // Ausgeblendete Bilder geben ihren Platz frei.
    s.0.retain(|k, _| gesucht.iter().take(GLEICHZEITIG).any(|(q, _)| &q.pruefsumme == k));
    let mut out = Vec::new();
    for (i, (q, karte)) in gesucht.into_iter().enumerate() {
        if i >= GLEICHZEITIG {
            out.push(Zustand::Offen(format!("Höchstens {GLEICHZEITIG} Luftbilder gleichzeitig. Andere ausblenden.")));
            continue;
        }
        let k = &q.pruefsumme;
        let fertig = match s.0.get(k) {
            Some(Eintrag::Laedt(rx)) => match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("Das Bild ist nicht lesbar.".into())),
            },
            _ => None,
        };
        if let Some(r) = fertig {
            let neu = match r {
                Ok(b) => Eintrag::Fertig(c.load_texture(format!("Luftbild {k}"), b, TextureOptions::LINEAR)),
                Err(e) => Eintrag::Fehler(e),
            };
            s.0.insert(k.clone(), neu);
        }
        let frei = !s.0.values().any(|e| matches!(e, Eintrag::Laedt(_)));
        if frei && !s.0.contains_key(k) {
            let pfade: Vec<PathBuf> = gemerkt(k).into_iter().chain(ordner.and_then(|o| im_ordner(o, &q.datei))).collect();
            let kante = KANTE.min(c.input(|i| i.max_texture_side));
            let (tx, rx) = sync_channel(1);
            let (summe, karte, ctx) = (k.clone(), karte.clone(), c.clone());
            let start = std::thread::Builder::new().name("Luftbild".into()).spawn(move || {
                let _ = tx.send(laden(&pfade, &summe, &karte, kante));
                ctx.request_repaint();
            });
            let neu = match start {
                Ok(_) => Eintrag::Laedt(rx),
                Err(e) => Eintrag::Fehler(e.to_string()),
            };
            s.0.insert(k.clone(), neu);
        }
        out.push(match s.0.get(k) {
            Some(Eintrag::Fertig(t)) => Zustand::Bild(t.id()),
            Some(Eintrag::Fehler(e)) => Zustand::Offen(e.clone()),
            _ => Zustand::Laedt,
        });
    }
    if out.iter().any(|z| matches!(z, Zustand::Laedt)) {
        c.request_repaint_after(std::time::Duration::from_millis(100));
    }
    out
}
/// Sichtbare Ebenen mit einem vollständig zugeordneten Bild.
pub(super) fn sichtbare(g: &Grundstueck) -> impl Iterator<Item = &Ebene> {
    g.ebenen.iter().filter(|e| e.sichtbar && e.bild.is_some() && e.datei.is_some())
}

impl Ansicht {
    /// Zeichnet die Luftbilder unter alle anderen Ebenen. Wahr, wenn ein Bild
    /// zu sehen ist.
    pub(super) fn luftbilder_zeichnen(&self, painter: &Painter, g: &Grundstueck, bild: &impl Fn(XY) -> Pos2) -> bool {
        let mut gezeigt = false;
        for (e, z) in sichtbare(g).zip(zustaende(painter.ctx(), g, self.ordner.as_deref())) {
            let Some(b) = &e.bild else { continue };
            let mut text = format!("{} · {} · {}", e.name, e.quelle, if e.stand.is_empty() { "Stand unbekannt".into() } else { format!("Stand {}", e.stand) });
            match z {
                Zustand::Bild(t) => {
                    painter.add(Shape::mesh(viereck(b, t, bild)));
                    gezeigt = true;
                }
                Zustand::Laedt => text.push_str("\nBild wird geladen …"),
                Zustand::Offen(f) => {
                    text.push('\n');
                    text.push_str(&f);
                }
            }
            // Beschriftung am untersten Bildpunkt, sie bleibt auch bei Drehung lesbar.
            let unten = b.ecken().map(bild).into_iter().fold(pos2(0., f32::NEG_INFINITY), |a, p| if p.y > a.y { p } else { a });
            let zeile = painter.layout_no_wrap(text, sem(10.), INK);
            let feld = Align2::CENTER_TOP.anchor_size(unten + vec2(0., 4.), zeile.size());
            painter.rect_filled(feld.expand(3.), 3., Color32::from_white_alpha(215));
            painter.galley(feld.min, zeile, INK);
        }
        gezeigt
    }
    /// Zeile einer Luftbildebene im Reiter „Umgebung“.
    pub(super) fn luftbild_zeile(&mut self, ui: &mut Ui, g: &Grundstueck, e: &Ebene) {
        let (Some(q), Some(b)) = (&e.datei, &e.bild) else { return };
        ui.label(txt(format!("{} · 1 : {} · {} m je Pixel", q.datei, b.massstab, de(b.meter_je_px(), 3))));
        if !e.sichtbar {
            return;
        }
        let zustand = sichtbare(g).zip(zustaende(ui.ctx(), g, self.ordner.as_deref())).find(|(x, _)| x.name == e.name).map(|(_, z)| z);
        if let Some(Zustand::Offen(f)) = zustand {
            ui.label(RichText::new(f).size(12.).color(WARNUNG));
            if ui.small_button("Bild wählen …").on_hover_text("Dieselbe Datei wie bei der Zuordnung. Sie bleibt auf diesem Gerät.").clicked() {
                if let Some(pfad) = rfd::FileDialog::new().add_filter("Karte", &["png", "jpg", "jpeg"]).pick_file() {
                    merken(&q.pruefsumme, pfad);
                    vergessen(ui.ctx(), &q.pruefsumme);
                }
            }
        }
    }
}

/// Erfundenes Luftbild für die Fensterprobe: 78 × 72 m um den Prüffall, mit
/// den Grundstücksfarben an der Stelle der Flurstücke.
pub(super) fn probe(ansicht: &mut Ansicht) -> R<()> {
    let (m, ost, nord) = (0.1, -16., 62.);
    let bild = image::RgbImage::from_fn(780, 720, |u, v| {
        let (x, y) = (ost + (u as f64 + 0.5) * m, nord - (v as f64 + 0.5) * m);
        let in_feld = |a: [f64; 2], b: [f64; 2]| (a[0]..a[1]).contains(&x) && (b[0]..b[1]).contains(&y);
        let korn = ((u * 7 + v * 13) % 11) as u8;
        let farbe = if (-6.0..-2.).contains(&y) {
            [150, 150, 152]
        } else if in_feld([-12., -4.], [8., 18.]) || in_feld([10., 20.], [36., 44.]) {
            [168, 92, 74]
        } else if in_feld([0., 54.], [0., 26.]) {
            [150, 178, 112]
        } else {
            [112, 146, 92]
        };
        image::Rgb(farbe.map(|f: u8| f.saturating_add(korn)))
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    bild.write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let bytes = bytes.into_inner();
    let summe = sha(&bytes);
    let pfad = std::env::temp_dir().join(format!("KIONOV-Luftbild-{}.png", &summe[..12]));
    std::fs::write(&pfad, &bytes).map_err(|e| e.to_string())?;
    merken(&summe, pfad);
    let a = KartenAngabe {
        breite_px: 780,
        hoehe_px: 720,
        massstab: 500,
        dpi: 127.,
        ursprung: beispiel::xy(ost, nord),
        nord: 0.,
        bezug: Bezug::Utm32,
        hinweis: "Erfundenes Luftbild, Synthetische Testdaten KIONOV".into(),
    };
    ansicht.schritt(Schritt::Kontext(karte_zuordnen("Luftbild.png", &bytes, &a, Bezug::Utm32)?));
    ansicht.schritt(Schritt::Umgebung(crate::grundstueck::umgebung::Vorgang::AusKontext { kontext: 0, stand: "2026-06-15".into() }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grundstueck::beispiel::{grundstueck, xy};
    use crate::grundstueck::umgebung::Vorgang;

    const ROT: [u8; 3] = [255, 0, 0];
    const BLAU: [u8; 3] = [0, 0, 255];

    /// Prüfbild nach `Test/LAND-13/Handrechnung.md`, Abschnitt 1.
    fn pruefbild() -> Vec<u8> {
        let nah = |u: u32, v: u32, m: [u32; 2]| (m[0] - 4..m[0] + 4).contains(&u) && (m[1] - 4..m[1] + 4).contains(&v);
        let b = image::RgbImage::from_fn(400, 300, |u, v| {
            image::Rgb(if nah(u, v, [100, 50]) {
                ROT
            } else if nah(u, v, [300, 200]) {
                BLAU
            } else {
                [255; 3]
            })
        });
        let mut out = std::io::Cursor::new(Vec::new());
        b.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    fn zugeordnet(bytes: &[u8]) -> Grundstueck {
        let mut g = grundstueck().unwrap();
        let a = KartenAngabe {
            breite_px: 400,
            hoehe_px: 300,
            massstab: 500,
            dpi: 127.,
            ursprung: xy(10., 40.),
            nord: 0.75_f64.atan().to_degrees(),
            bezug: Bezug::Utm32,
            hinweis: "Erfundenes Luftbild".into(),
        };
        g.anwenden(Schritt::Kontext(karte_zuordnen("Luftbild.png", bytes, &a, Bezug::Utm32).unwrap())).unwrap();
        g.anwenden(Schritt::Umgebung(Vorgang::AusKontext { kontext: 0, stand: "2026-06-15".into() })).unwrap();
        g
    }
    fn ordner(name: &str, bytes: &[u8]) -> PathBuf {
        let o = std::env::temp_dir().join(crate::ausgabe::uid());
        std::fs::create_dir(&o).unwrap();
        std::fs::write(o.join(name), bytes).unwrap();
        o
    }
    fn gleich(a: XY, b: XY) {
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3, "{a:?} statt {b:?}");
    }

    /// Abnahme: Luftbild an zwei unabhängigen Punkten.
    #[test]
    fn luftbild_liegt_an_zwei_punkten_richtig() {
        let bytes = pruefbild();
        let g = zugeordnet(&bytes);
        let e = sichtbare(&g).next().unwrap();
        let b = e.bild.as_ref().unwrap();
        assert!((b.meter_je_px() - 0.1).abs() < 1e-12);
        gleich(b.gitter(100., 50.), xy(15., 30.));
        gleich(b.gitter(300., 200.), xy(22., 6.));
        for (ist, soll) in b.ecken().into_iter().zip([xy(10., 40.), xy(42., 16.), xy(24., -8.), xy(-8., 16.)]) {
            gleich(ist, soll);
        }
        let p = b.pixel(xy(22., 6.));
        assert!((p[0] - 300.).abs() < 1e-4 && (p[1] - 200.).abs() < 1e-4, "{p:?}");

        let o = ordner("Luftbild.png", &bytes);
        let q = e.datei.as_ref().unwrap();
        let karte = &b.karte;
        for kante in [4096, 200] {
            let bild = laden(&[o.join("Luftbild.png")], &q.pruefsumme, karte, kante).unwrap();
            assert_eq!(bild.size, if kante == 200 { [200, 150] } else { [400, 300] });
            // Der gezeichnete Ort eines Farbflecks ist sein Gitterpunkt.
            let auf_karte = |p: XY| pos2(((p[0] - xy(0., 0.)[0]) * 10.) as f32, (-(p[1] - xy(0., 0.)[1]) * 10.) as f32);
            let netz = viereck(b, TextureId::default(), &auf_karte);
            let [l, r, _, u] = std::array::from_fn(|i| netz.vertices[i].pos);
            for (ort, farbe) in [(xy(15., 30.), ROT), (xy(22., 6.), BLAU)] {
                let ziel = auf_karte(ort) - l;
                let (x, y) = (r - l, u - l);
                let (s, t) = (ziel.dot(x) / x.length_sq(), ziel.dot(y) / y.length_sq());
                let px = [(s * bild.size[0] as f32).round() as usize, (t * bild.size[1] as f32).round() as usize];
                let c = bild[(px[0], px[1])];
                let weit = [c.r(), c.g(), c.b()].iter().zip(farbe).map(|(a, b)| a.abs_diff(b)).max().unwrap();
                assert!(weit < 8, "{px:?} {c:?}");
            }
        }
        std::fs::remove_dir_all(o).unwrap();
    }

    #[test]
    fn falsche_oder_fehlende_bilder_werden_nicht_gezeigt() {
        let bytes = pruefbild();
        let g = zugeordnet(&bytes);
        let e = sichtbare(&g).next().unwrap();
        let (karte, summe) = (&e.bild.as_ref().unwrap().karte, &e.datei.as_ref().unwrap().pruefsumme);
        let mut anders = bytes.clone();
        anders.push(0);
        let o = ordner("Luftbild.png", &anders);
        let pfad = [o.join("Luftbild.png")];
        assert!(laden(&pfad, summe, karte, 4096).unwrap_err().contains("Prüfsumme"));
        assert!(laden(&[o.join("fehlt.png")], summe, karte, 4096).unwrap_err().contains("wählen"));
        let kleiner = Karte { breite_px: 399, ..karte.clone() };
        assert!(laden(&pfad, &sha(&anders), &kleiner, 4096).unwrap_err().contains("400 × 300"));
        // Der Name aus dem Projekt führt nie aus dem Projektordner hinaus.
        for name in ["../Luftbild.png", "a/b.png", "a\\b.png", "C:\\b.png", "C:b.png", "..", ""] {
            assert!(im_ordner(&o, name).is_none(), "{name}");
        }
        assert_eq!(im_ordner(&o, "Luftbild.png"), Some(o.join("Luftbild.png")));
        std::fs::remove_dir_all(o).unwrap();
    }

    /// Der Projektordner genügt. Die Oberfläche wartet dabei nicht.
    #[test]
    fn bild_kommt_im_hintergrund_und_verschwindet_mit_der_ebene() {
        let bytes = pruefbild();
        let mut g = zugeordnet(&bytes);
        let o = ordner("Luftbild.png", &bytes);
        let c = Context::default();
        assert!(matches!(zustaende(&c, &g, Some(o.as_path()))[..], [Zustand::Laedt]));
        let start = std::time::Instant::now();
        while !matches!(zustaende(&c, &g, Some(o.as_path()))[..], [Zustand::Bild(_)]) {
            assert!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // Zwischengespeichert: Die Datei wird nicht noch einmal gebraucht.
        std::fs::remove_dir_all(&o).unwrap();
        assert!(matches!(zustaende(&c, &g, Some(o.as_path()))[..], [Zustand::Bild(_)]));
        let ebene = sichtbare(&g).next().unwrap().name.clone();
        g.anwenden(Schritt::Umgebung(Vorgang::Sichtbar { ebene, an: false })).unwrap();
        assert!(zustaende(&c, &g, Some(o.as_path())).is_empty());
        assert!(speicher(&c).lock().unwrap().0.is_empty());
    }
}
