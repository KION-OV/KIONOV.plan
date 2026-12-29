//! Schreibt Vorkommen in eine Arbeitskopie des Projekts. Erst wenn alles
//! geprüft ist, wechselt der Projektstand (siehe [`super::auftrag`]).
use super::lesen::{abbilden, auf_achse, gegenlaeufig, mischen, teilung_spiegeln, unterschiede, Blick, BODEN};
use super::*;
use crate::{app::Plan, raumdaten::stelle};
mod weitere;

/// Vorgaben für einzelne Teile: Felder und Werte, die ein Vorkommen behält.
/// `None` nimmt die Abweichung zurück.
pub(super) type Vorgaben = BTreeMap<u32, Option<Eigen>>;

/// Raumangabe, die nach der Prüfung ins Raumbuch geht.
struct Raumeintrag {
    geschoss: String,
    punkt: Pt,
    /// Bisheriger Wert des Typs. Fehlt er, füllt die Angabe nur leere Felder.
    alt: Option<Raumangabe>,
    neu: Raumangabe,
}

pub(super) struct Werkbank {
    pub d: Doc,
    /// Projektdaten ohne die Raumtypen. Diese stehen während der Arbeit in `rt`.
    pub b: Book,
    pub rt: Raumtypen,
    pub hinweise: Vec<String>,
    frei: u32,
    /// Neue und geänderte Wände und Öffnungen.
    beruehrt: BTreeSet<u32>,
    ausbau: BTreeSet<(usize, u32)>,
    raumbuch: Vec<Raumeintrag>,
}

/// Deckt die vorhandene Wand die gesuchte Achse ab?
fn deckt(da: &Item, soll: &Item) -> bool {
    let (u, l) = (richtung(da), da.a.dist(da.b));
    da.kind == Kind::Wall
        && da.height >= soll.height - TOL
        && [soll.a, soll.b].into_iter().all(|p| {
            let t = skalar(p - da.a, u);
            (da.a + u * t).dist(p) <= TOL && t >= -TOL && t <= l + TOL
        })
}
fn gleiche_achse(a: &Item, b: &Item) -> bool {
    a.a.dist(b.a) <= TOL && a.b.dist(b.b) <= TOL
}

