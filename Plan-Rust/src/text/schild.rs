//! PLN-07 · Beschriftungen in einer fertigen Zeichnung erkennen, benennen und
//! mit ihrer Handlage verbinden. Bildschirm ([`super::bildschirm`]) und Papier
//! ([`super::papierbild`]) liefern dieselben [`Teil`]e und bekommen dieselben
//! Plätze zurück. Kein Fachmodul braucht eine eigene Platzsuche.
use super::anordnung::{anordnen, Feld, Linie, Platz, Regeln, Schild, Spielraum};
use super::Texte;
use crate::kern::Pt;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

/// Zeichnung, in der eine Handlage gilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Ansicht {
    Grundriss { ebene: usize },
    /// Schnitt A–A. x ist der Weg ab dem Anfang der Schnittlinie, y die
    /// absolute Höhe.
    Schnitt,
    /// DET-06: Anschlussdetail eines Fensters. Nullpunkt ist der Ursprung der
    /// Detailstufe, y zeigt auf dem Blatt nach unten. Schrift ist auf dem
    /// Papier immer gleich groß, deshalb gilt eine Lage für einen Maßstab.
    Detail {
        fenster: u32,
        /// Stelle in [`crate::detail::CUTS`].
        schnitt: usize,
        massstab: u32,
    },
}

/// Von Hand versetzte Beschriftung. Gespeichert ist nur die Lage. Der Text
/// kommt immer aus dem Modell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handlage {
    pub ansicht: Ansicht,
    /// Kennung der Beschriftung, etwa „mass:12“ oder „raum:…“.
    pub schild: String,
    /// Bezugspunkt beim Versetzen, in Metern. Trennt gleiche Kennungen.
    pub anker: Pt,
    /// Mitte des Texts in Metern.
    pub ort: Pt,
}
impl Handlage {
    pub fn pruefen(&self) -> Result<(), String> {
        let ok = |p: Pt| p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5;
        if self.schild.trim().is_empty() || self.schild.chars().count() > 200 {
            return Err("Die Kennung der Beschriftung fehlt.".into());
        }
        if !ok(self.anker) || !ok(self.ort) {
            return Err("Die Beschriftung liegt außerhalb des Plans.".into());
        }
        Ok(())
    }
}

/// Bildkoordinaten der Zeichnung: Lage des Modellursprungs und Einheiten je
/// Meter. Im Schnitt ist die Einheit in y negativ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Abbildung {
    pub null: Pos2,
    pub je_m: Vec2,
}
impl Abbildung {
    pub fn bild(&self, p: Pt) -> Pos2 {
        pos2(
            (self.null.x as f64 + p.x * self.je_m.x as f64) as f32,
            (self.null.y as f64 + p.y * self.je_m.y as f64) as f32,
        )
    }
    pub fn modell(&self, p: Pos2) -> Pt {
        Pt::new(
            (p.x - self.null.x) as f64 / self.je_m.x as f64,
            (p.y - self.null.y) as f64 / self.je_m.y as f64,
        )
    }
}

/// Handlagen, die für eine Zeichnung gelten.
#[derive(Clone, Copy)]
pub(crate) struct Hand<'a> {
    pub ansicht: Ansicht,
    pub texte: &'a Texte,
    pub abbildung: Abbildung,
}

/// Name für einen Abschnitt der Zeichenliste. Ohne Namen gilt der Text selbst
/// als Kennung.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub von: usize,
    pub bis: usize,
    pub schluessel: String,
    pub anker: Option<Pos2>,
    pub fest: bool,
    /// Kein Platz an der Ausgangslage, siehe [`Schild::eng`].
    pub eng: bool,
    pub spiel: Spielraum,
    /// Eigene Hinweislinie des Zeichners. Sie entfällt, sobald der Text
    /// wandert.
    pub faden: Option<usize>,
    /// Anzahl der Elemente dieser Linie, etwa bei Lücken für andere Schrift.
    pub fadenteile: usize,
}
impl Name {
    pub fn neu(von: usize, bis: usize, schluessel: impl Into<String>, anker: Option<Pos2>) -> Self {
        Self { von, bis, schluessel: schluessel.into(), anker, fest: false, eng: false, spiel: Spielraum::Frei, faden: None, fadenteile: 1 }
    }
}

