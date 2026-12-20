use super::*;
#[test]
fn schnellweg_aendert_die_bezugsachse_und_alle_abhaengigen_masse() {
    let dir = Sandbox::new();
    let path = dir.path("Achse.kplan");
    let (doc, book) = diagonal();
    let mut session = None;
    let v = save_active(&path, &doc, &book, None, &mut session).unwrap();
    // Wandanfang um 1 m zurücksetzen. Die Fenstergeometrie selbst bleibt gleich.
    let mut changed = doc.clone();
    changed.items[0].a = Pt::new(0.4, 1.2);
    let next = save_active(&path, &changed, &book, Some(&v.revision), &mut session).unwrap();
    assert_eq!(next.written, 2);
    assert_eq!(session.as_ref().unwrap().encoded, 2);
    let (a, b, r) = load(&path).unwrap();
    assert_eq!((&a, &b, &r), (&changed, &book, &next.revision));
    let m = BuildingModel::new(&a, &b).unwrap();
    let win = m.opening(&m.reference(2).unwrap()).unwrap();
    assert!((win.center - 6.).abs() < 1e-10);
    // Vollständiger Schreibweg in einer zweiten Datei, gleiche Revisionskette.
    let mirror = dir.path("Kontrolle.kplan");
    let base = save(&mirror, &doc, &book, None).unwrap();
    assert_eq!(
        save(&mirror, &a, &b, Some(&base.revision))
            .unwrap()
            .revision,
        r
    );
    let mut invalid = a.clone();
    invalid.items[0].b = Pt::new(0.4, 1.2);
    assert!(save_active(&path, &invalid, &b, Some(&r), &mut session).is_err());
    assert_eq!(load(&path).unwrap(), (a, b, r))
}
#[test]
fn gleiche_anzahl_ersetzt_kein_vertauschtes_oder_neues_objekt() {
    let dir = Sandbox::new();
    let path = dir.path("Reihenfolge.kplan");
    let (mut doc, book) = diagonal();
    let mut s = None;
    let base = save_active(&path, &doc, &book, None, &mut s).unwrap();
    doc.items.reverse();
    let next = save_active(&path, &doc, &book, Some(&base.revision), &mut s).unwrap();
    assert_eq!(
        (next.written, next.removed, next.revision.number),
        (0, 0, 2)
    );
    assert_eq!(load(&path).unwrap().0, doc);
    doc.items[0].id = 3;
    let end = save_active(&path, &doc, &book, Some(&next.revision), &mut s).unwrap();
    assert_eq!((end.written, end.removed, end.revision.number), (1, 1, 3));
    assert_eq!(load(&path).unwrap().0, doc)
}
#[test]
fn schnelle_aenderung_mit_externer_modifikation_bleibt_konflikt() {
    let dir = Sandbox::new();
    let path = dir.path("Parallel.kplan");
    let (doc, book) = diagonal();
    let mut s = None;
    let base = save_active(&path, &doc, &book, None, &mut s).unwrap();
    let mut changed = doc.clone();
    changed.items[1].sill = 0.83;
    let other = save(&path, &changed, &book, Some(&base.revision)).unwrap();
    let mut local = doc.clone();
    local.items[1].sill = 0.91;
    assert!(
        save_active(&path, &local, &book, Some(&base.revision), &mut s)
            .unwrap_err()
            .contains("Revisionskonflikt")
    );
    assert_eq!(load(&path).unwrap(), (changed, book, other.revision))
}

