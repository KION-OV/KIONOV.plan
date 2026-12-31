//! Der Fachbereich kennt die Raum-ID. Indizes sind immer nur innerhalb der
//! aktuellen Variante gültig. Auswahl ändert weder Eingaben noch Rechenstände.
use super::*;

#[test]
fn sturz_und_laibung_bleiben_getrennt() -> R<()> {
    let mut p = crate::zonen::pruefhaus::wohnhaus_mit_keller()?;
    let s = crate::gebaeudehuelle::stand::auswerten(&p.doc, &p.book)?;
    let a = s
        .anschluesse
        .iter()
        .find(|a| {
            a.art == crate::gebaeudehuelle::anschluesse::Anschlussart::Fenstersturz
                && a.bauteil().is_some_and(|(_, id)| id == 13)
        })
        .ok_or("Sturz von F13 fehlt")?;
    let ids: Vec<_> = a.raeume.iter().map(|&j| s.raeume[j].key.as_str()).collect();
    let mut falsch = a.clone();
    falsch.a[2] += 0.01;
    falsch.b[2] += 0.01;
    assert!(p.bauphysik_am_anschluss(&falsch, &ids).is_err());
    assert!(!p.analysis.pending());
    let mut rueckwaerts = a.clone();
    std::mem::swap(&mut rueckwaerts.a, &mut rueckwaerts.b);
    p.bauphysik_am_anschluss(&rueckwaerts, &ids)?;
    assert_eq!(p.bauphysik_raum(), Some(ids[0]));
    assert_eq!(p.bauphysik_oeffnung(), Some(13));
    assert!(
        p.bauphysik_am_anschluss(a, &ids).is_err(),
        "Fachentwurf schützen"
    );
    assert!(p.book.bauphysik.is_none());
    let vorher = p
        .analysis
        .bauphysikansicht(&p)
        .ok_or("Arbeitsplatz fehlt")?;
    let bytes = serde_json::to_vec(&vorher).map_err(|e| e.to_string())?;
    let ort: crate::analyse::Bauphysikansicht =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let auswahl = (p.book.index(), p.sel);
    assert!(
        !p.analysis.bauphysik_zurueck(&ort, auswahl),
        "Keinen offenen Entwurf übergehen"
    );
    let mut neu = Arbeitsplatz::default();
    assert!(neu.ort_setzen(&ort));
    neu.daten = Some(Daten::laden(&p)?);
    neu.vorwahl_anwenden();
    assert_eq!(neu.oeffnung(), Some(13));
    assert_eq!(neu.raum(&p), Some(ids[0]));
    let (variante, verfahren, seite, linie) = neu.ort().ok_or("Gespeicherte Ansicht fehlt")?;
    assert_eq!((variante, verfahren.as_str(), seite), (0, NAMEN[11], 1));
    assert_eq!(linie, ort.linie);
    assert!(linie.is_some());
    assert!(p.book.bauphysik.is_none());
    let m = crate::analyse::Model::from_plan(&p.doc, &p.book);
    let l = m
        .joints
        .lines
        .iter()
        .find(|l| l.kind == crate::library::joints::Kind::Jamb && l.parts == a.bauteile)
        .ok_or("Laibung von F13 fehlt")?;
    let fach = Arbeitsplatz::am_anschluss(&p, &m, l, l.zones[0])?;
    let d = fach.daten.as_ref().unwrap();
    let inv = d.studie.case().junctions();
    let b = &inv.graph.lines[fach.linie];
    assert_eq!(b.kind, bp::library::joints::Kind::Jamb);
    assert_eq!(
        d.stand.linie[d.studie.selected],
        Some(bp::store::fingerprint(b))
    );
    // Die Laibung liegt außerhalb der X-Achse. Ein Vergleich im jeweils
    // lokalen Bezugssystem würde den gespiegelten Punkt statt F13 treffen.
    assert!(l.a[1].abs() > 1e-6);
    assert!((b.a[0] - l.a[0]).abs() < 1e-6 && (b.a[1] + l.a[1]).abs() < 1e-6);
    assert!((b.b[0] - l.b[0]).abs() < 1e-6 && (b.b[1] + l.b[1]).abs() < 1e-6);
    assert!(!super::super::gleiche_strecke(
        (l.a, l.b, l.metres),
        (b.a, b.b, b.metres)
    ));
    assert!(eingabe::schnittgrenze(Lang::De, b).is_some());
    Ok(())
}

