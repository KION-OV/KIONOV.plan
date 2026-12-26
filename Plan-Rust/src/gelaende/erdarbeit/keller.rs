//! Baugrube als eigene Planungsoberfläche. Messpunkte bleiben im Bestand.
use super::super::terrain::Node;
use super::*;
impl Site {
    pub(crate) fn can_pit(&self) -> bool {
        self.work.is_none()
    }
    pub(crate) fn pit(&mut self, h: &House, clear: f64, run: f64, wall: f64) -> R<(f64, f64, f64)> {
        if h.datum.ground != 1
            || !(0.3..=3.).contains(&clear)
            || !(0.1..=6.).contains(&run)
            || !(0.05..=1.5).contains(&wall)
        {
            return Err("Kellerbezug, Arbeitsraum und Böschungsbreite prüfen.".into());
        }
        if self.work.is_some() {
            return Err("Erdarbeiten liegen bereits vor. Bestehende Planung zuerst prüfen.".into());
        }
        let t = self
            .land
            .as_ref()
            .ok_or("Das Grundstück braucht eine Vermessung.")?;
        if !t.breaks.is_empty() {
            return Err("Vorhandene Bruchlinien vor der Baugrube separat verschneiden.".into());
        }
        if !t.holes.is_empty() {
            return Err("Das Gelände hat Aussparungen. Die Baugrube im 3D-Editor anlegen.".into());
        }
        let tin = t.triangulate()?;
        let plate = &h.levels[0].plate;
        let z = self.datum + h.z(0) - plate.depth();
        let mut lo = plate.outline[0];
        let mut hi = lo;
        for p in &plate.outline {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        }
        let rect = |r: f64| {
            [
                Pt::new(lo.x - r, lo.y - r),
                Pt::new(hi.x + r, lo.y - r),
                Pt::new(hi.x + r, hi.y + r),
                Pt::new(lo.x - r, hi.y + r),
            ]
        };
        let inner = rect(clear + wall * 0.5);
        let outer = rect(clear + wall * 0.5 + run);
        if !contains_path(&t.plot(), &outer) {
            return Err("Baugrube überschreitet die Grundstücksgrenze.".into());
        }
        let mut design = Terrain {
            source: "Keller · Baugrube".into(),
            ..Default::default()
        };
        let mut map = vec![None; t.points.len()];
        for (i, p) in t.points.iter().enumerate() {
            if !super::super::terrain::inside(p.p, &outer) {
                map[i] = Some(design.points.len());
                design.points.push(p.clone());
            }
        }
        for &i in &t.limits {
            design
                .limits
                .push(map[i].ok_or("Grube berührt einen Grenzpunkt.")?)
        }
        for (j, ring) in [inner, outer].iter().enumerate() {
            let start = design.points.len();
            for (i, &p) in ring.iter().enumerate() {
                let top = t.height(&tin, p).ok_or("Höhe der Grubenkante fehlt.")?;
                if top <= z {
                    return Err(
                        "Kellersohle liegt über dem Bestand. Geländeanschluss prüfen.".into(),
                    );
                }
                design.points.push(Node {
                    code: format!("KGR{j}{i}"),
                    p,
                    z: if j == 0 { z } else { top },
                });
                design.breaks.push([start + i, start + (i + 1) % 4]);
                if j == 1 {
                    design.breaks.push([start + i - 4, start + i]);
                }
            }
        }
        let target = Target::Points(design);
        let q = Calculation::build(t, &target)?;
        let totals = q.result.totals;
        if totals.fill > 0.001 {
            return Err(
                "Gelände außerhalb der Baugrube würde aufgefüllt. Bruchlinien prüfen.".into(),
            );
        }
        self.work = Some(Box::new(Work {
            version: VER,
            source: code(t),
            design: target,
            origin: None,
            forms: None,
            interval: 0.5,
            lines: false,
            display: Stage::Design,
            design_3d: true,
            totals,
        }));
        self.show_land = true;
        self.validate()?;
        Ok((z, platte::flaeche(&inner), totals.cut))
    }
}
