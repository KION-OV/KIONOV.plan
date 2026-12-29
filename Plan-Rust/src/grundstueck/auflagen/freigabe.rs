//! Fachliche Freigabe einer Hauslage. Sie gehört immer einer Person, gilt für
//! genau den geprüften Stand und erlischt mit jeder Änderung daran.
use super::haus::Hauslage;
use super::pruefung::{pruefen, Pruefung};
use super::*;
use crate::detail::Book;
use crate::wegsuche::grenzwert::Urteil;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freigabe {
    pub hauslage: String,
    pub person: String,
    pub rolle: String,
    pub datum: String,
    /// Prüfsumme über Grundstück, Gelände, Haus, Auflagen und Regelprofile.
    pub stand: String,
}
impl Freigabe {
    pub(super) fn pruefen(&self) -> R<()> {
        text(&self.hauslage, 80, "Hauslage der Freigabe")?;
        text(&self.person, 80, "Name der freigebenden Person")?;
        text(&self.rolle, 80, "Fachliche Rolle")?;
        if self.datum.is_empty() || self.stand.len() != 64 {
            return Err("Die Freigabe braucht ein Datum und den geprüften Stand.".into());
        }
        stand_pruefen(&self.datum, "Freigabedatum")
    }
}

/// Alles, wovon das Ergebnis der Prüfung abhängt.
#[derive(Serialize)]
struct Geprueft<'a> {
    flurstuecke: Vec<Flurstueck>,
    lage: Option<Lage>,
    projektnull: f64,
    gelaende: String,
    haus: &'a Hauslage,
    auflagen: &'a [Auflage],
    ausnahmen: Vec<&'a Ausnahme>,
    profile: Vec<String>,
    bezug: &'a regelwerk::Projektbezug,
    #[serde(skip_serializing_if = "Option::is_none")]
    grenzen: Option<&'a Grenzbezug>,
}
fn stand(book: &Book, haus: &Hauslage) -> R<String> {
    let g = book.site.grundstueck.as_deref().ok_or("Zuerst ein Kataster einlesen.")?;
    let namen = g.baugrundstueck();
    let flurstuecke = g.parzellen()?.into_iter().map(|p| p.flurstueck).filter(|f| namen.contains(&f.kennung)).collect();
    Ok(crate::rechnung::pruefsumme(&Geprueft {
        flurstuecke,
        lage: g.lage,
        projektnull: book.site.projektnull(),
        gelaende: book.site.gelaendesumme(),
        haus,
        auflagen: &g.auflagen.liste,
        ausnahmen: g.auflagen.ausnahmen.iter().filter(|x| x.hauslage == haus.name).collect(),
        profile: book.regelwerk.auswahl_profile().iter().map(|p| p.inhalt()).collect(),
        bezug: &book.regelwerk.bezug,
        grenzen: g.auflagen.grenzen.as_ref(),
    }))
}

