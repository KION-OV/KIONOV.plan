//! Lokale Auswertung der vorgeschlagenen Geometrie vor der gemeinsamen Übernahme.
use super::*;
use crate::platte::boden::auflage::{Auflage, Schnitt};
mod kern;

struct Elevation {
    length: f64,
    height: f64,
    // Abstand von A, Abstand von A bis zum zweiten Pfosten, UK und OK
    openings: Vec<[f64; 4]>,
}

pub(super) struct Report {
    pub(super) requests: Requests,
    pub(super) header_hits: Box<crate::netze::Crossings>,
    pub(super) lintels: Box<[(u32,[f64;4])]>,
    pub(super) lines: Vec<String>,
    elevation: Elevation,
    pub(super) network: crate::netze::Crossings,
    head: Option<Contact>,
    foot: Option<Contact>,
    kern: Option<Auflage>,
    pub(super) warning: bool,
}

#[derive(Clone,Default)]
pub(super) struct Requests {
    current: Vec<[f64;4]>,
    stale: usize,
}

impl Requests {
    pub(super) fn open_note(it:bool)->&'static str {
        if it {
            " La richiesta di foro è già registrata in CAD ed è ancora aperta. Nessun taglio autorizzato."
        } else {
            " Durchbruchsanfrage offen und bereits in CAD erfasst. Kein Ausschnitt freigegeben."
        }
    }

    pub(super) fn note(&self,it:bool)->&'static str {
        if self.stale>0 {
            if it {" Richiesta di foro non più valida. Ricontrollare la posizione."}
            else {" Durchbruchsanfrage veraltet. Lage erneut prüfen."}
        }else if !self.current.is_empty(){
            Self::open_note(it)
        }else{""}
    }

    pub(super) fn capture(&mut self,doc:&Doc,book:&crate::detail::Book,wall:u32){
        *self=Self::default();
        for ticket in book.network.requests().iter().filter(|q|q.concerns_wall(book,wall)){
            if let Some(q)=ticket.wall_request(doc,book) {
                let [r,h]=q.size.map(|v|v*0.0005);
                self.current.push([q.station-r,q.station+r,q.z-h,q.z+h]);
            }else{
                self.stale+=1;
            }
        }
    }
}

struct Contact {
    total: f64,
    area: f64,
    // Normierte Koordinaten entlang und quer zur Wandachse.
    faces: Vec<[[f32; 2]; 3]>,
    voids: Vec<[f32; 2]>,
}

impl Contact {
    fn measure(w: &Item, openings: &[[f64; 4]], plate: &crate::gebaeude::Plate,
               hole: Option<(Pt, Pt)>, head: bool) -> Option<Self> {
        let mut cuts = openings.to_vec();
        if head {
            for cut in &mut cuts {
                cut[2] = w.height - cut[3];
            }
        }
        let (total, field) = crate::platte::boden::contact_field(w, &cuts, plate, hole)?;
        let area = field.area().min(total);
        let len = w.a.dist(w.b);
        let u = (w.b - w.a) * (1. / len);
        let faces = field.faces.iter().map(|tri| tri.map(|p| {
            let v = p - w.a;
            [((v.x * u.x + v.y * u.y) / len) as f32,
             (0.5 - (v.y * u.x - v.x * u.y) / w.thick) as f32]
        })).collect();
        let voids = cuts.iter().filter(|o| o[2] <= crate::platte::EPS)
            .map(|o| [(o[0] / len) as f32, (o[1] / len) as f32]).collect();
        Some(Self { total, area, faces, voids })
    }

