//! Listen der Teilflächen, Rinnen und Abläufe mit ihrer Zuordnung.
use super::*;
use crate::regenwasser::vorgang::planrichtung;

impl Liste<'_> {
    /// Weg jeder Teilfläche. Er steht auch als Text, nicht nur als Farbe.
    pub(super) fn teilflaechen(&mut self, ui: &mut Ui) {
        let (book, a) = (self.book, self.a);
        abschnitt(ui, "Teilflächen");
        for (i, t) in a.netz.teilflaechen.iter().enumerate() {
            let ziel = Auswahl::Flaeche(t.dach.clone(), t.traufe);
            let gewaehlt = *self.wahl == ziel;
            ui.push_id(("teilflaeche", i), |ui| {
                let kopf = format!("{} · {} m²", t.name(), zahl(t.grund, 2));
                self.waehlbar(ui, ziel, txt(kopf).size(14.).color(INK));
                for x in a.netz.anteile.iter().filter(|x| x.flaeche == i) {
                    let mut weg = x
                        .rinne
                        .as_ref()
                        .map_or(String::new(), |r| format!("{r} → "));
                    weg += &a.netz.ablaeufe[x.ablauf].name;
                    let rohr = a.netz.fallrohre.iter().position(|f| f.contains(&x.ablauf));
                    weg += " → ";
                    weg += rohr.map_or("kein Fallrohr", |k| a.fallrohre[k].name.as_str());
                    ui.label(txt(format!("{weg} · {} m²", zahl(x.grund, 2))));
                }
                if a.netz.offen.contains(&i) {
                    ui.label(txt("ohne Ablauf").color(RED));
                }
                if !gewaehlt {
                    return;
                }
                ui.label(txt(format!(
                    "Neigung {}° · Fließrichtung nach {} · geneigt {} m²",
                    zahl(t.neigung, 1),
                    planrichtung(t.fliessrichtung),
                    zahl(t.geneigt, 2)
                )));
                if t.ueber_kehle > 0.005 {
                    ui.label(txt(format!(
                        "davon {} m² über eine Kehle",
                        zahl(t.ueber_kehle, 2)
                    )));
                }
                match self.rinne_an(t.traufe, &t.dach).cloned() {
                    Some(rinne) => {
                        self.vorgang(ui, "Zuordnung ändern …", || Vorgang::Rinne { rinne })
                    }
                    None => self.formular(ui, "Rinne an dieser Traufe …", || {
                        neue_rinne(book, &t.dach, vec![t.traufe])
                    }),
                }
            });
        }
    }

    pub(super) fn rinnen(&mut self, ui: &mut Ui) {
        let book = self.book;
        abschnitt(ui, "Rinnen");
        for r in &book.regenwasser.rinnen {
            ui.push_id(("rinne", &r.id), |ui| {
                self.waehlbar(ui, Auswahl::Rinne(r.id.clone()), bold(r.name.as_str(), 14.));
                let traufen: Vec<String> = r.traufen.iter().map(|t| traufname(*t)).collect();
                ui.label(txt(traufen.join(", ")));
                ui.horizontal_wrapped(|ui| {
                    self.vorgang(ui, "Ändern …", || Vorgang::Rinne { rinne: r.clone() });
                    self.vorgang(ui, "Entfernen …", || Vorgang::RinneEntfernen {
                        id: r.id.clone(),
                    });
                });
            });
        }
        if let Some(d) = daecher(book).first() {
            self.formular(ui, "Neue Rinne …", || neue_rinne(book, &d.id, Vec::new()));
        }
    }

    pub(super) fn ablaeufe(&mut self, ui: &mut Ui) {
        let book = self.book;
        abschnitt(ui, "Abläufe");
        for d in daecher(book) {
            for x in &d.ablaeufe {
                ui.push_id(("ablauf", &x.id), |ui| {
                    let kopf = format!("{} · {}", x.name, d.name);
                    self.waehlbar(ui, Auswahl::Ablauf(x.id.clone()), bold(kopf, 14.));
                    let stelle = self.a.netz.ablaeufe.iter().position(|s| s.id == x.id);
                    let grund = stelle.map(|i| self.a.netz.am_ablauf(i));
                    ui.label(txt(format!(
                        "Lage {} | {} m{} · angeschlossen {}",
                        zahl(x.ort.x, 2),
                        zahl(x.ort.y, 2),
                        x.durchmesser.map_or(String::new(), |d| format!(" · Ø {} mm", zahl(d, 0))),
                        wert(grund, 2, "m²")
                    )));
                    ui.horizontal_wrapped(|ui| {
                        self.formular(ui, "Ändern …", || {
                            Formular::aendern(Entwurf::Ablauf {
                                dach: d.id.clone(),
                                ablauf: x.clone(),
                            })
                        });
                        self.formular(ui, "Entfernen …", || {
                            Formular::aendern(Entwurf::AblaufEntfernen {
                                dach: d.id.clone(),
                                id: x.id.clone(),
                            })
                        });
                    });
                });
            }
        }
        if let Some(d) = daecher(book).first() {
            self.formular(ui, "Neuer Ablauf …", || neuer_ablauf(&d.id));
        }
    }
}

fn neue_rinne(b: &Book, dach: &str, traufen: Vec<Traufe>) -> Formular {
    let alle = b.regenwasser.rinnen.iter();
    Formular::neu(Entwurf::Wasser(Vorgang::Rinne {
        rinne: Rinne {
            id: uid(),
            name: neuer_name("Rinne", alle.map(|r| r.name.as_str())),
            dach: dach.into(),
            traufen,
            ablaeufe: Vec::new(),
            masse: Default::default(),
        },
    }))
}
