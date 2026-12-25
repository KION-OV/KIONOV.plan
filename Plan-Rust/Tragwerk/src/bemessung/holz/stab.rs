//! Balken, Sparren, Pfetten und Stützen. Der Querschnitt gilt nur, wenn auch
//! Brand, Anschlüsse und Details am selben Stab eine Lösung haben.
use super::*;
use crate::{
    fem::{Lauf, Netz},
    holzanschluss, holzbau, holzbrand, holzdetails,
    system::System,
};

/// Zusätzliche Versuche, wenn ein tragender Querschnitt offene Punkte hat.
const WEITERE: usize = 12;

/// Arbeitskopie für Kandidaten. Modell und Fachstand bleiben unverändert.
pub(super) struct Zustand {
    pub s: System,
    pub m: Netz,
    pub holz: holzbau::Liste,
}
impl Zustand {
    pub fn neu(a: &Auftrag) -> Self {
        Self {
            s: a.stand.system.clone(),
            m: a.netz.clone(),
            holz: a.stand.holzbau.clone(),
        }
    }
    /// Setzt Breite und Höhe in mm. Liefert die verkleinerten Kontaktflächen.
    pub fn setzen(&mut self, a: &Auftrag, id: &str, masse: [f64; 2]) -> R<Vec<[String; 3]>> {
        let t = self.s.teile.iter_mut().find(|t| t.id == id);
        let t = t.ok_or("Stab fehlt.")?;
        [t.b, t.h] = masse.map(|x| x / 1000.);
        if self.m.querschnitte.contains_key(id) {
            self.m.querschnitte.insert(id.into(), t.stabwerte()?);
        }
        for r in self.m.staebe.iter_mut().filter(|r| r.4 == id) {
            (r.2, r.3) = (t.b, t.h);
        }
        let alt = a.stand.holzbau.get(id).ok_or("Holzbau fehlt.")?;
        let (neu, kontakte) = alt.angepasst(id, a.run, masse);
        self.holz.insert(id.into(), neu);
        Ok(kontakte)
    }
    fn teil(&self, id: &str) -> R<&Körper> {
        let t = self.s.teile.iter().find(|t| t.id == id);
        t.ok_or_else(|| "Stab fehlt.".into())
    }
}
/// Lösungen für Verbindungen am gewählten Querschnitt.
#[derive(Default)]
pub(super) struct Folgen {
    anschluesse: Vec<(String, holzanschluss::suche::Loesung)>,
    details: Option<holzdetails::suche::Loesung>,
}

/// Der Bestand muss bestätigt und rechenbar sein. Sonst fehlen Angaben.
pub(super) fn bestand(a: &Auftrag, t: &Körper) -> Result<(), (usize, String)> {
    let (f, s, id) = (a.stand, &a.stand.system, t.id.as_str());
    let v = f.holzbau.get(id).ok_or((7, "Holzbau fehlt.".to_string()))?;
    holzbau::suche::urteil(v, t, a.run, s, a.netz, a.lauf, true).map_err(|e| (7, e))?;
    if let Some(b) = f.holzbrand.get(id) {
        holzbrand::suche::urteil(b, t, a.run, s, a.netz, a.lauf)
            .map_err(|e| (15, format!("Brandschutz · {e}")))?;
    }
    for (k, v) in f.holzanschluss.iter().filter(|x| x.1.stabkennung() == id) {
        holzanschluss::suche::urteil(k, v, t, a.run, s, a.netz, a.lauf)
            .map_err(|e| (11, format!("Anschluss {k} · {e}")))?;
    }
    if let Some(d) = f.holzdetails.as_ref().filter(|d| d.hat(id)) {
        holzdetails::suche::urteil(id, d, &f.holzbau, s, a.run, a.netz, a.lauf)
            .map_err(|e| (20, format!("Holzdetails · {e}")))?;
    }
    Ok(())
}