#[test]
fn sitzung_liest_nur_geaenderte_objektzeilen_und_nimmt_kein_zweites_fenster_vorweg() {
    let dir = Sandbox::new();
    let path = dir.path("Laufende Planung.kplan");
    let (d, b) = diagonal();
    let mut m = BuildingModel::new(&d, &b).unwrap();
    let mut tx = m.begin();
    tx.shift(&m.reference(2).unwrap(), 0.125).unwrap();
    m.commit(tx).unwrap();
    let (moved, book) = m.into_parts();
    let mut active = None;
    let first = save_active(&path, &d, &b, None, &mut active).unwrap();
    let (_, _, _, mut other) = load_active(&path).unwrap();
    assert_eq!(other.as_ref().unwrap().rows_read, 2);
    let same = save_active(&path, &d, &b, Some(&first.revision), &mut active).unwrap();
    assert_eq!(same.revision, first.revision);
    assert!(active.as_ref().unwrap().reused);
    assert_eq!(active.as_ref().unwrap().rows_read, 0);
    let next = save_active(&path, &moved, &book, Some(&first.revision), &mut active).unwrap();
    assert_eq!(next.written, 1);
    assert!(active.as_ref().unwrap().reused);
    assert_eq!(active.as_ref().unwrap().rows_read, 1);
    assert_eq!(active.as_ref().unwrap().encoded, 1);
    let mut changed = book.clone();
    changed.meta.revision = "B".into();
    let meta = save_active(&path, &moved, &changed, Some(&next.revision), &mut active).unwrap();
    assert!(active.as_ref().unwrap().reused);
    assert_eq!(active.as_ref().unwrap().rows_read, 0);
    let stale = save_active(&path, &d, &b, Some(&first.revision), &mut other).unwrap_err();
    assert!(stale.contains("Revisionskonflikt"));
    let erased = kern::apply(&moved, &[kern::Op::Delete { id: 2 }]).unwrap();
    let end = save_active(&path, &erased, &changed, Some(&meta.revision), &mut active).unwrap();
    assert!(active.as_ref().unwrap().reused);
    assert_eq!((end.removed, end.written), (1, 0));
    assert_eq!(load(&path).unwrap(), (erased, changed, end.revision))
}
#[test]
fn fremde_zeile_oder_trigger_darf_keinen_schnellen_speicherweg_nehmen() {
    let dir = Sandbox::new();
    let (d, b) = diagonal();
    for (i, q) in [
        "UPDATE objects SET body=X'7b7d' WHERE local_id=2",
        "UPDATE revisions SET digest='alt' WHERE number=1",
        "CREATE TRIGGER stoerung AFTER UPDATE ON project BEGIN DELETE FROM objects; END",
    ]
    .into_iter()
    .enumerate()
    {
        let path = dir.path(&format!("Fremdaenderung-{i}.kplan"));
        let start = save(&path, &d, &b, None).unwrap();
        let (_, _, _, mut active) = load_active(&path).unwrap();
        let mut next = b.clone();
        next.meta.revision = "B".into();
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(q)
            .unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(save_active(&path, &d, &next, Some(&start.revision), &mut active).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}
#[test]
fn schreibsitzung_wechselt_datei_ohne_die_quelle_zu_verwechseln() {
    let dir = Sandbox::new();
    let (d, b) = diagonal();
    let a = dir.path("A.kplan");
    let z = dir.path("Z.kplan");
    let mut active = None;
    let start = save_active(&a, &d, &b, None, &mut active).unwrap();
    let other = save_active(&z, &d, &b, None, &mut active).unwrap();
    assert_eq!(start.revision, other.revision);
    let mut m = b.clone();
    m.meta.revision = "X".into();
    let updated = save_active(&a, &d, &m, Some(&start.revision), &mut active).unwrap();
    assert!(!active.as_ref().unwrap().reused);
    assert_eq!(load(&a).unwrap().2, updated.revision);
    assert_eq!(load(&z).unwrap().2, other.revision)
}
use std::fs;
use std::path::{Path, PathBuf};
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("Test")
            .join(format!("Modellkern-{}", crate::ausgabe::uid()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        if self.0.parent() == Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("Test").as_path())
            && self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Modellkern-K-")
        {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
fn diagonal() -> (Doc, Book) {
    let wall = Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(1., 2.),
        b: Pt::new(7., 10.),
        thick: 0.25,
        ..Default::default()
    };
    let mut doc = Doc { items: vec![wall] };
    let mut opening = kern::opening(&doc, 1, Pt::new(4., 6.), Kind::Window, 2.).unwrap();
    opening.id = 2;
    doc.items.push(opening);
    (doc, Book::default())
}
#[test]
fn schräge_wand_bleibt_lokal_gebunden_und_revisionsgeschuetzt() {
    let (d, b) = diagonal();
    let mut m = BuildingModel::new(&d, &b).unwrap();
    let wall = m.reference(1).unwrap();
    let cut = m.reference(2).unwrap();
    let p = m.wall(&wall).unwrap();
    assert_eq!(p.gross_volume(), 7.5);
    assert!((p.net_volume() - 6.75).abs() < 1e-10);
    assert!((p.profile[0].dist(p.profile[1]) - 10.).abs() < 1e-10);
    assert_eq!(p.z, 0.);
    let mut tx = m.begin();
    tx.shift(&cut, 0.5).unwrap();
    let stale = m.begin();
    assert_eq!(m.commit(tx).unwrap().number, 1);
    assert!(m.commit(stale).unwrap_err().contains("Revisionskonflikt"));
    assert!(
        m.item(&cut)
            .unwrap()
            .a
            .dist(d.items[1].a + Pt::new(0.3, 0.4))
            < 1e-10
    );
    let mut tx = m.begin();
    tx.wall(&wall, Pt::new(0., 0.), Pt::new(9., 0.), 0.4, 2.8)
        .unwrap();
    let mut params = m.opening(&cut).unwrap();
    params.width = 1.5;
    params.sill = 1.;
    tx.opening(&cut, params).unwrap();
    m.commit(tx).unwrap();
    let i = m.item(&cut).unwrap();
    assert!((i.a.x - 4.75).abs() < 1e-9);
    assert_eq!((i.thick, i.sill), (0.4, 1.));
    let before = m.revision().clone();
    let mut tx = m.begin();
    tx.wall(&wall, Pt::default(), Pt::new(1., 0.), 0.3, 2.8)
        .unwrap();
    assert!(m.commit(tx).is_err());
    assert_eq!(m.revision(), &before);
}
#[test]
fn format_eins_zu_zwei_mit_geschossen_und_gewechselten_kennungen() {
    let dir = Sandbox::new();
    let mut d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    h.switch(&mut d, 1);
    let mut b = Book {
        house: Some(h),
        ..Book::default()
    };
    crate::identitaet::reconcile(&Doc::default(), &Book::default(), &d, &mut b);
    let key = BuildingModel::new(&d, &b).unwrap().reference(1).unwrap();
    assert!(key.token.starts_with('k'));
    let source = dir.path("Büro-Hof.json");
    let bytes = crate::detail::encode(&d, &b).into_bytes();
    fs::write(&source, &bytes).unwrap();
    let target = dir.path("Büro-Hof.kplan");
    let report = migrate(&source, &target).unwrap();
    assert_eq!(report.objects, d.items.len() * 2);
    assert_eq!(report.written, report.objects);
    assert_eq!(report.removed, 0);
    assert_eq!(report.revision.number, 1);
    assert_eq!(&fs::read(&target).unwrap()[..16], b"SQLite format 3\0");
    let (doc, book, rev) = load(&target).unwrap();
    assert_eq!((doc.clone(), book.clone()), (d, b));
    assert_eq!(rev, report.revision);
    let model = BuildingModel::new(&doc, &book).unwrap();
    assert_eq!(model.item(&key).unwrap().id, 1);
    let profile = model.plate(1).unwrap();
    assert!(profile.volume() > 0. && profile.z > 0.);
    assert_eq!(crate::detail::encode(&doc, &book).into_bytes(), bytes);
    assert!(migrate(&source, &source).is_err());
    assert!(migrate(&source, &target).is_err());
    assert_eq!(fs::read(&source).unwrap(), bytes);
    assert_eq!(load(&target).unwrap().2, rev);
}
#[test]
fn inkrementell_und_reproduzierbar_ohne_stille_ueberschreibung() {
    let dir = Sandbox::new();
    let (d, b) = diagonal();
    let mut m = BuildingModel::new(&d, &b).unwrap();
    let mut tx = m.begin();
    tx.shift(&m.reference(2).unwrap(), 0.125).unwrap();
    m.commit(tx).unwrap();
    let (shifted, book) = m.into_parts();
    let mut histories = Vec::new();
    for file in ["Hauptplan.kplan", "Prüfplan.kplan"] {
        let path = dir.path(file);
        let a = save(&path, &d, &b, None).unwrap();
        let same = save(&path, &d, &b, Some(&a.revision)).unwrap();
        assert_eq!(same.revision, a.revision);
        assert_eq!(same.written, 0);
        let second = save(&path, &shifted, &book, Some(&a.revision)).unwrap();
        assert_eq!(
            (second.revision.number, second.written, second.removed),
            (2, 1, 0)
        );
        assert!(save(&path, &d, &b, Some(&a.revision))
            .unwrap_err()
            .contains("Revisionskonflikt"));
        assert!(save(&path, &d, &b, None).is_err());
        assert_eq!(
            load(&path).unwrap(),
            (shifted.clone(), book.clone(), second.revision.clone())
        );
        let mut reordered = shifted.clone();
        reordered.items.reverse();
        let third = save(&path, &reordered, &book, Some(&second.revision)).unwrap();
        assert_eq!(
            (third.revision.number, third.written, third.removed),
            (3, 0, 0)
        );
        assert_eq!(load(&path).unwrap().0, reordered);
        let deleted = kern::apply(&reordered, &[kern::Op::Delete { id: 2 }]).unwrap();
        let fourth = save(&path, &deleted, &book, Some(&third.revision)).unwrap();
        assert_eq!(
            (fourth.revision.number, fourth.written, fourth.removed),
            (4, 0, 1)
        );
        histories.push([a.revision, second.revision, third.revision, fourth.revision]);
    }
    assert_eq!(histories[0], histories[1]);
}
#[test]
fn defekte_objekte_schema_und_pruefkette_werden_abgewiesen() {
    let dir = Sandbox::new();
    let (d, b) = diagonal();
    for (n, stmt) in [
        "UPDATE objects SET body=X'7b7d' WHERE local_id=2",
        "UPDATE objects SET host='item/2' WHERE local_id=2",
        "DELETE FROM objects WHERE local_id=2",
        "UPDATE project SET body=X'7b7d'",
        "UPDATE revisions SET digest='alt' WHERE number=1",
        "UPDATE revisions SET parent='anderer Stand'",
        "CREATE TRIGGER fehlleitung AFTER UPDATE ON project BEGIN DELETE FROM objects; END",
        "PRAGMA user_version=999",
        "PRAGMA application_id=42",
    ]
    .iter()
    .enumerate()
    {
        let path = dir.path(&format!("Defekt-{n}.kplan"));
        let saved = save(&path, &d, &b, None).unwrap();
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch(stmt).unwrap();
        }
        let bytes = fs::read(&path).unwrap();
        assert!(load(&path).is_err(), "{stmt}");
        assert!(
            save(&path, &d, &b, Some(&saved.revision)).is_err(),
            "{stmt}"
        );
        assert_eq!(bytes, fs::read(path).unwrap());
    }
    let path = dir.path("Defekt.kplan");
    fs::write(&path, b"keine SQLite-Datenbank").unwrap();
    assert!(load(&path).is_err());
    assert!(!dir.path("fehlt.kplan").exists());
    assert!(load(&dir.path("fehlt.kplan")).is_err());
    assert!(!dir.path("fehlt.kplan").exists());
}
#[test]
fn ersatz_und_fremdes_projekt_werden_nicht_neu_zugeordnet() {
    let (d, b) = diagonal();
    let original = BuildingModel::new(&d, &b).unwrap();
    let key = original.reference(2).unwrap();
    let mut changed = b.clone();
    changed.meta.uid = "K-anderes-Projekt".into();
    let mut other = BuildingModel::new(&d, &changed).unwrap();
    assert!(other.item(&key).is_err());
    let mut tx = original.begin();
    tx.shift(&key, 0.2).unwrap();
    assert!(other.commit(tx).is_err());
    let removed = kern::apply(&d, &[kern::Op::Delete { id: 2 }]).unwrap();
    let mut new_book = b.clone();
    crate::identitaet::reconcile(&removed, &b, &d, &mut new_book);
    let replacement = BuildingModel::new(&d, &new_book).unwrap();
    assert_ne!(replacement.reference(2).unwrap(), key);
    assert!(replacement.item(&key).is_err());
}
#[test]
fn zwei_fenster_duerfen_in_einem_schritt_tauschen_kollision_bleibt_atomisch() {
    let (mut d, b) = diagonal();
    let mut second = kern::opening(&d, 1, Pt::new(5.8, 8.4), Kind::Window, 2.).unwrap();
    second.id = 3;
    d.items.push(second);
    let mut m = BuildingModel::new(&d, &b).unwrap();
    let a = m.reference(2).unwrap();
    let z = m.reference(3).unwrap();
    let before = m.revision().clone();
    let mut blocked = m.begin();
    blocked.shift(&a, 2.).unwrap();
    assert!(m.commit(blocked).is_err());
    assert_eq!(*m.revision(), before);
    assert_eq!(m.item(&a).unwrap(), &d.items[1]);
    let mut valid = m.begin();
    valid.shift(&a, 1.).unwrap();
    assert!(valid.shift(&a, 2.).is_err());
    assert!(m.commit(valid).is_err());
    assert_eq!(*m.revision(), before);
    let mut valid = m.begin();
    valid.shift(&a, 3.).unwrap();
    valid.shift(&z, -3.).unwrap();
    m.commit(valid).unwrap();
    assert!((m.opening(&a).unwrap().center - 8.).abs() < 1e-8);
    assert!((m.opening(&z).unwrap().center - 5.).abs() < 1e-8);
}
#[test]
fn volle_datei_bleibt_bei_fehlgeschlagenem_export_unveraendert() {
    let dir = Sandbox::new();
    let (d, b) = diagonal();
    let p = dir.path("Immer gültig.kplan");
    let report = save(&p, &d, &b, None).unwrap();
    let mut defective = d.clone();
    defective.items[1].height = 1000.;
    let original = fs::read(&p).unwrap();
    assert!(save(&p, &defective, &b, Some(&report.revision)).is_err());
    assert_eq!(fs::read(&p).unwrap(), original);
    let mut bad = b.clone();
    bad.meta.uid.clear();
    assert!(save(&p, &d, &bad, Some(&report.revision)).is_err());
    assert_eq!(load(&p).unwrap(), (d, b, report.revision));
}
