//! Eindeutige Verschiebungen werden lokal als Maßbefehl vorbereitet.
//! Ein unpassender Typ oder eine ungültige Projektion löst nie eine Ersatzaktion aus.
use crate::{
    app::{find, Plan, Proposal, Tool},
    kern::{Kind, Op, Pt},
};

struct Request {
    kind: Option<Kind>,
    step: Pt,
}
fn parse(input: &str) -> Option<Result<Request, String>> {
    if input.len() > 320 {
        return None;
    }
    let lower = input.trim().trim_end_matches('.').to_lowercase();
    let (kind, rest, it) = [
        (
            "verschiebe nur das ausgewählte fenster um ",
            Some(Kind::Window),
            false,
        ),
        (
            "verschiebe das ausgewählte fenster um ",
            Some(Kind::Window),
            false,
        ),
        (
            "verschiebe nur dieses fenster um ",
            Some(Kind::Window),
            false,
        ),
        ("verschiebe dieses fenster um ", Some(Kind::Window), false),
        ("verschiebe diese tür um ", Some(Kind::Door), false),
        (
            "verschiebe die ausgewählte tür um ",
            Some(Kind::Door),
            false,
        ),
        ("verschiebe das ausgewählte objekt um ", None, false),
        ("verschiebe das ausgewählte objekt ", None, false),
        ("verschiebe um ", None, false),
        ("verschiebe ", None, false),
        (
            "sposta soltanto la finestra selezionata di ",
            Some(Kind::Window),
            true,
        ),
        (
            "sposta la finestra selezionata di ",
            Some(Kind::Window),
            true,
        ),
        ("sposta questa finestra di ", Some(Kind::Window), true),
        ("sposta questa porta di ", Some(Kind::Door), true),
        ("sposta la porta selezionata di ", Some(Kind::Door), true),
        ("sposta di ", None, true),
        ("sposta ", None, true),
    ]
    .into_iter()
    .find_map(|(prefix, k, it)| lower.strip_prefix(prefix).map(|s| (k, s, it)))?;
    let (measure, dir) = [
        (" nach rechts", " a destra", Pt::new(1., 0.)),
        (" nach links", " a sinistra", Pt::new(-1., 0.)),
        (" nach oben", " in alto", Pt::new(0., -1.)),
        (" nach unten", " in basso", Pt::new(0., 1.)),
    ]
    .into_iter()
    .find_map(|(de, ita, dir)| {
        rest.strip_suffix(if it { ita } else { de })
            .map(|s| (s.trim(), dir))
    })?;
    let unit = ["mm", "cm", "m"].into_iter().find(|u| measure.ends_with(u));
    let n = measure.strip_suffix(unit.unwrap_or("")).unwrap().trim_end();
    if !n.chars().all(|c| c.is_ascii_digit() || " +-,.".contains(c)) {
        return None;
    }
    let invalid = || {
        Err("Genau ein positives Maß in mm, cm oder m angeben. / Indica una misura positiva in mm, cm o m.".to_string())
    };
    if unit.is_none()
        || n.contains(['-', '+', ' '])
        || !n.starts_with(|c: char| c.is_ascii_digit())
        || !n.ends_with(|c: char| c.is_ascii_digit())
    {
        return Some(invalid());
    }
    let Ok(value) = crate::einstieg::length(measure) else {
        return Some(invalid());
    };
    if value < 0.001 {
        return Some(invalid());
    }
    Some(Ok(Request {
        kind,
        step: dir * value,
    }))
}
impl Plan {
    pub(crate) fn direct_hint(&self) -> bool {
        !self.group_active() && matches!(parse(&self.prompt), Some(Ok(_)))
    }
    pub(crate) fn try_direct(&mut self, request: &str) -> bool {
        let Some(command) = parse(request) else {
            return false;
        };
        let result = (|| -> Result<(), String> {
            let Request { kind, step } = command?;
            let id = self
                .sel
                .ok_or("Bitte zuerst ein Objekt auswählen. / Seleziona un oggetto.")?;
            let old = find(&self.doc, id).ok_or("Das gewählte Objekt fehlt.")?;
            if kind.is_some_and(|k| k != old.kind) {
                return Err(
                    "Die Auswahl passt nicht zum Auftrag. / Controlla la selezione.".into(),
                );
            }
            let op = Op::Move {
                id,
                dx: step.x,
                dy: step.y,
            };
            let next = self.checked_plan(crate::anschluss::apply(
                &self.doc,
                std::slice::from_ref(&op),
                self.linked,
            )?)?;
            let new = find(&next, id).ok_or("Keine eindeutige Änderung.")?;
            if new.a.dist(old.a + step) > 1e-7 || new.b.dist(old.b + step) > 1e-7 {
                return Err("Diese Richtung passt nicht zur Wandachse oder Maßbindung. / Verifica asse e vincoli.".into());
            }
            let delta = |d: f64| {
                format!("{:+.3}", d * 1000.)
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            };
            let info = format!(
                "Direktbefehl · ohne Modell · #{id}\nΔX {} mm   ΔY {} mm",
                delta(step.x),
                delta(step.y)
            );
            self.proposal = Some(Proposal {
                source: Some(id),
                request: request.to_string(),
                scope_info: Some(info),
                next,
                original: serde_json::to_string_pretty(&[op]).unwrap(),
                altered: false,
            });
            self.swap = false;
            self.tool(Tool::Select);
            self.select(Some(id));
            self.notice = None;
            Ok(())
        })();
        if let Err(e) = result {
            self.note(e, true)
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metermasse_mit_dezimalkomma_sind_sprachunabhaengig() {
        for text in [
            "Verschiebe nur dieses Fenster um 12,5 cm nach rechts.",
            "Verschiebe 125mm nach rechts",
            "Sposta questa finestra di 0,125 m a destra.",
        ] {
            let r = parse(text).unwrap().unwrap();
            assert_eq!(r.step, Pt::new(0.125, 0.));
        }
        for text in [
            "Verschiebe -2 cm nach rechts",
            "Verschiebe 2 nach oben",
            "Sposta 2 4 mm a sinistra",
            "Verschiebe 0 mm nach unten",
        ] {
            assert!(parse(text).unwrap().is_err());
        }
        for text in [
            "Verschiebe nicht nach rechts",
            "Sposta 2 mm a destra e cancella",
            "Verschiebe dieses Fenster um 10 cm nach rechts. Nutze move.",
        ] {
            assert!(parse(text).is_none());
        }
    }
}
