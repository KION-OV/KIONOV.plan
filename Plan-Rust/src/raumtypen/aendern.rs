//! Ein Teil direkt am Typ ändern: Öffnungen, Wände, Möbel und Stützen. Was an
//! einer Wand hängt, folgt ihr innerhalb des Typs.
use super::auftrag::Teilwerte;
use super::lesen::{auf_achse, lokale_masse, unterschiede};
use super::*;
use crate::anschluss::follow;

const GRENZE: f64 = 1000.;

impl Teilwerte {
    fn masse(&self) -> [Option<f64>; 5] {
        [self.breite, self.hoehe, self.bruestung, self.mitte, self.dicke]
    }
    fn orte(&self) -> [Option<Pt>; 3] {
        [self.von, self.bis, self.ort]
    }
    fn pruefe(&self) -> R<()> {
        if *self == Self::default() {
            return Err("Mindestens ein neues Maß angeben.".into());
        }
        if self.masse().iter().flatten().any(|v| !v.is_finite() || !(0. ..=100.).contains(v)) {
            return Err("Maße in Metern zwischen 0 und 100 angeben.".into());
        }
        let ok = |p: &Pt| p.x.is_finite() && p.y.is_finite() && p.x.abs().max(p.y.abs()) <= GRENZE;
        if !self.orte().iter().flatten().all(ok) || self.winkel.is_some_and(|w| !w.is_finite()) {
            return Err("Punkte in Metern im Typ und den Winkel in Grad angeben.".into());
        }
        Ok(())
    }
    /// Meldet Angaben, die zu dieser Art Teil nicht passen.
    fn nur(&self, titel: &str, erlaubt: &Self) -> R<()> {
        let passt = |ja: bool, darf: bool| !ja || darf;
        let ok = self.masse().iter().zip(erlaubt.masse()).all(|(a, b)| passt(a.is_some(), b.is_some()))
            && self.orte().iter().zip(erlaubt.orte()).all(|(a, b)| passt(a.is_some(), b.is_some()))
            && passt(self.winkel.is_some(), erlaubt.winkel.is_some())
            && passt(self.wandtyp.is_some(), erlaubt.wandtyp.is_some());
        if ok {
            return Ok(());
        }
        let e = erlaubt;
        let namen = [
            (e.breite.is_some(), "Breite"),
            (e.hoehe.is_some(), "Höhe"),
            (e.bruestung.is_some(), "Brüstung"),
            (e.mitte.is_some(), "Mitte"),
            (e.von.is_some(), "Anfang und Ende"),
            (e.dicke.is_some(), "Dicke"),
            (e.wandtyp.is_some(), "Wandtyp"),
            (e.ort.is_some(), "Ort"),
            (e.winkel.is_some(), "Winkel"),
        ];
        let namen: Vec<&str> = namen.iter().filter(|(ja, _)| *ja).map(|(_, n)| *n).collect();
        Err(format!("{titel}: Hier lassen sich nur {} ändern.", namen.join(", ")))
    }
}

