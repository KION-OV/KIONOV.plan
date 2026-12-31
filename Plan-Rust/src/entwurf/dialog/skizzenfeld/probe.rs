//! ENT-03 · Nur die ausdrücklich gestartete lokale Fensterprobe verwendet
//! diese externen, im Prüfblatt benannten Vorlagen. Kein Nutzerprojekt.
use super::*;
use crate::{entwurf::kontrollmass::Wahl, modellkern};
use std::path::PathBuf;
mod verbindung;

impl Plan {
    pub(crate) const SKIZZENBILDER: [&'static str; 24] = [
        "Studio-Ausschnitt",
        "Studio-Kontrollmass",
        "Studio-Vorschau",
        "Studio-Wiedereroeffnet",
        "Zimmer-Einzelraum",
        "Zimmer-Innenmass",
        "Siedlung-Ausschnitt",
        "Siedlung-Oeffnungen",
        "Siedlung-Modell",
        "Siedlung-Haus",
        "Chalet-Bleistift",
        "Raumfolge-Grundstueck",
        "Auswahl-Einzelraum",
        "Auswahl-Zweiter-Teil",
        "Auswahl-Wiedereroeffnet",
        "Schraege-Fassade",
        "Wohnen-Einrichtung",
        "Wohnen-Flachdach",
        "Wohnen-Aufteilungen",
        "Wien-Wandachsen",
        "Rechteck-Korrektur",
        "Diele-Vorschlaege",
        "Diele-Raumbuch",
        "Diele-Modell",
    ];

    fn probe_mit_startbild() -> bool {
        std::env::args_os().any(|a| a == "--handskizze")
    }

    /// Erhält genau den Aufruf des Direktstarts, zusätzlich mit den drei
    /// Schaltern für das isolierte Aufnahmefenster. Der Import läuft erst
    /// im normalen Dialog über dieselbe Warteschlange wie bei einer Ablage.
    fn direktstart_bild(&mut self) -> R<()> {
        let start = schnellstart::Skizzenstart::aus(std::env::args_os().skip(1).filter(|a| {
            !a.to_str().is_some_and(|text| {
                matches!(text, "--cae-probe" | "--cae-skizze") || text.starts_with("--fensterprobe=")
            })
        })).ok_or("Ungültiger Aufruf des Skizzenstarts.")?;
        self.replace(Doc::default(), "Handskizze");
        self.open_entry();
        start.oeffnen(self);
        if !self.concept.open || self.concept.mode != Mode::Sketch || self.concept.pad.startbild.is_none() {
            return Err("Für die Aufnahme fehlt die Bildvorlage des Direktstarts.".into());
        }
        Ok(())
    }

    pub(crate) fn startbild_bereit(&self) -> bool {
        let pad = &self.concept.pad;
        if pad.startbild.is_some() || pad.arbeit.is_some() { return false; }
        assert!(self.concept.open && self.concept.mode == Mode::Sketch);
        assert!(self.concept.error.is_empty(), "{}", self.concept.error);
        assert_eq!(pad.state.0.room, std::env::args_os().any(|v| v == "--einzelraum"));
        assert!(pad.state.1.is_some() && self.doc.items.is_empty() && self.book.skizzen.is_empty());
        if std::env::var_os("PLAN_TEST_SKIZZEN_MEHRERE").is_some() {
            assert!(pad.mehrere_grundrisse && pad.tool == Tool::Crop);
            assert!(pad.pending.is_empty() && pad.state.0.lines.ring.is_empty());
            assert!(std::sync::Arc::ptr_eq(pad.state.1.as_ref().unwrap(), pad.state.2.as_ref().unwrap()));
        }
        true
    }

