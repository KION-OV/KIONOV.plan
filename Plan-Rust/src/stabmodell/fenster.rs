//! Fenster „Stabmodell“ mit Verlauf, Auflagerkräften und Angaben.
mod stelle;
mod lastorte;
mod system;
use super::{auswerten, kennung, Auftrag, Modell, Zusatzlast, Zustand, R};
use crate::{app::*, detail::Book, detail_ui::button, mitrechnung::Abbruch};
use ::tragwerk::stabmodell::{Lagerart, Schnitt, Verlauf, Werte, FAELLE, GEBRAUCH};
use eframe::egui::*;
use std::{
    collections::BTreeMap,
    sync::mpsc::{channel, Receiver, TryRecvError},
};

// Nur die formatierte Null normalisieren, nie den Rechenwert.
fn zahl(v:f64,stellen:usize)->String{
    let s=crate::erschliessung::zahl(v,stellen);
    match s.strip_prefix('-'){
        Some(rest) if rest.bytes().all(|b|b==b'0'||b==b',')=>rest.to_owned(),
        _=>s,
    }
}

type Ergebnis = R<Option<Vec<Modell>>>;

/// Die Indizes gelten nur im zugehörigen gerechneten Modell.
#[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
pub(crate) struct Stellen {
    stand:String,
    auswahl:usize,
    vergleich:Option<(usize,usize)>,
}

pub(crate) struct Editor {
    pub open: bool,
    /// Gewählte Stütze oder gewählter Träger im Tragwerk, etwa `traeger/1`.
    pub(crate) bauteil: String,
    pub(crate) fall: usize,
    pub(crate) separat: bool,
    formular: Option<Zusatzlast>,
    pub(super) stand: Option<([u64; 2], Ergebnis)>,
    lauf: Option<([u64; 2], Receiver<Ergebnis>, Abbruch)>,
    fehler: String,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            open: false,
            bauteil: String::new(),
            fall: GEBRAUCH,
            separat: false,
            formular: None,
            stand: None,
            lauf: None,
            fehler: String::new(),
        }
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        if let Some((_, _, abbruch)) = &self.lauf {
            abbruch.setzen();
        }
    }
}
impl Editor {
    pub(crate) fn stand_bereit(&self)->bool{self.stand.is_some()}
    pub(crate) fn station(&self,c:&Context)->Option<Stellen>{
        let (_,Ok(Some(modelle)))=self.stand.as_ref()? else{return None};
        let m=modelle.iter().find(|m|m.staebe.iter().any(|s|s.bauteil==self.bauteil))?;
        let key=stelle::id(m,&self.bauteil);
        let auswahl=c.data(|d|d.get_temp::<usize>(key))?;
        let vergleich=c.data(|d|d.get_temp::<(usize,usize)>(key.with("Vergleich")));
        Some(Stellen{stand:m.pruefwert.clone(),auswahl,vergleich})
    }
    pub(crate) fn stelle_setzen(&mut self,c:&Context,fall:usize,station:Option<Stellen>){
        if fall<FAELLE.len(){self.fall=fall;}
        if let Some(s)=station{
            // Bei veränderter Geometrie oder Last ist der Schlüssel ein anderer.
            let key=Id::new(("Stabstelle",&s.stand,self.bauteil.as_str()));
            c.data_mut(|d|{
                d.insert_temp(key,s.auswahl);
                let merk=key.with("Vergleich");
                if let Some(v)=s.vergleich{d.insert_temp(merk,v);}
                else{d.remove::<(usize,usize)>(merk);}
            });
        }
    }
    pub fn pending(&self) -> bool {
        self.formular.is_some()
    }
    /// Das gezeigte Ergebnis gehört zu einem früheren Projektstand.
    pub(super) fn ueberholt(&self, revision: [u64; 2]) -> bool {
        self.stand.as_ref().is_some_and(|s| s.0 != revision)
    }
}
enum Tat {
    Schliessen,
    ImPlan(String),
    Auftrag(Auftrag),
    Formular(Option<Zusatzlast>),
}

