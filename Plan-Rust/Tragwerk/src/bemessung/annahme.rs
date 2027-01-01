//! STR-18 · Annahme von Vorschlägen durch den Menschen. Fachangaben gehen in
//! den Fachstand. Maße an Bauteilen aus PLAN werden zum Änderungsauftrag, denn
//! das Modell gehört PLAN. Eine Annahme ist keine Freigabe.
use super::{
    fachbuch::{self, Fachbuch},
    lauf::{Bericht, Lage},
    modellauftrag::Modellwert,
    verlauf::{laenge, Verlauf},
    Vorschlag,
};
use crate::{
    entwurf::Stand,
    plan::Plan,
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Kleinste Abweichung in Metern, ab der ein Maß als geändert gilt.
const GLEICH: f64 = 0.0005;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Annahmen {
    /// Modell ohne die Maße, für das der Verlauf gilt.
    rahmen: String,
    verlauf: Verlauf,
    /// Letzte Annahme je Bauteil.
    pub(crate) belege: BTreeMap<String, Vec<Beleg>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) auftrag: Option<Aenderungsauftrag>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    pub person: String,
    /// Gebäudelauf, aus dem die Schnittgrößen stammen.
    pub lauf: String,
    pub vorschlag: Vorschlag,
    /// Angaben, für die es im Fachstand keinen Platz gibt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub von_hand: Vec<String>,
}
/// Auftrag an PLAN, Maße im Modell zu ändern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Aenderungsauftrag {
    pub schema: String,
    pub projekt: String,
    pub revision: String,
    pub digest: String,
    pub lauf: String,
    pub person: String,
    pub kennung: String,
    /// Immer falsch. Der Auftrag ersetzt keine fachliche Freigabe.
    pub freigabe: bool,
    pub aenderungen: Vec<Aenderung>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fundamente: Vec<Fundament>,
}
/// Fundament, das PLAN anlegen oder anpassen soll. Alle Längen in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fundament {
    /// Stütze oder Wand darüber.
    pub bauteil: String,
    /// Eintrag in der Gründung.
    pub kennung: String,
    pub art: String,
    /// Länge, Breite und Dicke in den Achsen des Fundaments.
    pub masse_m: [f64; 3],
    pub sohlenmitte_m: [f64; 3],
    pub winkel_grad: f64,
    /// Nachweis, aus dem das Fundament stammt.
    pub nachweis: String,
    /// Was der Vorschlag nicht kennt und in PLAN zu entscheiden ist.
    pub offen: Vec<String>,
    /// Maße des Eintrags vor der Annahme. Fehlt bei einem neuen Fundament.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bisher_m: Option<[f64; 3]>,
}
impl Fundament {
    pub fn text(&self) -> String {
        let [l, b, d] = self.masse_m;
        let [x, y, z] = self.sohlenmitte_m;
        let mut t = format!(
            "{}{} {l:.2} × {b:.2} × {d:.2} m · Sohlenmitte X {x:.3} Y {y:.3} Z {z:.3} m",
            if self.bisher_m.is_none() { "Neu: " } else { "" },
            self.art,
        );
        if self.winkel_grad.abs() > GLEICH {
            t.push_str(&format!(" · {:.1}° gedreht", self.winkel_grad));
        }
        if let Some([l, b, d]) = self.bisher_m {
            t.push_str(&format!(" · bisher {l:.2} × {b:.2} × {d:.2} m"));
        }
        format!("{} · {}", self.bauteil, t.replace('.', ","))
    }
}
/// Geschoss, Rohplatte oder Bodenplatte stehen in keinem Nachweis.
const HOEHENBEZUG: &str = "Höhenbezug in PLAN wählen: Geschoss, Rohplatte oder Bodenplatte.";
/// Fundamente aus Nachweis 9, die sich in Lage oder Maß vom Fachstand
/// unterscheiden. Die Zahlen sind dieselben, die in die Gründung gehen.
fn fundamente(s: &Stand, v: &Vorschlag) -> R<Vec<Fundament>> {
    if v.nachweis != 9 {
        return Ok(vec![]);
    }
    let neu: crate::gruendung::Eingabe = serde_json::from_value(v.eingabe.clone())
        .map_err(|e| format!("{} · Fundament nicht lesbar. {e}", v.bauteil))?;
    let art = v
        .angaben
        .iter()
        .find(|a| a.name == "Fundamentart")
        .map_or("Fundament", |a| a.nachher.trim());
    let werte = |f: &crate::gruendung::Fundament| [f.bx, f.by, f.dicke];
    let mut liste = vec![];
    for f in fachbuch::fundamente(&neu, &v.bauteil) {
        let masse = werte(f);
        if masse.iter().any(|x| !x.is_finite() || *x <= 0.)
            || f.ort.iter().any(|x| !x.is_finite())
            || !f.winkel.is_finite()
        {
            return Err(format!(
                "{} · Maße oder Lage des Fundaments fehlen.",
                v.bauteil
            ));
        }
        let alt = s
            .gruendung
            .as_ref()
            .and_then(|e| fachbuch::fundamente(e, &v.bauteil).find(|a| a.id == f.id));
        let gleich = |a: &crate::gruendung::Fundament| {
            let paare = werte(a).into_iter().zip(masse);
            paare
                .chain(a.ort.into_iter().zip(f.ort))
                .chain([(a.winkel, f.winkel)])
                .all(|(x, y)| (x - y).abs() < GLEICH)
        };
        if alt.is_some_and(gleich) {
            continue;
        }
        liste.push(Fundament {
            bauteil: v.bauteil.clone(),
            kennung: f.id.clone(),
            art: art.into(),
            masse_m: masse,
            sohlenmitte_m: f.ort,
            winkel_grad: f.winkel,
            nachweis: fachbuch::titel(v.nachweis).into(),
            offen: vec![HOEHENBEZUG.into()],
            bisher_m: alt.map(werte),
        });
    }
    Ok(liste)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Aenderung {
    pub bauteil: String,
    pub angabe: String,
    pub vorher: String,
    pub nachher: String,
    pub einheit: String,
    pub nachweis: String,
    /// Querschnittswerte zu einem neuen Profil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub koerper: Option<Querschnitt>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Querschnitt {
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    h: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stahlprofil: Option<crate::stahlbau::Profil>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kaltprofil: Option<crate::kaltprofil::Profil>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mass {
    B,
    H,
    Profil,
}
fn mass(t: &Körper, name: &str) -> Option<Mass> {
    match name {
        "Dicke" | "Wanddicke" | "Deckendicke" | "Plattendicke" if t.flaeche => Some(Mass::B),
        "Breite" | "Querschnittsbreite" if !t.flaeche => Some(Mass::B),
        "Höhe" | "Querschnittshöhe" if !t.flaeche => Some(Mass::H),
        "Profil" if !t.flaeche => Some(Mass::Profil),
        _ => None,
    }
}
fn querschnitt(v: &Vorschlag) -> R<Option<Querschnitt>> {
    v.eingabe
        .get("koerper")
        .map(|k| {
            serde_json::from_value(k.clone())
                .map_err(|e| format!("{} · Querschnittswerte nicht lesbar. {e}", v.bauteil))
        })
        .transpose()
}
fn einsetzen(t: &mut Körper, v: &Vorschlag) -> R<()> {
    let q = querschnitt(v)?;
    for a in v.angaben.iter().filter(|a| a.im_modell && a.geaendert()) {
        let m = mass(t, &a.name).ok_or_else(|| {
            format!(
                "{} · „{}“ lässt sich hier nicht setzen. Das Maß direkt im Modell ändern.",
                t.id, a.name
            )
        })?;
        if m == Mass::Profil {
            let q = q.as_ref().ok_or_else(|| {
                format!(
                    "{} · Zum Profil {} fehlen die Querschnittswerte.",
                    t.id, a.nachher
                )
            })?;
            if q.stahlprofil.is_some() == q.kaltprofil.is_some()
                || q.stahlprofil.is_some() && t.kaltprofil.is_some()
                || q.kaltprofil.is_some() && t.stahlprofil.is_some()
            {
                return Err(format!(
                    "{} · Zum neuen Profil gehört genau ein Querschnitt derselben Profilart.",
                    t.id
                ));
            }
            let (Some(b), Some(h)) = (q.b, q.h) else {
                return Err(format!("{} · Breite oder Höhe des Profils fehlt.", t.id));
            };
            (t.b, t.h) = (b, h);
            t.stahlprofil.clone_from(&q.stahlprofil);
            t.kaltprofil.clone_from(&q.kaltprofil);
            continue;
        }
        let lesen = |w: &str| {
            laenge(w, &a.einheit)
                .ok_or_else(|| format!("{} · {} „{w}“ ist keine Länge.", t.id, a.name))
        };
        let (alt, neu) = (lesen(&a.vorher)?, lesen(&a.nachher)?);
        let ist = if m == Mass::B { &mut t.b } else { &mut t.h };
        // Zwei Nachweise dürfen dasselbe Maß nennen.
        if (*ist - neu).abs() < GLEICH {
            continue;
        }
        if (*ist - alt).abs() >= GLEICH {
            let modell = format!("{:.1}", *ist * 1000.).replace('.', ",");
            return Err(format!(
                "{} · {} ist im Modell {modell} mm, der Vorschlag geht von {} aus.",
                t.id,
                a.name,
                a.alt_text()
            ));
        }
        *ist = neu;
    }
    if t.flaeche {
        if !t.b.is_finite() || t.b <= 0. {
            return Err(format!("{} · Dicke fehlt.", t.id));
        }
    } else {
        t.stabwerte().map_err(|x| format!("{} · {x}", t.id))?;
    }
    Ok(())
}
fn zulaessig(s: &System, t: &Körper, v: &Vorschlag) -> R<bool> {
    if !v.angaben.iter().any(|a| a.im_modell && a.geaendert()) {
        return Ok(false);
    }
    if s.schichtplatten.contains_key(&t.id) {
        return Err(format!(
            "{} · Die Dicke folgt aus dem Schichtaufbau. Aufbau im Fachbereich ändern.",
            t.id
        ));
    }
    if s.profile
        .iter()
        .any(|(id, g)| *id == t.id || g.ids.contains(&t.id))
    {
        return Err(format!(
            "{} · Das Profil ist in Einzelteile zerlegt. Maß im Modell ändern.",
            t.id
        ));
    }
    Ok(true)
}
pub(super) fn masse_pruefen(s: &System, t: &Körper, v: &Vorschlag) -> R<()> {
    if zulaessig(s, t, v)? {
        einsetzen(&mut t.clone(), v)?;
    }
    Ok(())
}
pub(super) fn masse_setzen(s: &mut System, v: &Vorschlag) -> R<()> {
    let i = s
        .teile
        .iter()
        .position(|t| t.id == v.bauteil)
        .ok_or_else(|| format!("{} · Bauteil fehlt.", v.bauteil))?;
    if zulaessig(s, &s.teile[i], v)? {
        einsetzen(&mut s.teile[i], v)?;
    }
    Ok(())
}

/// Alles, was außer den Maßen die Rechnung bestimmt. Ändert es sich, beginnt
/// der Verlauf neu.
fn rahmen(s: &System) -> String {
    let mut s = s.clone();
    for text in [
        &mut s.bestaetigt,
        &mut s.pruefer,
        &mut s.name,
        &mut s.revision,
        &mut s.annahmen,
    ] {
        text.clear();
    }
    s.aenderungen.clear();
    for t in &mut s.teile {
        (t.b, t.h) = (0., 0.);
        t.stahlprofil = None;
        t.kaltprofil = None;
    }
    hash(&("bemessung-rahmen-1", s))
}
pub(super) fn verlauf(s: &Stand) -> Verlauf {
    s.bemessung
        .as_ref()
        .filter(|a| a.rahmen == rahmen(&s.system))
        .map(|a| a.verlauf.clone())
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Zustand {
    /// Das Modell hat noch das alte Maß.
    Wartet,
    Ausgefuehrt,
    /// Das Bauteil fehlt oder hat inzwischen ein drittes Maß.
    Ueberholt,
}
impl Aenderung {
    /// Alter und neuer Wert für PLAN.
    pub(super) fn wert(&self, s: &System) -> Option<Modellwert> {
        let t = s.teile.iter().find(|t| t.id == self.bauteil)?;
        let m = mass(t, &self.angabe)?;
        if m == Mass::Profil {
            let text = [&self.vorher, &self.nachher].map(|x| x.trim().to_owned());
            return Some(Modellwert::Profil(text));
        }
        let w = [
            laenge(&self.vorher, &self.einheit)?,
            laenge(&self.nachher, &self.einheit)?,
        ];
        Some(match m {
            _ if t.flaeche => Modellwert::Dicke(w),
            Mass::H => Modellwert::Hoehe(w),
            _ => Modellwert::Breite(w),
        })
    }
    pub fn zustand(&self, s: &System) -> Zustand {
        let Some(t) = s.teile.iter().find(|t| t.id == self.bauteil) else {
            return Zustand::Ueberholt;
        };
        let gleich = |ist: f64, wert: &str| {
            laenge(wert, &self.einheit).is_some_and(|x| (x - ist).abs() < GLEICH)
        };
        match (mass(t, &self.angabe), &self.koerper) {
            (Some(Mass::Profil), Some(q)) => {
                if t.stahlprofil == q.stahlprofil && t.kaltprofil == q.kaltprofil {
                    Zustand::Ausgefuehrt
                } else {
                    Zustand::Wartet
                }
            }
            (Some(m @ (Mass::B | Mass::H)), _) => {
                let ist = if m == Mass::B { t.b } else { t.h };
                if gleich(ist, &self.nachher) {
                    Zustand::Ausgefuehrt
                } else if gleich(ist, &self.vorher) {
                    Zustand::Wartet
                } else {
                    Zustand::Ueberholt
                }
            }
            _ => Zustand::Ueberholt,
        }
    }
    pub fn text(&self) -> String {
        format!(
            "{} · {} {} → {} {}",
            self.bauteil, self.angabe, self.vorher, self.nachher, self.einheit
        )
        .trim_end()
        .to_owned()
    }
}
impl Annahmen {
    /// Auftrag mit den Maßen, die PLAN noch ändern muss.
    pub fn offener_auftrag(&self, s: &System) -> Option<Aenderungsauftrag> {
        let mut a = self.auftrag.clone()?;
        a.aenderungen.retain(|x| x.zustand(s) == Zustand::Wartet);
        a.fundamente
            .retain(|x| s.teile.iter().any(|t| t.id == x.bauteil));
        (!a.aenderungen.is_empty() || !a.fundamente.is_empty()).then_some(a)
    }
    /// Fundamente des Auftrags. Ob sie im Modell sind, weiß nur PLAN und meldet
    /// es an die Anzeige. Im Auftrag bleiben sie, bis ihn jemand zurückzieht.
    pub fn fundamente(&self) -> &[Fundament] {
        self.auftrag.as_ref().map_or(&[], |a| &a.fundamente)
    }
    /// Maßänderungen des Auftrags in diesem Zustand.
    pub fn im_zustand(&self, s: &System, z: Zustand) -> Vec<&Aenderung> {
        self.auftrag
            .iter()
            .flat_map(|a| &a.aenderungen)
            .filter(|a| a.zustand(s) == z)
            .collect()
    }
}

/// Neuer Stand mit einer Liste dessen, was sich gegenüber dem alten ändert.
#[derive(Clone, Debug)]
pub(crate) struct Folge {
    pub stand: Stand,
    /// Maße und Fundamente, die PLAN ändern oder anlegen muss.
    pub an_plan: Vec<String>,
    /// Maße, die im eigenen Tragwerk sofort gelten.
    pub masse: Vec<String>,
    pub fach: Vec<String>,
    pub hinweise: Vec<String>,
}
/// Nimmt alle gewählten Bauteile an oder keines.
pub(crate) fn annehmen(p: &Plan, s: &Stand, b: &Bericht, auswahl: &BTreeSet<String>) -> R<Folge> {
    p.aktuell()?;
    let run = s.system.stand(p);
    if b.pruefplan != crate::system::hash(&s.pruefplan)
        || s.system.bestaetigt != run
        || b.run != run
        || b.basis != crate::nachweisplan::basis(s, &run)
    {
        return Err(
            "Modell oder Fachstand haben sich seit dem Lauf geändert. Bemessungslauf wiederholen."
                .into(),
        );
    }
    if auswahl.is_empty() {
        return Err("Mindestens ein Bauteil auswählen.".into());
    }
    let mut neu = s.clone();
    let mut probe = s.system.clone();
    let mut buch = Fachbuch::default();
    let mut f = Folge {
        stand: Stand::default(),
        an_plan: vec![],
        masse: vec![],
        fach: vec![],
        hinweise: vec![],
    };
    let mut annahmen = neu.bemessung.take().unwrap_or_default();
    let mut aenderungen: Vec<Aenderung> = vec![];
    let mut gruendung: Vec<Fundament> = vec![];
    for id in auswahl {
        if let Some(x) = b.sperre(id) {
            return Err(format!("{id} · {x}"));
        }
        let an_plan = !p.lokal() && p.index(id).is_some();
        let mut belege = vec![];
        for e in b.teile[id].iter().filter(|e| e.lage == Lage::Vorschlag) {
            let v = &e.vorschlag;
            masse_setzen(&mut probe, v)?;
            if !an_plan {
                masse_setzen(&mut neu.system, v)?;
            }
            let titel = fachbuch::titel(v.nachweis);
            if let Some(n) = e.aus {
                f.hinweise.push(format!(
                    "{id} · {titel} stammt aus Durchlauf {n}. Nach der Neuberechnung erneut prüfen."
                ));
            }
            for a in v.angaben.iter().filter(|a| a.im_modell && a.geaendert()) {
                let x = Aenderung {
                    bauteil: id.clone(),
                    angabe: a.name.clone(),
                    vorher: a.vorher.clone(),
                    nachher: a.nachher.clone(),
                    einheit: a.einheit.clone(),
                    nachweis: titel.into(),
                    koerper: (a.name == "Profil")
                        .then(|| querschnitt(v))
                        .transpose()?
                        .flatten(),
                };
                if !an_plan {
                    f.masse.push(x.text());
                } else if !aenderungen
                    .iter()
                    .any(|y| y.bauteil == x.bauteil && y.angabe == x.angabe)
                {
                    f.an_plan.push(x.text());
                    aenderungen.push(x);
                }
            }
            // Im eigenen Tragwerk ohne PLAN genügt der Eintrag in der Gründung.
            if !p.lokal() {
                for x in fundamente(s, v)? {
                    f.an_plan.push(x.text());
                    gruendung.push(x);
                }
            }
            let mut von_hand = vec![];
            if buch.eintragen(s, v)? {
                f.fach.push(format!("{id} · {titel}"));
                if v.nachweis == super::beton::FLAECHE {
                    f.hinweise.push(format!("{id} · Vier Bewehrungslagen übernehmen. Nach dem Gebäudelauf die Fläche neu zuordnen, prüfen und bestätigen. Netz und Schnittgrößen bleiben bis dahin beim bisherigen Stand."));
                }
                if crate::nachweisplan::zuordnen(&mut neu.pruefplan, &s.system, id, v.nachweis) {
                    f.hinweise.push(format!(
                        "{id} · {titel} wird Hauptnachweis im Nachweisplan."
                    ));
                }
            } else {
                von_hand.extend(v.angaben.iter().filter(|a| !a.im_modell).map(|a| {
                    format!("{} {} {}", a.name, a.nachher, a.einheit)
                        .trim_end()
                        .to_owned()
                }));
                if !von_hand.is_empty() {
                    f.hinweise.push(format!(
                        "{id} · In {titel} von Hand eintragen: {}.",
                        von_hand.join(", ")
                    ));
                }
            }
            belege.push(Beleg {
                person: s.system.pruefer.clone(),
                lauf: run.clone(),
                vorschlag: v.clone(),
                von_hand,
            });
        }
        annahmen.belege.insert(id.clone(), belege);
    }
    buch.schreiben(&mut neu)?;
    crate::arbeit::materialpruefung(&neu)?;
    if !f.masse.is_empty() && s.system.lastansatz.is_some() {
        f.hinweise.push(
            "Der Lastansatz gehört noch zu den alten Maßen. Vor dem Rechnen erneuern, prüfen und bestätigen."
                .into(),
        );
    }
    if !gruendung.is_empty() {
        f.hinweise.push(
            "Fundamente fehlen im Modell, bis PLAN sie anlegt oder anpasst. Dort den Höhenbezug wählen und die Grundstücksgrenze prüfen."
                .into(),
        );
    }
    if !aenderungen.is_empty() || !gruendung.is_empty() {
        if !aenderungen.is_empty() && !f.fach.is_empty() {
            f.hinweise.push(
                "Die Fachangaben gehören schon zu den neuen Maßen. Erst nach der Änderung in PLAN neu rechnen."
                    .into(),
            );
        }
        let mut alle: Vec<_> = annahmen
            .im_zustand(&s.system, Zustand::Wartet)
            .into_iter()
            .filter(|x| {
                !aenderungen
                    .iter()
                    .any(|y| y.bauteil == x.bauteil && y.angabe == x.angabe)
            })
            .cloned()
            .collect();
        alle.append(&mut aenderungen);
        let mut fundamente: Vec<_> = annahmen
            .fundamente()
            .iter()
            .filter(|x| !gruendung.iter().any(|y| y.kennung == x.kennung))
            .cloned()
            .collect();
        fundamente.append(&mut gruendung);
        annahmen.auftrag = Some(Aenderungsauftrag {
            schema: "kionov.tragwerk-aenderung/1".into(),
            projekt: p.bezug.projekt_id.clone(),
            revision: p.bezug.revision.clone(),
            digest: p.bezug.digest.clone(),
            lauf: run.clone(),
            person: s.system.pruefer.clone(),
            kennung: hash(&("aenderung-1", &p.bezug, &run, &alle, &fundamente)),
            freigabe: false,
            aenderungen: alle,
            fundamente,
        });
    }
    neu.system.bestaetigt.clear();
    annahmen.rahmen = rahmen(&neu.system);
    annahmen.verlauf = b.verlauf.clone();
    neu.bemessung = Some(annahmen);
    f.stand = neu;
    Ok(f)
}