    fn draw(&self, ui: &mut Ui, label: &str) {
        ui.horizontal(|ui| {
            ui.add_sized([85., 22.], Label::new(label));
            let width = (ui.available_width() - 172.).clamp(32., 440.);
            let (r, _) = ui.allocate_exact_size(vec2(width, 18.), Sense::hover());
            let p = ui.painter();
            let point = |[x,y]: [f32; 2]| r.min + vec2(x * width, y * r.height());
            p.rect_filled(r, 0., RED);
            for &[a,b] in &self.voids {
                p.rect_filled(Rect::from_two_pos(point([a,0.]),point([b,1.])),0.,Color32::WHITE);
            }
            let mut mesh = eframe::egui::Mesh::default();
            for tri in &self.faces {
                let i = mesh.vertices.len() as u32;
                for &v in tri { mesh.colored_vertex(point(v), TEAL); }
                mesh.add_triangle(i, i+1, i+2);
            }
            p.add(eframe::egui::Shape::mesh(mesh));
            ui.label(format!("{:.4} / {:.4} m²", self.area, self.total));
        });
    }
}

fn ceiling(t: &Target, w: &Item) -> (bool, String) {
    let (Some(f), Some(plate)) = (&t.floor, &t.ceiling) else {
        return (true, "Deckenbezug fehlt · Anschluss offen".into());
    };
    let hole = f.stairs.iter().find(|s| s.lower == f.ix).map(|s| s.hole());
    let conflict = hole.is_some_and(|h| crate::treppe::hits(w, h));
    let len = w.a.dist(w.b);
    let d = (w.b - w.a) * (0.5 * w.thick / len);
    let n = Pt::new(-d.y, d.x);
    let coverage = [0., 1., -1.].map(|side| {
        let (a, b) = (w.a + n * side, w.b + n * side);
        let spans = match hole {
            Some((lo, hi)) => crate::platte::schnitt_mit_loch(&plate.outline, lo, hi, a, b),
            None => crate::platte::strecken(&plate.outline, a, b),
        };
        spans.iter().map(|(a, b)| b - a).sum::<f64>()
    });
    let gap = f.height - w.height;
    let warn = conflict || coverage.iter().any(|v| *v + 1e-6 < len) || gap.abs() > 1e-6;
    let state = if conflict {
        "Konflikt mit Treppenöffnung"
    } else if warn {
        "Anschluss geometrisch offen"
    } else {
        "Achse, Kanten und Höhe passend"
    };
    (warn,format!("Decke {:.0} mm · Achse {:.3}/{:.3} m · Kanten {:.3} und {:.3} m · Höhenabstand {:+.0} mm · {state}", plate.slab*1000.,coverage[0],len,coverage[1],coverage[2],gap*1000.))
}

impl Elevation {
    fn measure(w: &Item, elements: &[&Item]) -> Self {
        let openings = elements
            .iter()
            .map(|o| {
                let (a, b) = (w.a.dist(o.a), w.a.dist(o.b));
                [a.min(b), a.max(b), o.sill, o.height + o.sill]
            })
            .collect::<Vec<_>>();
        Self {
            length: w.a.dist(w.b),
            height: w.height,
            openings,
        }
    }
    fn quantities(&self, s: &Spec) -> String {
        let cut = self
            .openings
            .iter()
            .map(|[a, b, l, h]| (b - a) * (h - l))
            .sum::<f64>();
        let net = self.height * self.length - cut;
        let mut text = format!("Wandfläche netto {net:.3} m² · Öffnungen {cut:.3} m²");
        if s.partition() {
            text.push_str(&format!(
                " · Kern {:.4} m³ · beidseitige Fläche {:.3} m² ohne Laibung",
                net * s.core as f64 / 1000.,
                2. * net
            ))
        }
        text
    }
    fn chain(&self) -> String {
        let mut parts = Vec::new();
        let mut last = 0.;
        for [start, end, _, _] in &self.openings {
            parts.push(start - last);
            parts.push(end - start);
            last = *end;
        }
        parts.push(self.length - last);
        parts
            .iter()
            .map(|x| format!("{:.0}", x * 1000.))
            .collect::<Vec<_>>()
            .join(" / ")
    }
}
pub(super) fn lintel_command(line: &str) -> R<Option<(Option<u32>,[u16;2])>> {
    let words=line.split_whitespace().collect::<Vec<_>>();
    let (door,h,side)=match words.as_slice() {
        ["sturz","tür"|"tuer",id,h,"mm","auflager",side,"mm"] |
        ["architrave","porta",id,h,"mm","appoggio",side,"mm"] =>
            (Some(id.trim_start_matches('#').parse().map_err(|_|"Türnummer prüfen.")?),h,side),
        ["sturz",h,"mm","auflager",side,"mm"] |
        ["architrave",h,"mm","appoggio",side,"mm"] => (None,h,side),
        ["sturz"|"architrave",rest @ ..] if rest.iter().any(|w| w.contains(|c:char|c.is_ascii_digit())) =>
            return Err("Sturz H mm Auflager A mm · Architrave H mm appoggio A mm".into()),
        _=>return Ok(None),
    };
    let parse=|word: &str| word.parse::<u16>().ok().filter(|n|*n>0).ok_or("Positive Maße in mm eingeben.");
    Ok(Some((door,[parse(h)?,parse(side)?])))
}

