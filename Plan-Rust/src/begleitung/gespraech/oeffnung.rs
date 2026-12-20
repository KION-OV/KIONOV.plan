use super::*;
use crate::detail::Book;

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Windows {
    breite_mm: u16,
    hoehe_mm: u16,
    bruestung_mm: u16,
    anzahl: u16,
    lage: Layout,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case", deny_unknown_fields)]
enum Layout {
    Mittig {},
    GleicheAbstaende {},
    Achsen {
        erste_mitte_mm: u32,
        raster_mm: Option<u32>,
    },
}

impl Windows {
    pub(super) fn insert(&self, doc: &Doc, wall: &Item) -> R<Doc> {
        if !(1..=64).contains(&self.anzahl)
            || !(150..=6000).contains(&self.breite_mm)
            || !(150..=6000).contains(&self.hoehe_mm)
        {
            return Err("Fensteranzahl oder Öffnungsmaße außerhalb des Direktbereichs.".into());
        }
        let count = f64::from(self.anzahl);
        let width = f64::from(self.breite_mm);
        let length = wall.a.dist(wall.b) * 1000.;
        let (first, pitch) = match self.lage {
            Layout::Mittig {} if self.anzahl == 1 => (length / 2., 0.),
            Layout::GleicheAbstaende {} => {
                let pier = (length - count * width) / (count + 1.);
                if pier <= 0. {
                    return Err("Kein Platz für die Fensterreihe.".into());
                }
                (pier + width / 2., pier + width)
            }
            Layout::Achsen {
                erste_mitte_mm,
                raster_mm: None,
            } if self.anzahl == 1 => (f64::from(erste_mitte_mm), 0.),
            Layout::Achsen {
                erste_mitte_mm,
                raster_mm: Some(raster),
            } if self.anzahl > 1 && f64::from(raster) > width => {
                (f64::from(erste_mitte_mm), f64::from(raster))
            }
            _ => return Err("Anzahl und Achsabstand der Fenster prüfen.".into()),
        };
        let mut ops = Vec::with_capacity(self.anzahl as usize);
        for index in 0..self.anzahl {
            let mut item = Item {
                kind: Kind::Window,
                host: wall.id,
                thick: wall.thick,
                height: f64::from(self.hoehe_mm) / 1000.,
                sill: f64::from(self.bruestung_mm) / 1000.,
                ..Default::default()
            };
            item.set_opening_span(
                wall,
                (first + f64::from(index) * pitch) / 1000.,
                width / 1000.,
            );
            ops.push(Op::Add { item });
        }
        crate::kern::apply(doc, &ops)
    }
}

// Alle Bezüge entlang der gezeichneten Wandachse, ohne Rundung der Bestandsgeometrie.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Position {
    Mittig {},
    AbStart { abstand_mm: u32 },
    AbEnde { abstand_mm: u32 },
    StartHalten {},
    EndeHalten {},
    Versatz { delta_mm: i32 },
}