/// Alle Gründe gegen eine Freigabe. Leer heißt freigabefähig.
pub(crate) fn sperren(book: &Book, p: &Pruefung) -> Vec<String> {
    let mut out = Vec::new();
    let Some(g) = book.site.grundstueck.as_deref() else {
        return vec!["Das Kataster fehlt.".into()];
    };
    let a = &g.auflagen;
    if a.liste.is_empty() {
        out.push("Es sind keine Auflagen eingetragen.".into());
    }
    for b in &p.befunde {
        match &b.urteil {
            Urteil::Abweichung(t) => out.push(format!("{}: Abweichung, {t}.", b.titel())),
            Urteil::Offen(t) => out.push(format!("{} ist offen: {t}.", b.titel())),
            Urteil::Eingehalten => {}
        }
    }
    // LAND-14: Was außerhalb steht, ist mit den Auflagen dieses Grundstücks
    // nicht geprüft. Eine Ausnahme von einer Auflage hilft hier nicht.
    out.extend(p.ueberbau.iter().map(|t| format!("{t}.")));
    // Auch eine unnötige Ausnahme muss belegt sein, sonst bleibt sie als
    // stillschweigende Zusage im Projekt stehen.
    // EUR-08: Eine Entscheidung für andere Flurstücke zählt hier nicht.
    let r = &book.regelwerk;
    let namen = g.baugrundstueck();
    let eigene: Vec<&Ausnahme> = a.ausnahmen.iter().filter(|x| x.hauslage == p.hauslage && (x.flurstuecke.is_empty() || x.umfasst(namen))).collect();
    for x in &eigene {
        let was = format!("{}{}", x.auflage, if x.unten { " · Untergeschosse" } else { "" });
        if !x.belegt() {
            out.push(format!("Unbelegte Ausnahme von {was}: Es fehlt {}.", x.fehlt().join(" und ")));
        } else if let (Err(t), Some(Ergebnis::Erteilt)) = (x.wirkung(r, namen), x.entscheidung.as_ref().map(|e| e.ergebnis)) {
            out.push(format!("Ausnahme von {was}: {t}."));
        }
    }
    if a.grenzen.is_none() && !a.liste.is_empty() {
        out.push("Für die Grundstücksgrenzen ist keine Grundlage eingetragen.".into());
    }
    if !p.entwurf.is_empty() {
        out.push(format!("Das Baugrundstück ist ein Entwurf: {}.", p.entwurf.join(", ")));
    }
    let bescheide = eigene.iter().filter_map(|x| x.entscheidung.as_ref()?.bescheid.clone());
    let genutzt: BTreeSet<Bindung> = a.liste.iter().flat_map(Auflage::bindungen).chain(a.grenzen.iter().map(|x| x.grundlage.clone())).chain(bescheide).collect();
    let profile: BTreeSet<(&str, &str)> = genutzt.iter().map(|b| (b.profil.as_str(), b.fassung.as_str())).collect();
    for (k, f) in profile {
        if let Some(q) = r.profil(k, f) {
            out.extend(q.sperren(&r.bezug).iter().map(|s| s.zeile()));
        }
    }
    if !genutzt.is_empty() {
        match r.aktuell() {
            Some(s) if s.freigegeben() && !r.abweichend() => {}
            Some(_) => out.push("Die gewählten Regelprofile sind nicht als Regelstand freigegeben.".into()),
            None => out.push("Zu den Regelprofilen fehlt ein eingefrorener Regelstand.".into()),
        }
    }
    out
}

/// Gültige Freigabe der Hauslage. Nach einer Änderung gilt sie nicht mehr.
pub(crate) fn gilt<'a>(book: &'a Book, haus: &Hauslage, p: &Pruefung) -> Option<&'a Freigabe> {
    let g = book.site.grundstueck.as_deref()?;
    let f = g.auflagen.freigaben.iter().rev().find(|f| f.hauslage == haus.name)?;
    (stand(book, haus).ok()? == f.stand && sperren(book, p).is_empty()).then_some(f)
}

/// EUR-08: Freigabe, die durch eine spätere Änderung nicht mehr gilt.
pub(crate) fn veraltet<'a>(book: &'a Book, haus: &Hauslage, p: &Pruefung) -> Option<&'a Freigabe> {
    let g = book.site.grundstueck.as_deref()?;
    let f = g.auflagen.freigaben.iter().rev().find(|f| f.hauslage == haus.name)?;
    gilt(book, haus, p).is_none().then_some(f)
}

impl crate::app::Plan {
    /// Gibt eine Hauslage frei. Nur aus der Oberfläche durch eine Person, der
    /// Agent hat dafür keinen Auftrag.
    pub(crate) fn auflagen_freigeben(&mut self, hauslage: &str, person: &str, rolle: &str, datum: &str) -> R<String> {
        let haus = haus::finden(&self.doc, &self.book, hauslage)?;
        let p = pruefen(&self.book, &haus)?;
        let offen = sperren(&self.book, &p);
        if !offen.is_empty() {
            return Err(format!("{hauslage} ist nicht freigabefähig. {}", offen.join(" ")));
        }
        let f = Freigabe {
            hauslage: hauslage.into(),
            person: person.trim().into(),
            rolle: rolle.trim().into(),
            datum: datum.trim().into(),
            stand: stand(&self.book, &haus)?,
        };
        f.pruefen()?;
        let mut b = self.book.clone();
        let g = b.site.grundstueck.as_mut().ok_or("Zuerst ein Kataster einlesen.")?;
        g.auflagen.freigaben.retain(|x| x.hauslage != hauslage);
        g.auflagen.freigaben.push(f);
        g.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)?;
        Ok(format!("{hauslage} freigegeben durch {}.", person.trim()))
    }
}
