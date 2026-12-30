use super::{daten::Daten, eingabe, ergebnis, Book, Doc, Plan};
mod planraum;
pub(super) use planraum::breite_offen;
use bp::{
    engine::{joint_hygro, Cancel},
    model::Lang,
    study::{self, Method, Record},
};
use eframe::egui::{self, ComboBox, ScrollArea, Ui};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[path = "probe.rs"]
pub(crate) mod probe;
type R<T> = Result<T, String>;
enum Ausgang {
    Rechnung(Record),
    Feuchte(joint_hygro::Survey),
    Zusatz(serde_json::Value),
    Blatt(Box<bp::klimahaus::static137::Run>, serde_json::Value),
}
struct Lauf {
    stop: Cancel,
    post: Receiver<R<Ausgang>>,
    signatur: String,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

#[derive(Default)]
pub(in crate::analyse) struct Arbeitsplatz {
    import: super::import::Import,
    daten: Option<Daten>,
    entwurf: Option<(Doc, Book)>,
    lauf: Option<Lauf>,
    hintergrund: bool,
    meldung: String,
    seite: usize,
    verfahren: usize,
    auswahl: eingabe::Auswahl,
    linie: usize,
    breite: Option<(u32, f64)>,
    vorwahl: Option<planraum::Vorwahl>,
    schnitt: usize,
    zeit: usize,
    kennwert: String,
    eingabefehler: String,
}

pub(super) const NAMEN: [&str; 14] = [
    "Wärmedurchgang",
    "Wärmebrücke · Detail",
    "Raumklima und Energie",
    "Tageslicht",
    "Schall",
    "Hygrothermik",
    "Glaserprofil",
    "Anschlussfeuchte",
    "KlimaHaus · Monatsbilanz",
    "KlimaHaus · Rechenblatt",
    "Temperaturfeld · FEM",
    "Anschluss am Modell · 2D",
    "Tageslichtquotient",
    "Bauteil · dynamische Feuchte",
];
pub(super) fn vorlagenschluessel(
    path: Option<&std::path::Path>,
) -> R<(std::path::PathBuf, String)> {
    let pfad = path
        .map(std::path::Path::to_path_buf)
        .or_else(bp::klimahaus::static137::find_template)
        .ok_or("Leere ProCasaClima-Vorlage auswählen.")?;
    let bytes = bp::store::read(&pfad, 64)
        .map_err(|e| format!("Rechenblattvorlage fehlt oder ist nicht lesbar · {e}"))?;
    Ok((pfad, bp::store::hash(&bytes)))
}
fn signatur(d: &Daten, v: usize) -> String {
    kennung(d, v, d.studie.selected, d.studie.zone)
}
pub(super) fn kennung(d: &Daten, v: usize, i: usize, z: usize) -> String {
    let s = &d.studie;
    let c = &s.project.cases[i];
    let stempel = if let Some(m) = Method::ALL.get(v) {
        m.stamp(&s.project, i, m.zone(z))
    } else if v == 9 {
        let Ok((pfad, hash)) = vorlagenschluessel(d.vorlage.as_deref()) else {
            return String::new();
        };
        bp::store::fingerprint(&(
            "KH/1.3.7/3",
            pfad.as_os_str().as_encoded_bytes(),
            hash,
            &s.project.weather.digest,
            bp::klimahaus::static137::stamp(
                &s.project,
                c,
                &bp::klimahaus::static137::Settings::for_case(&s.project, c),
            ),
            &c.scene,
        ))
    } else if v == 13 {
        bp::store::fingerprint(&(
            "Bauteil/1",
            &d.stand.klima[i],
            bp::expertise::Assembly::from_case(c),
            bp::engine::hygro::Solver::local().digest,
        ))
    } else if v == 10 {
        bp::store::fingerprint(&("FEM/1", &d.stand.fem[i]))
    } else if v == 11 {
        bp::store::fingerprint(&("Anschluss/2", &d.stand.linie[i], c))
    } else if v == 12 {
        Method::Light.stamp(&s.project, i, z)
    } else if v == 6 {
        bp::store::fingerprint(&("Glaser/1", &c.fabric, &d.stand.glaser[i]))
    } else if v == 7 {
        joint_hygro::stamp(&s.project, i)
    } else {
        bp::store::fingerprint(&(
            &s.project.site,
            &s.project.weather.digest,
            c,
            &d.stand.glaser[i],
        ))
    };
    bp::store::fingerprint(&(
        v,
        i,
        stempel,
        &d.stand.quelle[i],
        &d.stand.ausgabe[i],
        d.stand.annahme[i],
    ))
}
fn starten(d: &Daten, v: usize, ctx: egui::Context) -> R<Lauf> {
    let s = &d.studie;
    let (i, z) = (s.selected, s.zone);
    d.pruefen(i)?;
    if v == 2 && !d.energie_offen.is_empty() {
        return Err(d.energie_offen.join(" · "));
    }
    if matches!(v, 2 | 3 | 5 | 7 | 8 | 12) && !s.project.site.oriented {
        return Err("Standort und Nordrichtung bestätigen.".into());
    }
    let vorlage = if v == 9 {
        Some(vorlagenschluessel(d.vorlage.as_deref())?)
    } else {
        None
    };
    let signatur = signatur(d, v);
    if signatur.is_empty() {
        return Err("Rechenblattvorlage prüfen.".into());
    }
    let p = s.project.clone();
    let klima = (v == 13).then(|| d.stand.klima[i].clone());
    let fem = d.stand.fem[i].clone();
    let linie = d.stand.linie[i].clone();
    let glaser = d.stand.glaser[i].clone();
    let stop = Cancel::default();
    let abbruch = stop.clone();
    let (tx, post) = mpsc::channel();
    std::thread::Builder::new()
        .name("Bauphysik".into())
        .stack_size(if v==9{96 * 1024 * 1024}else{12 * 1024 * 1024})
        .spawn(move || {
            let rechnen = || -> Result<Ausgang, Box<dyn std::error::Error + Send + Sync>> {
                let root = bp::store::local().join("PLAN");
                if let Some(&m) = Method::ALL.get(v) {
                    return Ok(Ausgang::Rechnung(study::calculate(
                        &p, i, z, m, &root, &abbruch,
                    )?));
                }
                let c = &p.cases[i];
                Ok(match v {
                    6 => {
                        let a = bp::expertise::Assembly::from_case(c);
                        let klima = glaser.ok_or("Randbedingungen für das Glaserprofil fehlen")?;
                        let (section, month) = a.profile(
                            serde_json::from_value(klima["klima"].clone())?,
                            klima["monat"].as_u64().unwrap_or(0) as usize,
                            klima["rippe"].as_bool().unwrap_or(false),
                        )?;
                        Ausgang::Zusatz(serde_json::json!({"profil":section,"monat":month}))
                    }
                    7 => Ausgang::Feuchte(joint_hygro::calculate_selected(
                        &p,
                        i,
                        &root,
                        &abbruch,
                        None,
                        None,
                        |_, _| {},
                    )?),
                    8 => Ausgang::Zusatz(serde_json::to_value(bp::klimahaus::balance::calculate(
                        &p, c,
                    )?)?),
                    9 => {
                        use bp::klimahaus::static137::{self, Template};
                        let (pfad,hash)=vorlage.as_ref().ok_or("Vorlage fehlt")?;
                        let t=Template::load(Some(pfad))?;
                        if &t.sha256!=hash{return Err("Die Vorlage hat sich beim Laden geändert.".into())}
                        let settings = c.kh_static.as_ref().ok_or("Rechenblatt zuordnen")?;
                        let run = static137::calculate(&t, &p, c, settings, true)?;
                        let mut wert=serde_json::to_value(&run.result)?;
                        wert["vorlage_sha256"]=serde_json::json!(hash);
                        wert["vorlage"]=serde_json::json!(pfad.file_name().unwrap_or_default().to_string_lossy());
                        Ausgang::Blatt(Box::new(run),wert)
                    }
                    10=>{
                        let input:super::schnitt::Eingabe=serde_json::from_value(fem.ok_or("Schnitt anlegen")?)?;
                        Ausgang::Zusatz(input.berechnen(&abbruch)?)
                    }
                    11=>{
                        let inventar=c.junctions();
                        let l=inventar.graph.lines.iter().find(|l|Some(bp::store::fingerprint(l))==linie)
                            .ok_or("Anschluss auswählen")?;
                        if let Some(grund) = eingabe::schnittgrenze(l) { return Err(grund.into()); }
                        let wert=bp::engine::thermal::junction_mesh::estimate(c,l)
                            .ok_or("Für diesen Anschluss fehlen passende Schichten oder ein unterstütztes Schnittmodell.")?;
                        Ausgang::Zusatz(serde_json::json!({"linie":l,"ergebnis":wert}))
                    }
                    12=>Ausgang::Zusatz(serde_json::to_value(bp::engine::light::overcast(&p,c,z,&abbruch)?)?),
                    13=>Ausgang::Zusatz(klima.as_ref().ok_or("Szenario fehlt")?.berechnen(c,&abbruch)?),
                    _ => unreachable!(),
                })
            };
            let ergebnis = rechnen().map_err(|e| format!("{e:#}"));
            let _ = tx.send(ergebnis);
            ctx.request_repaint();
        })
        .map_err(|e| e.to_string())?;
    Ok(Lauf {
        stop,
        post,
        signatur,
    })
}
impl Arbeitsplatz {
    pub(in crate::analyse) fn minimieren(&mut self) -> bool {
        std::mem::take(&mut self.hintergrund)
    }
    pub(in crate::analyse) fn zeigen(&mut self, p: &mut Plan, ui: &mut Ui, h: f32) -> bool {
        if self.daten.is_none() {
            match Daten::laden(p) {
                Ok(mut d) => {
                    probe::eingabe(ui.ctx(), self, &mut d);
                    self.daten = Some(d);
                }
                Err(e) => {
                    ui.colored_label(crate::app::RED, e);
                    return ui.button("Schließen").clicked();
                }
            }
        }
        let d = self.daten.as_mut().unwrap();
        if d.revision != p.revision.current() || d.stand.projekt != p.book.meta.uid {
            self.lauf = None;
            ui.label("Plan geändert. Der vorherige Entwurf wurde nicht übernommen.");
            if ui.button("Verwerfen und schließen").clicked() {
                return true;
            }
            if ui.button("Entwurf verwerfen und aktuellen Plan laden").clicked() {
                *self = Self::default();
            }
            return false;
        }
        if let Some(l) = &self.lauf {
            let msg = match l.post.try_recv() {
                Ok(Ok(_)) if l.signatur != signatur(d, self.verfahren) => {
                    Some("Eingaben geändert. Lauf verworfen.".into())
                }
                Ok(Ok(Ausgang::Rechnung(r))) => Some(
                    if d.studie.insert(r) {
                        "Berechnet · Entwurf"
                    } else {
                        "Eingaben geändert · bitte neu berechnen"
                    }
                    .into(),
                ),
                Ok(Ok(Ausgang::Feuchte(r))) => Some(
                    d.studie
                        .accept_survey(r)
                        .map_or_else(|e| e.to_string(), |_| "Anschlussfeuchte berechnet".into()),
                ),
                Ok(Ok(Ausgang::Blatt(run, v))) => {
                    self.auswahl.land.lauf = Some((l.signatur.clone(), run));
                    d.zusatz
                        .insert((d.studie.selected, 9), (l.signatur.clone(), v));
                    Some("Rechenblatt berechnet · Fachformulare unter Eingaben".into())
                }
                Ok(Ok(Ausgang::Zusatz(v))) => {
                    d.zusatz
                        .insert((d.studie.selected, self.verfahren), (l.signatur.clone(), v));
                    Some("Berechnet · Entwurf".into())
                }
                Ok(Err(e)) => Some(e),
                Err(TryRecvError::Disconnected) => Some("Lauf unerwartet beendet.".into()),
                Err(TryRecvError::Empty) => None,
            };
            if let Some(m) = msg {
                self.lauf = None;
                self.meldung = m;
                self.seite = 2;
            }
        }
        self.vorwahl_anwenden();
        self.raumkopf(ui);
        let d = self.daten.as_mut().unwrap();
        let s = &mut d.studie;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("bp_verfahren")
                .selected_text(NAMEN[self.verfahren])
                .show_ui(ui, |ui| {
                    for (i, n) in NAMEN.iter().enumerate() {
                        if ui.selectable_value(&mut self.verfahren, i, *n).clicked() {
                            self.seite = 1;
                        }
                    }
                });
            for (i, n) in [
                "Modell",
                "Eingaben",
                "Ergebnisse",
                "Vergleich",
                "Offene Punkte",
                "Studie einlesen",
                "Land und Quellen",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.seite, i, *n);
            }
        });
        let i = s.selected;
        let bisher = d.stand.herkunft(i);
        ui.horizontal_wrapped(|ui| {
            ui.label("Quelle");
            ui.add(
                egui::TextEdit::singleline(&mut d.stand.quelle[i])
                    .desired_width(200.)
                    .hint_text("Dokument, Autor oder Annahme"),
            );
            ui.label("Ausgabe");
            ui.add(egui::TextEdit::singleline(&mut d.stand.ausgabe[i]).desired_width(98.));
            ui.checkbox(&mut d.stand.annahme[i], "Annahme");
        });
        ui.separator();
        d.quellwechsel(i, bisher);
        let mut vorschau = None;
        ScrollArea::vertical()
            .id_salt(("bp", self.seite, self.verfahren))
            .auto_shrink([false, false])
            .max_height((h - 76.).max(125.))
            .show(ui, |ui| match self.seite {
                0 => vorschau = eingabe::modell(ui, d, &mut self.breite, self.entwurf.is_some()),
                1 if self.verfahren == 11 && breite_offen(d, self.breite) => {
                    ui.label("Vor der Auswahl einer Linie die Fensterbreite prüfen oder zurücksetzen.");
                }
                1 => eingabe::formular(
                    ui,
                    d,
                    self.verfahren,
                    &mut self.auswahl,
                    &mut self.linie,
                    &mut self.kennwert,
                    &mut self.eingabefehler,
                ),
                2 => {
                    let extra = d
                        .zusatz
                        .get(&(d.studie.selected, self.verfahren))
                        .filter(|(k, _)| *k == signatur(d, self.verfahren))
                        .map(|(_, v)| v);
                    if self.verfahren==9 && d.zusatz.contains_key(&(d.studie.selected,9)){
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
                        if extra.is_none(){ui.colored_label(crate::app::RED,"Rechenblatt oder Eingaben geändert. Vorlage prüfen und neu berechnen.");}
                    }
                    ergebnis::zeigen(
                        ui,
                        d,
                        self.verfahren,
                        &mut self.schnitt,
                        &mut self.zeit,
                        extra,
                    );
                }
                3 => ergebnis::vergleich(ui, &d.studie),
                5 => self.import.zeigen(ui, d),
                6 => eingabe::geltung(ui, d, &mut self.eingabefehler),
                _ => eingabe::offen(ui, d),
            });
        if let Some((id, w)) = vorschau {
            match d.fenster(p, id, w) {
                Ok(db) => {
                    self.entwurf = Some(db);
                    self.meldung = "Vorschau · Sturz, Schwelle und Tragfähigkeit prüfen.".into()
                }
                Err(e) => self.meldung = e,
            }
        }
        ui.separator();
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
        ui.small(
            "Entwurfsrechnung · Vorgaben und Gültigkeit vor Verwendung prüfen. Kein Nachweis.",
        );
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if self.lauf.is_some() {
                ui.spinner();
                if ui.button("Im Plan weiterzeichnen").on_hover_text("Über Analyse zur Rechnung zurückkehren. Bei Änderungen am Plan verfällt der Lauf.").clicked(){
                    self.hintergrund=true;
                }
                if ui.button("Abbrechen").clicked() {
                    self.lauf = None;
                    self.meldung = "Abgebrochen".into();
                }
            } else if breite_offen(d, self.breite) {
                ui.label("Die eingegebene Breite ist noch nicht geprüft.");
                if ui.button("Zum Fenster").clicked() {
                    self.seite = 0;
                }
                if ui.button("Breite zurücksetzen").clicked() {
                    self.breite = None;
                }
            } else {
                let grenze = if self.verfahren == 11 && self.seite == 1 { self.auswahl.grenze_2d } else { None };
                let rechnen = ui.add_enabled(grenze.is_none(), egui::Button::new("Berechnen"))
                    .on_disabled_hover_text(grenze.unwrap_or_default());
                if probe::knopf(rechnen,"Rechnen") && grenze.is_none() {
                    match starten(d,self.verfahren,ui.ctx().clone()) {
                        Ok(l) => {
                            self.lauf = Some(l);
                            self.meldung.clear();
                        }
                        Err(e) => self.meldung = e,
                    }
                }
                if self.auswahl.land.offen(&d.studie){
                    ui.colored_label(crate::app::RED,"Offene KlimaHaus-Eingaben im Fachformular übernehmen oder verwerfen.");
                }else if ui.button("Übernehmen").clicked() {
                    match d.speichern(p, self.entwurf.clone()) {
                        Ok(()) => close = true,
                        Err(e) => self.meldung = e,
                    }
                }
                if ui.button("Bericht …").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        let ziel = dir.join(format!("Bauphysik-{}", bp::store::unique()));
                        self.meldung = ergebnis::bericht(d, &ziel)
                            .map_or_else(|e| e, |_| format!("Bericht in {}", ziel.display()));
                    }
                }
            }
            ui.selectable_value(&mut d.studie.lang, Lang::De, "DE");
            ui.selectable_value(&mut d.studie.lang, Lang::It, "IT");
            if ui.button("Verwerfen und schließen").clicked() {
                close = true;
            }
        });
        probe::stand(
            ui.ctx(),
            self.entwurf.is_some() && self.breite == Some((13, 3.)),
            self.seite,
            &self.meldung,
        );
        close
    }
}

