//! Gemeinsame Fachoperation für die Dachentwässerung. Bedienung und Agent
//! übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die Prüfung
//! liefert eine Vorschau mit Summen und offenen Stellen. Übernommen wird sie
//! als ein Schritt der Projektgeschichte, Strg+Z nimmt ihn zurück.
//!
//! Abläufe sind Teil des Dachmodells und ändern sich weiter dort.
use super::rechenstand::{auswerten, Auswertung};
use super::speicher::Anlage;
use super::verbund::{self, Endziel, Flaechenwert, Zielangabe};
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Dach, Form};
use crate::detail::Book;
use crate::rechnung::Rechenstand;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Regenspende setzen oder ersetzen.
    Regen {
        regen: Regen,
    },
    RegenEntfernen,
    /// Abflussbeiwert für den aktuellen Dachtyp eines Dachs.
    Beiwert {
        dach: String,
        wert: f64,
        beleg: Beleg,
    },
    BeiwertEntfernen {
        dach: String,
    },
    /// Neue Rinne oder Ersatz der Rinne mit derselben Kennung.
    Rinne {
        rinne: Rinne,
    },
    RinneEntfernen {
        id: String,
    },
    /// Neues Fallrohr oder Ersatz des Fallrohrs mit derselben Kennung.
    Fallrohr {
        fallrohr: Fallrohr,
    },
    FallrohrEntfernen {
        id: String,
    },
    /// Ergänzt fehlende Rinnen und Fallrohre nach der Ablaufzuordnung des
    /// Dachmodells. Vorhandene Angaben bleiben unverändert.
    Vorschlag {
        dach: String,
    },
    /// REG-02: Angaben zur Rückhaltung ersetzen. Leer entfernt sie.
    Rueckhaltung {
        angabe: Block,
    },
    /// REG-03: Angaben zur Versickerung ersetzen. Leer entfernt sie.
    Versickerung {
        angabe: Block,
    },
    /// REG-04: Ziel an einem Leitungsende, an einer Quelle ohne Leitung oder
    /// für den Überlauf eines Speichers.
    NetzzielSetzen {
        stelle: String,
        ziel: Endziel,
        beleg: Beleg,
    },
    NetzzielEntfernen {
        stelle: String,
    },
    /// REG-04: Abflussbeiwert eines Vorbaus oder Balkons.
    NetzbeiwertSetzen {
        stelle: String,
        wert: f64,
        beleg: Beleg,
    },
    NetzbeiwertEntfernen {
        stelle: String,
    },
    /// REG-04: Ordnet Fallrohre der Anlage zu, in der ihre Leitung endet.
    Netzzuordnung,
}

