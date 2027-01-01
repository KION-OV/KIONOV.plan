//! Fachabhängigkeiten und Einheiten des Probelaufs. Die Modellrevision belegt
//! die Herkunft. Für die Gültigkeit zählen nur die verwendeten Eingaben.
use super::*;
use crate::rechnung::{
    pruefsumme, Art, Eingabe, Herkunft, Lauf, Methode, Regelversion, PROGRAMMVERSION,
};
type Quellen = BTreeMap<String, String>;
pub(super) const FACH: &str = "tragwerk";

pub(super) fn quellen(p: &Gebaeude, book: &Book, doc: &Doc) -> Quellen {
    let mut q = Quellen::new();
    for t in &p.teile {
        if matches!(
            t.art.as_str(),
            "Maß" | "Linie" | "Kreis" | "Luftauslass" | "Leuchte"
        ) {
            continue;
        }
        let mut v = t.clone();
        v.fach.titel = None;
        q.insert(t.token.clone(), pruefsumme(&v));
    }
    for gruen in crate::gruendach::alle(book) {
        q.insert(format!("dach/{}/begruenung", gruen.dach), pruefsumme(gruen));
    }
    let g = crate::gruendach::dachlast(book);
    q.insert(
        "tragwerk/geschosse".into(),
        pruefsumme(&(&p.bezug.projekt_id, &p.geschosse, &p.meldungen)),
    );
    q.insert(
        "tragwerk/dachlast".into(),
        pruefsumme(&(g.flaechenlast, g.enthalten, g.offen, g.fehlt)),
    );
    q.insert(
        "tragwerk/uebergabe".into(),
        pruefsumme(&(crate::vorbau::lasten(doc, book), abgleich(doc, book, p))),
    );
    q
}