// Der Fachstand wird erst beim Zeichnen geladen. Die Auswahl der Werkplanung
// muss so lange erhalten bleiben, einschließlich der Identität des Bauteils.
pub(super) struct Vorwahl {
    raum: String,
    oeffnung: Option<(u32, u32, String)>,
    ziel: Option<(usize, usize, usize, Option<String>)>,
}

pub(in crate::analyse::bauphysik) fn breite_offen(d: &Daten, breite: Option<(u32, f64)>) -> bool {
    breite.is_some_and(|(id, b)| {
        d.studie
            .case()
            .model
            .opening(id)
            .is_none_or(|(_, o)| !b.is_finite() || (o.width() - b).abs() > 1e-8)
    })
}

impl Arbeitsplatz {
    /// Für den Wechsel von der Hülle prüfen wir den Fachstand vor dem
    /// Schließen der Quelle. Bei einer Abweichung bleibt die Quelle offen.
    pub(in crate::analyse) fn am_anschluss(
        p: &Plan,
        plan: &crate::analyse::Model,
        l: &crate::library::joints::Line,
        seite: usize,
    ) -> R<Self> {
        let mut d = Daten::laden(p)?;
        let s = &mut d.studie;
        let c = s.case();
        let m = &c.model;
        if s.project.uid != p.book.meta.uid
            || m.revision != plan.revision
            || m.fingerprint != plan.fingerprint
            || !l.zones.contains(&seite)
        {
            return Err(s
                .lang
                .t(
                    "Der Anschluss gehört zu einem anderen Modellstand.",
                    "Il nodo appartiene a un’altra versione del modello.",
                )
                .into());
        }
        let raum = &plan
            .zones
            .get(seite)
            .ok_or(
                s.lang
                    .t("Raum fehlt im Plan.", "Locale assente nella pianta."),
            )?
            .id;
        let z = m.zones.iter().position(|q| &q.id == raum).ok_or(s.lang.t(
            "Raum fehlt in der Bauphysik.",
            "Locale assente nel modello di fisica tecnica.",
        ))?;
        // Beide Bibliotheken verwenden dasselbe Austauschformat. Die Indizes
        // von Räumen und Anschlusslinien sind nur in ihrem Modell gültig.
        let art: bp::library::joints::Kind =
            serde_json::from_value(serde_json::to_value(l.kind).map_err(|e| e.to_string())?)
                .map_err(|_| {
                    s.lang
                        .t("Unbekannte Anschlussart.", "Tipo di nodo sconosciuto.")
                })?;
        let inv = c.junctions();
        let mut treffer = inv.graph.lines.iter().enumerate().filter(|(_, b)| {
            b.kind == art
                && b.floor == l.floor
                && b.parts == l.parts
                && b.zones.len() == l.zones.len()
                && l.zones.iter().all(|&i| {
                    plan.zones.get(i).is_some_and(|r| {
                        b.zones
                            .iter()
                            .any(|&j| m.zones.get(j).is_some_and(|v| v.id == r.id))
                    })
                })
                && super::super::gleiche_strecke((l.a, l.b, l.metres), super::super::planstrecke(b))
        });
        let (linie, b) = treffer.next().ok_or(
            s.lang.t("Keine deckungsgleiche Linie in der Bauphysik. Bauteile und Raumaufteilung prüfen.", "Nessuna linea coincidente nel modello di fisica tecnica. Verificare gli elementi e la suddivisione dei locali."),
        )?;
        if treffer.next().is_some() {
            return Err(
                s.lang.t("Die Linie ist im Fachmodell mehrfach vorhanden. Bitte die Zuordnung prüfen.", "La linea compare più volte nel modello di fisica tecnica. Verificarne l’associazione.")
                    .into(),
            );
        }
        let oeffnung = if let Some(k) = l
            .parts
            .iter()
            .find(|k| k.starts_with("F-") || k.starts_with("T-"))
        {
            let id: u32 = k[2..].parse().map_err(|_| {
                s.lang.t(
                    "Ungültige Öffnungsnummer.",
                    "Numero di apertura non valido.",
                )
            })?;
            let token = p.book.identity.part("item", id);
            if !m
                .openings()
                .any(|(f, o)| f.from == z && o.id == id && o.token == token)
            {
                return Err(s
                    .lang
                    .t(
                        "Die Öffnung ist dieser Raumseite nicht mehr zugeordnet.",
                        "L’apertura non è più associata a questo lato del locale.",
                    )
                    .into());
            }
            Some(id)
        } else {
            None
        };
        d.stand.linie[s.selected] = Some(bp::store::fingerprint(b));
        s.zone = z;
        s.opening = oeffnung;
        Ok(Self {
            daten: Some(d),
            linie,
            verfahren: 11,
            seite: 1,
            ..Self::default()
        })
    }

