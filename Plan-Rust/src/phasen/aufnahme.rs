//! ENT-04 · Bauteile aus einem Papierplan stehen schon am Haus. Sie kommen in
//! den festgehaltenen Bestand, ohne ihn sonst zu ändern.
use super::*;

impl Baseline {
    /// Hält den ganzen Stand als Bestand fest. Nur für ein vorher leeres Projekt.
    pub(crate) fn aus_papierplan(doc: &Doc, book: &Book, quelle: &str) -> Self {
        let mut b = Self::read(doc, book);
        for f in &mut b.0 {
            f.source = quelle.to_owned();
        }
        b
    }

    /// Ergänzt neue Bauteile eines Geschosses. Vorhandene bleiben unberührt.
    pub(crate) fn ergaenzen(&mut self, doc: &Doc, book: &Book, ix: usize, neu: &BTreeSet<u32>) -> Result<(), String> {
        let stand = Self::read(doc, book);
        let von = stand.0.get(ix).ok_or("Das Geschoss fehlt.")?;
        let quelle = self.0.first().map_or_else(String::new, |f| f.source.clone());
        if !self.0.iter().any(|f| f.uid == von.uid) {
            let leer = Floor {
                source: quelle,
                uid: von.uid.clone(),
                z: von.z,
                doc: Doc::default(),
                keys: BTreeMap::new(),
                balkone: von.balkone.clone(),
            };
            let platz = self.0.iter().position(|f| f.z > von.z).unwrap_or(self.0.len());
            self.0.insert(platz, leer);
        }
        let ziel = self.0.iter_mut().find(|f| f.uid == von.uid).ok_or("Das Geschoss fehlt.")?;
        // Eine früher abgebrochene Wand kann dieselbe Nummer getragen haben.
        let mut frei = ziel.doc.items.iter().chain(&von.doc.items).map(|i| i.id).max().unwrap_or(0);
        let mut nummern = BTreeMap::new();
        for i in von.doc.items.iter().filter(|i| neu.contains(&i.id)) {
            let belegt = ziel.doc.items.iter().any(|v| v.id == i.id);
            nummern.insert(
                i.id,
                if belegt {
                    frei += 1;
                    frei
                } else {
                    i.id
                },
            );
        }
        for i in von.doc.items.iter().filter(|i| neu.contains(&i.id)) {
            let mut teil = i.clone();
            teil.id = nummern[&i.id];
            if teil.kind.is_opening() {
                teil.host = match nummern.get(&i.host) {
                    Some(id) => *id,
                    None => {
                        // Die Wand gehört schon zum Bestand und behält dort ihre Nummer.
                        let k = von.keys.get(&i.host);
                        *ziel
                            .keys
                            .iter()
                            .find(|(_, v)| Some(*v) == k)
                            .ok_or("Die Wand der neuen Öffnung gehört nicht zum Bestand.")?
                            .0
                    }
                };
            }
            ziel.keys.insert(teil.id, von.keys[&i.id].clone());
            ziel.doc.items.push(teil);
        }
        self.validate()
    }

    /// Zahl der festgehaltenen Bauteile je Geschoss.
    #[cfg(test)]
    pub(crate) fn umfang(&self) -> Vec<usize> {
        self.0.iter().map(|f| f.doc.items.len()).collect()
    }
}
