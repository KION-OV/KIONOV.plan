//! Eine Trennwand über zwei verknüpfte Raumstempel adressieren.
//! Raumnamen, Raumschlüssel und die Grundrisssuche bleiben in CAD.
use super::*;
#[cfg(test)]
mod tests;
mod versatz;

pub(super) const EXAMPLE: &str = "Mach aus der Wand zwischen Küche und Wohnen im EG eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und prüfe den Anschluss an die Decke";
pub(super) const EXAMPLE_IT: &str = "Trasforma la parete tra cucina e soggiorno al piano terra in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm e verifica il raccordo della parete";

pub(super) fn with_route(it: bool) -> String {
    if it {
        format!("{EXAMPLE_IT}, poi sposta la linea accanto all’architrave")
    } else {
        format!("{EXAMPLE}, dann verlege die Leitung neben den Sturz")
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Pair {
    pub(super) original: String,
    pub(super) kitchen: Option<Box<kueche::Target>>,
    rooms: [String; 2],
    floor: usize,
    pub(super) wall: u32,
    identity: String,
}

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub(super) fn mentions_pair(line: &str) -> bool {
    let line = norm(line);
    line.contains("wand zwischen ")
        || line.contains("parete tra ")
        || line.contains("parete fra ")
        || line.contains("mauer zwischen ")
        || line.contains("muro tra ")
        || line.contains("muro fra ")
}

fn name(s: &str) -> String {
    let s = norm(s);
    let s = ["der ", "dem ", "die ", "das ", "la ", "il ", "lo "]
        .into_iter()
        .find_map(|p| s.strip_prefix(p))
        .unwrap_or(&s);
    match s {
        "kueche" | "cucina" => "küche",
        "wohnzimmer" | "wohnraum" | "soggiorno" => "wohnen",
        "badezimmer" | "bagno" => "bad",
        "schlafzimmer" | "camera da letto" => "schlafen",
        "corridoio" => "flur",
        "ufficio" => "büro",
        "sala da pranzo" => "essen",
        _ => s,
    }
    .into()
}

struct Address {
    names: [String; 2],
    ground: bool,
    action: String,
}

fn parse(line: &str, it: bool) -> R<Address> {
    let help = if it {
        "Indica due locali, per esempio «Parete tra cucina e soggiorno al piano terra»."
    } else {
        "Zwei Räume nennen, etwa „Wand zwischen Küche und Wohnen im EG“."
    };
    let text = norm(line.trim().trim_end_matches(['.', '!'])).replace("parete fra ", "parete tra ");
    let text = text
        .strip_prefix("bitte ")
        .or_else(|| text.strip_prefix("per favore "))
        .unwrap_or(&text);
    let (pair, action) = if let Some(part) = text.strip_prefix("mach aus der wand zwischen ") {
        let (pair, action) = part.split_once(" eine ").ok_or(help)?;
        (pair, action)
    } else if let Some(part) = text.strip_prefix("trasforma la parete tra ") {
        let (pair, action) = part.split_once(" in una ").ok_or(help)?;
        (pair, action)
    } else if let Some(part) = text.strip_prefix("prüfe die wand zwischen ") {
        (part, "Wandanschluss prüfen")
    } else if let Some(part) = text.strip_prefix("verifica la parete tra ") {
        (part, "Verifica i raccordi della parete")
    } else {
        let part = [
            "wand zwischen ",
            "die wand zwischen ",
            "parete tra ",
            "la parete tra ",
        ]
        .into_iter()
        .find_map(|prefix| text.strip_prefix(prefix))
        .ok_or(help)?;
        part.split_once([';', ':', ',']).unwrap_or((part, ""))
    };
    let pair = pair.trim().trim_end_matches(',');
    let ground = [" im erdgeschoss", " im eg", " al piano terra"]
        .into_iter()
        .find_map(|p| pair.strip_suffix(p));
    let pair = ground.unwrap_or(pair).trim_end_matches(',');
    let (a, b) = pair
        .split_once(" und ")
        .or_else(|| pair.split_once(" e "))
        .ok_or(help)?;
    let names = [name(a), name(b)];
    if names[0] == names[1]
        || names.iter().any(|s| s.is_empty() || s.len() > 192)
        || action.contains('?')
        || mentions_pair(action)
    {
        return Err(help.into());
    }
    Ok(Address {
        names,
        ground: ground.is_some(),
        action: action.trim().to_owned(),
    })
}

// Mindestens eine Achse muss für beide Räume die ganze Grenze dieser
// Wand bilden, in entgegengesetzter Richtung. Gemeinsame Wandnummern
// allein reichen bei durchgehenden Flur- und Außenwänden nicht.
fn side(room: &crate::raeume::Raum, w: &Item) -> Option<bool> {
    if room.waende.binary_search(&w.id).is_err() {
        return None;
    }
    room.achsen
        .iter()
        .zip(room.achsen.iter().cycle().skip(1))
        .find_map(|(&a, &b)| {
            if a.dist(w.a) < 1e-6 && b.dist(w.b) < 1e-6 {
                Some(true)
            } else if a.dist(w.b) < 1e-6 && b.dist(w.a) < 1e-6 {
                Some(false)
            } else {
                None
            }
        })
}

impl Pair {
    pub(super) fn resolve(p: &Plan, line: &str) -> R<(Self, String)> {
        let it = p.live.talk.italian;
        let address = parse(line, it)?;
        let b = &p.book;
        let ground = b.house.as_ref().map_or(0, |h| h.datum.ground);
        let ambiguous = if it {
            "Locali mancanti o ambigui. Verifica i nomi e il piano."
        } else {
            "Raum fehlt oder ist mehrdeutig. Raumnamen und Geschoss prüfen."
        };
        let mut floors = std::collections::BTreeMap::<usize, [Vec<&str>; 2]>::new();
        for (ix, key, info) in b.rooms.linked_labels() {
            if address.ground && ix != ground {
                continue;
            }
            let n = name(&info.name);
            let number = norm(&info.number);
            for (j, wanted) in address.names.iter().enumerate() {
                if *wanted == n || *wanted == number {
                    floors.entry(ix).or_default()[j].push(key);
                }
            }
        }
        let mut found = floors
            .into_iter()
            .filter(|(_, r)| !r[0].is_empty() && !r[1].is_empty());
        let Some((floor, ids)) = found.next() else {
            return Err(ambiguous.into());
        };
        if found.next().is_some() || ids.iter().any(|r| r.len() != 1) || ids[0][0] == ids[1][0] {
            return Err(ambiguous.into());
        }
        let doc = b.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, floor));
        let rooms = crate::raeume::erkennen(doc);
        let stamps = crate::raumdaten::stamps(b, floor, &rooms);
        let by_key = |key: &str| {
            stamps
                .iter()
                .position(|s| s.custom && s.key == key)
                .map(|i| &rooms[i])
                .ok_or(ambiguous)
        };
        let (a, c) = (by_key(ids[0][0])?, by_key(ids[1][0])?);
        let mut walls = doc.items.iter().filter(|w| {
            w.kind == Kind::Wall
                && matches!(
            (side(a,w),side(c,w)),(Some(left),Some(right)) if left!=right)
        });
        let no_wall = if it {
            "Serve un'unica parete intera tra i locali. Controlla il tratto in pianta."
        } else {
            "Keine eindeutige ganze Trennwand. Gemeinsamen Wandabschnitt im Grundriss prüfen."
        };
        let wall = walls.next().ok_or(no_wall)?.id;
        if walls.next().is_some() {
            return Err(no_wall.into());
        }
        let (action, kitchen) = split_kitchen(p, &address.action, floor, it)?;
        Ok((
            Self {
                original: line.into(),
                kitchen,
                floor,
                rooms: ids.map(|keys| keys[0].to_owned()),
                wall,
                identity: b.identity.part("item", wall),
            },
            action,
        ))
    }

    pub(super) fn validate(&self, p: &Plan) -> R<()> {
        if Self::resolve(p, &self.original)?.0 != *self
            || p.live.target.as_ref().map(|t| t.base.wall) != Some(self.wall)
        {
            return Err(if p.live.talk.italian {
                "Riferimento ai locali cambiato. Verifica la parete."
            } else {
                "Raumbezug geändert. Trennwand erneut prüfen."
            }
            .into());
        }
        Ok(())
    }
}