fn eingaben(p: &Gebaeude, a: &Annahmen, quellen: &Quellen) -> BTreeMap<String, Eingabe> {
    let mut e = BTreeMap::new();
    for (id, stand) in quellen {
        let t = p.index(id).map(|i| &p.teile[i]);
        let objekt = t.map_or(id.as_str(), |v| v.kennung());
        let (wert, u) = t.map_or((1., "1"), |v| (v.dicke, "m"));
        e.insert(
            id.clone(),
            Eingabe::neu(Art::Geometrie, wert, u, objekt, stand),
        );
        if let Some(v) = a.flaechen.get(id) {
            let h = pruefsumme(v);
            for (feld, x, einheit) in [
                ("Wichte", v.wichte, "kN/m³"),
                ("Bettung", v.bettung * 1e3, "kN/m³"),
                ("Auflast", v.g, "kN/m²"),
                ("Nutzung", v.q, "kN/m²"),
            ] {
                e.insert(
                    format!("{id}#{feld}"),
                    Eingabe::neu(Art::Kennwert, x, einheit, objekt, &h),
                );
            }
            for (feld, x, einheit) in [
                ("E", v.e_gpa * 1e9, "Pa"),
                ("G", v.g * 1e3, "Pa"),
                ("Q", v.q * 1e3, "Pa"),
                ("Versatz", v.versatz_z, "m"),
                ("ν", v.nu, "1"),
            ] {
                e.insert(
                    format!("{id}#{feld}"),
                    Eingabe::neu(Art::Kennwert, x, einheit, objekt, &h),
                );
            }
        }
        if let Some(v) = a.staebe.get(id) {
            let h = pruefsumme(v);
            if let Some(b) = &v.sohle {
                for (key, x, u) in [
                    ("Bettung", b.ks * 1000., "kN/m³"),
                    ("VerbundA", b.kontakt[0], "1"),
                    ("VerbundB", b.kontakt[1], "1"),
                    ("Länge", t.map_or(0., |t| t.laenge()), "m"),
                ] {
                    e.insert(
                        format!("{id}#{key}"),
                        Eingabe::neu(Art::Kennwert, x, u, objekt, &h),
                    );
                }
            }
            for (feld, z, einheit) in [
                ("Wichte", v.wichte, "kN/m³"),
                ("ν", v.nu, "1"),
                ("Breite", wert, "m"),
                ("Höhe", t.map_or(0., |t| t.hoehe), "m"),
            ] {
                e.insert(
                    format!("{id}#{feld}"),
                    Eingabe::neu(Art::Kennwert, z, einheit, objekt, &h),
                );
            }
            for (art, werte, u) in [
                ("Versatz", v.versatz, "m"),
                ("G", v.g, "kN/m"),
                ("Q", v.q, "kN/m"),
            ] {
                for (achse, z) in ["x", "y", "z"].into_iter().zip(werte) {
                    e.insert(
                        format!("{id}#{art}/{achse}"),
                        Eingabe::neu(Art::Kennwert, z, u, objekt, &h),
                    );
                }
            }
            e.insert(
                format!("{id}#E"),
                Eingabe::neu(Art::Kennwert, v.e_gpa * 1e9, "Pa", objekt, &h),
            );
        }
    }
    let streifen = super::fundament::unter_grundplatte(p);
    for (feld, wert, einheit) in [
        ("E", a.e_modul * 1e9, "Pa"),
        ("ν", a.querdehnzahl, "1"),
        ("Wichte", a.wichte, "kN/m³"),
        ("Bettung", a.bettung * 1e3, "kN/m³"),
        ("Trennwandgrenze", a.trennwand_unter, "m"),
        ("Trennwandwichte", a.trennwand_wichte, "kN/m³"),
        ("Aufbau", a.aufbau, "kN/m²"),
        ("Nutzung", a.nutzlast, "kN/m²"),
        ("Dach", a.dach, "kN/m²"),
        ("TreppeG", a.treppe_g, "kN/m²"),
        ("TreppeQ", a.treppe_q, "kN/m²"),
        ("Füllung", a.oeffnung, "kN/m²"),
    ] {
        if streifen && feld == "Bettung" {
            continue;
        }
        e.insert(
            format!("tragwerk/annahmen#{feld}"),
            Eingabe::neu(
                Art::Annahme,
                wert,
                einheit,
                "tragwerk/annahmen",
                &pruefsumme(&(feld, wert, &a.quelle)),
            ),
        );
    }
    let mut allgemein = a.clone();
    if streifen {
        allgemein.bettung = 0.;
    }
    allgemein.ergebnis = None;
    allgemein.flaechen.clear();
    allgemein.staebe.clear();
    e.insert(
        "tragwerk/annahmen".into(),
        Eingabe::neu(
            Art::Annahme,
            a.teilung as f64,
            "1",
            "tragwerk/annahmen",
            &pruefsumme(&allgemein),
        ),
    );
    e
}
fn methode(a: &Annahmen) -> Methode {
    // Nur betroffene Läufe haben ein neues Verfahren. Aufträge zur
    // Netzfolge benötigen den vollständigen affinen Feldvergleich.
    let streifen = a.integriert && a.staebe.values().any(|v| v.sohle.is_some());
    Methode {
        name: "PLAN · lineare FEM mit Stäben und Schalen".into(),
        version: if a.achsraster || a.folge.is_some() || a.flaechen.values().any(|d| d.nur_enden) {
            3
        } else if streifen {
            2
        } else {
            1
        },
    }
}
fn regel(a: &Annahmen) -> Regelversion {
    Regelversion {
        regelwerk: a.land.basis().into(),
        stand: format!("{} · Generation 1 · Probelauf", a.region),
    }
}

pub(super) fn eingabestand(p: &Gebaeude, a: &Annahmen, book: &Book, doc: &Doc) -> String {
    let werte = eingaben(p, a, &quellen(p, book, doc));
    Lauf::hash_eingaben(&methode(a), &regel(a), &werte)
}

// Neben den einzelnen Werten im Projektarchiv umfasst der Prüfwert auch
// Lager, Schnittgrößen, örtliche Netzvergleiche und Ausschlüsse.
fn pruefwert(
    faelle: &[Fall],
    bilanz: &BTreeMap<String, lauf::flaechen::Bilanz>,
    netz: &Netz,
    k: &Option<lauf::Konvergenz>,
) -> String {
    format!(
        "Fachwerte in kN, kNm, kNm/m und mm · {}",
        pruefsumme(&(faelle, bilanz, netz, k))
    )
}
/// Diese Angaben gehören zum damaligen Lauf. Aus einer später geänderten
/// Geometrie lassen sie sich beim Öffnen des Archivs nicht rekonstruieren.
pub(super) struct AnnahmenImLauf<'a> {
    pub ausgeschlossen: &'a [String],
    pub wanddicke: &'a [String],
    pub ecklager: &'a [[f64; 3]],
}

