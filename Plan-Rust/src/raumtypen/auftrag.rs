//! Fachoperation für Raum- und Geschosstypen. Fenster, Zeichenfläche und
//! KI-Agent senden denselben [`Auftrag`]. [`Auftrag::anwenden`] rechnet ohne
//! Seiteneffekt und dient deshalb auch als Vorschau. Jeder Auftrag ist ein
//! Schritt im Verlauf.
use super::erfassen::{raumangaben, Auswahl};
use super::aendern::teil_aendern;
use super::lesen::{auf_achse, unterschiede};
use super::schreiben::{Vorgaben, Werkbank};
use super::*;
use crate::app::Plan;

/// Vorbild eines neuen Typs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Quelle {
    /// Alle Räume um die Punkte, mit Wänden, Öffnungen, Möbeln und Ausbau.
    Raeume { punkte: Vec<Pt> },
    /// Nur diese Bauteile. Öffnungen bringen ihre Wand mit.
    Bauteile(Dazu),
    /// Das ganze Geschoss mit seinen Räumen als Geschosstyp.
    Geschoss {},
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Dazu {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moebel: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ausbau: Vec<u32>,
    /// Auch Stützen, Träger, Treppen, Schächte, Leitungen und Maße in den Räumen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub weitere: bool,
}
/// Neue Maße eines Teils in Metern, Punkte in den Koordinaten des Typs. Was
/// fehlt, bleibt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Teilwerte {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bruestung: Option<f64>,
    /// Abstand der Öffnungsmitte vom Anfang der Wand im Typ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mitte: Option<f64>,
    /// Achse einer Wand. Anschließende Wände und Öffnungen folgen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub von: Option<Pt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bis: Option<Pt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
    /// Bauteiltyp des Projekts, bringt Dicke und Schichten mit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wandtyp: Option<u32>,
    /// Mitte eines Möbels oder Fußpunkt einer Stütze.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ort: Option<Pt>,
    /// Drehung in Grad im Typ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winkel: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    Anlegen {
        name: String,
        /// Ohne Angabe das aktive Geschoss, von unten ab 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geschoss: Option<usize>,
        quelle: Quelle,
    },
    Einsetzen {
        typ: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geschoss: Option<usize>,
        lagen: Vec<Lage>,
    },
    /// Setzt einen Geschosstyp in vorhandene Geschosse und auf neue obenauf.
    GeschossEinsetzen {
        typ: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        geschosse: Vec<usize>,
        #[serde(default)]
        neue: usize,
    },
    /// Ändert ein Teil am Typ. Alle Vorkommen folgen.
    TeilAendern { typ: u32, teil: u32, werte: Teilwerte },
    /// Macht den Stand eines Vorkommens zum neuen Stand des Typs.
    Uebernehmen {
        vorkommen: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dazu: Option<Dazu>,
    },
    /// Nimmt bewusste Abweichungen zurück, ohne Teil alle.
    Zuruecksetzen {
        vorkommen: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        teil: Option<u32>,
    },
    /// Löst ein Vorkommen vom Typ. Die Bauteile bleiben.
    Loesen { vorkommen: u32 },
    Versetzen { vorkommen: u32, lage: Lage },
    /// Entfernt ein Vorkommen mit seinen eigenen Bauteilen.
    Entfernen { vorkommen: u32 },
    Umbenennen { typ: u32, name: String },
    /// Löst alle Vorkommen und nimmt den Typ aus dem Projekt.
    TypEntfernen { typ: u32 },
}

/// Neuer Projektstand und was sich für die Vorschau daran zeigen lässt.
pub(crate) struct Ergebnis {
    pub doc: Doc,
    pub book: Book,
    pub text: String,
    /// Vorkommen, die dem Typ vollständig folgen.
    pub folgen: Vec<String>,
    /// Vorkommen mit bewussten Abweichungen, je Teil eine Zeile.
    pub abweichend: Vec<String>,
    pub hinweise: Vec<String>,
    /// Geänderte Maße am Typ: Titel, vorher, nachher.
    pub masse: Vec<(String, String, String)>,
}

