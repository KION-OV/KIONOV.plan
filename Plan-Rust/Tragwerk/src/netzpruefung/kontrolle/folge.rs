//! Aufeinanderfolgende vollständige Gebäudeläufe. Jeder Schritt übernimmt
//! ausschließlich die räumliche Diskretisierung. Auch bei einer lokalen
//! Fragestellung bleibt die Menge aller Bauteile und Fälle unverändert.
use super::*;
use crate::{
    netzpruefung::lokal::{Bereich, Kreis},
    system::plus,
};
mod abgleich;
mod feld;
mod marken;
mod messung;
mod sicht;
mod streifen;
pub(crate) use sicht::eingabe;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auftrag {
    /// Anzahl Netzpaare einschließlich des zunächst gewählten Paares.
    pub schritte: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messpunkte: Vec<crate::lauf::Messpunkt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knickfall: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub einheitlich: bool,
    /// Algorithmische Parameter für die Markierung, keine Fachgrenzwerte.
    pub anteil_prozent: f64,
    pub bereiche: usize,
    pub radius_m: Option<f64>,
    pub max_elemente: usize,
    /// Bei dieser Auswertung ist das Ziel die Bilanz und der Ausgleich
    /// aller vorab definierten Anschlussräume. Der Gesamtvergleich bleibt.
    pub anschlussraeume: bool,
    pub begruendung: String,
}
impl Default for Auftrag {
    fn default() -> Self {
        Self {
            schritte: 3,
            messpunkte: vec![],
            knickfall: None,
            einheitlich: false,
            anteil_prozent: 60.,
            bereiche: 12,
            radius_m: None,
            max_elemente: crate::system::MAX_ELEMENTE,
            anschlussraeume: false,
            begruendung: String::new(),
        }
    }
}
impl Auftrag {
    pub(crate) fn pruefen(&self, s: &System) -> R<()> {
        if self.messpunkte.len() > 24
            || self.messpunkte.iter().any(|x| {
                x.teil.is_empty()
                    || x.fall.is_empty()
                    || !feld::NAMEN
                        .iter()
                        .enumerate()
                        .any(|(i, k)| *k == x.groesse && !(8..11).contains(&i))
                    || x.ort_m
                        .iter()
                        .chain(x.achsen.iter().flatten())
                        .any(|q| !q.is_finite())
            })
        {
            return Err("Für die Netzfolge höchstens 24 gültige Messpunkte mit Bauteil, Lastfall und Schnittgröße übernehmen.".into());
        }
        let k = s
            .kontrollnetz
            .as_ref()
            .ok_or("Automatische Verfeinerung benötigt ein erstes Kontrollnetz.")?;
        k.pruefen(s)?;
        if k.lagerbild.is_some() {
            return Err("Für die automatische Netzfolge die zu untersuchende Lagerung festlegen. A/B separat mit zwei identischen Netzstufen rechnen.".into());
        }
        let p = s
            .schnitte
            .as_ref()
            .ok_or("Für die Netzfolge Schnitte und Rechenziele anlegen.")?;
        let g = p
            .grenzen
            .as_ref()
            .ok_or("Für die Netzfolge numerische Ziele mit Quelle angeben.")?;
        // Kein willkürlicher Nenner bei verschwindenden Schnittgrößen.
        if [
            g.kraft_kn,
            g.moment_knm,
            g.weg_mm,
            g.kraft_kn_m,
            g.moment_knm_m,
        ]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.)
        {
            return Err("Netzfolge · Für jede Einheit eine positive absolute Toleranz angeben, auch bei Nulldurchgängen.".into());
        }
        if self.anschlussraeume
            && (!p.ebenen.iter().any(|e| e.kasten.is_some())
                || (!s.schubkontrolle && !s.innenrotation))
        {
            return Err("Netzfolge am Anschluss · Kontrollraum anlegen und Schubkontrolle oder innere Drehungen aktivieren.".into());
        }
        if !(2..=6).contains(&self.schritte)
            || !(1..=64).contains(&self.bereiche)
            || !(1.0..=100.).contains(&self.anteil_prozent)
            || self.radius_m.is_some_and(|r| !(0.001..=500.).contains(&r))
            || !(1..=crate::system::MAX_ELEMENTE).contains(&self.max_elemente)
            || self.begruendung.trim().is_empty()
        {
            return Err("Netzfolge · Ziel begründen. 2 bis 6 Vergleiche, 1 bis 64 örtliche Bereiche, Anteil 1 bis 100 %, positiver Radius und Elementgrenze erforderlich.".into());
        }
        Ok(())
    }
    pub(super) fn groesse(&self, m: &Netz) -> R<()> {
        let n = m.schalen.len() + m.staebe.len();
        if n > self.max_elemente {
            return Err(format!(
                "Geplantes Netz mit {n} Elementen über der gewählten Grenze von {}.",
                self.max_elemente
            ));
        }
        Ok(())
    }
}

