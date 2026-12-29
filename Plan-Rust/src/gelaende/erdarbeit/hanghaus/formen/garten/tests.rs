//! LAND-09 · Abnahme am synthetischen Garten. Die Sollwerte sind von Hand
//! gerechnet, siehe `Test/LAND-09/Handrechnung.md`.
use super::{
    super::netztest::{nahe, standort, Tisch},
    bilanz::{aenderungen, Bilanz, Menge},
    konflikt::{Meldung, Stufe},
    vorgang::Gartenvorgang,
    *,
};
use crate::{
    agent::fachauftraege::{probe, Anfrage},
    grundstueck::{
        umgebung::{Ebene, Ebenenart, Form, Hoehen, Objekt},
        Bezug, Grundstueck, Lage,
    },
};
use eframe::egui::{vec2, Context};
use serde_json::json;

const CSV: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");

struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
}
impl Fall {
    fn neu(base: Site) -> Self {
        let mut forms = base.forms();
        forms.reference = None;
        let s = Study::prepare(&base, &forms).unwrap();
        Self { base, forms, s }
    }
    /// Hanggrundstück mit dem Zugang aus LAND-08.
    fn mit_zugang() -> Self {
        let mut f = Self::neu(standort(CSV, 100.64));
        let (forms, s, _) =
            f.s.wege_aendern(&f.base, &f.forms, &beispiel::wege())
                .unwrap();
        (f.forms, f.s) = (forms, s);
        f
    }
    /// Ausgangslage der Handrechnung.
    fn garten() -> Self {
        let mut f = Self::mit_zugang();
        f.tu(&beispiel::vorgaenge()).unwrap();
        f
    }
    fn tu(&mut self, v: &[Gartenvorgang]) -> R<()> {
        let (f, s, _) = self.s.garten_aendern(&self.base, &self.forms, v)?;
        (self.forms, self.s) = (f, s);
        Ok(())
    }
    #[track_caller]
    fn fehler(&mut self, v: Gartenvorgang, soll: &str) {
        let vorher = self.forms.clone();
        let m = self.tu(&[v]).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
        assert_eq!(self.forms, vorher);
    }
    fn g(&self) -> &Garten {
        self.s.garten().unwrap()
    }
    fn b(&self) -> Bilanz {
        self.s.garten_bilanz(&[])
    }
    fn meldungen(&self) -> Vec<Meldung> {
        self.s.garten_pruefen(&self.b())
    }
    fn konflikte(&self) -> Vec<Meldung> {
        let mut v = self.meldungen();
        v.retain(|m| m.stufe == Stufe::Konflikt);
        v
    }
    fn teil(&self, name: &str) -> Flaeche {
        let mut v = self.g().flaechen.iter();
        v.find(|f| f.name == name).unwrap().clone()
    }
    fn linde(&self) -> Baum {
        self.g().baeume[0].clone()
    }
}
fn weg(name: &str) -> Gartenvorgang {
    Gartenvorgang::Entfernen { name: name.into() }
}
fn schicht(m: &[Menge], name: &str, stoff: &str) -> f64 {
    let mut v = m.iter().filter(|q| q.name == name && q.stoff == stoff);
    let wert = v.next().unwrap().volumen.unwrap();
    assert!(v.next().is_none(), "{name} · {stoff} steht doppelt");
    wert
}
/// Flächen, Schichten und Pflanzliste eines Standes gegen die Handrechnung.
#[track_caller]
fn stand(f: &Fall, beet: f64, rasen: f64, stauden: u32) {
    let b = f.b();
    let m2 = |n: &str| b.feld(n).unwrap().m2;
    nahe(b.grundstueck, 576.);
    nahe(m2("Zugang"), 16.);
    nahe(m2("Gartenmauer"), 1.);
    nahe(m2("Terrasse Süd"), 20.);
    nahe(m2("Staudenbeet"), beet);
    nahe(m2("Rasen Süd"), rasen);
    nahe(b.ohne, 431.);
    // Jede Stelle zählt genau einmal.
    nahe(b.felder.iter().map(|f| f.m2).sum::<f64>() + b.ohne, 576.);
    nahe(b.pflege(), 108.);
    nahe(b.versiegelt(), 33.);
    nahe(b.versiegelung_offen(), 431.);

    let m = b.mengen(f.g());
    nahe(schicht(&m, "Terrasse Süd", "Betonplatten"), 0.8);
    nahe(schicht(&m, "Terrasse Süd", "Splitt"), 0.8);
    nahe(schicht(&m, "Terrasse Süd", "Schottertragschicht"), 6.);
    nahe(schicht(&m, "Staudenbeet", "Oberboden"), beet * 0.3);
    nahe(schicht(&m, "Rasen Süd", "Oberboden"), rasen * 0.15);
    nahe(schicht(&m, "Gartenmauer", "Naturstein"), 1.);
    let zaun = m.iter().find(|q| q.stoff == "Lärche" && q.einheit == "m");
    nahe(zaun.unwrap().laenge.unwrap(), 8.8);
    let tore = m.iter().filter(|q| q.stoff == "Stahl verzinkt");
    assert_eq!(tore.map(|q| q.stueck).collect::<Vec<_>>(), [Some(1)]);
    let ids = m.iter().map(|q| &q.kennung).collect::<HashSet<_>>();
    assert_eq!(ids.len(), m.len(), "Jede Menge hat eine eigene Kennung");

    let p = b.pflanzliste(f.g());
    let zeile = |art: &str| {
        let v = p.iter().filter(|z| z.art == art).collect::<Vec<_>>();
        assert_eq!(v.len(), 1, "{art}");
        v[0].stueck
    };
    assert_eq!(zeile("Stauden"), Some(stauden));
    assert_eq!(zeile("Tilia cordata"), Some(1));
    nahe(p.iter().filter_map(|z| z.pflege).sum(), 108.);
}