/// Alle Nachweise am Stab. Bricht nach der ersten Überschreitung ab.
pub(super) fn pruefen(
    a: &Auftrag,
    z: &Zustand,
    id: &str,
    l: &Lauf,
    abgleich: bool,
) -> R<(Urteil, Folgen)> {
    let f = a.stand;
    let t = z.teil(id)?;
    let mut folgen = Folgen::default();
    let mut u = holzbau::suche::urteil(&z.holz[id], t, a.run, &z.s, &z.m, l, abgleich)?;
    if !u.traegt() {
        return Ok((u, folgen));
    }
    let brand = f.holzbrand.get(id);
    if let Some(b) = brand {
        u.dazu(
            holzbrand::suche::urteil(b, t, a.run, &z.s, &z.m, l)
                .map_err(|e| format!("Brandschutz · {e}"))?,
        );
        if !u.traegt() {
            return Ok((u, folgen));
        }
    }
    for (k, v) in f.holzanschluss.iter().filter(|x| x.1.stabkennung() == id) {
        let x = holzanschluss::suche::suchen(k, v, t, a.run, &z.s, &z.m, l)
            .map_err(|e| format!("Anschluss {k} · {e}"))?;
        u.dazu(x.urteil.clone());
        folgen.anschluesse.push((k.clone(), x));
    }
    if let Some(d) = f.holzdetails.as_ref().filter(|d| d.hat(id)) {
        let x = d
            .gezeichnet(id, &z.holz, &z.s, a.run)
            .and_then(|d| holzdetails::suche::suchen(id, &d, &z.holz, &z.s, a.run, &z.m, l))
            .map_err(|e| format!("Holzdetails · {e}"))?;
        u.dazu(x.urteil.clone());
        folgen.details = Some(x);
    }
    // Die übrigen Nachweise verweisen für ULS_ACC auf die Brandprüfung.
    if brand.is_some_and(|b| holzbrand::suche::deckt(b, &z.m)) {
        u.offen.retain(|x| !x.contains("ULS_ACC"));
    }
    Ok((u, folgen))
}

/// Lieferreihe in der Lage des Bestands. Liegende Querschnitte bleiben liegend.
pub(super) fn reihe(a: &Auftrag, t: &Körper) -> R<holzbau::suche::Reihe> {
    let v = a.stand.holzbau.get(&t.id).ok_or("Holzbau fehlt.")?;
    let mut r = v.reihe(&a.stand.holzbau, &a.stand.system)?;
    if t.b > t.h {
        for m in &mut r.masse {
            m.reverse();
        }
    }
    Ok(r)
}

pub(super) struct Treffer {
    /// Breite und Höhe in mm.
    pub masse: [f64; 2],
    pub urteil: Urteil,
    pub folgen: Folgen,
    pub kontakte: Vec<[String; 3]>,
    pub quellen: Vec<String>,
    pub geprueft: usize,
}
/// Zuerst der Querschnitt. Passt er bereits, folgen Anschluss und Details.
pub(super) fn melden(a: &Auftrag, t: &Körper, z: &Zustand, x: Treffer) -> Vorschlag {
    let id = t.id.as_str();
    let mut v = Vorschlag {
        bauteil: t.id.clone(),
        nachweis: 7,
        geprueft: x.geprueft,
        quellen: x.quellen,
        ..Default::default()
    };
    let alt = [t.b * 1000., t.h * 1000.];
    let gleich = alt.iter().zip(x.masse).all(|(a, b)| (a - b).abs() < 1e-6);
    let anschluesse = x.folgen.anschluesse.iter().filter_map(|(k, neu)| {
        let vorher = a.stand.holzanschluss.get(k)?.anzahlen();
        let nachher = neu.eingabe.anzahlen();
        (vorher != nachher).then_some((k, neu, vorher, nachher))
    });
    let anschluesse = anschluesse.collect::<Vec<_>>();
    let details = x.folgen.details.as_ref();
    let details = details.filter(|d| d.stellen.iter().any(|(_, a, b)| a != b));
    // Auch unveränderte Maße gehören dazu. Sie belegen den Querschnitt.
    let masse = ["Breite", "Höhe"]
        .into_iter()
        .zip(alt.into_iter().zip(x.masse))
        .map(|(name, (a, b))| angabe(name, zahl(a), zahl(b), "mm", true));
    if gleich && !anschluesse.is_empty() {
        v.nachweis = 11;
        v.quellen
            .push("Verbindungsmittel, Teilung und Reihenlage unverändert aus dem Fachstand".into());
        let mut eingabe = serde_json::Map::new();
        let mut urteil = Urteil::default();
        v.geprueft = 0;
        for (k, neu, vorher, nachher) in anschluesse {
            let name = format!("Verbindungsmittel je Reihe · {k}");
            v.angaben
                .push(angabe(name, vorher, nachher, "Stück", false));
            v.geprueft += neu.geprueft;
            eingabe.insert(k.clone(), neu.eingabe.uebergabe());
            urteil.dazu(neu.urteil.clone());
        }
        v.angaben.extend(masse);
        v.eingabe = Value::Object(eingabe);
        // Offene Punkte am Querschnitt sperren auch diesen Vorschlag.
        urteil.offen.extend(x.urteil.offen);
        urteil.hinweise.extend(x.urteil.hinweise);
        eintragen(&mut v, urteil);
        return v;
    }
    if let Some(d) = details.filter(|_| gleich) {
        v.nachweis = 20;
        v.geprueft = d.geprueft;
        for (stelle, vorher, nachher) in &d.stellen {
            v.angaben.push(angabe(
                format!("{stelle} · Stäbe je Reihe"),
                vorher.to_string(),
                nachher.to_string(),
                "Stück",
                false,
            ));
        }
        v.angaben.extend(masse);
        v.eingabe = d.eingabe.uebergabe(id);
        v.quellen
            .push("Verstärkungsprodukt und Abstände unverändert aus dem Fachstand".into());
        let mut urteil = d.urteil.clone();
        urteil.offen.extend(x.urteil.offen);
        urteil.hinweise.extend(x.urteil.hinweise);
        eintragen(&mut v, urteil);
        return v;
    }
    v.angaben.extend(masse);
    for [name, vorher, nachher] in x.kontakte {
        let name = format!("Kontaktbreite {name}");
        v.angaben.push(angabe(name, vorher, nachher, "mm", false));
    }
    for (k, _, vorher, nachher) in anschluesse {
        v.quellen.push(format!("Hinweis · Anschluss {k} braucht mit diesem Querschnitt {nachher} statt {vorher} Verbindungsmittel je Reihe. Der Vorschlag dazu folgt nach der Neurechnung."));
    }
    if details.is_some() {
        v.quellen.push("Hinweis · Die Verstärkungen der Holzdetails ändern sich mit diesem Querschnitt. Der Vorschlag dazu folgt nach der Neurechnung.".into());
    }
    let gewicht = a.stand.system.lasten.iter();
    let gewicht = gewicht
        .into_iter()
        .any(|l| l.id == id && (l.eigengewicht || l.manuelles_gewicht));
    if gewicht && x.masse[0] * x.masse[1] > alt[0] * alt[1] + 1e-6 {
        v.quellen.push("Hinweis · Das höhere Eigengewicht ist erst nach der Neurechnung in den Schnittgrößen enthalten.".into());
    }
    v.eingabe = z.holz.get(id).map(|e| e.uebergabe()).unwrap_or_default();
    eintragen(&mut v, x.urteil);
    v
}

