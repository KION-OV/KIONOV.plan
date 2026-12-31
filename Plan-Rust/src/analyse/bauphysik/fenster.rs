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
    ausgabe: Option<std::thread::JoinHandle<R<String>>>,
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
pub(super) fn verfahren(l: Lang) -> &'static [&'static str; 14] {
    const IT: [&str; 14] = [
        "Trasmittanza termica",
        "Ponte termico · dettaglio",
        "Clima interno ed energia",
        "Luce naturale",
        "Acustica",
        "Igrotermia",
        "Profilo di Glaser",
        "Umidità nei nodi",
        "CasaClima · bilancio mensile",
        "CasaClima · foglio di calcolo",
        "Campo di temperatura · FEM",
        "Nodo sul modello · 2D",
        "Fattore di luce diurna",
        "Componente · umidità dinamica",
    ];
    if l == Lang::It {
        &IT
    } else {
        &NAMEN
    }
}
pub(super) fn vorlagenschluessel(
    path: Option<&std::path::Path>,
) -> R<(std::path::PathBuf, String)> {
    vorlage_mit_sprache(Lang::De, path)
}
pub(super) fn vorlage_mit_sprache(
    l: Lang,
    path: Option<&std::path::Path>,
) -> R<(std::path::PathBuf, String)> {
    let pfad = path
        .map(std::path::Path::to_path_buf)
        .or_else(bp::klimahaus::static137::find_template)
        .ok_or(l.t(
            "Leere ProCasaClima-Vorlage auswählen.",
            "Selezionare un modello ProCasaClima vuoto.",
        ))?;
    let bytes = bp::store::read(&pfad, 64).map_err(|e| {
        fachtext!(
            l,
            "Rechenblattvorlage fehlt oder ist nicht lesbar · {e}",
            "Modello di calcolo mancante o illeggibile · {e}"
        )
    })?;
    Ok((pfad, bp::store::hash(&bytes)))
}
fn signatur(d: &Daten, v: usize) -> String {
    kennung(d, v, d.studie.selected, d.studie.zone)
}
pub(super) fn kennung(d: &Daten, v: usize, i: usize, z: usize) -> String {
    hash(
        d,
        v,
        i,
        z,
        if v == 9 {
            vorlagenschluessel(d.vorlage.as_deref()).ok()
        } else {
            None
        },
    )
}
pub(super) fn sichtkennung(d: &Daten, v: usize, i: usize, z: usize) -> String {
    hash(d, v, i, z, d.pruefung.vorlage.clone())
}
fn hash(
    d: &Daten,
    v: usize,
    i: usize,
    z: usize,
    blatt: Option<(std::path::PathBuf, String)>,
) -> String {
    let s = &d.studie;
    let c = &s.project.cases[i];
    let stempel = if let Some(m) = Method::ALL.get(v) {
        m.stamp(&s.project, i, m.zone(z))
    } else if v == 9 {
        let Some((pfad, hash)) = blatt else {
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
            "Bauteil/2",
            &d.stand.gutachten[i],
            &d.stand.glaser[i],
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
        bp::store::fingerprint(&(
            "Glaser/2",
            bp::expertise::Assembly::from_case(c),
            &d.stand.gutachten[i],
            &d.stand.glaser[i],
        ))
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
    let sp = d.studie.lang;
    let s = &d.studie;
    let (i, z) = (s.selected, s.zone);
    d.pruefen(i)?;
    if v == 2 && !d.energie_offen.is_empty() {
        return Err(d
            .energie_offen
            .iter()
            .map(|t| eingabe::zonenmeldung(sp, t))
            .collect::<Vec<_>>()
            .join(" · "));
    }
    if matches!(v, 2 | 3 | 5 | 7 | 8 | 12) && !s.project.site.oriented {
        return Err(sp
            .t(
                "Standort und Nordrichtung bestätigen.",
                "Confermare località e orientamento a nord.",
            )
            .into());
    }
    let vorlage = if v == 9 {
        Some(vorlage_mit_sprache(sp, d.vorlage.as_deref())?)
    } else {
        None
    };
    let signatur = hash(d, v, i, z, vorlage.clone());
    if signatur.is_empty() {
        return Err(sp
            .t(
                "Rechenblattvorlage prüfen.",
                "Verificare il modello di calcolo.",
            )
            .into());
    }
    let aufbau = if matches!(v, 6 | 13) {
        Some(super::gutachten::vorlage(d, i)?.assembly)
    } else {
        None
    };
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
                        let a = aufbau.as_ref().ok_or(sp.t("Aufbau fehlt","Stratigrafia mancante"))?;
                        let klima = glaser.ok_or(sp.t("Randbedingungen für das Glaserprofil fehlen","Mancano le condizioni al contorno per il profilo di Glaser"))?;
                        if klima["rippe"]==true && a.fraction()==0.{return Err(sp.t("Kein Rippenpfad im Aufbau.","La stratigrafia non contiene nervature.").into())}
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
                        let (pfad,hash)=vorlage.as_ref().ok_or(sp.t("Vorlage fehlt","Modello mancante"))?;
                        let t=Template::load(Some(pfad))?;
                        if &t.sha256!=hash{return Err(sp.t("Die Vorlage hat sich beim Laden geändert.","Il modello è cambiato durante il caricamento.").into())}
                        let settings = c.kh_static.as_ref().ok_or(sp.t("Rechenblatt zuordnen","Associare il foglio di calcolo"))?;
                        let run = static137::calculate(&t,&p,c,settings,true).map_err(|e|{
                            let mut message=format!("{e:#}");
                            if message.contains(static137::DOORS)||message.contains(static137::WINDOWS) {
                                let mut keys=std::collections::BTreeSet::new();
                                for (f,o) in c.model.openings().filter(|(f,_)|f.to.is_none()){
                                    let key=format!("{}-{}",if o.window(){"F"}else{"T"},o.id);
                                    for k in [key,format!("W-{}",f.wall)]{
                                        if c.parts.get(&k).is_none(){keys.insert(k);}
                                    }
                                }
                                if !keys.is_empty(){
                                    message.push_str(&fachtext!(sp," · Bauteilzuordnung im Modell prüfen · {}"," · Verificare le assegnazioni dei componenti nel modello · {}",keys.into_iter().collect::<Vec<_>>().join(", ")));
                                }
                            }
                            message
                        })?;
                        let mut wert=serde_json::to_value(&run.result)?;
                        let mut offen=Vec::new();
                        for row in 8..=107 {
                            let cell=|col:&str|run.plan.fields.get(&format!("{}!{col}{row}",static137::OUTSIDE));
                            if let Some(objekt)=cell("C"){
                                for (col,name) in [("H","Absorption"),("I","Emissionsgrad"),("J","Winter"),("K","Sommer"),("L","Himmelsanteil")]{
                                    if cell(col).and_then(static137::Input::number).is_none(){
                                        offen.push(format!("{} · {name} · {}!{col}{row}",objekt.display(),static137::OUTSIDE));
                                    }
                                }
                            }
                        }
                        wert["aussen_offen"]=serde_json::json!(offen);
                        wert["vorlage_sha256"]=serde_json::json!(hash);
                        wert["vorlage"]=serde_json::json!(pfad.file_name().unwrap_or_default().to_string_lossy());
                        Ausgang::Blatt(Box::new(run),wert)
                    }
                    10=>{
                        let input:super::schnitt::Eingabe=serde_json::from_value(fem.ok_or(sp.t("Schnitt anlegen","Creare una sezione"))?)?;
                        Ausgang::Zusatz(input.berechnen(sp,&abbruch)?)
                    }
                    11=>{
                        let inventar=c.junctions();
                        let l=inventar.graph.lines.iter().find(|l|Some(bp::store::fingerprint(l))==linie)
                            .ok_or(sp.t("Anschluss auswählen","Selezionare un nodo"))?;
                        if let Some(grund) = eingabe::schnittgrenze(sp, l) { return Err(grund.into()); }
                        let wert=bp::engine::thermal::junction_mesh::estimate(c,l)
                            .ok_or(sp.t("Für diesen Anschluss fehlen passende Schichten oder ein unterstütztes Schnittmodell.","Mancano gli strati adatti o un modello di sezione compatibile per questo nodo."))?;
                        Ausgang::Zusatz(serde_json::json!({"linie":l,"ergebnis":wert}))
                    }
                    12=>Ausgang::Zusatz(serde_json::to_value(bp::engine::light::overcast(&p,c,z,&abbruch)?)?),
                    13=>Ausgang::Zusatz(klima.as_ref().ok_or(sp.t("Szenario fehlt","Scenario mancante"))?.berechnen(sp,aufbau.as_ref().ok_or(sp.t("Aufbau fehlt","Stratigrafia mancante"))?,&abbruch)?),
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
#[path = "fachauftrag.rs"]
pub(crate) mod fachauftrag;

fn aufnehmen(
    d: &mut Daten,
    verfahren: usize,
    signatur: &str,
    out: Ausgang,
    land: Option<&mut super::land::Arbeit>,
) -> R<String> {
    let sp = d.studie.lang;
    match out {
        Ausgang::Rechnung(r) => {
            if super::auswertung::eintragen(d, r) {
                Ok(sp
                    .t("Berechnet · Entwurf", "Calcolo completato · bozza")
                    .into())
            } else {
                Err(sp
                    .t(
                        "Eingaben geändert · bitte neu berechnen",
                        "Dati modificati · ricalcolare",
                    )
                    .into())
            }
        }
        Ausgang::Feuchte(r) => {
            let daten = super::auswertung::anschluss(&r, d.studie.lang);
            d.studie.accept_survey(r).map_err(|e| e.to_string())?;
            d.zusatz_abgeben(7, signatur.into(), daten);
            Ok(sp
                .t("Anschlussfeuchte berechnet", "Umidità nei nodi calcolata")
                .into())
        }
        Ausgang::Blatt(run, v) => {
            if let Some(land) = land {
                land.lauf[d.studie.selected] = Some((signatur.into(), run));
            }
            d.zusatz_abgeben(9, signatur.into(), v);
            Ok(sp
                .t(
                    "Rechenblatt berechnet · Fachformulare unter Eingaben",
                    "Foglio calcolato · moduli nella scheda Dati",
                )
                .into())
        }
        Ausgang::Zusatz(v) => {
            d.zusatz_abgeben(verfahren, signatur.into(), v);
            Ok(sp
                .t("Berechnet · Entwurf", "Calcolo completato · bozza")
                .into())
        }
    }
}
impl Arbeitsplatz {
    pub(in crate::analyse) fn minimieren(&mut self) -> bool {
        std::mem::take(&mut self.hintergrund)
    }
    pub(in crate::analyse) fn zeigen(&mut self, p: &mut Plan, ui: &mut Ui, h: f32) -> bool {
        let sp = self.daten.as_ref().map_or(Lang::De, |d| d.studie.lang);
        if self.daten.is_none() {
            match Daten::laden(p) {
                Ok(mut d) => {
                    probe::eingabe(ui.ctx(), self, &mut d);
                    self.daten = Some(d);
                }
                Err(e) => {
                    ui.colored_label(crate::app::RED, e);
                    return ui.button(sp.t("Schließen", "Chiudi")).clicked();
                }
            }
        }
        let d = self.daten.as_mut().unwrap();
        if d.revision != p.revision.current() || d.stand.projekt != p.book.meta.uid {
            self.lauf = None;
            ui.label(sp.t(
                "Plan geändert. Der vorherige Entwurf wurde nicht übernommen.",
                "Piano modificato. La bozza precedente non è stata applicata.",
            ));
            if ui
                .button(sp.t("Verwerfen und schließen", "Scarta e chiudi"))
                .clicked()
            {
                return true;
            }
            if ui.button(sp.t("Entwurf verwerfen und aktuellen Plan laden", "Scarta la bozza e carica il piano attuale")).clicked() {
                *self = Self::default();
            }
            return false;
        }
        let kh = self.verfahren == 9 || d.zusatz.iter().any(|q| q.v == 9);
        if kh || matches!(self.verfahren, 5 | 7 | 13) || self.seite == 3 {
            self.auswahl.land.dateien.tick(
                ui.ctx(),
                d.vorlage.as_deref(),
                &mut d.pruefung,
                self.verfahren == 9 && self.seite == 1,
                kh,
                sp,
            );
        }
        probe::vorbereitete_flaechen(ui.ctx(), d, self.auswahl.land.dateien.buch.as_deref());
        if self.ausgabe.as_ref().is_some_and(|job| job.is_finished()) {
            self.meldung = match self.ausgabe.take().unwrap().join() {
                Ok(Ok(q)) | Ok(Err(q)) => q,
                Err(_) => sp
                    .t(
                        "Ausgabe unerwartet beendet.",
                        "Esportazione interrotta in modo imprevisto.",
                    )
                    .into(),
            };
        }
        if let Some(l) = &self.lauf {
            let msg = match l.post.try_recv() {
                Ok(Ok(_)) if l.signatur != signatur(d, self.verfahren) => Some(
                    sp.t(
                        "Eingaben geändert. Lauf verworfen.",
                        "Dati modificati. Calcolo scartato.",
                    )
                    .into(),
                ),
                Ok(Ok(out)) => Some(
                    aufnehmen(
                        d,
                        self.verfahren,
                        &l.signatur,
                        out,
                        Some(&mut self.auswahl.land),
                    )
                    .unwrap_or_else(|e| e),
                ),
                Ok(Err(e)) => Some(e),
                Err(TryRecvError::Disconnected) => Some(
                    sp.t(
                        "Lauf unerwartet beendet.",
                        "Calcolo interrotto in modo imprevisto.",
                    )
                    .into(),
                ),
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
                .selected_text(verfahren(sp)[self.verfahren])
                .show_ui(ui, |ui| {
                    for (i, n) in verfahren(sp).iter().enumerate() {
                        if ui.selectable_value(&mut self.verfahren, i, *n).clicked() {
                            self.seite = 1;
                        }
                    }
                });
            for (i, n) in [
                sp.t("Modell", "Modello"),
                sp.t("Eingaben", "Dati"),
                sp.t("Ergebnisse", "Risultati"),
                sp.t("Vergleich", "Confronto"),
                sp.t("Offene Punkte", "Questioni aperte"),
                sp.t("Studie einlesen", "Importa studio"),
                sp.t("Land und Quellen", "Paese e fonti"),
            ]
            .iter()
            .enumerate()
            {
                let r = ui.selectable_value(&mut self.seite, i, *n);
                if matches!(i, 1 | 3 | 6) {
                    probe::knopf(
                        r,
                        match i {
                            1 => "Eingaben",
                            3 => "Vergleich",
                            _ => "Land und Quellen",
                        },
                    );
                }
            }
        });
        let i = s.selected;
        let bisher = d.stand.herkunft(i);
        ui.horizontal_wrapped(|ui| {
            ui.label(sp.t("Quelle", "Fonte"));
            ui.add(
                egui::TextEdit::singleline(&mut d.stand.quelle[i])
                    .desired_width(200.)
                    .hint_text(sp.t(
                        "Dokument, Autor oder Annahme",
                        "Documento, autore o ipotesi",
                    )),
            );
            ui.label(sp.t("Ausgabe", "Edizione"));
            ui.add(egui::TextEdit::singleline(&mut d.stand.ausgabe[i]).desired_width(150.));
            ui.checkbox(&mut d.stand.annahme[i], sp.t("Annahme", "Ipotesi"));
            if d.stand.quelle[i].trim().is_empty() {
                ui.colored_label(crate::app::RED, sp.t("Quelle fehlt", "Fonte mancante"));
            }
            if d.stand.ausgabe[i].trim().is_empty() {
                ui.colored_label(crate::app::RED, sp.t("Ausgabe fehlt", "Edizione mancante"));
            }
        });
        ui.separator();
        d.quellwechsel(i, bisher);
        let mut vorschau = None;
        // Reserve space for the actual footer after the project/variant
        // controls have wrapped. The host can otherwise push Calculate below
        // the viewport on compact monitors.
        let footer = if ui.available_width() < 790. {
            128.
        } else {
            96.
        };
        let h = h.min((ui.clip_rect().bottom() - ui.cursor().min.y - footer).max(125.));
        ScrollArea::vertical()
            .id_salt(("bp", self.seite, self.verfahren))
            .auto_shrink([false, false])
            .max_height(h)
            .show(ui, |ui| match self.seite {
                0 => vorschau = eingabe::modell(ui, d, &mut self.breite, self.entwurf.is_some()),
                1 if self.verfahren == 11 && breite_offen(d, self.breite) => {
                    ui.label(sp.t("Vor der Auswahl einer Linie die Fensterbreite prüfen oder zurücksetzen.", "Prima di selezionare una linea, verificare o ripristinare la larghezza della finestra."));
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
                    let extra = super::auswertung::aktuell(d, i, self.verfahren).map(|q| &q.werte);
                    super::auswertung::archiv(ui, d, i, self.verfahren);
                    if self.verfahren == 9
                        && extra.is_none()
                        && d.zusatz.iter().any(|q| q.i == i && q.v == 9)
                    {
                        ui.colored_label(
                            crate::app::RED,
                            sp.t("Rechenblatt oder Eingaben geändert. Vorlage prüfen und neu berechnen.","Foglio o dati modificati. Controllare il modello e ricalcolare."),
                        );
                    }
                    if self.verfahren==9 && extra.and_then(|x|x.get("errors")).is_some_and(|e| self.auswahl.land.nature(ui,sp,Some(e))) {self.seite=1;}
                    ergebnis::zeigen(
                        ui,
                        d,
                        self.verfahren,
                        &mut self.schnitt,
                        &mut self.zeit,
                        extra,
                    );
                }
                3 => ergebnis::vergleich(ui, d, self.verfahren),
                5 => self.import.zeigen(ui, d),
                6 => eingabe::geltung(ui, d, &mut self.eingabefehler),
                _ => eingabe::offen(ui, d),
            });
        if let Some((id, w)) = vorschau {
            match d.fenster(p, id, w) {
                Ok(db) => {
                    self.entwurf = Some(db);
                    self.meldung = sp
                        .t(
                            "Vorschau · Sturz, Schwelle und Tragfähigkeit prüfen.",
                            "Anteprima · verificare architrave, soglia e portata.",
                        )
                        .into()
                }
                Err(e) => self.meldung = e,
            }
        }
        ui.separator();
        if !self.meldung.is_empty() {
            ui.add(egui::Label::new(&self.meldung).truncate())
                .on_hover_text(&self.meldung);
        }
        ui.small(
            sp.t("Entwurfsrechnung · Vorgaben und Gültigkeit vor Verwendung prüfen. Kein Nachweis.","Calcolo preliminare. Verificare i dati e la validità prima dell’uso. Non costituisce una certificazione."),
        );
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if self.lauf.is_some() {
                ui.spinner();
                if ui.button(sp.t("Im Plan weiterzeichnen","Continua a disegnare")).on_hover_text(sp.t("Über Analyse zur Rechnung zurückkehren. Bei Änderungen am Plan verfällt der Lauf.","Per tornare al calcolo aprire Analisi. Le modifiche al piano invalidano il calcolo.")).clicked(){
                    self.hintergrund=true;
                }
                if ui.button(sp.t("Abbrechen","Annulla")).clicked() {
                    self.lauf = None;
                    self.meldung = sp.t("Abgebrochen","Annullato").into();
                }
            } else if self.ausgabe.is_some() {
                ui.spinner();
                ui.label(sp.t("Ausgabe wird geprüft und geschrieben …", "Verifica e scrittura in corso …"));
            } else if breite_offen(d, self.breite) {
                ui.label(sp.t("Die eingegebene Breite ist noch nicht geprüft.", "La larghezza inserita non è ancora stata verificata."));
                if ui.button(sp.t("Zum Fenster", "Vai alla finestra")).clicked() {
                    self.seite = 0;
                }
                if ui.button(sp.t("Breite zurücksetzen", "Ripristina larghezza")).clicked() {
                    self.breite = None;
                }
            } else if self.auswahl.land.offen(&d.studie) {
                ui.colored_label(crate::app::RED, sp.t("Offene KlimaHaus-Eingaben im Fachformular übernehmen oder verwerfen.", "Applicare o scartare i dati CasaClima in sospeso nel modulo."));
            } else {
                let grenze = if self.verfahren == 11 && self.seite == 1 { self.auswahl.grenze_2d } else { None };
                let rechnen = ui.add_enabled(grenze.is_none(), egui::Button::new(sp.t("Berechnen", "Calcola")))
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
                if ui.button(sp.t("Übernehmen","Applica")).clicked() {
                    match d.speichern(p, self.entwurf.clone()) {
                        Ok(()) => close = true,
                        Err(e) => self.meldung = e,
                    }
                }
                let mut aktion=None;
                ui.menu_button(sp.t("Ausgabe …","Esporta …"),|ui|{
                    for (art, name) in [(0,sp.t("Bericht und Tabellen","Relazione e tabelle")),(8,sp.t("Bericht mit vollständigem PDF-Vergleich","Relazione con confronto PDF completo")),(1,sp.t("KlimaHaus-Ausgabe","Esporta CasaClima")),(3,"Dossier"),(4,sp.t("XLSM abgleichen","Confronta XLSM")),(5,sp.t("Fachpläne","Elaborati tecnici")),(6,sp.t("Glasergutachten DE und IT","Relazione di Glaser DE e IT")),(7,sp.t("Dynamisches Gutachten DE und IT","Relazione dinamica DE e IT")),(2,sp.t("Studie sichern","Salva studio"))]{
                        if (art==6 && self.verfahren!=6) || (art==7 && self.verfahren!=13) || (matches!(art,1|3|4) && self.verfahren!=9) || (art==5 && !matches!(self.verfahren,8|9)){continue}
                        let mut button=ui.button(name);
                        if art==4{button=button.on_hover_text(sp.t("Separate lokale Vergleichsdatei für die aktive Variante. Die Quelle bleibt unverändert.","File locale separato per il confronto della variante attiva. Il file di origine rimane invariato."));}
                        if button.clicked(){aktion=Some(art);ui.close_menu();}
                    }
                });
                if let Some(art)=aktion{
                    let quelle=if art==4{rfd::FileDialog::new().add_filter("ProCasaClima 1.3.7",&["xlsm"]).pick_file()}else{None};
                    if art==4 && quelle.is_none(){return}
                    if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                        let stand=d.clone();
                        let ctx=ui.ctx().clone();
                        match std::thread::Builder::new().name("Bauphysik-Ausgabe".into()).stack_size(96*1024*1024).spawn(move||{
                            let out=super::auswertung::mit_abgleich(&stand,&dir,art,quelle.as_deref());
                            ctx.request_repaint();out
                        }){
                            Ok(job)=>self.ausgabe=Some(job),
                            Err(e)=>self.meldung=e.to_string(),
                        }
                    }
                }
            }
            ui.horizontal(|ui|{
                ui.label(sp.t("Fachformulare und Bericht","Moduli tecnici e relazione"));
                ui.selectable_value(&mut d.studie.lang, Lang::De, "DE");
                ui.selectable_value(&mut d.studie.lang, Lang::It, "IT");
            });
            if ui.button(sp.t("Verwerfen und schließen","Scarta e chiudi")).clicked() {
                close = true;
            }
        });
        probe::stand(
            ui.ctx(),
            self.entwurf.is_some() && self.breite == Some((13, 3.)),
            self.seite,
            &self.meldung,
            self.auswahl.land.dateien.buch.is_some(),
            d,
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