impl Werkbank {
    pub fn neu(d: &Doc, b: &Book) -> Self {
        let mut b = b.clone();
        let rt = std::mem::take(&mut b.raumtypen);
        let ids = (0..ebenen(&b)).flat_map(|ix| plan(d, &b, ix).items.iter().map(|i| i.id));
        // Frühere Detailstände nennen Bauteile, die es nicht mehr gibt. Ihre
        // Nummern bleiben frei.
        let frueher = b.history.iter().flat_map(|n| n.source.members.iter().map(|i| i.id));
        let frei = ids.chain(frueher).max().unwrap_or(0);
        Self {
            d: d.clone(),
            b,
            rt,
            hinweise: Vec::new(),
            frei,
            beruehrt: BTreeSet::new(),
            ausbau: BTreeSet::new(),
            raumbuch: Vec::new(),
        }
    }
    pub fn blick(&self) -> Blick<'_> {
        Blick { d: &self.d, b: &self.b }
    }
    fn plan(&self, ix: usize) -> &Doc {
        plan(&self.d, &self.b, ix)
    }
    fn plan_mut(&mut self, ix: usize) -> &mut Doc {
        match &mut self.b.house {
            Some(h) if h.active != ix => &mut h.levels[ix].plan,
            _ => &mut self.d,
        }
    }
    fn neue_id(&mut self) -> u32 {
        self.frei += 1;
        self.frei
    }
    pub fn hinweis(&mut self, text: String) {
        if !self.hinweise.contains(&text) {
            self.hinweise.push(text);
        }
    }
    fn vergeben(&self, ziel: &Ziel) -> bool {
        self.rt.vorkommen.values().any(|v| v.teile.values().any(|b| !b.anschluss && b.ziel == *ziel))
    }

    /// Legt ein Vorkommen an und setzt alle Teile des Typs ein.
    pub fn einsetzen(&mut self, typ: u32, name: String, geschoss: String, lage: Lage, vorgaben: &Vorgaben) -> R<u32> {
        lage.pruefe()?;
        let t = self.rt.typ(typ)?;
        let raeume = t.raeume.clone();
        let name = if name.is_empty() { self.rt.freier_name(typ) } else { name };
        let vid = self.rt.neues_vorkommen();
        let v = Vorkommen { typ, name, geschoss: geschoss.clone(), lage, teile: BTreeMap::new() };
        self.rt.vorkommen.insert(vid, v);
        self.setzen(vid, None, vorgaben)?;
        for r in raeume {
            let punkt = lage.punkt(r.punkt);
            self.raumbuch.push(Raumeintrag { geschoss: geschoss.clone(), punkt, alt: None, neu: r });
        }
        Ok(vid)
    }

    /// Bringt ein Vorkommen auf den Stand seines Typs. `vorher` ist der Typ, zu
    /// dem die Bindungen bisher gehörten. Bewusste Abweichungen bleiben.
    pub fn setzen(&mut self, vid: u32, vorher: Option<&Typ>, vorgaben: &Vorgaben) -> R<()> {
        let v = self.rt.stelle(vid)?.clone();
        let typ = self.rt.typ(v.typ)?.clone();
        let vorher = vorher.unwrap_or(&typ);
        let ix = ebene(&self.b, &v.geschoss).ok_or_else(|| format!("{}: Das Geschoss fehlt.", v.name))?;
        let blick = self.blick();
        let ist: BTreeMap<u32, Teil> =
            v.teile.keys().filter_map(|nr| Some((*nr, blick.teil(&self.rt, vorher, &v, ix, *nr)?))).collect();
        let mut neu = Vorkommen { teile: BTreeMap::new(), ..v.clone() };
        let mut folge: Vec<(u32, &Teil)> = typ.teile.iter().map(|(nr, t)| (*nr, t)).collect();
        folge.sort_by_key(|(nr, t)| (t.rang(), *nr));
        for (nr, teil) in folge {
            let bisher = v.teile.get(&nr);
            let (eigen, wert) = match vorgaben.get(&nr) {
                Some(Some(e)) => (e.felder.clone(), e.teil.as_ref()),
                Some(None) => (Felder::new(), None),
                None => (bisher.map(|b| b.eigen.clone()).unwrap_or_default(), ist.get(&nr)),
            };
            if eigen.contains(&Feld::Entfernt) {
                if let Some(b) = bisher.filter(|b| b.ziel != Ziel::Fehlt) {
                    self.abraeumen(&v.name, ix, &Bindung { eigen: Felder::new(), ..b.clone() })?;
                }
                neu.teile.insert(nr, Bindung::entfernt());
                continue;
            }
            let soll = mischen(teil, wert, &eigen);
            let stand = Stand { ix, typ: &typ, v: &neu, nr, bisher, ist: ist.get(&nr), eigen };
            let bindung = match &soll {
                Teil::Bauteil(b) if soll.wand() => self.wand(stand, b),
                Teil::Bauteil(b) if soll.oeffnung() => self.oeffnung(stand, b),
                Teil::Bauteil(b) => self.punktteil(stand, b),
                Teil::Moebel(m) => Ok(self.moebel(stand, m)),
                Teil::Ausbau(a) => self.innenausbau(stand, a),
                Teil::Raum(r) => self.raum(stand, r, vorher.teile.get(&nr)),
                weiteres => self.weiteres(stand, weiteres),
            };
            let bindung = bindung.map_err(|e| format!("{}: {e}", v.name))?;
            neu.teile.insert(nr, bindung);
        }
        // Teile, die der Typ nicht mehr kennt. Öffnungen vor ihren Wänden.
        let rang = |nr: &u32| vorher.teile.get(nr).map_or(0, Teil::rang);
        let mut weg: Vec<u32> = v.teile.keys().filter(|nr| !typ.teile.contains_key(nr)).copied().collect();
        weg.sort_by_key(|nr| std::cmp::Reverse((rang(nr), *nr)));
        self.rt.vorkommen.insert(vid, neu);
        for nr in weg {
            self.abraeumen(&v.name, ix, &v.teile[&nr])?;
        }
        Ok(())
    }

    /// Setzt ein Vorkommen an eine andere Stelle. Bauteile behalten ihre
    /// Kennung. Eine Wand, an die ein Nachbar anschließt, bleibt bei diesem.
    pub fn umsetzen(&mut self, vid: u32, lage: Lage) -> R<()> {
        lage.pruefe()?;
        let mut v = self.rt.stelle(vid)?.clone();
        let typ = self.rt.typ(v.typ)?.clone();
        let ix = ebene(&self.b, &v.geschoss).ok_or_else(|| format!("{}: Das Geschoss fehlt.", v.name))?;
        let mut vorgaben = Vorgaben::new();
        for (nr, b) in v.teile.iter().filter(|(_, b)| !b.anschluss && !b.eigen.is_empty()) {
            let teil = self.blick().teil(&self.rt, &typ, &v, ix, *nr);
            vorgaben.insert(*nr, Some(Eigen { felder: b.eigen.clone(), teil }));
        }
        let teilbar = |nr: &u32| match typ.teile.get(nr) {
            Some(Teil::Stuetze(_) | Teil::Traeger(_) | Teil::Treppe(_) | Teil::Schacht(_)) => true,
            t => t.is_some_and(Teil::wand),
        };
        let eigene: Vec<(u32, Ziel)> =
            v.teile.iter().filter(|(nr, b)| !b.anschluss && teilbar(nr)).map(|(nr, b)| (*nr, b.ziel.clone())).collect();
        for (nr, ziel) in eigene {
            if self.weitergeben(ix, &ziel) {
                v.teile.remove(&nr);
            }
        }
        v.lage = lage;
        self.rt.vorkommen.insert(vid, v);
        self.setzen(vid, None, &vorgaben)
    }

    /// Nimmt ein Vorkommen mit seinen eigenen Bauteilen aus dem Projekt.
    pub fn entfernen(&mut self, vid: u32) -> R<()> {
        let v = self.rt.stelle(vid)?.clone();
        let ix = ebene(&self.b, &v.geschoss).ok_or_else(|| format!("{}: Das Geschoss fehlt.", v.name))?;
        self.loesen(vid);
        let rang = |nr: &u32| self.rt.typen.get(&v.typ).and_then(|t| t.teile.get(nr)).map_or(0, Teil::rang);
        let mut folge: Vec<u32> = v.teile.keys().copied().collect();
        folge.sort_by_key(|nr| std::cmp::Reverse((rang(nr), *nr)));
        for nr in folge {
            // Der Auftrag nennt das ganze Vorkommen, auch seine Abweichungen.
            self.abraeumen(&v.name, ix, &Bindung { eigen: Felder::new(), ..v.teile[&nr].clone() })?;
        }
        Ok(())
    }
    /// Löst ein Vorkommen vom Typ. Seine Bauteile bleiben unverändert.
    pub fn loesen(&mut self, vid: u32) {
        self.rt.vorkommen.remove(&vid);
        for v in self.rt.vorkommen.values_mut() {
            for b in v.teile.values_mut().filter(|b| b.ziel == Ziel::Raum(vid)) {
                *b = Bindung::entfernt();
            }
        }
    }

    fn abraeumen(&mut self, name: &str, ix: usize, b: &Bindung) -> R<()> {
        if b.anschluss {
            return Ok(());
        }
        if !b.eigen.is_empty() && b.ziel != Ziel::Fehlt {
            self.hinweis(format!("{name}: Ein Bauteil mit eigenen Maßen bleibt als freies Bauteil stehen. Bei Bedarf von Hand löschen."));
            return Ok(());
        }
        match &b.ziel {
            Ziel::Fehlt => {}
            Ziel::Raum(id) => self.entfernen(*id)?,
            Ziel::Moebel(id) => self.b.volumes.furniture.retain(|m| m.id != *id),
            Ziel::Ausbau(id) => {
                self.b.ausbau.liste.remove(id);
            }
            ziel if self.weitergeben(ix, ziel) => {}
            Ziel::Bauteil(id) => {
                if self.plan(ix).items.iter().any(|o| o.host == *id) {
                    self.hinweis(format!("{name}: Wand {id} trägt weitere Öffnungen und bleibt als freie Wand stehen."));
                    return Ok(());
                }
                self.plan_mut(ix).items.retain(|i| i.id != *id);
                self.beruehrt.remove(id);
            }
            ziel => self.weiteres_entfernen(ix, ziel)?,
        }
        Ok(())
    }
    /// Übergibt ein gemeinsames Bauteil an den Nachbarn, der daran anschließt.
    fn weitergeben(&mut self, ix: usize, ziel: &Ziel) -> bool {
        let nachbar = self.rt.vorkommen.iter().find_map(|(k, v)| {
            let (nr, _) = v.teile.iter().find(|(_, b)| b.anschluss && b.ziel == *ziel)?;
            Some((*k, *nr))
        });
        let Some((k, nr)) = nachbar else { return false };
        let v = self.rt.vorkommen[&k].clone();
        let soll = self.rt.typen.get(&v.typ).and_then(|t| Some((t, t.teile.get(&nr)?)));
        let eigen = soll.and_then(|(t, soll)| Some(unterschiede(soll, &self.blick().teil(&self.rt, t, &v, ix, nr)?)));
        let b = Bindung { ziel: ziel.clone(), anschluss: false, eigen: eigen.unwrap_or_default() };
        if let Some(v) = self.rt.vorkommen.get_mut(&k) {
            v.teile.insert(nr, b);
        }
        true
    }

    fn wand(&mut self, s: Stand, soll: &Bauteil) -> R<Bindung> {
        let mut item = abbilden(&soll.item, s.v.lage.gespiegelt, |p| s.v.lage.punkt(p));
        if let (Some(hier), Some(dort)) = (lichte(&self.b, s.ix), s.typ.lichte) {
            // Bis zur Decke bleibt bis zur Decke, auch bei anderer Geschosshöhe.
            if (item.height - dort).abs() <= TOL {
                item.height = hier;
            }
        }
        match s.bisher {
            Some(Bindung { ziel: Ziel::Bauteil(id), anschluss: false, .. }) if s.ist.is_some() => {
                self.schreiben(&s, *id, item, soll, None);
                return Ok(s.eigene(Ziel::Bauteil(*id)));
            }
            Some(b @ Bindung { ziel: Ziel::Bauteil(id), anschluss: true, .. })
                if finde(self.plan(s.ix), *id).is_some_and(|w| deckt(w, &item)) =>
            {
                return Ok(b.clone());
            }
            _ => {}
        }
        let da = self.plan(s.ix).items.iter().filter(|w| deckt(w, &item) && !s.nutzt(w.id));
        // Eine genau passende Wand vor einer längeren.
        let da = da.min_by_key(|w| (!gleiche_achse(w, &item), w.id)).cloned();
        if let Some(w) = da {
            let ziel = Ziel::Bauteil(w.id);
            if gleiche_achse(&w, &item) && (w.thick - item.thick).abs() <= TOL && !self.vergeben(&ziel) {
                return Ok(self.uebernehmen(&s, w.id));
            }
            return Ok(Bindung { ziel, anschluss: true, eigen: Felder::new() });
        }
        let id = self.neue_id();
        self.schreiben(&s, id, item, soll, None);
        Ok(s.eigene(Ziel::Bauteil(id)))
    }

    fn oeffnung(&mut self, s: Stand, soll: &Bauteil) -> R<Bindung> {
        let wirt = match soll.wirt {
            Some([raum, nr]) => match s.v.teile.get(&raum).map(|b| &b.ziel) {
                Some(Ziel::Raum(id)) => self.rt.vorkommen.get(id).and_then(|v| v.teile.get(&nr)),
                _ => None,
            },
            None => s.v.teile.get(&soll.item.host),
        };
        let wand = match wirt.map(|b| &b.ziel) {
            Some(Ziel::Bauteil(id)) => finde(self.plan(s.ix), *id).cloned(),
            _ => None,
        };
        let Some(wand) = wand else {
            let titel = crate::app::name(soll.item.kind);
            self.hinweis(format!("{}: {titel} entfällt, weil die Wand dazu fehlt.", s.v.name));
            return Ok(Bindung::entfernt());
        };
        let mut item = abbilden(&soll.item, s.v.lage.gespiegelt, |p| s.v.lage.punkt(p));
        (item.host, item.thick) = (wand.id, wand.thick);
        auf_achse(&mut item, &wand);
        match s.bisher {
            Some(Bindung { ziel: Ziel::Bauteil(id), anschluss: false, .. }) if s.ist.is_some() => {
                self.schreiben(&s, *id, item, soll, Some(&wand));
                return Ok(s.eigene(Ziel::Bauteil(*id)));
            }
            Some(b @ Bindung { ziel: Ziel::Bauteil(id), anschluss: true, .. })
                if finde(self.plan(s.ix), *id).is_some_and(|o| o.host == wand.id) =>
            {
                return Ok(b.clone());
            }
            _ => {}
        }
        let (m, b) = (item.opening_center(&wand), item.a.dist(item.b));
        let spanne = |o: &Item| ((o.opening_center(&wand) - m).abs(), o.a.dist(o.b));
        let da = self.plan(s.ix).items.iter().find(|o| {
            let (abstand, breite) = spanne(o);
            o.kind.is_opening() && o.host == wand.id && !s.nutzt(o.id) && abstand < (b + breite) * 0.5 - TOL
        });
        if let Some(o) = da.cloned() {
            let ziel = Ziel::Bauteil(o.id);
            let (abstand, breite) = spanne(&o);
            if o.kind == item.kind && !self.vergeben(&ziel) {
                return Ok(self.uebernehmen(&s, o.id));
            }
            if o.kind == item.kind && abstand <= TOL && (breite - b).abs() <= TOL {
                return Ok(Bindung { ziel, anschluss: true, eigen: Felder::new() });
            }
            let titel = crate::app::name(o.kind);
            return Err(format!("An der Stelle liegt schon {titel} {}. Lage ändern oder das vorhandene Bauteil entfernen.", o.id));
        }
        let id = self.neue_id();
        self.schreiben(&s, id, item, soll, Some(&wand));
        Ok(s.eigene(Ziel::Bauteil(id)))
    }

    /// Leuchten, Auslässe, Linien und Maße.
    fn punktteil(&mut self, s: Stand, soll: &Bauteil) -> R<Bindung> {
        let item = abbilden(&soll.item, s.v.lage.gespiegelt, |p| s.v.lage.punkt(p));
        if let Some(Bindung { ziel: Ziel::Bauteil(id), .. }) = s.bisher.filter(|_| s.ist.is_some()) {
            self.schreiben(&s, *id, item, soll, None);
            return Ok(s.eigene(Ziel::Bauteil(*id)));
        }
        let da = self.plan(s.ix).items.iter().find(|i| i.kind == item.kind && gleiche_achse(i, &item) && !s.nutzt(i.id));
        if let Some(id) = da.map(|i| i.id).filter(|id| !self.vergeben(&Ziel::Bauteil(*id))) {
            return Ok(self.uebernehmen(&s, id));
        }
        let id = self.neue_id();
        self.schreiben(&s, id, item, soll, None);
        Ok(s.eigene(Ziel::Bauteil(id)))
    }

    /// Ein vorhandenes freies Bauteil wird Teil des Vorkommens. Was am Typ
    /// anders ist, gilt als bewusste Abweichung.
    fn uebernehmen(&self, s: &Stand, id: u32) -> Bindung {
        let teil = s.typ.teile.get(&s.nr);
        let soll = teil.and_then(|t| if let Teil::Bauteil(b) = t { Some(b.as_ref()) } else { None });
        let ist = self.blick().bauteil(s.ix, s.typ, &s.v.lage, id, soll).map(|b| Teil::Bauteil(Box::new(b)));
        let eigen = teil.zip(ist).map(|(t, i)| unterschiede(t, &i)).unwrap_or_default();
        Bindung { ziel: Ziel::Bauteil(id), anschluss: false, eigen }
    }

    /// Schreibt ein eigenes Bauteil mit allen zugehörigen Angaben. Stimmt der
    /// Stand schon, bleibt es unberührt.
    fn schreiben(&mut self, s: &Stand, id: u32, mut item: Item, soll: &Bauteil, wand: Option<&Item>) {
        let ist = match s.ist {
            Some(Teil::Bauteil(b)) => Some(b.as_ref()),
            _ => None,
        };
        let bezug = |b: &Bauteil| b.bauteiltyp;
        if ist.is_some_and(|i| {
            bezug(i) == bezug(soll) && unterschiede(&Teil::Bauteil(Box::new(soll.clone())), &Teil::Bauteil(Box::new(i.clone()))).is_empty()
        }) {
            return;
        }
        item.id = id;
        let (kind, host, dicke) = (item.kind, item.host, item.thick);
        let p = self.plan_mut(s.ix);
        let bisher = match p.items.iter_mut().find(|i| i.id == id) {
            Some(i) => std::mem::replace(i, item).host,
            None => {
                p.items.push(item);
                host
            }
        };
        if kind == Kind::Wall || kind.is_opening() {
            self.beruehrt.insert(id);
        }
        if ist.is_none_or(|i| i.aufbau != soll.aufbau) {
            self.aufbau(s.ix, id, kind, soll.aufbau.as_ref());
        }
        if kind == Kind::Wall {
            // BIM-47: Das Raster läuft wie die Wand, gespiegelt vom anderen Ende.
            match &soll.glaswand {
                Some(g) if s.v.lage.gespiegelt => self.b.glaswaende.0.insert(id, g.gespiegelt()),
                Some(g) => self.b.glaswaende.0.insert(id, g.clone()),
                None => self.b.glaswaende.0.remove(&id),
            };
        }
        self.b.types.zuordnen(id, kind, soll.bauteiltyp.map(|t| (t.nummer, t.lokal)));
        match soll.wandfuss {
            Some(f) => self.b.feet.insert(id, f),
            None => self.b.feet.remove(&id),
        };
        self.b.freiraeume.eintragen(id, soll.freiraum.clone());
        let lage = &s.v.lage;
        self.b.tech.kreis_setzen(id, soll.kreis.as_ref(), |p| lage.punkt(p), lage.quer());
        match soll.ausstattung.clone() {
            Some(mut a) => {
                if s.v.lage.gespiegelt {
                    teilung_spiegeln(&mut a, kind == Kind::Door);
                }
                if s.typ.wirt(soll).zip(wand).is_some_and(|(t, w)| gegenlaeufig(&s.v.lage, t, w)) {
                    a.aussen = a.aussen.andere();
                }
                self.b.oeffnungen.0.insert(id, a);
            }
            None => {
                self.b.oeffnungen.0.remove(&id);
            }
        }
        if !kind.is_opening() || bisher == host && ist.map(|i| i.sturz) == Some(soll.sturz) {
            return;
        }
        // Der Sturz steht an der Wand. Wechselt sie, zieht er mit um.
        if let Some(spec) = self.b.walls.get_mut(&bisher) {
            if let Some(m) = &mut spec.lintels {
                m.remove(&id);
            }
            if spec.lintels.as_ref().is_some_and(|m| m.is_empty()) {
                spec.lintels = None;
            }
        }
        // Eine Glastrennwand hat keine Schichten und damit keinen Sturz.
        if let Some(v) = soll.sturz.filter(|_| self.b.glaswaende.zu(host).is_none()) {
            let spec = self.b.walls.entry(host).or_insert_with(|| Spec::for_wall((dicke * 1000.) as f32));
            spec.set_door_lintel(id, v.mm);
        }
    }
    fn aufbau(&mut self, ix: usize, id: u32, kind: Kind, soll: Option<&Spec>) {
        let ziel = if kind == Kind::Wall { &mut self.b.walls } else { &mut self.b.windows };
        let Some(soll) = soll else {
            ziel.remove(&id);
            return;
        };
        let mut s = soll.clone();
        if let Some(alt) = ziel.get(&id) {
            s.lintels.clone_from(&alt.lintels);
            for k in BODEN {
                *s.value(k) = alt.get(k);
            }
        } else if let Some(h) = &self.b.house {
            h.levels[ix].plate.spec(&mut s);
        }
        ziel.insert(id, s);
    }

    fn moebel(&mut self, s: Stand, soll: &Piece) -> Bindung {
        let lage = &s.v.lage;
        let level = self.b.identity.part("storey", s.ix);
        let hier = if lage.gespiegelt { soll.gespiegelt() } else { soll.clone() };
        let neu = |id: String| hier.an_stelle(id, level.clone(), lage.punkt(soll.mitte()), lage.moebelwinkel(soll.winkel()));
        let liste = &mut self.b.volumes.furniture;
        if let (Some(Bindung { ziel: Ziel::Moebel(id), .. }), Some(ist)) = (s.bisher, s.ist) {
            if !unterschiede(&Teil::Moebel(Box::new(soll.clone())), ist).is_empty() {
                if let Some(m) = liste.iter_mut().find(|m| m.id == *id) {
                    *m = neu(id.clone());
                }
            }
            return s.eigene(Ziel::Moebel(id.clone()));
        }
        let ziel = neu(crate::baukoerper::uid());
        let da = liste.iter().find(|m| {
            m.level == level && m.gleiche_ausfuehrung(&ziel) && m.mitte().dist(ziel.mitte()) <= 1e-3
        });
        if let Some(id) = da.map(|m| m.id.clone()) {
            let frei = Ziel::Moebel(id);
            if !self.vergeben(&frei) {
                return s.eigene(frei);
            }
        }
        let id = ziel.id.clone();
        self.b.volumes.furniture.push(ziel);
        s.eigene(Ziel::Moebel(id))
    }

    fn innenausbau(&mut self, s: Stand, soll: &Ausbauteil) -> R<Bindung> {
        let lage = &s.v.lage;
        let ort = match &soll.ort {
            Ort::Raum { punkt } => Ort::Raum { punkt: lage.punkt(*punkt) },
            Ort::Bereich { kontur } => Ort::Bereich { kontur: kontur.iter().map(|p| lage.punkt(*p)).collect() },
        };
        let wand = |nr: &u32| match s.v.teile.get(nr).map(|b| &b.ziel) {
            Some(Ziel::Bauteil(id)) => Some(*id),
            _ => None,
        };
        let mut waende: Vec<u32> = soll.waende.iter().filter_map(wand).collect();
        waende.sort_unstable();
        waende.dedup();
        if waende.is_empty() && !soll.waende.is_empty() {
            self.hinweis(format!("{}: {} entfällt, weil die Wände dazu fehlen.", s.v.name, soll.typ.name));
            return Ok(Bindung::entfernt());
        }
        let neu = |id: u32| crate::ausbau::Ausbau {
            id,
            ebene: s.ix,
            typ: soll.typ.clone(),
            ort: ort.clone(),
            waende: waende.clone(),
            hoehe: soll.hoehe,
            feld: soll.feld,
            revision: soll
                .revision
                .iter()
                .map(|r| crate::ausbau::Revision { punkt: lage.punkt(r.punkt), mass: r.mass })
                .collect(),
            verlegung: soll.verlegung.as_ref().map(|v| v.bewegt(|p| lage.punkt(p), |w| lage.grad(w))),
        };
        if let (Some(Bindung { ziel: Ziel::Ausbau(id), .. }), Some(ist)) = (s.bisher, s.ist) {
            if !unterschiede(&Teil::Ausbau(Box::new(soll.clone())), ist).is_empty() {
                self.b.ausbau.liste.insert(*id, neu(*id));
            }
            self.ausbau.insert((s.ix, *id));
            return Ok(s.eigene(Ziel::Ausbau(*id)));
        }
        if let Ort::Raum { punkt } = &ort {
            // Hat der Raum diese Bekleidung schon, gehört sie ab jetzt dazu.
            let raum = crate::ausbau::geometrie::raum(self.plan(s.ix), *punkt);
            let da = self.b.ausbau.auf_ebene(s.ix).find(|a| {
                let darin = |p: &Pt| raum.as_ref().is_some_and(|r| crate::gelaende::contains_path(&r.kontur, &[*p]));
                a.typ == soll.typ && (a.hoehe, a.feld) == (soll.hoehe, soll.feld) && a.waende == waende && matches!(&a.ort, Ort::Raum { punkt } if darin(punkt))
            });
            if let Some(id) = da.map(|a| a.id).filter(|id| !self.vergeben(&Ziel::Ausbau(*id))) {
                // Jeder Punkt im Raum meint dieselbe Bekleidung. Andere
                // Revisionsöffnungen bleiben als bewusste Abweichung.
                if let Some(a) = self.b.ausbau.liste.get_mut(&id) {
                    a.ort = ort.clone();
                }
                let mut eigen = s.eigen.clone();
                if let Some(ist) = self.blick().ausbau(lage, id, |w| s.v.nummer(&Ziel::Bauteil(w))) {
                    eigen.extend(unterschiede(&Teil::Ausbau(Box::new(soll.clone())), &Teil::Ausbau(Box::new(ist))));
                }
                return Ok(Bindung { ziel: Ziel::Ausbau(id), anschluss: false, eigen });
            }
        }
        let id = self.b.ausbau.naechste_id();
        self.b.ausbau.liste.insert(id, neu(id));
        self.ausbau.insert((s.ix, id));
        Ok(s.eigene(Ziel::Ausbau(id)))
    }

    /// Raum in einem Geschosstyp. Abweichungen, die nur der Geschosstyp kennt,
    /// gehen mit, solange das Geschoss dort nichts Eigenes hat.
    fn raum(&mut self, s: Stand, soll: &Raumteil, vorher: Option<&Teil>) -> R<Bindung> {
        let lage = s.v.lage.nach(&soll.lage);
        if let (Some(Bindung { ziel: Ziel::Raum(id), .. }), Some(Teil::Raum(ist))) = (s.bisher, s.ist) {
            let alt = match vorher {
                Some(Teil::Raum(r)) => &r.eigen,
                _ => &soll.eigen,
            };
            let mut vorgaben = Vorgaben::new();
            for nr in alt.keys().chain(soll.eigen.keys()) {
                let (a, n) = (alt.get(nr), soll.eigen.get(nr));
                if a != n && ist.eigen.get(nr) == a {
                    vorgaben.insert(*nr, n.cloned());
                }
            }
            if !self.rt.stelle(*id)?.lage.gleich(&lage) {
                self.umsetzen(*id, lage)?;
            }
            if !vorgaben.is_empty() {
                self.setzen(*id, None, &vorgaben)?;
            }
            return Ok(s.eigene(Ziel::Raum(*id)));
        }
        let hier = |v: &Vorkommen| v.typ == soll.typ && v.geschoss == s.v.geschoss && v.lage.gleich(&lage);
        let da = self.rt.vorkommen.iter().find(|(id, v)| hier(v) && self.rt.eltern(**id).is_none());
        if let Some(id) = da.map(|(id, _)| *id) {
            return Ok(s.eigene(Ziel::Raum(id)));
        }
        let vorgaben = soll.eigen.iter().map(|(nr, e)| (*nr, Some(e.clone()))).collect();
        let id = self.einsetzen(soll.typ, soll.name.clone(), s.v.geschoss.clone(), lage, &vorgaben)?;
        Ok(s.eigene(Ziel::Raum(id)))
    }

    /// Merkt geänderte Raumangaben eines Typs für ein Vorkommen vor.
    pub fn raumangaben(&mut self, vid: u32, vorher: &[Raumangabe]) -> R<()> {
        let v = self.rt.stelle(vid)?;
        let (geschoss, lage) = (v.geschoss.clone(), v.lage);
        let neu = self.rt.typ(v.typ)?.raeume.clone();
        for r in neu {
            let alt = vorher.iter().find(|a| a.punkt.dist(r.punkt) <= TOL).cloned();
            if alt.as_ref() != Some(&r) {
                let punkt = lage.punkt(r.punkt);
                self.raumbuch.push(Raumeintrag { geschoss: geschoss.clone(), punkt, alt, neu: r });
            }
        }
        Ok(())
    }

    /// Öffnungen folgen geänderten Wänden, auch wenn sie nicht zum Typ gehören.
    fn nachziehen(&mut self) {
        for ix in 0..ebenen(&self.b) {
            let waende: BTreeMap<u32, Item> = self
                .plan(ix)
                .items
                .iter()
                .filter(|i| i.kind == Kind::Wall && self.beruehrt.contains(&i.id))
                .map(|w| (w.id, w.clone()))
                .collect();
            if waende.is_empty() {
                continue;
            }
            for o in &mut self.plan_mut(ix).items {
                let Some(w) = waende.get(&o.host).filter(|_| o.kind.is_opening()) else { continue };
                o.thick = w.thick;
                let m = mitte(o);
                let t = skalar(m - w.a, richtung(w));
                if (w.a + richtung(w) * t).dist(m) > 1e-9 {
                    auf_achse(o, w);
                }
            }
        }
    }
    /// Neue Teile dürfen keine fremden Wände überlagern.
    fn ueberlagerung(&self) -> R<()> {
        // Rand um die Achse, der jede Überlagerung enthält.
        let rand = |i: &Item| i.thick * 0.5 + 0.01;
        for ix in 0..ebenen(&self.b) {
            let doc = self.plan(ix);
            // Nach dem linken Rand geordnet genügt der Vergleich mit Bauteilen,
            // die im selben Streifen beginnen.
            let mut teile: Vec<(&Item, f64, f64)> = doc
                .items
                .iter()
                .filter(|i| i.kind == Kind::Wall || i.kind.is_opening())
                .map(|i| (i, i.a.x.min(i.b.x) - rand(i), i.a.x.max(i.b.x) + rand(i)))
                .collect();
            teile.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)));
            for (n, (t, _, bis)) in teile.iter().enumerate() {
                for (o, _, _) in teile[n + 1..].iter().take_while(|(_, von, _)| von <= bis) {
                    let neu = [t, o].into_iter().find(|i| self.beruehrt.contains(&i.id));
                    let wand = t.kind == Kind::Wall || o.kind == Kind::Wall;
                    let Some(neu) = neu.filter(|_| wand && crate::gruppe::conflicts(t, o)) else { continue };
                    let (t, o) = if neu.id == t.id { (*t, *o) } else { (*o, *t) };
                    let name = self.rt.besitzer(t.id).map_or_else(String::new, |(v, _)| format!("{}: ", self.rt.vorkommen[&v].name));
                    let titel = |i: &Item| format!("{} {}", crate::app::name(i.kind), i.id);
                    return Err(format!(
                        "{name}{} überlagert {} im {}. Lage ändern oder das vorhandene Bauteil anpassen.",
                        titel(t),
                        titel(o),
                        self.b.level_name(ix)
                    ));
                }
            }
        }
        Ok(())
    }

    /// Prüft die Arbeitskopie wie jede andere Projektänderung und liefert den
    /// neuen Stand. `d0` und `b0` sind der Stand vor dem Auftrag.
    pub fn abschliessen(mut self, d0: &Doc, b0: &Book) -> R<(Doc, Book, Raumtypen, Vec<String>)> {
        self.nachziehen();
        self.ueberlagerung()?;
        let Self { mut d, mut b, mut rt, mut hinweise, ausbau, raumbuch, .. } = self;
        b.sync(&d);
        crate::bindungen::follow(d0, b0, &mut d, &mut b)?;
        crate::identitaet::reconcile(d0, b0, &d, &mut b);
        let geschosse: Vec<Option<usize>> = raumbuch.iter().map(|r| ebene(&b, &r.geschoss)).collect();
        rt.geschosse_festlegen(&b);
        hinweise.extend(kopie::festlegen(&d, &mut b));
        let mut b = Plan::checked_identified(d0, b0, &d, b)?;
        for (ix, id) in &ausbau {
            if b.ausbau.get(*id).is_some() {
                crate::ausbau::geometrie::pruefe_ebene(&d, &b, *ix, &[*id])?;
            }
        }
        let offen = eintragen_raumbuch(&d, &mut b, &raumbuch, &geschosse);
        if offen > 0 {
            let wort = if offen == 1 { "Ein Raum ist" } else { "Mehrere Räume sind" };
            hinweise.push(format!("{wort} noch nicht geschlossen. Name und Belag dort später im Raumbuch eintragen."));
        }
        b.sync(&d);
        rt.pruefe()?;
        crate::detail::validate_geometry_edit(&d, &b)?;
        Ok((d, b, rt, hinweise))
    }
}