pub(super) fn quellen(a: &Auftrag, t: &Körper, reihe: &str) -> Vec<String> {
    let mut q = vec![reihe.to_string()];
    let ohne = a.stand.holzbau.get(&t.id);
    if reihe == holzbau::suche::KVH_QUELLE && ohne.is_some_and(|v| v.ohne_keilzinkung()) {
        q.push("Hinweis · Im Nachweis steht Vollholz ohne Keilzinkung. KVH ist in der Regel keilgezinkt. Lieferung ohne Keilzinkung vereinbaren oder Angabe ändern.".into());
    }
    q
}

pub(super) fn suchen(a: &Auftrag, t: &Körper) -> Vorschlag {
    if let Err((nr, grund)) = bestand(a, t) {
        return Vorschlag::offen(t, nr, grund);
    }
    let reihe = match reihe(a, t) {
        Ok(r) => r,
        Err(e) => return Vorschlag::offen(t, 7, e),
    };
    let mut z = Zustand::neu(a);
    let quellen = quellen(a, t, &reihe.quelle);
    let lauf = erster(reihe.masse, WEITERE, |m| {
        z.setzen(a, &t.id, *m)?;
        Ok(pruefen(a, &z, &t.id, a.lauf, false)?.0)
    });
    let keiner = |grund: &str| Vorschlag {
        geprueft: lauf.geprueft,
        quellen: quellen.clone(),
        ..Vorschlag::offen(
            t,
            7,
            format!(
                "Kein Querschnitt der Lieferreihe genügt. Größter geprüfter Querschnitt · {grund}"
            ),
        )
    };
    let Some((masse, _)) = lauf.fund else {
        return keiner(&lauf.grund);
    };
    let ergebnis = z.setzen(a, &t.id, masse).and_then(|kontakte| {
        let (urteil, folgen) = pruefen(a, &z, &t.id, a.lauf, false)?;
        Ok((kontakte, urteil, folgen))
    });
    match ergebnis {
        Ok((kontakte, urteil, folgen)) => melden(
            a,
            t,
            &z,
            Treffer {
                masse,
                urteil,
                folgen,
                kontakte,
                quellen,
                geprueft: lauf.geprueft,
            },
        ),
        Err(e) => keiner(&e),
    }
}