#[test]
fn garten_terrasse_verschieben_wie_in_der_handrechnung() {
    let mut f = Fall::garten();
    stand(&f, 12., 96., 48);
    assert!(f.konflikte().is_empty(), "{:?}", f.konflikte());
    let kennungen = |f: &Fall| {
        let m = f.b().mengen(f.g());
        m.into_iter().map(|q| q.kennung).collect::<Vec<_>>()
    };
    let (vorher, alt) = (kennungen(&f), f.b().beschreiben(f.g()));

    f.tu(&[beispiel::verschieben()]).unwrap();
    stand(&f, 6., 102., 24);
    assert_eq!(kennungen(&f), vorher, "Die Kennungen bleiben");

    // Der Konflikt steht genau einmal da und nennt beide Teile.
    let k = f.konflikte();
    assert_eq!(k.len(), 1, "{k:?}");
    assert_eq!(k[0].teile, ["Linde", "Terrasse Süd"]);
    nahe(k[0].fehlt.unwrap(), 1.5);
    let halb = (4. * 0.5_f64.acos() - 3_f64.sqrt()) / 2.;
    nahe(halb, 1.228_369_698_6);
    nahe(k[0].im_wurzelbereich.unwrap(), halb);
    assert!(k[0].text.contains("1,00 m, verlangt sind 2,50 m"), "{k:?}");
    assert!(k[0].text.contains("0,38 m tief"), "{k:?}");
    assert!(!k[0].hilfe.is_empty());

    // Die Prüfansicht nennt nur, was sich ändert.
    let v = aenderungen(alt, f.b().beschreiben(f.g()));
    let zeile = |t: &str| {
        let z = v.iter().find(|z| z.0 == t).unwrap_or_else(|| panic!("{t}: {v:?}"));
        (z.1.clone().unwrap(), z.2.clone().unwrap())
    };
    let (a, b) = zeile("Terrasse Süd · Lage");
    assert!(a.contains("X 8,00 bis 13,00") && b.contains("X 10,00 bis 15,00"));
    let (a, b) = zeile("Staudenbeet · Stauden");
    assert!(a.starts_with("48 Stück") && b.starts_with("24 Stück"));
    assert!(!v.iter().any(|z| z.0.starts_with("Gartenmauer")), "{v:?}");
    assert!(!v.iter().any(|z| z.0 == "Pflegefläche"), "{v:?}");
}

