use super::depot::{self, Progress};
use super::*;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
const PASS: &str = "Nur für die lokale Probe · 3941";
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("Test/AUF-02/Referenz")
        .join(name)
}
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        use ring::rand::{SecureRandom, SystemRandom};
        let mut bytes = [0u8; 32];
        SystemRandom::new().fill(&mut bytes).unwrap();
        let p = std::env::temp_dir().join(format!("kplan-aufnahme-{}", depot::digest(&bytes)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn project(&self) -> PathBuf {
        self.0.join("Übung Neukopie.kplan")
    }
    fn copy(&self) -> PathBuf {
        let p = self.0.join("Aufnahme.kaufnahme");
        fs::copy(fixture("Chromium-Probe.kaufnahme"), &p).unwrap();
        p
    }
    fn published(&self) -> usize {
        let d = depot::folder(&self.project());
        if !d.exists() {
            return 0;
        }
        fs::read_dir(d).unwrap().count()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn load(path: &Path) -> transfer::Preview {
    transfer::preview(path, Zeroizing::new(PASS.into()), &Progress::default()).unwrap()
}
fn import(path: &Path, to: &Path) -> Study {
    let receipt = load(path).stage(to, &Progress::default()).unwrap();
    receipt.stage.publish().unwrap();
    receipt.entry
}
fn toggle(p: &Path, at: usize) {
    let mut bits = fs::read(p).unwrap();
    bits[at] ^= 1;
    fs::write(p, bits).unwrap()
}
#[test]
fn beide_browser_uebernehmen_nachweis_ort_und_kommazahl() {
    let t = Tmp::new();
    let mut library = Library::default();
    for browser in ["Chromium", "Edge"] {
        let f = fixture(&format!("{browser}-Probe.kaufnahme"));
        let p = load(&f);
        assert_eq!(p.data.captures.len(), 2);
        assert_eq!(p.data.areas.len(), 4);
        assert_eq!(
            p.data.place(&p.data.controls[0].area),
            "Erdgeschoss / Essen und Küche"
        );
        assert_eq!(p.data.captures[1].side, Side::W);
        assert_eq!(p.data.controls[0].mm, 1600.25);
        assert_eq!(
            p.data.controls[0].image.as_deref(),
            Some(p.data.captures[0].id.as_str())
        );
        assert!(p.data.captures[1].sharpness.unwrap() < 1.);
        let first = t.published();
        let receipt = p.stage(&t.project(), &Progress::default()).unwrap();
        let (next, _) = library.with(receipt.entry.clone()).unwrap();
        let written = receipt.stage.publish().unwrap();
        assert_eq!(first + written, t.published());
        let again = import(&f, &t.project());
        assert_eq!(receipt.entry, again);
        assert_eq!(next.with(again).unwrap().0, next);
        assert_eq!(t.published(), first + written);
        library = next;
    }
    let b = serde_json::to_vec(&library).unwrap();
    assert_eq!(serde_json::from_slice::<Library>(&b).unwrap(), library);
    assert!(depot::audit(&t.project(), &library, &Progress::default())
        .unwrap()
        .clear());
}
#[test]
fn video_nach_unterbrechung_bleibt_als_solches_gekennzeichnet() {
    for browser in ["Chromium", "Edge"] {
        let t = Tmp::new();
        let s = import(
            &fixture(&format!("{browser}-Kamera.kaufnahme")),
            &t.project(),
        );
        assert_eq!(s.data.captures.len(), 3);
        assert_eq!(s.data.captures[2].source, Source::Recovered);
        assert_eq!(s.data.captures[0].ext, "jpg");
        assert!(matches!(s.data.captures[2].ext.as_str(), "mp4" | "webm"));
        assert_eq!(t.published(), 3)
    }
}
#[test]
fn passphrase_authentisierung_und_blockgrenzen() {
    let t = Tmp::new();
    let pr = Progress::default();
    let fail = |path: &Path| transfer::preview(path, Zeroizing::new(PASS.into()), &pr).is_err();
    let p = t.copy();
    assert!(transfer::preview(&p, Zeroizing::new((PASS.to_string() + " ").into()), &pr).is_err());
    for i in [0, 8, 12, 16, 20, 36, 44, 48, 100] {
        toggle(&p, i);
        assert!(fail(&p), "Headerbyte {i}");
        toggle(&p, i)
    }
    let len = fs::metadata(&p).unwrap().len();
    fs::OpenOptions::new()
        .append(true)
        .open(&p)
        .unwrap()
        .write_all(b"!")
        .unwrap();
    assert!(fail(&p));
    fs::OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(len - 1)
        .unwrap();
    assert!(fail(&p));
    assert_eq!(t.published(), 0)
}
#[test]
fn fehler_im_letzten_tag_publiziert_keinen_frueheren_beleg() {
    let t = Tmp::new();
    let p = t.copy();
    let len = fs::metadata(&p).unwrap().len();
    toggle(&p, len as usize - 1);
    let r = load(&p).stage(&t.project(), &Progress::default());
    assert!(r.is_err());
    assert_eq!(t.published(), 0);
    toggle(&p, len as usize - 1);
    let preview = load(&p);
    toggle(&p, 60);
    assert!(preview.stage(&t.project(), &Progress::default()).is_err());
    assert_eq!(t.published(), 0)
}
#[test]
fn abbruch_und_verworfene_vorschau_hinterlassen_keine_daten() {
    let t = Tmp::new();
    let src = fixture("Raum.kaufnahme");
    let p = load(&src);
    let pr = Progress::default();
    assert_eq!(t.published(), 0);
    pr.stop();
    assert!(p.stage(&t.project(), &pr).is_err());
    assert_eq!(t.published(), 0);
    let r = load(&src)
        .stage(&t.project(), &Progress::default())
        .unwrap();
    assert_eq!(t.published(), 1);
    drop(r);
    assert_eq!(t.published(), 0)
}
#[test]
fn manipulierte_metadaten_und_doppelte_kontrollstrecken() {
    let m = load(&fixture("Raum.kaufnahme")).data;
    let mut a = m.clone();
    a.areas[0].parent = Some(a.areas[0].id.clone());
    assert!(a.validate().is_err());
    let mut a = m.clone();
    a.controls[0].a = m.controls[1].b.clone();
    a.controls[0].b = m.controls[1].a.clone();
    assert!(a.validate().is_err());
    let mut a = m.clone();
    a.controls[0].image = Some(m.controls[1].id.clone());
    assert!(a.validate().is_err());
    let mut a = m.clone();
    a.captures[0].motion = vec![[Some(20.); 7], [Some(9.); 7]];
    assert!(a.validate().is_err());
    let mut a = m.clone();
    a.captures[0].bytes = u64::MAX;
    assert!(a.validate().is_err());
    let mut a = m.clone();
    a.captures[0].name = "..\\fremd\\bild.jpg".into();
    assert!(a.validate().is_ok());
    let t = Tmp::new();
    assert!(depot::path(&t.project(), "../fremd").is_err());
}
#[test]
fn fehlend_geaendert_und_verifizierte_kopie() {
    let t = Tmp::new();
    let src = fixture("Chromium-Probe.kaufnahme");
    let to = t.0.join("Kopie.kplan");
    let proj = t.project();
    let study = import(&src, &proj);
    let f = &study.data.captures[0];
    let hash = &study.hashes[&f.id];
    let (m, _) = Library::default().with(study.clone()).unwrap();
    let pr = Progress::default();
    depot::copy(&proj, &to, &m, &pr).unwrap();
    let path = depot::path(&proj, hash).unwrap();
    let mut out = fs::OpenOptions::new().write(true).open(&path).unwrap();
    out.seek(SeekFrom::Start(0)).unwrap();
    out.write_all(b"X").unwrap();
    drop(out);
    let a = depot::audit(&proj, &m, &pr).unwrap();
    assert!(!a.clear());
    assert!(!a.valid(hash));
    assert!(depot::audit(&to, &m, &pr).unwrap().clear());
    assert!(load(&src).stage(&proj, &pr).is_err());
    assert_eq!(fs::read(&path).unwrap()[0], b'X');
    fs::remove_file(path).unwrap();
    assert!(!depot::audit(&proj, &m, &pr).unwrap().clear());
    assert_eq!(import(&src, &proj), study);
    assert!(depot::audit(&proj, &m, &pr).unwrap().clear());
}
#[test]
fn namenskonflikt_und_abweichender_stand_sind_getrennt() {
    let t = Tmp::new();
    let s = import(&fixture("Raum.kaufnahme"), &t.project());
    let (m, i) = Library::default().with(s.clone()).unwrap();
    assert_eq!(i, 0);
    let mut changed = s.clone();
    changed.data.name = "Neue, widersprechende Fassung".into();
    assert!(m.with(changed.clone()).is_err());
    changed.data.revision += 1;
    assert_eq!(m.with(changed).unwrap().0.len(), 2)
}
