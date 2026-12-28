//! BIM-13 · Fenster und Öffnungen im Giebel. Der Wandkopf steht als ganzer
//! Körper im Modell, die Öffnung schneidet ihn wie bei einer Geschosswand.
//! Rahmen und Glas stammen aus denselben Körpern wie in 3D und im Schnitt.
use super::*;
use crate::baukoerper::dach::{
    giebel::Giebelart,
    wand::{Kopf, Wandkopf},
};

impl File {
    /// `wand` ist der Wandkopf mit seiner Lage im Geschoss.
    pub(super) fn giebelfenster(&mut self, wand: Location, m: &Meta, k: &Wandkopf, contained: &mut Vec<Id>) {
        let (a, u) = k.achse;
        let v = Pt::new(-u.y, u.x);
        for e in &k.fenster {
            let o = &e.oeffnung;
            let mitte = a + u * o.mitte;
            let at = self.place(wand.place, mitte.x, -mitte.y, o.unten, Some(u));
            let void = self.brick([-o.breite / 2., -k.dicke / 2. - 0.005, 0.], [o.breite, k.dicke + 0.01, o.hoehe], 0);
            let shape = self.body(&[void]);
            let key = format!("giebel/{}", o.id);
            let cut = self.root("OPENINGELEMENT", &key, &o.name, &format!("$,#{at},#{shape},'O-{}',.OPENING.", o.id));
            self.root("RELVOIDSELEMENT", &key, "", &format!("#{},#{cut}", wand.obj));
            let daten = [
                ("Host", identifier(&k.wand.to_string())),
                ("Roof", identifier(&k.dach)),
                ("SillHeight", length(o.unten)),
                ("Width", length(o.breite)),
                ("Height", length(o.hoehe)),
            ];
            self.properties(cut, &key, &format!("O-{}", o.id), &daten);
            if o.art != Giebelart::Fenster {
                continue;
            }
            let quader = |t: &Kopf| {
                let lokal = |p: &Pt| ((p.x - mitte.x) * u.x + (p.y - mitte.y) * u.y, -((p.x - mitte.x) * v.x + (p.y - mitte.y) * v.y));
                let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                for (x, y) in t.ring.iter().map(lokal) {
                    lo = [lo[0].min(x), lo[1].min(y)];
                    hi = [hi[0].max(x), hi[1].max(y)];
                }
                ([lo[0], lo[1], t.unten - o.unten], [hi[0] - lo[0], hi[1] - lo[1], t.oben.at(t.ring[0]) - t.unten])
            };
            let mut solids = Vec::new();
            for (t, glas) in &e.teile {
                let (ort, mass) = quader(t);
                solids.push(self.brick(ort, mass, if *glas { GLASS } else { FRAME }));
            }
            let pos = self.place(at, 0., 0., 0., None);
            let rep = self.body(&solids);
            let key = format!("giebelfenster/{}", o.id);
            let elem = self.root(
                "WINDOW",
                &key,
                &o.name,
                &format!("$,#{pos},#{rep},'{}',{},{},.WINDOW.,.NOTDEFINED.,$", o.id, real(o.hoehe), real(o.breite)),
            );
            self.root("RELFILLSELEMENT", &key, "", &format!("#{cut},#{elem}"));
            self.properties(elem, &key, &format!("{} {}", tr(m, ["Fenster", "Finestra", "Window", "Fenêtre"]), o.name), &daten);
            contained.push(elem);
        }
    }
}