    pub(in crate::analyse) fn geladen(&self) -> bool {
        self.daten.is_some()
    }

    pub(in crate::analyse) fn ort(&self) -> Option<(usize, String, usize, Option<String>)> {
        let d = self.daten.as_ref()?;
        let i = d.studie.selected;
        let linie = if self.verfahren == 11 {
            d.stand.linie[i].clone()
        } else {
            None
        };
        Some((i, NAMEN.get(self.verfahren)?.to_string(), self.seite, linie))
    }

    pub(in crate::analyse) fn ort_setzen(
        &mut self,
        ort: &crate::analyse::Bauphysikansicht,
    ) -> bool {
        if self.geladen() || ort.variante >= 2 || ort.seite > 6 {
            return false;
        }
        let Some(v) = NAMEN.iter().position(|t| *t == ort.verfahren) else {
            return false;
        };
        self.vorwahl = Some(Vorwahl {
            raum: ort.raum.clone(),
            oeffnung: ort.oeffnung.clone(),
            ziel: Some((ort.variante, v, ort.seite, ort.linie.clone())),
        });
        true
    }

    pub(super) fn vorwahl_anwenden(&mut self) {
        let Some(v) = self.vorwahl.take() else { return };
        if let (Some((i, ..)), Some(d)) = (&v.ziel, self.daten.as_mut()) {
            d.studie.selected = *i;
        }
        let ohne_oeffnung = v.oeffnung.is_none();
        let wahl = if let Some((wand, id, token)) = v.oeffnung {
            self.am_plan(&v.raum, wand, id, &token)
        } else {
            self.waehlen(&v.raum)
        };
        if let Err(grund) = wahl {
            self.meldung = grund;
        } else if let (Some((i, verfahren, seite, linie)), Some(d)) = (v.ziel, self.daten.as_mut())
        {
            self.verfahren = verfahren;
            self.seite = seite;
            if ohne_oeffnung {
                d.studie.opening = None;
            }
            if let Some(id) = linie.filter(|_| verfahren == 11) {
                let inv = d.studie.case().junctions();
                if let Some(k) = inv.graph.lines.iter().position(|l| {
                    l.zones.contains(&d.studie.zone) && bp::store::fingerprint(l) == id
                }) {
                    self.linie = k;
                    d.stand.linie[i] = Some(id);
                } else {
                    self.meldung = d
                        .studie
                        .lang
                        .t(
                            "Die gespeicherte Anschlusslinie ist nicht mehr dem Raum zugeordnet.",
                            "La linea di giunzione salvata non è più associata al locale.",
                        )
                        .into();
                    self.seite = 1;
                    d.stand.linie[i] = None;
                }
            }
        }
    }

    pub(in crate::analyse) fn raum(&self, p: &Plan) -> Option<&str> {
        let d = self.daten.as_ref()?;
        if d.revision != p.revision.current() || d.stand.projekt != p.book.meta.uid {
            return None;
        }
        let s = &d.studie;
        Some(&s.case().model.zones.get(s.zone)?.id)
    }

    pub(in crate::analyse) fn oeffnung(&self) -> Option<u32> {
        let s = &self.daten.as_ref()?.studie;
        let id = s.opening?;
        s.case()
            .model
            .openings()
            .any(|(f, o)| f.from == s.zone && o.id == id)
            .then_some(id)
    }

    pub(in crate::analyse) fn am_plan(
        &mut self,
        raum: &str,
        wand: u32,
        id: u32,
        token: &str,
    ) -> R<()> {
        if let Some(grund) = self.sperre() {
            return Err(grund.into());
        }
        let Some(d) = self.daten.as_ref() else {
            self.vorwahl = Some(Vorwahl {
                raum: raum.to_owned(),
                oeffnung: Some((wand, id, token.to_owned())),
                ziel: None,
            });
            return Ok(());
        };
        let m = &d.studie.case().model;
        if !m.openings().any(|(f, o)| {
            f.wall == wand && o.id == id && o.token == token && m.zones[f.from].id == raum
        }) {
            return Err(d
                .studie
                .lang
                .t(
                    "Diese Öffnung ist im Fachmodell nicht mehr zugeordnet.",
                    "L’apertura non è più associata nel modello di fisica tecnica.",
                )
                .into());
        }
        self.waehlen(raum)?;
        self.daten.as_mut().unwrap().studie.opening = Some(id);
        self.breite = None;
        self.seite = 0;
        Ok(())
    }