/// Ein Element der Zeichenliste, reduziert auf das Nötige.
pub(crate) enum Teil<'a> {
    /// Textfeld ohne Rand, Schriftgröße und Inhalt.
    Text(Feld, f32, &'a str),
    /// Gefüllte kleine Fläche, möglicher Grund eines Texts.
    Grund(Rect),
    Kreis(Pos2, f32),
    /// Freizuhaltende Fläche ohne eigenen Text.
    Sperre(Rect),
    Sonst,
}

/// Beschriftung nach der Anordnung, für Auswahl, Agent und Tests.
#[derive(Clone, Debug)]
pub(crate) struct Sichtbar {
    pub schluessel: Option<String>,
    pub text: String,
    pub feld: Feld,
    /// Bezugspunkt und Mitte in Modellmetern, falls die Ansicht eine
    /// Abbildung kennt.
    pub anker: Pt,
    pub ort: Pt,
    /// Nummer der Handlage.
    pub hand: Option<u32>,
    pub frei: bool,
}

pub(crate) struct Block<'a> {
    /// Elemente, die mit dem Text wandern: Zeilen und ihr Grund.
    pub teile: Vec<usize>,
    pub grund: bool,
    pub feld: Feld,
    pub zeilen: Vec<&'a str>,
    pub schluessel: Option<String>,
    /// Nummer in der Liste der Namen.
    pub name: Option<usize>,
    pub anker: Option<Pos2>,
    pub fest: bool,
    pub eng: bool,
    pub spiel: Spielraum,
    /// Elemente der eigenen Hinweislinie.
    pub faden: std::ops::Range<usize>,
    fs: f32,
}

/// Dezimalzahlen werden zu „#“. So bleibt die Kennung gleich, wenn sich der
/// Wert ändert. Ganze Zahlen wie in „BA 2“ unterscheiden weiter.
fn kennung(zeilen: &[&str]) -> Option<String> {
    let mut out = String::from("text:");
    let mut buchstaben = false;
    for (i, z) in zeilen.iter().enumerate() {
        if i > 0 {
            out.push('|');
        }
        let c: Vec<char> = z.trim().chars().collect();
        let mut k = 0;
        while k < c.len() {
            if c[k].is_ascii_digit() {
                let von = k;
                while k < c.len() && (c[k].is_ascii_digit() || (matches!(c[k], ',' | '.') && c.get(k + 1).is_some_and(char::is_ascii_digit))) {
                    k += 1;
                }
                let zahl: String = c[von..k].iter().collect();
                if zahl.contains([',', '.']) {
                    out.push('#')
                } else {
                    out.push_str(&zahl)
                }
            } else {
                buchstaben |= c[k].is_alphabetic();
                out.push(c[k]);
                k += 1;
            }
        }
    }
    // Eine nackte Zahl steht zu oft im Plan, um sie wiederzufinden.
    (buchstaben && out.chars().count() <= 200).then_some(out)
}

/// Maße und Koten vor Raumstempeln vor allen übrigen Texten.
fn rang(b: &Block) -> u8 {
    let zahl = |z: &&str| {
        z.chars().any(|c| c.is_ascii_digit()) && z.chars().all(|c| c.is_ascii_digit() || " ,.+-−±–×m".contains(c))
    };
    if b.zeilen.iter().all(zahl) {
        0
    } else if b.schluessel.as_deref().is_some_and(|s| s.starts_with("raum:")) {
        1
    } else {
        2
    }
}

pub(crate) fn vereint(a: &Feld, b: &Feld) -> Feld {
    if (a.winkel - b.winkel).abs() > 1e-3 {
        let r = a.rahmen().union(b.rahmen());
        return Feld::neu(r.center(), r.size() * 0.5);
    }
    let u = Vec2::angled(a.winkel);
    let v = vec2(-u.y, u.x);
    let mut r = Rect::NOTHING;
    for f in [a, b] {
        let d = f.mitte - a.mitte;
        r = r.union(Rect::from_center_size(pos2(d.dot(u), d.dot(v)), f.halb * 2.));
    }
    let c = r.center();
    Feld { mitte: a.mitte + u * c.x + v * c.y, halb: r.size() * 0.5, winkel: a.winkel }
}

