//! Legt einen Typ aus vorhandenen Bauteilen, Räumen oder einem Geschoss an.
//! Das Vorbild wird dabei zum ersten Vorkommen und bleibt unverändert.
use super::lesen::Blick;
use super::schreiben::Werkbank;
use super::*;
use crate::{gelaende::contains_path, raumdaten::stelle};

/// Woraus der Typ entsteht oder was zu einem Typ dazukommt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Auswahl {
    /// Bauteile. Eine Wand kann mit nur einem Abschnitt dazugehören.
    stuecke: Vec<Stueck>,
    moebel: Vec<String>,
    ausbau: Vec<u32>,
    raeume: Vec<Pt>,
    /// Stützen, Träger, Treppen, Schächte, Netzpunkte und Leitungen.
    weitere: Vec<Ziel>,
    hinweise: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
struct Stueck {
    id: u32,
    /// Achsabschnitt der Wand, wenn sie nicht ganz dazugehört.
    abschnitt: Option<(Pt, Pt)>,
}

/// Liegt der Punkt im Rechteck um die Achsen, den Rand eingeschlossen?
fn im_rahmen((lo, hi): (Pt, Pt), p: Pt) -> bool {
    let t = 1e-3;
    p.x >= lo.x - t && p.x <= hi.x + t && p.y >= lo.y - t && p.y <= hi.y + t
}
fn rahmen(punkte: impl Iterator<Item = Pt>) -> Option<(Pt, Pt)> {
    punkte.fold(None, |r, p| {
        let (l, h) = r.unwrap_or((p, p));
        Some((Pt::new(l.x.min(p.x), l.y.min(p.y)), Pt::new(h.x.max(p.x), h.y.max(p.y))))
    })
}
/// Maßketten ohne Bindung, deren Enden beide im Rahmen liegen.
fn masse_im<'a>(b: Blick<'a>, ix: usize, r: (Pt, Pt)) -> impl Iterator<Item = u32> + 'a {
    let doc = plan(b.d, b.b, ix);
    let frei = move |i: &&Item| i.kind == Kind::Dim && !b.b.constraints.gebunden(i.id);
    doc.items.iter().filter(frei).filter(move |i| im_rahmen(r, i.a) && im_rahmen(r, i.b)).map(|i| i.id)
}

fn raum_um<'a>(raeume: &'a [crate::raeume::Raum], p: Pt) -> Option<&'a crate::raeume::Raum> {
    raeume.iter().filter(|r| r.innen && contains_path(&r.punkte, &[p])).min_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
}