    pub(in crate::analyse) fn vorschau(&self) -> bool {
        self.entwurf.is_some()
    }

    pub(in crate::analyse) fn sperre(&self) -> Option<&'static str> {
        let sp = self.daten.as_ref().map_or(Lang::De, |d| d.studie.lang);
        if self.lauf.is_some() {
            Some(sp.t(
                "Vor dem Wechsel die laufende Berechnung abschließen oder abbrechen.",
                "Prima di cambiare, completare o interrompere il calcolo in corso.",
            ))
        } else if self.ausgabe.is_some() {
            Some(sp.t(
                "Bitte warten, bis die Ausgabe geschrieben und geprüft ist.",
                "Attendere che i risultati siano stati scritti e verificati.",
            ))
        } else if self
            .daten
            .as_ref()
            .is_some_and(|d| self.auswahl.land.offen(&d.studie))
        {
            Some(sp.t(
                "Offene KlimaHaus-Eingaben im Fachformular übernehmen oder verwerfen.",
                "Applicare o scartare i dati CasaClima in sospeso nel modulo.",
            ))
        } else if self
            .daten
            .as_ref()
            .is_some_and(|d| breite_offen(d, self.breite))
        {
            Some(sp.t(
                "Die geänderte Fensterbreite zuerst prüfen oder zurücksetzen.",
                "Prima verificare o ripristinare la larghezza modificata della finestra.",
            ))
        } else {
            None
        }
    }

    pub(in crate::analyse) fn waehlen(&mut self, id: &str) -> R<()> {
        let Some(d) = &self.daten else {
            self.vorwahl = Some(Vorwahl {
                raum: id.to_owned(),
                oeffnung: None,
                ziel: None,
            });
            return Ok(());
        };
        let s = &d.studie;
        let i = s
            .case()
            .model
            .zones
            .iter()
            .position(|z| z.id == id)
            .ok_or(s.lang.t("Der gewählte Raum fehlt im Fachmodell. Bitte die Raumzuordnung prüfen.", "Il locale scelto non è presente nel modello di fisica tecnica. Verificarne l’associazione."))?;
        if s.zone == i {
            return Ok(());
        }
        if let Some(grund) = self.sperre() {
            return Err(grund.into());
        }
        let s = &mut self.daten.as_mut().unwrap().studie;
        s.zone = i;
        s.opening = None;
        self.breite = None;
        self.schnitt = 0;
        self.zeit = 0;
        Ok(())
    }

    pub(super) fn raumkopf(&mut self, ui: &mut Ui) {
        let sperre = self.sperre();
        let d = self.daten.as_mut().unwrap();
        let s = &mut d.studie;
        let mut ziel = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(&s.project.name);
            ui.label(fachtext!(
                s.lang,
                "{} · Index {} · Eingabe {} · Datei {}",
                "{} · Indice {} · Dati {} · File {}",
                s.project.sheet,
                s.case().model.revision,
                d.revision,
                d.datei
                    .map_or(s.lang.t("ungespeichert", "non salvato").to_owned(), |v| v
                        .to_string())
            ));
            ui.add_enabled_ui(sperre.is_none(), |ui| {
                for i in 0..2 {
                    let r = ui.selectable_value(&mut s.selected, i, &s.project.cases[i].name);
                    if i == 1 {
                        super::probe::knopf(r, "Variante B");
                    }
                }
                let m = &s.project.cases[s.selected].model;
                ComboBox::from_id_salt("bp_raum")
                    .selected_text(&m.zones[s.zone].name)
                    .show_ui(ui, |ui| {
                        for (i, z) in m.zones.iter().enumerate() {
                            if ui
                                .selectable_label(i == s.zone, &z.name)
                                .on_hover_text(&z.id)
                                .clicked()
                            {
                                ziel = Some(z.id.clone());
                            }
                        }
                    });
            })
            .response
            .on_disabled_hover_text(sperre.unwrap_or_default());
        });
        if let Some(id) = ziel {
            if let Err(grund) = self.waehlen(&id) {
                self.meldung = grund;
            }
        }
    }
}