/// Steht `b` als nächste Zeile unter oder über `a`?
fn folgezeile(a: &Feld, fa: f32, b: &Feld, fb: f32) -> bool {
    if (a.winkel - b.winkel).abs() > 1e-3 {
        return false;
    }
    let u = Vec2::angled(a.winkel);
    let v = vec2(-u.y, u.x);
    let d = b.mitte - a.mitte;
    let abstand = d.dot(v).abs() - a.halb.y - b.halb.y;
    let fs = fa.max(fb);
    abstand >= -0.15 * fs && abstand < 0.55 * fs && d.dot(u).abs() < a.halb.x.max(b.halb.x) + 0.1 * fs
}

/// Fasst Zeilen und Hintergründe zu Beschriftungen zusammen.
pub(crate) fn bloecke<'a>(teile: &[Teil<'a>], namen: &[Name]) -> Vec<Block<'a>> {
    let mut zu: Vec<Option<usize>> = vec![None; teile.len()];
    for (n, name) in namen.iter().enumerate() {
        // Innere Abschnitte sind zuerst eingetragen und behalten Vorrang.
        for z in zu.iter_mut().take(name.bis.min(teile.len())).skip(name.von) {
            z.get_or_insert(n);
        }
    }
    let mut out: Vec<Block> = Vec::new();
    // Block je Name, damit alle Zeilen eines Namens zusammenbleiben.
    let mut je_name: Vec<Option<usize>> = vec![None; namen.len()];
    // Zuletzt gelesener Text mit Block und Index.
    let mut davor: Option<(usize, usize)> = None;
    for (i, t) in teile.iter().enumerate() {
        if let Teil::Sperre(r) = t {
            out.push(Block {
                teile: Vec::new(),
                grund: false,
                feld: Feld::neu(r.center(), r.size() * 0.5),
                zeilen: Vec::new(),
                schluessel: None,
                name: None,
                anker: None,
                fest: true,
                eng: false,
                spiel: Spielraum::Frei,
                faden: 0..0,
                fs: 0.,
            });
            continue;
        }
        let Teil::Text(feld, fs, text) = t else { continue };
        if text.trim().is_empty() || feld.halb.x <= 0. {
            continue;
        }
        let name = zu[i];
        let einzeln = name.is_some_and(|n| namen[n].fest);
        let grund = (i.saturating_sub(3)..i).rev().find(|&k| {
            zu[k] == name
                && match &teile[k] {
                    Teil::Grund(r) => {
                        let f = feld.rahmen();
                        r.contains(feld.mitte) && r.width() < f.width() + 8. * fs && r.height() < f.height() + 8. * fs
                    }
                    _ => false,
                }
        });
        let kreis = (i.saturating_sub(2)..i).any(|k| match &teile[k] {
            Teil::Kreis(c, r) => c.distance(feld.mitte) < 0.45 * r && *r < 6. * fs,
            _ => false,
        });
        let block = match name.filter(|_| !einzeln) {
            Some(n) => je_name[n],
            None => davor.and_then(|(b, k)| {
                let gleich = out[b].schluessel.is_none() && zu[k] == name && !out[b].fest && !einzeln && !kreis;
                let nahe = i - k <= 2 && (grund.is_none() || out[b].teile.contains(&grund.unwrap_or(usize::MAX)));
                let Teil::Text(vor, vfs, _) = &teile[k] else { return None };
                (gleich && nahe && folgezeile(vor, *vfs, feld, *fs)).then_some(b)
            }),
        };
        let b = match block {
            Some(b) => {
                let x = &mut out[b];
                x.feld = vereint(&x.feld, feld);
                x.zeilen.push(text);
                x.fs = x.fs.max(*fs);
                b
            }
            None => {
                out.push(Block {
                    teile: Vec::new(),
                    grund: false,
                    feld: *feld,
                    zeilen: vec![text],
                    schluessel: name.filter(|_| !einzeln).map(|n| namen[n].schluessel.clone()).filter(|s| !s.is_empty()),
                    name: name.filter(|_| !einzeln),
                    anker: name.and_then(|n| namen[n].anker),
                    fest: einzeln || kreis || (name.is_none() && text.trim().chars().count() < 2),
                    eng: name.is_some_and(|n| namen[n].eng),
                    spiel: name.map_or(Spielraum::Frei, |n| namen[n].spiel),
                    faden: name.and_then(|n| Some(namen[n].faden?..namen[n].faden? + namen[n].fadenteile)).unwrap_or(0..0),
                    fs: *fs,
                });
                out.len() - 1
            }
        };
        if let Some(n) = name.filter(|_| !einzeln) {
            je_name[n] = Some(b);
        }
        if let Some(g) = grund.filter(|g| !out[b].teile.contains(g)) {
            if let Teil::Grund(r) = &teile[g] {
                // Der Grund eines ungedrehten Schilds gehört zum Feld.
                if feld.winkel.abs() < 1e-3 {
                    out[b].feld = vereint(&out[b].feld, &Feld::neu(r.center(), r.size() * 0.5));
                }
            }
            out[b].teile.push(g);
            out[b].grund = true;
        }
        out[b].teile.push(i);
        davor = Some((b, i));
    }
    for b in &mut out {
        if b.schluessel.is_none() && !b.fest {
            b.schluessel = kennung(&b.zeilen);
        }
    }
    out
}

