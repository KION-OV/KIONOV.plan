//! Raumangaben: Nummer und Name, Fläche und Umfang, lichte Höhe, Aufbau von
//! Boden, Wand und Decke, fertige und rohe Höhe des Bodens.
//!
//! Flächen und Höhen kommen aus der Raumliste, damit Blatt und Liste dasselbe
//! sagen. Fehlt der Platz im Raum, steht dort nur der Name und der Rest in
//! einer Zeile unter der Zeichnung.
use super::ketten::enthaelt;
use super::*;
use crate::ausbau::geometrie::{self, aus_kontur, dreiecke, inhalt, schneiden};
use crate::ausbau::{Art, Ausbau, Ort};
use crate::ausfuehrung::kennung::Bauteil;
use crate::ausfuehrung::stift::RAUMNAME;
use crate::listen::{self, Bezug, Sicht, Spalte};
use crate::text::anordnung::Spielraum;

pub(super) struct Raumbild {
    /// Schlüssel aus dem Raumbuch.
    pub schluessel: String,
    nummer: String,
    name: String,
    kontur: Vec<Pt>,
    /// Punkt sicher innerhalb des Raums.
    pub punkt: Pt,
    /// Belag aus dem Raumbuch.
    belag: Option<String>,
    flaeche: Option<f64>,
    umfang: Option<f64>,
    /// Lichte Höhe oder der Grund, warum sie offen ist.
    hoehe: Result<f64, String>,
}
impl Raumbild {
    pub fn titel(&self) -> String {
        match (self.nummer.is_empty(), self.name.is_empty()) {
            (true, true) => "Raum ohne Namen".into(),
            (false, true) => format!("Raum {}", self.nummer),
            (true, false) => self.name.clone(),
            _ => format!("{} {}", self.nummer, self.name),
        }
    }
}

/// Schwerpunkt des größten Dreiecks. Er liegt auch bei einem L im Raum.
fn innenpunkt(kontur: &[Pt]) -> Option<Pt> {
    let gross = |t: &[Pt; 3]| ((t[1] - t[0]).x * (t[2] - t[0]).y - (t[1] - t[0]).y * (t[2] - t[0]).x).abs();
    let alle = dreiecke(&aus_kontur(kontur));
    let t = alle.iter().max_by(|a, b| gross(a).total_cmp(&gross(b)))?;
    Some((t[0] + t[1] + t[2]) * (1. / 3.))
}

pub(super) fn lesen(doc: &Doc, book: &Book, ix: usize) -> Vec<Raumbild> {
    let hier = |z: &listen::Zeile| z.geschoss == Some(ix) && z.teil.is_empty() && Sicht::Endstand.zeigt(z.zustand);
    let bild = |z: listen::Zeile| {
        let Bezug::Flaeche(kontur) = z.bezug else { return None };
        let wert = |s| z.mengen.get(&s).and_then(|m: &listen::Menge| m.wert);
        let hoehe = z.mengen.get(&Spalte::Hoehe).ok_or_else(|| "Die Höhe ist offen.".to_owned());
        Some(Raumbild {
            punkt: innenpunkt(&kontur)?,
            belag: z.angaben.get(&Spalte::Boden).cloned(),
            flaeche: wert(Spalte::Flaeche),
            umfang: wert(Spalte::Umfang),
            hoehe: hoehe.and_then(|m| m.wert.ok_or_else(|| m.offen.clone().unwrap_or_default())),
            schluessel: z.schluessel,
            nummer: z.nummer,
            name: z.titel,
            kontur,
        })
    };
    listen::zeilen(doc, book, listen::Art::Raum).into_iter().filter(hier).filter_map(bild).collect()
}

/// Zeile der Raumangaben mit Schriftgröße.
struct Zeile {
    text: String,
    groesse: f32,
    fett: bool,
}
fn zeile(text: impl Into<String>) -> Zeile {
    Zeile { text: text.into(), groesse: ANGABE, fett: false }
}

/// Abstand zweier Zeilen auf dem Papier.
const SCHRITT: f32 = 3.5;

