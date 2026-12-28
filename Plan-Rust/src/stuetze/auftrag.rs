//! Gemeinsame Fachoperation für Stützen und Träger. Werkzeug, Eigenschaften,
//! Rechtsklickmenü und Agent senden denselben Auftrag. Er wird vollständig
//! geprüft, bevor der Projektstand wechselt, und landet als ein Schritt im
//! Verlauf (Strg+Z).
use super::{stoff, typ, Art, Hoehen, Kante, Querschnitt, Stuetze, Traeger, Tragwerk, GLEICH, R};
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

/// Höchstzahl neuer Stützen in einem Auftrag.
pub const HOECHSTENS: usize = 400;

/// Ein einzelnes Bauteil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Teil {
    Stuetze(u32),
    Traeger(u32),
}
impl Teil {
    pub fn kennung(self) -> String {
        match self {
            Self::Stuetze(id) => format!("S-{id:02}"),
            Self::Traeger(id) => format!("T-{id:02}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Eine oder mehrere Stützen eines Typs an den Punkten.
    Stuetzen {
        ebene: usize,
        typ: String,
        punkte: Vec<Pt>,
        #[serde(default)]
        drehung: f64,
    },
    /// Raster aus `nx` × `ny` Stützen ab dem Ursprung mit den Abständen
    /// `dx`, `dy`, im Grundriss um `drehung` gedreht.
    Raster {
        ebene: usize,
        typ: String,
        ursprung: Pt,
        nx: u32,
        ny: u32,
        dx: f64,
        dy: f64,
        #[serde(default)]
        drehung: f64,
    },
    /// Träger von `a` nach `b`. Liegt ein Punkt auf einer Stütze, wird der
    /// Träger mit ihr verbunden.
    Traeger {
        ebene: usize,
        typ: String,
        a: Pt,
        b: Pt,
        #[serde(default)]
        unter_decke: f64,
    },
    /// Typwechsel: Querschnitt und Baustoff folgen dem Typ.
    Typ { teil: Teil, typ: String },
    /// Freier Querschnitt, der Typ bleibt als Herkunft.
    Querschnitt { teil: Teil, querschnitt: Querschnitt },
    Stoff { teil: Teil, stoff: String },
    /// Absolute Drehung in Grad.
    Drehen { stuetze: u32, drehung: f64 },
    Hoehe { stuetze: u32, unten: Kante, oben: Kante },
    TraegerHoehe { traeger: u32, unter_decke: f64 },
    /// Verschiebt das Bauteil. Verbundene Trägerenden folgen der Stütze.
    Verschieben { teil: Teil, dx: f64, dy: f64 },
    /// Kopiert eine Stütze `anzahl`-mal im Abstand (`dx`, `dy`).
    Reihe { stuetze: u32, anzahl: u32, dx: f64, dy: f64 },
    /// Entfernt das Bauteil. Träger verlieren die Verbindung zu einer
    /// gelöschten Stütze, bleiben aber stehen.
    Entfernen { teil: Teil },
}

/// Punkte eines gedrehten Rasters, zeilenweise.
pub fn raster(ursprung: Pt, nx: u32, ny: u32, dx: f64, dy: f64, drehung: f64) -> Vec<Pt> {
    let mut v = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            v.push(ursprung + super::drehe(Pt::new(i as f64 * dx, j as f64 * dy), drehung));
        }
    }
    v
}

fn tragtyp(id: &str, art: Art) -> R<&'static super::Tragtyp> {
    let t = typ(id).ok_or_else(|| format!("Typ {id} unbekannt."))?;
    if t.art != art {
        return Err(format!(
            "{id} ist ein {}typ.",
            if t.art == Art::Stuetze { "Stützen" } else { "Träger" }
        ));
    }
    Ok(t)
}

/// Von Hand oder im Auftrag liegt ein Träger unter der Decke. Nur die Halle
/// legt ihre Binder darüber (BIM-42).
fn unter_decke_pruefen(v: f64) -> R<()> {
    if v.is_finite() && (0. ..=3.).contains(&v) {
        return Ok(());
    }
    Err("Der Abstand unter der Decke liegt zwischen 0 und 3 m.".into())
}