impl Auswahl {
    pub fn bauteile(b: Blick, ix: usize, ids: &[u32], moebel: &[String], ausbau: &[u32]) -> R<Self> {
        let doc = plan(b.d, b.b, ix);
        let ids: BTreeSet<u32> = ids.iter().copied().collect();
        let mut alle = BTreeSet::new();
        for id in ids {
            let i = finde(doc, id).ok_or_else(|| format!("Bauteil {id} gibt es im {} nicht.", b.b.level_name(ix)))?;
            if i.kind == Kind::Dim && b.b.constraints.gebunden(id) {
                return Err(format!("Maß {id} hält eine Bindung im Projekt. Sie zuerst lösen oder das Maß auslassen."));
            }
            // Eine Öffnung bringt ihre Wand mit.
            if i.kind.is_opening() {
                alle.insert(i.host);
            }
            alle.insert(id);
        }
        let token = b.b.identity.part("storey", ix);
        for id in moebel {
            if !b.b.volumes.furniture.iter().any(|m| m.id == *id && m.level == token) {
                return Err(format!("Ein gewähltes Möbel steht nicht im {}.", b.b.level_name(ix)));
            }
        }
        for id in ausbau {
            if b.b.ausbau.get(*id).is_none_or(|a| a.ebene != ix) {
                return Err(format!("Der Innenausbau A-{id:02} liegt nicht im {}.", b.b.level_name(ix)));
            }
        }
        let stuecke = alle.into_iter().map(|id| Stueck { id, abschnitt: None }).collect();
        Ok(Self { stuecke, moebel: moebel.to_vec(), ausbau: ausbau.to_vec(), ..Self::default() })
    }
    /// Umgebendes Rechteck der gewählten Bauteile.
    pub fn umriss(&self, doc: &Doc) -> Option<(Pt, Pt)> {
        let enden = |s: &Stueck| s.abschnitt.or_else(|| finde(doc, s.id).map(|i| (i.a, i.b)));
        rahmen(self.stuecke.iter().filter_map(enden).flat_map(|(a, e)| [a, e]))
    }
    /// Nimmt Stützen, Träger, Treppen, Schächte, Leitungen und Maße im
    /// Rechteck dazu.
    pub fn weitere_im(&mut self, b: Blick, ix: usize, r: (Pt, Pt)) {
        let darin = |p: Pt| im_rahmen(r, p);
        self.weitere = b.weitere_im(ix, darin, darin);
        let schon: BTreeSet<u32> = self.stuecke.iter().map(|s| s.id).collect();
        let masse = masse_im(b, ix, r).filter(|id| !schon.contains(id));
        self.stuecke.extend(masse.map(|id| Stueck { id, abschnitt: None }));
    }