impl Feder<'_> {
    /// Ausbauteile einer Art im Raum und ob sie ihn ganz bedecken.
    fn ausbau_im(&self, r: &Raumbild, art: Art) -> Vec<(&Ausbau, bool)> {
        let raum = aus_kontur(&r.kontur);
        let ganz = inhalt(&raum);
        let anteil = |a: &Ausbau| match &a.ort {
            Ort::Raum { punkt } => if enthaelt(&r.kontur, *punkt) { ganz } else { 0. },
            Ort::Bereich { kontur } => inhalt(&schneiden(&aus_kontur(kontur), &raum)),
        };
        let hier = self.book.ausbau.auf_ebene(self.ix).filter(|a| a.art() == art);
        hier.map(|a| (a, anteil(a))).filter(|x| x.1 > 0.001).map(|(a, f)| (a, f > ganz - 0.001 && a.waende.is_empty())).collect()
    }
    /// Kürzel für Boden, Wand und Decke. `None` heißt: Der Aufbau ist offen.
    fn aufbau_im(&self, r: &Raumbild, v: &Verzeichnis, rohbau: &Rohbau) -> [Option<String>; 3] {
        let kuerzel = |art: Art, sonst: Option<String>| {
            let alle = self.ausbau_im(r, art);
            let mut t: Vec<String> = Vec::new();
            for (a, _) in &alle {
                t.extend(v.ausbau(a.id).map(|x| x.kuerzel.clone()));
            }
            // Ein Teil des Raums behält den Aufbau des Geschosses.
            if !alle.iter().any(|a| a.1) {
                match sonst {
                    Some(s) => t.push(s),
                    None => return None,
                }
            }
            t.dedup();
            Some(t.join(", "))
        };
        // Ist ein Fußboden geplant, nennt die Raumliste dessen Namen.
        let belag = r.belag.as_ref().filter(|_| self.ausbau_im(r, Art::Boden).is_empty());
        let boden = v.boden(self.ix).map(|b| match belag {
            Some(t) => format!("{} {t}", b.kuerzel),
            None => b.kuerzel.clone(),
        });
        // Putz und Bekleidung ab Werk stehen im Aufbau der Wand.
        let punkte = (0..r.kontur.len()).map(|i| (r.kontur[i] + r.kontur[(i + 1) % r.kontur.len()]) * 0.5);
        let am_raum = |w: &&crate::ausfuehrung::rohbau::Rohwand| {
            punkte.clone().any(|p| {
                let d = p - w.a;
                let (x, q) = (d.x * w.u.x + d.y * w.u.y, d.x * w.v.x + d.y * w.v.y);
                x > 0. && x < w.a.dist(w.b) && (w.gerade().then_some(q.abs() - w.dicke * 0.5)).is_some_and(|a| a.abs() < 0.02)
            })
        };
        let mut waende = rohbau.waende.iter().filter(am_raum);
        let wand = waende.all(|w| w.belegt || w.glas).then(|| "wie Wandaufbau".to_owned());
        let oben = self.book.house.as_ref().and_then(|h| {
            let ueber = if self.ix + 1 < h.levels.len() { Bauteil::Decke(self.ix + 1) } else { Bauteil::Dachdecke };
            v.zu(&ueber).map(|a| a.kuerzel.clone())
        });
        [kuerzel(Art::Boden, boden), kuerzel(Art::Wand, wand), kuerzel(Art::Decke, oben)]
    }

    pub(super) fn raumangaben(&mut self, raeume: &[Raumbild], v: &Verzeichnis, rohbau: &Rohbau) -> Vec<angaben::Raumangabe> {
        let lagen = geometrie::ebene(self.doc, self.book, self.ix);
        let h = geometrie::hoehen(self.doc, self.book, self.ix);
        let mut out = Vec::new();
        for r in raeume {
            let [boden, wand, decke] = self.aufbau_im(r, v, rohbau);
            let zahl = |x: f64| crate::planbuch::blattarten::zahl(x, 2, self.stil.zahlen);
            let mut masse = Vec::new();
            masse.extend(r.flaeche.map(|f| format!("{} m²", zahl(f))));
            masse.extend(r.umfang.map(|u| format!("U {} m", zahl(u))));
            let lh = self.kurz(Angabe::LichteHoehe);
            let hoehe = match &r.hoehe {
                Ok(z) => format!("{lh} {}", mass::klartext(mass::mm(*z), &self.stil)),
                Err(grund) => {
                    let ziel = Ziel::Raum { ebene: self.ix, schluessel: r.schluessel.clone() };
                    self.fehlt(Befundart::Angabe, format!("{}: Die lichte Höhe ist offen. {grund}", r.titel()), Some(r.punkt), Some(ziel));
                    format!("{lh} offen")
                }
            };
            let offen = |t: &Option<String>| t.clone().unwrap_or_else(|| "offen".into());
            let mut zeilen = vec![Zeile { text: r.titel(), groesse: RAUMNAME, fett: true }];
            zeilen.push(zeile(masse.join("   ")));
            zeilen.push(zeile(hoehe));
            zeilen.push(zeile(format!("Boden {}", offen(&boden))));
            zeilen.push(zeile(format!("Wand {}", offen(&wand))));
            zeilen.push(zeile(format!("Decke {}", offen(&decke))));
            let okff = geometrie::raumhoehe(&lagen, h, r.punkt).okff;
            let koten = [(Stand::Fertig, hoehe::text(okff, &self.stil)), (Stand::Roh, hoehe::text(h.rohdecke, &self.stil))];
            self.raumblock(r, zeilen, &koten);
            out.push(angaben::Raumangabe {
                schluessel: r.schluessel.clone(),
                name: r.titel(),
                ort: self.at(r.punkt),
                boden,
                wand,
                decke,
            });
        }
        out
    }
    fn raumblock(&mut self, r: &Raumbild, mut zeilen: Vec<Zeile>, koten: &[(Stand, String); 2]) {
        let poly: Vec<Pos2> = r.kontur.iter().map(|p| self.at(*p)).collect();
        let anker = self.at(r.punkt);
        let breit = |z: &[Zeile]| z.iter().map(|z| width(&z.text, z.groesse, z.fett)).fold(0., f32::max) * 1.1;
        let kote = |t: &str| width(t, ANGABE, false) * 1.1 + 4.4;
        let kotenbreite = kote(&koten[0].1) + kote(&koten[1].1) + 2.;
        let hoch = |n: usize| 4.6 + SCHRITT * (n - 1) as f32;
        let ganz = vec2(breit(&zeilen).max(kotenbreite), hoch(zeilen.len()) + 5.);
        let platz = |g: Vec2, belegt: &[Rect]| crate::planblatt::platz(&poly, anker, g, belegt);
        let mut winkel = 0.;
        let (mitte, mit_koten) = match platz(ganz, &self.belegt) {
            Some(p) => (p, true),
            None => {
                // Der Rest steht als Zeile unter der Zeichnung.
                let rest: Vec<&str> = zeilen.iter().skip(1).map(|z| z.text.as_str()).collect();
                let [f, roh] = koten;
                let (okff, okrd) = (Angabe::Fertigboden.kuerzel(self.stil.sprachraum), Angabe::Rohdecke.kuerzel(self.stil.sprachraum));
                self.tabelle.push(format!("{}: {} · {okff} {} · {okrd} {}", r.titel(), rest.join(" · "), f.1, roh.1));
                self.kurz(Angabe::Fertigboden);
                self.kurz(Angabe::Rohdecke);
                zeilen.truncate(1);
                // Der Name steht waagerecht, sonst in zwei Zeilen, sonst
                // lotrecht. Im kleinsten Raum bleibt die Nummer.
                let mut wahl = vec![(vec![r.titel()], 0.)];
                if !r.nummer.is_empty() && !r.name.is_empty() {
                    wahl.push((vec![r.nummer.clone(), r.name.clone()], 0.));
                }
                wahl.push((vec![r.titel()], -std::f32::consts::FRAC_PI_2));
                if !r.nummer.is_empty() {
                    wahl.push((vec![r.nummer.clone()], 0.));
                }
                let mut da = None;
                'suche: for belegt in [&self.belegt[..], &[]] {
                    for (texte, w) in &wahl {
                        let fett = |t: &String| Zeile { text: t.clone(), groesse: RAUMNAME, fett: true };
                        let z: Vec<Zeile> = texte.iter().map(fett).collect();
                        let g = vec2(breit(&z), 4.4 * z.len() as f32);
                        if let Some(p) = platz(if *w == 0. { g } else { vec2(g.y, g.x) }, belegt) {
                            (zeilen, winkel) = (z, *w);
                            da = Some(p);
                            break 'suche;
                        }
                    }
                }
                (da.unwrap_or(anker), false)
            }
        };
        let g = if mit_koten { ganz } else { vec2(breit(&zeilen), 4.4 * zeilen.len() as f32) };
        let g = if winkel == 0. { g } else { vec2(g.y, g.x) };
        let von = self.d.marks.len();
        let mut y = mitte.y - g.y * 0.5 + 2.1;
        for z in &zeilen {
            let p = if winkel == 0. { pos2(mitte.x, y) } else { mitte };
            schrift(&mut self.d, p, z.text.clone(), z.groesse, z.fett, winkel);
            y += if z.groesse > ANGABE { 4.4 } else { SCHRITT };
        }
        if mit_koten {
            let mut x = mitte.x - kotenbreite * 0.5;
            for (stand, t) in koten {
                hoehe::dreieck(&mut self.d, &self.stil, pos2(x + 1.6, y + 1.8), *stand, true);
                let w = kote(t);
                schrift(&mut self.d, pos2(x + 4.0 + (w - 4.4) * 0.5, y + 0.5), t.clone(), ANGABE, false, 0.);
                x += w + 2.;
            }
        }
        mass::benannt(&mut self.d, von, format!("raum:{}", r.schluessel), anker);
        // Im rechteckigen Raum darf der Stempel überall stehen.
        let rahmen = Rect::from_points(&poly);
        let voll = f64::from(rahmen.area()) * (f64::from(self.stil.massstab) / 1000.).powi(2);
        if inhalt(&aus_kontur(&r.kontur)) > voll * 0.98 {
            self.d.spielraum(Spielraum::Raum(rahmen.shrink(0.8)));
        }
        self.belegt.push(Rect::from_center_size(mitte, g).expand(0.5));
    }
}