impl Auftrag {
    /// Einstieg für Agenten. Der Agentenkanal ist noch nicht angeschlossen.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Tragwerksauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, alt: &Tragwerk, h: &Hoehen) -> R<(Tragwerk, String)> {
        let mut neu = alt.clone();
        let text = match self {
            Self::Stuetzen { ebene, typ, punkte, drehung } => stuetzen(&mut neu, *ebene, typ, punkte, *drehung)?,
            Self::Raster { ebene, typ, ursprung, nx, ny, dx, dy, drehung } => {
                if *nx == 0 || *ny == 0 {
                    return Err("Ein Raster hat mindestens eine Reihe und eine Spalte.".into());
                }
                if (*nx > 1 && dx.abs() < 0.1) || (*ny > 1 && dy.abs() < 0.1) || !dx.is_finite() || !dy.is_finite() {
                    return Err("Der Rasterabstand beträgt mindestens 10 cm.".into());
                }
                if (*nx as usize).saturating_mul(*ny as usize) > HOECHSTENS {
                    return Err(format!("Höchstens {HOECHSTENS} Stützen auf einmal."));
                }
                let p = raster(*ursprung, *nx, *ny, *dx, *dy, *drehung);
                let t = stuetzen(&mut neu, *ebene, typ, &p, *drehung)?;
                format!("Raster {nx} × {ny} · {t}")
            }
            Self::Traeger { ebene, typ, a, b, unter_decke } => {
                unter_decke_pruefen(*unter_decke)?;
                let t = tragtyp(typ, Art::Traeger)?;
                let id = neu.naechster_traeger();
                let von = neu.stuetze_an(*ebene, *a, GLEICH).map(|s| s.id);
                let bis = neu.stuetze_an(*ebene, *b, GLEICH).map(|s| s.id);
                if von.is_some() && von == bis {
                    return Err("Anfang und Ende liegen auf derselben Stütze.".into());
                }
                let tr = Traeger {
                    id,
                    ebene: *ebene,
                    a: *a,
                    b: *b,
                    querschnitt: t.querschnitt.clone(),
                    unter_decke: *unter_decke,
                    stoff: t.stoff.into(),
                    typ: t.id.into(),
                    von,
                    bis,
                };
                let mut text = format!("Träger {} angelegt · {}", tr.kennung(), t.titel());
                if let (Some(v), Some(b)) = (von, bis) {
                    text.push_str(&format!(" · S-{v:02} bis S-{b:02}"));
                }
                neu.traeger.insert(id, tr);
                text
            }
            Self::Typ { teil, typ } => match *teil {
                Teil::Stuetze(id) => {
                    let t = tragtyp(typ, Art::Stuetze)?;
                    let s = stuetze(&mut neu, id)?;
                    s.typ = t.id.into();
                    s.querschnitt = t.querschnitt.clone();
                    s.stoff = t.stoff.into();
                    format!("{} · Typ {}", teil.kennung(), t.titel())
                }
                Teil::Traeger(id) => {
                    let t = tragtyp(typ, Art::Traeger)?;
                    let s = traeger(&mut neu, id)?;
                    s.typ = t.id.into();
                    s.querschnitt = t.querschnitt.clone();
                    s.stoff = t.stoff.into();
                    format!("{} · Typ {}", teil.kennung(), t.titel())
                }
            },
            Self::Querschnitt { teil, querschnitt } => {
                querschnitt.pruefe()?;
                match *teil {
                    Teil::Stuetze(id) => stuetze(&mut neu, id)?.querschnitt = querschnitt.clone(),
                    Teil::Traeger(id) => traeger(&mut neu, id)?.querschnitt = querschnitt.clone(),
                }
                format!("{} · Querschnitt {}", teil.kennung(), querschnitt.text())
            }
            Self::Stoff { teil, stoff: k } => {
                let s = stoff(k).ok_or_else(|| format!("Baustoff „{k}“ fehlt in der Bauteilbibliothek."))?;
                match *teil {
                    Teil::Stuetze(id) => stuetze(&mut neu, id)?.stoff = k.clone(),
                    Teil::Traeger(id) => traeger(&mut neu, id)?.stoff = k.clone(),
                }
                format!("{} · {}", teil.kennung(), s.name)
            }
            Self::Drehen { stuetze: id, drehung } => {
                if !drehung.is_finite() {
                    return Err("Bitte einen Winkel in Grad eingeben.".into());
                }
                stuetze(&mut neu, *id)?.drehung = drehung.rem_euclid(360.);
                format!("S-{id:02} · Drehung {:.1}°", drehung.rem_euclid(360.)).replace('.', ",")
            }
            Self::Hoehe { stuetze: id, unten, oben } => {
                let s = stuetze(&mut neu, *id)?;
                s.unten = *unten;
                s.oben = *oben;
                format!("S-{id:02} · Unterkante {} · Oberkante {}", unten.text(), oben.text())
            }
            Self::TraegerHoehe { traeger: id, unter_decke } => {
                unter_decke_pruefen(*unter_decke)?;
                traeger(&mut neu, *id)?.unter_decke = *unter_decke;
                format!("T-{id:02} · {:.2} m unter der Decke", unter_decke).replace('.', ",")
            }
            Self::Verschieben { teil, dx, dy } => {
                let d = Pt::new(*dx, *dy);
                if !super::gueltig(d) {
                    return Err("Verschiebung ungültig.".into());
                }
                match *teil {
                    Teil::Stuetze(id) => {
                        let s = stuetze(&mut neu, id)?;
                        s.fuss = s.fuss + d;
                        for t in neu.traeger.values_mut() {
                            if t.von == Some(id) {
                                t.a = t.a + d;
                            }
                            if t.bis == Some(id) {
                                t.b = t.b + d;
                            }
                        }
                    }
                    Teil::Traeger(id) => {
                        let t = traeger(&mut neu, id)?;
                        t.a = t.a + d;
                        t.b = t.b + d;
                        // Ein frei verschobener Träger liegt nicht mehr auf
                        // seinen Stützen.
                        t.von = None;
                        t.bis = None;
                    }
                }
                format!("{} verschoben", teil.kennung())
            }
            Self::Reihe { stuetze: id, anzahl, dx, dy } => {
                let s = neu.stuetzen.get(id).cloned().ok_or_else(|| format!("Stütze S-{id:02} gibt es nicht."))?;
                if *anzahl == 0 || *anzahl as usize > HOECHSTENS {
                    return Err(format!("Zwischen 1 und {HOECHSTENS} Kopien."));
                }
                if Pt::new(*dx, *dy).dist(Pt::new(0., 0.)) < 0.1 || !dx.is_finite() || !dy.is_finite() {
                    return Err("Der Abstand beträgt mindestens 10 cm.".into());
                }
                let erste = neu.naechste_stuetze();
                for k in 1..=*anzahl {
                    let mut c = s.clone();
                    c.id = erste + k - 1;
                    c.fuss = s.fuss + Pt::new(dx * k as f64, dy * k as f64);
                    neu.stuetzen.insert(c.id, c);
                }
                format!("S-{id:02} · {anzahl} Kopien in Reihe")
            }
            Self::Entfernen { teil } => {
                match *teil {
                    Teil::Stuetze(id) => {
                        neu.stuetzen.remove(&id).ok_or_else(|| format!("Stütze S-{id:02} gibt es nicht."))?;
                        for t in neu.traeger.values_mut() {
                            if t.von == Some(id) {
                                t.von = None;
                            }
                            if t.bis == Some(id) {
                                t.bis = None;
                            }
                        }
                    }
                    Teil::Traeger(id) => {
                        neu.traeger.remove(&id).ok_or_else(|| format!("Träger T-{id:02} gibt es nicht."))?;
                    }
                }
                format!("{} entfernt", teil.kennung())
            }
        };
        neu.pruefe(h).map_err(|e| format!("{e} Keine Änderung."))?;
        Ok((neu, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        let h = Hoehen::aus(&p.book);
        let (tragwerk, text) = self.anwenden(&p.book.tragwerk, &h)?;
        let mut book = p.book.clone();
        book.tragwerk = tragwerk;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

fn stuetzen(neu: &mut Tragwerk, ebene: usize, typ: &str, punkte: &[Pt], drehung: f64) -> R<String> {
    let t = tragtyp(typ, Art::Stuetze)?;
    if punkte.is_empty() {
        return Err("Keine Punkte für Stützen.".into());
    }
    if punkte.len() > HOECHSTENS {
        return Err(format!("Höchstens {HOECHSTENS} Stützen auf einmal."));
    }
    if !drehung.is_finite() {
        return Err("Bitte einen Winkel in Grad eingeben.".into());
    }
    let erste = neu.naechste_stuetze();
    for (k, p) in punkte.iter().enumerate() {
        let s = Stuetze {
            id: erste + k as u32,
            ebene,
            fuss: *p,
            querschnitt: t.querschnitt.clone(),
            drehung: drehung.rem_euclid(360.),
            unten: Kante::GESCHOSS,
            oben: Kante::DECKE,
            stoff: t.stoff.into(),
            typ: t.id.into(),
        };
        neu.stuetzen.insert(s.id, s);
    }
    Ok(if punkte.len() == 1 {
        format!("Stütze S-{erste:02} gesetzt · {}", t.titel())
    } else {
        format!(
            "{} Stützen S-{erste:02} bis S-{:02} gesetzt · {}",
            punkte.len(),
            erste + punkte.len() as u32 - 1,
            t.titel()
        )
    })
}

fn stuetze(n: &mut Tragwerk, id: u32) -> R<&mut Stuetze> {
    n.stuetzen.get_mut(&id).ok_or_else(|| format!("Stütze S-{id:02} gibt es nicht."))
}
fn traeger(n: &mut Tragwerk, id: u32) -> R<&mut Traeger> {
    n.traeger.get_mut(&id).ok_or_else(|| format!("Träger T-{id:02} gibt es nicht."))
}
