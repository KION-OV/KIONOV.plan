//! Mindestabstand der Öffnungsunterkante zum Bestandsgelände.
use super::*;
use crate::gelaende::erdarbeit::entwurfsort::{raised_sill, window_minimum};

// Den Höhenbezug niemals als absolute Brüstung an die Wandaktion weitergeben.
pub(super) fn command(line: &str, it: bool) -> R<Option<f64>> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let ground = line.contains("gelände") || line.contains("terreno");
    if !ground
        || !(line.contains("fenster")
            || line.contains("finestr")
            || line.contains("brüstung")
            || line.contains("davanzale")
            || line.contains("geländeabstand"))
    {
        return Ok(None);
    }
    let help = if it {
        "Indica la distanza. Per esempio «Alza questa finestra ad almeno 90 cm sopra il terreno»."
    } else {
        "Abstand angeben, etwa „Hebe dieses Fenster auf mindestens 90 cm über dem Gelände an“."
    };
    let line = line.strip_prefix("bitte ").unwrap_or(&line);
    let line = line.strip_suffix(" an").unwrap_or(line);
    let value = [
        "hebe dieses fenster auf mindestens ",
        "heb dieses fenster auf mindestens ",
        "setze dieses fenster mindestens ",
        "dieses fenster mindestens ",
        "fenster mindestens ",
        "alza questa finestra ad almeno ",
        "alza questa finestra a almeno ",
        "questa finestra almeno ",
        "finestra almeno ",
    ]
    .iter()
    .find_map(|prefix| line.strip_prefix(prefix))
    .and_then(|s| {
        [
            " über dem gelände",
            " über dem bestandsgelände",
            " über gelände",
            " über bestandsgelände",
            " sopra il terreno",
            " dal terreno",
        ]
        .iter()
        .find_map(|suffix| s.strip_suffix(suffix))
    })
    .or_else(|| line.strip_prefix("geländeabstand "))
    .ok_or(help)?;
    let number = value.split_once(' ').map(|(n,unit)| format!("{} {unit}",crate::buero::spoken_number(n)));
    let value = number.as_deref().unwrap_or(value);
    let tokens = value.split_whitespace().collect::<Vec<_>>();
    if tokens.len() > 2
        || tokens.len() == 2
            && (!tokens[1].chars().all(char::is_alphabetic)
                || !tokens[0]
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.')))
        || tokens
            .first()
            .is_none_or(|v| !v.starts_with(|c: char| c.is_ascii_digit()))
    {
        return Err(help.into());
    }
    let minimum = window_minimum(&format!("Geländeabstand {value}"))
        .map_err(|_| help)?
        .ok_or(help)?;
    Ok(Some(minimum))
}

#[test]
fn terrain_window_explicit_only() {
    for line in [
        "geländeabstand 90cm nicht",
        "geländeabstand 90",
        "geländeabstand 0 cm",
        "dieses fenster mindestens 90 cm über dem gelände?",
        "hebe dieses fenster nicht über gelände an",
    ] {
        assert!(command(line, false).is_err(), "{line}");
    }
    assert_eq!(command("geländeabstand 0,90 m", false).unwrap(), Some(0.9));
    assert_eq!(command("alza questa finestra ad almeno novanta centimetri sopra il terreno", true).unwrap(), Some(0.9));
    assert_eq!(command("dieses fenster mindestens neunzig zentimeter über dem gelände", false).unwrap(), Some(0.9));
}

impl Plan {
    pub(super) fn raise_window(&mut self, minimum: f64, line: String) -> R<Befund> {
        let it = self.live.talk.italian;
        let base = self.live.target.clone().ok_or(if it {
            "Seleziona una finestra."
        } else {
            "Bitte ein Fenster binden."
        })?;
        self.check_wall_target(&base)?;
        let win = oeffnung::resolve(
            &base.base.members,
            base.base.wall,
            base.opening,
            Kind::Window,
        )
        .ok_or(if it {
            "Indica una sola finestra."
        } else {
            "Bitte genau ein Fenster zeigen."
        })?;
        let id = win.id;
        let doc = self.book.plan(&self.doc, id);
        let ix = self.book.level(id);
        let z = self.book.house.as_ref().map_or(0., |house| house.z(ix));
        let unknown = if it {
            "Verifica la facciata e le quote del terreno esistente."
        } else {
            "Außenkontur und Messabdeckung des Bestandsgeländes prüfen."
        };
        let gap = self.book.site.opening_gap(doc, win, z).ok_or(unknown)?;
        let wall = base
            .base
            .members
            .iter()
            .find(|i| i.id == win.host)
            .ok_or(unknown)?;
        let desired = raised_sill(win, wall.height, gap, minimum, it)?;
        let (reply,finding) = if let Some(mm) = desired {
            // Prüfe am unveröffentlichten Dokument mit derselben Öffnungsoperation
            // wie beim späteren Commit. Nur eine gemeinsame Revision erzeugen.
            let edit = oeffnung::Edit::sill(mm);
            let (trial, _) = edit.apply(doc, &self.book, wall, Some(id), Kind::Window)?;
            let after = trial.items.iter().find(|i| i.id == id).ok_or(unknown)?;
            let result = self
                .book
                .site
                .opening_gap(&trial, after, z)
                .ok_or(unknown)?;
            if result[0] + 1e-9 < minimum || after.height != win.height {
                return Err(unknown.into());
            }
            let reply = if it {
                format!("Finestra {id}. Davanzale a {mm} mm. Distanza minima dal terreno esistente {:.1} mm.",result[0]*1000.)
            } else {
                format!("Fenster {id}. Brüstung auf {mm} mm. Kleinster Abstand zum Bestandsgelände {:.1} mm.",result[0]*1000.)
            };
            let action = Action {
                fenster_aendern: Some(edit),
                anschluss: true,
                ..Default::default()
            };
            let evidence = format!("Fenster #{id} · Bestandsgelände · Außenkante · Mindestabstand {:.1} mm · {:.1} bis {:.1} → {:.1} bis {:.1} mm",
                minimum*1000.,gap[0]*1000.,gap[1]*1000.,result[0]*1000.,result[1]*1000.);
            self.apply_with_evidence(
                Message {
                    antwort: reply.clone(),
                    action,
                },
                Some(&base),
                line,
                "CAD · TIN".into(),
                Some(evidence),
            )?;
            let gap_mm=result[0]*1000.;
            (reply,if it {format!("Davanzale a {mm} mm. Distanza minima dal terreno esistente {gap_mm:.1} mm.")}
                else {format!("Brüstung auf {mm} mm. Kleinster Abstand zum Bestandsgelände {gap_mm:.1} mm.")})
        } else {
            let reply = if it {
                format!(
                    "Finestra {id} invariata. Distanza minima già rispettata, {:.1} mm.",
                    gap[0] * 1000.
                )
            } else {
                format!(
                    "Fenster {id} unverändert. Mindestabstand mit {:.1} mm bereits eingehalten.",
                    gap[0] * 1000.
                )
            };
            self.live.talk.note(format!("{line} → {reply}"));
            (reply,if it {"Finestra invariata. Distanza minima già rispettata."}
                else {"Fenster unverändert. Mindestabstand bereits eingehalten."}.into())
        };
        let t = &mut self.live.talk;
        t.route_reply = Some(reply);
        t.reply_due = t.auto_speak;
        Ok(Befund(finding))
    }
}
