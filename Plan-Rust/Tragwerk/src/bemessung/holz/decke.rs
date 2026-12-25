//! Holzbalkendecken. Alle Balken einer Decke erhalten denselben Querschnitt.
//! Frequenz und Nachgiebigkeit hängen am FEM-Netz, deshalb rechnet jeder
//! Kandidat nach der Vorprüfung mit einem eigenen Kontrolllauf.
use super::{stab::Zustand, *};
use crate::{fem, holzdecke::suche as nachweis, system::hash};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const WEITERE: usize = 12;

struct Loesung {
    masse: [f64; 2],
    zustand: Zustand,
    lauf: fem::Lauf,
    decke: Urteil,
    kontakte: BTreeMap<String, Vec<[String; 3]>>,
    geprueft: usize,
}
type Ergebnis = Result<Loesung, (usize, usize, String)>;
thread_local! {
    /// Die Suche gilt für die ganze Decke. Der nächste Balken derselben Decke
    /// übernimmt das Ergebnis, solange Lauf und Eingaben gleich sind.
    static ZULETZT: RefCell<Option<(String, Rc<Ergebnis>)>> = const { RefCell::new(None) };
}

fn setzen(
    z: &mut Zustand,
    a: &Auftrag,
    staebe: &[String],
    masse: [f64; 2],
) -> R<BTreeMap<String, Vec<[String; 3]>>> {
    staebe
        .iter()
        .map(|id| Ok((id.clone(), z.setzen(a, id, masse)?)))
        .collect()
}
fn rechnen(a: &Auftrag, name: &str, masse: Vec<[f64; 2]>) -> Ergebnis {
    let f = a.stand;
    let s = &f.system;
    let fehlt = |nr: usize, e: String| (nr, 0, e);
    let v = f.holzdecke.as_ref();
    let v = v.ok_or_else(|| fehlt(23, "Deckenangaben fehlen.".into()))?;
    let staebe = v.staebe(name);
    for id in &staebe {
        let t = s.teile.iter().find(|t| t.id == *id);
        let t = t.ok_or_else(|| fehlt(23, format!("{id} · Stab fehlt.")))?;
        stab::bestand(a, t).map_err(|(nr, e)| fehlt(nr, format!("{id} · {e}")))?;
        if !f.holzbau[id].gleiche_art(&f.holzbau[&staebe[0]]) {
            return Err(fehlt(
                23,
                format!("{id} · Holzart oder Festigkeitsklasse weicht innerhalb der Decke ab. Balken getrennt zuordnen."),
            ));
        }
    }
    nachweis::urteil(name, v, &f.holzbau, s, a.run, a.netz, a.lauf)
        .map_err(|e| fehlt(23, format!("Decke {name} · {e}")))?;
    let mut z = Zustand::neu(a);
    let kontrolle = |z: &Zustand| -> R<(Urteil, fem::Lauf)> {
        let l = fem::rechnen(&z.m, false)?;
        let mut u = nachweis::urteil(
            name,
            &v.gezeichnet(name, &z.holz, a.run),
            &z.holz,
            &z.s,
            a.run,
            &z.m,
            &l,
        )
        .map_err(|e| format!("Decke {name} · {e}"))?;
        // Holzbau meldet ULS_ACC, die Brandprüfung am Stab entscheidet darüber.
        u.offen.retain(|x| !x.contains("ULS_ACC"));
        Ok((u, l))
    };
    let lauf = erster(masse, WEITERE, |m| {
        setzen(&mut z, a, &staebe, *m)?;
        // Die Schnittgrößen des bestätigten Laufs sortieren zu kleine
        // Querschnitte ohne neue FEM aus.
        for id in &staebe {
            let u = stab::pruefen(a, &z, id, a.lauf, false)?.0;
            if !u.traegt() {
                return Ok(u);
            }
        }
        let (mut u, l) = kontrolle(&z)?;
        for id in &staebe {
            if !u.traegt() {
                break;
            }
            u.dazu(stab::pruefen(a, &z, id, &l, true)?.0);
        }
        Ok(u)
    });
    let geprueft = lauf.geprueft;
    let (masse, _) = lauf.fund.ok_or_else(|| {
        let grund = &lauf.grund;
        (23, geprueft, format!("Kein Querschnitt der Lieferreihe genügt für die Decke {name}. Größter geprüfter Querschnitt · {grund}"))
    })?;
    let fehler = |e| (23, geprueft, e);
    let kontakte = setzen(&mut z, a, &staebe, masse).map_err(fehler)?;
    let (decke, lauf) = kontrolle(&z).map_err(fehler)?;
    Ok(Loesung {
        masse,
        zustand: z,
        lauf,
        decke,
        kontakte,
        geprueft,
    })
}

pub(super) fn suchen(a: &Auftrag, t: &Körper, name: &str) -> Vorschlag {
    let reihe = match stab::reihe(a, t) {
        Ok(r) => r,
        Err(e) => return Vorschlag::offen(t, 7, e),
    };
    let f = a.stand;
    // Die Lage gehört dazu, weil liegende Balken eine gedrehte Reihe haben.
    let schluessel = hash(&(
        a.run,
        name,
        &reihe.masse,
        &f.holzdecke,
        &f.holzbau,
        &f.holzbrand,
        &f.holzanschluss,
        &f.holzdetails,
    ));
    let bekannt = ZULETZT.with_borrow(|x| {
        x.as_ref()
            .filter(|x| x.0 == schluessel)
            .map(|x| x.1.clone())
    });
    let ergebnis = bekannt.unwrap_or_else(|| {
        let neu = Rc::new(rechnen(a, name, reihe.masse));
        ZULETZT.set(Some((schluessel, neu.clone())));
        neu
    });
    let mut quellen = stab::quellen(a, t, &reihe.quelle);
    quellen.push(format!("Deckennachweis {name} (Nr. 23) mit Kontrolllauf. Gleicher Querschnitt für alle Balken der Decke, Achsabstand unverändert"));
    let x = match ergebnis.as_ref() {
        Ok(x) => x,
        Err((nr, geprueft, grund)) => {
            return Vorschlag {
                geprueft: *geprueft,
                quellen,
                ..Vorschlag::offen(t, *nr, grund.clone())
            }
        }
    };
    match stab::pruefen(a, &x.zustand, &t.id, &x.lauf, true) {
        Ok((mut urteil, folgen)) => {
            urteil.dazu(x.decke.clone());
            stab::melden(
                a,
                t,
                &x.zustand,
                stab::Treffer {
                    masse: x.masse,
                    urteil,
                    folgen,
                    kontakte: x.kontakte.get(&t.id).cloned().unwrap_or_default(),
                    quellen,
                    geprueft: x.geprueft,
                },
            )
        }
        Err(e) => Vorschlag::offen(t, 7, e),
    }
}
