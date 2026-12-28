//! Schreibt Stützen, Träger, Treppen, Schächte, Netzpunkte und Leitungen eines
//! Vorkommens. Steht an der Stelle schon ein gleiches Bauteil, gehört es ab
//! jetzt dazu. Gehört es einem Nachbarn, schließt das Vorkommen daran an.
use super::super::weitere::{anders, schacht_abbilden, treppe_abbilden};
use super::*;
use crate::{
    erschliessung::{Auftrag as Schachtauftrag, Bauteil as Anlage},
    treppe::Kennung,
};

fn ohne_zusatz(e: String) -> String {
    e.trim_end_matches("Keine Änderung.").trim_end().to_owned()
}

impl Werkbank {
    pub(super) fn weiteres(&mut self, s: Stand, soll: &Teil) -> R<Bindung> {
        if let (Some(b), Some(ist)) = (s.bisher, s.ist) {
            let gleich = anders(soll, ist);
            if b.anschluss && !gleich[0] {
                return Ok(b.clone());
            }
            if !b.anschluss {
                if gleich.contains(&true) || matches!(soll, Teil::Traeger(_)) {
                    self.weiteres_schreiben(&s, Some(&b.ziel), soll)?;
                }
                return Ok(s.eigene(b.ziel.clone()));
            }
        }
        if let Some(ziel) = self.vorhanden(&s, soll) {
            if self.vergeben(&ziel) || s.v.teile.values().any(|b| b.ziel == ziel) {
                return Ok(Bindung { ziel, anschluss: true, eigen: Felder::new() });
            }
            let ist = self.blick().weiteres(s.ix, &s.v.lage, &ziel, |z| s.v.nummer(z));
            let eigen = s.typ.teile.get(&s.nr).zip(ist).map(|(t, i)| unterschiede(t, &i)).unwrap_or_default();
            return Ok(Bindung { ziel, anschluss: false, eigen });
        }
        Ok(match self.weiteres_schreiben(&s, None, soll)? {
            Some(ziel) => s.eigene(ziel),
            None => Bindung::offen(),
        })
    }

    /// Bauteil gleicher Art, das schon an der Stelle steht.
    fn vorhanden(&self, s: &Stand, soll: &Teil) -> Option<Ziel> {
        let (lage, ix) = (&s.v.lage, s.ix);
        let nah = |a: Pt, b: Pt| a.dist(b) <= 1e-3;
        match soll {
            Teil::Stuetze(t) => {
                self.b.tragwerk.stuetze_an(ix, lage.punkt(t.fuss), crate::stuetze::GLEICH).map(|s| Ziel::Stuetze(s.id))
            }
            Teil::Traeger(t) => {
                let (a, b) = (lage.punkt(t.a), lage.punkt(t.b));
                let da = self.b.tragwerk.traeger.values().filter(|o| o.ebene == ix);
                let mut da = da.filter(|o| nah(o.a, a) && nah(o.b, b) || nah(o.a, b) && nah(o.b, a));
                da.next().map(|o| Ziel::Traeger(o.id))
            }
            Teil::Treppe(t) => {
                let (a, b) = (lage.punkt(t.start), lage.punkt(t.end));
                let mut laeufe = self.b.house.as_ref()?.laeufe(ix);
                laeufe.find(|o| nah(o.start, a) && nah(o.end, b)).map(|o| Ziel::Treppe(o.nr))
            }
            Teil::Schacht(a) => {
                // Ein Schacht von unten führt durch dieses Geschoss weiter.
                let hier = schacht_abbilden(a, ix as isize, |p| lage.punkt(p));
                let mut da = self.b.erschliessung.schaechte.values().filter(|o| o.angabe.von <= ix && ix <= o.angabe.bis);
                da.find(|o| {
                    let o = schacht_abbilden(&o.angabe, 0, |p| p);
                    o.kontur.len() == hier.kontur.len() && o.kontur.iter().zip(&hier.kontur).all(|(p, q)| nah(*p, *q))
                })
                .map(|o| Ziel::Schacht(o.id))
            }
            Teil::Netzpunkt(n) => self.b.network.punkt_an(n, ix, lage.punkt(n.ort())).map(Ziel::Netzpunkt),
            Teil::Leitung(l) => {
                let (a, b) = self.enden(s, l)?;
                let gleich = |l: &Leitung| (l.a, l.b) == (a, b) || (l.a, l.b) == (b, a);
                self.b.network.strecken().find(|(_, l)| gleich(l)).map(|(id, _)| Ziel::Leitung(id))
            }
            _ => None,
        }
    }
    fn enden(&self, s: &Stand, l: &Leitung) -> Option<(u32, u32)> {
        let ende = |nr: u32| match s.v.teile.get(&nr).map(|b| &b.ziel) {
            Some(Ziel::Netzpunkt(id)) => Some(*id),
            _ => None,
        };
        Some((ende(l.a)?, ende(l.b)?))
    }