impl Plan {
    pub(crate) fn stabmodell_oeffnen(&mut self) {
        if !self.stabmodell.open {
            if let Some(teil) = self.stuetze.gewaehlt {
                self.stabmodell.bauteil = crate::tragangaben::stab(teil);
            }
        }
        self.stabmodell.open = true;
    }
    /// Öffnet das Fenster mit fertigem Ergebnis, für die Prüfbilder.
    pub(crate) fn stabmodell_vorfuehren(&mut self, bauteil: &str) {
        let stand = (self.modellrevision(), auswerten(&self.stabstand(), Abbruch::default().zeichen()));
        let e = &mut *self.stabmodell;
        (e.open, e.bauteil, e.stand, e.formular) = (true, bauteil.into(), Some(stand), None);
    }
    /// Rechnet neben der Oberfläche. Das alte Ergebnis bleibt bis zum neuen
    /// stehen und gilt so lange als überholt.
    pub(super) fn stabmodell_takt(&self, c: &Context, e: &mut Editor) {
        let revision = self.modellrevision();
        if let Some((r, empfang, abbruch)) = &e.lauf {
            if *r != revision {
                abbruch.setzen();
            } else {
                let antwort = match empfang.try_recv() {
                    Ok(x) => x,
                    Err(TryRecvError::Disconnected) => Err("Die Rechnung ist unerwartet beendet.".into()),
                    Err(TryRecvError::Empty) => {
                        c.request_repaint_after(std::time::Duration::from_millis(80));
                        return;
                    }
                };
                e.stand = Some((revision, antwort));
            }
            e.lauf = None;
        }
        if e.stand.as_ref().is_some_and(|s| s.0 == revision) {
            return;
        }
        let (sender, empfang) = channel();
        let (m, abbruch, c) = (self.stabstand(), Abbruch::default(), c.clone());
        let stop = abbruch.clone();
        std::thread::spawn(move || {
            let _ = sender.send(auswerten(&m, stop.zeichen()));
            c.request_repaint();
        });
        e.lauf = Some((revision, empfang, abbruch));
    }
    pub(crate) fn stabmodell_ui(&mut self, c: &Context) {
        if !self.stabmodell.open {
            return;
        }
        let mut e = std::mem::take(&mut self.stabmodell);
        self.stabmodell_takt(c, &mut e);
        let id = Id::new("stabmodell");
        let (w, h) = (crate::bereich::arbeitsbreite(c, 640.), crate::bereich::hoehe(c, id, 128., 320.));
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            let mut tat = None;
            crate::rahmen::arbeitsraum::leiste(ui,"Tragwerk · Stabmodell","Überschlag · kein Nachweis",|ui| {
                    if button(ui, 104., "Schließen", false).clicked() {
                        tat = Some(Tat::Schliessen);
                    }
            });
            ui.separator();
            let rollen = ScrollArea::vertical().id_salt("stabmodell").max_height(h).auto_shrink([false, false]);
            rollen.show(ui, |ui| self.stabmodell_inhalt(ui, &mut e)).inner.or(tat)
        });
        let ende = antwort.should_close();
        match antwort.inner.or(ende.then_some(Tat::Schliessen)) {
            Some(Tat::Schliessen) if e.pending() => e.fehler = "Zuerst die Zusatzlast übernehmen oder verwerfen.".into(),
            Some(Tat::Schliessen) => *e = Editor::default(),
            Some(Tat::ImPlan(key)) => match self.tragangabe_zeigen(&key) {
                Ok(()) => *e = Editor::default(),
                Err(grund) => e.fehler = grund,
            },
            Some(Tat::Formular(f)) => (e.formular, e.fehler) = (f, String::new()),
            Some(Tat::Auftrag(a)) => match a.ausfuehren(self) {
                Ok(_) => (e.formular, e.fehler) = (None, String::new()),
                Err(grund) => e.fehler = grund,
            },
            None => {}
        }
        self.stabmodell = e;
    }
    fn stabmodell_inhalt(&self, ui: &mut Ui, e: &mut Editor) -> Option<Tat> {
        if !e.fehler.is_empty() {
            ui.label(txt(e.fehler.as_str()).color(ROT));
            ui.add_space(6.);
        }
        if let Some(l) = &mut e.formular {
            return formular(ui, l, &self.book);
        }
        let alt = e.ueberholt(self.modellrevision());
        if alt {
            ui.label(bold("Überholt. Das Projekt hat sich geändert, neue Werte folgen.", 14.).color(ORANGE));
            ui.add_space(4.);
        }
        let modelle = match &e.stand {
            None => {
                ui.label(txt("Das Stabmodell wird gerechnet …"));
                return None;
            }
            Some((_, Err(grund))) => {
                ui.label(bold("Es gibt noch kein Stabmodell.", 16.));
                ui.label(txt(grund.as_str()));
                return None;
            }
            Some((_, Ok(None))) => {
                ui.label(txt("Die Rechnung wurde abgebrochen."));
                return None;
            }
            Some((_, Ok(Some(m)))) if m.is_empty() => {
                ui.label(bold("Das Projekt hat noch keine Stützen und Träger.", 16.));
                return None;
            }
            Some((_, Ok(Some(m)))) => m,
        };
        for m in modelle.iter().filter(|m| m.staebe.is_empty()) {
            if let Zustand::Offen(grund) = &m.zustand {
                ui.label(txt(format!("{}: {grund}", self.book.level_name(m.geschoss))));
            }
        }
        let alle: Vec<(&Modell, &str)> = modelle.iter().flat_map(|m| m.bauteile().into_iter().map(move |b| (m, b))).collect();
        let hier = alle.iter().find(|(_, b)| *b == e.bauteil);
        // Ohne Auswahl zählt das ungünstigste Bauteil.
        let Some(&(m, bauteil)) = hier.or_else(|| wichtigstes(&alle)) else { return None };
        let mut gewaehlt = bauteil.to_owned();
        let mut zeigen=false;
        ui.horizontal_wrapped(|ui| {
            let name = |m: &Modell, b: &str| format!("{} · {}", kennung(b), self.book.level_name(m.geschoss));
            ComboBox::from_id_salt("stabmodell.bauteil").selected_text(name(m, bauteil)).show_ui(ui, |ui| {
                for (m, b) in &alle {
                    ui.selectable_value(&mut gewaehlt, (*b).to_owned(), name(m, b));
                }
            });
            ComboBox::from_id_salt("stabmodell.fall").selected_text(FAELLE[e.fall]).show_ui(ui, |ui| {
                for (i, f) in FAELLE.iter().enumerate() {
                    ui.selectable_value(&mut e.fall, i, *f);
                }
            });
            zeigen=ui.add_enabled(!alt,Button::new("Im Plan zeigen")).clicked();
            if !alt {
                ui.label(txt("Überschlag · kein Nachweis").color(ORANGE));
                if m.werte().is_some() && !ui.ctx().embed_viewports(){
                    ui.toggle_value(&mut e.separat,"Zweitfenster");
                }
            }
        });
        ui.add_space(6.);
        if zeigen {return Some(Tat::ImPlan(gewaehlt));}
        if alt { return None; }
        let ergebnisse=|ui:&mut Ui|{
            match &m.zustand {
                Zustand::Beweglich(b) => {
                    ui.label(bold("Das System ist beweglich.", 16.).color(ROT));
                    ui.label(txt(b.text.as_str()).color(INK));
                    ui.label(txt(b.rat.as_str()));
                    ui.label(txt("Schnittgrößen gibt es erst, wenn das System steht."));
                }
                Zustand::Offen(grund) => {
                    ui.label(bold("Hier fehlt noch etwas.", 16.));
                    ui.label(txt(grund.as_str()));
                }
                Zustand::Gerechnet(w) => ergebnis(ui, m, w, bauteil, e.fall, alt),
            }
        };
        if e.separat && m.werte().is_some(){
            ui.ctx().show_viewport_immediate(ViewportId::from_hash_of("Stabdiagramme"),
                crate::rahmen::monitor::Fenster::Diagramme.starten(ui.ctx(),format!("{} · {} · {}",self.title,kennung(bauteil),FAELLE[e.fall]),[1000.,850.]),
                |c,klasse|{
                    if crate::rahmen::monitor::Fenster::Diagramme.andocken(c,klasse){e.separat=false;return;}
                    CentralPanel::default().frame(Frame::new().fill(WHITE).inner_margin(14)).show(c,|ui|{
                        crate::rahmen::arbeitsraum::leiste(ui,"Schnittgrößen","Überschlag · kein Nachweis",|ui|{if ui.button("Andocken").clicked(){e.separat=false;}});
                        ScrollArea::both().auto_shrink([false,false]).show(ui,ergebnisse);
                    });
                });
        }
        let mut lagewahl=None;
        let mut eingabe=|ui:&mut Ui|{
            crate::rahmen::arbeitsraum::leiste(ui,"Eigenschaften",&kennung(bauteil),|ui|{ui.label(self.book.level_name(m.geschoss));});
            system::profil(ui,&self.book,bauteil);
            let tat=angaben(ui,m,bauteil,&self.book);
            stelle::vergleich(ui,m,bauteil,e.fall);
            ui.add_space(10.);
            lagewahl=system::lage(ui,self,modelle,m.geschoss,bauteil);
            eingaben(ui,m,&self.book.level_name(m.geschoss));
            tat
        };
        let tat=if ui.available_width()>=1080. {
            let breite=ui.available_width();
            use crate::rahmen::arbeitsraum::{breite as einstellung,griff};
            let rechts=einstellung(ui,1,(breite*0.34).clamp(410.,580.),350.,(breite*0.42).min(840.));
            let h=(ui.ctx().screen_rect().height()-245.).max(230.);
            ui.horizontal_top(|ui|{
                let abgesetzt=e.separat && m.werte().is_some();
                let geteilt=!abgesetzt && breite>=1440.;
                let rest=breite-rechts-6.-2.*ui.spacing().item_spacing.x;
                let links=if abgesetzt{rest}else if geteilt{einstellung(ui,0,breite*0.31,300.,rest-438.)}else{0.};
                let gespiegelt=self.rahmen.cae.dock.diagramme_links;
                for systemfeld in [!gespiegelt,gespiegelt]{
                    if systemfeld && links>0. {
                        if geteilt && gespiegelt{griff(ui,0,h,links,true);}
                        ui.allocate_ui_with_layout(vec2(links,h),Layout::top_down(Align::Min),|ui|{
                            let hoch=if m.werte().is_some(){(h*0.47).clamp(182.,590.)}else{(h*0.68).min(640.)};
                            system::system(ui,m,bauteil,&mut gewaehlt,hoch,e.fall,&self.book.level_name(m.geschoss));
                            stelle::tabelle(ui,m,bauteil,e.fall,h-hoch-14.);
                        });
                        if geteilt && !gespiegelt{griff(ui,0,h,links,false);}
                    }
                    if !systemfeld && !abgesetzt{
                        let w=rest-links-if geteilt{6.+2.*ui.spacing().item_spacing.x}else{0.};
                        ui.allocate_ui_with_layout(vec2(w,h),Layout::top_down(Align::Min),|ui|{
                            ScrollArea::both().id_salt("Schnittgrößen").max_height(h).auto_shrink([false,false]).show(ui,ergebnisse);
                        });
                    }
                }
                griff(ui,1,h,rechts,true);
                ui.allocate_ui_with_layout(vec2(rechts,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::both().id_salt("Stabeingaben").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        if links==0. {system::system(ui,m,bauteil,&mut gewaehlt,225.,e.fall,&self.book.level_name(m.geschoss));stelle::tabelle(ui,m,bauteil,e.fall,210.);}
                        eingabe(ui)
                    }).inner
                }).inner
            }).inner
        }else{
            system::system(ui,m,bauteil,&mut gewaehlt,195.,e.fall,&self.book.level_name(m.geschoss));
            let key=Id::new("Stabtafel");
            let mut seite=ui.data(|d|d.get_temp::<usize>(key)).unwrap_or_default();
            ui.horizontal(|ui|{
                for (i,s) in ["Diagramme","Stationen","Eingaben"].into_iter().enumerate(){ui.selectable_value(&mut seite,i,s);}
            });
            ui.data_mut(|d|d.insert_temp(key,seite));
            e.bauteil=gewaehlt.clone();
            if seite==0 && !e.separat{ergebnisse(ui);return None;}
            if seite==1 || (seite==0 && e.separat){stelle::tabelle(ui,m,bauteil,e.fall,285.);return None}
            ui.add_space(10.);
            eingabe(ui)
        };
        e.bauteil = lagewahl.unwrap_or(gewaehlt);
        tat
    }
}