#[test]
fn garten_kennungen_bleiben_und_kommen_nicht_wieder() {
    let mut f = Fall::garten();
    let alt = f.teil("Terrasse Süd");
    // Eine Schicht wird dicker, eine neue kommt dazu.
    let mut neu = alt.clone();
    neu.schichten[2].dicke = 0.35;
    neu.schichten.insert(
        1,
        Schicht {
            id: 0,
            baustoff: "Drainagematte".into(),
            dicke: 0.01,
        },
    );
    f.tu(&[Gartenvorgang::FlaecheSetzen { flaeche: neu }]).unwrap();
    let ist = f.teil("Terrasse Süd");
    assert_eq!(ist.id, alt.id);
    let id = |k: usize| ist.schichten[k].id;
    assert_eq!([id(0), id(2), id(3)], [0, 1, 2].map(|k| alt.schichten[k].id));
    let hoechste = f.g().zaehler;
    assert_eq!(id(1), hoechste);
    // Ohne Kennungen, so wie der Agent es schickt, gilt der Baustoff.
    let mut nackt = ist.clone();
    nackt.id = 0;
    nackt.schichten.iter_mut().for_each(|s| s.id = 0);
    f.tu(&[Gartenvorgang::FlaecheSetzen { flaeche: nackt }]).unwrap();
    assert_eq!(f.teil("Terrasse Süd"), ist);
    // Umbenennen ändert die Kennung nicht, Entfernen gibt sie nicht frei.
    f.tu(&[Gartenvorgang::Umbenennen {
        name: "Terrasse Süd".into(),
        neu: "Sitzplatz".into(),
    }])
    .unwrap();
    assert_eq!(f.teil("Sitzplatz").id, alt.id);
    f.tu(&[weg("Sitzplatz")]).unwrap();
    f.tu(&[Gartenvorgang::FlaecheSetzen { flaeche: alt }]).unwrap();
    assert!(f.teil("Terrasse Süd").id > hoechste);
}

#[test]
fn garten_zustand_und_offene_angaben() {
    let mut f = Fall::garten();
    // Entfällt die Terrasse, liegt dort wieder Rasen.
    f.tu(&[Gartenvorgang::ZustandSetzen {
        name: "Terrasse Süd".into(),
        zustand: Zustand::Entfall,
    }])
    .unwrap();
    let b = f.b();
    assert!(b.feld("Terrasse Süd").is_none());
    nahe(b.feld("Rasen Süd").unwrap().m2, 116.);
    let m = b.mengen(f.g());
    let weg = m.iter().filter(|q| q.zustand == Zustand::Entfall);
    let weg = weg.map(|q| q.flaeche).collect::<Vec<_>>();
    assert_eq!(weg.len(), 1);
    nahe(weg[0].unwrap(), 20.);

    // Ohne Werte bleibt der Baum ungeprüft und wird genannt.
    let mut f = Fall::garten();
    let mut linde = f.linde();
    (linde.wurzel, linde.schutz) = (None, None);
    f.tu(&[
        Gartenvorgang::BaumSetzen { baum: linde },
        beispiel::verschieben(),
    ])
    .unwrap();
    assert!(f.konflikte().is_empty());
    let m = f.meldungen();
    let offen = m.iter().find(|m| m.betrifft("Linde")).unwrap();
    assert_eq!(offen.stufe, Stufe::Offen);
    assert!(offen.text.contains("Wurzelbereich, Schutzabstand"));
    // Der Zugang hat noch keinen Aufbau, der Versiegelungsgrad ist da.
    let zugang = m.iter().filter(|m| m.betrifft("Zugang"));
    let zugang = zugang.collect::<Vec<_>>();
    assert_eq!(zugang.len(), 1);
    assert!(zugang[0].text.contains("keinen Aufbau"));

    // Krone 5 m, das Haus steht 1 m neben dem Stamm.
    let haus = [
        Pt::new(12., 19.),
        Pt::new(15., 19.),
        Pt::new(15., 22.),
        Pt::new(12., 22.),
    ];
    let b = f.s.garten_bilanz(&[haus.to_vec()]);
    nahe(b.feld("Gebäude").unwrap().m2, 9.);
    let m = f.s.garten_pruefen(&b);
    assert!(m
        .iter()
        .any(|m| m.stufe == Stufe::Offen && m.text.contains("1,50 m über das Gebäude")));
}