#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Raster {
    subdivisions: usize,
    target_m: Option<f64>,
    regions: Vec<Bereich>,
}
impl Raster {
    fn aus(s: &System) -> Self {
        Self {
            subdivisions: s.teilung,
            target_m: s.zielweite,
            regions: s.verdichtung.clone(),
        }
    }
    fn einstellen(&self, s: &mut System) {
        s.teilung = self.subdivisions;
        s.zielweite = self.target_m;
        s.verdichtung = self.regions.clone();
        s.netzfolge = None;
        s.kontrollnetz = None;
        s.bestaetigt.clear();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Folge {
    #[serde(skip)]
    streifenraster: BTreeMap<String, Vec<Punkt>>,
    schema: &'static str,
    run: String,
    method: &'static str,
    request: Auftrag,
    initial: Raster,
    cases: Vec<String>,
    steps: Vec<Schritt>,
    pub(crate) target_met: bool,
    pub(crate) whole_verified: bool,
    pub(crate) termination: String,
    design_approved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Schritt {
    abgleich: crate::lauf::Netzabgleich,
    number: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    stabilitaet: Option<R<crate::lauf::Stabilitaet>>,
    from: String,
    to: String,
    reason: String,
    settings: Raster,
    size: Modell,
    loads: Vec<Lastvergleich>,
    comparisons: usize,
    exceeded: usize,
    open: BTreeMap<String, String>,
    coverage: BTreeMap<String, ziel::Deckung>,
    member_values: BTreeMap<String, BTreeMap<&'static str, ziel::Fund>>,
    section_values: BTreeMap<String, BTreeMap<&'static str, ziel::Fund>>,
    fields: feld::Ergebnis,
    joints: messung::Raeume,
    locally_consistent: bool,
    complete: bool,
    consecutive: usize,
    marked: marken::Markierung,
    next: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lastvergleich {
    case: String,
    reference: [f64; 6],
    refined: [f64; 6],
    reference_error: f64,
    refined_error: f64,
}

struct Geloest {
    m: Netz,
    l: Lauf,
    schnitte: schnitte::Bericht,
}
#[derive(Clone, Copy)]
struct Sichtlauf<'a> {
    m: &'a Netz,
    l: &'a Lauf,
    schnitte: &'a schnitte::Bericht,
}
impl Geloest {
    fn daten(&self) -> Sichtlauf<'_> {
        Sichtlauf {
            m: &self.m,
            l: &self.l,
            schnitte: &self.schnitte,
        }
    }
}
fn nachrechnen(
    s: &System,
    p: &Plan,
    vor: Sichtlauf<'_>,
    m: Netz,
    stop: &AtomicBool,
) -> R<(Geloest, ziel::Pruefung, flaechen::Flächen)> {
    abbrechen(stop)?;
    p.aktuell()?;
    gleiches_system(vor.m, &m)?;
    let mut ziel = ziel::Pruefung::neu(s);
    let feld = flaechen::Flächen::abbilden(vor.m, &m, stop, &mut ziel)?;
    let l = fem::mit_abbruch(&m, false, stop)?;
    let mut rechnung = vergleich::Rechnung {
        m: vor.m,
        l: vor.l,
        b: &m,
        g: &l,
        feld: &feld,
        stop,
        offen: BTreeMap::new(),
        ziel,
    };
    // Dieselbe vollständige Auswertung wie im ersten Netzpaar, inklusive
    // aller Lastresultierenden und identischer Stabstationen.
    drop(rechnung.auswerten(s, "")?);
    let run = s.stand(p);
    let mut schnitte = schnitte::Bericht::neu(s, &run, &m, &l, stop)?;
    feld.schubfelder(
        vor.m,
        &m,
        vor.schnitte,
        &mut schnitte,
        &mut rechnung.ziel,
        stop,
    )?;
    for (a, b) in vor.schnitte.cuts.iter().zip(&mut schnitte.cuts) {
        if let (Some(x), Some(y)) = (&a.boundary, &mut b.boundary) {
            y.aufloesung(x, vor.m, &m)?;
            for d in &y.mesh_resolution {
                if !d.fully_finer {
                    rechnung.ziel.offen.insert(
                        format!("{} · {} · {}", a.plane.name, d.member, d.side),
                        format!(
                            "{:.2} % der Schnittlänge tatsächlich in beiden Richtungen feiner.",
                            100. * d.finer_share
                        ),
                    );
                }
            }
        }
    }
    rechnung.ziel.schnitte(vor.schnitte, &schnitte)?;
    rechnung.ziel.offen.extend(rechnung.offen.clone());
    drop(lager::Bilanz::neu(
        s,
        &mut rechnung,
        vor.schnitte,
        Some(&schnitte),
    )?);
    rechnung.ziel.abschliessen();
    let ziel = rechnung.ziel;
    Ok((Geloest { m, l, schnitte }, ziel, feld))
}
impl Auftrag {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rechnen(
        &self,
        s: &System,
        p: &Plan,
        run: &str,
        netz: &str,
        modell: &vergleich::Rechnung<'_>,
        a: &schnitte::Bericht,
        b: Option<&schnitte::Bericht>,
    ) -> R<Folge> {
        self.pruefen(s)?;
        if s.stand(p) != run || s.bestaetigt != run || s.pruefer.trim().is_empty() {
            return Err("Netzfolge benötigt den bestätigten Ausgangslauf.".into());
        }
        let stop = modell.stop;
        let mut aktuell = s.clone();
        uebernehmen(&mut aktuell, false)?;
        if aktuell.stand(p) != netz {
            return Err("Das Basisnetz der automatischen Folge ist veraltet.".into());
        }
        let mut folge=Folge{streifenraster:BTreeMap::new(),
            schema:"kionov.adaptive-mesh/1",run:run.into(),request:self.clone(),initial:Raster::aus(s),
            method:"Alle Lastfälle und Kombinationen je unverändertem Gebäude. Vergleiche zwischen benachbarten Netzen. Zwei unmittelbar aufeinanderfolgende, vollständig feiner belegte Vergleiche für das gewählte Ziel. Keine Extrapolation oder Bemessungsfreigabe.",
            cases:modell.m.faelle.clone(),steps:vec![],target_met:false,whole_verified:false,termination:String::new(),design_approved:false,
        };
        let vorher = Sichtlauf {
            m: modell.m,
            l: modell.l,
            schnitte: a,
        };
        let zweite = Sichtlauf {
            m: modell.b,
            l: modell.g,
            schnitte: b.ok_or("Kontrollschnitte fehlen.")?,
        };
        let mut marken =
            folge.messen(&aktuell, p, vorher, zweite, modell.feld, &modell.ziel, stop)?;
        let mut stand = None::<Geloest>;
        loop {
            abbrechen(stop)?;
            if folge.target_met {
                folge.termination=if self.anschlussraeume{
                    "Zwei aufeinanderfolgende Vergleiche der Raumresultierenden innerhalb der Ziele. Einzelspitzen und übriges Gebäude getrennt prüfen."
                }else{"Zwei aufeinanderfolgende vollständige Netzvergleiche innerhalb der Rechenziele. Gilt nur für die berechneten Messgrößen."}.into();
                break;
            }
            if folge.steps.len() >= self.schritte {
                folge.termination="Gewählte Schrittzahl erreicht. Zwei belastbare Folgepaare für das Rechenziel fehlen.".into();
                break;
            }
            let vor = stand.as_ref().map(Geloest::daten).unwrap_or(zweite);
            let letzte = folge.steps.last_mut().unwrap();
            let v = match self.planen(&aktuell, p, vor, letzte, &mut marken, stop) {
                Ok(q) => q,
                Err(e) => {
                    abbrechen(stop)?;
                    folge.termination = e;
                    break;
                }
            };
            let (naechste, m) = v;
            let (neu, ziel, feld) = match nachrechnen(&naechste, p, vor, m, stop) {
                Ok(q) => q,
                Err(e) => {
                    abbrechen(stop)?;
                    folge.termination = format!("Kontrolllauf offen · {e}");
                    break;
                }
            };
            marken = folge.messen(&naechste, p, vor, neu.daten(), &feld, &ziel, stop)?;
            stand = Some(neu);
            aktuell = naechste;
        }
        p.aktuell()?;
        Ok(folge)
    }
}

impl Folge {
    pub(crate) fn planbericht(&self) -> crate::lauf::Konvergenz {
        use crate::lauf::{Konvergenz, Netzstufe, Spitze};
        let stufen = self
            .steps
            .iter()
            .map(|s| {
                let mut offene = s
                    .open
                    .iter()
                    .map(|(id, t)| format!("{id} · {t}"))
                    .collect::<Vec<_>>();
                for (id, d) in &s.coverage {
                    if !d.voll() {
                        offene.push(format!("{id} · {}", d.beschreibung()));
                    }
                }
                offene.extend(s.joints.warnings.iter().cloned());
                for x in s.fields.messorte.iter().filter(|x|x.werte.is_none()) {
                    offene.push(format!("{} · {} · {} bei {:.6?} m · Messwert offen. Fall, Verfahren, Achsen und Lage auf einer Elementkante prüfen.",x.teil,x.fall,x.groesse,x.ort_m));
                }
                let spitzen = s
                    .marked
                    .peaks
                    .iter()
                    .map(|p| Spitze {
                        teil: p.member.clone(),
                        fall: p.case.clone(),
                        groesse: p.component.into(),
                        einheit: p.unit.into(),
                        merkmale: p.features.iter().cloned().collect(),
                        vorher: p.point.reference,
                        nachher: p.point.refined,
                        grenze: p.point.limit,
                        ort_m: p.point.xyz_m,
                        hinweis: if p.uncertain {
                            Some("Feldwert rechnerisch unentschieden.".into())
                        } else {
                            p.warning.map(String::from)
                        },
                    })
                    .collect();
                let mut felder = vec![];
                for f in s.fields.by_member.iter().chain(&s.fields.controlling) {
                    for v in f.components.iter().filter(|v| v.over + v.unresolved > 0) {
                        felder.push(crate::lauf::Feldabweichung {
                            teil: f.member.clone(),
                            fall: f.case.clone(),
                            groesse: v.component.into(),
                            einheit: v.unit.into(),
                            ueberschritten: v.over,
                            rms: v.rms,
                            unentschieden: v.unresolved,
                            ort_m: v.worst.xyz_m,
                            vorher: v.worst.reference,
                            nachher: v.worst.refined,
                            grenze: v.worst.limit,
                        });
                    }
                }
                Netzstufe {
                    kleinster_winkel_grad: s.size.quality.min_angle_deg,
                    formzahl_max: s.size.quality.max_aspect,
                    kanten_m: [s.size.quality.min_edge_m, s.size.quality.max_edge_m],
                    gemeinsam: 0,
                    mac: vec![],
                    abgleich: s.abgleich.clone(),
                    zonen: s.fields.zonen.clone(),
                    wechsel: s.fields.wechsel.clone(),
                    messorte: s.fields.messorte.clone(),
                    felder,
                    alle_felder: s.fields.stored_all,
                    durchgehend_feiner: !s.coverage.is_empty()
                        && s.coverage.values().all(ziel::Deckung::voll),
                    stand: s.to.clone(),
                    stabilitaet: s.stabilitaet.clone(),
                    grund: s.reason.clone(),
                    knoten: s.size.nodes,
                    elemente: s.size.shells + s.size.bars,
                    pruefungen: s.comparisons,
                    ueberschritten: s.exceeded,
                    feldpruefungen: s.fields.comparisons,
                    feldueberschreitungen: s.fields.exceeded,
                    unentschieden: s.fields.uncertain,
                    offene,
                    in_folge: s.consecutive,
                    spitzen,
                }
            })
            .collect();
        Konvergenz {
            stufen,
            erreicht: self.whole_verified,
            ende: self.termination.clone(),
            faelle: self.cases.clone(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn messen(
        &mut self,
        s: &System,
        p: &Plan,
        vor: Sichtlauf<'_>,
        neu: Sichtlauf<'_>,
        feld: &flaechen::Flächen,
        ziel: &ziel::Pruefung,
        stop: &AtomicBool,
    ) -> R<Vec<feld::Fund>> {
        let grenzen = ziel.limits.as_ref().ok_or("Numerische Ziele fehlen.")?;
        let orte = self.steps.first().map(|q| q.fields.messorte.as_slice());
        let (fields, marks) =
            feld::auswerten(s, vor, neu, feld, &self.request, orte, grenzen, stop)?;
        let joints = messung::auswerten(vor, neu, grenzen)?;
        let mut abgleich = abgleich::vergleichen(s, vor, neu, feld, grenzen)?;
        abgleich.streifen = streifen::messen(vor, neu, grenzen, &mut self.streifenraster, stop)?;
        let ueber = abgleich.streifen.iter().filter(|v| v.ueber()).count();
        let anzahl = abgleich.streifen.len();
        let last = self.steps.last();
        let locally_consistent = joints.complete && !joints.rooms.is_empty();
        let complete = ziel.comparisons > 0
            && ueber == 0
            && ziel.exceeded == 0
            && ziel.offen.is_empty()
            && !ziel.coverage.is_empty()
            && ziel.coverage.values().all(ziel::Deckung::voll)
            && fields.exceeded == 0
            && fields.uncertain == 0
            && fields
                .messorte
                .iter()
                .all(|p| p.werte.is_some_and(|[x, y]| (x - y).abs() <= p.grenze))
            && joints.complete
            && joints.direct_exceeded == 0
            && joints.warnings.is_empty()
            && neu
                .schnitte
                .shear_recovery
                .as_ref()
                .is_none_or(|q| q.open.is_empty());
        let ok = if self.request.anschlussraeume {
            locally_consistent
        } else {
            complete
        };
        let consecutive = if ok {
            1 + last.map_or(0, |x| x.consecutive)
        } else {
            0
        };
        self.whole_verified = complete && last.is_some_and(|x| x.complete);
        self.target_met = consecutive >= 2;
        let loads = self
            .cases
            .iter()
            .zip(vor.l.faelle.iter().zip(&neu.l.faelle))
            .map(|(name, (a, b))| Lastvergleich {
                case: name.clone(),
                reference: a.last,
                refined: b.last,
                reference_error: a.fehler,
                refined_error: b.fehler,
            })
            .collect::<Vec<_>>();
        if loads.len() != self.cases.len() {
            return Err("Die Netzfolge enthält unvollständige Lastfälle.".into());
        }
        let mut schritt = Schritt {
            abgleich,
            number: self.steps.len() + 1,
            stabilitaet: self
                .request
                .knickfall
                .as_ref()
                .map(|name| crate::knicklast::plan_faktor(name, neu.m, neu.l, stop)),
            from: last.map_or_else(|| self.run.clone(), |x| x.to.clone()),
            reason: last.map_or_else(
                || "Erstes Kontrollnetz aus bestätigter Eingabe".into(),
                |x| x.next.clone(),
            ),
            to: s.stand(p),
            settings: Raster::aus(s),
            size: Modell::neu(neu.m, s.teilung, s.zielweite),
            loads,
            comparisons: ziel.comparisons + anzahl,
            exceeded: ziel.exceeded + ueber,
            open: ziel.offen.clone(),
            coverage: ziel.coverage.clone(),
            member_values: ziel.members.clone(),
            section_values: ziel.sections.clone(),
            fields,
            joints,
            locally_consistent,
            complete,
            consecutive,
            marked: Default::default(),
            next: String::new(),
        };
        schritt.marked.diagnose(&marks, neu.m, s, last);
        self.steps.push(schritt);
        Ok(marks)
    }

    pub(crate) fn uebernehmen(&self, s: &mut System, p: &Plan, index: usize) -> R<()> {
        p.aktuell()?;
        if s.stand(p) != self.run
            || s.bestaetigt != self.run
            || s.netzfolge.as_ref() != Some(&self.request)
        {
            return Err("Diese Netzfolge gehört zu einem anderen Eingabestand.".into());
        }
        let schritt = self.steps.get(index).ok_or("Netzstufe fehlt.")?;
        let mut neu = s.clone();
        schritt.settings.einstellen(&mut neu);
        if neu.stand(p) != schritt.to {
            return Err("Die geprüften Netzparameter sind nicht mehr reproduzierbar.".into());
        }
        let m = neu.netz(p)?;
        if m.punkte.len() != schritt.size.nodes
            || m.schalen.len() != schritt.size.shells
            || m.staebe.len() != schritt.size.bars
            || m.faelle != self.cases
        {
            return Err("Schritt, Elemente oder Fälle stimmen nicht mehr überein.".into());
        }
        p.aktuell()?;
        *s = neu;
        Ok(())
    }
}
