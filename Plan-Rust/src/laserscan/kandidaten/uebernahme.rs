//! Manuelle Fachangaben getrennt vom unveränderten Messbefund.
use super::{vorgang::im_plan, *};
use crate::{
    baukoerper::{Body, Kind},
    kern::{Doc, Pt},
    netze::{Network, Service},
    treppe::{Kennung, Stair},
};
use aufmasskern::wolke::Xyz;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Angabe {
    Leitung {
        medium: Service,
        strang: u16,
        dn: u16,
        aussen_mm: f64,
        umkehren: bool,
    },
    Sanitaer {
        art: String,
        tiefe: f64,
        umkehren: bool,
    },
    Heizkoerper,
    Dach {
        dicke: f64,
    },
    Treppe {
        rand: f64,
        ueberdeckt: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Ziel {
    Strecken { ids: Vec<u32>, dn: u16 },
    Dach(String),
    Sanitaer(String),
    Heizkoerper { raum: String, nr: u32 },
    Treppe { ebene: String, nr: u32 },
}

impl Ziel {
    pub fn passt(e: &Eintrag) -> bool {
        let bestaetigt = matches!(e.stand, Stand::Bestaetigt { teil: None });
        let k = &e.kandidat;
        let Some(z) = &e.ziel else {
            return !bestaetigt
                || matches!(
                    k.klasse,
                    Klasse::Leitung | Klasse::Stuetze | Klasse::Unterzug
                );
        };
        let id_ok =
            |id: &str| !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control);
        bestaetigt
            && match (z, k.klasse) {
                (Self::Strecken { ids, dn }, Klasse::Leitung) => {
                    (1..=1000).contains(dn)
                        && !ids.is_empty()
                        && ids[0] != 0
                        && ids.windows(2).all(|p| p[0] < p[1])
                        && ids.len()
                            == k.abschnitte
                                .iter()
                                .filter(|a| a.herkunft == Herkunft::Gemessen)
                                .count()
                }
                (Self::Dach(id), Klasse::Dach) | (Self::Sanitaer(id), Klasse::Front) => id_ok(id),
                (Self::Heizkoerper { raum, nr }, Klasse::Front) => *nr > 0 && id_ok(raum),
                (Self::Treppe { ebene, .. }, Klasse::Treppe) => id_ok(ebene),
                _ => false,
            }
    }
    pub fn vollstaendig(&self, b: &Book) -> bool {
        match self {
            Self::Strecken { ids, .. } => ids.iter().all(|id| b.network.hat_scanstrecke(*id)),
            _ => self.vorhanden(b),
        }
    }
    pub fn vorhanden(&self, b: &Book) -> bool {
        match self {
            Self::Strecken { ids, .. } => ids.iter().any(|id| b.network.hat_scanstrecke(*id)),
            Self::Dach(id) => b.volumes.bodies.iter().any(|t| t.id == *id),
            Self::Sanitaer(id) => b.volumes.furniture.iter().any(|t| t.id == *id),
            Self::Heizkoerper { raum, nr } => b
                .heizung
                .raeume
                .get(raum)
                .is_some_and(|r| r.heizflaechen.contains_key(nr)),
            Self::Treppe { ebene, nr } => b.house.as_ref().is_some_and(|h| {
                (0..h.levels.len()).any(|lower| {
                    b.identity.part("storey", lower) == *ebene
                        && h.treppe(Kennung { lower, nr: *nr }).is_some()
                })
            }),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Strecken { ids, dn } => format!("Netzstrecken {ids:?} · DN {dn}"),
            Self::Dach(id) => format!("Dach {id}"),
            Self::Sanitaer(id) => format!("Sanitärobjekt {id}"),
            Self::Heizkoerper { raum, nr } => format!("Heizkörper {nr} · Raum {raum}"),
            Self::Treppe { ebene, nr } => {
                format!("Treppe {} · Ebene {ebene}", nr.saturating_add(1))
            }
        }
    }
}
fn xy(p: Xyz) -> Pt {
    Pt::new(p[0], p[1])
}
impl Angabe {
    pub fn uebernehmen(&self, b: &mut Book, doc: &Doc, e: &Eintrag) -> Result<(Ziel, String)> {
        let k = &e.kandidat;
        k.pruefe()?;
        let ix = b.index();
        let null = b.house.as_ref().map_or(0., |h| h.z(ix));
        let p = im_plan(b, e, k.anfang())?;
        let q = im_plan(b, e, k.ende())?;
        let (a, z) = (xy(p), xy(q));
        if let Self::Leitung {
            medium,
            strang,
            dn,
            aussen_mm,
            umkehren,
        } = *self
        {
            if k.klasse != Klasse::Leitung || !(1..=1000).contains(&dn) {
                return Err("Leitung und Nennweite prüfen.".into());
            }
            let mut wege = Vec::new();
            for t in &k.abschnitte {
                if t.herkunft != Herkunft::Gemessen {
                    continue;
                }
                let mut paar = [im_plan(b, e, t.von)?, im_plan(b, e, t.bis)?];
                if umkehren {
                    paar.reverse()
                }
                wege.push(paar);
            }
            let ids = Network::scan_strecken(
                b,
                medium,
                strang,
                aussen_mm,
                &wege,
                &format!("{} DN {dn}", e.kennung()),
            )?;
            let text=format!("{} · Strang {strang} · DN {dn} · {} sichtbare Strecken mit offenen Enden · {:.2} m verdeckt bleiben offen",medium.title(),ids.len(),k.angenommen());
            return Ok((Ziel::Strecken { ids, dn }, text));
        }
        let Querschnitt::Rechteck {
            breite,
            tiefe: hoehe,
        } = k.querschnitt
        else {
            return Err("Rechteckige Messfläche fehlt.".into());
        };
        let len = a.dist(z);
        if len < 0.01 {
            return Err("Richtung im Plan offen.".into());
        }
        let u = (z - a) * (1. / len);
        let mitte = (a + z) * 0.5;
        let unten = p[2] - null - hoehe.wert * 0.5;
        if k.klasse == Klasse::Front
            && (unten < -0.02
                || b.house
                    .as_ref()
                    .is_some_and(|h| unten + hoehe.wert > h.levels[ix].clear + 0.02))
        {
            return Err(
                "Die Front liegt außerhalb des aktiven Geschosses. Höhenbezug prüfen.".into(),
            );
        }
        match (self, k.klasse) {
            (Self::Dach { dicke }, Klasse::Dach) => {
                let first = im_plan(b, e, k.abschnitte[0].bis)?;
                let (l, r) = (a.dist(xy(first)), z.dist(xy(first)));
                let steigung = (first[2] - p[2].min(q[2])) / l.max(r);
                if (first[2] - p[2] - l * steigung)
                    .abs()
                    .max((first[2] - q[2] - r * steigung).abs())
                    > 0.02
                {
                    return Err(
                        "Unterschiedliche Dachneigungen. Beide Dachflächen einzeln zeichnen."
                            .into(),
                    );
                }
                let halb = Pt::new(u.y, -u.x) * (breite.wert * 0.5);
                let mut dach =
                    Body::new(Kind::Roof, vec![a - halb, a + halb, z + halb, z - halb], b);
                dach.label = format!("Satteldach · {}", e.kennung());
                dach.z = p[2].min(q[2]) - null;
                dach.depth = *dicke;
                dach.pitch = steigung.atan().to_degrees();
                dach.angle = halb.y.atan2(halb.x).to_degrees().rem_euclid(180.);
                let (sin, cos) = dach.angle.to_radians().sin_cos();
                dach.ridge = if cos * u.y - sin * u.x > 0. {
                    l / len
                } else {
                    r / len
                };
                dach.check()?;
                let text = format!(
                    "{} · {:.1}° · First {:.2} m · {:.2} m²",
                    dach.label,
                    dach.pitch,
                    first[2],
                    dach.gross()
                );
                let ziel = Ziel::Dach(dach.id.clone());
                b.volumes.bodies.push(dach);
                b.volumes.validate()?;
                b.volumes.validate_levels(b)?;
                Ok((ziel, text))
            }
            (
                Self::Sanitaer {
                    art,
                    tiefe,
                    umkehren,
                },
                Klasse::Front,
            ) => {
                let achse = if *umkehren { u * (-1.) } else { u };
                let ort = mitte - Pt::new(-achse.y, achse.x) * (*tiefe * 0.5);
                let mut teil = crate::moebel::sanitaerstueck(
                    b,
                    ix,
                    art,
                    [breite.wert, *tiefe],
                    ort,
                    achse.y.atan2(achse.x).to_degrees(),
                )?;
                teil.size[2] = hoehe.wert;
                teil.offset = unten;
                let ziel = Ziel::Sanitaer(teil.id.clone());
                b.volumes.furniture.push(teil);
                crate::moebel::validate(&b.volumes.furniture, Some(b))?;
                Ok((ziel,format!("{art} · Mitte {:.2} / {:.2} m · Unterkante {unten:.2} m · Anschlüsse offen",ort.x,ort.y)))
            }
            (Self::Heizkoerper, Klasse::Front) => {
                let name = format!(
                    "Heizkörper {} · {:.0} × {:.0} mm",
                    e.kennung(),
                    breite.wert * 1000.,
                    hoehe.wert * 1000.
                );
                let (raum, nr, text) = crate::heizlast::scan_heizkoerper(
                    b, doc, [a, z], unten, hoehe.wert, e.kennung().to_string(), name,
                )?;
                Ok((Ziel::Heizkoerper { raum, nr }, text))
            }
            (Self::Treppe { rand, ueberdeckt }, Klasse::Treppe) => {
                let h = b
                    .house
                    .as_ref()
                    .filter(|h| ix + 1 < h.levels.len())
                    .ok_or("Das Zielgeschoss fehlt.")?;
                let nr = h.freie_nr(ix);
                let rises = k.abschnitte.len();
                let step = (h.z(ix + 1) - null) / rises as f64;
                for (i, t) in k.abschnitte.iter().enumerate() {
                    if (im_plan(b, e, t.von)?[2] - null - (i + 1) as f64 * step).abs() > 0.02 {
                        return Err("Stufenhöhen oder Podest weichen um mehr als 20 mm vom Geschosspaar ab. Antritt und Höhen prüfen.".into());
                    }
                }
                let podest = k.abschnitte.last().unwrap();
                let mut end = xy(im_plan(b, e, podest.von)?);
                if (end.x - a.x).abs() <= 0.005 {
                    end.x = a.x
                }
                if (end.y - a.y).abs() <= 0.005 {
                    end.y = a.y
                }
                let treppe = Stair {
                    lower: ix,
                    nr,
                    start: a,
                    end,
                    width: breite.wert,
                    rises,
                    covered: *ueberdeckt,
                    margin: *rand,
                    art: Default::default(),
                };
                let (neu, text) =
                    crate::treppe::auftrag::Auftrag::Setzen { treppe }.anwenden(b, doc)?;
                *b = neu;
                Ok((
                    Ziel::Treppe {
                        ebene: b.identity.part("storey", ix),
                        nr,
                    },
                    format!(
                        "{text} · oberes Podest {:.2} m auf der Zielplatte",
                        podest.laenge()
                    ),
                ))
            }
            _ => Err("Fachangaben passen nicht zum Messbefund.".into()),
        }
    }
}