pub(super) fn lauf(
    p: &Gebaeude,
    a: &Annahmen,
    book: &Book,
    doc: &Doc,
    faelle: &[Fall],
    bilanz: &BTreeMap<String, lauf::flaechen::Bilanz>,
    netz: &Netz,
    k: &Option<lauf::Konvergenz>,
    annahmen: AnnahmenImLauf<'_>,
) -> R<Lauf> {
    let eingaben = eingaben(p, a, &quellen(p, book, doc));
    let methode = methode(a);
    let regel = regel(a);
    let mut l = Lauf {
        id: String::new(),
        schritt: "tragwerk/gesamtmodell".into(),
        fachmodell: Some(Herkunft {
            objekt: p.bezug.projekt_id.clone(),
            stand: format!("{} · {}", p.bezug.revision, p.bezug.digest),
        }),
        eingabe_hash: Lauf::hash_eingaben(&methode, &regel, &eingaben),
        methode,
        regel,
        eingaben,
        programmversion: PROGRAMMVERSION.into(),
        werte: BTreeMap::new(),
        zwischenwerte: BTreeMap::new(),
        warnungen: vec![
            super::fenster::HINWEIS.into(),
            pruefwert(faelle, bilanz, netz, k),
        ],
        freigabe: None,
    };
    for f in faelle {
        for (id, w) in &f.werte {
            l.werte
                .insert(format!("{}/{id}/weg", f.name), (w.weg_mm, "mm".into()));
        }
        if let Some(Ok(s)) = &f.stabilitaet {
            l.werte
                .insert(format!("{}/alpha_cr", f.name), (s.faktor, "1".into()));
        }
    }
    for f in faelle {
        for (key, wert, einheit) in knotenwerte_v1(netz, f) {
            l.werte.insert(key, (wert, einheit.into()));
        }
        for (id, w) in &f.werte {
            l.werte.insert(
                format!("{}/{id}/absenkung", f.name),
                (w.absenkung_mm, "mm".into()),
            );
        }
    }
    // Der gemeinsame Rechenkern prüft alle Einheiten. Bei einem Fehler darf
    // kein Teil der Kräfte oder Momente stillschweigend im Archiv fehlen.
    l.werte.extend(fachwerte(faelle, bilanz));
    match k {
        None => l.warnungen.push("Netzfolge nicht gerechnet.".into()),
        Some(k) if !k.erreicht => l
            .warnungen
            .push(format!("Netzkonvergenz offen. {}", k.ende)),
        _ => {}
    }
    if !annahmen.ausgeschlossen.is_empty() {
        l.warnungen.push(format!(
            "Nicht enthalten · {}",
            annahmen.ausgeschlossen.join(", ")
        ));
    }
    if !annahmen.wanddicke.is_empty() {
        // Die damalige Bezeichnung bleibt auch lesbar, wenn das Bauteil
        // inzwischen umbenannt oder aus dem Modell entfernt wurde.
        let titel = crate::tragangaben::bauteile(doc, book)
            .into_iter()
            .map(|t| (t.key, format!("{} ({})", t.titel, book.level_name(t.ebene))))
            .collect::<BTreeMap<_, _>>();
        let waende = annahmen
            .wanddicke
            .iter()
            .map(|id| titel.get(id).unwrap_or(id).as_str())
            .collect::<Vec<_>>();
        // Aus Namen oder frei gewählten Geschossbezeichnungen lässt sich
        // die Anzahl nicht zuverlässig ableiten. Sie können Kommata enthalten.
        let n = waende.len();
        let wort = if n == 1 { "Wand" } else { "Wände" };
        l.warnungen.push(format!(
            "{n} {wort} · Tragfunktion nur aus der Wanddicke abgeleitet\n{}",
            waende.join(", ")
        ));
    }
    if !annahmen.ecklager.is_empty() {
        l.warnungen.push(format!(
            "Angenommene Ecklager in m · {:?}",
            annahmen.ecklager
        ));
    }
    for f in faelle {
        if let Some(Err(e)) = &f.stabilitaet {
            l.warnungen
                .push(format!("{} · Stabilität offen · {e}", f.name));
        }
    }
    l.id = l.kennung();
    l.pruefe()?;
    Ok(l)
}
impl Ergebnis {
    pub(super) fn pruefen(&self, p: &Gebaeude, a: &Annahmen, quellen: &Quellen) -> R<()> {
        let l = &self.protokoll;
        l.pruefe()?;
        if l.fachmodell
            .as_ref()
            .is_none_or(|v| v.objekt != p.bezug.projekt_id)
            || l.methode != methode(a)
            || l.regel != regel(a)
            || l.freigabe.is_some()
        {
            return Err("Projekt, Methode oder Regelstand weicht ab.".into());
        }
        let soll = eingaben(p, a, quellen);
        if let Some(id) = soll
            .keys()
            .chain(l.eingaben.keys())
            .find(|id| soll.get(*id) != l.eingaben.get(*id))
        {
            let name = p.index(id).map(|i| p.teile[i].titel()).unwrap_or_default();
            return Err(format!(
                "{id} · {name} · Geometrie, Last oder Tragansatz geändert."
            ));
        }
        let n = self.netz.punkte.len();
        if self.faelle.is_empty()
            || n != self.knoten
            || self.faelle.iter().any(|f| f.wege_mm.len() != n)
            || self
                .netz
                .elemente
                .values()
                .flatten()
                .flatten()
                .chain(&self.netz.lager)
                .any(|&i| i >= n)
            || self.netz.arme.iter().any(|(_, i, j)| *i >= n || *j >= n)
            || self.elemente != self.netz.elemente.values().map(Vec::len).sum::<usize>()
            || !l.warnungen.contains(&pruefwert(
                &self.faelle,
                &self.bilanz,
                &self.netz,
                &self.konvergenz,
            ))
        {
            return Err("Gespeicherte Fachwerte stimmen nicht mit dem Lauf überein.".into());
        }
        Ok(())
    }
}

