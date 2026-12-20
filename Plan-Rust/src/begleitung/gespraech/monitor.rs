//! Lokale Warteschlange des direkten Gesprächs. Kein erneuter Versand ohne Fortsetzen.
use super::*;

impl Plan {
    pub(super) fn refresh_held_wall(&mut self) -> R<()> {
        let t = &self.live.talk;
        if !t.paused || t.general || t.slab.is_some() || t.job.is_some() {
            return Err("Kein angehaltener Wandauftrag.".into());
        }
        let old = self.live.target.as_ref().ok_or("Bitte eine Wand binden.")?;
        let current = Target::read(self, old.selection())?;
        if old.key != current.key
            || old.member_keys != current.member_keys
            || old.base.wall != current.base.wall
            || old.opening != current.opening
            || old.floor.as_ref().map(|f| f.ix) != current.floor.as_ref().map(|f| f.ix)
        {
            return Err("Andere Wandgruppe. Aufträge prüfen und Ziel neu wählen.".into());
        }
        self.live.talk.clear_dialog();
        self.live.talk.note(format!(
            "{} · Aktueller Modellstand · {:.0} × {:.0} mm",
            current.label(),
            current.base.length,
            current.base.wall_height
        ));
        self.live.target = Some(current);
        self.live.error.clear();
        Ok(())
    }
}

impl Talk {
    pub(in crate::begleitung) fn hold(&mut self) {
        self.paused = true;
        self.width_question = None;
        self.route = None;
        if let Some((_,order,_))=self.layout.take(){
            self.queue.push_front(order);
        }
        if let Some(job) = self.job.take() {
            // Der Abbruchgriff und der Empfänger werden hier gemeinsam freigegeben.
            self.queue.push_front(job.line.original().into());
        }
        // Beim Bearbeiten und Fortsetzen den Raumbezug neu ermitteln.
        for line in &mut self.queue {
            if let Some(pair) = line.pair.take() {
                line.text = pair.original;
            }
        }
    }

    pub(super) fn resume(&mut self) {
        if self.paused
            && self.job.is_none()
            && self
                .queue
                .iter()
                .all(|s| !s.trim().is_empty() && s.chars().count() <= 1600)
        {
            self.paused = false;
            self.note(
                if self.italian {
                    "Ripresa"
                } else {
                    "Fortgesetzt"
                }
                .into(),
            );
        }
    }

    pub(super) fn monitor(&mut self, ui: &mut Ui) {
        let it = self.italian;
        if self.layout.is_some(){
            ui.horizontal(|ui|{
                ui.spinner();
                ui.strong(if it {"Arredi · confronto dei percorsi"}else{"Möbel · Laufwege vergleichen"});
            });
            return;
        }
        if let Some(r) = &self.route {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.strong(if let Some(seq)=self.queue.front().and_then(|o|o.series.as_ref()) {
                    seq.label(it)
                }else if r.mode==trasse::Mode::Beside {
                    if it {format!("Linea #{} · Foro da verificare",r.link)}else{format!("Leitung #{} · Querung prüfen",r.link)}
                }else if it {format!("Impianti · percorso #{}",r.link)} else {format!("Haustechnik · Umleitung #{}",r.link)});
                ui.label(format!("{} s",r.start.elapsed().as_secs()));
            });
            return;
        }
        if let Some(j) = &self.job {
            ui.horizontal_wrapped(|ui| {
                if let Some(k)=&j.kitchen{ui.strong(k.name());}
                if let Some(k)=&j.cabinet{ui.strong(k.name());}
                for (idx, role) in (if it {
                    ["Progetto", "Controllo"]
                } else {
                    ["Planung", "Kontrolle"]
                })
                .into_iter()
                .enumerate()
                {
                    if idx == 1 {
                        if !j.parallel {
                            break;
                        }
                        ui.label("∥");
                    }
                    if let Some(msg) = &j.answers[idx] {
                        ui.colored_label(TEAL, format!("✓ {role}"))
                            .on_hover_text(&msg.antwort);
                    } else {
                        ui.spinner();
                        ui.strong(role);
                    }
                }
                ui.label(format!("{} s", j.start.elapsed().as_secs()));
                if j.base.is_some() {
                    if let Ok(Some(task))=folge::assembly(&j.line,it) {
                        ui.strong(match (it,task.follow) {
                            (true,folge::Follow::BesideLintel(_))=>"→ Linea accanto all’architrave",
                            (false,folge::Follow::BesideLintel(_))=>"→ Leitung neben Sturz",
                            (true,folge::Follow::AllBeside)=>"→ Tutte le linee",
                            (false,folge::Follow::AllBeside)=>"→ Alle Leitungen am Sturz",
                            (true,_)=>"→ Impianto elettrico",
                            (false,_)=>"→ Elektro",
                        });
                    }
                }
                if let Some(k)=j.line.pair.as_ref().and_then(|p|p.kitchen.as_ref()){
                    ui.strong(format!("→ {}",k.name()));
                }
                ui.add(Label::new(j.line.original()).truncate())
                    .on_hover_text(j.line.original());
            });
        }
        if !self.paused {
            if let Some(first) = self.queue.front() {
                ui.horizontal(|ui| {
                    ui.strong(if it { "Prossimo" } else { "Danach" });
                    ui.add(Label::new(first.original()).truncate()).on_hover_text(
                        self.queue
                            .iter()
                            .enumerate()
                            .map(|(i, line)| format!("{}. {}", i + 1, line.original()))
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                });
            }
            return;
        }
        let mut remove = None;
        let mut swap = None;
        let n = self.queue.len();
        ui.horizontal_wrapped(|ui| {
            ui.strong(if it { "In pausa" } else { "Pausiert" });
            let valid = self
                .queue
                .iter()
                .all(|s| !s.trim().is_empty() && s.chars().count() <= 1600);
            let label = if it { "Riprendi" } else { "Fortsetzen" };
            if ui
                .add_enabled(
                    valid,
                    Button::new(RichText::new(label).color(WHITE)).fill(crate::app::HAUPT),
                )
                .on_hover_text(
                    "Ersten Auftrag erneut starten und Folgeaufträge der Reihe nach ausführen.",
                )
                .clicked()
            {
                self.resume();
            }
            if !valid {
                ui.colored_label(
                    RED,
                    if it {
                        "Correggi o rimuovi le righe vuote o troppo lunghe."
                    } else {
                        "Leere oder zu lange Aufträge korrigieren oder entfernen."
                    },
                );
            }
        });
        if !self.paused || n == 0 {
            return;
        }
        ScrollArea::vertical()
            .id_salt("astra_queue")
            .max_height(102.)
            .show(ui, |ui| {
                for (i, line) in self.queue.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}.", i + 1));
                            ui.add_enabled(line.series.is_none(),
                                TextEdit::singleline(&mut line.text)
                                    .desired_width((ui.available_width() - 175.).max(60.))
                                    .char_limit(1600),
                            );
                            if ui
                                .add_enabled(i > 0, Button::new("↑"))
                                .on_hover_text("Früher ausführen")
                                .clicked()
                            {
                                swap = Some((i, i - 1));
                            }
                            if ui
                                .add_enabled(i + 1 < n, Button::new("↓"))
                                .on_hover_text("Später ausführen")
                                .clicked()
                            {
                                swap = Some((i, i + 1));
                            }
                            if ui
                                .button(if it { "Rimuovi" } else { "Entfernen" })
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    });
                }
            });
        if let Some(i) = remove {
            self.queue.remove(i);
        }
        if let Some((a, b)) = swap {
            self.queue.swap(a, b);
        }
    }
}