/// Gleiche Kennungen unterscheidet der Bezugspunkt. Bis zu dieser Entfernung
/// in Metern gilt eine Handlage noch für ein verschobenes Bauteil.
const FANG: f64 = 3.;

/// Handlage je Block als Nummer und Mitte im Modell.
fn zuordnen(bloecke: &[Block], hand: Option<&Hand>) -> Vec<Option<(u32, Pt)>> {
    let mut out = vec![None; bloecke.len()];
    let Some(h) = hand else { return out };
    for (&id, l) in h.texte.lagen.iter().filter(|(_, l)| l.ansicht == h.ansicht) {
        let gleich: Vec<usize> = (0..bloecke.len())
            .filter(|&i| bloecke[i].schluessel.as_deref() == Some(l.schild.as_str()) && out[i].is_none())
            .collect();
        let weit = |i: usize| h.abbildung.modell(bloecke[i].anker.unwrap_or(bloecke[i].feld.mitte)).dist(l.anker);
        let Some(&best) = gleich.iter().min_by(|a, b| weit(**a).total_cmp(&weit(**b))) else { continue };
        if gleich.len() == 1 || weit(best) <= FANG {
            out[best] = Some((id, l.ort));
        }
    }
    out
}

pub(crate) struct Ordnung<'a> {
    pub bloecke: Vec<Block<'a>>,
    pub plaetze: Vec<Platz>,
    pub schilder: Vec<Sichtbar>,
}

/// Erkennt alle Beschriftungen einer Zeichnung und ordnet sie an. Außerhalb
/// von `sicht` zählen nur Texte, die von Hand versetzt sind.
pub(crate) fn ordnen<'a>(
    teile: &[Teil<'a>],
    namen: &[Name],
    hand: Option<&Hand>,
    regeln: &Regeln,
    sicht: Option<Rect>,
    linien: impl FnOnce() -> Vec<Linie>,
) -> Ordnung<'a> {
    let bloecke = bloecke(teile, namen);
    let lagen = zuordnen(&bloecke, hand);
    let (bloecke, lagen): (Vec<Block>, Vec<_>) = bloecke
        .into_iter()
        .zip(lagen)
        .filter(|(b, l)| l.is_some() || sicht.is_none_or(|s| b.feld.rahmen().intersects(s)))
        .unzip();
    let schilder: Vec<Schild> = bloecke
        .iter()
        .zip(&lagen)
        .map(|(b, l)| Schild {
            feld: b.feld,
            anker: b.anker,
            hand: l.zip(hand).map(|((_, ort), h)| h.abbildung.bild(ort)),
            rang: rang(b),
            fest: b.fest,
            eng: b.eng,
            spiel: b.spiel,
        })
        .collect();
    let plaetze = anordnen(&schilder, regeln, linien);
    let sichtbar = bloecke
        .iter()
        .zip(&plaetze)
        .zip(&lagen)
        .filter(|((b, _), _)| !b.zeilen.is_empty())
        .map(|((b, p), l)| {
            let m = |q: Pos2| hand.map_or(Pt::new(q.x as f64, q.y as f64), |h| h.abbildung.modell(q));
            Sichtbar {
                schluessel: b.schluessel.clone(),
                text: b.zeilen.join("\n"),
                feld: Feld { mitte: p.mitte, ..b.feld },
                anker: m(b.anker.unwrap_or(b.feld.mitte)),
                ort: m(p.mitte),
                hand: l.map(|l| l.0),
                frei: p.frei,
            }
        })
        .collect();
    Ordnung { bloecke, plaetze, schilder: sichtbar }
}