/// Trägt Namen, Nutzung und Belag ein. Liefert die Zahl offener Räume.
fn eintragen_raumbuch(d: &Doc, b: &mut Book, raumbuch: &[Raumeintrag], geschosse: &[Option<usize>]) -> usize {
    use crate::raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug};
    let mut offen = 0;
    for ix in 0..ebenen(b) {
        let hier: Vec<&Raumeintrag> = raumbuch.iter().zip(geschosse).filter(|(_, g)| **g == Some(ix)).map(|(r, _)| r).collect();
        let punkte: Vec<Pt> = hier.iter().map(|r| r.punkt).collect();
        // Ein Raum steht im Auftrag einmal. Die Angabe des Geschosstyps gilt vor
        // der des Raumtyps, sie kommt später.
        let mut angaben: BTreeMap<String, Angabe> = BTreeMap::new();
        for (r, stelle) in hier.iter().zip(stelle::stellen(d, b, ix, &punkte)) {
            let Some(stelle) = stelle else {
                offen += 1;
                continue;
            };
            let i = &stelle.angaben;
            let neu = |jetzt: &str, alt: Option<&str>, soll: &str| {
                let frei = alt.map_or(jetzt.is_empty(), |a| a == jetzt);
                (frei && jetzt != soll).then(|| soll.to_owned())
            };
            let alt = r.alt.as_ref();
            let name = neu(&i.name, alt.map(|a| a.name.as_str()), &r.neu.name);
            let nutzung = neu(&i.usage, alt.map(|a| a.nutzung.as_str()), &r.neu.nutzung);
            let bodenbelag = neu(&i.finish, alt.map(|a| a.bodenbelag.as_str()), &r.neu.bodenbelag);
            if name.is_some() || nutzung.is_some() || bodenbelag.is_some() {
                let a = angaben.entry(stelle.schluessel).or_insert_with(|| Angabe::neu(ix, Bezug::Punkt(r.punkt)));
                a.name = name.or(a.name.take());
                a.nutzung = nutzung.or(a.nutzung.take());
                a.bodenbelag = bodenbelag.or(a.bodenbelag.take());
            }
        }
        if angaben.is_empty() {
            continue;
        }
        match (Raumauftrag::Benennen { raeume: angaben.into_values().collect() }).anwenden(d, b) {
            Ok((rooms, _)) => b.rooms = rooms,
            Err(_) => offen += 1,
        }
    }
    offen
}

