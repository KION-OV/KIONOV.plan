//! STR-09 · Lastabtrag vor, während und nach einem Umbau.
//! Bericht: Plan-Rust/Test/STR-09/Umbauzustaende.md
//!
//! Alle drei Zustände laufen durch denselben Überschlag. Während des Umbaus
//! steht nur, was bleibt, dazu die Abfangungen. Neue Bauteile tragen erst
//! danach. Das Gleichgewicht allein zeigt keine fehlende Abfangung, weil die
//! Decke rechnerisch weiter spannt. Deshalb wird jede Strecke gesucht, auf der
//! ein Auflager entfällt und nichts dafür steht.
use crate::{
    plan::{Bauteil, Plan, Pt},
    ueberschlag::{self, abstand, innen, Decke, Ergebnis, Speicher, Stoff, Vorgaben},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::AtomicBool,
};

type P2 = [f64; 2];

/// So weit neben der Wandachse sucht das Programm eine Abfangung, in m. Das ist
/// eine eigene Suchgrenze und keine Fachregel.
pub const SUCHWEITE: f64 = 1.0;
/// Abstand der vorgeschlagenen Abfangung von der Wandachse in m. Startannahme
/// für den Arbeitsraum.
pub const VORSCHLAG: f64 = 0.60;
/// Kürzere Strecken in m liegen zwischen zwei Balken.
const KURZ: f64 = 0.3;
/// Ab dieser Last in kN/m gilt ein Bauteil als Auflager.
const TRAEGT: f64 = 0.5;
const SCHRITT: f64 = 0.1;
const NAH: f64 = 0.35;
const ABFANGUNG: &str = "abfangung/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zustand {
    Vorher,
    Waehrend,
    Nachher,
}
/// Zeitlich begrenzte Unterstützung. Sie zählt nur während des Umbaus.
#[derive(Clone, Debug, PartialEq)]
pub struct Abfangung {
    pub kennung: String,
    pub eigengewicht_kn_m: Option<f64>,
    pub geschoss: usize,
    pub linie: [P2; 2],
}
pub struct Umbau<'a> {
    pub vorher: (&'a Plan, &'a Vorgaben),
    pub nachher: (&'a Plan, &'a Vorgaben),
    /// Was von einer veränderten Bestandswand stehen bleibt. Eine leere Liste
    /// heißt vollständiger Abbruch, ein fehlender Eintrag unverändert.
    pub reste: BTreeMap<String, Vec<[P2; 2]>>,
    pub abfangungen: Vec<Abfangung>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Wand,
    Traeger,
    Stuetze,
}
/// Strecke, auf der während des Umbaus ein Auflager fehlt.
#[derive(Clone, Debug, PartialEq)]
pub struct Luecke {
    /// Kennung des Bestandsbauteils, das entfällt.
    pub token: String,
    pub art: Art,
    pub geschoss: usize,
    /// Decke oder Dach darüber.
    pub decke: Option<String>,
    pub linie: [P2; 2],
    pub laenge: f64,
    /// G und Q in kN, die dort vorher auflagen. `None` ohne Rechnung.
    pub last: Option<P2>,
    /// Auf einer Seite steht bereits eine Abfangung.
    pub einseitig: bool,
    /// Achsen, an denen eine Abfangung die Lücke schließt.
    pub vorschlag: Vec<[P2; 2]>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Abfanglast {
    pub kennung: String,
    pub laenge: f64,
    /// G und Q in kN. `None` ohne Rechnung.
    pub kraft: Option<P2>,
    /// Länge ohne tragendes Bauteil im Geschoss darunter in m.
    pub ohne_auflager: f64,
}
#[derive(Clone, Debug)]
pub struct Stand {
    pub zustand: Zustand,
    pub ergebnis: Ergebnis,
    /// Größte Auslastung aus Holz und Stahl. Stahlbeton aus dem Bestand zählt
    /// nicht mit, weil seine Bewehrung unbekannt ist.
    pub auslastung: Option<f64>,
    /// Größte Spannweite der betroffenen Decken in m.
    pub spannweite: f64,
}
#[derive(Clone, Debug)]
pub struct Vergleich {
    pub staende: [Stand; 3],
    pub luecken: Vec<Luecke>,
    pub abfangungen: Vec<Abfanglast>,
    /// Kennungen der Bestandsdecken aus Stahlbeton.
    pub bestandsbeton: Vec<String>,
    /// Geschosse, in denen sich das Tragwerk ändert.
    pub geschosse: BTreeSet<usize>,
    pub unguenstig: Zustand,
    pub eingriffe: Vec<String>,
}

/// Kennung ohne die Nummer des Wandstücks.
pub fn stamm(token: &str) -> &str {
    token.split_once('#').map_or(token, |t| t.0)
}
/// Kennung der Abfangung, wenn das Auflager eine ist.
pub fn abfangung(token: &str) -> Option<&str> {
    token.strip_prefix(ABFANGUNG)
}
/// Auflagerkräfte einer Decke je Bauteil, G und Q in kN.
pub fn auflagerkraefte(d: &Decke) -> BTreeMap<String, P2> {
    let mut aus: BTreeMap<String, P2> = BTreeMap::new();
    for k in &d.kraefte {
        let ziel = aus.entry(k.token.clone()).or_default();
        *ziel = [ziel[0] + k.kraft[0], ziel[1] + k.kraft[1]];
    }
    aus
}

/// Rechnet alle drei Zustände. Ohne Speicher bleibt es bei Auflagern und
/// Spannweiten. `Ok(None)` heißt abgebrochen oder ohne Eingriff ins Tragwerk.
pub fn vergleichen(u: &Umbau, speicher: Option<&Speicher>, stop: &AtomicBool) -> Result<Option<Vergleich>, String> {
    mit_durchbruechen(u, speicher, stop, &BTreeSet::new())
}

pub fn mit_durchbruechen(
    u: &Umbau,
    speicher: Option<&Speicher>,
    stop: &AtomicBool,
    durchbrueche: &BTreeSet<usize>,
) -> Result<Option<Vergleich>, String> {
    let (mut plan, mut v) = (u.vorher.0.clone(), u.vorher.1.clone());
    // Vorher und während sind gleich geteilt, damit jede Strecke für sich zählt.
    let mut fort = zerlegen(&mut plan, &mut v, &u.reste);
    fort.extend(entfallene_staebe(&plan, u.nachher.0));
    let neu = neue_staebe(&plan, u.nachher.0);
    let (mut bau, mut vb) = (plan.clone(), v.clone());
    let mut eingriffe = vec![];
    let mut betroffen = durchbrueche.clone();
    for decke in &mut bau.teile {
        let Some(i) = u.nachher.0.index(&decke.token) else { continue };
        let ziel = &u.nachher.0.teile[i];
        let alt = &decke.fach.aussparungen;
        let neue = &ziel.fach.aussparungen;
        if alt == neue || !matches!(decke.art.as_str(), "Decke" | "Dach") {
            continue;
        }
        let g = if decke.art == "Dach" { decke.geschoss } else { decke.geschoss.saturating_sub(1) };
        betroffen.insert(g);
        if decke.fach.kontur == ziel.fach.kontur && alt.iter().all(|ring| neue.contains(ring)) {
            eingriffe.push(format!("{} · {} neue Deckenausschnitte im Bauzustand angesetzt. Wechsel, Randbewehrung, Deckenscheibe und temporäre Sicherung prüfen.",decke.token,neue.len()-alt.len()));
            decke.fach.aussparungen.clone_from(neue);
        } else {
            eingriffe.push(format!("{} · Kontur, Lage oder Schließung eines Deckenausschnitts geändert. Im Bauzustand ist nur der Bestand berücksichtigt. Zwischengeometrie separat rechnen.",decke.token));
        }
    }
    if fort.is_empty() && neu.is_empty() && u.abfangungen.is_empty() && betroffen.is_empty() {
        return Ok(None);
    }
    bau.teile.retain(|t| !fort.iter().any(|f| f.token == t.token));
    for a in &u.abfangungen {
        abfangen(&mut bau, &mut vb, a)?;
    }
    let lauf = |p: &Plan, v: &Vorgaben| match speicher {
        Some(s) => ueberschlag::rechnen(p, v, s, stop),
        None => ueberschlag::erkennen(p, v, stop),
    };
    let Some(vorher) = lauf(&plan, &v)? else { return Ok(None) };
    let Some(waehrend) = lauf(&bau, &vb)? else { return Ok(None) };
    let Some(nachher) = lauf(u.nachher.0, u.nachher.1)? else { return Ok(None) };

    let geschosse: BTreeSet<usize> = fort
        .iter()
        .filter(|f| f.art != "Wand" || v.tragend.contains(&f.token))
        .map(|f| f.geschoss)
        .chain(neu)
        .chain(betroffen)
        .chain(u.abfangungen.iter().map(|a| a.geschoss))
        .collect();
    let bestand: BTreeSet<&str> = plan.teile.iter().map(|t| t.token.as_str()).collect();
    let luecken: Vec<Luecke> = fort
        .iter()
        .filter(|f| f.art != "Wand" || v.tragend.contains(&f.token))
        .filter_map(|f| Some((f, bisher(f, &plan, &v, &vorher, speicher.is_some())?)))
        .flat_map(|(f, last)| suchen(f, last, &bau, &vb, &u.abfangungen))
        .collect();
    let abfangungen = u
        .abfangungen
        .iter()
        .map(|a| {
            let token = format!("{ABFANGUNG}{}", a.kennung);
            let w = waehrend.waende.iter().find(|w| w.token == token);
            Abfanglast {
                kennung: a.kennung.clone(),
                laenge: lang(&a.linie),
                kraft: w
                    .filter(|_| speicher.is_some())
                    .map(|w| w.fuss.map(|f| f * w.laenge)),
                ohne_auflager: w.map_or(0., |w| w.ohne_auflager),
            }
        })
        .collect();
    let bestandsbeton = vorher
        .decken
        .iter()
        .filter(|d| !d.holz)
        .map(|d| d.token.clone())
        .collect();
    let stand = |zustand: Zustand, ergebnis: Ergebnis| Stand {
        zustand,
        auslastung: auslastung(&ergebnis, &bestand),
        spannweite: ergebnis
            .decken
            .iter()
            .filter(|d| geschosse.contains(&d.geschoss))
            .flat_map(|d| &d.felder)
            .map(|f| f.spannweite)
            .fold(0., f64::max),
        ergebnis,
    };
    let staende = [
        stand(Zustand::Vorher, vorher),
        stand(Zustand::Waehrend, waehrend),
        stand(Zustand::Nachher, nachher),
    ];
    let unguenstig = unguenstigster(&staende, !luecken.is_empty());
    Ok(Some(Vergleich { staende, luecken, abfangungen, bestandsbeton, geschosse, unguenstig, eingriffe }))
}

/// Fehlende Auflager zuerst, dann die Auslastung, dann die Spannweite. Bei
/// Gleichstand gilt der Bauzustand.
fn unguenstigster(s: &[Stand; 3], luecke: bool) -> Zustand {
    let lose = |s: &Stand| {
        s.ergebnis.decken.iter().map(|d| d.lose.len()).sum::<usize>() + s.ergebnis.traeger_offen.len()
    };
    let rang = |s: &Stand| {
        let bau = s.zustand == Zustand::Waehrend;
        // Werte in Hundertsteln, damit Rundung keinen Zustand bevorzugt.
        let zahl = |x: f64| (x * 100.).round().clamp(0., 1e9) as u64;
        (
            bau && luecke,
            lose(s),
            zahl(s.auslastung.unwrap_or_default()),
            zahl(s.spannweite),
            bau,
        )
    };
    s.iter().max_by_key(|s| rang(s)).map_or(Zustand::Waehrend, |s| s.zustand)
}
fn auslastung(e: &Ergebnis, bestand: &BTreeSet<&str>) -> Option<f64> {
    let holz = e.decken.iter().filter_map(|d| d.holzlage.as_ref());
    let holz = holz.chain(&e.daecher).filter_map(|h| h.auslastung());
    let beton = e
        .decken
        .iter()
        .filter(|d| !bestand.contains(d.token.as_str()))
        .filter_map(|d| Some(d.bemessung.as_ref()?.auslastung));
    let staebe = e
        .staebe
        .iter()
        .filter(|s| s.stoff != Some(Stoff::Beton) || !bestand.contains(s.token.as_str()))
        .filter_map(|s| s.auslastung);
    holz.chain(beton).chain(staebe).max_by(f64::total_cmp)
}

fn lang(s: &[P2; 2]) -> f64 {
    (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1])
}
fn linie(t: &Bauteil) -> [P2; 2] {
    [[t.a.x, t.a.y], [t.b.x, t.b.y]]
}
fn auf(s: &[P2; 2], t: f64) -> P2 {
    [0, 1].map(|i| s[0][i] + t * (s[1][i] - s[0][i]))
}