#[test]
fn garten_weist_unvollstaendiges_ab() {
    let mut f = Fall::garten();
    let mut t = f.teil("Terrasse Süd");
    t.versiegelung = Some(Angabe {
        wert: 80.,
        quelle: String::new(),
    });
    f.fehler(Gartenvorgang::FlaecheSetzen { flaeche: t }, "fehlt die Quelle");
    let mut t = f.teil("Terrasse Süd");
    t.ring[1].x = 30.;
    f.fehler(
        Gartenvorgang::FlaecheSetzen { flaeche: t },
        "nicht ganz im Grundstück",
    );
    let mut t = f.teil("Terrasse Süd");
    t.schichten[0].baustoff.clear();
    f.fehler(Gartenvorgang::FlaecheSetzen { flaeche: t }, "Baustoff");
    let mut t = f.teil("Terrasse Süd");
    t.pflanzen = f.teil("Staudenbeet").pflanzen;
    f.fehler(Gartenvorgang::FlaecheSetzen { flaeche: t }, "Pflanzfläche");
    let mut t = f.teil("Staudenbeet");
    t.pflanzen[0].stueck = Some(3);
    f.fehler(Gartenvorgang::FlaecheSetzen { flaeche: t }, "Entweder");
    let mut t = f.teil("Terrasse Süd");
    t.name = "linde".into();
    f.fehler(Gartenvorgang::FlaecheSetzen { flaeche: t }, "zweimal");
    let mut l = f.g().linien[1].clone();
    l.tore[0].ab = 9.5;
    f.fehler(Gartenvorgang::LinieSetzen { linie: l }, "Tor 1 reicht");
    let mut b = f.g().belaege[0].clone();
    b.weg = "Hofweg".into();
    f.fehler(Gartenvorgang::BelagSetzen { belag: b }, "gibt es nicht");
    let schiebe = |name: &str| Gartenvorgang::Verschieben {
        name: name.into(),
        dx: 1.,
        dy: 0.,
    };
    f.fehler(schiebe("Linde"), "steht schon");
    f.fehler(schiebe("Zugang"), "Verkehrsfläche");
    f.fehler(schiebe("Hof"), "gibt es im Garten nicht");
    // Scheitert ein Schritt, gilt keiner.
    let vorher = f.forms.clone();
    let m = f.tu(&[beispiel::verschieben(), weg("Hof")]).unwrap_err();
    assert!(m.starts_with("Schritt 2"), "{m}");
    assert_eq!(f.forms, vorher);
}

#[test]
fn garten_speichern_und_zuruecknehmen() {
    let f = Fall::garten();
    let mut p = Plan::new(&Default::default());
    p.book.site = f.base.clone();
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: f.s.site.clone(),
    }
    .apply(&mut p)
    .unwrap();
    let path = std::env::temp_dir().join(format!("kionov-garten-{}.kplan", std::process::id()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.site, f.s.site);
    stand(&Fall::neu(geladen.site), 12., 96., 48);
    // Ein Schritt zurück, und der Garten ist wieder weg.
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, f.base);
    // Ohne Freianlagen steht nichts Neues in der Datei.
    let text = serde_json::to_string(&Fall::mit_zugang().forms).unwrap();
    assert!(!text.contains("garten"));
}

