//! Von der GlobalId im eigenen IFC-Export zurück zum Bauteil im Projekt.
use crate::{
    app::{Plan, Tool},
    detail::Book,
    ifc::global_id,
    kern::{Doc, Kind},
};

#[derive(Debug, PartialEq)]
pub(super) enum Ziel {
    Bauteil { geschoss: usize, id: u32 },
    Geschoss(usize),
}
/// Die Kennungen entstehen wie beim Export. So passt der Sprung auch dann,
/// wenn die Datei schon vor längerer Zeit geschrieben wurde.
pub(super) fn ziel(doc: &Doc, book: &Book, guid: &str) -> Option<Ziel> {
    let passt = |klasse: &str, key: &str| {
        global_id(&book.meta.uid, klasse, &book.identity.key(key)) == guid
    };
    let geschosse: Vec<&Doc> = match &book.house {
        Some(h) => (0..h.levels.len()).map(|i| h.doc(doc, i)).collect(),
        None => vec![doc],
    };
    for (geschoss, d) in geschosse.into_iter().enumerate() {
        for i in &d.items {
            let klasse = match i.kind {
                Kind::Wall => "WALL",
                Kind::Door => "DOOR",
                Kind::Window => "WINDOW",
                Kind::Light => "LIGHTFIXTURE",
                Kind::Air => "AIRTERMINAL",
                Kind::Line | Kind::Circle | Kind::Dim => continue,
            };
            if passt(klasse, &format!("item/{}", i.id)) {
                return Some(Ziel::Bauteil { geschoss, id: i.id });
            }
        }
        if passt("BUILDINGSTOREY", &format!("storey/{geschoss}"))
            || passt("SLAB", &format!("slab/{geschoss}"))
        {
            return Some(Ziel::Geschoss(geschoss));
        }
    }
    None
}
impl Plan {
    /// Wählt das Bauteil im Grundriss aus und wechselt dafür das Geschoss.
    pub(crate) fn zeige_ifc_bauteil(&mut self, guid: &str) -> Result<(), String> {
        let ziel = ziel(&self.doc, &self.book, guid).ok_or(
            "Zu diesem IFC-Objekt gibt es kein auswählbares Bauteil im Grundriss. In 3D lässt es sich freistellen.",
        )?;
        let (geschoss, id) = match ziel {
            Ziel::Bauteil { geschoss, id } => (geschoss, Some(id)),
            Ziel::Geschoss(i) => (i, None),
        };
        if geschoss != self.book.index() && !self.switch_floor(geschoss) {
            return Err(self.notice.as_ref().map_or_else(
                || "Das Geschoss lässt sich gerade nicht wechseln.".to_string(),
                |(text, _, _)| text.clone(),
            ));
        }
        if id.is_some() {
            self.tool(Tool::Select);
            self.select(id);
        }
        self.fit = true;
        Ok(())
    }
}
