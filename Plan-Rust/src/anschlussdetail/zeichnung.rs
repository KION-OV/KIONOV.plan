//! Ergebnisse als Ergänzung zur Anschlusszeichnung (DET-05). Fenster und
//! Planbuch zeigen dieselbe Zeichnung. Fachbegriffe stehen in der Sprache des
//! Blatts, Produktnamen und Personen im Wortlaut.
use super::{
    befestigung::{self, Befestigungsplan},
    sprache::Texte,
    verlauf::{self, Ebene, Stelle, Verlauf},
    Abdichtung, Befestigung, Freigabestand, Grundlage,
};
use crate::{
    anschlusskante::{fensteranschluss, zahl},
    detail::{Book, Cut},
    detailstufe::{Fund, Linie, Zusatz},
    kern::Doc,
    planbuch::Sprache,
};

const BEFESTIGUNG: u32 = 0x8a2f5c;
const VERSCHATTUNG: u32 = 0x4a5560;
const WARTUNG: u32 = 0x5f7f2e;

fn farbe(e: Ebene) -> u32 {
    match e {
        Ebene::Daemmung => 0xc27c0e,
        Ebene::Innen => 0x00788c,
        Ebene::Aussen => 0x2b4fa0,
    }
}

/// Kurzer Stand für den Fuß der Zeichnung.
pub(super) fn schluss(paket: &str, offen: usize, f: &Freigabestand) -> String {
    match (offen, f) {
        (0, Freigabestand::Gueltig(name)) => format!("{paket}: freigegeben von {name}"),
        (0, Freigabestand::Veraltet(_)) => format!("{paket}: Freigabe veraltet"),
        (0, Freigabestand::Offen) => format!("{paket}: Vorschlag, nicht freigegeben"),
        (n, Freigabestand::Offen) => format!("{paket}: {n} offen"),
        (n, _) => format!("{paket}: {n} offen, Freigabe veraltet"),
    }
}

/// Verlauf der Ebenen und Fundstellen. Die Nummern folgen der Liste der Stellen.
pub(super) fn abdichtung(v: &Verlauf, a: &Abdichtung, f: &Freigabestand, s: Sprache) -> Zusatz {
    let linien = v
        .zuege
        .iter()
        .map(|z| Linie {
            seite: z.seite,
            punkte: z.punkte.clone(),
            farbe: farbe(z.ebene),
            belegt: z.belegt,
            name: s.satz(z.ebene.titel()),
            text: match z.ebene {
                // Ein belegter Zug nennt das Produkt oder den Schwellenanschluss.
                Ebene::Innen | Ebene::Aussen if z.belegt => s.name_mit_mass(&z.text),
                _ => s.satz(&z.text),
            },
            kennung: format!("ebene:{}", z.ebene.titel()),
        })
        .collect();
    let schluss = s.satz(&schluss("Abdichtung", v.sperren(a).len(), f));
    Zusatz { linien, funde: funde("", &v.stellen, s), schluss, ebenen: true, sprache: s }
}

/// Nummern folgen der Liste der Stellen. `vorsatz` trennt die beiden Pakete auf
/// einem gemeinsamen Blatt.
fn funde(vorsatz: &str, stellen: &[Stelle], sprache: Sprache) -> Vec<Fund> {
    stellen
        .iter()
        .enumerate()
        .filter(|(_, s)| s.art.sperrt())
        .map(|(i, s)| {
            let mass = s.mm.map(|m| sprache.zahl(&format!("{} mm", zahl(m))));
            let teile = [s.ebene.map(|e| sprache.satz(e.titel())), mass];
            Fund {
                seite: s.seite,
                nr: format!("{vorsatz}{}", i + 1),
                ort: [(s.von[0] + s.bis[0]) * 0.5, (s.von[1] + s.bis[1]) * 0.5],
                name: sprache.satz(s.art.titel()),
                text: teile.into_iter().flatten().collect::<Vec<_>>().join(" · "),
            }
        })
        .collect()
}

/// Achsen der Befestigung, Kasten, Führungsschiene und Wartungsraum.
pub(super) fn befestigung(p: &Befestigungsplan, b: &Befestigung, f: &Freigabestand, s: Sprache) -> Zusatz {
    let mittel = b.mittel.get(&p.anschluss).map(|m| m.bezeichnung.trim()).filter(|t| !t.is_empty());
    let grund = p.grund.as_ref().map_or("Grund offen", |g| g.name.as_str());
    let achsen = p.achsen.iter().map(|a| Linie {
        seite: a.seite,
        punkte: a.punkte.to_vec(),
        farbe: BEFESTIGUNG,
        belegt: p.grund.is_some(),
        name: mittel.map_or_else(|| s.satz("Befestigung"), str::to_owned),
        text: s.satz(&match p.punkte.len() {
            0 => grund.to_owned(),
            1 => format!("{grund} · 1 Punkt"),
            n => format!("{grund} · {n} Punkte"),
        }),
        kennung: "befestigung".into(),
    });
    let koerper = p.koerper.iter().map(|k| {
        let [[x0, z0], [x1, z1]] = k.feld;
        Linie {
            seite: k.seite,
            punkte: vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1], [x0, z0]],
            farbe: if k.raum { WARTUNG } else { VERSCHATTUNG },
            belegt: !k.raum,
            name: s.satz(&k.name),
            text: s.zahl(&format!("{} × {} mm", zahl(x1 - x0), zahl(z1 - z0))),
            kennung: format!("koerper:{}", k.name),
        }
    });
    Zusatz {
        linien: achsen.chain(koerper).collect(),
        funde: funde("B", &p.stellen, s),
        schluss: s.satz(&schluss("Befestigung", p.sperren(b).len(), f)),
        ebenen: false,
        sprache: s,
    }
}

/// Ergänzung für ein Blatt des Planbuchs. Ohne eigene Angaben bleibt das Blatt
/// unverändert, damit bestehende Planstände gültig bleiben.
pub(crate) fn zusatz(doc: &Doc, book: &Book, id: u32, cut: Cut, s: Sprache) -> Option<Zusatz> {
    let d = book.anschlussdetails.zu(id)?;
    let anschluss = fensteranschluss(cut)?;
    let g = Grundlage::neu(doc, book, id).ok()?;
    let mut teile = Vec::new();
    if !d.abdichtung.leer() {
        let v = verlauf::ableiten(&g, &d.abdichtung, anschluss);
        teile.push(abdichtung(&v, &d.abdichtung, &v.freigabe(Some(d)), s));
    }
    if !d.befestigung.leer() {
        let p = befestigung::ableiten(&g, &d.abdichtung, &d.befestigung, anschluss);
        teile.push(befestigung(&p, &d.befestigung, &p.freigabe(Some(d)), s));
    }
    teile.into_iter().reduce(Zusatz::mit)
}