impl Report {
    pub(super) fn layers(&mut self,doc:&Doc,book:&crate::detail::Book,w:&Item,openings:&[&Item], foot:Option<crate::platte::boden::Foot>) {
        let Some(spec)=book.walls.get(&w.id) else {return};
        let Some(wand)=crate::schichten::einzelwand(doc,book,w,openings) else {
            self.warning=true;
            return;
        };
        self.kern=Auflage::messen(book,w,&wand,foot);
        if let Some(k) = &self.kern {
            self.warning |= k.offen();
            self.lines.push(k.bericht(false));
        } else if book.house.is_some() {
            self.warning=true;
            self.lines.push("Wandkern · Überdeckung ungeklärt".into());
        }
        let parts=wand.teile;
        let mut spans=Vec::new();
        for door in openings.iter() {
            let Some([h,side])=spec.opening_lintel(door) else {continue};
            let kind=if door.kind==Kind::Window{"Fenster"}else{"Tür"};
            let Some(t)=parts.iter().find(|t|t.tuer==Some(door.id)) else {
                self.warning=true;
                self.lines.insert(0,format!("Sturzbereich offen · {kind} #{} · Platz und Wandaufbau prüfen",door.id));
                continue;
            };
            let length=t.polygon[0].dist(t.polygon[1]);
            let hits=crate::netze::Crossings::lintel(book,w,t);
            self.header_hits.checked=hits.checked;
            self.header_hits.unresolved=hits.unresolved;
            self.header_hits.count+=hits.count;
            self.header_hits.hits.extend(hits.hits);
            let depth=t.polygon[0].dist(t.polygon[3]);
            let x=w.a.dist(door.a).min(w.a.dist(door.b))-f64::from(side)*0.001;
            spans.push((door.id,[x,x+length,t.unten,t.oben]));
            self.lines.push(format!("Sturzbereich · {kind} #{} · Entwurf {:.0} × {:.0} × {h} mm · Auflager je {side} mm · {:.4} m³ im Kern enthalten · unbemessen",
                door.id,length*1000.,depth*1000.,t.volumen()));
        }
        self.lintels=spans.into_boxed_slice();
    }
    pub(super) fn has_lintel(&self,id:u32)->bool { self.lintels.iter().any(|(door,_)|*door==id) }
    pub(super) fn lintel_voice(&self,it:bool)->String {
        let n=self.lintels.len();
        if n>1 {
            return if it {format!(" {n} architravi da dimensionare.")} else {format!(" {n} Sturzbereiche, noch zu bemessen.")};
        }
        let Some(&(_,[l,r,b,t]))=self.lintels.first() else { return String::new() };
        let (length,height)=((r-l)*1000.,(t-b)*1000.);
        if it {format!(" Ingombro architrave di {length:.0} per {height:.0} millimetri, da dimensionare.")}
        else {format!(" Sturzbereich {length:.0} mal {height:.0} Millimeter, noch zu bemessen.")}
    }
    pub(super) fn base_contact(&mut self, t: &Target, w: &Item, foot: Option<crate::platte::boden::Foot>) {
        use crate::platte::boden::Foot;
        let Some(f) = &t.floor else {
            self.lines.push("Wandfuß · kein Geschossbezug".into());
            return;
        };
        let hole = f.stairs.iter().find(|s| s.lower + 1 == f.ix).map(|s| s.hole());
        self.foot = Contact::measure(w, &self.elevation.openings, &f.plate, hole, false);
        let Some(&Contact { total, area, .. }) = self.foot.as_ref() else {
            self.warning = true;
            self.lines.push("Wandfuß · Plattenüberdeckung ungeklärt".into());
            return;
        };
        let depth = if foot == Some(Foot::Estrich) { f.plate.top } else { f.plate.finish };
        let surface = foot.map_or("Rohdecke angenommen", Foot::label);
        let gap = total - area;
        let mut line = format!("Wandfuß · {surface} · {:.0} mm unter OK FFB · über Platte {area:.4} von {total:.4} m²", depth * 1000.);
        if gap > 1e-6 || total <= 1e-6 {
            self.warning = true;
            line.push_str(&format!(" · {:.1} cm² außerhalb oder über Ausschnitt · Aufstand prüfen",gap * 10000.));
        }
        self.lines.push(line);
    }