// Die Modulaufgabe bleibt im lokalen Katalog. Nur der bereits geprüfte
// Wandteil darf das Modell erreichen. Kein stilles Abschneiden bei Fehlern.
fn split_kitchen(
    p: &Plan,
    action: &str,
    floor: usize,
    it: bool,
) -> R<(String, Option<Box<kueche::Target>>)> {
    if !action
        .split(|c: char| !c.is_alphabetic())
        .any(|w| matches!(w, "modul" | "modulo" | "küche" | "cucina"))
    {
        return Ok((action.into(), None));
    }
    let error = if it {
        "Prima parete e linea, poi cucina con piano e modulo."
    } else {
        "Zuerst Wand und Leitung, danach Küche mit Geschoss und Modul."
    };
    for sep in [
        " und danach ",
        " und dann ",
        " danach ",
        " dann ",
        " e poi ",
        " poi ",
        " quindi ",
        "; ",
        ". ",
    ] {
        for (i, _) in action.match_indices(sep) {
            let tail = &action[i + sep.len()..];
            if !["küche ", "in der küche ", "cucina ", "nella cucina "]
                .iter()
                .any(|key| tail.starts_with(key))
            {
                continue;
            }
            let wall = action[..i].trim_end_matches([',', ';', '.', ' ']);
            if folge::assembly(wall, it)?.is_none() {
                return Err(error.into());
            }
            return Ok((wall.into(), Some(p.kitchen_after_route(tail, floor, it)?)));
        }
    }
    Err(error.into())
}