/// „1 Raum“, „3 Räume“: Anzahl mit Einzahl oder Mehrzahl.
pub(crate) fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(x: f32, y: f32, t: &str) -> Teil<'_> {
        Teil::Text(Feld::neu(pos2(x, y), vec2(t.chars().count() as f32, 1.)), 2., t)
    }

    #[test]
    fn kennung_uebersteht_einen_neuen_wert() {
        assert_eq!(kennung(&["Küche", "12,40 m²"]), kennung(&["Küche", "13,05 m²"]));
        assert_eq!(kennung(&["Küche", "12,40 m²"]).unwrap(), "text:Küche|# m²");
        // Ganze Zahlen sind Namen.
        assert_ne!(kennung(&["BA 1"]), kennung(&["BA 2"]));
        assert_eq!(kennung(&["3,45"]), None);
    }

    #[test]
    fn zeilen_grund_und_kreis() {
        let teile = [
            Teil::Grund(Rect::from_center_size(pos2(0., 1.25), vec2(16., 6.))),
            text(0., 0., "Küche"),
            text(0., 2.5, "12,40 m²"),
            Teil::Sonst,
            text(0., 40., "Bad"),
            Teil::Kreis(pos2(60., 0.), 4.),
            text(60., 0., "A1"),
        ];
        let b = bloecke(&teile, &[]);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].teile, [0, 1, 2]);
        assert_eq!(b[0].zeilen, ["Küche", "12,40 m²"]);
        assert!(b[0].grund && !b[1].grund);
        // Der Achsname in der Blase bleibt, wo er ist.
        assert!(b[2].fest && !b[0].fest);
    }

    #[test]
    fn handlage_findet_das_naechste_gleiche_schild() {
        let teile = [text(0., 0., "Tür T30"), Teil::Sonst, Teil::Sonst, text(100., 0., "Tür T30")];
        let b = bloecke(&teile, &[]);
        let abbildung = Abbildung { null: Pos2::ZERO, je_m: vec2(10., 10.) };
        let mut texte = Texte::default();
        let mut setzen = |anker: Pt| {
            let l = Handlage { ansicht: Ansicht::Schnitt, schild: "text:Tür T30".into(), anker, ort: Pt::new(1., 1.) };
            texte.lagen.insert(1, l);
            zuordnen(&b, Some(&Hand { ansicht: Ansicht::Schnitt, texte: &texte, abbildung }))
        };
        // Bezug bei 9 m: Das Schild bei 10 m liegt am nächsten.
        assert_eq!(setzen(Pt::new(9., 0.)), [None, Some((1, Pt::new(1., 1.)))]);
        // Bezug bei 5 m: Beide sind weiter als 3 m entfernt.
        assert_eq!(setzen(Pt::new(5., 0.)), [None, None]);
    }

    #[test]
    fn einzahl_und_mehrzahl() {
        assert_eq!(anzahl(1, "Raum", "Räume"), "1 Raum");
        assert_eq!(anzahl(0, "Raum", "Räume"), "0 Räume");
        assert_eq!(anzahl(2, "Raum", "Räume"), "2 Räume");
    }
}
