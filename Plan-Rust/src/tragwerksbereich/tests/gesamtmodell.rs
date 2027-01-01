use super::*;

/// Ein echtes gemischtes System aus dem BIM-20-Menühaus. Übergabe, Rücknahme
/// und Wiederöffnen dürfen weder eine Bestätigung noch neue Auflager erzeugen.
#[test]
fn gebaeudelauf_ins_tragwerk() -> R<()> {
    use crate::referenzwohnhaus::GEBAEUDE;
    let mut t = Tisch::neu(GROSS);
    t.p.show_reference(&GEBAEUDE, crate::referenzgebaeude::bauen(&GEBAEUDE)?);
    t.p.switch_floor(1);
    t.p.tragwerksarchiv_probe()?;
    let archiv = t.p.book.rechenarchiv.clone();
    let a = t.p.book.tragannahmen.as_ref().unwrap();
    let id = a.ergebnis.as_ref().unwrap().protokoll.id.clone();
    let streifen: Vec<_> = a
        .staebe
        .iter()
        .filter(|(_, s)| s.sohle.is_some())
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(streifen.len(), 7);
    let freie: Vec<_> = a.flaechen.keys().cloned().collect();
    assert_eq!(freie.len(), 4);
    t.klick("Ergebnis");
    t.klick("Für Bemessung vorbereiten …");
    if !t.p.tragwerk.open {
        t.p.tragwerk_lauf_vorschau()?;
        return Err(format!(
            "Die Übernahme wurde nicht geöffnet. {:?}",
            t.texte()
        ));
    }
    t.gelesen();
    assert!(
        t.sieht("Gesamtmodell im Tragwerk vorbereiten"),
        "{:?}",
        t.texte()
    );
    assert!(t.sieht("7 Streifenfundamente") && t.sieht("Netzkonvergenz"));
    assert!(t.sieht("Synthetischer Prüfstand"));
    assert!(t.p.book.tragwerksstand.stand.is_none());
    t.klick("Übernehmen");
    assert!(t.p.book.tragwerksstand.stand.is_some(), "{:?}", t.texte());
    t.gelesen();
    let v = stand(&t);
    let s = &v["entwurf"]["system"];
    assert_eq!(v["entwurf"]["aus_plan_lauf"]["id"], id);
    assert_eq!(s["bestaetigt"], "");
    assert_eq!(s["pruefer"], "");
    assert_eq!(s["norm"]["probe"], true);
    assert_eq!(s["norm"]["country"], "DE");
    assert!(t.p.book.tragwerksstand.freigaben().is_empty());
    let teile = s["teile"].as_array().unwrap();
    for key in streifen.iter().chain(&freie) {
        assert_eq!(
            teile
                .iter()
                .filter(|t| t["id"].as_str() == Some(key.as_str()))
                .count(),
            1,
            "{key}"
        );
        assert_eq!(
            v["grundlage"]["teile"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| t["token"].as_str() == Some(key.as_str()))
                .count(),
            1,
            "{key}"
        );
    }
    assert!(
        t.p.tragwerksstand_vergleichen(&AtomicBool::new(false))?
            .modell_gleich
    );
    assert!(t
        .p
        .tragwerk_lauf_vorschau()
        .unwrap_err()
        .contains("bereits"));
    let vorher =
        t.p.book
            .tragwerksstand
            .stand
            .as_ref()
            .unwrap()
            .pruefwert()
            .to_owned();
    t.p.tragwerk.open = false;
    t.p.history(false);
    assert!(t.p.book.tragwerksstand.stand.is_none() && t.p.book.rechenarchiv == archiv);
    t.p.history(true);
    assert_eq!(
        t.p.book.tragwerksstand.stand.as_ref().unwrap().pruefwert(),
        vorher
    );
    let datei = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!(
            "STR-13-Gesamtmodell-{}.kplan",
            crate::ausgabe::uid()
        ));
    t.p.save_to(&datei, "kplan")?;
    drop(t);
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.request_path(datei.clone());
    assert_eq!(p.files.project_path(), Some(datei.as_path()));
    assert!(p.tragwerk_oeffnen());
    let wieder: Value = serde_json::from_slice(&p.tragwerk_bereitstellen(&c)?.stand()?).unwrap();
    assert_eq!(&wieder["entwurf"]["system"], s);
    assert!(p.book.rechenarchiv == archiv && p.book.tragwerksstand.freigaben().is_empty());
    // Zurück in den Plan. Solange der Facharbeitsplatz offen ist, geht
    // Strg+Z absichtlich an dessen eigenen Änderungsverlauf (STR-12).
    p.tragwerk.open = false;
    let integriert = p.book.tragannahmen.as_ref().unwrap().integriert;
    // Bei Streifen ist die Art der Bettung selbst eine Recheneingabe. Die
    // Geometrie bleibt beim Wechsel identisch, der bisherige Ansatz veraltet.
    let mut anders = p.book.clone();
    let a = anders.tragannahmen.as_mut().unwrap();
    a.integriert = !integriert;
    p.try_commit_all(p.doc.clone(), anders, false)?;
    assert_ne!(p.book.tragannahmen.as_ref().unwrap().integriert, integriert);
    let vergleich = p.tragwerksstand_vergleichen(&AtomicBool::new(false))?;
    assert!(!vergleich.modell_gleich);
    assert!(p.tragwerk_lauf_vorschau().is_err());
    assert!(p.book.rechenarchiv == archiv);
    p.history(false);
    assert_eq!(p.book.tragannahmen.as_ref().unwrap().integriert, integriert);
    assert!(
        p.tragwerksstand_vergleichen(&AtomicBool::new(false))?
            .modell_gleich
    );
    assert_eq!(
        p.book.tragwerksstand.stand.as_ref().unwrap().pruefwert(),
        vorher
    );
    let mut neu = p.book.clone();
    neu.volumes.footings.items[0].depth += 0.01;
    p.try_commit_all(p.doc.clone(), neu, false)?;
    assert!(p.tragwerk_lauf_vorschau().is_err());
    assert!(
        !p.tragwerksstand_vergleichen(&AtomicBool::new(false))?
            .modell_gleich
    );
    let fach = p.book.tragwerksstand.stand.as_ref().unwrap();
    assert!(crate::tragwerksstand::modellwert(&p.doc, &p.book, fach).is_err());
    assert_eq!(fach.pruefwert(), vorher);
    assert!(p.book.rechenarchiv == archiv);
    drop(p);
    std::fs::remove_file(datei).map_err(|e| e.to_string())?;
    Ok(())
}