/// Teilt veränderte Wände in bleibende und entfallende Stücke. Zurück kommen
/// die entfallenden.
fn zerlegen(p: &mut Plan, v: &mut Vorgaben, reste: &BTreeMap<String, Vec<[P2; 2]>>) -> Vec<Bauteil> {
    let mut fort = vec![];
    for (token, reste) in reste {
        let Some(i) = p.index(token).filter(|&i| p.teile[i].art == "Wand") else {
            continue;
        };
        let alt = p.teile.remove(i);
        let (achse, l) = (linie(&alt), alt.laenge());
        let t = |q: P2| {
            let d = [achse[1][0] - achse[0][0], achse[1][1] - achse[0][1]];
            let wert = (q[0] - achse[0][0]) * d[0] + (q[1] - achse[0][1]) * d[1];
            (wert / (l * l).max(1e-9)).clamp(0., 1.)
        };
        let mut bleibt: Vec<P2> = reste
            .iter()
            .map(|r| [t(r[0]), t(r[1])])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        bleibt.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut stuecke: Vec<(P2, bool)> = vec![];
        let mut ab = 0.;
        for [a, b] in bleibt {
            if a > ab {
                stuecke.push(([ab, a], false));
            }
            if b > ab {
                stuecke.push(([a.max(ab), b], true));
                ab = b;
            }
        }
        stuecke.push(([ab, 1.], false));
        stuecke.retain(|([a, b], _)| (b - a) * l > 0.01);
        let (tragend, gewicht) = (v.tragend.remove(token), v.wandgewicht.remove(token));
        for (n, ([a, b], bleibt)) in stuecke.into_iter().enumerate() {
            let mut s = alt.clone();
            s.token = format!("{token}#{}", n + 1);
            let ende = |t: f64| {
                let [x, y] = auf(&achse, t);
                Pt { x, y }
            };
            (s.a, s.b) = (ende(a), ende(b));
            if let Some([von, bis]) = alt.fach.linie {
                let bei = |t: f64| std::array::from_fn(|i| von[i] + t * (bis[i] - von[i]));
                s.fach.linie = Some([bei(a), bei(b)]);
            }
            if tragend {
                v.tragend.insert(s.token.clone());
            }
            if let Some(g) = gewicht {
                v.wandgewicht.insert(s.token.clone(), g);
            }
            if !bleibt {
                fort.push(s.clone());
            }
            p.teile.push(s);
        }
    }
    fort
}
fn ist_stab(t: &&Bauteil) -> bool {
    matches!(t.art.as_str(), "Träger" | "Stütze")
}
fn gleich(a: &Bauteil, b: &Bauteil) -> bool {
    let nah = |a: f64, b: f64| (a - b).abs() < 1e-3;
    let (s, t) = (linie(a), linie(b));
    a.geschoss == b.geschoss
        && a.fach.material == b.fach.material
        && nah(a.dicke, b.dicke)
        && nah(a.hoehe, b.hoehe)
        && (0..2).all(|i| (0..2).all(|k| nah(s[i][k], t[i][k])))
}
/// Träger und Stützen des Bestands, die später fehlen oder anders sind.
fn entfallene_staebe(vorher: &Plan, nachher: &Plan) -> Vec<Bauteil> {
    vorher
        .teile
        .iter()
        .filter(ist_stab)
        .filter(|t| nachher.index(&t.token).is_none_or(|i| !gleich(t, &nachher.teile[i])))
        .cloned()
        .collect()
}
/// Geschosse mit Trägern und Stützen, die erst der Umbau bringt.
fn neue_staebe(vorher: &Plan, nachher: &Plan) -> Vec<usize> {
    nachher
        .teile
        .iter()
        .filter(ist_stab)
        .filter(|t| vorher.index(&t.token).is_none())
        .map(|t| t.geschoss)
        .collect()
}
fn abfangen(p: &mut Plan, v: &mut Vorgaben, a: &Abfangung) -> Result<(), String> {
    let token = format!("{ABFANGUNG}{}", a.kennung);
    let ende = |q: P2| Pt { x: q[0], y: q[1] };
    v.tragend.insert(token.clone());
    let hoehe = p.geschosse.get(a.geschoss).ok_or("Geschoss der Abfangung fehlt.")?.licht;
    // Das Wandmodell multipliziert die Flächenlast mit der lichten Höhe.
    let g = match a.eigengewicht_kn_m {
        None => 0.,
        Some(g) if g.is_finite() && g > 0. && hoehe.is_finite() && hoehe > 0. && (g / hoehe).is_finite() => g / hoehe,
        _ => return Err(format!("{} · Eigengewicht oder lichte Höhe ungültig.", a.kennung)),
    };
    v.wandgewicht.insert(token.clone(), g);
    p.teile.push(Bauteil {
        token,
        fach: Default::default(),
        art: "Wand".into(),
        geschoss: a.geschoss,
        a: ende(a.linie[0]),
        b: ende(a.linie[1]),
        dicke: 0.1,
        hoehe,
        bezug: None,
    });
    Ok(())
}