impl Plan {
    pub(crate) fn kitchen_wall_case(&mut self) -> R<()> {
        self.room_design_case()?;
        self.setup_kitchen_wall(None)
    }

    pub(crate) fn setup_kitchen_wall(&mut self,room:Option<&str>)->R<()>{
        self.book.rooms.kitchen_finishes(self.book.index());
        if let Some(key)=room{self.furnish_kitchen(key)?;}else{self.furnish_floor(false)?;}
        let id = Pair::resolve(self, EXAMPLE)?.0.wall;
        let mut construction = self.book.clone();
        let spec = crate::detail::Spec::kitchen_partition();
        spec.range()?;
        let width = self.doc.items.iter().find(|w| w.id == id).ok_or("Küchenwand fehlt.")?.thick;
        if (width - f64::from(spec.total()) / 1000.).abs() > 1e-6 {
            return Err("Beispielaufbau und Wandstärke stimmen nicht überein.".into());
        }
        construction.walls.insert(id, spec);
        crate::platte::boden::set(&self.doc, &mut construction, id, Some(crate::platte::boden::Foot::Rohdecke))?;
        self.try_commit_all(self.doc.clone(), construction, false)?;
        crate::netze::sample_wall_socket(self, id, true)?;
        self.align_kitchen(id)?;
        self.sample_sink(id)?;
        let wall = self.doc.items.iter().find(|w| w.id == id).ok_or("Küchenwand fehlt.")?.clone();
        self.section_at(&wall);
        self.select(None);
        self.live.input =
            "Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.".into();
        Ok(())
    }