impl Raumtypen {
    /// Fortlaufender Name eines Vorkommens, etwa „Zimmer 7“.
    pub(super) fn freier_name(&self, typ: u32) -> String {
        let name = self.typen.get(&typ).map_or("Vorkommen", |t| t.name.as_str());
        let nummer = |v: &Vorkommen| v.name.strip_prefix(name)?.trim().parse::<u32>().ok();
        let letzte = self.vorkommen.values().filter_map(nummer).max().unwrap_or(0);
        format!("{name} {}", letzte + 1)
    }
    /// Ersetzt vorläufige Geschossbezüge durch die dauerhafte Kennung.
    pub(super) fn geschosse_festlegen(&mut self, b: &Book) {
        for v in self.vorkommen.values_mut() {
            if let Some(ix) = v.geschoss.strip_prefix(NEU).and_then(|n| n.parse::<usize>().ok()) {
                v.geschoss = b.identity.part("storey", ix);
            }
        }
    }
}

/// Alles, was das Einsetzen eines Teils braucht.
struct Stand<'a> {
    ix: usize,
    typ: &'a Typ,
    /// Vorkommen mit den schon gesetzten Teilen.
    v: &'a Vorkommen,
    nr: u32,
    bisher: Option<&'a Bindung>,
    ist: Option<&'a Teil>,
    eigen: Felder,
}
impl Stand<'_> {
    fn eigene(&self, ziel: Ziel) -> Bindung {
        Bindung { ziel, anschluss: false, eigen: self.eigen.clone() }
    }
    fn nutzt(&self, id: u32) -> bool {
        self.v.teile.values().any(|b| b.ziel == Ziel::Bauteil(id))
    }
}
