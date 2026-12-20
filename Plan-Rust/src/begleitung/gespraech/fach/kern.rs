use super::*;

impl Schnitt {
    fn zeile(&self, it: bool, kopf: bool) -> String {
        let ort = match (it, kopf) {
            (false, true) => "oben",
            (false, false) => "unten",
            (true, true) => "sopra",
            (true, false) => "sotto",
        };
        let mut text = format!("{ort} {:.4}/{:.4} m²", self.gedeckt, self.gesamt);
        if self.gesamt - self.gedeckt > 1e-6 {
            text.push_str(if it {
                " · parzialmente scoperto da A (mm) "
            } else {
                " · Fehlstellen ab A (mm) "
            });
            text.push_str(
                &self
                    .offen
                    .iter()
                    .map(|(a, b)| format!("{:.0}–{:.0}", a * 1000., b * 1000.))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        text
    }
}

impl Auflage {
    pub(super) fn offen(&self) -> bool {
        self.abstand.abs() > 1e-6
            || [&self.kopf, &self.fuss]
                .iter()
                .any(|s| s.gesamt - s.gedeckt > 1e-6)
    }

    pub(super) fn bericht(&self, it: bool) -> String {
        let title = if it {
            "Nucleo · proiezione sui solai"
        } else {
            "Wandkern · Projektion auf Platten"
        };
        format!(
            "{title} · {} · {}",
            self.kopf.zeile(it, true),
            self.fuss.zeile(it, false)
        )
    }

    pub(in crate::begleitung::gespraech) fn antwort(&self, oben: bool, it: bool) -> String {
        let s = if oben { &self.kopf } else { &self.fuss };
        let (a, b) = (s.gedeckt * 10000., s.gesamt * 10000.);
        let mm = self.abstand.abs() * 1000.;
        let mut text = match (it, oben) {
            (false, true) => {
                format!("Wandkern oben. {a:.1} von {b:.1} Quadratzentimetern unter der Platte.")
            }
            (true, true) => {
                format!("Nucleo in sommità. {a:.1} centimetri quadrati su {b:.1} sotto la soletta.")
            }
            (false, false) => {
                format!("Wandkern unten. {a:.1} von {b:.1} Quadratzentimetern über der Platte.")
            }
            (true, false) => {
                format!("Nucleo alla base. {a:.1} centimetri quadrati su {b:.1} sopra la soletta.")
            }
        };
        if oben {
            text.push_str(&match (it, self.abstand) {
                (false, z) if z > 1e-6 => format!(" {mm:.1} Millimeter Luft."),
                (true, z) if z > 1e-6 => format!(" Distanza {mm:.1} millimetri."),
                (false, z) if z < -1e-6 => format!(" {mm:.1} Millimeter Überschneidung."),
                (true, z) if z < -1e-6 => format!(" Sovrapposizione di {mm:.1} millimetri."),
                (false, _) => " Höhe bündig.".into(),
                (true, _) => " Quota a filo.".into(),
            });
        } else if self.estrich {
            text.push_str(if it {
                " Sul massetto."
            } else {
                " Auf Estrich."
            });
        }
        text
    }
}

impl Report {
    pub(in crate::begleitung::gespraech) fn current_core(&self, p: &Plan, id: u32) -> bool {
        let wall = p
            .book
            .plan(&p.doc, id)
            .items
            .iter()
            .find(|i| i.id == id && i.kind == Kind::Wall);
        self.kern == wall.and_then(|w| Auflage::lesen(&p.doc, &p.book, w))
    }
}
