//! Prüft den gebundenen Modellstand unabhängig vom gerade sichtbaren Geschoss.
use super::*;

impl Plan {
    pub(super) fn check_running_target(&mut self) -> R<()> {
        let epoch = self.revision.epoch();
        if let Some(j) = &self.live.talk.job {
            if j.checked_epoch != Some(epoch) {
                self.check_job_target(j)?;
                if let Some(job) = &mut self.live.talk.job {
                    job.checked_epoch = Some(epoch);
                }
            }
        }
        Ok(())
    }

    pub(super) fn check_job_target(&self, job: &Job) -> R<()> {
        if let Some(k)=&job.cabinet{return k.valid(self)}
        if let Some(k)=&job.kitchen{return k.valid(self)}
        if let Some(pair) = &job.line.pair {
            pair.validate(self)?;
        }
        if let Some(session) = &self.live.talk.slab {
            return session.check(self);
        }
        if let Some(old) = &job.base {
            return self.check_wall_target(old);
        }
        Ok(())
    }

    pub(super) fn check_wall_target(&self, old: &Target) -> R<()> {
        let it = self.live.talk.italian;
        let tr = |de: &'static str, it_text: &'static str| if it { it_text } else { de };
        let id = old.base.wall;
        let title = format!("{} #{id}", tr("Wand", "Parete"));
        if self.live.target.as_ref() != Some(old) {
            return Err(format!(
                "{title} · {}",
                tr("Ziel gewechselt", "Riferimento cambiato")
            ));
        }
        let new = Target::read(self, old.selection()).map_err(|e| format!("{title} · {e}"))?;
        if &new == old {
            return Ok(());
        }
        if old.key != new.key
            || old.base.wall != new.base.wall
            || old.member_keys != new.member_keys
        {
            return Err(format!(
                "{title} · {}",
                tr(
                    "Wandgruppe geändert. Ziel neu wählen.",
                    "Gruppo modificato. Seleziona di nuovo."
                )
            ));
        }
        let mut changes = vec![];
        for (label, a, b) in [
            (
                tr("Höhe", "Altezza"),
                old.base.wall_height,
                new.base.wall_height,
            ),
            (tr("Länge", "Lunghezza"), old.base.length, new.base.length),
            (
                tr("Stärke", "Spessore"),
                old.base.thickness,
                new.base.thickness,
            ),
        ] {
            if a != b {
                changes.push(format!("{label} {a} → {b} mm"));
            }
        }
        if old.floor != new.floor || old.ceiling != new.ceiling {
            changes.push(tr("Geschoss oder Decke", "Piano o solaio").into());
        }
        if old.spec != new.spec || old.stored != new.stored || old.foot != new.foot {
            changes.push(tr("Aufbau oder Wandfuß", "Stratigrafia o base").into());
        }
        if old.window_specs != new.window_specs
            || old
                .base
                .members
                .iter()
                .filter(|i| i.kind.is_opening())
                .ne(new.base.members.iter().filter(|i| i.kind.is_opening()))
        {
            changes.push(tr("Öffnungen", "Aperture").into());
        }
        if changes.is_empty() {
            changes.push(tr("Lage oder Eigenschaften", "Posizione o proprietà").into());
        }
        Err(format!(
            "{title} · {} · {}",
            tr("Modell geändert", "Modello modificato"),
            changes.join(" · ")
        ))
    }
}

// Nur strukturierte Felder vergleichen. Freitext des Modells ist kein Änderungsnachweis.
pub(super) fn difference(a: &Action, b: &Action, it: bool) -> String {
    let mut fields = Vec::new();
    let mut measure = |de: &str, ita: &str, x: Option<u16>, y: Option<u16>| {
        if x != y {
            let mm = |v: Option<u16>| v.map_or_else(|| "–".to_owned(), |n| format!("{n} mm"));
            fields.push(format!(
                "{} {} / {}",
                if it { ita } else { de },
                mm(x),
                mm(y)
            ));
        }
    };
    measure("Kern", "Nucleo", a.kern_mm, b.kern_mm);
    measure("Putz", "Intonaco", a.putz_mm, b.putz_mm);
    measure("Höhe", "Altezza", a.hoehe_mm, b.hoehe_mm);
    measure("Türbreite", "Larghezza porta", a.tuer_mm, b.tuer_mm);
    for (i, (de, ita)) in [
        ("Rohplatte", "Soletta"),
        ("Estrich", "Massetto"),
        ("Belag", "Pavimento"),
        ("Trittschall", "Isolante acustico"),
    ]
    .into_iter()
    .enumerate()
    {
        measure(
            de,
            ita,
            a.slab.and_then(|s| s.0[i]),
            b.slab.and_then(|s| s.0[i]),
        );
    }
    for (different, de, ita) in [
        (a.kitchen!=b.kitchen,"Küchenmodul","Modulo cucina"),
        (a.cabinet!=b.cabinet,"Schrankspalte","Colonna del mobile"),
        (a.innenwand != b.innenwand, "Innenwand", "Parete interna"),
        (a.spiegeln != b.spiegeln, "Bezugslinie", "Asse"),
        (
            a.material != b.material || a.ziegel != b.ziegel,
            "Material",
            "Materiale",
        ),
        (
            a.tragend != b.tragend || a.tragabsicht_aufheben != b.tragabsicht_aufheben,
            "Tragabsicht",
            "Intento portante",
        ),
        (
            a.anschluss != b.anschluss
                || a.bis_uk_decke != b.bis_uk_decke
                || a.auf_estrich != b.auf_estrich,
            "Anschluss",
            "Raccordo",
        ),
        (
            a.tuer_lage != b.tuer_lage || a.tuer_aendern != b.tuer_aendern || a.lintel != b.lintel,
            "Tür",
            "Porta",
        ),
        (
            a.fenster_aendern != b.fenster_aendern
                || a.fenster_neu != b.fenster_neu
                || a.fensterdetail != b.fensterdetail,
            "Fenster",
            "Finestra",
        ),
    ] {
        if different {
            fields.push(if it { ita } else { de }.to_owned());
        }
    }
    let label = if it {
        "Progetto e controllo discordano"
    } else {
        "Planung und Kontrolle widersprechen sich"
    };
    format!("{label} · {}", fields.join(" · "))
}