    pub(super) fn run(book: &crate::detail::Book, t: &Target, w: &Item, s: &Spec, elements: &mut [&Item]) -> R<Self> {
        let start = |i: &&Item| w.a.dist(i.a).min(w.a.dist(i.b));
        elements.sort_by(|x, y| start(x).total_cmp(&start(y)));
        // Deckenkontakt, Netzprüfung und Mengenermittlung lesen denselben Entwurf.
        let ((warning, top), (elevation, qty), network) = std::thread::scope(|scope| -> R<_> {
            let links = if elements.is_empty() || book.network.is_empty() { None } else {
                Some(std::thread::Builder::new().name("Haustechnik".into())
                    .spawn_scoped(scope, || crate::netze::Crossings::scan(book,w,elements))
                    .map_err(|_| "Netzprüfung nicht verfügbar")?)
            };
            let test = std::thread::Builder::new()
                .name("Deckenanschluss".into())
                .spawn_scoped(scope, || ceiling(t, w))
                .map_err(|_| "Deckenprüfung nicht verfügbar")?;
            let elevation = Elevation::measure(w, elements);
            let qty = elevation.quantities(s);
            Ok((
                test.join().map_err(|_| "Deckenprüfung abgebrochen")?,
                (elevation, qty),
                links.map(|task| task.join()).transpose().map_err(|_| "Netzprüfung abgebrochen")?.unwrap_or_default(),
            ))
        })?;
        let head = t.floor.as_ref().zip(t.ceiling.as_ref()).and_then(|(f, plate)| {
            let hole = f.stairs.iter().find(|s| s.lower == f.ix).map(|s| s.hole());
            Contact::measure(w, &elevation.openings, plate, hole, true)
        });
        let warning = warning || head.as_ref().is_none_or(|c| c.total < 1e-6 || c.total - c.area > 1e-6);
        let projection = match &head {
            Some(c) => format!("Wandkopf · unter Platte {:.4} von {:.4} m² · außerhalb {:.1} cm²",
                c.area, c.total, (c.total - c.area) * 10000.),
            None => "Wandkopf · Plattenüberdeckung ungeklärt".into(),
        };
        let mut lines = vec![
            format!("Koordination · {top}"),
            format!("Mengen · {qty}"),
            format!("Maßkette ab A · {} mm", elevation.chain()),
        ];
        for (item, [a, b, lo, hi]) in elements.iter().zip(&elevation.openings) {
            let name = match item.kind {
                Kind::Window => format!("Fenster #{} · Brüstung {:.0} mm", item.id, lo * 1000.),
                _ => format!("Tür #{}", item.id),
            };
            lines.push(format!(
                "{name} · {:.0} × {:.0} mm · {:.0} mm bis Wandkopf · Bemessung von Sturz und Auflagern offen",
                (b - a) * 1000.,
                (hi - lo) * 1000.,
                (elevation.height - hi) * 1000.
            ));
        }
        lines.push(projection);
        Ok(Self {
            requests: Default::default(),
            header_hits: Default::default(),
            lintels: Default::default(),
            lines,
            network,
            elevation,
            head,
            kern: None,
            foot: None,
            warning,
        })
    }

