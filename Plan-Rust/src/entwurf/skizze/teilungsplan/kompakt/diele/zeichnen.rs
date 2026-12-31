//! Aus einem Vorschlag echte Wandachsen erzeugen. Jede Innentür gehört
//! zur Diele und genau einem Zimmer. Die Nummer des Zimmers wird nach
//! der Raumerkennung noch einmal über die Lage der Tür geprüft.
use super::*;
use crate::entwurf::varianten::near_edge;
struct Bau<'a> {
    bezug: &'a Eingangsseite,
    v: &'a Vorlage,
    skizze: Sketch,
    zugang: Vec<(usize, Pt)>,
}
impl Bau<'_> {
    fn wand(&mut self, a: Pt, b: Pt) -> usize {
        let j = self.skizze.lines.inside.len();
        self.skizze
            .lines
            .inside
            .push([self.v.bildpunkt(a), self.v.bildpunkt(b)]);
        j
    }
    fn tuer(&mut self, zimmer: usize, wand: usize, m: Pt, innen: Pt) -> R<()> {
        let paar = self.skizze.lines.inside[wand];
        let [a, b] = paar.map(|p| self.v.world(p));
        let t = a.dist(m) / a.dist(b);
        let pixel = self.bezug.breite / self.skizze.wandmass(paar)?;
        let u = b - a;
        let rueckwaerts = (u.x * innen.y - u.y * innen.x) < 0.;
        let id = self.skizze.lines.cuts.len();
        self.skizze
            .lines
            .cuts
            .push((self.skizze.lines.ring.len() + wand, t, pixel, false));
        // Der Flügel öffnet in das betreffende Zimmer. Die Tür der
        // gegenüberliegenden Reihe schwingt in die Gegenrichtung.
        if rueckwaerts {
            self.skizze.profile.insert(
                id,
                Profil {
                    richtung_wechseln: true,
                    ..Profil::standard(false)
                },
            );
        }
        self.zugang.push((zimmer, m));
        Ok(())
    }
}
impl Folge {
    pub(super) fn umsetzen(&self, s: &Suche<'_>, a: &Eingangsseite) -> R<Variante> {
        let c = &self.schnitt;
        let t = a.wand;
        let mut bau = Bau {
            bezug: a,
            v: s.v,
            skizze: s.basis.clone(),
            zugang: Vec::new(),
        };
        let x = if c.ende.is_some() {
            c.laenge + 0.5 * t
        } else {
            a.lang + a.rand
        };
        let oben = c.tiefe[0] + 0.5 * t;
        let unten = a.breit - c.tiefe[1] - 0.5 * t;
        if let Some(nr) = c.ende {
            let wand = if c.seiten[0] < c.laenge - 1e-6 {
                bau.wand(a.punkt(x, oben), a.punkt(x, unten))
            } else {
                bau.wand(a.punkt(x, -a.rand), a.punkt(x, a.breit + a.rand))
            };
            bau.tuer(nr, wand, a.punkt(x, (oben + unten) * 0.5), a.x)?;
        }
        for (i, &y) in [oben, unten].iter().enumerate() {
            let rand = if i == 0 { -a.rand } else { a.breit + a.rand };
            let richtung = if i == 0 { -1. } else { 1. };
            let wand = bau.wand(a.punkt(-a.rand, y), a.punkt(x, y));
            let bis = if c.seiten[i] < c.laenge - 1e-6 {
                let ende = c.seiten[i] + 0.5 * t;
                bau.wand(a.punkt(ende, rand), a.punkt(ende, y));
                ende
            } else {
                x
            };
            let mut start = 0.;
            for (j, &nr) in self.reihe[i].iter().enumerate() {
                let ende = start + self.breite[nr];
                let links = if j == 0 { -a.rand } else { start - 0.5 * t };
                let rechts = if j + 1 == self.reihe[i].len() {
                    bis
                } else {
                    ende + 0.5 * t
                };
                if j > 0 {
                    bau.wand(a.punkt(links, rand), a.punkt(links, y));
                }
                let mut mitte = 0.5 * (start + ende);
                if let Some(q) = c.tasche.filter(|q| q.gross == nr) {
                    let (seite, vor, grenze, mitte_klein) = if self.links {
                        mitte += (q.breite + t) * 0.5;
                        (links, start + q.breite, 1., start + 0.5 * q.breite)
                    } else {
                        mitte -= (q.breite + t) * 0.5;
                        (rechts, ende - q.breite, -1., ende - 0.5 * q.breite)
                    };
                    let ecke = vor + grenze * t * 0.5;
                    let hoehe = y + richtung * (t + q.tiefe);
                    bau.wand(a.punkt(ecke, y), a.punkt(ecke, hoehe));
                    bau.wand(a.punkt(ecke, hoehe), a.punkt(seite, hoehe));
                    bau.tuer(q.klein, wand, a.punkt(mitte_klein, y), a.y * richtung)?;
                }
                bau.tuer(nr, wand, a.punkt(mitte, y), a.y * richtung)?;
                start = ende + t;
            }
        }
        if !bau
            .skizze
            .lines
            .inside
            .iter()
            .all(|&w| s.basis.wand_frei(s.v, s.aussen, w, None))
        {
            return Err("Freiraum an der Fassade prüfen.".into());
        }
        let mut skizze = bau.skizze;
        let (d, raeume) = skizze.grundriss(s.v)?;
        let n = s.wuensche.len();
        if raeume.len() != n || bau.zugang.len() + 1 != n || !tueren::frei(&d) {
            return Err("Türflügel oder Raumzahl prüfen.".into());
        }
        let seiten = |p: Pt| {
            raeume
                .iter()
                .enumerate()
                .filter(|(_, r)| near_edge(p, &r.achsen))
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        let start = seiten(a.eingang);
        let &[flur] = start.as_slice() else {
            return Err("Zugang an der Diele prüfen.".into());
        };
        let mut ort = vec![None; n];
        ort[c.flur] = Some(flur);
        for (nr, p) in bau.zugang {
            let seiten = seiten(p);
            if seiten.len() != 2 || !seiten.contains(&flur) {
                return Err("Zimmer an der Diele prüfen.".into());
            }
            ort[nr] = seiten.into_iter().find(|&j| j != flur);
        }
        let mut belegt = vec![false; n];
        let mut fehler = 0.;
        let mut nutzung = 0.;
        let mut trifft = true;
        for (nr, j) in ort.into_iter().enumerate() {
            let j = j.ok_or("Raum fehlt.")?;
            if belegt[j] {
                return Err("Raum doppelt zugeordnet.".into());
            }
            belegt[j] = true;
            let name = &s.wuensche[nr].0;
            let r = &raeume[j];
            if skizze.soll[nr] > 0. {
                let delta = r.flaeche - skizze.soll[nr];
                fehler += (delta / skizze.soll[nr]).powi(2);
                trifft &= delta.abs() < 0.005;
            }
            nutzung += formwert(r, name, &d);
            skizze.labels.push((s.v.bildpunkt(r.mitte), name.clone()));
        }
        Ok(Variante {
            skizze,
            flaechenfehler: fehler,
            ordnung: fehler + nutzung,
            trifft,
            ziel: Vec::new(),
        })
    }
}