/// Fläche einer Farbe im Grundriss.
fn gefaerbt(v: impl Iterator<Item = [Pt; 3]>) -> f64 {
    v.map(|p| {
        let (a, b) = (p[1] - p[0], p[2] - p[0]);
        (a.x * b.y - a.y * b.x).abs() / 2.
    })
    .sum()
}
#[test]
fn garten_im_bild_und_als_koerper() {
    use bilanz::Feldart;
    let mut f = Fall::garten();
    f.tu(&[beispiel::verschieben()]).unwrap();
    for (art, soll) in [
        (Feldart::Terrasse, 20.),
        (Feldart::Pflanzflaeche, 6.),
        (Feldart::Rasen, 102.),
    ] {
        let farbe = koerper::farbe(art).unwrap();
        let editor = f.s.terrain.iter().filter(|q| q.rgb == farbe);
        let editor = editor.map(|q| q.v.map(|p| Pt::new(p[0], p[1])));
        nahe(gefaerbt(editor), soll);
        let haus = f.s.site.mesh().into_iter().filter(|q| q.color == farbe);
        nahe(gefaerbt(haus.map(|q| q.points.map(|p| p.0))), soll);
    }
    // Das Teilen der Dreiecke verändert das Gelände nicht.
    let alle = f.s.terrain.iter();
    let alle = alle.map(|q| q.v.map(|p| Pt::new(p[0], p[1])));
    nahe(gefaerbt(alle), 576.);

    // Geschlossene Körper: Fläche mal Dicke und Breite mal Tiefe mal Höhe.
    let p = projekt(&f);
    let teile = koerper::teile(&p.book);
    let inhalt = |name: &str| {
        let t = teile.iter().find(|t| t.name == name).unwrap();
        let v = t.faces.iter().map(|q| {
            let [a, b, c] = q.points.map(|(p, z)| [p.x, p.y, z]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        });
        v.sum::<f64>().abs() / 6.
    };
    nahe(inhalt("Terrasse Süd"), 20. * 0.38);
    nahe(inhalt("Staudenbeet"), 6. * 0.3);
    nahe(inhalt("Bank"), 1.6 * 0.5 * 0.45);
}

/// Projekt mit dem Beispielhaus und einer weiteren Wand.
fn projekt(f: &Fall) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    probe::weiterzeichnen(&mut p);
    p.book.site = f.s.site.clone();
    p
}
/// Bauteile des Gartens im IFC-Export. Türen und Möbel der Häuser stehen in
/// denselben Klassen, deshalb zählt der Unterschied zum Projekt ohne Garten.
#[track_caller]
fn garten_im_ifc(mit: &str, ohne: &str) {
    for (k, n) in [
        ("IFCCOVERING", 2),
        ("IFCGEOGRAPHICELEMENT", 3),
        ("IFCRAILING", 1),
        ("IFCDOOR", 1),
        ("IFCLIGHTFIXTURE", 1),
        ("IFCFURNISHINGELEMENT", 1),
    ] {
        let zahl = |t: &str| t.matches(&format!("={k}(")).count();
        assert_eq!(zahl(mit), zahl(ohne) + n, "{k}");
    }
}
#[test]
fn garten_in_mengen_ifc_und_versiegelung() {
    let mut f = Fall::garten();
    f.tu(&[beispiel::verschieben()]).unwrap();
    let p = projekt(&f);
    let t = tabelle::tabellen(&p.book, &p.book.meta);
    assert_eq!(t.len(), 3);
    for t in &t {
        assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    }
    let beet = f.teil("Staudenbeet");
    let zeile = t[0].rows.iter().find(|r| r[0] == kennung(beet.id));
    assert_eq!(zeile.unwrap()[5], "6,00");
    let summe = t[2].rows.last().unwrap();
    assert_eq!((summe[4].as_str(), summe[6].as_str()), ("576,00", "33,00"));

    // Dieselben Flächen stehen der Regenwasserrechnung offen.
    let (v, ohne) = bilanz::versiegelung(&p.book).unwrap();
    nahe(ohne, 431.);
    let dicht = v.iter().map(|q| q.m2 * q.grad.as_ref().unwrap().0 / 100.);
    nahe(dicht.sum(), 33.);
    for q in &v {
        nahe(bau::inhalt(&q.flaeche), q.m2);
    }

    let mut leer = p.book.clone();
    leer.site = Site::default();
    for s in crate::ifc_schema::Schema::ALLE {
        let ifc = |b| crate::ifc_check::checked_schema(&p.doc, b, &p.book.meta, s).unwrap();
        let ((text, inv), (ohne, _)) = (ifc(&p.book), ifc(&leer));
        garten_im_ifc(&text, &ohne);
        assert!(text.contains(&kennung(beet.id)));
        assert!(!inv.objects.is_empty());
    }
}

/// BIM-40: Der Export läuft je Haus. Der Garten steht trotzdem nur einmal in
/// der Datei und in den Mengen, und zwar bei dem Haus, zu dem er gehört.
#[test]
fn garten_bei_mehreren_haeusern_nur_einmal() {
    let mut f = Fall::garten();
    f.tu(&[beispiel::verschieben()]).unwrap();
    let mut p = projekt(&f);
    let anzahl = koerper::teile(&p.book).len();
    crate::hausgruppe::tests::nachbar(&mut p);
    p.book.hausgruppe.haeuser[1].hoehe = 0.4;
    let ifc = |p: &Plan| {
        let s = crate::ifc_schema::Schema::Ifc4;
        let t = crate::ifc::write_schema(&p.doc, &p.book, &p.book.meta, s).unwrap();
        // Doppelte Kennungen weist die Inventur ab.
        crate::ifc_check::read(t.as_bytes()).unwrap();
        t
    };
    // Lage des zweiten Hauses. Ohne Garten steht dort nur das Gebäude.
    let am_nachbarn = |t: &str| t.matches("IFCCARTESIANPOINT((40.,0.,0.4))").count();

    let mit = ifc(&p);
    let garten = std::mem::take(&mut p.book.site);
    let ohne = ifc(&p);
    garten_im_ifc(&mit, &ohne);
    assert_eq!((am_nachbarn(&mit), am_nachbarn(&ohne)), (1, 1));

    // Gehört das Gelände zum zweiten Haus, liegt der Garten dort.
    let zweites = p.book.hausgruppe.haeuser[1].inhalt.take().unwrap();
    let mut b = zweites.book().clone();
    b.site = garten.clone();
    let neu = crate::hausgruppe::Ruhend::neu(zweites.doc().clone(), b);
    p.book.hausgruppe.haeuser[1].inhalt = Some(neu);
    let mit = ifc(&p);
    garten_im_ifc(&mit, &ohne);
    assert_eq!(am_nachbarn(&mit), 1 + anzahl);

    // Auch in den Mengen aller Häuser zählt jede Fläche einmal.
    p.book.hausgruppe.haeuser[1].inhalt = Some(zweites);
    p.book.site = garten;
    let titel = tabelle::tabellen(&p.book, &p.book.meta).remove(0).title;
    let m = &p.book.meta;
    let v = crate::hausgruppe::mengen::tabellen(&p.doc, &p.book, m, &Default::default());
    let t = v.iter().find(|t| t.title == titel).unwrap();
    let beet = kennung(f.teil("Staudenbeet").id);
    assert_eq!(t.rows.iter().filter(|r| r[1] == beet).count(), 1);
}