#[test]
fn fachformulare() -> R<()> {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    let ctx = egui::Context::default();
    let mut a = Arbeitsplatz::default();
    for (seite, verfahren) in
        (0..NAMEN.len())
            .map(|v| (1, v))
            .chain([(0, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0)])
    {
        a.seite = seite;
        a.verfahren = verfahren;
        let bild = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(920., 760.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!a.zeigen(&mut p, ui, 530.));
                });
            },
        );
        assert!(
            a.daten.is_some() && !bild.shapes.is_empty(),
            "{seite}/{verfahren}"
        );
    }
    // Eine noch ungeprüfte Breite darf beim Wechsel im Baum weder im
    // Nachbarraum landen noch still verloren gehen.
    let s = &a.daten.as_ref().unwrap().studie;
    let m = &s.case().model;
    let (wand, fenster) = m.opening(13).expect("F13");
    let raum = m.zones[wand.from].id.clone();
    let (wand, token) = (wand.wall, fenster.token.clone());
    let anderer = m.zones.iter().find(|r| r.id != raum).unwrap().id.clone();
    assert!(a.am_plan(&raum, wand, 13, "veraltete Identität").is_err());
    assert!(a.am_plan(&anderer, wand, 13, &token).is_err());
    a.am_plan(&raum, wand, 13, &token)?;
    a.breite = Some((13, 3.));
    assert!(a.waehlen(&anderer).is_err());
    assert_eq!(a.raum(&p), Some(raum.as_str()));
    assert_eq!(a.oeffnung(), Some(13));
    assert_eq!(a.breite, Some((13, 3.)));
    a.breite = None;
    a.waehlen(&anderer)?;
    assert_eq!(a.raum(&p), Some(anderer.as_str()));
    assert_eq!(a.oeffnung(), None);
    assert!(p.book.bauphysik.is_none());
    Ok(())
}

#[test]
fn vorlage_nach_inhalt_und_auswahl() -> R<()> {
    let a = std::env::temp_dir().join(format!("{}.xlsm", bp::store::unique()));
    let b = a.with_extension("zweite.xlsm");
    for p in [&a, &b] {
        std::fs::write(p, b"revision-1").map_err(|e| e.to_string())?;
    }
    let vorher = vorlagenschluessel(Some(&a))?;
    assert_ne!(vorher, vorlagenschluessel(Some(&b))?);
    std::fs::write(&a, b"revision-2").map_err(|e| e.to_string())?;
    assert_ne!(vorher, vorlagenschluessel(Some(&a))?);
    for p in [&a, &b] {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    assert!(vorlagenschluessel(Some(&a)).is_err());
    Ok(())
}