impl Ergebnis {
    /// Wirkung in einem Satz, etwa „11 Vorkommen folgen, 1 Vorkommen weicht ab“.
    pub fn folge(&self) -> String {
        let mut namen: Vec<&str> = self.abweichend.iter().filter_map(|a| a.split(" · ").next()).collect();
        namen.dedup();
        let n = self.folgen.len();
        let mut teile = Vec::new();
        if n > 0 || namen.is_empty() {
            teile.push(if n == 1 { "1 Vorkommen folgt dem Typ".into() } else { format!("{n} Vorkommen folgen dem Typ") });
        }
        if !namen.is_empty() {
            let m = namen.len();
            teile.push(if m == 1 { "1 Vorkommen behält Abweichungen".into() } else { format!("{m} Vorkommen behalten Abweichungen") });
        }
        teile.join(", ")
    }
}

const HOECHSTENS: usize = 200;

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}
/// `rahmen` ist der Bereich des Vorkommens, ohne Angabe gelten die Bauteile.
fn auswahl(w: &Werkbank, ix: usize, d: &Dazu, rahmen: Option<(Pt, Pt)>) -> R<Auswahl> {
    let mut a = Auswahl::bauteile(w.blick(), ix, &d.ids, &d.moebel, &d.ausbau)?;
    if d.weitere {
        let r = rahmen.or_else(|| a.umriss(plan(&w.d, &w.b, ix)));
        let r = r.ok_or("Für weitere Bauteile zuerst Wände des Raums angeben.")?;
        a.weitere_im(w.blick(), ix, r);
    }
    Ok(a)
}
fn freier_name(rt: &Raumtypen, name: &str, ausser: Option<u32>) -> R<()> {
    pruefe_name(name)?;
    let klein = name.to_lowercase();
    if rt.typen.iter().any(|(k, t)| Some(*k) != ausser && t.name.to_lowercase() == klein) {
        return Err(format!("Den Typ „{name}“ gibt es schon. Einen anderen Namen wählen."));
    }
    Ok(())
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag für Raumtypen unlesbar: {e}"))
    }

    /// Rechnet den Auftrag auf einer Kopie. Ein Fehler verwirft alles.
    pub fn anwenden(&self, d: &Doc, b: &Book) -> R<Ergebnis> {
        let mut w = Werkbank::neu(d, b);
        let ix_oder = |g: &Option<usize>| {
            let ix = g.unwrap_or(b.index());
            (ix < ebenen(b)).then_some(ix).ok_or_else(|| format!("Das Geschoss {ix} gibt es nicht."))
        };
        // Vorkommen für die Vorschau. Ein ganzer Typ zeigt alle.
        let mut zeigen: Vec<u32> = Vec::new();
        let mut ganzer_typ = None;
        let text = match self {
            Self::Anlegen { name, geschoss, quelle } => {
                freier_name(&w.rt, name, None)?;
                let ix = ix_oder(geschoss)?;
                let (art, wahl) = match quelle {
                    Quelle::Geschoss {} => (Art::Geschoss, None),
                    Quelle::Raeume { punkte } => (Art::Raum, Some(Auswahl::raeume(w.blick(), ix, punkte)?)),
                    Quelle::Bauteile(d) => (Art::Raum, Some(auswahl(&w, ix, d, None)?)),
                };
                let (_, vid) = w.typ_anlegen(name, art, ix, wahl)?;
                zeigen.push(vid);
                format!("{} „{name}“ angelegt", art.titel())
            }
            Self::Einsetzen { typ, geschoss, lagen } => {
                let t = w.rt.typ(*typ)?.clone();
                if t.art == Art::Geschoss {
                    return Err("Einen Geschosstyp setzt der Auftrag „geschoss_einsetzen“ ein.".into());
                }
                if lagen.is_empty() || lagen.len() > HOECHSTENS {
                    return Err(format!("Zwischen 1 und {HOECHSTENS} Lagen angeben."));
                }
                let ix = ix_oder(geschoss)?;
                let token = w.b.identity.part("storey", ix);
                for (n, l) in lagen.iter().enumerate() {
                    let da = w.rt.vorkommen.values().any(|v| v.typ == *typ && v.geschoss == token && v.lage.gleich(l));
                    if da {
                        return Err(format!("Lage {}: Dort steht „{}“ schon.", n + 1, t.name));
                    }
                    zeigen.push(w.einsetzen(*typ, String::new(), token.clone(), *l, &Vorgaben::new())?);
                }
                format!("„{}“ {} eingesetzt", t.name, if lagen.len() == 1 { "einmal".into() } else { format!("{}-mal", lagen.len()) })
            }
            Self::GeschossEinsetzen { typ, geschosse, neue } => {
                let t = w.rt.typ(*typ)?.clone();
                if t.art != Art::Geschoss {
                    return Err(format!("„{}“ ist ein Raumtyp. Dafür Lagen im Geschoss angeben.", t.name));
                }
                let mut ziele = BTreeSet::new();
                for g in geschosse {
                    ziele.insert(ix_oder(&Some(*g))?);
                }
                if ziele.is_empty() && *neue == 0 {
                    return Err("Mindestens ein Geschoss angeben.".into());
                }
                for ix in &ziele {
                    let token = w.b.identity.part("storey", *ix);
                    if w.rt.vorkommen.values().any(|v| v.geschoss == token && w.rt.typen[&v.typ].art == Art::Geschoss) {
                        return Err(format!("{} folgt schon einem Geschosstyp. Zuerst davon lösen.", w.b.level_name(*ix)));
                    }
                    let id = w.einsetzen(*typ, w.b.level_name(*ix).to_string(), token, Lage::default(), &Vorgaben::new())?;
                    zeigen.push(id);
                }
                // Zuerst alle Geschosse, damit Treppen und Schächte ihr Ziel finden.
                let neu = (0..*neue).map(|_| neues_geschoss(&mut w, &t)).collect::<R<Vec<_>>>()?;
                for ix in neu {
                    let name = w.b.level_name(ix).to_string();
                    zeigen.push(w.einsetzen(*typ, name, format!("{NEU}{ix}"), Lage::default(), &Vorgaben::new())?);
                }
                format!("„{}“ in {} eingesetzt", t.name, anzahl(ziele.len() + neue, "Geschoss", "Geschosse"))
            }
            Self::TeilAendern { typ, teil, werte } => {
                let vorher = w.rt.typ(*typ)?.clone();
                let mut t = vorher.clone();
                let titel = teil_aendern(&mut t, *teil, werte, &w.b)?;
                if t == vorher {
                    return Err("Diese Maße hat der Typ schon.".into());
                }
                let name = t.name.clone();
                w.rt.typen.insert(*typ, t);
                verteilen(&mut w, *typ, &vorher, None)?;
                ganzer_typ = Some(*typ);
                format!("{titel} im Typ „{name}“ geändert")
            }
            Self::Uebernehmen { vorkommen, dazu } => {
                let v = w.rt.stelle(*vorkommen)?.clone();
                let vorher = w.rt.typ(v.typ)?.clone();
                uebernehmen(&mut w, *vorkommen, &vorher, dazu.as_ref())?;
                if w.rt.typ(v.typ)? == &vorher {
                    return Err(format!("„{}“ stimmt schon mit dem Typ überein.", v.name));
                }
                verteilen(&mut w, v.typ, &vorher, Some(*vorkommen))?;
                ganzer_typ = Some(v.typ);
                format!("„{}“ in den Typ „{}“ übernommen", v.name, vorher.name)
            }
            Self::Zuruecksetzen { vorkommen, teil } => {
                let v = w.rt.stelle(*vorkommen)?.clone();
                // In einem Geschosstyp gilt zuerst, was dieser für den Raum vorsieht.
                let vom_geschoss = w.rt.eltern(*vorkommen).and_then(|e| {
                    let e = &w.rt.vorkommen[&e];
                    let (nr, _) = e.teile.iter().find(|(_, b)| b.ziel == Ziel::Raum(*vorkommen))?;
                    match w.rt.typen.get(&e.typ)?.teile.get(nr)? {
                        Teil::Raum(r) => Some(r.eigen.clone()),
                        _ => None,
                    }
                });
                let vom_geschoss = vom_geschoss.unwrap_or_default();
                let betroffen = v.teile.iter().filter(|(nr, b)| !b.eigen.is_empty() && teil.is_none_or(|t| t == **nr));
                let vorgaben: Vorgaben = betroffen.map(|(nr, _)| (*nr, vom_geschoss.get(nr).cloned())).collect();
                if vorgaben.is_empty() {
                    return Err(format!("„{}“ hat dort keine Abweichung.", v.name));
                }
                w.setzen(*vorkommen, None, &vorgaben)?;
                zeigen.push(*vorkommen);
                format!("Abweichungen von „{}“ zurückgesetzt", v.name)
            }
            Self::Loesen { vorkommen } => {
                let v = w.rt.stelle(*vorkommen)?.clone();
                let typ = w.rt.typ(v.typ)?.name.clone();
                w.loesen(*vorkommen);
                format!("„{}“ vom Typ „{typ}“ gelöst", v.name)
            }
            Self::Versetzen { vorkommen, lage } => {
                let v = w.rt.stelle(*vorkommen)?.clone();
                if w.rt.typ(v.typ)?.art == Art::Geschoss {
                    return Err("Ein Geschosstyp folgt der Lage des Geschosses und lässt sich nicht versetzen.".into());
                }
                if v.lage.gleich(lage) {
                    return Err(format!("„{}“ steht schon dort.", v.name));
                }
                w.umsetzen(*vorkommen, *lage)?;
                zeigen.push(*vorkommen);
                format!("„{}“ versetzt", v.name)
            }
            Self::Entfernen { vorkommen } => {
                let v = w.rt.stelle(*vorkommen)?.clone();
                w.entfernen(*vorkommen)?;
                format!("„{}“ entfernt", v.name)
            }
            Self::Umbenennen { typ, name } => {
                freier_name(&w.rt, name, Some(*typ))?;
                let alt = w.rt.typ(*typ)?.name.clone();
                if let Some(t) = w.rt.typen.get_mut(typ) {
                    t.name.clone_from(name);
                }
                for v in w.rt.vorkommen.values_mut().filter(|v| v.typ == *typ) {
                    // „Zimmer 3“ wird mit dem Typ umbenannt, ein eigener Name bleibt.
                    if let Some(rest) = v.name.strip_prefix(&alt).filter(|r| r.trim().parse::<u32>().is_ok()) {
                        v.name = format!("{name}{rest}");
                    }
                }
                format!("Typ „{alt}“ heißt jetzt „{name}“")
            }
            Self::TypEntfernen { typ } => {
                let t = w.rt.typ(*typ)?.clone();
                let nutzt = |g: &&Typ| g.teile.values().any(|p| matches!(p, Teil::Raum(r) if r.typ == *typ));
                if let Some(g) = w.rt.typen.values().find(nutzt) {
                    return Err(format!("„{}“ ist Teil des Geschosstyps „{}“. Zuerst diesen entfernen.", t.name, g.name));
                }
                let ids: Vec<u32> = w.rt.von(*typ).map(|(k, _)| k).collect();
                for id in ids {
                    w.loesen(id);
                }
                w.rt.typen.remove(typ);
                format!("Typ „{}“ entfernt, die Bauteile bleiben", t.name)
            }
        };
        let (doc, mut book, rt, hinweise) = w.abschliessen(d, b)?;
        book.raumtypen = rt;
        if let Some(t) = ganzer_typ {
            zeigen = book.raumtypen.von(t).map(|(k, _)| k).collect();
        }
        let (mut folgen, mut abweichend) = (Vec::new(), Vec::new());
        for id in zeigen {
            let Some(v) = book.raumtypen.vorkommen.get(&id) else { continue };
            if v.abweichend() {
                abweichend.extend(book.raumtypen.abweichungen(id).into_iter().map(|(_, t)| format!("{} · {t}", v.name)));
            } else {
                folgen.push(v.name.clone());
            }
        }
        let masse = masse(&b.raumtypen, &book.raumtypen);
        Ok(Ergebnis { doc, book, text, folgen, abweichend, hinweise, masse })
    }

    /// Wendet den Auftrag als einen Rücknahmeschritt an.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        self.anwenden(&p.doc, &p.book)?.eintragen(p)
    }
}
impl Ergebnis {
    /// Schreibt den fertig gerechneten Stand. Er muss zum Projekt passen.
    pub(super) fn eintragen(self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        if self.doc == p.doc && self.book == p.book {
            return Err("Das Projekt ist schon auf diesem Stand.".into());
        }
        p.install_ready(self.doc, self.book, true);
        let mut text = self.text;
        if !self.abweichend.is_empty() {
            text += &format!(". Bewusst abweichend: {}", liste(&self.abweichend, 3));
        }
        let mut meldung = format!("{text}. Strg+Z nimmt es zurück.");
        for h in &self.hinweise {
            meldung += &format!("\n{h}");
        }
        p.note(meldung, false);
        Ok(text)
    }
}