/// BIM-47: Das zweite Haus steht auf dem Grundstück und belegt dort Fläche.
/// Sollwerte in Test/BIM-47/Handrechnung.md, Abschnitt 4.
#[test]
fn flaechenbilanz_zaehlt_alle_haeuser() {
    let mut p = projekt(&Fall::garten());
    crate::hausgruppe::tests::nachbar(&mut p);
    let mut stelle = |x: f64, y: f64, drehung: f64| {
        let h = &mut p.book.hausgruppe.haeuser[1];
        (h.lage, h.drehung) = (Pt::new(x, y), drehung);
        let b = bilanz::auswertung(&p.book).unwrap().1;
        nahe(b.felder.iter().map(|f| f.m2).sum::<f64>() + b.ohne, 576.);
        let m2 = |n: &str| b.feld(n).map_or(0., |f| f.m2);
        [m2("Gebäude"), m2("Staudenbeet"), m2("Rasen Süd"), b.ohne]
    };
    for (lage, soll) in [
        // Außerhalb des Grundstücks zählt das Haus nicht.
        ((40., 0., 0.), [0., 12., 96., 431.]),
        ((14., 1., 0.), [55.29, 12., 96., 375.71]),
        ((14., 12., 90.), [55.29, 12., 96., 375.71]),
        ((14., 8., 0.), [55.29, 6.7275, 90.7275, 386.255]),
    ] {
        let ist = stelle(lage.0, lage.1, lage.2);
        ist.into_iter().zip(soll).for_each(|(a, b)| nahe(a, b));
    }
}

