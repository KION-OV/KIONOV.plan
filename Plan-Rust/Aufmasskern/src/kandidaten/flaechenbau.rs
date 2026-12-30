//! Flächen nur innerhalb ihrer beobachteten Grenzen auswerten. Alle Achsen
//! liegen in lokalen Scan-Koordinaten, damit auch Landeskoordinaten funktionieren.
use super::*;

struct Feld<'a> {
    f: &'a Face,
    p: Vec<V>,
    mitte: V,
}

impl Feld<'_> {
    fn spannweite(&self, achse: V) -> (f64, f64) {
        self.p
            .iter()
            .map(|p| p.dot(&achse))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(x), b.max(x))
            })
    }
    fn breite(&self, achse: V) -> f64 {
        let (a, b) = self.spannweite(achse);
        b - a
    }
    fn mass(&self, wert: f64, herkunft: Herkunft) -> Mass {
        // Randlage zusätzlich mit dem mittleren Rasterabstand belasten.
        let [a, b] = self.f.size();
        Mass {
            wert,
            herkunft,
            unsicherheit: (2. * self.f.rms + (a * b / self.p.len() as f64).sqrt()).max(1e-6),
        }
    }
}
fn abs(s: &Suche, f: &Feld, von: V, bis: V) -> Abschnitt {
    Abschnitt {
        von: s.welt(von),
        bis: s.welt(bis),
        herkunft: Herkunft::Abgeleitet,
        punkte: f.p.len(),
    }
}

fn aufnehmen(s: &mut Suche, felder: &[&Feld], mut k: Kandidat) {
    for f in felder {
        k.punkte.extend(&f.f.rows);
        k.rms = k.rms.max(f.f.rms);
    }
    k.punkte.sort_unstable();
    k.punkte.dedup();
    if k.pruefe().is_ok() {
        s.befund.kandidaten.push(k);
    }
}

fn kandidat(
    klasse: Klasse,
    richtung: V,
    breite: Mass,
    tiefe: Mass,
    abschnitte: Vec<Abschnitt>,
    hinweis: &str,
) -> Kandidat {
    Kandidat {
        klasse,
        richtung: richtung.into(),
        querschnitt: Querschnitt::Rechteck { breite, tiefe },
        abschnitte,
        boden: None,
        decke: None,
        rms: 0.,
        punkte: vec![],
        alternativen: vec![],
        hinweise: vec![hinweis.into()],
    }
}

fn front(s: &mut Suche, f: &Feld) {
    let achse = V::z().cross(&V::from(f.f.normal)).normalize();
    let (a, b) = f.spannweite(achse);
    let (unten, oben) = f.spannweite(V::z());
    if !(0.25..=3.).contains(&(b - a)) || !(0.15..=1.5).contains(&(oben - unten)) {
        return;
    }
    let mut m = f.mitte;
    m.z = (unten + oben) * 0.5;
    let ort = |x: f64| m + achse * (x - m.dot(&achse));
    let mut k=kandidat(Klasse::Front,achse,f.mass(b-a,Herkunft::Gemessen),f.mass(oben-unten,Herkunft::Gemessen),
        vec![abs(s,f,ort(a),ort(b))],"Nur die Front ist erfasst. Auch ein Möbel ist möglich. Nutzung, Rückseite und Tiefe vor Ort prüfen.");
    k.alternativen = vec![Klasse::Heizkoerper, Klasse::Sanitaer];
    aufnehmen(s, &[f], k);
}