pub(super) fn teil_aendern(typ: &mut Typ, nr: u32, werte: &Teilwerte, b: &Book) -> R<String> {
    let name = typ.name.clone();
    let vorher = typ.teile.get(&nr).cloned().ok_or_else(|| format!("Der Typ „{name}“ hat kein Teil {nr}."))?;
    let titel = vorher.titel(nr);
    werte.pruefe()?;
    let (m, p) = (Some(0.), Some(Pt::default()));
    match vorher {
        Teil::Bauteil(ref b) if b.item.kind.is_opening() => {
            werte.nur(&titel, &Teilwerte { breite: m, hoehe: m, bruestung: m, mitte: m, ..Default::default() })?;
            oeffnung(typ, nr, werte, &titel)?;
        }
        Teil::Bauteil(ref t) if t.item.kind == Kind::Wall => {
            let erlaubt = Teilwerte { hoehe: m, von: p, bis: p, dicke: m, wandtyp: Some(0), ..Default::default() };
            werte.nur(&titel, &erlaubt)?;
            wand(typ, nr, werte, &titel, b)?;
        }
        Teil::Moebel(m) => {
            werte.nur(&titel, &Teilwerte { ort: p, winkel: Some(0.), ..Default::default() })?;
            let winkel = werte.winkel.map_or(m.winkel(), f64::to_radians);
            let neu = m.an_stelle(String::new(), String::new(), werte.ort.unwrap_or(m.mitte()), winkel);
            typ.teile.insert(nr, Teil::Moebel(Box::new(neu)));
        }
        Teil::Stuetze(mut s) => {
            werte.nur(&titel, &Teilwerte { ort: p, winkel: Some(0.), ..Default::default() })?;
            let alt = s.fuss;
            s.fuss = werte.ort.unwrap_or(alt);
            s.drehung = werte.winkel.map_or(s.drehung, |w| w.rem_euclid(360.));
            let neu = s.fuss;
            typ.teile.insert(nr, Teil::Stuetze(s));
            // Träger bleiben auf ihrer Stütze.
            for t in typ.teile.values_mut() {
                if let Teil::Traeger(t) = t {
                    if t.von == Some(nr) {
                        t.a = t.a + (neu - alt);
                    }
                    if t.bis == Some(nr) {
                        t.b = t.b + (neu - alt);
                    }
                }
            }
        }
        Teil::Netzpunkt(n) => {
            werte.nur(&titel, &Teilwerte { ort: p, ..Default::default() })?;
            if n.anker().is_some() {
                return Err(format!("{titel} folgt seiner Leuchte oder seinem Auslass. Diesen im Vorkommen versetzen und übernehmen."));
            }
            let ort = werte.ort.unwrap_or(n.ort());
            typ.teile.insert(nr, Teil::Netzpunkt(Box::new(n.an(ort))));
        }
        _ => return Err(format!("{titel} im Vorkommen ändern und dann in den Typ übernehmen.")),
    }
    Ok(titel)
}

/// Schreibt das Bauteil und merkt sich Maße, die vom Bauteiltyp abweichen.
fn setzen(typ: &mut Typ, nr: u32, b: Bauteil) {
    let mut neu = Teil::Bauteil(Box::new(b));
    let bits = typ.teile.get(&nr).map_or(0, |alt| lokale_masse(&neu, &unterschiede(alt, &neu)));
    if let Teil::Bauteil(b) = &mut neu {
        if let Some(t) = &mut b.bauteiltyp {
            t.lokal |= bits;
        }
    }
    typ.teile.insert(nr, neu);
}

fn oeffnung(typ: &mut Typ, nr: u32, werte: &Teilwerte, titel: &str) -> R<()> {
    let mut b = typ.bauteil(nr).ok_or("Das Teil fehlt.")?.clone();
    if let Some(h) = werte.hoehe {
        b.item.height = h;
    }
    if let Some(s) = werte.bruestung {
        b.item.sill = s;
    }
    if werte.breite.is_some() || werte.mitte.is_some() {
        let breite = werte.breite.unwrap_or(b.item.a.dist(b.item.b));
        match typ.wirt(&b).cloned() {
            Some(w) => {
                let m = werte.mitte.unwrap_or(b.item.opening_center(&w));
                b.item.set_opening_span(&w, m, breite);
            }
            None if werte.mitte.is_none() => {
                let (m, halb) = (mitte(&b.item), richtung(&b.item) * (breite * 0.5));
                (b.item.a, b.item.b) = (m - halb, m + halb);
            }
            None => return Err(format!("{titel} liegt in einem enthaltenen Raum. Dort die Lage im Raumtyp ändern.")),
        }
    }
    setzen(typ, nr, b);
    Ok(())
}

/// Aufbau für eine Dicke ohne eigenen Wandtyp, wenn es einen stimmigen gibt.
fn aufbau_fuer(dicke: f64) -> Option<Spec> {
    let mm = (dicke * 1000.) as f32;
    let s = Spec::for_wall(mm);
    ((s.total() - mm).abs() < 0.05 && s.range().is_ok()).then_some(s)
}

