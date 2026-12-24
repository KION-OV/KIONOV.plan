//! STR-16 · Lesende Sicht auf die Werkplanung für PLAN.
//!
//! Schnitt, 3D und Planbuch bekommen Baugruppen, Teile und Holzliste als feste
//! Werte. Die Sicht ändert nichts und gibt nichts frei. Offene und veraltete
//! Angaben stehen am Teil, damit keine Darstellung sie verschweigt.
//!
//! Einheit ist mm. Projektachsen sind X und Y aus PLAN und Z nach oben.
use crate::{plan::Plan, werk::*, Stand};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Woher die Kennung eines Teils stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Herkunft {
    /// Direkt einem PLAN-Objekt zugeordnet.
    Plan,
    /// Aus dem Tragwerksmodell. Die Kennung ist die des Tragwerksteils.
    Tragwerk,
    /// In der Werkplanung ergänzt, etwa ein Verbindungsblech.
    Frei,
}
/// Einbaulage eines Teils. Lokale Punkte gehen mit [`Lage::ort`] ins Projekt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lage {
    pub ursprung: V,
    /// Lokale X-, Y- und Z-Achse als Einheitsvektoren im Projekt.
    pub achsen: [V; 3],
}
impl Lage {
    pub fn ort(&self, lokal: V) -> V {
        self.achsen
            .iter()
            .zip(lokal)
            .fold(self.ursprung, |p, (a, x)| add(p, mul(*a, x)))
    }
    pub fn richtung(&self, lokal: V) -> V {
        sub(self.ort(lokal), self.ursprung)
    }
}
/// Bohrung in lokalen Koordinaten des Teils.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bohrbild {
    pub id: String,
    pub start: V,
    /// Einheitsvektor vom Ansatz in das Holz.
    pub richtung: V,
    pub laenge: f64,
    pub durchmesser: f64,
    pub sackloch: bool,
}
/// Quaderförmiger Abtrag in lokalen Koordinaten des Teils.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Abtragbild {
    pub id: String,
    pub schlitz: bool,
    pub start: V,
    pub mass: V,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Werkteil {
    pub gruppe: String,
    pub id: String,
    pub revision: String,
    /// Kennung des Bauteils in PLAN oder im Tragwerk.
    pub kennung: Option<String>,
    pub herkunft: Herkunft,
    pub geschoss: Option<String>,
    pub material: String,
    pub holz: bool,
    /// Bei Platten läuft die lokale X-Achse durch die Dicke.
    pub platte: bool,
    /// Faserrichtung in lokalen Koordinaten, sofern angegeben.
    pub faser: Option<V>,
    /// Umschließendes Rohmaß entlang der lokalen Achsen.
    pub rohmass: V,
    /// `None`, solange die Höhe oder der Bezug fehlt.
    pub lage: Option<Lage>,
    /// Je Profilecke der Punkt an Anfang und Ende des Teils, lokal und mit
    /// Stirnschnitt. Leer, wenn das Profil ungültig ist.
    pub kanten: Vec<[V; 2]>,
    pub bohrungen: Vec<Bohrbild>,
    pub abtraege: Vec<Abtragbild>,
    /// Das Bauteil im Modell passt nicht mehr zu diesem Teil.
    pub veraltet: bool,
    /// Lage und Bohrbild hat eine Person bestätigt. Das ist keine Freigabe.
    pub bestaetigt: bool,
    pub offen: Vec<String>,
}
/// Stift mit Achse in Projektkoordinaten.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verbinder {
    pub id: String,
    pub revision: String,
    pub typ: String,
    pub start: V,
    pub richtung: V,
    pub laenge: f64,
    pub durchmesser: f64,
    pub teile: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Baugruppe {
    pub id: String,
    pub revision: String,
    pub teile: Vec<Werkteil>,
    pub verbinder: Vec<Verbinder>,
    pub offen: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Werkbild {
    pub projekt: String,
    pub gruppen: Vec<Baugruppe>,
    #[serde(skip)]
    ohne_menge: BTreeSet<(usize, usize)>,
}
/// Gleiche Teile mit gleicher Bearbeitung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Holzposition {
    pub nummer: usize,
    pub material: String,
    pub platte: bool,
    pub rohmass: V,
    pub anzahl: usize,
    /// Rohmaß mal Anzahl, ohne Abzug von Bearbeitungen und ohne Verschnitt.
    pub rohvolumen_m3: f64,
    pub bohrungen: usize,
    pub abtraege: usize,
    /// Baugruppe und Teil.
    pub teile: Vec<(String, String)>,
    pub kennungen: Vec<String>,
    /// Alle Teile der Position sind bestätigt.
    pub bestaetigt: bool,
}
/// Teil ohne Menge in der Holzliste, immer mit Grund.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OhneMenge {
    pub gruppe: String,
    pub teil: String,
    pub grund: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Holzliste {
    pub positionen: Vec<Holzposition>,
    pub ohne_menge: Vec<OhneMenge>,
}