    pub(super) fn collision_status(&self,it:bool)->String {
        let label=self.network.status(it).replace("Haustechnik","Öffnungen").replace("Impianti","Aperture");
        if self.lintels.is_empty() {return label;}
        let n=self.header_hits.count;
        if it {format!("{label} · Architravi · {n} interferenze")}
        else {format!("{label} · Sturzbereiche · {n} {}",if n==1 {"Kollision"} else {"Kollisionen"})}
    }
    // Ausführliche Zeilen enthalten Leitungsnummern und bleiben in CAD.
    pub(super) fn finding(&self,it:bool)->String {
        let flush=self.kern.as_ref().is_some_and(|k|k.abstand.abs()<=1e-6
            && k.kopf.gesamt>1e-6 && k.kopf.gesamt-k.kopf.gedeckt<=1e-6);
        let head=match (it,flush) {
            (false,true)=>"Wandkern oben bündig unter der Decke.",
            (true,true)=>"Nucleo a filo sotto il solaio.",
            (false,false)=>"Deckenanschluss prüfen.",
            (true,false)=>"Verificare il raccordo con il solaio.",
        };
        let mut text=head.to_owned();
        if self.warning && flush {
            text.push_str(if it {" Altri raccordi da verificare."} else {" Weitere Anschlüsse prüfen."});
        }
        let (a,b)=(self.network.count,self.header_hits.count);
        for (n,de,ita) in [(a,"an Öffnungen","nelle aperture"),(b,"im Sturzbereich","in zona architrave")] {
            if n==0 {continue;}
            let count=match (it,n) {
                (true,1)=>"Una interferenza".into(),
                (true,_)=>format!("{n} interferenze"),
                (false,1)=>"Eine Leitungskollision".into(),
                (false,_)=>format!("{n} Leitungskollisionen"),
            };
            text.push_str(&if it {format!(" {count} con le linee {ita}.")}
                else {format!(" {count} {de}.")});
        }
        text.push_str(self.requests.note(it));
        if self.requests.stale==0 && a==0 && b==0 && self.network.checked>0 && self.network.unresolved==0 && self.header_hits.unresolved==0 {
            text.push_str(if it {" Nessuna interferenza nei tratti verificati."}
                else {" Keine Leitungskollision in den geprüften Bereichen."});
        }
        if self.network.unresolved>0 || self.header_hits.unresolved>0 {
            text.push_str(if it {" Verifica delle linee incompleta."} else {" Leitungsprüfung unvollständig."});
        }
        text.push_str(if it {" Portata non verificata."} else {" Tragfähigkeit ungeprüft."});
        text
    }