    pub(crate) fn cabinet_case(&mut self,it:bool)->R<()>{
        self.coordinated_design_case(it)?;
        self.furnish_floor(it)?;
        self.live.input=if it{
            "Armadio al piano terra camera uno, colonna due con quattro ripiani e tre cassetti in basso, blocco 40 % e cerniera a sinistra."
        }else{
            "Schrank im EG Schlafen eins, Spalte zwei mit vier Regalböden und drei Schubladen unten, Blockhöhe 40 % und Anschlag links."
        }.into();
        Ok(())
    }
    pub(crate) fn furnished_sequence(&mut self, it: bool) -> R<()> {
        self.coordinated_design_case(it)?;
        self.furnish_floor(it)?;
        self.live.input.push_str(if it {
            ", poi cucina al piano terra modulo tre con quattro cassetti in legno e profondità cassetti 45 cm e frontale U702 e telaio WISA Birch Premium 15 mm e fondo Garnica Efficiency Poplar 8 mm"
        }else{
            ", danach Küche im EG Modul drei mit vier Holzschubkästen und Kastentiefe 45 cm und Front U702 und Rahmen WISA-Birch Premium 15 mm und Boden Garnica Efficiency Poplar 8 mm"
        });
        Ok(())
    }
    /// Synthetische Leitungsquerung am Rand des geplanten Türsturzes.
    fn add_design_crossing(&mut self, offset: f64, it: bool) -> R<()> {
        self.room_design_case()?;
        if it {
            self.live.talk.italian = true;
            self.live.talk.log.clear();
            self.live.talk.use_local();
        }
        let pair = Pair::resolve(self, EXAMPLE)?.0;
        let wall = self
            .doc
            .items
            .iter()
            .find(|i| i.id == pair.wall)
            .ok_or("Trennwand fehlt.")?;
        let u = (wall.b - wall.a) * (1. / wall.a.dist(wall.b));
        let across = Pt::new(-u.y, u.x) * 0.7;
        let at = (wall.a + wall.b) * 0.5 + u * offset;
        crate::netze::sample_crossing(&mut self.book, pair.floor, at - across, at + across, 2.2)?;
        Ok(())
    }

    pub(crate) fn coordinated_design_case(&mut self, it: bool) -> R<()> {
        self.add_design_crossing(0.55, it)?;
        self.live.input = with_route(it);
        Ok(())
    }

    pub(crate) fn lintel_case(&mut self, c: &Context) -> R<()> {
        self.add_design_crossing(0.655, false)?;
        self.live.talk.submit(std::mem::take(&mut self.live.input));
        self.tick_talk(c)?;
        self.live.input = "Mach die Tür zehn Zentimeter breiter".into();
        Ok(())
    }

    pub(super) fn prepare_named_wall(&mut self) -> R<bool> {
        let t = &self.live.talk;
        if t.general || t.job.is_some() || t.route.is_some() {
            return Ok(false);
        }
        let Some(order) = t.queue.front() else {
            return Ok(false);
        };
        if let Some(pair) = &order.pair {
            pair.validate(self)?;
            return Ok(false);
        }
        if !mentions_pair(order) {
            return Ok(false);
        }
        if versatz::matches_order(order) {
            let line = order.text.clone();
            let result = versatz::run(self, &line);
            self.live.talk.clear_dialog();
            self.live.target = None;
            match result {
                Ok((id, report)) => {
                    self.live.target = Target::read(self, id).ok();
                    self.live.talk.note(format!("{line} → {report}"));
                    self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                    return Ok(true);
                }
                Err(e) => {
                    self.live.talk.hold();
                    return Err(e);
                }
            }
        }
        let it = t.italian;
        let resolve = || -> R<_> {
            if t.slab.is_some() {
                return Err(if it {
                    "Chiudi prima la modifica del solaio."
                } else {
                    "Zuerst die Plattenbearbeitung beenden."
                }
                .into());
            }
            let (pair, action) = Pair::resolve(self, order)?;
            if let Some(k) = &pair.kitchen {
                k.preflight()?;
            }
            let target = Target::read(self, pair.wall)?;
            Ok((pair, action, target))
        };
        let (pair, action, target) = match resolve() {
            Ok(v) => v,
            Err(e) => {
                // Nachfolgeaufträge dürfen nicht die zuvor gebundene Wand treffen.
                self.live.target = None;
                self.live.talk.clear_dialog();
                self.live.talk.hold();
                return Err(e);
            }
        };
        let floor = self.book.level_label(pair.floor, usize::from(it), true);
        let t = &mut self.live.talk;
        t.clear_dialog();
        let label = if it { "Parete" } else { "Wand" };
        t.note(format!(
            "{} → {floor} · {label} #{}",
            pair.original, pair.wall
        ));
        self.live.target = Some(target);
        if action.is_empty() {
            t.queue.pop_front().unwrap().report(Befund::status(
                it,
                "Gemeinsame Trennwand ausgewählt.",
                "Parete divisoria selezionata.",
            ));
            return Ok(true);
        }
        let front = t.queue.front_mut().unwrap();
        front.text = action;
        front.pair = Some(Box::new(pair));
        Ok(false)
    }
}
