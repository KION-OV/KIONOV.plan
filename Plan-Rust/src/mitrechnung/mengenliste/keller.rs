//! KOS-03 · Abdichtung, Drainage und Lichtschächte des Kellers, dazu
//! Schornstein und Feuerstätten. Alle Maße kommen aus BIM-37.
//!
//! Kellerwände, Bodenplatte und Fenster zählen bei Wänden, Gründung und
//! Öffnungen. Hier steht nur, was vor oder unter ihnen liegt.
use super::{waende, zahl, Einheit::*, Posten, Umgebung};
use crate::{
    keller::{
        self,
        stand::{summe, Erdlage},
    },
    schornstein::{self, stand::Zugstand},
};

/// Baustoff mit Maßen, die den Preis bestimmen.
fn mit(baustoff: Option<&String>, zusatz: String) -> String {
    baustoff.map_or(zusatz.clone(), |b| format!("{b} · {zusatz}"))
}

pub(super) fn bauteile(u: &Umgebung) -> Vec<Posten> {
    let k = &u.book.keller;
    if k.abdichtung.is_none()
        && k.drainage.is_none()
        && k.durchdringungen.is_empty()
        && k.laibungen.is_empty()
        && k.lichtschaechte.is_empty()
    {
        return Vec::new();
    }
    let st = match keller::auswerten(u.doc, u.book) {
        Ok(st) => st,
        Err(e) => {
            return vec![Posten::neu("keller", 0, "keller/bauteil", "Kellerbauteile", (0., Stueck)).fehlt(e)];
        }
    };
    let neu = |id: &str, art: &str, name: &str, menge| Posten::neu(format!("keller/{id}"), 0, art, name, menge);
    let mut out = Vec::new();
    if let Some(a) = &k.abdichtung {
        if let Some(s) = &a.boden {
            let p = neu("AB-B", "keller/abdichtung_boden", "Abdichtung unter dem Keller", (st.bodenflaeche(), Quadratmeter));
            out.push(p.aus(s.art.titel()).dick(s.dicke.unwrap_or(0.)).weil("Bodenfläche bis zur Außenseite der Wände"));
        }
        if let Some(s) = &a.wand {
            for (i, seite) in st.seiten.iter().enumerate() {
                // Die Nummer einer Seite hängt vom Umriss ab, die Wand nicht.
                let wand = st.waende.iter().find(|w| w.seite == i && w.ebene == 0);
                let id = wand.map_or(format!("AB-W/{i}"), |w| format!("AB-W/{}", u.kennung(&format!("item/{}", w.wand))));
                let name = wand.map_or("Abdichtung der Kellerwand".into(), |w| format!("Abdichtung an Wand {}", w.wand));
                let p = neu(&id, "keller/abdichtung_wand", &name, (summe(&seite.abdichtung), Quadratmeter))
                    .aus(s.art.titel())
                    .dick(s.dicke.unwrap_or(0.))
                    .weil("Bis zur Sockelhöhe über dem Gelände, Öffnungen abgezogen");
                out.push(match seite.oben {
                    Some(_) => p,
                    None => p.fehlt("Für die Abdichtung der Kellerwand fehlt das Gelände oder die Sockelhöhe."),
                });
            }
        }
        if a.boden.is_some() && a.wand.is_some() {
            let p = neu("AB-A", "keller/anschluss", "Anschluss Boden an Wand", (st.umfang(), Meter))
                .weil("Umfang an der Außenseite der Kellerwände");
            out.push(match a.anschluss {
                Some(x) => p.aus(x.titel()),
                None => p.fehlt("Für den Anschluss der Boden- an die Wandabdichtung fehlt die Ausführung."),
            });
        }
        if let Some(s) = &a.schutz {
            let p = neu("AB-S", "keller/schutz", "Schutz der Abdichtung", (st.erdflaeche().unwrap_or(0.), Quadratmeter))
                .aus(&s.baustoff)
                .dick(s.dicke.unwrap_or(0.))
                .weil("Erdberührte Wandfläche ohne Öffnungen und Lichtschächte");
            match (st.erdflaeche(), schon_im_aufbau(u, &st, &s.baustoff)) {
                (None, _) => out.push(p.fehlt("Für die Schutzschicht fehlt das Gelände.")),
                (_, ImAufbau::Nein) => out.push(p),
                (_, ImAufbau::Ganz) => {}
                (_, ImAufbau::Teilweise) => out.push(p.fehlt(
                    "Nur ein Teil der Kellerwände hat die Dämmung im Wandaufbau. Entweder alle Wandaufbauten oder die Schutzschicht anpassen.",
                )),
            }
        }
    }
    for r in &st.rohre {
        let a = &r.angabe;
        let p = neu(&keller::rohrkennung(r.id), "keller/durchdringung", &format!("Durchdringung {}", a.name), (1., Stueck))
            .dick(a.durchmesser);
        out.push(match &a.abdichtung {
            Some(t) => p.aus(t),
            None => p.fehlt("Für die Durchdringung fehlt die Ausführung der Abdichtung."),
        });
    }
    for (id, text) in &k.laibungen {
        // Zu einer gelöschten Öffnung gehört kein Bauteil mehr.
        let Some(o) = st.oeffnungen.iter().find(|o| o.id == *id) else { continue };
        let umfang = 2. * (o.loch.s[1] - o.loch.s[0] + o.loch.z[1] - o.loch.z[0]);
        let name = format!("Abdichtung an {}", o.titel());
        out.push(neu(&keller::laibungskennung(*id), "keller/laibung", &name, (1., Stueck)).aus(text).auch(umfang, Meter));
    }
    for s in &st.schaechte {
        let (a, id) = (&s.angabe, keller::schachtkennung(s.id));
        let mass = format!("licht {} × {} m, {} m tief", zahl(a.breite, 2), zahl(a.ausladung, 2), zahl(s.tiefe(), 2));
        let mut p = neu(&id, "keller/lichtschacht", &a.titel(s.id), (1., Stueck))
            .aus(mit(a.baustoff.as_ref(), mass))
            .auch(s.volumen(), Kubikmeter)
            .weil(format!("Wände und Boden {} m³", zahl(s.volumen(), 3)));
        p.geschoss = s.ebene;
        out.push(p);
        if let Some(rost) = &a.rost {
            let mut p = neu(&format!("{id}-R"), "keller/rost", &format!("{id} · Rost"), (s.rost(), Quadratmeter))
                .aus(rost)
                .auch(1., Stueck)
                .weil(format!("{} × {} m", zahl(a.breite, 2), zahl(a.ausladung, 2)));
            p.geschoss = s.ebene;
            out.push(p);
        }
    }
    if let Some(d) = &k.drainage {
        let lang = st.ring.as_ref().map(|r| r.laenge);
        let mut p = neu("DR", "keller/drainage", "Ringdrainage", (lang.unwrap_or(0.), Meter))
            .dick(d.durchmesser)
            .weil("Rohrachse rund um den Keller, ohne Graben und Kiespackung");
        p.baustoff = d.baustoff.clone();
        out.push(if lang.is_some() { p } else { p.fehlt("Der Verlauf der Drainage lässt sich nicht bestimmen.") });
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum ImAufbau {
    Nein,
    Teilweise,
    Ganz,
}
/// Eine Dämmung kann als Schutzschicht im Keller und zugleich im Wandaufbau
/// stehen. Dann zählt sie nur bei der Wand.
fn schon_im_aufbau(u: &Umgebung, st: &keller::Stand, schutz: &str) -> ImAufbau {
    let t = schutz.to_lowercase();
    if !["dämm", "extruder", "xps", "schaumglas"].iter().any(|w| t.contains(w)) {
        return ImAufbau::Nein;
    }
    let (mut mit, mut alle) = (0, 0);
    for ebene in 0..st.fussboden.len() {
        let im_boden = |w: &&keller::stand::Wandteil| {
            w.ebene == ebene && w.erde.as_ref().is_some_and(|e| e.0 != Erdlage::Nicht)
        };
        let mut waende: Vec<u32> = st.waende.iter().filter(im_boden).map(|w| w.wand).collect();
        waende.sort_unstable();
        waende.dedup();
        if waende.is_empty() {
            continue;
        }
        let plan = u.book.house.as_ref().map_or(u.doc, |h| h.doc(u.doc, ebene));
        let gedaemmt = waende::gedaemmte(plan, u.book);
        alle += waende.len();
        mit += waende.iter().filter(|w| gedaemmt.contains(w)).count();
    }
    match mit {
        0 => ImAufbau::Nein,
        n if n == alle => ImAufbau::Ganz,
        _ => ImAufbau::Teilweise,
    }
}

/// Querschnitt und Schalen von innen nach außen.
fn zugaufbau(z: &Zugstand) -> String {
    let a = &z.angabe;
    let form = if a.rund {
        "rund".to_owned()
    } else {
        format!("eckig {} × {} m", zahl(a.breite, 2), zahl(a.tiefe, 2))
    };
    a.schalen.iter().fold(form, |t, s| {
        let stoff = s.baustoff.as_ref().map_or(String::new(), |b| format!(" {b}"));
        format!("{t} · {}{stoff} {} mm", s.art.titel(), zahl(s.dicke * 1000., 0))
    })
}

pub(super) fn schornsteine(u: &Umgebung) -> Vec<Posten> {
    let b = &u.book.schornsteine;
    if b.zuege.is_empty() && b.feuerstaetten.is_empty() {
        return Vec::new();
    }
    let st = match schornstein::auswerten(u.doc, u.book) {
        Ok(st) => st,
        Err(e) => {
            return vec![Posten::neu("schornstein", 0, "schornstein/zug", "Schornstein", (0., Meter)).fehlt(e)];
        }
    };
    let mut out = Vec::new();
    for z in &st.zuege {
        let (a, id, aufbau) = (&z.angabe, schornstein::zugkennung(z.id), zugaufbau(z));
        let p = Posten::neu(format!("schornstein/{id}"), a.von, "schornstein/zug", a.titel(z.id), (z.laenge(), Meter))
            .aus(&aufbau)
            .dick(a.breite)
            .auch(z.volumen(), Kubikmeter)
            .weil(format!("Vom Fuß bis zur Oberkante, alle Schalen {} m³", zahl(z.volumen(), 3)));
        out.push(match z.dach {
            Some(_) => p,
            None => p.fehlt("Ohne Dach über dem Schornstein steht seine Länge nicht fest."),
        });
        for (i, r) in a.reinigung.iter().enumerate() {
            let name = format!("{id} · Reinigungsöffnung {} × {} m", zahl(r.breite, 2), zahl(r.hoch, 2));
            let kennung = format!("schornstein/{id}/reinigung/{}", i + 1);
            // Gleicher Aufbau wie der Zug, der Preis kann sie schon enthalten.
            out.push(Posten::neu(kennung, r.ebene, "schornstein/reinigung", name, (1., Stueck)).aus(&aufbau).dick(a.breite));
        }
    }
    for o in &st.oefen {
        let (a, id) = (&o.angabe, schornstein::ofenkennung(o.id));
        let name = if a.name.trim().is_empty() { a.art.titel() } else { a.name.trim() };
        let mass = format!("{} × {} × {} m", zahl(a.breite, 2), zahl(a.tiefe, 2), zahl(a.hoehe, 2));
        let stoff = format!("{} · {}", a.art.titel(), mit(a.baustoff.as_ref(), mass));
        let kennung = format!("schornstein/{id}");
        out.push(Posten::neu(&kennung, a.ebene, "schornstein/feuerstaette", format!("{id} · {name}"), (1., Stueck)).aus(stoff));
        let Some(an) = &a.anschluss else { continue };
        let lang = o.rohr.as_ref().map(|r| r.laenge());
        let menge = (lang.unwrap_or(0.), Meter);
        let p = Posten::neu(format!("{kennung}/rohr"), a.ebene, "schornstein/rauchrohr", format!("{id} · Rauchrohr"), menge)
            .dick(an.durchmesser)
            .weil("Rohrachse von der Feuerstätte bis zum Zug");
        out.push(if lang.is_some() { p } else { p.fehlt("Das Rauchrohr erreicht den Schornstein nicht.") });
    }
    out
}