#[test]
fn garten_baum_der_umgebung_zaehlt_nur_einmal() {
    let lage = Lage {
        ursprung: [500_000., 5_200_000.],
        drehung: 0.,
    };
    let baum = |x: f64, y: f64| Objekt {
        name: String::new(),
        form: Form::Punkt,
        punkte: vec![lage.gitter(Pt::new(x, y))],
        hoehen: Hoehen {
            gelaende: Some(100.),
            traufe: None,
            oben: Some(108.),
        },
    };
    let mut site = Fall::mit_zugang().s.site;
    site.grundstueck = Some(Box::new(Grundstueck {
        bezug: Bezug::erkennen("EPSG:25832").unwrap().bezug,
        kataster: None,
        kontext: vec![],
        auswahl: vec![],
        lage: Some(lage),
        kontrollen: vec![],
        entwurf: vec![],
        flaechen: vec![],
        ebenen: vec![Ebene {
            name: "Bäume".into(),
            art: Ebenenart::Baum,
            quelle: "Synthetische Daten".into(),
            stand: "2026-12-28".into(),
            hoehensystem: "Lokal".into(),
            datei: None,
            // Einer auf dem Grundstück, einer beim Nachbarn, einer weit weg.
            objekte: vec![baum(16., 20.), baum(26., 12.), baum(80., 12.)],
            bild: None,
            sichtbar: true,
        }],
        auflagen: Default::default(),
    }));
    let mut f = Fall::neu(site);
    assert_eq!(f.s.umgebungsbaeume().len(), 2);
    let nimm = |nummer: usize, name: &str| Gartenvorgang::BaumUebernehmen {
        ebene: "Bäume".into(),
        nummer,
        name: name.into(),
        art: "Tilia cordata".into(),
    };
    f.tu(&[nimm(1, "Linde")]).unwrap();
    let b = f.linde();
    assert_eq!((b.zustand, b.hoehe), (Zustand::Bestand, Some(8.)));
    nahe(b.ort.dist(Pt::new(16., 20.)), 0.);
    assert_eq!(f.s.umgebungsbaeume().len(), 1);
    assert_eq!(f.b().pflanzliste(f.g()).len(), 1);
    f.fehler(nimm(1, "Linde 2"), "schon übernommen");
    f.fehler(nimm(9, "Linde 2"), "gibt es in der Ebene");
    // LAND-13 · In 3D steht er einmal. Ohne Krone zeigt ihn die Umgebung, mit
    // Krone der Garten. Entfällt er, zeigt ihn niemand.
    let in_3d = |f: &Fall| {
        let u = crate::grundstueck::umgebung::koerper::bilden(&f.s.site);
        (u.ebenen[0].gezeigt.len(), u.ebenen[0].im_garten)
    };
    assert_eq!(in_3d(&f), (3, 0));
    let mut q = f.linde();
    q.krone = Some(Angabe {
        wert: 5.,
        quelle: "Prüfwert, synthetisch".into(),
    });
    f.tu(&[Gartenvorgang::BaumSetzen { baum: q }]).unwrap();
    assert_eq!(in_3d(&f), (2, 1));
    for zustand in [Zustand::Entfall, Zustand::Bestand] {
        let name = "Linde".into();
        f.tu(&[Gartenvorgang::ZustandSetzen { name, zustand }]).unwrap();
        assert_eq!(in_3d(&f), (2, 1));
    }
    // Rückt der Baum in der Umgebung, meldet es der Garten.
    assert!(f.s.verwaiste_baeume().is_empty());
    let mut site = f.s.site.clone();
    let g = site.grundstueck.as_mut().unwrap();
    g.ebenen[0].objekte[0] = baum(17., 20.);
    let f = Fall::neu(site);
    assert_eq!(f.s.verwaiste_baeume().len(), 1);
    let m = f.meldungen();
    assert!(m.iter().any(|m| m.text.contains("nicht mehr an dieser Stelle")));
}

#[test]
fn garten_agent_und_hand_mit_gleicher_wirkung() {
    let quelle = "Prüfwert, synthetisch";
    let plan = || {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.entry.open = false;
        p.konto.ohne_ki();
        p.book.site = Fall::garten().s.site;
        p
    };
    // Freianlagen: Terrasse verschieben und eine Schicht ändern.
    let gut = json!({"vorgaenge": [
        {"vorgang": "verschieben", "name": "Terrasse Süd", "dx": 2, "dy": 0},
        {"vorgang": "flaeche_setzen", "flaeche": {"name": "Kiesplatz", "art": "belag",
            "ring": [{"x": 18, "y": 2}, {"x": 21, "y": 2}, {"x": 21, "y": 4}, {"x": 18, "y": 4}],
            "schichten": [{"baustoff": "Kies", "dicke": 0.05}],
            "versiegelung": {"wert": 30, "quelle": quelle}}},
    ]});
    let mut falsch = gut.clone();
    falsch["vorgaenge"][0]["name"] = json!("Hof");
    let mut p = plan();
    let fall = probe::Fall {
        fach: &fachauftrag::FREIANLAGEN,
        gut,
        unbekannt: falsch,
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut p, &fall);
    assert!(
        v.unsicher.iter().any(|t| t.contains("Es fehlen 1,50 m")),
        "{v:?}"
    );
    (fall.fach.ausfuehren)(&mut p, &fall.gut.to_string()).unwrap();
    let mut hand = Fall::neu(Fall::garten().s.site);
    hand.tu(&[
        beispiel::verschieben(),
        Gartenvorgang::FlaecheSetzen {
            flaeche: Flaeche {
                id: 0,
                name: "Kiesplatz".into(),
                art: Flaechenart::Belag,
                zustand: Zustand::Planung,
                ring: [(18., 2.), (21., 2.), (21., 4.), (18., 4.)]
                    .map(|(x, y)| Pt::new(x, y))
                    .to_vec(),
                schichten: vec![Schicht {
                    id: 0,
                    baustoff: "Kies".into(),
                    dicke: 0.05,
                }],
                versiegelung: Some(Angabe {
                    wert: 30.,
                    quelle: quelle.into(),
                }),
                pflege: String::new(),
                pflanzen: vec![],
            },
        },
    ])
    .unwrap();
    assert_eq!(p.book.site, hand.s.site);

    // Die Prüfung allein gibt nur Auskunft.
    let frage = json!({"pruefen": ["Terrasse Süd"]}).to_string();
    let v = (fall.fach.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft);
    assert!(v.unsicher.iter().any(|t| t.contains("Wurzelbereich")));
    assert!((fall.fach.ausfuehren)(&mut p, &frage).is_err());

    // Bäume: neu pflanzen mit Angaben aus dem Auftrag.
    let gut = json!({"vorgaenge": [
        {"vorgang": "baum_setzen", "baum": {"name": "Apfelbaum", "art": "Malus domestica",
            "groesse": "Hochstamm", "ort": {"x": 20, "y": 14},
            "wurzel": {"wert": 1.5, "quelle": quelle}}},
    ]});
    let mut falsch = gut.clone();
    falsch["vorgaenge"][0] = json!({"vorgang": "baum_uebernehmen", "ebene": "Bäume",
        "nummer": 7, "name": "Eiche", "art": "Quercus robur"});
    let fall = probe::Fall {
        fach: &fachauftrag::BAEUME,
        gut,
        unbekannt: falsch,
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut plan(), &fall);
    assert!(v.unsicher.iter().any(|t| t.contains("Schutzabstand")));

    // Der Auszug mit dem ganzen Garten passt in beide Anfragen.
    for f in [&fachauftrag::FREIANLAGEN, &fachauftrag::BAEUME] {
        Anfrage::neu(&plan(), f, "Prüfe den Garten.").unwrap();
    }
}