/// Decke oder Dach über einem Geschoss.
fn darueber(p: &Plan, geschoss: usize) -> Option<&Bauteil> {
    match p.geschosse.get(geschoss + 1) {
        Some(g) => p.teile.iter().find(|t| t.token == g.platte),
        None => p.teile.iter().find(|t| t.art == "Dach"),
    }
}
/// Last, die bisher auf dem Bauteil lag. Außen `None` heißt, es trägt nichts.
/// Innen `None` heißt, dass die Größe unbekannt ist.
fn bisher(f: &Bauteil, p: &Plan, v: &Vorgaben, e: &Ergebnis, gerechnet: bool) -> Option<Option<P2>> {
    let unter_dach = v.daecher.iter().any(|d| d.ebene == f.geschoss);
    if !gerechnet {
        let lager = |d: &Decke| d.felder.iter().any(|x| x.lager.contains(&f.token));
        let oben = p.teile.iter().any(|t| {
            t.art == "Wand"
                && t.geschoss == f.geschoss + 1
                && v.tragend.contains(&t.token)
                && [0.25, 0.5, 0.75].iter().any(|&k| abstand(auf(&linie(f), k), &linie(t)) <= NAH)
        });
        let traegt = f.art == "Stütze" || unter_dach || oben || e.decken.iter().any(lager);
        return traegt.then_some(None);
    }
    let last = if f.art == "Wand" {
        let w = e.waende.iter().find(|w| w.token == f.token)?;
        let eigen = v.wandgewicht.get(&f.token).copied().unwrap_or_default() * f.hoehe;
        [(w.fuss[0] - eigen) * w.laenge, w.fuss[1] * w.laenge]
    } else {
        e.decken
            .iter()
            .flat_map(|d| &d.kraefte)
            .filter(|k| k.token == f.token)
            .fold([0.; 2], |s, k| [s[0] + k.kraft[0], s[1] + k.kraft[1]])
    };
    if last[0] + last[1] >= TRAEGT * f.laenge().max(1.) {
        return Some(Some(last));
    }
    // Ohne Ergebnis der Decke oder mit Dachlast auf einer Pfette fehlt die Zahl.
    let ungeloest = e
        .decken
        .iter()
        .any(|d| d.geschoss == f.geschoss && (d.offen.is_some() || !d.lose.is_empty()));
    (ungeloest || (f.art != "Wand" && unter_dach)).then_some(None)
}