// Diese Namen, Koordinaten und Einheiten bilden die Nachschlageordnung v1
// der gespeicherten Gebäudeläufe. Der Projektbeleg bleibt vollständig.
// Im aktiven Ergebnis stehen dieselben Zahlen bereits im Netz und in den
// Schalenfeldern. Beim Lesen wird nur die Tabelle aufgebaut, nie neu gerechnet.
pub(super) fn knotenwerte_v1<'a>(
    netz: &'a Netz,
    f: &'a Fall,
) -> impl Iterator<Item = (String, f64, &'static str)> + 'a {
    netz.punkte.iter().zip(&f.wege_mm).flat_map(move |(q, u)| {
        ["ux", "uy", "uz"]
            .into_iter()
            .zip(u)
            .map(move |(achse, wert)| {
                (
                    format!("{}/knoten/{},{},{}/{achse}", f.name, q[0], q[1], q[2]),
                    *wert,
                    "mm",
                )
            })
    })
}

pub(super) fn schalenwerte_v1(f: &Fall) -> impl Iterator<Item = (String, f64, &'static str)> + '_ {
    f.schalen.iter().flat_map(move |(id, werte)| {
        werte.iter().flat_map(move |(q, v)| {
            ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"]
                .into_iter()
                .enumerate()
                .map(move |(j, name)| {
                    (
                        format!("{}/{id}/{},{},{}/{name}", f.name, q[0], q[1], q[2]),
                        v[j],
                        if (3..=5).contains(&j) {
                            "kNm/m"
                        } else {
                            "kN/m"
                        },
                    )
                })
        })
    })
}

/// Keine Knoten- oder Elementnummern als Schlüssel. An Stabstößen haben
/// die beiden Schnittufer an derselben Koordinate unterschiedliche Werte.
pub(super) fn fachwerte(
    faelle: &[Fall],
    bilanz: &BTreeMap<String, lauf::flaechen::Bilanz>,
) -> BTreeMap<String, (f64, String)> {
    let mut aus = BTreeMap::new();
    let ort = |p: &[f64; 3]| format!("{},{},{}", p[0], p[1], p[2]);
    for f in faelle {
        let fall = &f.name;
        let mut kraefte = |key: String, v: &[f64; 6], lokal: bool| {
            let namen = if lokal {
                ["N", "Qy", "Qz", "T", "My", "Mz"]
            } else {
                ["Fx", "Fy", "Fz", "Mx", "My", "Mz"]
            };
            for (j, name) in namen.into_iter().enumerate() {
                aus.insert(
                    format!("{fall}/{key}/{name}"),
                    (v[j], if j < 3 { "kN" } else { "kNm" }.into()),
                );
            }
        };
        for (id, paare) in &f.staebe {
            for paar in paare {
                for (ufer, s) in ["rechts", "links"].into_iter().zip(paar) {
                    kraefte(format!("{id}/{}/{ufer}", ort(&s.ort)), &s.wert, true);
                }
            }
        }
        for (q, v) in &f.auflager {
            kraefte(format!("lager/{}", ort(q)), v, false);
        }
        for (id, ziel, a, b, x, y) in &f.verbindungen {
            let arm = format!("{id}/arm/{ziel}/{}/{}", ort(a), ort(b));
            kraefte(format!("{arm}/ende"), x, false);
            kraefte(format!("{arm}/bezug"), y, false);
        }
        for (id, b) in bilanz {
            if let Some(v) = b.lasten.get(fall) {
                kraefte(format!("{id}/last"), v, false);
            }
        }
        kraefte("last".into(), &f.resultierende[0], false);
        kraefte("reaktion".into(), &f.resultierende[1], false);
        if let Some(w) = &f.arbeit {
            // Innere Energie bei proportionaler Belastung. Die Arbeitsbilanz
            // dagegen verwendet denselben Endzustand wie der Löser.
            for (key, v, u) in [
                ("energie/staebe", 0.5 * w.staebe, "kNm"),
                ("energie/schalen", 0.5 * w.schalen, "kNm"),
                ("energie/federn", 0.5 * w.federn, "kNm"),
                ("arbeit/aussen", w.aussen, "kNm"),
                ("arbeit/arme", w.arme, "kNm"),
                ("arbeit/rest", w.rest(), "kNm"),
                ("arme/verschiebungsfehler", w.kinematik_m, "m"),
                ("arme/drehfehler", w.drehung_rad, "rad"),
            ] {
                aus.insert(format!("{fall}/{key}"), (v, u.into()));
            }
            for (id, x) in &w.anteile {
                for (key, v) in ["membran", "biegung", "querschub"].into_iter().zip(x) {
                    aus.insert(
                        format!("{fall}/{id}/energie/{key}"),
                        (0.5 * v, "kNm".into()),
                    );
                }
            }
        }
        for (id, b) in &f.boden {
            aus.insert(
                format!("{fall}/{id}/boden/flaeche"),
                (b.flaeche_m2, "m²".into()),
            );
            for (key, v) in [
                ("reaktion", b.kraft_kn),
                ("zug", b.zug_kn),
                ("knotenrest", b.rest_kn),
            ] {
                aus.insert(format!("{fall}/{id}/boden/{key}"), (v, "kN".into()));
            }
            for (q, a, r, d) in &b.streifen {
                let key = format!("{fall}/{id}/boden/{}", ort(q));
                aus.insert(format!("{key}/flaeche"), (*a, "m²".into()));
                aus.insert(format!("{key}/Fz"), (*r, "kN".into()));
                aus.insert(format!("{key}/druck"), (*d, "kN/m²".into()));
            }
            for (i, key) in ["min", "max"].into_iter().enumerate() {
                aus.insert(
                    format!("{fall}/{id}/boden/{key}/{}", ort(&b.orte_m[i])),
                    (b.druck_kpa[i], "kN/m²".into()),
                );
            }
        }
        for (key, wert, einheit) in schalenwerte_v1(f) {
            aus.insert(key, (wert, einheit.into()));
        }
    }
    aus
}
