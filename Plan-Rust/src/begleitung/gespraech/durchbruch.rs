//! Anfragen aus der Trassenkoordination ansehen, ohne das Arbeitsgeschoss
//! oder den gespeicherten Gebäudeschnitt zu wechseln.
use super::*;
use crate::{
    netze::{Inquiry, WallRequest},
    querschnitt::Drawing,
    schnittbild,
};
mod ansicht;

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Show,
    Size,
    Position,
    Clearance,
    Status,
    Next,
    Previous,
    Close,
}

impl Ask {
    fn parse(line: &str) -> Option<Self> {
        let line = line.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
        Some(match line.trim() {
            "zeig mir den durchbruch"
            | "durchbruch anzeigen"
            | "zeig den durchbruch"
            | "durchbrüche anzeigen"
            | "zeig mir die durchbruchsanfrage"
            | "mostrami il foro"
            | "mostra il foro"
            | "mostra i fori" => Self::Show,
            "wie groß ist der durchbruch"
            | "welche maße hat der durchbruch"
            | "quanto è grande il foro"
            | "che dimensioni ha il foro" => Self::Size,
            "wo liegt der durchbruch"
            | "wo ist der durchbruch"
            | "wo sitzt der durchbruch"
            | "dove si trova il foro"
            | "dov'è il foro"
            | "dove è il foro" => Self::Position,
            "wie weit ist der durchbruch vom sturz entfernt"
            | "wie viel abstand bleibt zum sturz"
            | "abstand zum sturz"
            | "wie viel platz bleibt neben dem sturz"
            | "quanto dista il foro dall’architrave"
            | "quanto dista il foro dall'architrave"
            | "distanza dall'architrave"
            | "distanza dall’architrave" => Self::Clearance,
            "ist der durchbruch freigegeben"
            | "ist der durchbruch genehmigt"
            | "il foro è approvato"
            | "il foro è autorizzato" => Self::Status,
            "nächster durchbruch" | "zeig mir den nächsten durchbruch" | "prossimo foro" => {
                Self::Next
            }
            "vorheriger durchbruch" | "foro precedente" => Self::Previous,
            "durchbruch ausblenden" | "durchbrüche ausblenden" | "nascondi il foro" => Self::Close,
            _ => return None,
        })
    }
}

pub(super) struct Review {
    ticket: Inquiry,
    edge: Option<f64>,
    stamp: Option<(u64, usize)>,
    view: Option<(WallRequest, Drawing)>,
}

pub(super) fn stale(it: bool) -> &'static str {
    if it {
        "Riferimento modificato o non verificabile. Ricontrolla la richiesta."
    } else {
        "Bezug geändert oder nicht prüfbar. Anfrage erneut prüfen."
    }
}

impl Review {
    fn new(ticket: &Inquiry) -> Box<Self> {
        Box::new(Self {
            ticket: ticket.clone(),
            edge: None,
            stamp: None,
            view: None,
        })
    }

    fn refresh(&mut self, p: &mut Plan) {
        let stamp = (p.revision.epoch(), p.book.index());
        if self.stamp == Some(stamp) {
            return;
        }
        self.stamp = Some(stamp);
        self.view = None;
        self.edge = None;
        let Some(q) = self.ticket.wall_request(&p.doc, &p.book) else {
            return;
        };
        self.edge = q.adjacent_edge(&p.doc,&p.book);
        let extent = q.normal * (1.5 + q.depth);
        let (a, b) = (q.center - extent, q.center + extent);
        let cache = &mut p.section.prepared;
        let profile = match &p.book.house {
            Some(h) => cache.profile(&p.doc, h, p.book.index(), a, b),
            None => crate::schnitt::berechne(&p.doc, a, b),
        };
        let drawing = schnittbild::working(&p.doc, &p.book, &profile, None, true, Some(cache));
        // Keine Markierung, wenn das Schnittbild die Wand hier nicht trifft.
        let Some(&[x, ff, k]) = drawing.2.planes.get(q.floor) else {
            return;
        };
        let y = ff - k * q.z as f32;
        if k > 0.
            && drawing.2.targets.iter().any(|&(ix, kind, a, b)| {
                ix == q.floor
                    && kind == schnittbild::Pick::Item(q.wall)
                    && x >= a[0].min(b[0])
                    && x <= a[0].max(b[0])
                    && y >= a[1].min(b[1])
                    && y <= a[1].max(b[1])
            })
        {
            self.view = Some((q, Arc::new(drawing)));
        }
    }

    fn clearance_mm(&self) -> Option<f64> {
        let (q,_)=self.view.as_ref()?;
        Some(self.edge?.abs()*1000.-q.size[0]*0.5)
    }

