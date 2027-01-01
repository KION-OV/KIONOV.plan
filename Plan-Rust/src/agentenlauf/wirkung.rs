//! Zwei getrennte Modellstände gehen durch dieselben Rechner wie LIVE-04.
//! Nur vollständige, belegte Paare ergeben eine Zahl im Vergleich.
use super::{Halt, R};
use crate::{
    detail::Book,
    kern::Doc,
    mitrechnung::{
        self,
        entscheidung::{
            vergleich::{fachname, Gesamtstand, Lage, Vergleich},
            zahl,
        },
        Fach, Guete, Modellstand,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wirkung {
    pub fach: Fach,
    pub text: String,
    pub ort: Option<(usize, u32)>,
}
impl Wirkung {
    pub(crate) fn zeigen(&self, p: &mut crate::app::Plan) {
        use crate::einstieg::Action;
        if let Some((ix, id)) = self.ort {
            p.meldung_zeigen(ix, id);
        } else {
            p.run_entry_action(match self.fach {
                Fach::Kosten => Action::Costs,
                Fach::Tragwerk => Action::Tragwerkslauf,
                Fach::Energie | Fach::Raumluft => Action::Analysis,
            });
        }
    }
}
fn stand(d: &Doc, b: &Book, revision: [u64; 2], h: &Halt) -> R<Gesamtstand> {
    let m = Modellstand {
        doc: d.clone(),
        book: b.clone(),
        revision,
    };
    let mut g = Gesamtstand::neu(revision);
    for r in mitrechnung::rechner().into_iter().filter(|r| r.fach() != Fach::Kosten) {
        h.atempause()?;
        let ergebnis = r
            .rechne(&m, h.abbruch())
            .and_then(|s| s.ok_or_else(|| "Prüfung unterbrochen".into()));
        g.eintragen(r.fach(), revision, ergebnis);
    }
    Ok(g)
}
pub(super) fn vergleichen(d: &Doc, b: &Book, neu: &crate::app::Plan, h: &Halt) -> R<Vec<Wirkung>> {
    let alt = stand(d, b, [0, 0], h)?;
    let nach = stand(&neu.doc, &neu.book, [1, 1], h)?;
    let mut aus = Vec::new();
    for f in Vergleich::neu(&alt, &nach).faecher {
        if f.fach == Fach::Kosten {
            continue;
        }
        let name = fachname(f.fach);
        let mut zeile = |text: String, ort| {
            aus.push(Wirkung {
                fach: f.fach,
                text: format!("{name} · {text}"),
                ort,
            })
        };
        let mut offen = f.grundtext(["Bestand", "Vorschlag"]);
        for g in [&alt, &nach] {
            if let Lage::Da(s) | Lage::Offen(s) = g.lage(f.fach) {
                if let Some(t) = s.offen.first() {
                    offen = Some(t.clone());
                }
                if let Some(t) = s.annahmen.first() {
                    offen = Some(format!("Annahme · {t}"));
                }
                if s.guete != Guete::Gerechnet && offen.is_none() {
                    offen = Some("Eingaben noch nicht bestätigt".into());
                }
            }
        }
        if let Some(t) = offen {
            zeile(t, None);
        } else {
            for w in f.werte.iter().filter(|w| w.geaendert()).take(3) {
                if let (Some(a), Some(b), Some(_)) = (w.vorher, w.nachher, w.delta) {
                    zeile(
                        format!(
                            "{} · {} → {}",
                            w.name,
                            zahl::betrag(a, &w.einheit),
                            zahl::betrag(b, &w.einheit)
                        ),
                        None,
                    );
                }
            }
        }
        for m in f.dazu().into_iter().take(3) {
            zeile(m.text.clone(), m.ort);
        }
    }
    Ok(aus)
}