fn dach<'a>(b: &'a Book, id: &str) -> R<&'a Dach> {
    daecher(b)
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| "Das Dach fehlt.".into())
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Entwässerungsvorgang unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, alt: &Book) -> R<(Book, String)> {
        let mut e = alt.regenwasser.clone();
        let text = match self {
            Self::Regen { regen } => {
                e.regen = Some(regen.clone());
                format!(
                    "Regenspende {} l/(s·ha) über {} min · {}",
                    zahl(regen.spende, 1),
                    zahl(regen.dauer, 0),
                    regen.beleg.quelle
                )
            }
            Self::RegenEntfernen => {
                e.regen = None;
                "Regenspende entfernt".into()
            }
            Self::Beiwert {
                dach: id,
                wert,
                beleg,
            } => {
                let d = dach(alt, id)?;
                let neu = Beiwert {
                    wert: *wert,
                    typ: d.typ.clone(),
                    beleg: beleg.clone(),
                };
                e.beiwerte.insert(id.clone(), neu);
                format!(
                    "{} · Abflussbeiwert {} · {}",
                    d.name,
                    zahl(*wert, 2),
                    beleg.quelle
                )
            }
            Self::BeiwertEntfernen { dach: id } => {
                e.beiwerte
                    .remove(id)
                    .ok_or("Für dieses Dach gibt es keinen Abflussbeiwert.")?;
                "Abflussbeiwert entfernt".into()
            }
            Self::Rinne { rinne } => {
                rinne_pruefen(dach(alt, &rinne.dach)?, rinne)?;
                match e.rinnen.iter_mut().find(|r| r.id == rinne.id) {
                    Some(r) => *r = rinne.clone(),
                    None => e.rinnen.push(rinne.clone()),
                }
                format!("{} gesetzt", rinne.name)
            }
            Self::RinneEntfernen { id } => {
                let i = e
                    .rinnen
                    .iter()
                    .position(|r| r.id == *id)
                    .ok_or("Die Rinne fehlt.")?;
                format!("{} entfernt", e.rinnen.remove(i).name)
            }
            Self::Fallrohr { fallrohr } => {
                fallrohr_pruefen(alt, fallrohr)?;
                match e.fallrohre.iter_mut().find(|f| f.id == fallrohr.id) {
                    Some(f) => *f = fallrohr.clone(),
                    None => e.fallrohre.push(fallrohr.clone()),
                }
                format!("{} gesetzt", fallrohr.name)
            }
            Self::FallrohrEntfernen { id } => {
                let i = e
                    .fallrohre
                    .iter()
                    .position(|f| f.id == *id)
                    .ok_or("Das Fallrohr fehlt.")?;
                format!("{} entfernt", e.fallrohre.remove(i).name)
            }
            Self::Vorschlag { dach: id } => vorschlag(dach(alt, id)?, &mut e)?,
            Self::Rueckhaltung { angabe } => {
                e.rueckhaltung = angabe.clone();
                anlagentext("Rückhaltung", angabe)
            }
            Self::Versickerung { angabe } => {
                e.versickerung = angabe.clone();
                anlagentext("Versickerung", angabe)
            }
            Self::NetzzielSetzen { stelle, ziel, beleg } => {
                let name = verbund::stellenname(alt, stelle)?;
                let z = Zielangabe { ziel: ziel.clone(), beleg: beleg.clone() };
                e.verbund.ziele.insert(stelle.clone(), z);
                format!("{name} · Ziel {} · {}", ziel.titel(), beleg.quelle)
            }
            Self::NetzzielEntfernen { stelle } => {
                let z = e.verbund.ziele.remove(stelle);
                let z = z.ok_or_else(|| format!("Für {stelle} ist kein Ziel eingetragen."))?;
                format!("{stelle} · Ziel {} entfernt", z.ziel.titel())
            }
            Self::NetzbeiwertSetzen { stelle, wert, beleg } => {
                let name = verbund::stellenname(alt, stelle)?;
                let w = Flaechenwert { wert: *wert, beleg: beleg.clone() };
                e.verbund.beiwerte.insert(stelle.clone(), w);
                format!("{name} · Abflussbeiwert {} · {}", zahl(*wert, 2), beleg.quelle)
            }
            Self::NetzbeiwertEntfernen { stelle } => {
                let w = e.verbund.beiwerte.remove(stelle);
                w.ok_or_else(|| format!("Für {stelle} ist kein Abflussbeiwert eingetragen."))?;
                format!("{stelle} · Abflussbeiwert entfernt")
            }
            Self::Netzzuordnung => {
                // Der Verlauf folgt allein aus den Kennungen, der Grundriss
                // ändert daran nichts.
                let w = verbund::wege(&Default::default(), alt);
                let neu = verbund::zuordnung(alt, &w);
                if neu.is_empty() {
                    return Err("Die Fallrohre passen schon zu ihren Leitungen.".into());
                }
                for (id, soll) in &neu {
                    for (a, block) in [
                        (Anlage::Rueckhaltung, &mut e.rueckhaltung),
                        (Anlage::Versickerung, &mut e.versickerung),
                    ] {
                        if *soll == Some(a) {
                            block.bezug.insert(id.clone());
                        } else {
                            block.bezug.remove(id);
                        }
                    }
                }
                let wort = if neu.len() == 1 { "Fallrohr" } else { "Fallrohre" };
                format!("{} {wort} nach dem Leitungsnetz zugeordnet", neu.len())
            }
        };
        if e == alt.regenwasser {
            return Err("Die Angaben zur Dachentwässerung sind unverändert.".into());
        }
        e.revision = e.revision.saturating_add(1);
        e.pruefe()?;
        let mut book = alt.clone();
        book.regenwasser = e;
        Ok((book, text))
    }
}

fn anlagentext(name: &str, angabe: &Block) -> String {
    let was = if angabe.is_empty() {
        "entfernt"
    } else {
        "eingetragen"
    };
    format!("Angaben zur {name} {was}")
}