const ROT: Color32 = Color32::from_rgb(176, 32, 37);
const ORANGE: Color32 = Color32::from_rgb(178, 84, 0);
const BLAU: Color32 = Color32::from_rgb(28, 92, 160);

fn wichtigstes<'a, 'b>(alle: &'b [(&'a Modell, &'a str)]) -> Option<&'b (&'a Modell, &'a str)> {
    let rang = |(m, b): &(&Modell, &str)| match &m.zustand {
        Zustand::Beweglich(x) if x.bauteile.iter().any(|t| t == b) => f64::MAX,
        Zustand::Gerechnet(w) => {
            w.nachweise.iter().find(|n| n.wert.token == *b).and_then(|n| n.wert.auslastung).unwrap_or(0.)
        }
        _ => 0.,
    };
    alle.iter().max_by(|a, b| rang(a).total_cmp(&rang(b)))
}

type Groesse = (&'static str, &'static str, fn(&Schnitt) -> f64, bool);
/// Name, Einheit, Wert und ob der Verlauf nach unten positiv gezeichnet wird.
const TRAEGER: [Groesse; 4] = [
    ("Querkraft V", "kN", |s| s.v[0], false),
    ("Moment M", "kNm", |s| s.m[0], true),
    ("Durchbiegung w", "mm", |s| s.w, true),
    ("Normalkraft N", "kN", |s| s.n, false),
];
const STUETZE: [Groesse; 4] = [
    ("Normalkraft N", "kN", |s| s.n, false),
    ("Moment, starke Achse", "kNm", |s| s.m[0], true),
    ("Moment, schwache Achse", "kNm", |s| s.m[1], true),
    ("Waagrechte Verschiebung", "mm", |s| s.w, true),
];

fn ergebnis(ui: &mut Ui, m: &Modell, w: &Werte, bauteil: &str, fall: usize, alt: bool) {
    if let Some(v) = w.verlaeufe.get(bauteil) {
        let lager = m.auflagerstellen.get(bauteil);
        let id=stelle::id(m,bauteil);
        if let Some(ix)=stelle::waehlen(ui,v,bauteil,fall,id){
            stelle::stab(ui,v,id,ix,lager.map_or(&[],|l|l));
            let lasten=lastorte::an(m,bauteil,fall);
            for g in if lager.is_some() { &TRAEGER } else { &STUETZE } {
                verlauf(ui, v, lager.map_or(&[], |l| l), fall, g, alt,id,ix,&lasten);
            }
        }else{ui.label(txt("Keine berechneten Stationen."));}
        ui.label(txt(if lager.is_some(){
            "N positiv bei Zug · M positiv bei Zug unten · V entlang der lokalen Querschnittshöhe · w positiv nach unten. x ab Trägeranfang."
        }else{
            "x ab Stützenfuß · N positiv bei Zug · Momente um die lokalen Achsen · Verschiebung als Betrag."
        }));
    }
    if let Some(n) = w.nachweise.iter().find(|n| n.wert.token == bauteil) {
        ui.add_space(6.);
        match (n.wert.auslastung, &n.wert.offen) {
            (Some(a), _) => {
                let farbe = if a > 1. { ROT } else { INK };
                ui.label(bold(format!("Im Überschlag zu {} % ausgelastet", (a * 100.).round()), 14.).color(farbe));
            }
            (None, Some(grund)) => {
                ui.label(bold("Ohne Nachweis", 14.));
                ui.label(txt(grund.as_str()));
            }
            _ => {}
        }
        for h in &n.hinweise {
            ui.label(txt(h.as_str()));
        }
    }
    ui.add_space(10.);
    auflager(ui, m, w, fall);
}
/// Ein Verlauf mit Nulllinie, Auflagern und dem größten Wert.
fn verlauf(ui: &mut Ui, v: &Verlauf, lager: &[f64], fall: usize, g: &Groesse, alt: bool, id:Id, ix:usize,lasten:&[lastorte::Ort<'_>]) {
    let (name, einheit, wert, unten) = *g;
    let [x, y] = v.groesster(fall, wert);
    let lang = v.laenge().max(1e-6);
    ui.horizontal(|ui| {
        ui.label(bold(name, 13.));
        let s=&v.stationen[ix];
        ui.label(bold(format!("{} {einheit}",zahl(wert(&s.werte[fall]),2)),13.).color(TEAL));
        if y==0. {ui.label(txt("An allen Stationen null"));}
        else{ui.label(txt(format!("Extremwert {} {einheit} bei {} m", zahl(y, 2), zahl(x, 2))));}
    });
    let hoehe=((ui.ctx().screen_rect().height()-590.)/4.).clamp(80.,210.);
    let (feld, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), hoehe), Sense::click_and_drag());
    let p = ui.painter_at(feld);
    let innen=Rect::from_min_max(feld.min+vec2(65.,10.),feld.max-vec2(25.,22.));
    if !innen.is_positive(){return}
    lastorte::achsen(&p,innen,lang,y,unten,lasten);
    let farbe = if alt { SUB } else { BLAU };
    let mitte = innen.center().y;
    let ort = |x: f64| innen.left() + (x / lang) as f32 * innen.width();
    let hoch = |w: f64| {
        let s = if y.abs() < 1e-9 { 0. } else { (w / y.abs()) as f32 * innen.height() / 2. };
        mitte + if unten { s } else { -s }
    };
    let mut linie = vec![pos2(ort(0.), mitte)];
    linie.extend(v.stationen.iter().map(|s| pos2(ort(s.x), hoch(wert(&s.werte[fall])))));
    linie.push(pos2(ort(lang), mitte));
    for q in linie.windows(2) {
        // Viereck bis zur Nulllinie. Die Fläche selbst muss nicht konvex sein.
        let ecken = vec![q[0], q[1], pos2(q[1].x, mitte), pos2(q[0].x, mitte)];
        p.add(Shape::convex_polygon(ecken, farbe.gamma_multiply(0.15), Stroke::NONE));
    }
    p.add(Shape::line(linie, Stroke::new(1.5_f32, farbe)));
    p.line_segment([pos2(ort(0.), mitte), pos2(ort(lang), mitte)], Stroke::new(1_f32, INK));
    for l in lager {
        let q = pos2(ort(*l), mitte);
        let dreieck = vec![q, q + vec2(-4., 7.), q + vec2(4., 7.)];
        p.add(Shape::convex_polygon(dreieck, INK, Stroke::NONE));
    }
    stelle::markieren(ui,&antwort,innen,v,id,ix,hoch(wert(&v.stationen[ix].werte[fall])));
    if let Some(zeiger) = antwort.hover_pos() {
        let x = f64::from((zeiger.x - innen.left()) / innen.width()).clamp(0., 1.) * lang;
        let nah = v.stationen.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()));
        if let Some(s) = nah {
            p.vline(ort(s.x), innen.y_range(), Stroke::new(1_f32, SUB));
            antwort.on_hover_text(format!("{} m · {} {einheit}", zahl(s.x, 2), zahl(wert(&s.werte[fall]), 2)));
        }
    }
    ui.add_space(4.);
}
/// Auflagerkräfte auf das Tragwerk und ihre Summe gegen die Lasten.
fn auflager(ui: &mut Ui, m: &Modell, w: &Werte, fall: usize) {
    ui.label(bold(format!("Auflagerkräfte, {}", FAELLE[fall]), 14.));
    Grid::new("stabmodell.auflager").striped(true).num_columns(6).spacing([18., 4.]).show(ui, |ui| {
        for t in ["Auflager", "X in kN", "Y in kN", "Z in kN", "um X in kNm", "um Y in kNm"] {
            ui.label(bold(t, 12.));
        }
        ui.end_row();
        for (l, r) in m.lager.iter().zip(&w.reaktionen).filter(|(l, _)| l.art != Lagerart::Hilfe) {
            ui.label(txt(l.name.as_str()));
            for i in 0..5 {
                ui.label(txt(zahl(r[fall][i] + 0., 1)));
            }
            ui.end_row();
        }
        for (name, s) in [("Summe der Auflagerkräfte", w.reaktion[fall]), ("Summe der Lasten", w.last[fall])] {
            ui.label(bold(name, 12.));
            for x in s {
                ui.label(bold(zahl(x + 0., 1), 12.));
            }
            ui.end_row();
        }
    });
    ui.label(txt("Z zeigt nach oben. Beide Summen heben sich auf, sonst gibt es kein Ergebnis."));
}