    fn answer(&self, p: &Plan, ask: Ask, it: bool, local:bool) -> String {
        let Some((q, _)) = &self.view else {
            return stale(it).into();
        };
        let level = p.book.level_label(q.floor, usize::from(it), true);
        let wall = q.wall;
        let [w, h] = q.size;
        let z = q.z * 1000.;
        let station = q.station * 1000.;
        let body = match (it,ask) {
            (_,Ask::Clearance)=>match (it,self.clearance_mm()) {
                (true,Some(mm))=>format!("Distanza laterale tra il bordo della richiesta, margini inclusi, e l’architrave più vicino pari a {mm:.0} millimetri. Nessun taglio autorizzato."),
                (false,Some(mm))=>format!("Vom Rand der Anfrage einschließlich Reserve bis zum nächsten Sturz bleiben seitlich {mm:.0} Millimeter. Kein Ausschnitt freigegeben."),
                (true,None)=>"Nessun architrave misurabile a questa quota. Nessun taglio autorizzato.".into(),
                (false,None)=>"Auf dieser Höhe ist kein seitlicher Sturzabstand messbar. Kein Ausschnitt freigegeben.".into(),
            },
            (true,Ask::Position) => format!("Centro a {station:.0} millimetri dall'inizio della parete e {z:.0} dal pavimento finito."),
            (false,Ask::Position) => format!("Mitte {station:.0} Millimeter ab Wandanfang und {z:.0} über Fertigfußboden."),
            (true,Ask::Status) => "Richiesta aperta. Nessuna autorizzazione, nessun taglio.".into(),
            (false,Ask::Status) => "Anfrage offen. Keine Freigabe und kein Ausschnitt.".into(),
            (true,_) => format!("{w:.0} per {h:.0} millimetri inclusi i margini. Richiesta aperta."),
            (false,_) => format!("{w:.0} mal {h:.0} Millimeter einschließlich Reserve. Anfrage offen."),
        };
        if !local {return body;}
        if it {
            format!("{level}, parete {wall}. {body}")
        } else {
            format!("{level}, Wand {wall}. {body}")
        }
    }
}

impl Plan {
    pub(super) fn review_command(&mut self) -> bool {
        let t = &mut self.live.talk;
        if t.job.is_some() || t.route.is_some() {
            return false;
        }
        let Some(ask) = t.queue.front().and_then(|s| Ask::parse(s)) else {
            return false;
        };
        let line = t.queue.pop_front().unwrap();
        let it = t.italian;
        let mut review = t.review.take();
        let list = self.book.network.requests();
        let reply: String = if ask == Ask::Close {
            review = None;
            if it {
                "Vista chiusa."
            } else {
                "Ansicht geschlossen."
            }
            .into()
        } else if list.is_empty() {
            review = None;
            if it {
                "Nessuna richiesta di foro."
            } else {
                "Keine Durchbruchsanfrage vorhanden."
            }
            .into()
        } else {
            let at = review
                .as_ref()
                .and_then(|v| list.iter().position(|q| *q == v.ticket));
            let index = match (at, ask) {
                (Some(i), Ask::Next) => Some((i + 1) % list.len()),
                (Some(i), Ask::Previous) => Some((i + list.len() - 1) % list.len()),
                (None, Ask::Show | Ask::Next | Ask::Previous) => Some(0),
                (None, _) if review.is_none() && list.len() == 1 => Some(0),
                _ => None,
            };
            if let Some(i) = index {
                review = Some(Review::new(&list[i]));
            }
            if let Some(v) = &mut review {
                if !list.contains(&v.ticket) {
                    stale(it).into()
                } else {
                    v.refresh(self);
                    v.answer(self, ask, it,true)
                }
            } else if it {
                "Più richieste. Di' Mostrami il foro per sfogliarle.".into()
            } else {
                "Mehrere Anfragen. Mit „Durchbrüche anzeigen“ kannst du sie durchgehen.".into()
            }
        };
        // Keine Geschossnamen oder Objektkennungen an die Sprachsitzung senden.
        let spoken=if line.requested() {
            Some(if let Some(v)=review.as_ref().filter(|v|self.book.network.requests().contains(&v.ticket)){
                v.answer(self,ask,it,false)
            }else{reply.clone()})
        }else{None};
        let t = &mut self.live.talk;
        t.review = review;
        t.note(format!("{line} → {reply}"));
        if let Some(text)=spoken {line.report(Befund(text));}
        t.route_reply = Some(reply.clone());
        if t.auto_speak && self.live.mic.is_some() {
            if t.answers_due.len() >= 4 {
                t.answers_due.pop_front();
            }
            t.answers_due.push_back(reply);
        }
        true
    }
}