/// Sucht auf einem entfallenden Bauteil die Strecken ohne Ersatz.
fn suchen(f: &Bauteil, last: Option<P2>, bau: &Plan, v: &Vorgaben, ab: &[Abfangung]) -> Vec<Luecke> {
    let decke = darueber(bau, f.geschoss);
    let art = match f.art.as_str() {
        "Wand" => Art::Wand,
        "Träger" => Art::Traeger,
        _ => Art::Stuetze,
    };
    let luecke = |linie: [P2; 2], laenge, last, einseitig, vorschlag| Luecke {
        token: stamm(&f.token).into(),
        art,
        geschoss: f.geschoss,
        decke: decke.map(|d| d.token.clone()),
        linie,
        laenge,
        last,
        einseitig,
        vorschlag,
    };
    let hier: Vec<&Abfangung> = ab.iter().filter(|a| a.geschoss == f.geschoss).collect();
    let achse = linie(f);
    let l = lang(&achse);
    if art == Art::Stuetze || l < SCHRITT {
        let q = achse[0];
        if hier.iter().any(|a| abstand(q, &a.linie) <= SUCHWEITE) {
            return vec![];
        }
        // Zwei kurze Joche beiderseits der Stütze, quer zur x-Achse.
        let joch = |x: f64| [[q[0] + x, q[1] - 0.5], [q[0] + x, q[1] + 0.5]];
        let vorschlag = vec![joch(-VORSCHLAG), joch(VORSCHLAG)];
        return vec![luecke(achse, 0., last, false, vorschlag)];
    }
    let d = [(achse[1][0] - achse[0][0]) / l, (achse[1][1] - achse[0][1]) / l];
    let quer = [-d[1], d[0]];
    let versetzt = |q: P2, s: f64| [q[0] + s * quer[0], q[1] + s * quer[1]];
    let ist_decke = |q: P2| {
        let ring = |r: &[[f64; 3]]| r.iter().map(|q| [q[0], q[1]]).collect::<Vec<P2>>();
        decke.is_some_and(|t| {
            innen(&ring(&t.fach.kontur), q) && !t.fach.aussparungen.iter().any(|r| innen(&ring(r), q))
        })
    };
    let ersatz = |q: P2| {
        bau.teile.iter().filter(|t| t.geschoss == f.geschoss).any(|t| match t.art.as_str() {
            // Der Rest derselben Wand trägt nur bis zu seinem Ende.
            "Wand" => {
                v.tragend.contains(&t.token)
                    && abfangung(&t.token).is_none()
                    && stamm(&t.token) != stamm(&f.token)
                    && abstand(q, &linie(t)) <= (t.dicke + f.dicke) / 2. + 0.02
            }
            "Träger" | "Stütze" => abstand(q, &linie(t)) <= NAH,
            _ => false,
        })
    };
    let steht = |q: P2| {
        let mut seiten = [false; 2];
        for a in &hier {
            let [von, bis] = a.linie;
            let r = [bis[0] - von[0], bis[1] - von[1]];
            let det = r[0] * quer[1] - r[1] * quer[0];
            if det.abs() < 1e-6 {
                continue;
            }
            // Schnitt der Querlinie durch q mit der Abfangung.
            let w = [q[0] - von[0], q[1] - von[1]];
            let t = (w[0] * quer[1] - w[1] * quer[0]) / det;
            let s = (w[0] * r[1] - w[1] * r[0]) / det;
            let rand = KURZ / lang(&a.linie).max(1e-6);
            if (-rand..=1. + rand).contains(&t) && s.abs() <= SUCHWEITE + 1e-6 {
                seiten[0] |= s >= -SCHRITT;
                seiten[1] |= s <= SCHRITT;
            }
        }
        seiten
    };
    let n = (l / SCHRITT).round().clamp(1., 5000.) as usize;
    // Je Schritt die Seiten, auf denen eine Abfangung fehlt.
    let fehlt = |k: usize| {
        let q = auf(&achse, (k as f64 + 0.5) / n as f64);
        if ersatz(q) {
            return ([false; 2], false);
        }
        let steht = steht(q);
        let rand = f.dicke / 2. + 0.25;
        let feld = [ist_decke(versetzt(q, rand)), ist_decke(versetzt(q, -rand))];
        if feld == [false; 2] {
            // Ohne erkannte Decke, etwa unter einem Dach, genügt eine Seite.
            let ohne = steht == [false; 2];
            return ([ohne; 2], false);
        }
        let fehlt = [feld[0] && !steht[0], feld[1] && !steht[1]];
        (fehlt, (0..2).any(|i| feld[i] && steht[i]))
    };
    let mut aus = vec![];
    let mut k = 0;
    while k < n {
        let art = fehlt(k);
        let von = k;
        while k < n && fehlt(k) == art {
            k += 1;
        }
        let laenge = (k - von) as f64 / n as f64 * l;
        if art.0 == [false; 2] || laenge < KURZ.min(l) - 1e-9 {
            continue;
        }
        let strecke = [von, k].map(|k| auf(&achse, k as f64 / n as f64));
        let vorschlag = [(art.0[0], VORSCHLAG), (art.0[1], -VORSCHLAG)]
            .into_iter()
            .filter(|s| s.0)
            .map(|(_, s)| strecke.map(|q| versetzt(q, s)))
            .collect();
        let anteil = last.map(|f| f.map(|x| x * laenge / l));
        aus.push(luecke(strecke, laenge, anteil, art.1, vorschlag));
    }
    aus
}

#[cfg(test)]
mod tests;