/// Anschlüsse, Halterung und Zusatzlasten. Jeder Klick ist ein Schritt.
fn angaben(ui: &mut Ui, m: &Modell, bauteil: &str, b: &Book) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold("Anschlüsse und Lager", 14.));
    let a = &b.stabmodell;
    let mut enden = a.enden.get(bauteil).copied().unwrap_or_default();
    let namen = if bauteil.starts_with("stuetze") {
        ["Fuß eingespannt", "Kopf biegesteif"]
    } else {
        ["Anfang biegesteif", "Ende biegesteif"]
    };
    ui.horizontal(|ui| {
        ui.label(bold(kennung(bauteil), 13.));
        for (e, name) in enden.iter_mut().zip(namen) {
            if ui.checkbox(e, name).changed() {
                tat = Some(());
            }
        }
    });
    let mut tat = tat.map(|()| {
        Tat::Auftrag(Auftrag::Anschluss {
            bauteil: kennung(bauteil),
            anfang_biegesteif: enden[0],
            ende_biegesteif: enden[1],
        })
    });
    let frei = a.frei.get(&m.geschoss).copied().unwrap_or_default();
    let mut haelt = frei.map(|f| !f);
    ui.horizontal(|ui| {
        ui.label(txt(format!("Die Decke über {} hält die Stützen", b.level_name(m.geschoss))));
        for (h, name) in haelt.iter_mut().zip(["in X", "in Y"]) {
            if ui.checkbox(h, name).changed() {
                tat = Some(Tat::Auftrag(Auftrag::Halterung { ebene: m.geschoss, x: false, y: false }));
            }
        }
    });
    if let Some(Tat::Auftrag(Auftrag::Halterung { x, y, .. })) = &mut tat {
        (*x, *y) = (haelt[0], haelt[1]);
    }
    for l in a.lasten.iter().filter(|l| m.staebe.iter().any(|s| s.bauteil == l.bauteil)) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(l.name.as_str(), 13.));
            ui.label(txt(format!("{} bei {} m · {} kN nach unten", kennung(&l.bauteil), zahl(l.stelle, 2), zahl(l.kraft[2], 1))));
            if ui.button("Ändern").clicked() {
                tat = Some(Tat::Formular(Some(l.clone())));
            }
            if ui.button("Entfernen").clicked() {
                tat = Some(Tat::Auftrag(Auftrag::LastEntfernen { name: l.name.clone() }));
            }
        });
    }
    if button(ui, 150., "Neue Zusatzlast", false).clicked() {
        tat = Some(Tat::Formular(Some(Zusatzlast {
            name: String::new(),
            bauteil: bauteil.into(),
            stelle: 0.,
            kraft: [0.; 3],
            veraenderlich: true,
            quelle: String::new(),
        })));
    }
    tat
}
fn formular(ui: &mut Ui, l: &mut Zusatzlast, b: &Book) -> Option<Tat> {
    ui.label(bold(format!("Zusatzlast auf {}", kennung(&l.bauteil)), 16.));
    let ist_neu = !b.stabmodell.lasten.iter().any(|x| x.name == l.name);
    Grid::new("stabmodell.last").num_columns(2).spacing([16., 6.]).show(ui, |ui| {
        ui.label(txt("Name"));
        ui.add(TextEdit::singleline(&mut l.name).hint_text("etwa Klimagerät").desired_width(260.));
        ui.end_row();
        let von = if l.bauteil.starts_with("stuetze") { "Höhe über dem Fuß" } else { "Abstand vom Anfang" };
        ui.label(txt(von));
        ui.add(DragValue::new(&mut l.stelle).speed(0.01).max_decimals(3).suffix(" m"));
        ui.end_row();
        for (i, name) in [(2, "Kraft nach unten"), (0, "Kraft in X"), (1, "Kraft in Y")] {
            ui.label(txt(name));
            ui.add(DragValue::new(&mut l.kraft[i]).speed(0.5).max_decimals(2).suffix(" kN"));
            ui.end_row();
        }
        ui.label(txt("Art"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut l.veraenderlich, true, "Veränderlich");
            ui.selectable_value(&mut l.veraenderlich, false, "Ständig");
        });
        ui.end_row();
        ui.label(txt("Quelle"));
        ui.add(TextEdit::singleline(&mut l.quelle).hint_text("etwa Datenblatt").desired_width(260.));
        ui.end_row();
    });
    if !ist_neu {
        ui.label(txt("Unter diesem Namen gibt es schon eine Last. Übernehmen ersetzt sie."));
    }
    ui.add_space(8.);
    let mut tat = None;
    ui.horizontal(|ui| {
        if button(ui, 120., "Übernehmen", true).clicked() {
            tat = Some(Tat::Auftrag(Auftrag::Last {
                name: l.name.clone(),
                bauteil: kennung(&l.bauteil),
                stelle: l.stelle,
                kraft_x: l.kraft[0],
                kraft_y: l.kraft[1],
                kraft_unten: l.kraft[2],
                veraenderlich: l.veraenderlich,
                quelle: l.quelle.clone(),
            }));
        }
        if button(ui, 110., "Verwerfen", false).clicked() {
            tat = Some(Tat::Formular(None));
        }
    });
    tat
}