    /// Schreibt das Bauteil neu oder an die Stelle von `da`. `None`, wenn es
    /// hier nicht möglich ist, dazu entsteht ein Hinweis.
    fn weiteres_schreiben(&mut self, s: &Stand, da: Option<&Ziel>, soll: &Teil) -> R<Option<Ziel>> {
        let (lage, ix) = (s.v.lage, s.ix);
        let p = |q: Pt| lage.punkt(q);
        let titel = soll.titel(s.nr);
        Ok(Some(match soll {
            Teil::Stuetze(t) => {
                let id = if let Some(Ziel::Stuetze(id)) = da { *id } else { self.b.tragwerk.naechste_stuetze() };
                let n = Stuetze { id, ebene: ix, fuss: p(t.fuss), drehung: lage.grad(t.drehung), ..t.as_ref().clone() };
                self.b.tragwerk.stuetzen.insert(id, n);
                Ziel::Stuetze(id)
            }
            Teil::Traeger(t) => {
                let id = if let Some(Ziel::Traeger(id)) = da { *id } else { self.b.tragwerk.naechster_traeger() };
                let (a, b) = (p(t.a), p(t.b));
                let stuetze = |nr: Option<u32>, ort: Pt| match nr.and_then(|nr| s.v.teile.get(&nr)).map(|b| &b.ziel) {
                    Some(Ziel::Stuetze(id)) => Some(*id),
                    _ => self.b.tragwerk.stuetze_an(ix, ort, crate::stuetze::GLEICH).map(|s| s.id),
                };
                let (von, bis) = (stuetze(t.von, a), stuetze(t.bis, b));
                let n = Traeger { id, ebene: ix, a, b, von, bis, ..t.as_ref().clone() };
                self.b.tragwerk.traeger.insert(id, n);
                Ziel::Traeger(id)
            }
            Teil::Treppe(t) => {
                if !lage.rechtwinklig() {
                    self.hinweis(format!("{}: {titel} entfällt. Treppen laufen entlang der x- oder y-Achse, das Vorkommen um ein Vielfaches von 90° drehen.", s.v.name));
                    return Ok(None);
                }
                let oben = ix + 1 < ebenen(&self.b);
                let Some(h) = self.b.house.as_mut().filter(|_| oben) else {
                    self.hinweis(format!("{}: {titel} braucht ein Geschoss darüber. Es anlegen und den Typ erneut anwenden.", s.v.name));
                    return Ok(None);
                };
                let nr = if let Some(Ziel::Treppe(nr)) = da { *nr } else { h.freie_nr(ix) };
                let mut n = treppe_abbilden(t, lage.gespiegelt, p);
                (n.lower, n.nr) = (ix, nr);
                h.set_stair(Kennung { lower: ix, nr }, Some(n));
                Ziel::Treppe(nr)
            }
            Teil::Schacht(a) => {
                let angabe = schacht_abbilden(a, ix as isize, p);
                if angabe.bis >= ebenen(&self.b) {
                    self.hinweis(format!("{}: {titel} führt über mehr Geschosse, als hier darüber liegen. Sie anlegen und den Typ erneut anwenden.", s.v.name));
                    return Ok(None);
                }
                let bauteil = if let Some(Ziel::Schacht(id)) = da { Some(Anlage::Schacht(*id)) } else { None };
                let e = Schachtauftrag::Schacht { bauteil, angabe }.anwenden(&self.b);
                e.map_err(|e| format!("{titel}: {}", ohne_zusatz(e)))?.eintragen(&mut self.b);
                let id = match bauteil {
                    Some(Anlage::Schacht(id)) => id,
                    _ => self.b.erschliessung.schaechte.keys().next_back().copied().ok_or("Der Schacht fehlt.")?,
                };
                Ziel::Schacht(id)
            }
            Teil::Netzpunkt(n) => {
                let id = if let Some(Ziel::Netzpunkt(id)) = da { Some(*id) } else { None };
                let bauteil = n.anker().and_then(|nr| match s.v.teile.get(&nr)?.ziel {
                    Ziel::Bauteil(id) => Some(id),
                    _ => None,
                });
                Ziel::Netzpunkt(self.b.network.punkt_schreiben(id, n, ix, p(n.ort()), bauteil))
            }
            Teil::Leitung(l) => {
                let Some((a, b)) = self.enden(s, l) else {
                    self.hinweis(format!("{}: {titel} entfällt, weil ein Anschluss dazu fehlt.", s.v.name));
                    return Ok(None);
                };
                let id = if let Some(Ziel::Leitung(id)) = da { Some(*id) } else { None };
                Ziel::Leitung(self.b.network.strecke_schreiben(id, Leitung { a, b, ..*l }))
            }
            _ => return Ok(None),
        }))
    }

    /// Nimmt eines dieser Bauteile aus dem Projekt.
    pub(super) fn weiteres_entfernen(&mut self, ix: usize, ziel: &Ziel) -> R<()> {
        match ziel {
            Ziel::Stuetze(id) => {
                self.b.tragwerk.stuetzen.remove(id);
                for t in self.b.tragwerk.traeger.values_mut() {
                    for ende in [&mut t.von, &mut t.bis] {
                        if *ende == Some(*id) {
                            *ende = None;
                        }
                    }
                }
            }
            Ziel::Traeger(id) => {
                self.b.tragwerk.traeger.remove(id);
            }
            Ziel::Treppe(nr) => {
                if let Some(h) = &mut self.b.house {
                    h.set_stair(Kennung { lower: ix, nr: *nr }, None);
                }
            }
            Ziel::Schacht(id) if self.b.erschliessung.schaechte.contains_key(id) => {
                let e = Schachtauftrag::Entfernen { bauteil: Anlage::Schacht(*id) }.anwenden(&self.b);
                e.map_err(ohne_zusatz)?.eintragen(&mut self.b);
            }
            Ziel::Netzpunkt(id) => self.b.network.punkt_entfernen(*id),
            Ziel::Leitung(id) => self.b.network.strecke_entfernen(*id),
            _ => {}
        }
        Ok(())
    }
}
