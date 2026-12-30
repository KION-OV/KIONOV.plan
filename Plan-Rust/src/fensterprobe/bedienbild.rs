//! UX-02: Zeichenfelder, Rechtsklickmenüs und Arbeitsbereiche im echten Fenster.
use crate::{
    app::{Plan, Tool},
    einstieg::Action,
    kern::{Kind, Pt},
};
use eframe::egui::{self, vec2, Context, Event, Modifiers, PointerButton, RawInput};

pub(super) const START: usize = 197;
pub(super) const NAMEN: [&str; 30] = [
    "Zeichenfelder",
    "Wandmass",
    "Masseingabe",
    "Tuermenue",
    "Wandmenue",
    "Flaechenmenue",
    "Bereich-Projekt",
    "Bereich-Aufmass",
    "Bereich-Grundstueck",
    "Bereich-Umbau",
    "Bereich-Koordination",
    "Bereich-Analyse",
    "Bereich-Kosten",
    "Bereich-Baustelle",
    "Bereich-Bauteiltypen",
    "Bereich-Raumbuch",
    "Bereich-Planbuch",
    "Bereich-Netze",
    "Haus-3D",
    "Wandsteckdose",
    "Kuechenschnitt",
    "Abwasserschnitt",
    "Anschlusskonflikt",
    "Innenfenster",
    // UX-06
    "Agent-Panel",
    "Agent-Vorschlag",
    // BIM-17
    "Innenausbau-Menue",
    "Innenausbau-Fenster",
    "Innenausbau-Schnitt",
    // UX-06: Vorschlag des Agenten in der Schnittansicht
    "Agent-Schnitt",
];
fn id() -> egui::Id {
    egui::Id::new("fensterprobe.zeiger")
}
/// Nur im Testfenster. Ein Eintrag je Bild, wie bei einer echten Mausgeste.
pub(crate) fn ereignisse(c: &Context, raw: &mut RawInput) {
    c.data_mut(|d| {
        if let Some(mut list) = d.get_temp::<Vec<Event>>(id()) {
            if !list.is_empty() {
                raw.events.push(list.remove(0));
                d.insert_temp(id(), list);
            }
        }
    });
}
fn zeigen(p: &Plan, c: &Context, q: Pt, button: Option<PointerButton>) {
    let d = q - p.center;
    let pos = p.area.center() + vec2(d.x as f32, d.y as f32) * p.scale;
    zeiger(c,pos,button);
}
pub(crate) fn zeiger(c:&Context,pos:egui::Pos2,button:Option<PointerButton>){
    let mut list = vec![Event::PointerMoved(pos)];
    if let Some(button) = button {
        for pressed in [true, false] {
            list.push(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }
    c.data_mut(|d| d.insert_temp(id(), list));
}
pub(crate) fn zahl(c:&Context,pos:egui::Pos2,wert:&str){
    zeiger(c,pos,Some(PointerButton::Primary));
    c.data_mut(|d|{
        let mut list=d.get_temp::<Vec<Event>>(id()).unwrap_or_default();
        let taste=|key,pressed,modifiers| Event::Key{key,physical_key:None,pressed,repeat:false,modifiers};
        let alle=Modifiers{command:true,ctrl:true,..Modifiers::NONE};
        list.extend([taste(egui::Key::A,true,alle),taste(egui::Key::A,false,alle),Event::Text(wert.to_owned()),
            taste(egui::Key::Enter,true,Modifiers::NONE),taste(egui::Key::Enter,false,Modifiers::NONE)]);
        d.insert_temp(id(),list);
    });
}
pub(super) fn screen(p: &mut Plan, c: &Context, ix: usize) {
    let ix = ix - START;
    let mitte = |p: &Plan, id: u32, t: f64| {
        let w = crate::app::find(&p.doc, id).expect("Bauteil im Beispiel");
        w.a + (w.b - w.a) * t
    };
    match ix {
        0 => {
            p.replace(crate::beispiel::haus(), "Haus am Hof");
            p.tool(Tool::Draw(Kind::Wall));
            p.anchor = Some(Pt::new(5., 3.));
            p.first = p.anchor;
            p.dist = "3,25".into();
            p.masse.feld = true;
            p.masse.zweite = "30".into();
            zeigen(p, c, Pt::new(8., 4.), None);
        }
        1 => {
            p.tool(Tool::Select);
            p.select(Some(1));
        }
        2 => p.masszahl_auswahl(1),
        3 | 4 => {
            p.masse.offen = None;
            let wahl = p
                .doc
                .items
                .iter()
                .find(|i| i.kind == if ix == 3 { Kind::Door } else { Kind::Wall })
                .map(|i| i.id)
                .expect("Tür und Wand");
            let q = mitte(p, wahl, if ix == 3 { 0.5 } else { 0.1 });
            zeigen(p, c, q, Some(PointerButton::Secondary));
        }
        5 => {
            p.masse.menue = None;
            zeigen(p, c, Pt::new(3., 2.5), Some(PointerButton::Secondary));
        }
        6..=17 => {
            p.masse.menue = None;
            if ix == 6 {
                let (d, b) = crate::wohnhaus::project().expect("Wohnhaus");
                p.show_residence(d, b);
            }
            let ziel = [
                Action::Start,
                Action::Survey,
                Action::Site,
                Action::Phases,
                Action::References,
                Action::Analysis,
                Action::Costs,
                Action::Field,
                Action::Types,
                Action::Rooms,
                Action::Sheets,
                Action::Network,
            ][ix - 6];
            p.gehe_zu(c, ziel);
        }
        19 => p.show_socket_case().expect("Steckdose an der Küchenwand"),
        20 => {
            p.network.open = false;
            p.kitchen_wall_case().expect("Küchenwand im Schnitt");
        }
        21 => {
            let wall=p.doc.items.iter().find(|i|i.id==9).unwrap().clone();
            let (id,_)=p.book.network.sections_on_wall(9,p.book.index()).into_iter()
                .find(|(_,s)|s.starts_with("Abwasser")).unwrap();
            p.section_through(&wall,Some(id));
            p.select(None);
        }
        22 => {
            let mut b=p.book.clone();
            b.volumes.furniture.iter_mut().find(|f|f.sink_zone().is_some()).unwrap().automatic=false;
            p.try_commit_all(p.doc.clone(),b,false).unwrap();
            assert!(p.execute(&[crate::kern::Op::Move{id:9,dx:-0.4,dy:0.}]));
            p.select(None);
        }
        23 => {
            p.kitchen_wall_case().unwrap();
            p.interior_window([900,800,1250,200,150]).unwrap();
            let item=p.doc.items.iter().find(|i|i.host==9 && i.kind==Kind::Window).unwrap().clone();
            p.section_at(&item);
            p.select(None);
        }
        // UX-06: Agentenpanel mit Bezug zur Wand, danach ein Vorschlag aus
        // einem exakten Maßbefehl (ohne Sprachmodell).
        24 => {
            p.run_entry_action(Action::Plan);
            p.replace(crate::beispiel::haus(), "Haus am Hof");
            p.tool(Tool::Select);
            p.select(Some(1));
            p.agent_oeffnen();
        }
        25 => {
            p.prompt = "Verschiebe 40 cm nach oben".into();
            p.agent_senden(c);
        }
        // BIM-17: Rechtsklick in den größten Raum des Wohnhauses, Fenster
        // „Innenausbau“ und Schnitt durch eine bekleidete Wand.
        26 => {
            p.rahmen.agent.offen = false;
            // Der Vorschlag aus dem Agentenbild würde das Laden sperren.
            p.proposal = None;
            let (d, b) = crate::wohnhaus::project().expect("Wohnhaus");
            p.show_residence(d, b);
            p.tool(Tool::Select);
            let q = innenausbau_raum(p);
            for typ in ["FB-02", "WB-02", "DB-02"] {
                crate::ausbau::Auftrag::Anlegen {
                    ebene: p.book.index(),
                    typ: typ.into(),
                    ort: crate::ausbau::Ort::Raum { punkt: q },
                    waende: vec![],
                }
                .ausfuehren(p)
                .expect("Innenausbau im Wohnhaus");
            }
            p.fit = true;
            zeigen(p, c, q, Some(PointerButton::Secondary));
        }
        27 => {
            p.masse.menue = None;
            let q = innenausbau_raum(p);
            p.ausbau_oeffnen(q);
        }
        28 => {
            p.ausbau.fenster = false;
            let q = innenausbau_raum(p);
            let r = crate::ausbau::geometrie::raum(&p.doc, q).expect("Raum");
            let w = r.kanten.iter().filter_map(|k| k.wand.map(|w| (k.a.dist(k.b), w))).max_by(|a, b| a.0.total_cmp(&b.0)).expect("Wand");
            let wand = crate::app::find(&p.doc, w.1).expect("Wand").clone();
            p.section_at(&wand);
            p.select(None);
        }
        // UX-06: Im offenen Schnitt die geschnittene Wand quer verschieben
        // lassen. Die Schnittansicht zeigt den Vorschlag mit Marke.
        29 => {
            let q = innenausbau_raum(p);
            let r = crate::ausbau::geometrie::raum(&p.doc, q).expect("Raum");
            let w = r.kanten.iter().filter_map(|k| k.wand.map(|w| (k.a.dist(k.b), w))).max_by(|a, b| a.0.total_cmp(&b.0)).expect("Wand");
            let wand = crate::app::find(&p.doc, w.1).expect("Wand").clone();
            p.select(Some(wand.id));
            p.agent_oeffnen();
            let quer = if (wand.b.x - wand.a.x).abs() > (wand.b.y - wand.a.y).abs() { "oben" } else { "rechts" };
            p.prompt = format!("Verschiebe 40 cm nach {quer}");
            p.agent_senden(c);
        }
        _ => {
            p.gehe_zu(c, Action::Model);
        }
    }
}

/// Freier Punkt im größten Innenraum der aktiven Ebene: möglichst weit weg
/// von Bauteilen und Treppen, damit der Rechtsklick den Raum trifft.
fn innenausbau_raum(p: &Plan) -> Pt {
    let r = crate::raeume::erkennen(&p.doc)
        .into_iter()
        .filter(|r| r.innen)
        .max_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
        .expect("Raum im Wohnhaus");
    let ix = p.book.index();
    // Lauf und Deckenloch jeder Treppe, die diese Ebene berührt.
    let treppen: Vec<(Pt, Pt)> = p.book.house.iter().flat_map(|h| &h.stairs)
        .filter(|s| s.lower == ix || s.lower + 1 == ix)
        .flat_map(|s| [s.hole(), s.bounds()])
        .collect();
    let strecke = |q: Pt, a: Pt, b: Pt| {
        let l = a.dist(b);
        if l < 1e-9 { return q.dist(a); }
        let t = ((q - a).x * (b - a).x + (q - a).y * (b - a).y) / (l * l);
        q.dist(a + (b - a) * t.clamp(0., 1.))
    };
    let frei = |q: Pt| {
        let bauteile = p.doc.items.iter().map(|i| strecke(q, i.a, i.b) - i.thick * 0.5);
        let treppe = treppen.iter().map(|(lo, hi)| {
            let dx = (lo.x.min(hi.x) - q.x).max(q.x - lo.x.max(hi.x)).max(0.);
            let dy = (lo.y.min(hi.y) - q.y).max(q.y - lo.y.max(hi.y)).max(0.);
            dx.hypot(dy)
        });
        bauteile.chain(treppe).fold(f64::MAX, f64::min)
    };
    let (x0, x1) = r.punkte.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.x), b.max(q.x)));
    let (y0, y1) = r.punkte.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.y), b.max(q.y)));
    (0..=40)
        .flat_map(|i| (0..=40).map(move |j| Pt::new(x0 + (x1 - x0) * i as f64 / 40., y0 + (y1 - y0) * j as f64 / 40.)))
        .filter(|q| crate::platte::decke::werkzeug::innen(&r.punkte, *q))
        .max_by(|a, b| frei(*a).total_cmp(&frei(*b)))
        .unwrap_or(r.mitte)
}