/// Lasten nach Herkunft, Annahmen, offene Punkte und Stand der Eingaben.
fn eingaben(ui: &mut Ui, m: &Modell,geschoss:&str) {
    ui.label(bold("Lasten und Herkunft", 14.));
    let mut summen: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
    for l in &m.lasten {
        let laenge = match l.punkt {
            Some(_) => 1.,
            None => m.staebe.iter().find(|s| s.id == l.stab).map_or(0., |s| s.laenge()),
        };
        summen.entry(&l.quelle).or_default()[usize::from(l.veraenderlich)] -= l.wert[2] * laenge;
    }
    Grid::new("stabmodell.lasten").striped(true).num_columns(3).spacing([24., 4.]).show(ui, |ui| {
        for t in ["Quelle", "G in kN", "Q in kN"] {
            ui.label(bold(t, 12.));
        }
        ui.end_row();
        for (quelle, [g, q]) in summen {
            ui.add_sized([220.,19.],Label::new(txt(lastorte::quelle(quelle,geschoss))).truncate()).on_hover_text(quelle);
            ui.label(txt(zahl(g + 0., 1)));
            ui.label(txt(zahl(q + 0., 1)));
            ui.end_row();
        }
    });
    let punkte = |ui: &mut Ui, titel: &str, liste: &[String]| {
        if !liste.is_empty() {
            ui.add_space(8.);
            ui.label(bold(titel, 14.));
            for a in liste {
                ui.label(txt(format!("· {a}")));
            }
        }
    };
    punkte(ui, "Annahmen", &m.annahmen);
    punkte(ui, "Noch offen", &m.offen);
    ui.add_space(6.);
    let kurz: String = m.pruefwert.trim_start_matches("sha256:").chars().take(8).collect();
    let stand = if kurz.is_empty() { String::new() } else { format!(" Stand der Eingaben: {kurz}.") };
    ui.label(txt(format!("Überschlag mit Startannahmen, kein Nachweis.{stand}")));
}
