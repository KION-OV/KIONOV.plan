use super::*;
impl Network {
    /// AUF-15. Getrennte Enden bleiben offen, auch wenn sie in einer Flucht liegen.
    pub(crate) fn scan_strecken(
        b: &mut Book,
        medium: Service,
        strang: u16,
        aussen_mm: f64,
        sichtbar: &[[[f64; 3]; 2]],
        quelle: &str,
    ) -> Result<Vec<Id>, String> {
        if sichtbar.is_empty()
            || !(1..=999).contains(&strang)
            || !(1.0..=1000.).contains(&aussen_mm)
            || !medium.scan_rohr()
        {
            return Err("Rohrmedium, Strang und Außendurchmesser prüfen.".into());
        }
        let ix = b.index();
        let null = b.house.as_ref().map_or(0., |h| h.z(ix));
        let mut net = b.network.clone();
        let mut ids = Vec::new();
        for [a, z] in sichtbar {
            let [von, bis] = [*a, *z].map(|[x, y, h]| {
                let id = net.add(medium, strang, Open, ix, b, Pt::new(x, y), h - null);
                net.points.get_mut(&id).unwrap().name = format!("{quelle} · offenes Ende {id}");
                id
            });
            let id = net.connect(von, bis, b)?;
            net.links.get_mut(&id).unwrap().size = [aussen_mm; 2];
            ids.push(id);
        }
        net.validate()?;
        b.network = net;
        Ok(ids)
    }
    pub(crate) fn hat_scanstrecke(&self, id: u32) -> bool {
        self.links.contains_key(&id)
    }
}