#[test]
fn garten_bedienung_am_einstieg() {
    let mut t = Tisch::neu(Fall::mit_zugang().s.site, vec2(1440., 900.));
    let vorher = t.p.book.site.clone();
    t.waehle("Lageplan");
    t.waehle("Freianlagen");
    t.waehle("Terrasse zeichnen");
    for (x, y) in [(8., 16.), (13., 16.), (13., 20.), (8., 20.)] {
        let at = t.ort(x, y);
        t.klick(at);
    }
    let pts = t.e().garten.neu.clone().unwrap().1;
    assert_eq!(pts.len(), 4);
    t.waehle("Teil anlegen");
    let hinweis = t.e().netz.meldung.clone();
    assert!(t.e().params.garten.is_some(), "{hinweis}");
    assert_eq!(t.e().garten.gewaehlt.as_deref(), Some("Terrasse"));
    // Die Auswertung folgt ohne weiteren Klick.
    t.ort(0., 0.);
    nahe(t.e().garten.bilanz.feld("Terrasse").unwrap().m2, 20.);
    assert!(!t.e().garten.meldungen.is_empty());
    // Ohne Art entsteht kein Baum.
    t.waehle("Baum setzen");
    let at = t.ort(18., 6.);
    t.klick(at);
    assert!(t.e().params.garten.as_ref().unwrap().baeume.is_empty());
    t.e().garten.stoff = "Tilia cordata".into();
    let at = t.ort(18., 6.);
    t.klick(at);
    assert_eq!(t.e().params.garten.as_ref().unwrap().baeume.len(), 1);
    t.waehle("Änderungen prüfen");
    t.waehle("Gelände übernehmen");
    assert!(t.p.land_tools.is_none());
    let da = t.p.book.site.forms().garten.unwrap();
    assert_eq!((da.flaechen.len(), da.baeume.len()), (1, 1));
    assert!(t.p.apply_step(false).unwrap());
    assert_eq!(t.p.book.site, vorher);
}

/// REG-04: Die Karte im Bereich „Grundstück“ zeigt alle Freianlagen. Bestand
/// und Entfall sind gestrichelt, entfallende Bäume ohne Krone.
#[test]
fn freianlagen_fuer_die_grundstueckskarte() {
    let f = Fall::garten();
    let g = f.g();
    let zuege = f.s.site.freianlagen();
    let linien: usize = g.linien.iter().map(|l| l.zerlegt()).map(|(a, b)| a.len() + b.len()).sum();
    let kronen = g.baeume.iter().filter(|b| b.krone.is_some() && b.zustand != Zustand::Entfall).count();
    let soll = g.flaechen.len() + linien + g.baeume.len() + kronen + g.dinge.len();
    assert_eq!(zuege.len(), soll);
    let erste = &zuege[0];
    assert_eq!(erste.punkte.len(), g.flaechen[0].ring.len() + 1);
    assert_eq!(erste.gestrichelt, g.flaechen[0].zustand != Zustand::Planung);
    assert!(Site::default().freianlagen().is_empty());
}