// Eine einzelne Schräge belegt keinen First. Zwei gegenläufige Flächen
// müssen sich an der oberen Kante über die gemeinsame Breite treffen.
fn dach(s: &mut Suche, a: &Feld, b: &Feld) -> bool {
    let normal = |f: &Feld| V::from(f.f.normal) * f.f.normal[2].signum();
    let (n, m) = (normal(a), normal(b));
    let quer = V::z().cross(&n).normalize();
    // Bei nach oben gerichteter Normale zeigt die horizontale Projektion talwärts.
    let lauf = V::z().cross(&quer);
    if m.dot(&lauf) <= 0. || m.dot(&quer).abs() > 0.01 {
        return false;
    }
    let (x0, x1) = a.spannweite(quer);
    let (y0, y1) = b.spannweite(quer);
    let (lo, hi) = (x0.max(y0), x1.min(y1));
    if hi - lo < 1. || (x0 - y0).abs().max((x1 - y1).abs()) > 0.10 {
        return false;
    }
    let ort = |f: &Feld, n: V, x: f64| {
        let p = quer * ((lo + hi) * 0.5) + lauf * x;
        p + V::z() * (n.dot(&(f.mitte - p)) / n.z)
    };
    let (u, v) = a.spannweite(lauf);
    let (w, t) = b.spannweite(lauf);
    let (links, rechts) = (ort(a, n, u), ort(b, m, t));
    let (p, q) = (ort(a, n, v), ort(b, m, w));
    if (p - q).norm() > 0.08 || v - u < 0.6 || t - w < 0.6 {
        return false;
    }
    let first = (p + q) * 0.5;
    let h = first.z - links.z;
    if h < 0.1 || first.z - rechts.z < 0.1 {
        return false;
    }
    let mut breite = a.mass(hi - lo, Herkunft::Abgeleitet);
    breite.unsicherheit = breite
        .unsicherheit
        .max(b.mass(hi - lo, Herkunft::Abgeleitet).unsicherheit);
    let mut hoehe = a.mass(h, Herkunft::Abgeleitet);
    hoehe.unsicherheit = breite.unsicherheit + (p - q).norm() * 0.5;
    let k=kandidat(Klasse::Dach,lauf,breite,hoehe,vec![abs(s,a,links,first),abs(s,b,first,rechts)],
        "Traufen an den beobachteten Rändern, First aus den oberen Kanten. Dachabschluss und Überstände prüfen.");
    aufnehmen(s, &[a, b], k);
    true
}

fn treppe(s: &mut Suche, eben: &[&Feld], i: usize, j: usize) -> Option<usize> {
    let a = eben[i];
    let b = eben[j];
    let d = b.mitte - a.mitte;
    let lauf = V::new(d.x, d.y, 0.);
    let auf = lauf.norm();
    if !(0.10..=0.235).contains(&d.z) || !(0.18..=0.43).contains(&auf) {
        return None;
    }
    let lauf = lauf / auf;
    let quer = V::z().cross(&lauf);
    let breite = a.breite(quer);
    if !(0.4..=4.).contains(&breite) || (a.breite(lauf) - auf).abs() > 0.045 {
        return None;
    }
    let mut folge = vec![a];
    let start = a.mitte - lauf * (auf * 0.5);
    let mut achse = vec![];
    let mut von = start;
    for (idx, &f) in eben.iter().enumerate().skip(j) {
        let n = folge.len() as f64;
        let soll = start + lauf * (n * auf) + V::z() * (n * d.z);
        let (x, y) = f.spannweite(lauf);
        if (f.mitte.z - soll.z).abs() > 0.025
            || (soll.dot(&lauf) - x).abs() > 0.045
            || (f.mitte - a.mitte).dot(&quer).abs() > 0.06
            || (f.breite(quer) - breite).abs() > 0.09
        {
            continue;
        }
        let mut bis = soll;
        bis.z = f.mitte.z;
        achse.push(abs(s, folge.last()?, von, bis));
        folge.push(f);
        if y - x >= 0.6 && n >= 3. {
            achse.push(abs(s, f, bis, bis + lauf * (y - x)));
            let mut k=kandidat(Klasse::Treppe,lauf,a.mass(breite,Herkunft::Gemessen),a.mass(auf,Herkunft::Abgeleitet),achse,
                "Gerader Lauf mit oberem Podest. Erste Steigung, Geschosse und Öffnung am Modell prüfen.");
            k.hinweise.push(format!(
                "{} Steigungen · Podest {:.0} mm",
                folge.len(),
                (y - x) * 1000.
            ));
            aufnehmen(s, &folge, k);
            return Some(idx);
        }
        if (y - x - auf).abs() > 0.045 {
            return None;
        }
        von = bis;
    }
    None
}

