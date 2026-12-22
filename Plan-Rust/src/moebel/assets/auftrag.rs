//! Gebundenes Möbel oder einzelne Spalte. Adresse und Projekt bleiben lokal.
use super::*;
use serde_json::json;
use std::collections::VecDeque;
#[cfg(test)]
mod bewegungstests;
#[cfg(test)]
mod breitentests;
mod eigenschaften;
mod einzel;
#[cfg(test)]
mod einzeltests;
mod mitfuehren;
mod plattenauftrag;
pub(crate) use mitfuehren::update_shifts;
#[cfg(test)]
mod spaltentests;
mod sprache;
mod stellplatz;
mod zeigen;
pub(crate) use sprache::fast_command;
pub(crate) use zeigen::{pointed, Pick, Trail};
type R<T> = Result<T, String>;
#[derive(Default)]
pub(in crate::moebel) struct Memory {
    focus: Option<Target>,
    editor: Option<Box<eigenschaften::Editor>>,
    undo: VecDeque<(Target, Piece, u64)>,
}
#[derive(Clone)]
pub(crate) struct Target {
    piece: Piece,
    column: usize,
    room: String,
    instruction: String,
    pub it: bool,
}
#[derive(Debug, PartialEq, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    reihe: Option<reihen::Edit>,
    rueckwand: Option<rueckwand::Request>,
    werkstattkopie: Option<bool>,
    nur_vorbereiten: Option<bool>,
    offene_traeger: Option<String>,
    korpus_traeger: Option<String>,
    sichtkante_mm: Option<u8>,
    platten_mm: Option<Boards>,
    stellplatz: Option<[i32; 3]>,
    schublade_nr: Option<u8>,
    wie_spalte: Option<bool>,
    ruecksprung_mm: Option<[u16; 2]>,
    anordnung: Option<BayLayout>,
    lichte_mm: Option<u16>,
    breite_auto: Option<bool>,
    boeden: Option<u8>,
    schubladen: Option<u8>,
    block_oben: Option<bool>,
    block_prozent: Option<u16>,
    front: Option<String>,
    griff_prozent: Option<u16>,
    griffform: Option<Grip>,
    griff_x: Option<u16>,
    winkel_grad: Option<u16>,
    auszug_prozent: Option<u16>,
    boden_mm: Option<[u16; 2]>,
    fuge_mm: Option<[u16; 2]>,
    boden_von_oben_mm: Option<[u16; 2]>,
    fuge_von_oben_mm: Option<[u16; 2]>,
}
pub(crate) enum Task {
    Done(R<String>),
    Agent(Box<Target>),
}
pub(crate) const RULES: &str = r#"Plane ausschließlich die ausdrücklich verlangten Änderungen. Ein JSON-Objekt, kein Markdown.
Nur bei art "reihe" ausschließlich {"reihe":{"teil":"schublade","nr":2,"aktion":"kopie_oben"}}. teil ist "schublade" für Schublade/cassetto oder "boden" für Regalboden/ripiano. nr ist die genannte Nummer. Darüber einfügen / inserisci sopra = "oben", darunter einfügen / inserisci sotto = "unten", darüber kopieren / copia sopra = "kopie_oben", darunter kopieren / copia sotto = "kopie_unten", entfernen / elimina = "entfernen". Bei Unklarheit {}.
Nur bei art "rueckwand" ausschließlich die Teilung der Rückwand / schienale. Für Garnica {"rueckwand":"garnica"}, für WISA {"rueckwand":"wisa"}, je Spalte {"rueckwand":"je_spalte"}, einteilig {"rueckwand":"einteilig"}, nach Spaltennummern z.B. {"rueckwand":{"nach":[1,2]}}. Bei Unklarheit {}.
Bei art "werkstatt" für "vorbereiten" oder "prepara" zusätzlich nur_vorbereiten true. Sonst nur_vorbereiten weglassen.
Nur bei expliziter Nennung "offene Träger" bzw. "supporti mancanti" zusätzlich offene_traeger "garnica" oder "wisa". Beispiel "Werkstattkopie mit offenen Trägern Garnica vorbereiten" ergibt {"werkstattkopie":true,"nur_vorbereiten":true,"offene_traeger":"garnica"}. Ein Korpus ist separat.
Bei art "spiegelung" gelten folgende zusätzliche Werte für anordnung. "spiegeln" oder "specchia" ergibt {"anordnung":"spiegeln"}, "ganzen schrank spiegeln" oder "specchia tutto l'armadio" ergibt {"anordnung":"schrank_spiegeln"}. Für eine gespiegelte Kopie (speculare) links/sinistra "spiegel_links", rechts/destra "spiegel_rechts". Nur zusätzlich ausdrücklich angeforderte Änderungen an der Kopie ergänzen. Anschläge und Griffe spiegelt das CAD selbst.
Nur bei art "werkstatt" immer werkstattkopie true, korpus_traeger nur bei expliziter Angabe für Korpus/scocca ("wisa" oder "garnica"), sichtkante_mm nur bei expliziten Sichtkanten/bordi a vista mit 1 mm. Beispiel {"werkstattkopie":true,"korpus_traeger":"garnica","sichtkante_mm":1}. Sonst Felder weglassen. Bei Unklarheit {}.
Nur bei art "platten" für das ganze Möbel ausschließlich {"platten_mm":{"case_mm":19,"front_mm":22,"back_mm":8,"shelf_mm":25}} mit den tatsächlich genannten Stärken in ganzen mm. Korpus/scocca = case_mm, Front/frontali = front_mm, Rückwand/schienale = back_mm, Regalböden/ripiani = shelf_mm. Nicht genannte Felder weglassen. Für ausdrücklich automatische Stärken {"platten_mm":{}}. Bei Unklarheit {}.
Nur bei art "stellplatz" ist die Antwort {"stellplatz":[rechts_mm,vorne_mm,im_uhrzeigersinn_grad]}. Ganze Zahlen, links/sinistra, hinten/indietro und gegen den Uhrzeigersinn/antiorario negativ. Nicht genannte Achsen 0. Bei Unklarheit {}. Keine weiteren Felder.
Sonst nur die gebundene Schrankspalte ändern, ohne stellplatz.
Bei art "einzelteil" nur die ausdrücklich genannten Felder ausgeben. Für Schublade N oder cassetto N ist schublade_nr=N ab 1 von unten, nie schubladen. Nur die angefragten Eigenschaften dieser einzelnen Front angeben, z.B. {"schublade_nr":2,"griffform":"knopf","auszug_prozent":70}. Bei "wie Spalte", "zurücksetzen", "ripristina" bzw. "come la colonna" nur schublade_nr und wie_spalte true. Bei Rücksprung oder arretramento eines Regalbodens nur {"ruecksprung_mm":[Nummer,Millimeter]}. Bei Unklarheit {}.
Bei ausdrücklich gewünschter Griffform zusätzlich griffform "waagrecht", "senkrecht", "knopf" oder "auto". Griffposition von links bzw. posizione maniglia da sinistra als griff_x 5 bis 95, bei automatischer Position 0. Die Griffhöhe griff_prozent bleibt dabei null, außer sie wird ebenfalls genannt. Die Griffform und die Griffposition ändern den Anschlag nicht.
{"anordnung":null,"lichte_mm":null,"breite_auto":null,"boeden":null,"schubladen":null,"block_oben":null,"block_prozent":null,"front":null,"griff_prozent":null,"winkel_grad":null,"auszug_prozent":null,"boden_mm":null,"fuge_mm":null,"boden_von_oben_mm":null,"fuge_von_oben_mm":null}
lichte_mm nur für eine ausdrücklich angegebene lichte Spaltenbreite (larghezza netta), ganze Millimeter. Bei automatischer Breite nur breite_auto true. Sonst beide null. Keine Maße aus der Vorlage wiederholen.
anordnung nur für die explizite Position der ganzen Spalte. Werte nach_links und nach_rechts zum Verschieben um eine Position, kopie_links oder kopie_rechts zum Duplizieren (duplica), leer_links oder leer_rechts zum Einfügen einer leeren Spalte, entfernen nur für "ganze spalte entfernen" oder "elimina colonna intera". Die Richtung setzt keinen Anschlag. Weitere ausdrücklich verlangte Parameter gelten für die Kopie oder eingefügte Spalte. Bei einer Kopie bleiben übernommene Werte null. Ohne Umordnung immer anordnung null.
winkel_grad nur für den ausdrücklich genannten Öffnungswinkel einer Drehtür in Grad, auszug_prozent nur für den ausdrücklich genannten Auszugsweg der Schubladen in Prozent der Korpustiefe. Beide 10 bis 90. Der Auszugsweg ändert weder Blockhöhe noch Schubladenzahl.
Nur bei ausdrücklichem Abstand von der Oberkante (von oben, dall'alto) stattdessen boden_von_oben_mm bzw. fuge_von_oben_mm als [Nummer ab 1 von unten, Abstand in mm von oben] verwenden. Dieser Bezug ändert nicht die Lage des Schubladenblocks.
boeden und schubladen sind absolute Anzahlen, einschließlich null Stück als Zahl 0. Bei einer relativen Anzahl anhand des aktuellen Zustands berechnen. block_oben true für oben/in alto, false für unten/in basso. block_prozent ist der Höhenanteil des Schubladenblocks. front ist links/sinistra als "links", rechts/destra als "rechts", offenes Regal als "offen" oder Kleiderstange als "stange". griff_prozent ist die relative Griffhöhe. boden_mm und fuge_mm sind [Nummer ab 1 von unten, ganzzahlige Höhe in mm ab Fach- bzw. Blockunterkante]. Keine impliziten Ergänzungen. Jedes nicht erwähnte Feld null. Bei Verneinung, Frage, unklarer Adresse, unpassendem Typ oder nicht vollständig unterstütztem Auftrag alle Felder null. Keine anderen Felder."#;

fn tr(it: bool, de: &'static str, ita: &'static str) -> &'static str {
    if it {
        ita
    } else {
        de
    }
}
fn error(it: bool) -> String {
    tr(
        it,
        "Teilung unklar oder außerhalb des Fachs. Schrank unverändert.",
        "Divisione ambigua o fuori misura. Mobile invariato.",
    )
    .into()
}
fn conflict(it: bool) -> String {
    tr(
        it,
        "Möbel oder Raum geändert. Bitte neu benennen.",
        "Mobile o locale modificato. Indica di nuovo il mobile.",
    )
    .into()
}
fn face(front: Front, it: bool) -> &'static str {
    if !it {
        return front.title();
    }
    match front {
        Front::Left => "cerniera a sinistra",
        Front::Right => "cerniera a destra",
        Front::Open => "aperto",
        Front::Drawers => "cassetti",
        Front::Rail => "appendiabiti",
    }
}
impl Bay {
    pub(super) fn counts(&self) -> (usize, usize) {
        if self.front == Front::Drawers {
            (0, self.rows())
        } else {
            (
                self.rows(),
                self.stack.as_ref().map_or(0, |s| s.stops.len() + 1),
            )
        }
    }
    fn describe(&self, it: bool) -> String {
        let (s, d) = self.counts();
        let mut line = format!(
            "{} · {s} {} · {d} {}",
            face(self.front, it),
            tr(it, "Regalböden", "ripiani"),
            tr(it, "Schubladen", "cassetti")
        );
        if let Some(b) = &self.stack {
            let side = if b.above {
                tr(it, "oben", "in alto")
            } else {
                tr(it, "unten", "in basso")
            };
            line += &format!(" {side} {} %", b.percent);
        }
        if self.doors() || d > 0 {
            line += &format!(" · {} {} %", tr(it, "Griff", "Maniglia"), self.handle);
            if let Some(style) = self.grip {
                line += &format!(" · {}", style.label(it));
            }
            if let Some(x) = self.grip_x {
                line += &format!(" · {x} % {}", tr(it, "von links", "da sinistra"));
            }
        }
        if self.doors() {
            line += &format!(" · {} {}°", tr(it, "Öffnungswinkel", "Angolo"), self.angle);
        }
        if d > 0 {
            line += &format!(" · {} {} %", tr(it, "Auszugsweg", "Estrazione"), self.pull);
        }
        if let Some(mm) = self.fixed_mm {
            line += &format!(
                " · {} {mm} mm",
                tr(it, "Lichte Breite fest", "Larghezza netta fissa")
            );
        }
        line += &self.individual_report(it);
        line
    }
    fn move_stop(
        stops: &mut [Stop],
        [index, mm]: [u16; 2],
        span: f64,
        top: bool,
        it: bool,
    ) -> R<String> {
        let Some(value) = index.checked_sub(1).and_then(|i| stops.get_mut(i as usize)) else {
            return Err(error(it));
        };
        if mm == 0 || mm as f64 >= span {
            return Err(error(it));
        }
        let z = value.z(span);
        let old = if top { span - z } else { z };
        *value = if top {
            Stop::Top { top_mm: mm }
        } else {
            Stop::Bottom { mm }
        };
        let edge = if top {
            tr(it, "von oben", "dall’alto")
        } else {
            tr(it, "von unten", "dal basso")
        };
        Ok(format!("{index} · {old:.0} → {mm} mm {edge}"))
    }
}
impl Change {
    // Bei freier Formulierung keine vom Modell zusätzlich erfundenen
    // Eigenschaften und keine konkurrierende Adresse übernehmen.
    fn supported_by(&self, text: &str) -> bool {
        if self.anordnung.is_some()
            || self.individual()
            || einzel::mentions(text)
            || self.griffform.is_some()
            || self.griff_x.is_some()
            || sprache::mentions_grip_layout(text)
            || BayLayout::mentioned(text)
            || self.lichte_mm.is_some()
            || self.breite_auto.is_some()
            || sprache::mentions_width(text)
        {
            return false;
        }
        let has = |terms: &[&str]| terms.iter().any(|w| text.contains(w));
        if has(&[
            "im eg",
            "im og",
            "geschoss",
            "piano terra",
            "primo piano",
            "anderen schrank",
            "altro armadio",
        ]) {
            return false;
        }
        let shelf = has(&["boden", "böden", "brett", "bretter", "ripian", "mensol"]);
        let drawer = has(&["schub", "auszüg", "casset", "lade"])
            || text.split_whitespace().any(|w| w == "auszug");
        let joint = has(&["fuge", "fuga", "giunto"]);
        let handle = has(&["griff", "manigli"]);
        // Ein neuer Bewegungsparameter muss auch bei freier Satzstellung
        // zusammen mit Maß und Einheit im Original stehen.
        if !sprache::motion_matches(text, self) {
            return false;
        }
        let amount = has(&["%", "prozent", "percento", "per cento"]);
        let direction = has(&[
            "oben", "unten", "ober", "unter", "alto", "basso", "sopra", "sotto",
        ]);
        let front = match self.front.as_deref() {
            Some("links") => has(&["links", "sinistr"]),
            Some("rechts") => has(&["rechts", "destr"]),
            Some("stange") => has(&["stange", "appendiabiti"]),
            Some("offen") => has(&["offen", "aperto", "aperta", "ohne tür", "senza anta"]),
            Some(_) => false,
            None => !has(&["anschlag", "cerniera", "kleiderstange", "appendiabiti"]),
        };
        front
            && (self.boeden.is_none() || shelf)
            && (self.boden_mm.is_none() || shelf)
            && (self.boden_von_oben_mm.is_none()
                || shelf && has(&["von oben", "dall'alto", "oberkante"]))
            && (self.fuge_von_oben_mm.is_none()
                || joint && has(&["von oben", "dall'alto", "oberkante"]))
            && (self.schubladen.is_none() || drawer)
            && (self.block_oben.is_none() || direction)
            && (self.griff_prozent.is_none() || handle && amount)
            && (self.block_prozent.is_none() || amount && (drawer || has(&["block", "blocco"])))
            && ((self.fuge_mm.is_some() || self.fuge_von_oben_mm.is_some()) == joint)
    }
    pub(crate) fn decode(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|_| "Ungültige Antwort zur Schrankspalte.".into())
    }
    fn edit(&self, b: &mut Bay, inside: (f64, f64, f64), it: bool) -> R<Vec<String>> {
        if self.individual() {
            return self.edit_part(b, it);
        }
        let (t, low, high) = inside;
        if *self == Self::default()
            || (self.boden_mm.is_some() && self.boden_von_oben_mm.is_some())
            || (self.fuge_mm.is_some() && self.fuge_von_oben_mm.is_some())
            || self.boeden.is_some_and(|n| n > 12)
            || self.schubladen.is_some_and(|n| n > 12)
        {
            return Err(error(it));
        }
        let (s, d) = b.counts();
        let shelves = self.boeden.map_or(s, usize::from);
        let drawers = self.schubladen.map_or(d, usize::from);
        if shelves < b.min_rows(false) || drawers < b.min_rows(true) {
            return Err(tr(
                it,
                "Zuerst die eigenen Werte der entfallenden Teile zurücksetzen.",
                "Prima ripristina i valori degli elementi da eliminare.",
            )
            .into());
        }
        let front = match self.front.as_deref() {
            Some("links") => Front::Left,
            Some("rechts") => Front::Right,
            Some("offen") => Front::Open,
            Some("stange") => Front::Rail,
            None if b.front == Front::Drawers && (shelves > 0 || drawers == 0) => Front::Open,
            None => b.front,
            _ => return Err(error(it)),
        };
        let old_drawers = if b.front == Front::Drawers {
            b.stops.clone()
        } else {
            b.stack
                .as_ref()
                .map(|s| s.stops.clone())
                .unwrap_or_default()
        };
        let was_drawers = b.front == Front::Drawers;
        b.front = front;
        if front == Front::Drawers {
            if self.block_oben.is_some() || self.block_prozent.is_some() {
                return Err(error(it));
            }
        } else {
            if was_drawers {
                b.stops.clear();
            }
            if drawers > 0 {
                let stack = b.stack.get_or_insert(Stack {
                    above: false,
                    percent: 35,
                    stops: old_drawers,
                });
                if let Some(v) = self.block_oben {
                    stack.above = v;
                }
                if let Some(v) = self.block_prozent {
                    stack.percent = v;
                }
            } else {
                if self.block_oben.is_some() || self.block_prozent.is_some() {
                    return Err(error(it));
                }
                b.stack = None;
            }
        }
        if self.griffform.is_some() || self.griff_x.is_some() {
            if !b.doors() && drawers == 0 {
                return Err(error(it));
            }
            if let Some(kind) = self.griffform {
                b.grip = (kind != Grip::Auto).then_some(kind);
            }
            if let Some(x) = self.griff_x {
                b.grip_x = match x {
                    0 => None,
                    5..=95 => Some(x),
                    _ => return Err(error(it)),
                };
            }
        }
        if let Some(value) = self.griff_prozent {
            if !b.doors() && drawers == 0 {
                return Err(error(it));
            }
            b.handle = value;
        }
        if let Some(v) = self.winkel_grad {
            if !b.doors() || !(10..=90).contains(&v) {
                return Err(error(it));
            }
            b.angle = v;
        }
        if let Some(v) = self.auszug_prozent {
            if drawers == 0
                || !(10..=90).contains(&v)
                || b.drawers.values().filter(|r| r.pull.is_some()).count() >= drawers
            {
                return Err(error(it));
            }
            b.pull = v;
        }
        let mut dimensions = vec![];
        match (self.lichte_mm, self.breite_auto) {
            (Some(mm @ 50..=12000), None) => b.fixed_mm = Some(mm),
            (None, Some(true)) => b.fixed_mm = None,
            (None, None) => (),
            _ => return Err(error(it)),
        }
        let ((lo, hi), block) = b.zones(low, high, t);
        let resize = |stops: &mut Vec<Stop>, count, span| {
            if stops.len() != count && !Stop::resize(stops, count, span) {
                Err(error(it))
            } else {
                Ok(())
            }
        };
        if front == Front::Drawers {
            resize(&mut b.stops, drawers - 1, hi - lo)?;
        } else {
            resize(&mut b.stops, shelves, hi - lo)?;
            if let (Some((a, z)), Some(stack)) = (block, b.stack.as_mut()) {
                resize(&mut stack.stops, drawers - 1, z - a)?;
            }
        }
        if let Some(spec) = self.boden_mm.or(self.boden_von_oben_mm) {
            if b.front == Front::Drawers {
                return Err(error(it));
            }
            dimensions.push(format!(
                "{} {}",
                tr(it, "Boden", "Ripiano"),
                Bay::move_stop(
                    &mut b.stops,
                    spec,
                    hi - lo,
                    self.boden_von_oben_mm.is_some(),
                    it
                )?
            ));
        }
        if let Some(spec) = self.fuge_mm.or(self.fuge_von_oben_mm) {
            let top = self.fuge_von_oben_mm.is_some();
            let result = if b.front == Front::Drawers {
                Bay::move_stop(&mut b.stops, spec, hi - lo, top, it)?
            } else if let (Some((from, to)), Some(stack)) = (block, b.stack.as_mut()) {
                Bay::move_stop(&mut stack.stops, spec, to - from, top, it)?
            } else {
                return Err(error(it));
            };
            dimensions.push(format!("{} {}", tr(it, "Fuge", "Fuga"), result));
        }
        Ok(dimensions)
    }
}
impl Target {
    fn measurements(&self) -> String {
        let b = self.bay();
        let [w, d, h] = self.piece.size.map(|v| 1000. * v);
        let (_, t, low, high) = self.piece.asset.as_ref().unwrap().inside(w, d, h);
        let ((lo, hi), block) = b.zones(low, high, t);
        let it = self.it;
        let mut line = String::new();
        if b.fixed_mm.is_none() {
            if let Ok(widths) = self.piece.asset.as_ref().unwrap().widths(w, t) {
                line += &format!(
                    " · {} {:.1} mm",
                    tr(
                        it,
                        "Lichte Breite automatisch",
                        "Larghezza netta automatica"
                    ),
                    widths[self.column]
                );
            }
        }
        let mut append = |stops: &[Stop], span: f64, drawers: bool| {
            let label = if drawers {
                tr(it, "Fuge", "Fuga")
            } else {
                tr(it, "Boden", "Ripiano")
            };
            for (i, s) in stops.iter().enumerate() {
                let value = match s {
                    Stop::Ratio(pc) => format!(
                        "{:.1} % ({:.1} mm {})",
                        f64::from(*pc) / 10.,
                        s.z(span),
                        tr(it, "von unten", "dal basso")
                    ),
                    Stop::Bottom { mm } => format!("{mm} mm {}", tr(it, "von unten", "dal basso")),
                    Stop::Top { top_mm } => {
                        format!("{top_mm} mm {}", tr(it, "von oben", "dall’alto"))
                    }
                };
                line += &format!(" · {label} {} {value}", i + 1);
            }
        };
        append(&b.stops, hi - lo, b.front == Front::Drawers);
        if let (Some(stack), Some((a, z))) = (&b.stack, block) {
            append(&stack.stops, z - a, true);
        }
        if !b.drawers.is_empty() {
            for n in 1..=b.counts().1 as u8 {
                line += &format!(
                    " · {} {n} {:.0} mm",
                    tr(it, "Auszug", "Estrazione"),
                    d * f64::from(b.drawer(n).travel(b)) / 100.
                );
            }
        } else if b.front == Front::Drawers || b.stack.is_some() {
            line += &format!(
                " · {} {:.0} mm",
                tr(it, "Auszugsweg", "Estrazione"),
                d * f64::from(b.pull) / 100.
            );
        }
        line
    }
    fn bay(&self) -> &Bay {
        &self.piece.asset.as_ref().unwrap().bays[self.column]
    }
    pub(crate) fn name(&self) -> String {
        if !self.piece.has_bays()
            || stellplatz::parse(&self.instruction).is_some()
            || plattenauftrag::language(&self.instruction).is_some()
            || plattenauftrag::back_language(&self.instruction).is_some()
        {
            return format!("{} · {}", self.room, self.piece.name());
        }
        format!(
            "{} · {} · {} {}",
            self.room,
            self.piece.name(),
            tr(self.it, "Spalte", "Colonna"),
            self.column + 1
        )
    }
    pub(crate) fn payload(&self) -> String {
        if matches!(
            BayLayout::split(&self.instruction),
            Some((
                BayLayout::Spiegeln
                    | BayLayout::SchrankSpiegeln
                    | BayLayout::SpiegelLinks
                    | BayLayout::SpiegelRechts,
                _
            ))
        ) {
            return json!({"art":"spiegelung","auftrag":self.instruction}).to_string();
        }
        if plattenauftrag::back(&self.instruction).is_some() {
            return json!({"art":"rueckwand","auftrag":self.instruction}).to_string();
        }
        if plattenauftrag::copy(&self.instruction).is_some() {
            return json!({"art":"werkstatt","auftrag":self.instruction}).to_string();
        }
        if plattenauftrag::parse(&self.instruction).is_some() {
            return json!({"art":"platten","auftrag":self.instruction}).to_string();
        }
        if stellplatz::parse(&self.instruction).is_some() {
            return json!({"art":"stellplatz","auftrag":self.instruction}).to_string();
        }
        let b = self.bay();
        let (s, d) = b.counts();
        if einzel::parse(&self.instruction, b).is_some_and(|c| c.reihe.is_some()) {
            return json!({"art":"reihe","auftrag":self.instruction}).to_string();
        }
        if sprache::local(&self.instruction, b).is_some_and(|c| c.individual()) {
            return json!({"art":"einzelteil","auftrag":self.instruction}).to_string();
        }
        json!({"sprache":if self.it{"it"}else{"de"},"auftrag":self.instruction,"boeden":s,"schubladen":d,"front":face(b.front,false),
            "block_oben":b.stack.as_ref().map(|b|b.above),"block_prozent":b.stack.as_ref().map(|b|b.percent),"griff_prozent":b.handle,
            "feste_breite_mm":b.fixed_mm,"winkel_grad":b.doors().then_some(b.angle),"auszug_prozent":(d>0).then_some(b.pull)}).to_string()
    }
    pub(crate) fn valid(&self, p: &Plan) -> R<()> {
        if !p.book.volumes.furniture.contains(&self.piece)
            || self.room != sprache::room(p, &self.piece).ok_or_else(|| conflict(self.it))?
        {
            return Err(conflict(self.it));
        }
        Ok(())
    }
    pub(crate) fn apply(&self, p: &mut Plan, c: Change) -> R<String> {
        self.valid(p)?;
        if let Some(delta) = stellplatz::parse(&self.instruction) {
            if c != stellplatz::change(delta) {
                return Err(error(self.it));
            }
            return self.relocate(p, delta);
        }
        if c.stellplatz.is_some() || !self.piece.has_bays() {
            return Err(error(self.it));
        }
        if c.rueckwand.is_some() || plattenauftrag::back_language(&self.instruction).is_some() {
            if plattenauftrag::back(&self.instruction).as_ref() != Some(&c) {
                return Err(error(self.it));
            }
            return self.update_back(p, c.rueckwand.ok_or_else(|| error(self.it))?);
        }
        if c.werkstattkopie.is_some()
            || c.nur_vorbereiten.is_some()
            || c.offene_traeger.is_some()
            || c.korpus_traeger.is_some()
            || c.sichtkante_mm.is_some()
            || plattenauftrag::copy_language(&self.instruction).is_some()
        {
            if plattenauftrag::copy(&self.instruction).as_ref() != Some(&c) {
                return Err(error(self.it));
            }
            p.furnishing.cabinet.focus = Some(self.clone());
            if c.nur_vorbereiten == Some(true) {
                return p.prepare_cabinet(
                    &self.piece,
                    &self.room,
                    c.korpus_traeger,
                    c.offene_traeger,
                    c.sichtkante_mm.is_some(),
                    self.it,
                );
            }
            if c.korpus_traeger.is_none() && c.sichtkante_mm.is_none() && p.has_preparation() {
                return p.open_preparation(Some(&self.piece.id), self.it);
            }
            let n = p.open_asset_copy(
                &self.piece,
                c.korpus_traeger.as_deref(),
                c.sichtkante_mm.is_some(),
            )?;
            let mut s = format!(
                "{} · {} · {n} {}",
                self.piece.name(),
                tr(self.it, "Werkstattkopie", "Copia in falegnameria"),
                tr(self.it, "Teile · ganze mm", "pezzi · mm interi")
            );
            if let Some(t) = c.korpus_traeger {
                s += &format!(
                    " · {} {}",
                    tr(self.it, "Korpus", "Scocca"),
                    if t == "wisa" { "WISA" } else { "Garnica" }
                );
            }
            if c.sichtkante_mm.is_some() {
                s += tr(self.it, " · Sichtkanten 1 mm", " · Bordi a vista 1 mm");
            }
            return Ok(s);
        }
        if c.platten_mm.is_some() || plattenauftrag::language(&self.instruction).is_some() {
            if plattenauftrag::parse(&self.instruction).as_ref() != Some(&c) {
                return Err(error(self.it));
            }
            return self.update_boards(p, c.platten_mm.ok_or_else(|| error(self.it))?);
        }
        if let Some(expected) = sprache::local(&self.instruction, self.bay()) {
            if expected != c {
                return Err(error(self.it));
            }
        } else if !c.supported_by(&self.instruction) {
            return Err(error(self.it));
        }
        let mut next = self.piece.clone();
        let a = next.asset.as_mut().unwrap();
        let [w, d, h] = next.size.map(|v| 1000. * v);
        let (_, t, low, high) = a.inside(w, d, h);
        let column = if let Some(op) = c.anordnung {
            op.apply(a, self.column).ok_or_else(|| error(self.it))?
        } else {
            self.column
        };
        let bay = &mut a.bays[column];
        let extras = if let Some(op) = c.reihe {
            op.apply(
                bay,
                reihen::Space {
                    t,
                    low,
                    high,
                    shelf: a.boards.shelf(t),
                },
                self.it,
            )
            .map_err(|e| {
                p.furnishing.cabinet.focus = Some(self.clone());
                e
            })?;
            Vec::new()
        } else if c.anordnung.is_some()
            && c == (Change {
                anordnung: c.anordnung,
                ..Default::default()
            })
        {
            Vec::new()
        } else {
            c.edit(bay, (t, low, high), self.it)?
        };
        let mut summary = bay.describe(self.it);
        let widths = a.widths(w, t).map_err(|e| {
            p.furnishing.cabinet.focus = Some(self.clone());
            e.message(self.it)
        })?;
        if c.breite_auto == Some(true) {
            summary += &format!(
                " · {} {:.1} mm",
                tr(
                    self.it,
                    "Lichte Breite automatisch",
                    "Larghezza netta automatica"
                ),
                widths[column]
            );
        }
        let count = a.bays.len();
        let changed = self.piece != next;
        self.store(p, next, column)?;
        if let Some(op) = c.reihe {
            let m = &mut p.furnishing.cabinet;
            m.editor = op.selection().and_then(|row| {
                m.focus
                    .clone()
                    .map(|t| Box::new(eigenschaften::Editor::for_row(t, row)))
            });
            let (s, k) = self.bay().counts();
            let (next_s, next_k) = m.focus.as_ref().unwrap().bay().counts();
            let (prev, now, one, many) = if op.teil == reihen::Kind::Schublade {
                (
                    k,
                    next_k,
                    tr(self.it, "Schublade", "cassetto"),
                    tr(self.it, "Schubladen", "cassetti"),
                )
            } else {
                (
                    s,
                    next_s,
                    tr(self.it, "Regalboden", "ripiano"),
                    tr(self.it, "Regalböden", "ripiani"),
                )
            };
            let noun = if now == 1 { one } else { many };
            return Ok(format!(
                "{} · {} · {prev} → {now} {noun}",
                self.name(),
                op.title(self.it)
            ));
        }
        if let Some(row) = c
            .schublade_nr
            .map(|n| (true, n))
            .or_else(|| c.ruecksprung_mm.map(|[n, _]| (false, n as u8)))
        {
            let m = &mut p.furnishing.cabinet;
            let old = self.bay().part_summary(row, self.it, d);
            let new = m
                .focus
                .as_ref()
                .unwrap()
                .bay()
                .part_summary(row, self.it, d);
            m.editor = m
                .focus
                .clone()
                .map(|t| Box::new(eigenschaften::Editor::for_row(t, row)));
            return Ok(if changed {
                format!("{} · {old} → {new}", self.name())
            } else {
                format!("{} · {new}", self.name())
            });
        }
        let mut report = self.name();
        if let Some(op) = c.anordnung {
            if !changed && matches!(op, BayLayout::Spiegeln | BayLayout::SchrankSpiegeln) {
                return Ok(format!(
                    "{} · {}",
                    self.name(),
                    tr(
                        self.it,
                        "Bereits symmetrisch. Modell unverändert.",
                        "Già simmetrico. Modello invariato."
                    )
                ));
            }
            report += &format!(
                " → {} · {count} {}",
                op.label(self.it),
                tr(self.it, "Spalten", "colonne")
            );
            if op == BayLayout::Entfernen {
                p.furnishing.cabinet.focus = None;
            } else {
                report += &format!(
                    " · {} {} · {summary}",
                    tr(self.it, "Spalte", "Colonna"),
                    column + 1
                );
                for detail in extras {
                    report += &format!(" · {detail}");
                }
            }
            return Ok(report);
        }
        let old = self.bay().describe(self.it);
        if changed {
            report += &format!(" · {old} → {summary}");
            for detail in extras {
                report += &format!(" · {detail}");
            }
        } else {
            report += &format!(" · {summary}");
        }
        Ok(report)
    }
    fn store(&self, p: &mut Plan, next: Piece, column: usize) -> R<()> {
        let asset = next.asset.as_ref().ok_or_else(|| error(self.it))?;
        if next.id != self.piece.id || column >= asset.bays.len().max(1) {
            return Err(error(self.it));
        }
        validate(std::slice::from_ref(&next), Some(&p.book)).map_err(|_| error(self.it))?;
        if self.piece != next {
            if let Err(e) = self
                .check_position(p, &next)
                .and_then(|_| p.replace_furniture_at_level(&self.piece, &next, self.it))
            {
                // Der Auftrag war eindeutig adressiert. Nach einer Kollision
                // darf der Nutzer die gleiche Spalte korrigieren.
                p.furnishing.cabinet.focus = Some(self.clone());
                return Err(e);
            }
            p.track_cabinet_edit(&self.piece, &next);
            let order = p.revision.epoch();
            let log = &mut p.furnishing.cabinet.undo;
            if log.len() >= 48 {
                log.pop_front();
            }
            log.push_back((self.clone(), next.clone(), order));
        }
        p.furnishing.cabinet.focus = Some(Self {
            piece: next,
            column,
            ..self.clone()
        });
        Ok(())
    }
}
impl Plan {
    pub(crate) fn cabinet_step(&self) -> Option<(u64, usize)> {
        self.furnishing
            .cabinet
            .undo
            .back()
            .map(|(target, next, epoch)| {
                let old = &target.piece;
                let bay = old.has_bays()
                    && old.centre == next.centre
                    && old.angle == next.angle
                    && old.asset.as_ref().map(|a| (&a.back, a.boards))
                        == next.asset.as_ref().map(|a| (&a.back, a.boards));
                (*epoch, if bay { target.column + 1 } else { 0 })
            })
    }
    pub(crate) fn undo_cabinet(&mut self, it: bool) -> R<String> {
        let (mut original, current, _) = self.furnishing.cabinet.undo.back().cloned().ok_or(tr(
            it,
            "Keine Möbeländerung offen.",
            "Nessuna modifica del mobile da annullare.",
        ))?;
        original.it = it;
        if sprache::room(self, &current).as_ref() != Some(&original.room) {
            return Err(conflict(it));
        }
        self.replace_furniture_at_level(&current, &original.piece, it)?;
        self.track_cabinet_edit(&current, &original.piece);
        self.furnishing.cabinet.undo.pop_back();
        let result = format!(
            "{} · {}",
            original.name(),
            tr(it, "Änderung zurückgenommen", "Modifica annullata")
        );
        self.furnishing.cabinet.focus = Some(original);
        Ok(result)
    }
}