    /// Räume um die Punkte: ihre Wände, soweit sie den Raum begrenzen, die
    /// Öffnungen darin und alles, was in den Räumen steht.
    pub fn raeume(b: Blick, ix: usize, punkte: &[Pt]) -> R<Self> {
        let doc = plan(b.d, b.b, ix);
        let alle = crate::raeume::im_modell(doc, b.b);
        let mut raeume: Vec<&crate::raeume::Raum> = Vec::new();
        for p in punkte {
            let r = raum_um(&alle, *p).ok_or_else(|| {
                format!("Bei x {} · y {} liegt kein geschlossener Raum. Wände schließen oder einen anderen Punkt wählen.", zahl(p.x, 2), zahl(p.y, 2))
            })?;
            if !raeume.iter().any(|q| std::ptr::eq(*q, r)) {
                raeume.push(r);
            }
        }
        if raeume.is_empty() {
            return Err("Für den Typ mindestens einen Raum wählen.".into());
        }
        let darin = |p: Pt| raeume.iter().any(|r| contains_path(&r.punkte, &[p]));
        let mut stuecke = Vec::new();
        for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let (u, l) = (richtung(w), w.a.dist(w.b));
            let quer = Pt::new(-u.y, u.x);
            let mut teile: Vec<(f64, f64)> = Vec::new();
            for r in &raeume {
                let n = r.achsen.len();
                for k in 0..n {
                    let (a, e) = (r.achsen[k] - w.a, r.achsen[(k + 1) % n] - w.a);
                    if skalar(a, quer).abs() > 1e-4 || skalar(e, quer).abs() > 1e-4 {
                        continue;
                    }
                    let (s, t) = (skalar(a, u), skalar(e, u));
                    let (s, t) = (s.min(t).max(0.), s.max(t).min(l));
                    if t - s > 1e-3 {
                        teile.push((s, t));
                    }
                }
            }
            if teile.is_empty() && darin(w.a) && darin(w.b) {
                teile.push((0., l));
            }
            teile.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut zusammen: Vec<(f64, f64)> = Vec::new();
            for (s, t) in teile {
                match zusammen.last_mut() {
                    Some(v) if s <= v.1 + 1e-4 => v.1 = v.1.max(t),
                    _ => zusammen.push((s, t)),
                }
            }
            for (s, t) in zusammen {
                let a = if s <= 1e-4 { w.a } else { w.a + u * s };
                let e = if t >= l - 1e-4 { w.b } else { w.a + u * t };
                let ganz = a == w.a && e == w.b;
                stuecke.push(Stueck { id: w.id, abschnitt: (!ganz).then_some((a, e)) });
            }
        }
        let an_wand = |o: &Item| {
            let m = mitte(o);
            stuecke.iter().any(|s| {
                s.id == o.host
                    && s.abschnitt.is_none_or(|(a, e)| {
                        let u = (e - a) * (1. / a.dist(e).max(1e-12));
                        (0. ..=a.dist(e)).contains(&skalar(m - a, u))
                    })
            })
        };
        let weitere: Vec<Stueck> = doc
            .items
            .iter()
            .filter(|i| match i.kind {
                Kind::Wall | Kind::Dim => false,
                k if k.is_opening() => an_wand(i),
                _ => darin(mitte(i)),
            })
            .map(|i| Stueck { id: i.id, abschnitt: None })
            .collect();
        stuecke.extend(weitere);
        let token = b.b.identity.part("storey", ix);
        let moebel = b.b.volumes.furniture.iter().filter(|m| m.level == token && darin(m.mitte()));
        let ausbau = b.b.ausbau.auf_ebene(ix).filter(|a| match &a.ort {
            Ort::Raum { punkt } => darin(*punkt),
            Ort::Bereich { kontur } => kontur.iter().all(|p| darin(*p)),
        });
        let mut wahl = Self {
            moebel: moebel.map(|m| m.id.clone()).collect(),
            ausbau: ausbau.map(|a| a.id).collect(),
            raeume: raeume.iter().map(|r| r.mitte).collect(),
            stuecke,
            ..Self::default()
        };
        if let Some(r) = wahl.umriss(doc) {
            // Steckdosen sitzen genau auf der Wandoberfläche.
            let t = 2e-3;
            let nah = |p: Pt| [(0., 0.), (t, 0.), (-t, 0.), (0., t), (0., -t)].iter().any(|(x, y)| darin(p + Pt::new(*x, *y)));
            wahl.weitere = b.weitere_im(ix, nah, |p| im_rahmen(r, p));
            wahl.stuecke.extend(masse_im(b, ix, r).map(|id| Stueck { id, abschnitt: None }));
            let punkte: BTreeSet<u32> =
                wahl.weitere.iter().filter_map(|z| if let Ziel::Netzpunkt(id) = z { Some(*id) } else { None }).collect();
            let hinaus = b.b.network.strecken().filter(|(_, l)| punkte.contains(&l.a) != punkte.contains(&l.b)).count();
            if hinaus > 0 {
                let was = if hinaus == 1 { "1 Leitung führt".into() } else { format!("{hinaus} Leitungen führen") };
                wahl.hinweise.push(format!("{was} aus dem Raum heraus und bleibt außerhalb des Typs. In jedem Vorkommen neu verbinden."));
            }
            let durch = b.b.erschliessung.schaechte.values().filter(|s| s.angabe.von < ix && ix <= s.angabe.bis);
            if durch.filter(|s| s.angabe.kontur.iter().all(|p| nah(*p))).count() > 0 {
                wahl.hinweise.push("Ein Schacht beginnt in einem unteren Geschoss und bleibt außerhalb des Typs.".into());
            }
        }
        Ok(wahl)
    }

    /// Alles im Geschoss, was nicht schon zu einem Raumtyp gehört.
    pub fn geschoss(b: Blick, rt: &Raumtypen, ix: usize) -> Self {
        let frei = |z: Ziel| !rt.vorkommen.values().any(|v| v.teile.values().any(|b| !b.anschluss && b.ziel == z));
        let token = b.b.identity.part("storey", ix);
        let frei_mass = |i: &Item| i.kind != Kind::Dim || !b.b.constraints.gebunden(i.id);
        let items = plan(b.d, b.b, ix).items.iter().filter(|i| frei_mass(i) && frei(Ziel::Bauteil(i.id)));
        let moebel = b.b.volumes.furniture.iter().filter(|m| m.level == token && frei(Ziel::Moebel(m.id.clone())));
        Self {
            stuecke: items.map(|i| Stueck { id: i.id, abschnitt: None }).collect(),
            moebel: moebel.map(|m| m.id.clone()).collect(),
            ausbau: b.b.ausbau.auf_ebene(ix).filter(|a| frei(Ziel::Ausbau(a.id))).map(|a| a.id).collect(),
            raeume: stelle::eingetragene(b.d, b.b, ix),
            weitere: b.weitere_im(ix, |_| true, |_| true).into_iter().filter(|z| frei(z.clone())).collect(),
            hinweise: Vec::new(),
        }
    }
    fn leer(&self) -> bool {
        self.stuecke.is_empty() && self.moebel.is_empty() && self.ausbau.is_empty() && self.weitere.is_empty()
    }
}

