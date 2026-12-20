//! Kurze Fragen zum Modell bleiben lokal. Sie ändern weder die aktuelle
//! Zeichenauswahl noch die Bindung eines laufenden Agentenauftrags.
use super::*;

#[derive(Clone, Copy)]
enum Measure {
    Layers,
    NetArea,
    Thickness,
    Length,
    Height,
    Width,
    Bearing,
    Contact(bool),
    Ground,
    Requests,
}

#[derive(Clone, Copy)]
pub(super) struct Question(Kind, Measure);

impl Plan {
    pub(crate) fn selected_material_report(&self,line:&str,item:&Item)->Option<R<String>>{
        let q=Question::parse(line)?;
        if !matches!(q.1,Measure::Layers){return None}
        Some(q.answer(self,item,self.book.index(),false))
    }
}

impl Question {
    pub(super) fn parse(line: &str) -> Option<Self> {
        Self::recognize(line, false)
    }

    pub(super) fn spoken(line: &str) -> Option<Self> {
        Self::recognize(line, true)
    }

    fn recognize(line: &str, speech: bool) -> Option<Self> {
        use Kind::{Door, Wall, Window};
        use Measure::*;
        let line = line.to_lowercase();
        let words = line
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let short = words
            .strip_prefix("sag mir bitte ")
            .or_else(|| words.strip_prefix("sag mal "))
            .or_else(|| words.strip_prefix("dimmi "))
            .or_else(|| words.strip_prefix("per favore "))
            .unwrap_or(&words);
        let (kind, measure) = match short {
            "welche baustoffe hat diese wand"
            | "welche mengen hat diese wand"
            | "wie viel material brauche ich für diese wand"
            | "wie viel ziegel und putz brauche ich für diese wand"
            | "quali materiali ha questa parete"
            | "quanto materiale serve per questa parete"
            | "quanto laterizio e intonaco serve per questa parete" => (Wall,Layers),
            // Bei GPT-Live beobachteter Hörfehler. Nur für diese vollständige
            // Messfrage zulassen. Keine Ersetzung in freien Arbeitsaufträgen.
            "wie groß ist die netzfläche dieser wand" if speech => (Wall, NetArea),
            "wie groß ist die nettofläche dieser wand"
            | "wie groß ist die netto fläche dieser wand"
            | "wie groß sind die nettoflächen dieser wand"
            | "wie groß ist die nettofläche von dieser wand"
            | "welche nettofläche hat diese wand"
            | "wie viele quadratmeter hat diese wand netto"
            | "qual è la superficie netta di questa parete"
            | "quanta superficie netta ha questa parete"
            | "quanti metri quadrati netti ha questa parete" => (Wall, NetArea),
            "wie dick ist diese wand"
            | "wie dick ist die wand hier"
            | "wie stark ist diese wand"
            | "quanto è spessa questa parete"
            | "che spessore ha questa parete" => (Wall, Thickness),
            "wie lang ist diese wand"
            | "wie lang ist die wand hier"
            | "wie lang ist dieser wand"
            | "quanto è lunga questa parete" => (Wall, Length),
            "wie hoch ist diese wand" | "quanto è alta questa parete" => (Wall, Height),
            "welche durchbrüche hat diese wand" | "gibt es für diese wand eine durchbruchsanfrage"
            | "quali fori sono previsti in questa parete"
            | "ci sono fori in questa parete" => (Wall, Requests),
            "reicht diese wand bis zur decke" | "wie ist der deckenanschluss dieser wand"
            | "questa parete arriva al solaio" => (Wall, Contact(true)),
            "wie liegt diese wand auf" | "wie groß ist die aufstandsfläche dieser wand"
            | "come appoggia questa parete" => (Wall, Contact(false)),
            "ist diese wand tragend"
            | "ist diese wand als tragend geplant"
            | "questa parete è portante"
            | "è portante questa parete" => (Wall, Bearing),
            "wie breit ist diese tür" | "quanto è larga questa porta" => (Door, Width),
            "wie hoch ist diese tür" | "quanto è alta questa porta" => (Door, Height),
            "wie breit ist dieses fenster" | "quanto è larga questa finestra" => (Window, Width),
            "wie hoch ist dieses fenster" | "quanto è alta questa finestra" => (Window, Height),
            "wie hoch liegt diese tür über dem gelände" | "wie hoch ist die schwelle dieser tür über dem gelände"
            | "quanto è alta questa porta rispetto al terreno" => (Door, Ground),
            "wie hoch liegt dieses fenster über dem gelände" | "wie hoch ist die brüstung über dem gelände bei diesem fenster"
            | "quanto è alta questa finestra rispetto al terreno" => (Window, Ground),
            _ => return None,
        };
        Some(Self(kind, measure))
    }