/// Unterschiede der Typen in Worten.
fn masse(alt: &Raumtypen, neu: &Raumtypen) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (k, t) in &neu.typen {
        let Some(vor) = alt.typen.get(k) else { continue };
        for (nr, teil) in &t.teile {
            let titel = teil.titel(*nr);
            let Some(bisher) = vor.teile.get(nr) else {
                out.push((titel, "nicht im Typ".into(), "im Typ".into()));
                continue;
            };
            for f in unterschiede(bisher, teil) {
                let (a, b) = (feldwert(bisher, f), feldwert(teil, f));
                out.push((format!("{titel} · {}", f.titel()), a, b));
            }
        }
        for (nr, teil) in vor.teile.iter().filter(|(nr, _)| !t.teile.contains_key(nr)) {
            out.push((teil.titel(*nr), "im Typ".into(), "entfernt".into()));
        }
    }
    out
}
fn feldwert(teil: &Teil, f: Feld) -> String {
    let wert = teil.item().and_then(|i| match f {
        Feld::Breite => Some(i.a.dist(i.b)),
        Feld::Hoehe => Some(i.height),
        Feld::Bruestung => Some(i.sill),
        Feld::Dicke => Some(i.thick),
        _ => None,
    });
    match (wert, teil.item()) {
        (Some(v), _) => format!("{} m", zahl(v, 3)),
        (None, Some(i)) if f == Feld::Lage => ort(mitte(i)),
        (None, None) if f == Feld::Lage => match teil {
            Teil::Moebel(m) => format!("{}, {}°", ort(m.mitte()), zahl(m.winkel().to_degrees().rem_euclid(360.), 0)),
            t => weitere::ort(t).map_or("anders".into(), ort),
        },
        _ => "anders".into(),
    }
}
fn ort(p: Pt) -> String {
    format!("x {} · y {} m", zahl(p.x, 2), zahl(p.y, 2))
}