pub(super) fn suche(s: &mut Suche, faces: &[Face], index: &HashMap<u64, usize>) -> Result<()> {
    let mut felder = vec![];
    for f in faces {
        (s.check)()?;
        if f.occupied() < 0.45 {
            continue;
        }
        let p = f.rows.iter().map(|row| s.p[index[row]]).collect::<Vec<_>>();
        let mitte = p.iter().copied().sum::<V>() / p.len() as f64;
        felder.push(Feld { f, p, mitte });
    }
    let mut eben = vec![];
    let mut schraeg = vec![];
    for f in &felder {
        let winkel = f.f.slope();
        if winkel <= 2. {
            eben.push(f)
        } else if (8.0..=72.).contains(&winkel) {
            schraeg.push(f)
        } else if winkel >= 88. {
            front(s, f)
        }
    }
    let mut verwendet = BTreeSet::new();
    for (i, &a) in schraeg.iter().enumerate() {
        (s.check)()?;
        for (j, &b) in schraeg.iter().enumerate().skip(i + 1) {
            if !verwendet.contains(&i) && !verwendet.contains(&j) && dach(s, a, b) {
                verwendet.extend([i, j]);
                break;
            }
        }
        if !verwendet.contains(&i) {
            s.offen(
                a.mitte,
                "Schräge ohne passende Gegenfläche. First und Traufen nachmessen.",
            )
        }
    }
    eben.sort_by(|a, b| a.mitte.z.total_cmp(&b.mitte.z));
    let mut i = 0;
    while i < eben.len() {
        (s.check)()?;
        if let Some(ende) = (i + 1..eben.len()).find_map(|j| treppe(s, &eben, i, j)) {
            i = ende;
        }
        i += 1;
    }
    Ok(())
}
pub(super) fn pruefe(k: &Kandidat) -> Result<()> {
    let a = &k.abschnitte;
    let falsch = || Err("Lauf, Dach oder Front passen nicht zu den Messabschnitten.".into());
    match k.klasse {
        Klasse::Stuetze | Klasse::Unterzug | Klasse::Leitung => return Ok(()),
        Klasse::Heizkoerper | Klasse::Sanitaer => return falsch(), // nur nach fachlicher Zuordnung
        _ => (),
    }
    let Querschnitt::Rechteck { breite, tiefe } = k.querschnitt else {
        return falsch();
    };
    let r = V::from(k.richtung);
    if r.z.abs() > 1e-6
        || a.iter().any(|t| {
            let d = V::from(t.bis) - V::from(t.von);
            t.herkunft != Herkunft::Abgeleitet
                || d.dot(&r) <= 0.
                || d.dot(&V::z().cross(&r)).abs() > 1e-5
        })
    {
        return falsch();
    }
    match k.klasse {
        Klasse::Front
            if a.len() == 1
                && (a[0].laenge() - breite.wert).abs() < 1e-5
                && (a[0].von[2] - a[0].bis[2]).abs() < 1e-5 =>
        {
            Ok(())
        }
        Klasse::Dach
            if a.len() == 2
                && (a[0].bis[2] - a[0].von[2] - tiefe.wert).abs() < 1e-5
                && a[1].bis[2] < a[1].von[2] =>
        {
            Ok(())
        }
        Klasse::Treppe
            if (4..=48).contains(&a.len())
                && a.last().is_some_and(|p| {
                    p.laenge() >= 0.5999 && (p.bis[2] - p.von[2]).abs() < 1e-6
                })
                && a[..a.len() - 1].iter().all(|p| {
                    let d = V::from(p.bis) - V::from(p.von);
                    (0.07..=0.27).contains(&d.z) && (d.dot(&r) - tiefe.wert).abs() < 1e-5
                }) =>
        {
            Ok(())
        }
        _ => falsch(),
    }
}