fn werkteil(g: &Gruppe, t: &Teil, p: &Plan, tragwerk_aktuell: bool) -> Werkteil {
    let planteil = t
        .plan_id
        .as_ref()
        .and_then(|id| p.index(id))
        .map(|i| &p.teile[i]);
    let plan_aktuell =
        t.plan_id.is_none() || planteil.is_some_and(|b| Some(&b.raum) == t.planraum.as_ref());
    let veraltet = !plan_aktuell || !tragwerk_aktuell;
    let lage = t
        .basis()
        .filter(|b| v_ok(*b) && v_ok(t.ursprung) && v_ok(t.drehung))
        .map(|b| Lage {
            ursprung: add(b, t.ursprung),
            achsen: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|a| rotate(a, t.drehung, false)),
        });
    let mut offen = Vec::new();
    if veraltet {
        offen.push("Bauteil im Modell geändert oder entfernt".to_owned());
    }
    if lage.is_none() {
        offen.push("Einbaulage fehlt".into());
    } else if !t.lage_bestaetigt {
        offen.push("Einbaulage noch nicht bestätigt".into());
    }
    let form = v_ok(t.mass) && t.mass.iter().all(|m| *m > 0.) && t.form_ok();
    if !form {
        offen.push("Maße oder Zuschnitt prüfen".into());
    }
    if !t.bohrbild_vollstaendig {
        offen.push("Bohrbild noch nicht bestätigt".into());
    }
    if let Err(e) = t.wand_geprueft() {
        offen.push(e.into());
    }
    if let Some(r) = &t.planraum {
        if !r.hinweis.is_empty() && t.formbeleg.trim().is_empty() {
            offen.push(r.hinweis.clone());
        }
    }
    let mut bohrungen = Vec::new();
    for b in &t.bohrungen {
        match unit(b.achse.richtung).filter(|_| b.achse.ok()) {
            Some(richtung) => bohrungen.push(Bohrbild {
                id: b.id.clone(),
                start: b.achse.start,
                richtung,
                laenge: b.achse.laenge,
                durchmesser: b.achse.durchmesser,
                sackloch: b.sack,
            }),
            None => offen.push(format!("Bohrung {} hat keine gültige Achse", b.id)),
        }
    }
    Werkteil {
        gruppe: g.id.clone(),
        id: t.id.clone(),
        revision: t.revision.clone(),
        kennung: t.plan_id.as_deref().or(t.objekt()).map(str::to_owned),
        herkunft: if t.plan_id.is_some() {
            Herkunft::Plan
        } else if t.tragwerk.is_some() {
            Herkunft::Tragwerk
        } else {
            Herkunft::Frei
        },
        geschoss: planteil.and_then(|b| p.ebenen.get(b.geschoss)).cloned(),
        material: t.material.trim().to_owned(),
        holz: t.holz,
        platte: t.ist_platte() || t.planraum.as_ref().is_some_and(|r| !r.umriss.is_empty()),
        faser: v_ok(t.faser).then(|| unit(t.faser)).flatten(),
        rohmass: t.mass,
        lage,
        kanten: if form {
            t.profil().into_iter().map(|q| t.stirn(q)).collect()
        } else {
            Vec::new()
        },
        bohrungen,
        abtraege: t
            .form
            .abtrag
            .iter()
            .map(|a| Abtragbild {
                id: a.id.clone(),
                schlitz: a.schlitz,
                start: a.start,
                mass: a.mass,
            })
            .collect(),
        veraltet,
        bestaetigt: !veraltet && t.geometrie() && t.bohrbild_vollstaendig,
        offen,
    }
}
impl Stand {
    /// `tragwerk_aktuell` prüft Teile mit Tragwerksbezug gegen das heutige
    /// Rechenmodell. Den PLAN-Bezug prüft die Funktion selbst an `p`.
    pub fn werkbild(&self, p: &Plan, tragwerk_aktuell: impl Fn(&Teil) -> bool) -> Werkbild {
        let m = &self.werk.projekt;
        let mut bild = Werkbild {
            projekt: m.name.clone(),
            ..Default::default()
        };
        for (i, g) in m.gruppen.iter().enumerate() {
            for (j, t) in g.teile.iter().enumerate() {
                if m.menge_offen(t) {
                    bild.ohne_menge.insert((i, j));
                }
            }
            let mut offen = Vec::new();
            let mut verbinder = Vec::new();
            for s in &g.stifte {
                match unit(s.achse.richtung).filter(|_| s.achse.ok()) {
                    Some(richtung) => verbinder.push(Verbinder {
                        id: s.id.clone(),
                        revision: s.revision.clone(),
                        typ: s.typ.clone(),
                        start: s.achse.start,
                        richtung,
                        laenge: s.achse.laenge,
                        durchmesser: s.achse.durchmesser,
                        teile: s.teile.clone(),
                    }),
                    None => offen.push(format!("Stift {} hat keine gültige Achse", s.id)),
                }
            }
            offen.extend(
                g.funde()
                    .into_iter()
                    .filter(|f| f.status != "Passt")
                    .map(|f| format!("{} / {} · {}", f.stift, f.teil, f.status)),
            );
            bild.gruppen.push(Baugruppe {
                id: g.id.clone(),
                revision: g.revision.clone(),
                teile: g
                    .teile
                    .iter()
                    .map(|t| werkteil(g, t, p, t.tragwerk.is_none() || tragwerk_aktuell(t)))
                    .collect(),
                verbinder,
                offen,
            });
        }
        bild
    }
}
/// Auf ein Tausendstel mm. Gleiche Teile aus gedrehten Achsen fallen zusammen.
fn mikro(v: V) -> [i64; 3] {
    v.map(|x| (x * 1000.).round() as i64)
}
type Schluessel = (String, bool, [i64; 3], String);
fn schluessel(t: &Werkteil) -> Schluessel {
    // Richtungen brauchen mehr Stellen als Längen.
    let richtung = |v: V| mikro(mul(v, 1000.));
    let mut loecher: Vec<_> = t
        .bohrungen
        .iter()
        .map(|b| {
            (
                mikro(b.start),
                richtung(b.richtung),
                mikro([b.laenge, b.durchmesser, 0.]),
                b.sackloch,
            )
        })
        .collect();
    loecher.sort();
    let mut abtraege: Vec<_> = t
        .abtraege
        .iter()
        .map(|a| (mikro(a.start), mikro(a.mass), a.schlitz))
        .collect();
    abtraege.sort();
    let kanten: Vec<_> = t.kanten.iter().map(|k| k.map(mikro)).collect();
    (
        t.material.clone(),
        t.platte,
        mikro(t.rohmass).map(|x| -x),
        format!("{:?}", (t.faser.map(richtung), kanten, loecher, abtraege)),
    )
}
impl Werkbild {
    pub fn teile(&self) -> impl Iterator<Item = &Werkteil> {
        self.gruppen.iter().flat_map(|g| &g.teile)
    }
    /// Alle Teile zu einem Bauteil, etwa für Auswahl oder Schnitt.
    pub fn zu<'a>(&'a self, kennung: &'a str) -> impl Iterator<Item = &'a Werkteil> {
        self.teile()
            .filter(move |t| t.kennung.as_deref() == Some(kennung))
    }
    /// Gezählt werden Holzteile mit eindeutigem, aktuellem Bezug. Alles andere
    /// steht mit Grund unter `ohne_menge`.
    pub fn holzliste(&self) -> Holzliste {
        let mut anzahl = BTreeMap::<&str, usize>::new();
        for k in self.teile().filter_map(|t| t.kennung.as_deref()) {
            *anzahl.entry(k).or_default() += 1;
        }
        let mut gleich = BTreeMap::<Schluessel, Vec<&Werkteil>>::new();
        let mut aus = Holzliste::default();
        for (i, g) in self.gruppen.iter().enumerate() {
            for (j, t) in g.teile.iter().enumerate() {
                let grund = if !t.holz {
                    "Nicht als Holz gekennzeichnet"
                } else if t.veraltet {
                    "Bauteil im Modell geändert oder entfernt"
                } else if t.kennung.as_deref().is_some_and(|k| anzahl[k] > 1) {
                    "Bauteil mehrfach erfasst"
                } else if self.ohne_menge.contains(&(i, j)) {
                    "PLAN-Bezug klären"
                } else if t.kanten.is_empty() {
                    "Maße oder Zuschnitt prüfen"
                } else if t.material.is_empty() {
                    "Material fehlt"
                } else {
                    gleich.entry(schluessel(t)).or_default().push(t);
                    continue;
                };
                aus.ohne_menge.push(OhneMenge {
                    gruppe: g.id.clone(),
                    teil: t.id.clone(),
                    grund: grund.into(),
                });
            }
        }
        for (i, teile) in gleich.into_values().enumerate() {
            let t = teile[0];
            aus.positionen.push(Holzposition {
                nummer: i + 1,
                material: t.material.clone(),
                platte: t.platte,
                rohmass: t.rohmass,
                anzahl: teile.len(),
                rohvolumen_m3: t.rohmass.iter().product::<f64>() * 1e-9 * teile.len() as f64,
                bohrungen: t.bohrungen.len(),
                abtraege: t.abtraege.len(),
                teile: teile
                    .iter()
                    .map(|t| (t.gruppe.clone(), t.id.clone()))
                    .collect(),
                kennungen: teile.iter().filter_map(|t| t.kennung.clone()).collect(),
                bestaetigt: teile.iter().all(|t| t.bestaetigt),
            });
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Abtrag, Zeile};
    use std::sync::atomic::AtomicBool;

    const PROJEKT: &str = r#"{"book":{"volumes":{"forms":{"1":{"key":"item/1","bow":0,"lean":0,"end_height":3.45,"face":"timber"}}},"meta":{"project":"Speicherprobe","uid":"SPEICHER-1","revision":"D"}},"levels":[[1,2]],"other":[]}"#;
    const WAND: &str = r#"{"item":{"id":1,"kind":"wall","a":{"x":1.0,"y":0.0},"b":{"x":5.5,"y":0.0},"thick":0.24,"height":3.0,"sill":0.0,"host":0}}"#;
    const LINIE: &str = r#"{"item":{"id":2,"kind":"line","a":{"x":0.0,"y":0.0},"b":{"x":1.0,"y":0.0},"thick":0.0,"height":0.0,"sill":0.0,"host":0}}"#;
    fn zeile<'a>(token: &'a str, lokal: u32, klasse: &'a str, daten: &'a str) -> Zeile<'a> {
        Zeile {
            token,
            geschoss: 0,
            lokal,
            klasse,
            wand: None,
            daten: daten.as_bytes(),
        }
    }
    fn plan(wand: &str, nummer: u64) -> Result<Plan, String> {
        Plan::lesen(
            PROJEKT.as_bytes(),
            [
                zeile("item/1", 1, "WALL", wand),
                zeile("item/2", 2, "LINE", LINIE),
            ],
            nummer,
            &format!("{nummer:064}"),
            &AtomicBool::new(false),
        )
    }
    fn riegel(id: &str) -> Teil {
        Teil {
            id: id.into(),
            revision: "1".into(),
            material: "C24".into(),
            holz: true,
            faser: [2., 0., 0.],
            mass: [3000., 80., 200.],
            lage_bestaetigt: true,
            bohrbild_vollstaendig: true,
            bohrungen: vec![Bohrung {
                id: "B1".into(),
                quelle: "Synthetisch".into(),
                achse: Achse {
                    start: [100., 0., 100.],
                    richtung: [0., 2., 0.],
                    laenge: 80.,
                    durchmesser: 12.,
                },
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn nah(a: V, b: V) {
        assert!(norm(sub(a, b)) < 1e-6, "{a:?} / {b:?}");
    }

    #[test]
    fn modell_aus_dem_speicher_ohne_datei() {
        let p = plan(WAND, 7).unwrap();
        assert!(p.uebergeben && p.gebunden() && !p.eigen() && p.datei.is_none());
        assert_eq!(p.bezug.projekt_id, "SPEICHER-1");
        assert_eq!(p.bezug.revision, "D · Stand 7");
        assert_eq!(p.teile.len(), 2);
        p.aktuell().unwrap();
        // Der Auftrag zwischen zwei Programmen greift hier nicht auf Dateien zu.
        assert!(crate::ausgabe::auftrag(&p)
            .unwrap_err()
            .contains("entfällt"));
        let doppelt = [
            zeile("item/1", 1, "WALL", WAND),
            zeile("item/1", 1, "WALL", WAND),
        ];
        assert!(Plan::lesen(PROJEKT.as_bytes(), doppelt, 1, "", &AtomicBool::new(false)).is_err());
        // Bekannte und fremde Klassen behalten ihren Bezug.
        for (klasse, kind, art) in [
            ("BEAM", "beam", "Träger"),
            ("LIFT", "lift", "Unbekannt · LIFT"),
        ] {
            let daten = LINIE.replace("line", kind);
            let p = Plan::lesen(
                PROJEKT.as_bytes(),
                [
                    zeile("item/1", 1, "WALL", WAND),
                    zeile("item/2", 2, klasse, &daten),
                ],
                1,
                "",
                &AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.teile[p.index("item/2").unwrap()].art, art);
        }
        let mm = PROJEKT.replacen('{', r#"{"lengthUnit":"mm","#, 1);
        let zeilen = [
            zeile("item/1", 1, "WALL", WAND),
            zeile("item/2", 2, "LINE", LINIE),
        ];
        assert!(Plan::lesen(mm.as_bytes(), zeilen, 1, "", &AtomicBool::new(false)).is_err());
    }

    #[test]
    fn wand_aus_plan_und_neuer_modellstand() {
        let p = plan(WAND, 1).unwrap();
        let mut s = Stand::neu(&p);
        let teil = crate::werk_ui::aus_plan(&p, "item/1").unwrap();
        s.platzieren(0, teil, false).unwrap();
        let t = &mut s.werk.projekt.gruppen[0].teile[0];
        t.ersatz_z = Some(0.);
        t.holz = true;
        t.material = "BSP".into();
        let bild = s.werkbild(&p, |_| true);
        let w = bild.zu("item/1").next().unwrap();
        assert_eq!((w.herkunft, w.veraltet), (Herkunft::Plan, false));
        assert!(w.geschoss.is_some() && w.lage.is_some() && !w.bestaetigt);
        assert_eq!(w.rohmass, [3450., 4500., 240.]);
        assert_eq!(w.kanten.len(), 4);
        assert!(w.offen.iter().any(|x| x.contains("noch nicht bestätigt")));
        // Lage und Kanten stimmen mit der Rechnung der Werkplanung überein.
        let t = &s.werk.projekt.gruppen[0].teile[0];
        for [a, b] in &w.kanten {
            for q in [*a, *b] {
                nah(w.lage.as_ref().unwrap().ort(q), t.ort(q));
            }
        }

        let neu = plan(&WAND.replace("5.5", "6.5"), 2).unwrap();
        let bild = s.werkbild(&neu, |_| true);
        assert!(bild.teile().all(|t| t.veraltet && !t.bestaetigt));
        let liste = bild.holzliste();
        assert!(liste.positionen.is_empty());
        assert_eq!(liste.ohne_menge.len(), 1);
        let s2 = s.revision(&neu).unwrap();
        assert!(s2.werkbild(&neu, |_| true).teile().all(|t| !t.veraltet));
    }

    #[test]
    fn lage_bohrung_abtrag_und_stift() {
        let p = Plan::neu();
        let mut s = Stand::neu(&p);
        let mut t = riegel("R1");
        t.ursprung = [1000., 2000., 500.];
        t.drehung = [0., 0., 90.];
        t.form.abtrag.push(Abtrag {
            id: "S".into(),
            schlitz: true,
            start: [0., 35., 0.],
            mass: [250., 10., 200.],
            ..Default::default()
        });
        let mut kaputt = riegel("R2");
        kaputt.bohrungen[0].achse.richtung = [0.; 3];
        s.werk.projekt.gruppen.push(Gruppe {
            id: "K1".into(),
            revision: "a".into(),
            teile: vec![t.clone(), kaputt],
            stifte: vec![Stift {
                id: "D1".into(),
                typ: "Stabdübel".into(),
                achse: Achse {
                    start: [1000., 2100., 600.],
                    richtung: [-3., 0., 0.],
                    laenge: 80.,
                    durchmesser: 12.,
                },
                teile: vec!["R1".into()],
                ..Default::default()
            }],
            ..Default::default()
        });
        let bild = s.werkbild(&p, |_| true);
        let g = &bild.gruppen[0];
        let w = &g.teile[0];
        let lage = w.lage.as_ref().unwrap();
        assert_eq!(w.herkunft, Herkunft::Frei);
        nah(lage.ort([3000., 0., 0.]), [1000., 5000., 500.]);
        nah(lage.ort(w.bohrungen[0].start), [1000., 2100., 600.]);
        nah(lage.richtung(w.bohrungen[0].richtung), [-1., 0., 0.]);
        nah(g.verbinder[0].richtung, [-1., 0., 0.]);
        nah(lage.ort(w.abtraege[0].start), t.ort(t.form.abtrag[0].start));
        assert!(w.abtraege[0].schlitz && w.bestaetigt);
        nah(w.faser.unwrap(), [1., 0., 0.]);
        assert!(g.teile[1].bohrungen.is_empty());
        assert!(g.teile[1].offen.iter().any(|x| x.contains("B1")));
        assert!(!g.offen.is_empty(), "ohne Toleranz bleibt der Stift offen");
    }

    #[test]
    fn holzliste_zaehlt_nur_belegte_teile() {
        let p = Plan::neu();
        let mut s = Stand::neu(&p);
        let gebunden = |id: &str, bauteil: &str| Teil {
            tragwerk: Some(Tragbezug {
                id: bauteil.into(),
                platte: false,
                stand: "x".into(),
            }),
            ..riegel(id)
        };
        // Gleiche Bohrung, andere Kennung und Lage: dieselbe Position.
        let mut b = gebunden("R2", "S-02");
        b.ursprung = [0., 5000., 0.];
        b.bohrungen[0].id = "anders".into();
        let mut kurz = riegel("R3");
        kurz.mass[0] = 1200.;
        let mut blech = riegel("Blech");
        blech.holz = false;
        let mut ohne = riegel("R4");
        ohne.material = " ".into();
        s.werk.projekt.gruppen = vec![
            Gruppe {
                id: "K1".into(),
                teile: vec![gebunden("R1", "S-01"), b, kurz, blech],
                ..Default::default()
            },
            Gruppe {
                id: "K2".into(),
                teile: vec![
                    ohne,
                    gebunden("D1", "S-03"),
                    gebunden("D2", "S-03"),
                    gebunden("Alt", "S-04"),
                ],
                ..Default::default()
            },
        ];
        let aktuell = |t: &Teil| t.objekt() != Some("S-04");
        let bild = s.werkbild(&p, aktuell);
        assert_eq!(bild.zu("S-01").next().unwrap().herkunft, Herkunft::Tragwerk);
        assert_eq!(bild.zu("S-03").count(), 2);
        let l = bild.holzliste();
        assert_eq!(l.positionen.len(), 2);
        let a = &l.positionen[0];
        assert_eq!((a.nummer, a.anzahl, a.bohrungen), (1, 2, 1));
        assert_eq!(a.kennungen, ["S-01", "S-02"]);
        assert!((a.rohvolumen_m3 - 0.096).abs() < 1e-12);
        assert_eq!(l.positionen[1].rohmass[0], 1200.);
        let grund = |teil: &str| &l.ohne_menge.iter().find(|x| x.teil == teil).unwrap().grund;
        assert_eq!(l.ohne_menge.len(), 5);
        assert!(grund("Blech").contains("Holz"));
        assert!(grund("R4").contains("Material"));
        assert!(grund("D1").contains("mehrfach") && grund("D2").contains("mehrfach"));
        assert!(grund("Alt").contains("geändert"));
        // Eine weitere Bohrung trennt die Position.
        let t = &mut s.werk.projekt.gruppen[0].teile[1];
        let mut neu = t.bohrungen[0].clone();
        neu.achse.start[0] = 400.;
        t.bohrungen.push(neu);
        assert_eq!(s.werkbild(&p, aktuell).holzliste().positionen.len(), 3);
    }
}