fn rinne_pruefen(d: &Dach, r: &Rinne) -> R<()> {
    let f = d.flaechen()?;
    let vorhanden = d.wasserflaechen(&f);
    for t in &r.traufen {
        if !vorhanden.iter().any(|(k, _)| *k == (t.teil, t.kante)) {
            return Err(format!(
                "{} hat keine Dachfläche {}.",
                d.name,
                traufname(*t)
            ));
        }
    }
    for a in &r.ablaeufe {
        if !d.ablaeufe.iter().any(|x| x.id == *a) {
            return Err(format!(
                "{} · Der Ablauf gehört nicht zu {}.",
                r.name, d.name
            ));
        }
    }
    Ok(())
}
fn fallrohr_pruefen(b: &Book, f: &Fallrohr) -> R<()> {
    for a in &f.ablaeufe {
        if !daecher(b)
            .iter()
            .any(|d| d.ablaeufe.iter().any(|x| x.id == *a))
        {
            return Err(format!("{} · Ein Ablauf fehlt im Dachmodell.", f.name));
        }
    }
    if let Some(Ziel::Dach { dach: id, .. }) = &f.ziel {
        dach(b, id).map_err(|_| format!("{} · Das Zieldach fehlt.", f.name))?;
    }
    Ok(())
}

/// Je geneigter Teilfläche ohne Rinne eine Rinne zum Ablauf aus der
/// Zuordnung des Dachmodells, je Ablauf ohne Fallrohr ein Fallrohr. Die
/// Einleitstelle bleibt offen.
fn vorschlag(d: &Dach, e: &mut Entwaesserung) -> R<String> {
    if d.ablaeufe.is_empty() {
        return Err(format!(
            "{} hat noch keinen Ablauf. Zuerst am Dach einen Ablauf setzen.",
            d.name
        ));
    }
    let f = d.flaechen()?;
    let einzuege = d.einzuege(&f);
    let (rinnen, rohre) = (e.rinnen.len(), e.fallrohre.len());
    for ((teil, kante), _) in d.wasserflaechen(&f) {
        let t = Traufe { teil, kante };
        let belegt = e
            .rinnen
            .iter()
            .any(|r| r.dach == d.id && r.traufen.contains(&t));
        if belegt || d.teile[teil].form() == Form::Flach {
            continue;
        }
        let name = d.teilname((teil, kante));
        let Some(z) = einzuege
            .iter()
            .find(|z| z.teile.iter().any(|x| x.0 == name))
        else {
            continue;
        };
        e.rinnen.push(Rinne {
            id: crate::baukoerper::uid(),
            name: format!("{} {name}", if d.shedrinne(teil) { "Shedrinne" } else { "Rinne" }),
            dach: d.id.clone(),
            traufen: vec![t],
            ablaeufe: vec![z.ablauf.clone()],
            masse: Default::default(),
        });
    }
    for a in &d.ablaeufe {
        if !e.fallrohre.iter().any(|f| f.ablaeufe.contains(&a.id)) {
            e.fallrohre.push(Fallrohr {
                id: crate::baukoerper::uid(),
                name: a.name.clone(),
                ablaeufe: vec![a.id.clone()],
                ziel: None,
                masse: Default::default(),
            });
        }
    }
    Ok(format!(
        "{} · {} Rinnen und {} Fallrohre ergänzt",
        d.name,
        e.rinnen.len() - rinnen,
        e.fallrohre.len() - rohre
    ))
}