/// Angaben aus dem Raumbuch zu den Räumen eines Typs.
pub(super) fn raumangaben(b: Blick, ix: usize, lage: &Lage, punkte: &[Pt]) -> Vec<Raumangabe> {
    let mut gesehen = BTreeSet::new();
    punkte
        .iter()
        .zip(stelle::stellen(b.d, b.b, ix, punkte))
        .filter_map(|(p, s)| {
            let s = s.filter(|s| s.eingetragen && gesehen.insert(s.schluessel.clone()))?.angaben;
            let leer = s.name.is_empty() && s.usage.is_empty() && s.finish.is_empty();
            (!leer).then(|| Raumangabe { punkt: lage.zurueck(*p), name: s.name, nutzung: s.usage, bodenbelag: s.finish })
        })
        .collect()
}

impl Werkbank {
    /// Nimmt die Raumvorkommen eines Geschosses in den Geschosstyp auf.
    pub fn raeume_aufnehmen(&self, typ: &mut Typ, v: &mut Vorkommen) -> R<()> {
        for (id, raum) in self.rt.vorkommen.iter().filter(|(_, r)| r.geschoss == v.geschoss) {
            let ist_raum = self.rt.typen.get(&raum.typ).is_some_and(|t| t.art == Art::Raum);
            if !ist_raum || v.teile.values().any(|b| b.ziel == Ziel::Raum(*id)) {
                continue;
            }
            let teil = self.blick().raumteil(&self.rt, &v.lage, raum);
            let teil = teil.ok_or_else(|| format!("{}: Der Raum ist nicht lesbar.", raum.name))?;
            let nr = typ.neue_nummer();
            typ.teile.insert(nr, Teil::Raum(Box::new(teil)));
            v.teile.insert(nr, Bindung { ziel: Ziel::Raum(*id), anschluss: false, eigen: Felder::new() });
        }
        Ok(())
    }
    /// Nimmt eine Auswahl in den Typ und das Vorkommen auf.
    pub fn aufnehmen(&mut self, typ: &mut Typ, v: &mut Vorkommen, ix: usize, auswahl: &Auswahl) -> R<()> {
        let vergeben: BTreeSet<Ziel> = self
            .rt
            .vorkommen
            .values()
            .flat_map(|v| v.teile.values().filter(|b| !b.anschluss).map(|b| b.ziel.clone()))
            .collect();
        let blick = Blick { d: &self.d, b: &self.b };
        let doc = plan(&self.d, &self.b, ix);
        let mut hinweise = auswahl.hinweise.clone();
        let schon = |v: &Vorkommen, z: &Ziel| v.teile.values().any(|b| b.ziel == *z);
        // Wände zuerst, damit Öffnungen ihren Bezug finden.
        let mut stuecke: Vec<(&Stueck, &Item)> =
            auswahl.stuecke.iter().filter_map(|s| Some((s, finde(doc, s.id)?))).collect();
        stuecke.sort_by_key(|(_, i)| (i.kind != Kind::Wall, !i.kind.is_opening()));
        for (s, i) in stuecke {
            let ziel = Ziel::Bauteil(s.id);
            if s.abschnitt.is_none() && schon(v, &ziel) {
                continue;
            }
            let mut b = blick.bauteil(ix, typ, &v.lage, s.id, None).ok_or("Ein Bauteil fehlt.")?;
            if let Some((a, e)) = s.abschnitt {
                (b.item.a, b.item.b) = (v.lage.zurueck(a), v.lage.zurueck(e));
                if v.lage.gespiegelt {
                    std::mem::swap(&mut b.item.a, &mut b.item.b);
                }
            }
            if i.kind.is_opening() {
                let Some((host, wirt)) = self.bezug(typ, v, i, mitte(&b.item)) else {
                    hinweise.push(format!("{} {} bleibt außerhalb des Typs, weil die Wand nicht dazugehört.", crate::app::name(i.kind), i.id));
                    continue;
                };
                (b.item.host, b.wirt) = (host, wirt);
                if let Some(w) = typ.wirt(&b).cloned() {
                    super::lesen::auf_achse(&mut b.item, &w);
                    // Die Außenseite gilt ab jetzt gegen die Wand des Typs.
                    let gegen = finde(doc, i.host).is_some_and(|r| super::lesen::gegenlaeufig(&v.lage, &w, r));
                    if let Some(a) = b.ausstattung.as_mut().filter(|_| gegen) {
                        a.aussen = a.aussen.andere();
                    }
                }
            }
            let nr = typ.neue_nummer();
            b.item.id = nr;
            let anschluss = s.abschnitt.is_some() || vergeben.contains(&ziel);
            typ.teile.insert(nr, Teil::Bauteil(Box::new(b)));
            v.teile.insert(nr, Bindung { ziel, anschluss, eigen: Felder::new() });
        }
        for id in &auswahl.moebel {
            let ziel = Ziel::Moebel(id.clone());
            if vergeben.contains(&ziel) || schon(v, &ziel) {
                continue;
            }
            let m = blick.moebel(&v.lage, id).ok_or("Ein Möbel fehlt.")?;
            let nr = typ.neue_nummer();
            typ.teile.insert(nr, Teil::Moebel(Box::new(m)));
            v.teile.insert(nr, Bindung { ziel, anschluss: false, eigen: Felder::new() });
        }
        for id in &auswahl.ausbau {
            let ziel = Ziel::Ausbau(*id);
            if vergeben.contains(&ziel) || schon(v, &ziel) {
                continue;
            }
            let a = blick.ausbau(&v.lage, *id, |w| v.nummer(&Ziel::Bauteil(w))).ok_or("Ein Innenausbau fehlt.")?;
            let soll = self.b.ausbau.get(*id).map_or(0, |a| a.waende.len());
            if a.waende.len() != soll {
                hinweise.push(format!("Innenausbau A-{id:02} bleibt außerhalb des Typs, weil nicht alle Wände dazugehören."));
                continue;
            }
            let nr = typ.neue_nummer();
            typ.teile.insert(nr, Teil::Ausbau(Box::new(a)));
            v.teile.insert(nr, Bindung { ziel, anschluss: false, eigen: Felder::new() });
        }
        // Stützen stehen vor Trägern und Netzpunkte vor Leitungen.
        for ziel in &auswahl.weitere {
            let anschluss = vergeben.contains(ziel);
            if schon(v, ziel) || anschluss && matches!(ziel, Ziel::Netzpunkt(_) | Ziel::Leitung(_)) {
                continue;
            }
            // Eine Leitung zu einem Punkt des Nachbarn bleibt außerhalb.
            let Some(teil) = blick.weiteres(ix, &v.lage, ziel, |z| v.nummer(z)) else { continue };
            let nr = typ.neue_nummer();
            typ.teile.insert(nr, teil);
            v.teile.insert(nr, Bindung { ziel: ziel.clone(), anschluss, eigen: Felder::new() });
        }
        for h in hinweise {
            self.hinweis(h);
        }
        Ok(())
    }
    /// Teilnummer der Bezugswand. Trägt eine Wand mehrere Abschnitte, zählt der
    /// Abschnitt unter der Öffnung.
    fn bezug(&self, typ: &Typ, v: &Vorkommen, o: &Item, m: Pt) -> Option<(u32, Option<[u32; 2]>)> {
        let ziel = Ziel::Bauteil(o.host);
        let unter = |nr: u32| {
            typ.teile.get(&nr).and_then(Teil::item).is_some_and(|w| {
                let t = skalar(m - w.a, richtung(w));
                (-TOL..=w.a.dist(w.b) + TOL).contains(&t)
            })
        };
        if let Some((nr, _)) = v.teile.iter().find(|(nr, b)| b.ziel == ziel && unter(**nr)) {
            return Some((*nr, None));
        }
        v.teile.iter().find_map(|(raumteil, b)| {
            let Ziel::Raum(id) = b.ziel else { return None };
            let nr = self.rt.vorkommen.get(&id)?.eigenes(o.host)?;
            Some((0, Some([*raumteil, nr])))
        })
    }