    pub(super) fn header_voice(&self,it:bool)->String {
        if self.header_hits.count==0 {return String::new();}
        let numbers=self.header_hits.hits.iter().take(4).map(|h|h.link.to_string()).collect::<Vec<_>>().join(", ");
        if it {format!(" Interferenze nell’architrave con le linee {numbers}.")}
        else {format!(" Leitungskollision im Sturzbereich. Nummer {numbers}.")}
    }
    pub(super) fn network_voice(&self, it: bool) -> String {
        if self.network.count == 0 && self.network.unresolved == 0 { return String::new(); }
        let mut text = if it {format!(" Aperture. Interferenze {}. Tratti da verificare {}.", self.network.count, self.network.unresolved)}
        else {format!(" Öffnungen. Kollisionen {}. Ungeprüfte Strecken {}.",self.network.count,self.network.unresolved)};
        let ids = self.network.hits.iter().map(|h|h.link).collect::<std::collections::BTreeSet<_>>();
        if !ids.is_empty() {
            let list = ids.iter().take(4).map(u32::to_string).collect::<Vec<_>>().join(", ");
            text.push_str(match (it,ids.len()) {
                (true,1) => " Linea ", (true,2..=4) => " Linee ", (true,_) => " Prime linee ",
                (false,1) => " Leitung ", (false,2..=4) => " Leitungen ", _ => " Erste Leitungen ",
            });
            text.push_str(&list);
            text.push('.');
        }
        text
    }

    pub(super) fn summary(&self, id: u32, it: bool) -> String {
        let state = match (it, self.warning) {
            (true, true) => "Verificare i raccordi",
            (true, false) => "Raccordi geometricamente compatibili",
            (false, true) => "Anschlüsse prüfen",
            (false, false) => "Wandanschlüsse geometrisch passend",
        };
        let mut text = if it { format!("Parete {id}. {state}.") } else { format!("Wand {id}. {state}.") };
        for (c, label) in [(&self.head, if it { "Sommità" } else { "Wandkopf" }),
                           (&self.foot, if it { "Base" } else { "Wandfuß" })] {
            if let Some(c) = c {
                let miss = (c.total - c.area) * 10000.;
                if miss > 0.01 {
                    text.push_str(&if it { format!(" {label}, {miss:.1} centimetri quadrati scoperti.") }
                        else { format!(" {label}, {miss:.1} Quadratzentimeter außerhalb.") });
                }
            }
        }
        if let Some(k) = &self.kern {
            text.push(' ');
            text.push_str(&k.antwort(true, it));
        }
        text.push_str(&self.lintel_voice(it));
        text.push_str(&self.header_voice(it));
        text.push_str(&self.network_voice(it));
        text.push_str(self.requests.note(it));
        text.push_str(if it { " Portata non verificata." } else { " Tragfähigkeit ungeprüft." });
        text
    }