/// Bericht für Vorschau, Prüfung und Agent.
pub(crate) fn bericht(b: &Book, a: &Auswertung) -> String {
    let e = &b.regenwasser;
    let mut s = String::from("Dachentwässerung · Entwurf ohne Nachweis und Rohrbemessung\n");
    let regen = match &e.regen {
        Some(r) => format!(
            "Regenspende {} l/(s·ha) über {} min · {} · {}\n",
            zahl(r.spende, 1),
            zahl(r.dauer, 0),
            r.beleg.quelle,
            r.beleg.stand
        ),
        None => "Regenspende fehlt. Abflüsse sind ungeklärt.\n".to_string(),
    };
    s += &regen;
    for d in daecher(b) {
        let beiwert = match e.beiwerte.get(&d.id) {
            Some(w) => format!(
                "{} · Abflussbeiwert {} · {} · {}\n",
                d.name,
                zahl(w.wert, 2),
                w.beleg.quelle,
                w.beleg.stand
            ),
            None if !begruenung::dachbeiwert_noetig(b, &d.id) => {
                format!("{} · Abflussbeiwerte aus dem Gründach\n", d.name)
            }
            None => format!("{} · Abflussbeiwert fehlt\n", d.name),
        };
        s += &beiwert;
    }
    s += &format!("Dachflächen im Grundriss {} m²\n", zahl(a.netz.grund(), 2));
    for (i, t) in a.netz.teilflaechen.iter().enumerate() {
        s += &format!(
            "{} · {} m² · Neigung {}° · Gefälle nach {}\n",
            t.name(),
            zahl(t.grund, 2),
            zahl(t.neigung, 1),
            planrichtung(t.fliessrichtung)
        );
        if t.ueber_kehle > 0.005 {
            s += &format!("  davon {} m² über eine Kehle\n", zahl(t.ueber_kehle, 2));
        }
        for x in a.netz.anteile.iter().filter(|x| x.flaeche == i) {
            s += &format!(
                "  {}{} · {} m²\n",
                x.rinne
                    .as_ref()
                    .map_or(String::new(), |r| format!("{r} → ")),
                a.netz.ablaeufe[x.ablauf].name,
                zahl(x.grund, 2)
            );
        }
    }
    let wert = |v: Option<f64>, n: usize, einheit: &str| {
        v.map_or("ungeklärt".to_string(), |v| {
            format!("{} {einheit}", zahl(v, n))
        })
    };
    for f in &a.fallrohre {
        s += &format!(
            "{} · Grundfläche {} · abflusswirksam {} · Abfluss {}\n",
            f.name,
            wert(f.grund, 2, "m²"),
            wert(f.wirksam, 2, "m²"),
            wert(f.abfluss, 2, "l/s")
        );
        if let Some(z) = &f.weiter {
            s += &format!("  entwässert auf das tiefere Dach in {z}\n");
        }
        if let Some(m) = &f.meldung {
            s += &format!("  {m}\n");
        }
    }
    for x in &a.netz.befunde {
        let titel = match x.stufe {
            Stufe::Offen => "Offen",
            Stufe::Hinweis => "Hinweis",
        };
        s += &format!("{titel} · {}", x.text);
        if x.grund > 0. {
            s += &format!(" · {} m²", zahl(x.grund, 2));
        }
        if let Some(p) = x.ort {
            s += &format!(" · bei ({} | {}) m", zahl(p.x, 2), zahl(p.y, 2));
        }
        s.push('\n');
    }
    s
}

/// Richtung im Grundriss, bezogen auf das Planblatt. Dort zählt y nach unten.
pub(super) fn planrichtung(p: Pt) -> &'static str {
    const NAMEN: [&str; 8] = [
        "rechts",
        "rechts oben",
        "oben",
        "links oben",
        "links",
        "links unten",
        "unten",
        "rechts unten",
    ];
    let acht = ((-p.y).atan2(p.x) / std::f64::consts::FRAC_PI_4).round() as i32;
    NAMEN[acht.rem_euclid(8) as usize]
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Ergebnis nach der Änderung oder der Grund, warum noch keines vorliegt.
    pub vorschau: String,
    /// Dasselbe Ergebnis für die Anzeige.
    pub ergebnis: R<Auswertung>,
    epoch: u64,
}

impl Plan {
    /// Prüft mehrere Vorgänge zusammen. Scheitert einer, bleibt alles.
    pub(crate) fn regenwasser_pruefen(&self, liste: &[Vorgang]) -> R<Wechsel> {
        if liste.is_empty() {
            return Err("Kein Vorgang zur Dachentwässerung.".into());
        }
        let mut book = self.book.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&book)?;
            book = neu;
            texte.push(text);
        }
        let ergebnis = auswerten(&book, &mut Rechenstand::default());
        let vorschau = match &ergebnis {
            Ok(a) => bericht(&book, a),
            Err(e) => format!("Noch kein Ergebnis. {e}"),
        };
        Ok(Wechsel {
            book,
            text: texte.join(" · "),
            vorschau,
            ergebnis,
            epoch: self.revision.epoch(),
        })
    }
    pub(crate) fn regenwasser_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err(
                "Das Modell wurde inzwischen geändert. Dachentwässerung erneut prüfen.".into(),
            );
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt.
    pub(crate) fn regenwasser_setzen(&mut self, liste: &[Vorgang]) -> R<String> {
        let w = self.regenwasser_pruefen(liste)?;
        self.regenwasser_uebernehmen(w)
    }
    /// Eingang für den Agenten: derselbe Vorgang als JSON, nur geprüft.
    pub(crate) fn regenwasser_json(&self, text: &str) -> R<Wechsel> {
        self.regenwasser_pruefen(&[Vorgang::aus_json(text)?])
    }
}