    pub fn typ_anlegen(&mut self, name: &str, art: Art, ix: usize, auswahl: Option<Auswahl>) -> R<(u32, u32)> {
        let geschoss = self.b.identity.part("storey", ix);
        let auswahl = match auswahl {
            Some(a) => a,
            None => {
                let da = self.rt.vorkommen.values().find(|v| v.geschoss == geschoss && self.rt.typen[&v.typ].art == Art::Geschoss);
                if let Some(v) = da {
                    return Err(format!("Das Geschoss gehört schon zum Typ „{}“.", self.rt.typen[&v.typ].name));
                }
                Auswahl::geschoss(self.blick(), &self.rt, ix)
            }
        };
        let mut typ = Typ {
            name: name.into(),
            art,
            lichte: lichte(&self.b, ix),
            letztes_teil: 0,
            teile: BTreeMap::new(),
            raeume: Vec::new(),
        };
        let mut ecke = Pt::default();
        if art == Art::Raum {
            let doc = plan(&self.d, &self.b, ix);
            let punkte = auswahl.stuecke.iter().flat_map(|s| {
                let i = finde(doc, s.id);
                s.abschnitt.or(i.map(|i| (i.a, i.b))).into_iter().flat_map(|(a, b)| [a, b])
            });
            let moebel = self.b.volumes.furniture.iter().filter(|m| auswahl.moebel.contains(&m.id)).map(|m| m.mitte());
            let lo = punkte.chain(moebel).reduce(|a, b| Pt::new(a.x.min(b.x), a.y.min(b.y)));
            ecke = lo.unwrap_or_default();
        }
        let nr = self.rt.neuer_typ();
        let vid = self.rt.neues_vorkommen();
        let mut v = Vorkommen { typ: nr, name: String::new(), geschoss, lage: Lage::an(ecke), teile: BTreeMap::new() };
        if art == Art::Geschoss {
            self.raeume_aufnehmen(&mut typ, &mut v)?;
        }
        if auswahl.leer() && typ.teile.is_empty() {
            return Err("Für den Typ zuerst Wände, Öffnungen oder Möbel zeichnen.".into());
        }
        self.aufnehmen(&mut typ, &mut v, ix, &auswahl)?;
        typ.raeume = raumangaben(self.blick(), ix, &v.lage, &auswahl.raeume);
        self.rt.typen.insert(nr, typ);
        v.name = if art == Art::Raum { self.rt.freier_name(nr) } else { self.b.level_name(ix).to_string() };
        self.rt.vorkommen.insert(vid, v);
        Ok((nr, vid))
    }
}