/// Setzt ein leeres Geschoss auf das oberste.
fn neues_geschoss(w: &mut Werkbank, typ: &Typ) -> R<usize> {
    let hoehe = typ.lichte.unwrap_or_else(|| {
        let waende = typ.teile.values().filter(|t| t.wand()).filter_map(Teil::item);
        waende.map(|i| i.height).fold(0., f64::max)
    });
    let h = w.b.house.as_mut().ok_or("Für weitere Geschosse zuerst das Gebäude anlegen.")?;
    h.add(&w.d, false)?;
    let ix = h.levels.len() - 1;
    if hoehe > 0. {
        h.levels[ix].clear = hoehe;
    }
    h.check(&w.d)?;
    Ok(ix)
}

/// Gibt einen geänderten Typ an alle Vorkommen weiter.
fn verteilen(w: &mut Werkbank, typ: u32, vorher: &Typ, ausser: Option<u32>) -> R<()> {
    let ids: Vec<u32> = w.rt.von(typ).map(|(k, _)| k).filter(|k| Some(*k) != ausser).collect();
    for id in ids {
        w.setzen(id, Some(vorher), &Vorgaben::new())?;
        w.raumangaben(id, &vorher.raeume)?;
    }
    Ok(())
}


/// Der Stand eines Vorkommens wird zum Stand des Typs.
fn uebernehmen(w: &mut Werkbank, vid: u32, vorher: &Typ, dazu: Option<&Dazu>) -> R<()> {
    let mut v = w.rt.stelle(vid)?.clone();
    let ix = ebene(&w.b, &v.geschoss).ok_or_else(|| format!("{}: Das Geschoss fehlt.", v.name))?;
    let mut typ = vorher.clone();
    let mut weg: BTreeSet<u32> = BTreeSet::new();
    for (nr, b) in &v.teile {
        if b.eigen.contains(&Feld::Entfernt) {
            weg.insert(*nr);
            continue;
        }
        // Was hier nur keinen Platz fand, bleibt im Typ.
        if b.anschluss || b.ziel == Ziel::Fehlt {
            continue;
        }
        if let Some(ist) = w.blick().teil(&w.rt, vorher, &v, ix, *nr) {
            if !b.eigen.is_empty() || matches!(ist, Teil::Raum(_)) {
                typ.teile.insert(*nr, ist);
            }
        }
    }
    // Was an einem entfernten Teil hängt, entfällt ebenfalls.
    let haengt = |t: &Teil| match t {
        Teil::Bauteil(b) => weg.contains(&b.item.host) || b.wirt.is_some_and(|[r, _]| weg.contains(&r)),
        Teil::Leitung(l) => weg.contains(&l.a) || weg.contains(&l.b),
        _ => false,
    };
    let mit: Vec<u32> = typ.teile.iter().filter(|(_, t)| haengt(t)).map(|(nr, _)| *nr).collect();
    weg.extend(mit);
    typ.teile.retain(|nr, _| !weg.contains(nr));
    for t in typ.teile.values_mut() {
        match t {
            Teil::Traeger(t) => {
                for ende in [&mut t.von, &mut t.bis] {
                    *ende = ende.filter(|nr| !weg.contains(nr));
                }
            }
            Teil::Netzpunkt(n) if n.anker().is_some_and(|nr| weg.contains(&nr)) => n.anker_loesen(),
            _ => {}
        }
    }
    typ.teile.retain(|_, t| {
        let Teil::Ausbau(a) = t else { return true };
        let hatte = !a.waende.is_empty();
        a.waende.retain(|nr| !weg.contains(nr));
        !hatte || !a.waende.is_empty()
    });
    // Öffnungen liegen genau auf der Achse ihrer Wand, auch nach deren Umzug.
    let waende: BTreeMap<u32, Item> =
        typ.teile.values().filter(|t| t.wand()).filter_map(Teil::item).map(|i| (i.id, i.clone())).collect();
    for t in typ.teile.values_mut() {
        if let Teil::Bauteil(b) = t {
            if let Some(w) = waende.get(&b.item.host).filter(|_| b.item.kind.is_opening()) {
                auf_achse(&mut b.item, w);
            }
        }
    }
    // Netzpunkte, die im Vorkommen nicht eigens versetzt wurden, folgen Leuchte
    // und Wand.
    let gleich: BTreeSet<u32> =
        typ.teile.iter().filter(|(nr, t)| vorher.teile.get(nr) == Some(*t)).map(|(nr, _)| *nr).collect();
    for (nr, neu) in &waende {
        if let Some(alt) = vorher.teile.get(nr).and_then(Teil::item).filter(|alt| *alt != neu) {
            typ.wandpunkte_nachziehen(alt, neu, |nr| gleich.contains(&nr));
        }
    }
    typ.anker_nachziehen();
    v.teile.retain(|nr, _| typ.teile.contains_key(nr));
    for b in v.teile.values_mut() {
        b.eigen.clear();
    }
    if let Some(d) = dazu {
        let wahl = auswahl(w, ix, d, Some(v.lage.rahmen(&typ)))?;
        w.aufnehmen(&mut typ, &mut v, ix, &wahl)?;
    }
    if typ.art == Art::Geschoss {
        // Ein Regelgeschoss ist als Ganzes Vorlage, auch mit neuen Räumen.
        w.raeume_aufnehmen(&mut typ, &mut v)?;
        let wahl = Auswahl::geschoss(w.blick(), &w.rt, ix);
        w.aufnehmen(&mut typ, &mut v, ix, &wahl)?;
    }
    let (lo, hi) = typ.rahmen();
    let darin = |p: &Pt| {
        let q = v.lage.zurueck(*p);
        typ.art == Art::Geschoss || q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y
    };
    // Bekannte Räume behalten ihren Punkt, damit die Vorkommen sie wiederfinden.
    let bekannt = vorher.raeume.iter().map(|r| v.lage.punkt(r.punkt));
    let neu = crate::raumdaten::stelle::eingetragene(&w.d, &w.b, ix).into_iter().filter(darin);
    let punkte: Vec<Pt> = bekannt.chain(neu).collect();
    let jetzt = raumangaben(w.blick(), ix, &v.lage, &punkte);
    typ.raeume = jetzt;
    w.rt.typen.insert(v.typ, typ);
    w.rt.vorkommen.insert(vid, v);
    Ok(())
}