    fn probe_mit_innentuer() -> bool {
        std::env::var_os("PLAN_TEST_SKIZZEN_ZUGANG").is_some_and(|v| v == "1")
    }
    fn probe_mit_massketten() -> bool {
        std::env::var_os("PLAN_TEST_SKIZZEN_MASSE").is_some_and(|v| v == "1")
    }
    pub(crate) fn skizzenbilder() -> &'static [&'static str] {
        if Self::probe_mit_startbild() {
            if std::env::args_os().any(|v| v == "--einzelraum") {
                &["Start-Zimmer"]
            } else {
                &["Start-Gebaeude"]
            }
        } else if Self::probe_mit_innentuer() {
            &["Zugang-Erkennung", "Zugang-Vorschlag", "Zugang-Alternative", "Zugang-Raumbuch", "Zugang-Projekt"]
        } else if Self::probe_mit_massketten() {
            &[
                "Eckraum-Summe",
                "Eckraum-Masse",
                "Eckraum-Modell",
                "Eckraum-Projekt",
            ]
        } else {
            &Self::SKIZZENBILDER
        }
    }
    pub(crate) fn skizzenprobe(&mut self, n: usize) -> R<()> {
        // Nur den Arbeitsgang im Programm messen. Das Rendering und die
        // Wartezeit zwischen den Bildschirmaufnahmen gehören nicht dazu.
        let titel = Self::skizzenbilder()
            .get(n)
            .ok_or("Unbekannte Skizzenansicht.")?;
        let start = std::time::Instant::now();
        self.skizzenbild(n)?;
        println!("ENT-03 · {titel} · {} µs", start.elapsed().as_micros());
        Ok(())
    }

    fn skizzenbild(&mut self, n: usize) -> R<()> {
        if Self::probe_mit_startbild() {
            return self.direktstart_bild();
        }
        let eingang =
            PathBuf::from(std::env::var_os("PLAN_TEST_SKIZZEN").ok_or("Skizzenordner fehlt.")?);
        let ziel = PathBuf::from(
            std::env::var_os("PLAN_TEST_SKIZZEN_AUSGABE").ok_or("Prüfordner fehlt.")?,
        );
        if n == 0 {
            std::fs::create_dir(&ziel).map_err(|e| e.to_string())?;
        }
        if Self::probe_mit_innentuer() {
            return self.bild_zugang(n, &ziel);
        }
        if Self::probe_mit_massketten() {
            return self.bild_eckraum(n, &eingang, &ziel);
        }
        if matches!(n, 11 | 16..=23) {
            self.replace(Doc::default(), "Handskizze");
            self.run_entry_action(crate::einstieg::Action::Handskizze);
            assert!(self.concept.open && self.concept.mode == Mode::Sketch);
        }
        if matches!(n, 0 | 4 | 6 | 10 | 12 | 15) {
            self.replace(Doc::default(), "Handskizze");
            self.run_entry_action(crate::einstieg::Action::Handskizze);
            assert!(self.concept.open && self.concept.mode == Mode::Sketch);
            let name = match n {
                0 => "02_hand_drawn_sketch_photo.png",
                4 => "BedroomHandDrawnPlan.jpg",
                10 => "Chalet-L0035001.jpg",
                12 => "ROBIN-Hand/ROBIN_4_rooms_Cat24_1_wf.jpg",
                15 => "ROBIN-Hand/ROBIN_4_rooms_Cat23_1_wf.jpg",
                _ => "Grundriss_Kleinsiedlung_1951.png",
            };
            let img = Arc::new(Photo::load(&quelle::read(
                &eingang.join(name),
                20 * 1024 * 1024,
            )?)?);
            let pad = &mut self.concept.pad;
            pad.state.2 = Some(img.clone());
            pad.source(Some(img), 0);
            pad.initialized = true;
        }
        let mut studio = std::mem::take(&mut self.concept);
        if (18..=23).contains(&n) {
            studio.pad = Pad::default();
            studio.plot = None;
            studio.view.piece = None;
        }
        // Die Aufnahmen teilen nur den Zustand des Entwurfsstudios. Große
        // Modellkopien eines Falles gehören nicht auf den Stapel aller Fälle.
        match n {
            0..=3 => self.bild_studio(n, &mut studio, &ziel)?,
            4..=5 => self.bild_zimmer(n, &mut studio, &ziel)?,
            6..=9 => self.bild_siedlung(n, &mut studio, &ziel)?,
            10..=11 => self.bild_bleistift_und_grundstueck(n, &mut studio, &ziel)?,
            12..=14 => self.bild_gebaeudeteile(n, &mut studio, &ziel)?,
            15..=17 => self.bild_ausstattung(n, &mut studio, &ziel)?,
            18..=20 => self.bild_korrektur(n, &mut studio, &eingang)?,
            21..=23 => self.bild_diele(n, &mut studio, &ziel)?,
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        // Beim Wiederöffnen hat load_project selbst den Arbeitsplatz gesetzt.
        if !matches!(n, 3 | 14) {
            self.concept = studio;
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_eckraum(
        &mut self,
        n: usize,
        eingang: &std::path::Path,
        ziel: &std::path::Path,
    ) -> R<()> {
        use sha2::{Digest, Sha256};
        if n == 0 {
            self.replace(Doc::default(), "Handskizze");
            self.run_entry_action(crate::einstieg::Action::Handskizze);
            let bytes = quelle::read(&eingang.join("Eckraum-Dunkel.jpg"), 20 * 1024 * 1024)?;
            if format!("{:x}", Sha256::digest(&bytes))
                != "b200a062da9febd2bf4c5460e6080a2f7fc021ec0b8643654e8beced0a00bec5"
            {
                return Err("Prüfsumme der L-Skizze weicht ab.".into());
            }
            let img = Arc::new(Photo::load(&bytes)?);
            let pad = &mut self.concept.pad;
            pad.state.2 = Some(img.clone());
            pad.source(Some(img), 0);
            pad.initialized = true;
            pad.state.0.room = true;
            pad.state.0.innen = true;
            pad.erkennen()?;
            let s = &pad.state.0;
            assert_eq!(s.lines.ring.len(), 6);
            assert!(
                s.lines.inside.is_empty() && s.lines.luecken.is_empty() && s.lines.cuts.is_empty()
            );
            pad.masskette_start()?;
            assert!(pad
                .masskette_beispiel("120 + 100 = 230", "50 + 60 = 110")
                .is_err());
            assert!(self.doc.items.is_empty());
            println!("Eckraum · 6 Ecken · abweichende Summe gestoppt.");
            return Ok(());
        }
        let mut studio = std::mem::take(&mut self.concept);
        let pad = &mut studio.pad;
        match n {
            1 => {
                pad.masskette_beispiel("120 + ? = 220", "50 + 60 = 110")?;
                assert!(self.doc.items.is_empty() && pad.state.0.reference.is_empty());
            }
            2 => {
                let vor = pad.state.clone();
                let v = pad.masseingabe.take().ok_or("Vorschau fehlt.")?;
                pad.masskette_einsetzen(v)?;
                pad.record(vor.clone());
                let neu = pad.state.0.clone();
                pad.history(false);
                assert_eq!(pad.state.0, vor.0);
                pad.history(true);
                assert_eq!(pad.state.0, neu);
                assert!(neu.assumed && neu.innen);
                let b = neu.prepare(self, pad.state.1.as_deref(), None)?;
                let r = crate::raeume::erkennen(&b.doc);
                assert_eq!(b.doc.items.len(), 6);
                assert_eq!(r.len(), 1);
                assert!((r[0].flaeche - 1.92).abs() < 1e-6);
                assert!(b.doc.items.iter().all(|i| i.kind == Kind::Wall));
                assert!(self.doc.items.is_empty());
                pad.preview = Some(b);
                pad.spatial = true;
            }
            3 => {
                pad.uebernehmen(self)?;
                let d = self.doc.clone();
                assert!(self.apply_step(false)? && self.doc.items.is_empty());
                assert!(self.apply_step(true)? && self.doc == d);
                let path = ziel.join("Eckraum.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &d, &self.book, None)?.revision;
                let (doc, book, stand) = modellkern::load(&path)?;
                assert_eq!(stand, rev);
                assert_eq!(doc, d);
                assert_eq!(book.skizzen.len(), 1);
                let basis = &book.skizzen[0];
                assert!(
                    basis.innen
                        && basis.assumed
                        && basis.abgleich.is_some()
                        && !basis.png.is_empty()
                );
                let bauteile = modellkern::BuildingModel::new(&doc, &book)?;
                for i in &doc.items {
                    bauteile.reference(i.id)?;
                }
                let r = crate::raeume::erkennen(&doc);
                assert_eq!(r.len(), 1);
                assert!((r[0].flaeche - 1.92).abs() < 1e-6);
                self.load_project(doc, book, "Eckraum");
                self.single_plan();
                self.fit = true;
                println!("Eckraum · 6 referenzierbare Wände · 1,92 m² licht · Einheit cm als Annahme · zweimal Rücknahme und Wiederholung · gespeichert und wieder geöffnet.");
                return Ok(());
            }
            _ => return Err("Unbekannte Ansicht der Maßketten.".into()),
        }
        self.concept = studio;
        Ok(())
    }

    #[inline(never)]
    fn bild_studio(&mut self, n: usize, studio: &mut Studio, ziel: &std::path::Path) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            0 => {
                pad.reset_tool(Tool::Crop);
                for q in [[250., 180.], [1270., 180.], [1270., 940.], [250., 940.]] {
                    pad.click(q, 6.)?
                }
            }
            1 => {
                pad.cut()?;
                pad.erkennen()?;
                let e = pad.state.0.lines.edges().take(2).collect::<Vec<_>>();
                let l = &pad.state.0.lines;
                let anzahl = (
                    l.ring.len(),
                    l.inside.len(),
                    l.cuts.iter().filter(|v| v.3).count(),
                    l.cuts.iter().filter(|v| !v.3).count(),
                );
                println!("Studio · Außenachsen, Innenwände, Fenster und Türen {anzahl:?}");
                if anzahl != (4, 2, 2, 2) {
                    return Err("Vorschlag mit der Vorlage vergleichen.".into());
                }
                let (breite, tiefe) = if dist(e[0][0], e[0][1]) > dist(e[1][0], e[1][1]) {
                    (e[0], e[1])
                } else {
                    (e[1], e[0])
                };
                pad.reset_tool(Tool::Measure);
                for q in breite {
                    pad.click(q, 6.)?
                }
                pad.state.0.length = 4.8;
                pad.reset_tool(Tool::Kontrolle);
                for q in tiefe {
                    pad.click(q, 6.)?
                }
                pad.state.0.querlaenge = 3.6;
                let s = &pad.state.0;
                let k = s.vergleich(Wahl::NurBezug)?;
                let roh = k.skizze(s.scale()?);
                println!(
                    "Studio · Bezug {:.3} m · Bildtiefe {roh:.3} m · Kontrollmaß {:.3} m",
                    s.length, k.laenge
                );
                assert!((3.30..3.40).contains(&roh));
                assert!(s.prepare(self, pad.state.1.as_deref(), None).is_err());
                assert!(self.doc.items.is_empty());
            }
            2 => {
                let s = &mut pad.state.0;
                s.wahl = Some(Wahl::QuerAnpassen);
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                let view = b.book.skizzen.last().ok_or("Bildbezug fehlt.")?;
                let messe = |z: &[XY]| view.world(z[0]).dist(view.world(z[1]));
                assert!((messe(&s.reference) - 4.8).abs() < 1e-8);
                assert!((messe(&s.kontrollpunkte) - 3.60).abs() < 1e-8);
                assert_eq!(b.doc.items.len(), 10);
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 2);
                for o in b.doc.items.iter().filter(|i| i.kind.is_opening()) {
                    println!(
                        "Öffnung {} · Wand {} · {:.3} m",
                        o.id,
                        o.host,
                        o.a.dist(o.b)
                    );
                }
                pad.preview = Some(b);
                pad.spatial = true;
            }
            3 => {
                pad.uebernehmen(self)?;
                let modell = self.doc.clone();
                let vorlagen = self.book.skizzen.clone();
                assert!(self.apply_step(false)?);
                assert!(self.doc.items.is_empty() && self.book.skizzen.is_empty());
                assert!(self.apply_step(true)?);
                assert_eq!(self.doc, modell);
                assert!(self.book.skizzen == vorlagen);
                let path = ziel.join("Studio.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &self.doc, &self.book, None)?.revision;
                let (d, b, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, modell);
                assert!(b.skizzen == vorlagen);
                let pruefung = modellkern::BuildingModel::new(&d, &b)?;
                for i in &d.items {
                    pruefung.reference(i.id)?;
                }
                self.load_project(d, b, "Studio");
                self.single_plan();
                self.fit = true;
                println!("Studio · Rücknahme, Wiederholen und .kplan mit 10 editierbaren Objekten und Kontrollmaß geprüft.");
                return Ok(());
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_zimmer(&mut self, n: usize, studio: &mut Studio, ziel: &std::path::Path) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            4 => {
                pad.state.0.room = true;
                pad.erkennen()?;
                assert_eq!(pad.state.0.lines.ring.len(), 8);
                pad.reset_tool(Tool::Measure);
                for q in [[1031., 1105.], [1338., 1106.]] {
                    pad.click(q, 6.)?
                }
                pad.state.0.length = 1.;
                let s = &pad.state.0;
                let &[(nr, t, breite, false)] = s.lines.cuts.as_slice() else {
                    return Err("Einzelraum · die Tür ist noch nicht sicher zugeordnet.".into());
                };
                assert_eq!(nr, 3);
                assert!((t - 0.5).abs() < 0.01);
                assert!((breite * s.scale()? - 0.80).abs() < 0.012);
                assert!(s.prepare(self, pad.state.1.as_deref(), None).is_err());
                assert!(self.doc.items.is_empty());
                println!(
                    "Einzelraum · 8 Ecken · Tür am Versprung erkannt · aus dem Bild {:.3} m.",
                    breite * s.scale()?
                );
            }
            5 => {
                let s = &mut pad.state.0;
                s.innen = true;
                let mass = s.wandmass(s.lines.edges().nth(3).ok_or("Türwand fehlt.")?)?;
                s.lines.cuts[0].2 = 0.80 / mass;
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                let tuer = b
                    .doc
                    .items
                    .iter()
                    .find(|i| i.kind == Kind::Door)
                    .ok_or("Tür fehlt.")?;
                let wand = b
                    .doc
                    .items
                    .iter()
                    .find(|i| i.id == tuer.host)
                    .ok_or("Zugehörige Wand fehlt.")?;
                assert!((tuer.a.dist(tuer.b) - 0.80).abs() < 1e-8);
                let abstand = wand.a.dist(tuer.a);
                assert!((abstand - 0.5 * s.widths[0]).abs() < 0.006);
                assert_eq!(b.doc.items.len(), 9);
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 1);
                println!("Einzelraum · licht 0,80 m laut Beschriftung · Achslänge {:.3} m · Rand {:.3} m.",wand.a.dist(wand.b),abstand);
                let path = ziel.join("Zimmer.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, b.doc);
                assert_eq!(book.skizzen, b.book.skizzen);
                pad.preview = Some(b);
                pad.spatial = true;
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_siedlung(&mut self, n: usize, studio: &mut Studio, ziel: &std::path::Path) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            6 => {
                pad.state.0.room = false;
                pad.state.0.innen = false;
                let fehler = pad
                    .erkennen()
                    .err()
                    .ok_or("Die zwei Zeichnungen wurden zusammengeführt.")?;
                assert!(fehler.contains("Ausschnitt"));
                assert!(self.doc.items.is_empty());
                pad.reset_tool(Tool::Crop);
                for q in [[161., 125.], [762., 125.], [762., 847.], [161., 847.]] {
                    pad.click(q, 6.)?
                }
            }
            7 => {
                pad.cut()?;
                pad.erkennen()?;
                let l = &pad.state.0.lines;
                assert_eq!((l.ring.len(), l.inside.len(), l.luecken.len()), (6, 6, 2));
                assert_eq!(l.cuts.iter().filter(|v| v.3).count(), 7);
                assert_eq!(l.cuts.iter().filter(|v| !v.3).count(), 4);
                pad.reset_tool(Tool::Measure);
                // Projektion der Maßkette von 7,00 m auf den linken Ausschnitt.
                for q in [[36., 650.], [589., 650.]] {
                    pad.click(q, 6.)?
                }
                pad.state.0.length = 7.;
                assert!(pad
                    .state
                    .0
                    .prepare(self, pad.state.1.as_deref(), None)
                    .is_err());
                println!("Siedlung · 6 Ecken, 6 Innenwände, 7 Fenster, 4 Türen. Zwei Stellen an den Innenwänden sind offen.");
            }
            8 => {
                let s = &mut pad.state.0;
                // Abgegrenzte Entwurfsannahme für die zwei unbekannten
                // Öffnungsarten. Die Vorlage belegt keine Durchgangshöhen.
                s.zuordnen(None)?;
                s.zuordnen(None)?;
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                let anzahl = crate::raeume::erkennen(&b.doc).len();
                assert_eq!(
                    b.doc.items.iter().filter(|v| v.kind == Kind::Wall).count(),
                    12
                );
                assert_eq!(b.doc.items.len(), 23);
                if anzahl < 2 {
                    return Err("Die Aufteilung hat keine getrennten Räume erzeugt.".into());
                }
                let path = ziel.join("Siedlung.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, b.doc);
                assert_eq!(book.skizzen, b.book.skizzen);
                let geb = modellkern::BuildingModel::new(&d, &book)?;
                for i in &d.items {
                    geb.reference(i.id)?;
                }
                println!("Siedlung · {anzahl} Raumkonturen · 23 editierbare Bauteile · zwei unklare Stellen für diese Prüfung als Wand belassen.");
                pad.preview = Some(b);
                pad.spatial = true;
            }
            9 => {
                let s = &mut pad.state.0;
                s.hausaufbau = Some(Default::default());
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                let h = b.book.house.as_ref().ok_or("Das Haus fehlt.")?;
                assert_eq!((h.levels.len(), h.active), (3, 1));
                assert_eq!(b.book.skizzen.len(), 1);
                assert_eq!(b.book.skizzen[0].level, 1);
                let mut grenzen = vec![];
                for ix in 0..h.levels.len() {
                    let geschoss = h.doc(&b.doc, ix);
                    let anzahl = crate::raeume::erkennen(geschoss).len();
                    assert!(anzahl > 1);
                    grenzen.push((geschoss.items.len(), anzahl));
                }
                let path = ziel.join("Siedlung-Haus.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, b.doc);
                assert_eq!(book.skizzen, b.book.skizzen);
                let haus = book
                    .house
                    .as_ref()
                    .ok_or("Geschosse nach dem Öffnen prüfen.")?;
                assert_eq!(haus.levels.len(), 3);
                let geb = modellkern::BuildingModel::new(&d, &book)?;
                for ix in 0..3 {
                    for i in &haus.doc(&d, ix).items {
                        geb.reference(i.id)?;
                    }
                }
                println!("Siedlung · Hausvariante, nur EG gezeichnet, UG und OG abgeleitet · (Objekte, Räume) je Ebene {grenzen:?}.");
                studio.view.piece = None;
                pad.preview = Some(b);
                pad.spatial = true;
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_bleistift_und_grundstueck(
        &mut self,
        n: usize,
        studio: &mut Studio,
        ziel: &std::path::Path,
    ) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            10 => {
                let [w, h] = pad.size();
                let px = |p: XY| [p[0] * w / 2304., p[1] * h / 1921.];
                let graubild = &pad.state.1.as_ref().unwrap().gray;
                let oben = [[271., 462.], [859., 480.], [832., 916.], [269., 867.]].map(px);
                let abgelesen = [[285., 451.], [846., 489.], [822., 907.], [256., 881.]].map(px);
                let v = linien::strich::folgen(graubild, &oben)?;
                let abstand = |r: &[XY]| {
                    r.iter()
                        .zip(abgelesen)
                        .map(|(&a, b)| dist(a, b))
                        .sum::<f64>()
                        / 4.
                };
                println!(
                    "Chalet · mittlerer Eckabstand zur Handmarkierung {:.2} → {:.2} px",
                    abstand(&oben),
                    abstand(&v.ring)
                );
                assert_eq!(v.versetzt.len(), 4);
                assert!(abstand(&v.ring) < 4.0 && abstand(&v.ring) < abstand(&oben));
                let unten = [[238., 1421.], [766., 1436.], [754., 1845.], [235., 1831.]].map(px);
                if linien::strich::folgen(graubild, &unten).is_err() {
                    println!("Chalet · unteres Geschoss ohne sichere Spur, keine Änderung.");
                }
                pad.state.0.lines.ring = oben.to_vec();
                pad.kontrast = true;
                pad.spur = Some(v);
                assert!(self.doc.items.is_empty());
            }
            11 => {
                let (s, grund) = crate::entwurf::skizze::grundstueck_l();
                let best = s.vergleichen(
                    &[
                        ("Küche".into(), Some(11.)),
                        ("Bad".into(), Some(6.)),
                        ("Wohnen".into(), None),
                    ],
                    Some(0.90),
                    false,
                )?;
                let b = best.prepare(self, None, Some(&grund))?;
                let r = crate::raeume::im_projekt(&b.doc, &b.book, 0);
                assert_eq!(r.len(), 3);
                let st = crate::raumdaten::stamps(&b.book, 0, &r);
                for (e, m) in st.iter().zip(&r) {
                    println!(
                        "{} · Ziel {:.2} m² · Raum {:.3} m²",
                        e.info.name, e.info.target, m.flaeche
                    )
                }
                let path = ziel.join("Raumfolge.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, b.doc);
                assert_eq!(book.skizzen, b.book.skizzen);
                pad.initialized = true;
                pad.state.0 = best;
                pad.preview = Some(b);
                studio.plot = Some(grund);
                pad.spatial = false;
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_gebaeudeteile(
        &mut self,
        n: usize,
        studio: &mut Studio,
        ziel: &std::path::Path,
    ) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            12 => {
                let g = &pad.state.1.as_ref().unwrap().gray;
                let grund = linien::detect(g, false).expect_err(
                    "Getrennte Grundrisse dürfen sich nicht zu einem Gebäude schließen.",
                );
                assert!(grund.contains("Gebäudeteil"));
                let r = linien::waehlen(g, [178., 115.], true)?;
                pad.state.0.room = true;
                pad.reset_tool(Tool::Teil);
                pad.gefunden(r);
                let s = &mut pad.state.0;
                let nr = s.referenztuer().ok_or("Keine Tür im Einzelraum erkannt.")?;
                s.oeffnungsbezug(nr, true)?;
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 1);
                assert!(s.assumed && b.book.skizzen[0].assumed);
                assert!(self.doc.items.is_empty());
                pad.preview = Some(b);
                println!("Einzelraum aus einem Vierzimmerblatt · Maßstab ausdrücklich über eine angenommene Tür von 90 cm.");
            }
            13 => {
                pad.preview = None;
                pad.state.0.room = false;
                pad.reset_tool(Tool::Teil);
                let g = &pad.state.1.as_ref().unwrap().gray;
                let oben = linien::waehlen(g, [178., 115.], false)?;
                let unten = linien::waehlen(g, [760., 790.], false)?;
                assert!(linien::waehlen(g, [320., 702.], false).is_err());
                pad.gefunden(oben);
                let v = pad.state.0.placement()?;
                let b = pad.state.0.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 2);
                pad.preview = Some(b);
                pad.uebernehmen(self)?;
                pad.weiterer_teil();
                assert!(pad.folge);
                pad.gefunden(unten);
                assert!(!pad.folge);
                let s = &pad.state.0;
                let punkt = [546., 516.];
                let versatz = s.placement()?.world(punkt).dist(v.world(punkt));
                assert!(versatz < 1e-8);
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                assert!(b.doc.items.starts_with(&self.doc.items));
                assert_eq!(b.book.skizzen.len(), 1);
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 4);
                println!("Getrennte Gebäudeteile · 2 und 2 Räume · gemeinsamer Eckpunkt · Bildversatz {versatz:.12} m · eine Vorlage.");
                pad.preview = Some(b);
            }
            14 => {
                let erster = self.doc.clone();
                pad.uebernehmen(self)?;
                let beide = self.doc.clone();
                assert!(self.apply_step(false)?);
                assert_eq!(self.doc, erster);
                assert!(self.apply_step(true)?);
                assert_eq!(self.doc, beide);
                let path = ziel.join("Zwei-Teile.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &self.doc, &self.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, beide);
                assert_eq!(book.skizzen.len(), 1);
                assert_eq!(book.skizzen, self.book.skizzen);
                assert_eq!(crate::raeume::erkennen(&d).len(), 4);
                let m = modellkern::BuildingModel::new(&d, &book)?;
                for w in &d.items {
                    m.reference(w.id)?;
                }
                self.load_project(d, book, "Zwei Teile");
                self.single_plan();
                self.fit = true;
                println!("Getrennte Gebäudeteile · nur den zweiten Teil rückgängig gemacht, wiederholt, gespeichert und geöffnet.");
                return Ok(());
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_ausstattung(&mut self, n: usize, studio: &mut Studio, ziel: &std::path::Path) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            15 => {
                pad.erkennen()?;
                let s = &mut pad.state.0;
                assert_eq!((s.lines.ring.len(), s.lines.inside.len()), (6, 3));
                let nr = s
                    .referenztuer()
                    .ok_or("Türbreite zum Kalibrieren wählen.")?;
                s.oeffnungsbezug(nr, true)?;
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 4);
                let path = ziel.join("Schraege-Fassade.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                let (d, book, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, b.doc);
                assert_eq!(book.skizzen, b.book.skizzen);
                let m = modellkern::BuildingModel::new(&d, &book)?;
                for w in &d.items {
                    m.reference(w.id)?;
                }
                println!("Schräge Fassade · 6 Ecken, 3 Innenwände, {} Türen, 4 Räume, Türbreite von 90 cm als Annahme.",s.lines.cuts.len());
                pad.preview = Some(b);
                pad.spatial = true;
            }
            16 | 17 => {
                use crate::entwurf::skizze::Profil;
                let (mut original, grund) = crate::entwurf::skizze::grundstueck_l();
                original.profile.insert(
                    0,
                    Profil {
                        bruestung: 0.73,
                        hoehe: 1.55,
                        ..Profil::standard(true)
                    },
                );
                original.profile.insert(
                    1,
                    Profil {
                        hoehe: 2.20,
                        band_wechseln: true,
                        ..Profil::standard(false)
                    },
                );
                original.hausaufbau = Some(crate::ebenen::aufbau::Settings {
                    keller: false,
                    oben: 0,
                    sattel: false,
                    ..Default::default()
                });
                let s = original.kompakt(
                    &[
                        ("Küche".into(), Some(11.)),
                        ("Bad".into(), Some(6.)),
                        ("Wohnen".into(), None),
                    ],
                    Some(0.90),
                    false,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                let mut b = s.prepare(self, None, Some(&grund))?;
                let h = b.book.house.as_ref().ok_or("Das Haus fehlt.")?;
                assert_eq!((h.levels.len(), h.active), (1, 0));
                assert!(b.book.volumes.bodies.is_empty());
                assert!(b
                    .doc
                    .items
                    .iter()
                    .any(|o| o.kind == Kind::Window && o.sill == 0.73 && o.height == 1.55));
                assert!(b
                    .doc
                    .items
                    .iter()
                    .any(|o| o.kind == Kind::Door && o.height == 2.20 && o.back_swing));
                let v = s.placement()?;
                let raeume = s
                    .labels
                    .iter()
                    .map(|(p, _)| v.world(*p))
                    .collect::<Vec<_>>();
                let (buch, text) = Plan::einrichtung_fuer_skizze(
                    &b.doc,
                    &b.book,
                    0,
                    &raeume,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                let teile = buch.volumes.furniture.len();
                assert!(teile > 0);
                pad.ausstattung.einsetzen(&mut b, buch, text.clone())?;
                pad.ausstattung.umschalten(&mut b);
                assert!(b.book.volumes.furniture.is_empty());
                pad.ausstattung.umschalten(&mut b);
                assert_eq!(b.book.volumes.furniture.len(), teile);
                if n == 16 {
                    let path = ziel.join("Wohnen-Flachdach.kplan");
                    if path.exists() {
                        return Err("Vorhandene Datei bleibt unverändert.".into());
                    }
                    let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                    let (d, book, r) = modellkern::load(&path)?;
                    assert_eq!(r, rev);
                    assert_eq!(d, b.doc);
                    assert_eq!(book.volumes.furniture, b.book.volumes.furniture);
                    assert_eq!(book.skizzen, b.book.skizzen);
                    println!(
                        "L-Grundriss · ein Geschoss · flache Dachplatte · {teile} Möbel · {text:?}"
                    );
                }
                pad.initialized = true;
                pad.state.0 = s;
                pad.preview = Some(b);
                studio.plot = Some(grund);
                pad.spatial = n == 17;
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_korrektur(
        &mut self,
        n: usize,
        studio: &mut Studio,
        eingang: &std::path::Path,
    ) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            18 => {
                let (s, grund) = crate::entwurf::skizze::grundstueck_l();
                pad.teilung.auftrag = "Küche 11 m², Bad 6 m², Wohnen".into();
                pad.teilung.innentuer = Some(0.90);
                let liste = raumliste::lesen(&pad.teilung.auftrag)?;
                let optionen = s.raumvorschlaege(
                    &liste,
                    pad.teilung.innentuer,
                    false,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                assert_eq!(optionen.len(), 3);
                let auswahl = aufteilungen::Vergleich::neu(
                    self.revision.epoch(),
                    &pad.teilung,
                    optionen,
                    self,
                    Some(&grund),
                )?;
                let neu = auswahl.erste();
                assert_eq!(neu.lines.ring, s.lines.ring);
                assert_eq!(&neu.lines.cuts[..3], s.lines.cuts.as_slice());
                let b = neu.prepare(self, None, Some(&grund))?;
                let r = crate::raeume::erkennen(&b.doc);
                let tiefen = r
                    .iter()
                    .flat_map(|r| Sketch::fenstertiefen(&b.doc, r))
                    .collect::<Vec<_>>();
                assert_eq!(tiefen.len(), 2);
                assert!(tiefen
                    .iter()
                    .all(|(_, d)| d.is_some_and(|x| x >= Sketch::NISCHE)));
                println!("Feste Fassade · drei Vorschläge · Fenstertiefen {tiefen:?}");
                pad.initialized = true;
                pad.state.0 = neu;
                pad.varianten = Some(auswahl);
                pad.reset_tool(Tool::Move);
                studio.plot = Some(grund);
                assert!(self.doc.items.is_empty());
            }
            19 => {
                // Wien Museum, Inv. 139640, mittleres Zimmer. Die zuvor
                // angesehenen Eckpunkte sind nur eine visuelle Gegenprobe.
                let (foto, gross) = Photo::lesen(
                    &quelle::read(&eingang.join("Wien-139640.jpg"), 20 * 1024 * 1024)?,
                    true,
                )?;
                let ecken =
                    [[940., 1910.], [1650., 1910.], [1650., 2390.], [940., 2390.]].map(|[x, y]| {
                        [
                            x * foto.gray.width() as f64 / 3392.,
                            y * foto.gray.height() as f64 / 2966.,
                        ]
                    });
                let teil = Pad::ausschnitt(Some(&foto), &ecken, None, gross.as_deref())?;
                assert_eq!(teil.gray.dimensions(), (733, 495));
                let px = |[x, y]: XY| [(x - 940.) * 733. / 710., (y - 1910.) * 495. / 480.];
                let alt = [
                    [982., 1969.],
                    [1616., 1987.],
                    [1590., 2325.],
                    [1013., 2351.],
                ]
                .map(px);
                let soll = [
                    [1000., 1982.],
                    [1603., 1982.],
                    [1604., 2338.],
                    [998., 2337.],
                ]
                .map(px);
                let mut spur = linien::strich::blass(&teil.gray, &alt)?;
                assert_eq!(spur.versetzt.len(), 4);
                let neu = spur.kontur(&alt)?;
                let mittel = neu.iter().zip(soll).map(|(&a, b)| dist(a, b)).sum::<f64>() / 4.;
                assert!(mittel < 6.);
                spur.aktiv[0] = false;
                assert_eq!(spur.kontur(&alt)?[0], alt[0]);
                spur.aktiv[0] = true;
                pad.initialized = true;
                pad.state.2 = Some(Arc::new(foto));
                pad.source(Some(Arc::new(teil)), 0);
                pad.state.0.lines.ring = alt.to_vec();
                pad.kontrast = true;
                pad.spur = Some(spur);
                println!("Wien · vier einzelne Eckpunkte · mittlerer Abstand {mittel:.2} px");
                assert!(self.doc.items.is_empty())
            }
            20 => {
                let b = Sketch {
                    lines: linien::Lines {
                        ring: vec![[92., 98.], [861., 74.], [844., 670.], [114., 656.]],
                        inside: vec![
                            [[476.5, 86.], [479., 663.]],
                            [[477.75, 374.5], [852.5, 372.]],
                        ],
                        cuts: vec![
                            (0, 0.2, 120., true),
                            (3, 0.55, 95., false),
                            (4, 0.25, 82., false),
                            (4, 0.75, 77., false),
                        ],
                        ..Default::default()
                    },
                    length: 8.,
                    reference: vec![[92., 98.], [861., 74.]],
                    shift: [3., 2.],
                    angle: 12.,
                    labels: vec![
                        ([210., 330.], "Flur".into()),
                        ([612., 180.], "Küche".into()),
                        ([668., 490.], "Büro".into()),
                    ],
                    ..Default::default()
                };
                let rechteck = b.rechteck([8., 6.])?;
                let vor = b.prepare(self, None, None)?;
                let nach = rechteck.prepare(self, None, None)?;
                assert_eq!(crate::raeume::erkennen(&vor.doc).len(), 3);
                assert_eq!(crate::raeume::erkennen(&nach.doc).len(), 3);
                for (u, w) in vor.doc.items.iter().zip(nach.doc.items.iter()) {
                    if u.kind.is_opening() {
                        assert_eq!((u.kind, u.host), (w.kind, w.host));
                        assert!((u.a.dist(u.b) - w.a.dist(w.b)).abs() < 1e-6);
                    }
                }
                pad.initialized = true;
                pad.state.0 = b.clone();
                let alt = pad.state.clone();
                pad.state.0 = rechteck.clone();
                pad.record(alt);
                pad.history(false);
                assert_eq!(pad.state.0, b);
                pad.history(true);
                assert_eq!(pad.state.0, rechteck);
                pad.history(false);
                pad.rechteck_start([8., 6.]);
                assert!(self.doc.items.is_empty());
                println!("Rechteck · drei Räume und vier Öffnungen · Rücknahme und Wiederherstellung geprüft");
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }

    #[inline(never)]
    fn bild_diele(&mut self, n: usize, studio: &mut Studio, ziel: &std::path::Path) -> R<()> {
        let pad = &mut studio.pad;
        match n {
            21..=23 => {
                let mut s = Sketch {
                    lines: linien::Lines {
                        ring: vec![[80., 60.], [1040., 60.], [1040., 820.], [80., 820.]],
                        cuts: vec![
                            (0, 0.15, 84., true),
                            (3, 0.5, 88., false),
                            (0, 0.5, 96., true),
                            (0, 0.85, 84., true),
                            (2, 0.15, 84., true),
                            (2, 0.5, 96., true),
                            (2, 0.85, 84., true),
                        ],
                        ..Default::default()
                    },
                    length: 12.,
                    reference: vec![[80., 60.], [1040., 60.]],
                    locked: true,
                    shift: [3., 2.],
                    angle: 12.,
                    ..Default::default()
                };
                use crate::entwurf::skizze::{zugang, Profil};
                s.profile.insert(
                    0,
                    Profil {
                        bruestung: 0.73,
                        hoehe: 1.55,
                        ..Profil::standard(true)
                    },
                );
                s.profile.insert(
                    1,
                    Profil {
                        hoehe: 2.20,
                        band_wechseln: true,
                        ..Profil::standard(false)
                    },
                );
                pad.teilung.auftrag="Diele 14 m², Wohnen, Küche 13 m², Bad 7 m², WC 2 m², Schlafen 15 m², Kind 12 m², Büro 11 m²".into();
                pad.teilung.innentuer = Some(0.90);
                let liste = raumliste::lesen(&pad.teilung.auftrag)?;
                let v = s.raumvorschlaege(
                    &liste,
                    pad.teilung.innentuer,
                    false,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                assert_eq!(v.len(), 3);
                let auswahl = aufteilungen::Vergleich::neu(
                    self.revision.epoch(),
                    &pad.teilung,
                    v,
                    self,
                    None,
                )?;
                let neu = auswahl.erste();
                assert_eq!(&neu.lines.cuts[..7], s.lines.cuts.as_slice());
                let b = neu.prepare(self, None, None)?;
                let r = crate::raeume::erkennen(&b.doc);
                assert_eq!(r.len(), 8);
                let st = crate::raumdaten::stamps(&b.book, 0, &r);
                let diele = st.iter().position(|q| q.info.name == "Diele").unwrap();
                for (i, w) in zugang::wege(&b.doc, &r).iter().enumerate() {
                    assert_eq!(w.art, zugang::Verbindung::Zugang);
                    assert_eq!(w.von, (i != diele).then_some(diele));
                    let name = &st[i].info.name;
                    let ziel = liste.iter().find(|(n, _)| n == name).unwrap().1;
                    if let Some(z) = ziel {
                        assert!((r[i].flaeche - z).abs() < 0.005);
                        assert_eq!(st[i].info.target, z);
                    }
                }
                if n == 21 {
                    let path = ziel.join("Wohnen-Acht-Raeume.kplan");
                    if path.exists() {
                        return Err("Vorhandene Datei bleibt unverändert.".into());
                    }
                    let rev = modellkern::save(&path, &b.doc, &b.book, None)?.revision;
                    let (d, book, k) = modellkern::load(&path)?;
                    assert_eq!(rev, k);
                    assert_eq!(d, b.doc);
                    let rr = crate::raeume::erkennen(&d);
                    let daten = crate::raumdaten::stamps(&book, 0, &rr);
                    assert_eq!(st.len(), daten.len());
                    for (q, k) in st.iter().zip(daten.iter()) {
                        assert_eq!(q.info.name, k.info.name);
                        assert_eq!(q.info.target, k.info.target);
                    }
                    println!("Acht Räume · eine Diele mit sieben direkten Zugängen · Sollflächen und Türanschläge wieder geöffnet");
                }
                pad.initialized = true;
                pad.state.0 = neu;
                pad.varianten = Some(auswahl);
                pad.reset_tool(Tool::Move);
                if n != 21 {
                    pad.preview = Some(b);
                    pad.spatial = n == 23;
                }
                assert!(self.doc.items.is_empty());
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        Ok(())
    }
}