fn wand(typ: &mut Typ, nr: u32, werte: &Teilwerte, titel: &str, book: &Book) -> R<()> {
    let mut b = typ.bauteil(nr).ok_or("Das Teil fehlt.")?.clone();
    let alt = b.item.clone();
    if werte.dicke.is_some() && werte.wandtyp.is_some() {
        return Err(format!("{titel}: Entweder die Dicke oder einen Wandtyp angeben, der Wandtyp bringt seine Dicke mit."));
    }
    if let Some(h) = werte.hoehe {
        b.item.height = h;
    }
    if let Some(d) = werte.dicke {
        if d < 0.01 {
            return Err(format!("{titel}: Die Dicke in Metern angeben, etwa 0,115."));
        }
        b.item.thick = d;
        if let Some(g) = &mut b.glaswand {
            // Eine Glastrennwand ist so dick wie ihre Profile.
            g.profil[1] = d;
            g.pruefe().map_err(|e| format!("{titel}: {e}"))?;
        }
        if b.aufbau.as_ref().is_some_and(|s| (f64::from(s.total()) - d * 1000.).abs() > 0.05) {
            b.aufbau = aufbau_fuer(d);
        }
    }
    let mut bezug = None;
    if let Some(n) = werte.wandtyp {
        if b.glaswand.is_some() {
            return Err(format!("{titel} ist eine Glastrennwand. Zuerst das Glasraster in einem Vorkommen entfernen und in den Typ übernehmen."));
        }
        let (_, dicke, aufbau) = book.types.wandaufbau(n).ok_or_else(|| {
            let da = book.types.wandtypen();
            let da: Vec<String> = da.iter().map(|(n, name, _)| format!("{n} „{name}“")).collect();
            let da = if da.is_empty() { "Im Projekt gibt es noch keinen.".into() } else { format!("Es gibt {}.", liste(&da, 6)) };
            format!("Den Wandtyp {n} gibt es nicht. {da}")
        })?;
        b.item.thick = dicke;
        b.aufbau = aufbau;
        bezug = Some(n);
    }
    (b.item.a, b.item.b) = (werte.von.unwrap_or(alt.a), werte.bis.unwrap_or(alt.b));
    if b.item.a.dist(b.item.b) < 0.05 {
        return Err(format!("{titel} wird zu kurz. Anfang und Ende weiter auseinander legen."));
    }
    let neu = b.item.clone();
    setzen(typ, nr, b);
    if let (Some(nummer), Some(Teil::Bauteil(b))) = (bezug, typ.teile.get_mut(&nr)) {
        // Die Höhe folgt weiter dem Geschoss und nicht dem Wandtyp.
        b.bauteiltyp = Some(Typbezug { nummer, lokal: 2 });
    }
    let verschoben = neu.a != alt.a || neu.b != alt.b;
    let mut bewegt = vec![(nr, alt.clone(), neu.clone())];
    if verschoben {
        for (k, t) in &mut typ.teile {
            let Teil::Bauteil(w) = t else { continue };
            if *k == nr || w.item.kind != Kind::Wall {
                continue;
            }
            let vor = w.item.clone();
            (w.item.a, w.item.b) = (follow(vor.a, &alt, &neu), follow(vor.b, &alt, &neu));
            if w.item.a.dist(w.item.b) < 0.05 {
                let anderes = format!("{} {k}", crate::app::name(Kind::Wall));
                return Err(format!("{titel}: Damit wird {anderes} zu kurz. Einen kleineren Weg wählen."));
            }
            if w.item != vor {
                bewegt.push((*k, vor, w.item.clone()));
            }
        }
    }
    for (k, vor, nach) in &bewegt {
        typ.wand_nachziehen(*k, vor, nach)?;
    }
    Ok(())
}

impl Typ {
    /// Öffnungen, Netzpunkte und bekleidete Bereiche folgen ihrer Wand.
    fn wand_nachziehen(&mut self, nr: u32, alt: &Item, neu: &Item) -> R<()> {
        for (k, t) in &mut self.teile {
            let Teil::Bauteil(o) = t else { continue };
            if o.item.host != nr || !o.item.kind.is_opening() {
                continue;
            }
            let ort = weitere::auf_neuer_wand(alt, neu, mitte(&o.item));
            let (station, breite) = (skalar(ort - neu.a, richtung(neu)), o.item.a.dist(o.item.b));
            let halb = breite * 0.5;
            if station < halb - TOL || station > neu.a.dist(neu.b) - halb + TOL {
                return Err(format!("{} {k} passt nicht mehr in die Wand. Zuerst die Öffnung versetzen.", crate::app::name(o.item.kind)));
            }
            o.item.set_opening_span(neu, station, breite);
            o.item.thick = neu.thick;
            auf_achse(&mut o.item, neu);
        }
        self.wandpunkte_nachziehen(alt, neu, |_| true);
        Ok(())
    }
}