impl Position {
    pub(super) fn center(&self, length: f64, width: f64, existing: Option<(f64, f64)>) -> R<f64> {
        let half = width / 2.;
        let c = match (self, existing) {
            (Self::Mittig {}, _) => length / 2.,
            (Self::AbStart { abstand_mm }, _) => f64::from(*abstand_mm) / 1000. + half,
            (Self::AbEnde { abstand_mm }, _) => length - f64::from(*abstand_mm) / 1000. - half,
            (Self::StartHalten {}, Some((c, w))) => c + (width - w) / 2.,
            (Self::EndeHalten {}, Some((c, w))) => c - (width - w) / 2.,
            (Self::Versatz { delta_mm }, Some((c, _))) => c + f64::from(*delta_mm) / 1000.,
            _ => return Err("Diese Lage braucht eine bestehende Öffnung.".into()),
        };
        if c < half - 1e-8 || c + half > length + 1e-8 {
            return Err("Öffnung reicht über das Wandende hinaus.".into());
        }
        Ok(c)
    }
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Edit {
    breite_mm: Option<u16>,
    mitte_mm: Option<u32>,
    lage: Option<Position>,
    hoehe_mm: Option<u16>,
    bruestung_mm: Option<u16>,
    band_wechseln: bool,
    seite_wechseln: bool,
}

pub(super) fn resolve(items: &[Item], id: u32, selected: Option<u32>, kind: Kind) -> Option<&Item> {
    let mut matches = items.iter().filter(|i| i.kind == kind && i.host == id);
    if let Some(selected) = selected {
        return matches.find(|opening| opening.id == selected);
    }
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Connection {
    rahmentiefe_mm: Option<u16>,
    einrueckung_mm: Option<u16>,
    fuge_mm: Option<u16>,
    ueberdaemmung_mm: Option<u16>,
    glas_mm: Option<u16>,
    ueberstand_mm: Option<u16>,
    neigung_grad: Option<f32>,
}

impl Connection {
    pub(super) fn apply(
        &self,
        book: &mut Book,
        wall: &Item,
        spec: &Spec,
        base: &Target,
        created: &[u32],
    ) -> R<Vec<String>> {
        if self == &Self::default() {
            return Err("Es fehlen Angaben zum Fensteranschluss.".into());
        }
        let targets = if created.is_empty() {
            vec![
                resolve(&base.base.members, wall.id, base.opening, Kind::Window)
                    .ok_or("Bitte genau ein Fenster binden.")?
                    .id,
            ]
        } else {
            created.to_vec()
        };
        let mut lines = Vec::new();
        for id in targets {
            if book.types.label(id).is_some() {
                return Err("Typgebundenen Anschluss im Typ bearbeiten.".into());
            }
            let mut detail = spec.clone();
            if let Some(old) = book.windows.get(&id) {
                detail.window_from(old);
            }
            let mut changes = Vec::new();
            for (k, value) in [
                self.rahmentiefe_mm.map(f32::from),
                self.einrueckung_mm.map(f32::from),
                self.fuge_mm.map(f32::from),
                self.ueberdaemmung_mm.map(f32::from),
                self.glas_mm.map(f32::from),
                self.ueberstand_mm.map(f32::from),
                self.neigung_grad,
            ]
            .into_iter()
            .enumerate()
            {
                let Some(v) = value else { continue };
                let index = k + 4;
                let old = detail.get(index);
                if old != v {
                    changes.push(format!(
                        "{} {} → {} {}",
                        crate::detail::FIELDS[index].1,
                        old,
                        v,
                        if index == 10 { "°" } else { "mm" }
                    ));
                    *detail.value(index) = v;
                }
            }
            if detail.partition() && detail.overlap > 0. {
                return Err("Überdämmung ohne Dämmschicht prüfen.".into());
            }
            if changes.is_empty() {
                continue;
            }
            detail.range()?;
            lines.push(format!("Fenster #{id} · {}", changes.join(" · ")));
            book.windows.insert(id, detail);
        }
        Ok(lines)
    }
}

pub(super) fn context(target: &Target, kind: Kind) -> Option<serde_json::Value> {
    let items = &target.base.members;
    let wall = items.iter().find(|i| i.id == target.base.wall)?;
    let opening = resolve(items, wall.id, target.opening, kind)?;
    let detail=(kind==Kind::Window).then(|| {
        let s=target.window_specs.iter().find(|(id,_)|*id==opening.id).map_or(&target.spec,|(_,s)|s);
        json!({"rahmentiefe_mm":s.frame,"einrueckung_mm":s.recess,"fuge_mm":s.gap,
            "ueberdaemmung_mm":s.overlap,"glas_mm":s.glass,"ueberstand_mm":s.projection,"neigung_grad":s.slope})
    });
    Some(json!({
        "fensterdetail":detail,
          "sturz":target.spec.opening_lintel(opening)
              .map(|[h,a]|json!({"hoehe_mm":h,"auflager_mm":a})),
        "ab_start_mm": ((opening.opening_center(wall)-opening.a.dist(opening.b)/2.)*1000.).round(),
        "ab_ende_mm": ((wall.a.dist(wall.b)-opening.opening_center(wall)-opening.a.dist(opening.b)/2.)*1000.).round(),
        "breite_mm": (opening.a.dist(opening.b)*1000.).round(),
        "hoehe_mm": (opening.height*1000.).round(),
        "mitte_mm": (opening.opening_center(wall)*1000.).round(),
        "bruestung_mm": (kind == Kind::Window).then_some((opening.sill*1000.).round()),
        "band_am_wandstart": (kind == Kind::Door).then_some(opening.a.dist(wall.a) < opening.b.dist(wall.a))
    }))
}

pub(super) fn check_binding(book: &Book, opening: &Item) -> R<()> {
    if book.types.label(opening.id).is_some() {
        return Err("Typgebundene Öffnung im Typ bearbeiten.".into());
    }
    Ok(())
}

impl Edit {
    pub(super) fn width(mm: u16) -> Self {
        Self { breite_mm: Some(mm), ..Self::default() }
    }

    pub(super) fn sill(mm: u16) -> Self {
        Self { bruestung_mm: Some(mm), ..Self::default() }
    }

    pub(super) fn centered() -> Self {
        Self { lage: Some(Position::Mittig {}), ..Self::default() }
    }

    pub(super) fn apply(
        &self,
        doc: &Doc,
        book: &Book,
        wall: &Item,
        selected: Option<u32>,
        kind: Kind,
    ) -> R<(Doc, String)> {
        let old = resolve(&doc.items, wall.id, selected, kind)
            .ok_or("Bitte die gewünschte Öffnung direkt binden.")?;
        check_binding(book, old)?;
        let window = kind == Kind::Window;
        let width_range = if window { 150..=6000 } else { 500..=2400 };
        if self == &Self::default()
            || window && (self.band_wechseln || self.seite_wechseln)
            || !window && self.bruestung_mm.is_some()
            || self.breite_mm.is_some_and(|v| !width_range.contains(&v))
            || self
                .hoehe_mm
                .is_some_and(|v| !(if window { 150..=6000 } else { 500..=6000 }).contains(&v))
        {
            return Err(
                "Öffnungsänderung fehlt, ist unzulässig oder liegt außerhalb des Direktbereichs."
                    .into(),
            );
        }
        let mut opening = old.clone();
        let width = old.a.dist(old.b);
        let center = old.opening_center(wall);
        let mut changes = vec![format!(
            "{} #{}",
            if window { "Fenster" } else { "Tür" },
            old.id
        )];
        if self.lage.is_some() && self.mitte_mm.is_some() {
            return Err("Nur einen Lagebezug pro Öffnung wählen.".into());
        }
        if self.breite_mm.is_some() || self.mitte_mm.is_some() || self.lage.is_some() {
            let w = self.breite_mm.map_or(width, |v| v as f64 / 1000.);
            let c = match &self.lage {
                Some(pos) => pos.center(wall.a.dist(wall.b), w, Some((center, width)))?,
                None => self.mitte_mm.map_or(center, |v| v as f64 / 1000.),
            };
            opening.set_opening_span(wall, c, w);
            changes.push(format!(
                "Breite {:.0} → {:.0} mm · Mitte ab Start {:.0} → {:.0} mm",
                width * 1000.,
                w * 1000.,
                center * 1000.,
                c * 1000.
            ));
        }
        if let Some(h) = self.hoehe_mm {
            opening.height = h as f64 / 1000.;
            changes.push(format!("Höhe {:.0} → {h} mm", old.height * 1000.));
        }
        if let Some(h) = self.bruestung_mm {
            opening.sill = h as f64 / 1000.;
            changes.push(format!("Brüstung {:.0} → {h} mm", old.sill * 1000.));
        }
        if self.band_wechseln {
            opening.reverse_hinge();
            changes.push("Band gewechselt".into());
        }
        if self.seite_wechseln {
            opening.back_swing = !opening.back_swing;
            changes.push("Öffnungsseite gewechselt".into());
        }
        Ok((
            crate::kern::apply(doc, &[Op::Set { item: opening }])?,
            changes.join(" · "),
        ))
    }
}