    fn answer(self, plan: &Plan, item: &Item, floor: usize, compact: bool) -> R<String> {
        use Measure::*;
        let it = plan.live.talk.italian;
        let id = item.id;
        if item.kind != self.0
            || plan.book.level(id) != floor
            || !plan.book.plan(&plan.doc, id).items.contains(item)
        {
            return Err(if it {
                "Oggetto cambiato o non corrispondente. Indicalo di nuovo."
            } else {
                "Bauteil geändert oder unpassend. Bitte erneut zeigen."
            }
            .into());
        }
        let name = match (item.kind, it) {
            (Kind::Wall, false) => "Wand",
            (Kind::Wall, true) => "Parete",
            (Kind::Door, false) => "Türöffnung",
            (Kind::Door, true) => "Vano porta",
            (Kind::Window, false) => "Fensteröffnung",
            (Kind::Window, true) => "Vano finestra",
            _ => unreachable!(),
        };
        let title = if compact { name.to_owned() } else { format!(
            "{name} {id} · {}",
            plan.book.level_label(floor, usize::from(it), true)
        ) };
        let (de, ita, metres) = match self.1 {
            Layers => return plan.layer_report(item,it).map(|s|format!("{title}. {s}")),
            NetArea => {
                let doc = plan.book.plan(&plan.doc, id);
                let shape = crate::schichten::wandform::Profil::lesen(doc, &plan.book, item)
                    .ok_or_else(|| wandform::unavailable(it))?;
                return Ok(format!("{title}. {}", wandform::answer(shape.net, it)));
            }
            Thickness => ("Dicke", "Spessore", item.thick),
            Requests => {
                let mut requests = plan.book.network.requests().iter()
                    .filter(|q| q.concerns_wall(&plan.book,id));
                let Some(ticket) = requests.next() else {
                    return Ok(if it {format!("{title}. Nessuna richiesta di foro.")}
                        else {format!("{title}. Keine Durchbruchsanfrage.")});
                };
                let n = 1 + requests.count();
                if n > 1 {
                    return Ok(if it {format!("{title}. {n} richieste da verificare.")}
                        else {format!("{title}. {n} Anfragen zur Prüfung.")});
                }
                let Some(q) = ticket.wall_request(&plan.doc,&plan.book) else {
                    return Ok(format!("{title}. {}",super::durchbruch::stale(it)));
                };
                let [w,h] = q.size;
                return Ok(if it {format!("{title}. Richiesta aperta, {w:.0} per {h:.0} millimetri inclusi i margini.")}
                    else {format!("{title}. Offene Anfrage, {w:.0} mal {h:.0} Millimeter einschließlich Reserve.")});
            }
            Height => ("Höhe", "Altezza", item.height),
            Ground => {
                let doc = plan.book.plan(&plan.doc, id);
                let z = plan.book.house.as_ref().map_or(0., |h| h.z(floor));
                let [low, high] = plan.book.site.opening_gap(doc, item, z).ok_or(if it {
                    "Verifica il perimetro esterno e le quote del terreno esistente."
                } else {
                    "Außenkontur und Höhen des Bestandsgeländes prüfen."
                })?;
                let (lo, hi) = ((low*1000.).round() as i64,(high*1000.).round() as i64);
                let edge = match (it, item.kind == Kind::Door) {
                    (false,true) => "Schwelle",
                    (false,false) => "Fensterunterkante",
                    (true,true) => "Soglia",
                    (true,false) => "Bordo inferiore",
                };
                let value = match (it, lo >= 0, hi <= 0) {
                    (false,true,_) => format!("{lo} bis {hi} Millimeter über dem Bestandsgelände"),
                    (false,false,true) => format!("{} bis {} Millimeter unter dem Bestandsgelände",-hi,-lo),
                    (false,false,false) => format!("{} Millimeter unter bis {hi} Millimeter über dem Bestandsgelände",-lo),
                    (true,true,_) => format!("da {lo} a {hi} millimetri sopra il terreno esistente"),
                    (true,false,true) => format!("da {} a {} millimetri sotto il terreno esistente",-hi,-lo),
                    (true,false,false) => format!("da {} millimetri sotto a {hi} millimetri sopra il terreno esistente",-lo),
                };
                let side = if it {"al filo esterno"} else {"an der Außenkante"};
                return Ok(format!("{title}. {edge} {side} {value}."));
            }
            Width => ("Breite", "Larghezza", item.a.dist(item.b)),
            Length => ("Achslänge", "Lunghezza asse", item.a.dist(item.b)),
            Contact(top) => {
                let core = crate::platte::boden::auflage::Auflage::lesen(&plan.doc, &plan.book, item)
                    .ok_or(if it {"Nucleo o solaio da verificare."} else {"Wandkern oder Platte ungeklärt."})?;
                let status = if it {"Portata non verificata."} else {"Tragfähigkeit ungeprüft."};
                return Ok(format!("{title}. {} {status}",core.antwort(top,it)));
            }
            Bearing => {
                let marked =
                    plan.book.feet.get(&id) == Some(&crate::platte::boden::Foot::Tragabsicht);
                let result = match (it, marked) {
                    (false, true) => "Tragend geplant. Tragfähigkeit ungeprüft.",
                    (false, false) => "Keine Tragabsicht eingetragen. Tragfähigkeit ungeklärt.",
                    (true, true) => "Prevista come portante. Portata non verificata.",
                    (true, false) => "Funzione portante non indicata. Portata da verificare.",
                };
                return Ok(format!("{title}. {result}"));
            }
        };
        let mm = metres * 1000.;
        Ok(if it {
            format!("{title}. {ita} {mm:.0} millimetri.")
        } else {
            format!("{title}. {de} {mm:.0} Millimeter.")
        })
    }

    pub(super) fn respond(self, p: &mut Plan, line: Auftrag, sample: R<(Item, usize)>) {
        let spoken = if line.requested() {
            sample.as_ref().ok().and_then(|(item,ix)|self.answer(p,item,*ix,true).ok())
        } else { None };
        let reply = sample
            .and_then(|(item, ix)| self.answer(p, &item, ix,false))
            .unwrap_or_else(|e| e);
        let t = &mut p.live.talk;
        t.note(format!("{line} → {reply}"));
        if line.requested() {
            line.report(spoken.map(Befund).unwrap_or_else(||Befund::status(t.italian,
                "Keine eindeutige Messung. Bitte erneut zeigen.",
                "Misura non disponibile. Indica di nuovo l’oggetto.")));
        }
        if t.auto_speak && p.live.mic.is_some() {
            if t.answers_due.len() >= 4 {
                t.answers_due.pop_front();
            }
            t.answers_due.push_back(reply);
        }
    }
}