    pub(super) fn show(&self, ui: &mut Ui, id: u32, it: bool, local: bool) -> Option<u32> {
        let mut route = None;
        let problem = self.network.count > 0 || self.network.unresolved > 0 || self.header_hits.count>0;
        let title = if local {
            if it { "Verifica locale · Parete" } else { "Lokale Prüfung · Wand" }
        } else if it {
            "Ultima modifica · Parete"
        } else {
            "Letzter KI-Schritt · Wand"
        };
        let state = if self.requests.stale>0 {
            if it {"Richiesta di foro da rivedere"}else{"Durchbruchsanfrage veraltet"}
        }else if problem {
            if it { "Verificare impianti" } else { "Haustechnik prüfen" }
        }else if !self.requests.current.is_empty() {
            if it {"Richiesta di foro aperta"}else{"Durchbruchsanfrage offen"}
        } else if self.warning {
            if it {
                "Verificare i raccordi della parete"
            } else {
                "Wandanschluss prüfen"
            }
        } else if it {
            "Quote e quantità"
        } else {
            "Maße und Mengen"
        };
        eframe::egui::CollapsingHeader::new(
            RichText::new(format!("{title} #{id} · {state}")).color(if self.warning || problem || self.requests.stale>0 {
                RED
            } else {
                TEAL
            }),
        ).id_salt(("wandbericht_kopf",id,local,problem))
        .default_open((local || problem) && ui.ctx().screen_rect().height() >= 700.)
        .show(ui, |ui| {
            let elevation = |ui: &mut Ui| {
                let e = &self.elevation;
                let width = ui.available_width().max(1.);
                let (r, _) = ui.allocate_exact_size(vec2(width, 76.), Sense::hover());
                let scale =
                    ((width - 16.).max(1.) / e.length as f32).min(60. / e.height as f32);
                let pt = |x: f64, y: f64| {
                    pos2(
                        r.left() + 6. + x as f32 * scale,
                        r.bottom() - 8. - y as f32 * scale,
                    )
                };
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_two_pos(pt(0., 0.), pt(e.length, e.height)),
                    0.,
                    TEAL,
                );
                for [a, b, lo, hi] in &e.openings {
                    p.rect_filled(
                        Rect::from_two_pos(pt(*a, *lo), pt(*b, *hi)),
                        0.,
                        Color32::WHITE,
                    );
                }
                for &(_,[l,r,b,t]) in self.lintels.iter() {
                    p.rect_filled(Rect::from_two_pos(pt(l,b),pt(r,t)),0.,Color32::from_rgb(198,137,69));
                }
                for hit in self.network.hits.iter().chain(&self.header_hits.hits) {
                    p.circle_filled(pt(hit.x,hit.z),3.5,RED);
                }
                for &[a,b,lo,hi] in &self.requests.current {
                    let r=Rect::from_two_pos(pt(a,lo),pt(b,hi));
                    p.rect_stroke(r,0.,Stroke::new(1.5_f32,Color32::WHITE),StrokeKind::Inside);
                    p.line_segment([r.min,r.max],Stroke::new(1_f32,Color32::WHITE));
                    p.line_segment([r.left_bottom(),r.right_top()],Stroke::new(1_f32,Color32::WHITE));
                }
                ui.label(if it {
                    "Prospetto da A verso B · quote in mm"
                } else {
                    "Wandansicht von A nach B · Maße in mm"
                });
            };
            let contacts = |ui: &mut Ui| {
                if let Some(head) = &self.head {
                    head.draw(ui, if it { "Sommità" } else { "Wandkopf" });
                }
                if let Some(foot) = &self.foot {
                    foot.draw(ui, if it { "Base" } else { "Wandfuß" });
                }
                if self.head.is_some() || self.foot.is_some() {
                    ui.small(if it { "Proiezione A–B · turchese coperto · rosso scoperto · bianco apertura" }
                        else { "Projektion A–B · Türkis überdeckt · Rot außerhalb · Weiß Öffnung" });
                }
                ui.small(if it { "Solo geometria. Portata non verificata." }
                    else { "Geometrische Prüfung · Tragfähigkeit ungeprüft" });
            };
            let mut details = |ui: &mut Ui| {
                if self.network.checked + self.network.unresolved > 0 {
                    ui.colored_label(if problem {RED} else {TEAL},self.collision_status(it));
                    for hit in &self.network.hits {
                        let name = if it {format!("Verifica percorso #{}",hit.link)} else {format!("Trasse #{} prüfen",hit.link)};
                        if ui.button(name).on_hover_text(hit.label(it)).clicked() {
                            route = Some(hit.link);
                        }
                        ui.small(hit.label(it));
                    }
                    for hit in &self.header_hits.hits {
                        let label=if it {format!("Architrave · linea #{} · verifica",hit.link)}
                            else {format!("Sturz · Leitung #{} prüfen",hit.link)};
                        if ui.button(RichText::new(label).color(RED)).on_hover_text(hit.label(it)).clicked() {
                            route=Some(hit.link);
                        }
                    }
                    if self.network.count > self.network.hits.len() {
                        ui.small(if it {"Prime 64 interferenze"} else {"Erste 64 Kollisionen"});
                    }
                }
                for line in &self.lines {
                    if it && line.starts_with("Wandkern ·") {
                        ui.label(self.kern.as_ref().map_or_else(
                            || "Nucleo · copertura da verificare".into(), |k| k.bericht(true)));
                    } else {
                        ui.label(line);
                    }
                }
            };
            let width = ui.available_width();
            let scroll = ScrollArea::vertical().id_salt(("wandbericht", id, local))
                .scroll_bar_visibility(eframe::egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
            if width >= 980. {
                ui.horizontal_top(|ui| {
                    ui.set_max_height(112.);
                    ui.vertical(|ui| {
                        ui.set_width(290.);
                        elevation(ui);
                    });
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.set_width((width * 0.4).clamp(390., 620.));
                        contacts(ui);
                    });
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width().max(1.));
                        scroll.max_height(100.).show(ui, details);
                    });
                });
            } else {
                scroll.max_height(150.).show(ui, |ui| {
                    elevation(ui);
                    contacts(ui);
                    details(ui);
                });
            }
            },
        );
        route
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stair_hits_wall_edge_without_cutting_axis() {
        let mut p = Plan::new(&Context::default());
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let mut t = p.live.target.clone().unwrap();
        let mut w = t
            .base
            .members
            .iter()
            .find(|i| i.id == t.base.wall)
            .unwrap()
            .clone();
        w.thick = 0.28;
        let f = t.floor.as_mut().unwrap();
        let mut s = crate::treppe::Stair::sample();
        s.lower = f.ix;
        s.start = Pt::new(3., 5.);
        s.end = Pt::new(3., 1.6);
        f.stairs = vec![s];
        let (warn, report) = ceiling(&t, &w);
        assert!(
            warn && report.contains("Treppenöffnung") && report.contains("4.000/4.000"),
            "{report}"
        );
        t.floor.as_mut().unwrap().stairs[0].end.y = 1.2;
        let (warn, report) = ceiling(&t, &w);
        assert!(warn && report.contains("2.880/4.000"), "{report}");
        t.floor.as_mut().unwrap().stairs[0].lower = 0;
        assert!(!ceiling(&t, &w).0);
        w.height -= 0.02;
        assert!(ceiling(&t, &w).0);
    }
    #[test]
    fn anschluss_flaechen_quer_zur_achse_mit_tuer_und_durchbruch() {
        let plate = crate::gebaeude::Plate::from_outline(vec![
            Pt::new(0.,0.), Pt::new(6.,0.), Pt::new(6.,4.), Pt::new(0.,4.)], false);
        let wall = Item { kind: Kind::Wall, a: Pt::new(1.,2.), b: Pt::new(5.,2.),
            thick: 0.28, height: 3., ..Default::default() };
        let cuts = [[1.55,2.45,0.,2.1], [3.,3.5,0.,3.]];
        let head = Contact::measure(&wall,&cuts,&plate,None,true).unwrap();
        let foot = Contact::measure(&wall,&cuts,&plate,None,false).unwrap();
        assert!((head.total - 0.98).abs() < 1e-8);
        assert!((foot.total - 0.728).abs() < 1e-8);
        assert_eq!(head.voids, vec![[0.75,0.875]]);
        assert_eq!(foot.voids.len(),2);
        let hole = Some((Pt::new(1.25,2.02),Pt::new(1.75,2.12)));
        let split = Contact::measure(&wall,&cuts,&plate,hole,true).unwrap();
        assert!((split.area - 0.93).abs() < 1e-6);
        for [x,y] in split.faces.into_iter().flatten() {
            assert!((-0.00001..=1.00001).contains(&x) && (-0.00001..=1.00001).contains(&y));
        }
    }

    #[test]
    fn two_doors_with_intermediate_pier() {
        let e = Elevation {
            length: 6.,
            height: 3.,
            openings: vec![[1., 2., 0., 2.], [3.5, 4.4, 0., 2.1]],
        };
        assert_eq!(e.chain(), "1000 / 1000 / 1500 / 900 / 1600");
    }
}
