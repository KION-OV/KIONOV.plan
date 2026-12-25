//! Verlauf der drei Ebenen am Anschluss und die Stellen, an denen er
//! unterbrochen, zu knapp oder nicht festgelegt ist. Reine Funktionen.
use super::{freigabestand, kurzhash, Abdichtung, Band, Detail, Freigabestand, Grundlage};
use crate::{
    anschlusskante::{zahl, Befundart, Hoehenart, Kantenart, Schicht},
    detail::material::System,
    detailauftrag::Anschluss,
    oeffnung::Seite,
};
use serde::Serialize;

/// Maße unter 0,05 mm sind Rechenrauschen.
pub(super) const RAUSCHEN: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ebene {
    Daemmung,
    Innen,
    Aussen,
}
impl Ebene {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Daemmung => "Dämmung",
            Self::Innen => "Innere Abdichtung",
            Self::Aussen => "Äußere Abdichtung",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stellenart {
    /// Angaben im Modell passen nicht zusammen.
    Konflikt,
    /// Zwei Bauteile beanspruchen denselben Raum (DET-04).
    Kollision,
    /// An der Achse der Befestigung liegt keine tragende Schicht.
    KeinGrund,
    Randabstand,
    /// Einbauraum oder Bauteil ist zu klein.
    Platz,
    /// Die Ebene endet, bevor sie den Rahmen erreicht.
    Unterbrechung,
    /// Neben dem Rahmen fehlt der Grund, auf dem die Ebene weiterläuft.
    NichtAngeschlossen,
    /// Die nötige Überdeckung passt nicht.
    Ueberdeckung,
    /// Eine Festlegung oder ihre Quelle fehlt.
    Offen,
    /// Zu beachten. Verhindert keine Freigabe.
    Hinweis,
}
impl Stellenart {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Konflikt => "Konflikt",
            Self::Kollision => "Kollision",
            Self::KeinGrund => "Kein Befestigungsgrund",
            Self::Randabstand => "Randabstand fehlt",
            Self::Platz => "Platz fehlt",
            Self::Unterbrechung => "Unterbrechung",
            Self::NichtAngeschlossen => "Nicht angeschlossen",
            Self::Ueberdeckung => "Überdeckung fehlt",
            Self::Offen => "Offen",
            Self::Hinweis => "Hinweis",
        }
    }
    pub(crate) fn sperrt(self) -> bool {
        self != Self::Hinweis
    }
}

/// Verorteter Befund. `von` und `bis` sind `[tiefe, ab]`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Stelle {
    pub art: Stellenart,
    pub ebene: Option<Ebene>,
    /// Bei der Laibung von innen gesehen. Ohne Seite gilt die Stelle beidseitig.
    pub seite: Option<Seite>,
    pub von: [f64; 2],
    pub bis: [f64; 2],
    /// Fehlendes oder unterbrochenes Maß.
    pub mm: Option<f64>,
    pub text: String,
}
impl Stelle {
    /// Überschrift mit Ebene, etwa „Unterbrechung · Dämmung“.
    pub(crate) fn titel(&self) -> String {
        match self.ebene {
            Some(e) => format!("{} · {}", self.art.titel(), e.titel()),
            None => self.art.titel().into(),
        }
    }
    /// Genaue Lage in Worten.
    pub(crate) fn ort(&self, g: &Grundlage, a: Anschluss) -> String {
        ort(g, a, self.seite, self.von, self.bis)
    }
}
/// Lage zweier Punkte `[tiefe, ab]` in Worten.
pub(super) fn ort(g: &Grundlage, a: Anschluss, seite: Option<Seite>, von: [f64; 2], bis: [f64; 2]) -> String {
    let spanne = |a: f64, b: f64| {
        if (a - b).abs() < RAUSCHEN {
            zahl(a)
        } else {
            format!("{} bis {}", zahl(a.min(b)), zahl(a.max(b)))
        }
    };
    let tiefe = format!("{} mm ab Außenfläche", spanne(von[0], bis[0]));
    match rohbauhoehe(g, a) {
        Some((z, dir)) => {
            format!("{tiefe}, Höhe {} mm über Fertigboden", spanne(z + dir * von[1], z + dir * bis[1]))
        }
        None => {
            let seite = seite.map_or("beidseitig", Seite::titel);
            format!("{seite}, {tiefe}, {} mm ab Rohbaukante", spanne(von[1], bis[1]))
        }
    }
}
/// Rohe Kante über Fertigfußboden und Richtung in die Öffnung. Die Laibung
/// hat keine Höhe.
pub(super) fn rohbauhoehe(g: &Grundlage, a: Anschluss) -> Option<(f64, f64)> {
    let t = g.daten.schnitt(a)?;
    match a {
        Anschluss::Fensterbank => t.hoehe(Hoehenart::BruestungRoh).map(|z| (z, 1.)),
        Anschluss::Sturz => t.hoehe(Hoehenart::SturzRoh).map(|z| (z, -1.)),
        _ => None,
    }
}

/// Weg einer Ebene vom Bauteil bis zum Rahmen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Zug {
    pub ebene: Ebene,
    pub seite: Option<Seite>,
    pub punkte: Vec<[f64; 2]>,
    /// Vollständig festgelegt. Sonst zeigt die Zeichnung den Zug gestrichelt.
    pub belegt: bool,
    pub text: String,
}

/// Ergebnis für einen Anschluss.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Verlauf {
    pub anschluss: Anschluss,
    /// Stand aus Modell und Eingaben, an den eine Freigabe gebunden ist.
    pub stand: String,
    pub zuege: Vec<Zug>,
    pub stellen: Vec<Stelle>,
}

/// Lage von Rahmen, Schichten und Rohbaukante an einer Seite der Öffnung.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rand {
    pub seite: Option<Seite>,
    /// Außen- und Innenkante des Rahmens.
    pub rahmen: [f64; 2],
    /// Abstand der Rohbaukante zum Stock oder zum Aufsatzkasten.
    pub fuge: f64,
    /// Abstand der Rohbaukante zum Stock.
    pub stock: f64,
    /// Überdeckung des Stocks durch die äußere Laibung samt Putz.
    pub anschlag: Option<f64>,
    /// Aufweitung der Rohbaukante an der Außenfläche.
    pub weit: f64,
    pub dicke: f64,
    pub daemmung: Option<[f64; 2]>,
    pub kern: [f64; 2],
}
impl Rand {
    /// Alle Seiten eines Anschlusses. Die Laibung hat zwei, sonst eine.
    pub(super) fn alle(g: &Grundlage, a: Anschluss) -> Vec<Self> {
        let d = &g.daten;
        let Some(t) = d.schnitt(a) else { return vec![] };
        let lage = |f: fn(&Schicht) -> bool| d.schichten.iter().find(|s| f(s)).map(|s| [s.von, s.bis]);
        let daemmung = lage(ist_daemmung);
        let Some(kern) = lage(ist_kern) else { return vec![] };
        let seiten: &[Option<Seite>] =
            if a == Anschluss::Laibung { &[Some(Seite::Links), Some(Seite::Rechts)] } else { &[None] };
        let rand = |seite: Option<Seite>| {
            let roh = t.kante(Kantenart::Rohbau, seite)?;
            let stock = t.kante(Kantenart::Stock, seite)?;
            let fuge = t.kante(Kantenart::FugeAussen, seite)?;
            let ab = |q: f64| (q - roh.bis[1]).abs();
            Some(Self {
                seite,
                rahmen: [stock.von[0], stock.bis[0]],
                fuge: ab(fuge.bis[1]),
                stock: ab(stock.von[1]),
                anschlag: d.einbau.am(a).and_then(|(_, w)| w).map(|w| w.mm),
                weit: if a == Anschluss::Laibung { roh.bis[1] - roh.von[1] } else { 0. },
                dicke: d.wanddicke,
                daemmung,
                kern,
            })
        };
        seiten.iter().filter_map(|s| rand(*s)).collect()
    }
    /// Rohbaukante in einer Wandtiefe. Bei schräger Laibung liegt sie außen
    /// hinter der Bezugskante, `ab` ist dort negativ.
    pub(super) fn rohbau(&self, tiefe: f64) -> f64 {
        -self.weit * (1. - (tiefe / self.dicke).clamp(0., 1.)) + 0.
    }
    /// Länge der Rohbaukante zwischen zwei Wandtiefen.
    pub(super) fn laenge(&self, von: f64, bis: f64) -> f64 {
        (bis - von).max(0.) * (1. + (self.weit / self.dicke).powi(2)).sqrt()
    }
    /// Fuge zwischen Rohbau und Stock oder Kasten in einer Wandtiefe.
    pub(super) fn luft(&self, tiefe: f64) -> f64 {
        self.fuge - self.rohbau(tiefe)
    }
    pub(super) fn punkt(&self, tiefe: f64) -> [f64; 2] {
        [tiefe, self.rohbau(tiefe)]
    }
}
pub(super) fn ist_daemmung(s: &Schicht) -> bool {
    matches!(s.schluessel, "MINERAL_WOOL" | "WOOD_FIBRE")
}
pub(super) fn ist_putz(s: &Schicht) -> bool {
    matches!(s.schluessel, "EXTERIOR_RENDER" | "INTERIOR_PLASTER")
}
pub(super) fn ist_kern(s: &Schicht) -> bool {
    !ist_daemmung(s) && !ist_putz(s)
}

/// Sammelt Züge und Stellen eines Anschlusses.
struct Sammler<'a> {
    g: &'a Grundlage,
    a: &'a Abdichtung,
    anschluss: Anschluss,
    zuege: Vec<Zug>,
    stellen: Vec<Stelle>,
}
impl Sammler<'_> {
    fn stelle(
        &mut self,
        art: Stellenart,
        ebene: Option<Ebene>,
        r: &Rand,
        [von, bis]: [[f64; 2]; 2],
        mm: Option<f64>,
        text: String,
    ) {
        self.stellen.push(Stelle { art, ebene, seite: r.seite, von, bis, mm, text });
    }
    fn zug(&mut self, ebene: Ebene, r: &Rand, punkte: Vec<[f64; 2]>, belegt: bool, text: String) {
        self.zuege.push(Zug { ebene, seite: r.seite, punkte, belegt, text });
    }
    fn schwelle(&self) -> bool {
        self.g.bodentief && self.anschluss == Anschluss::Fensterbank
    }

    fn daemmung(&mut self, r: &Rand) {
        use Stellenart::*;
        let ebene = Some(Ebene::Daemmung);
        let Some([dv, db]) = r.daemmung else {
            let ort = [r.punkt(r.kern[0]); 2];
            self.stelle(Hinweis, ebene, r, ort, None, "Die Wand hat keine Dämmschicht.".into());
            return;
        };
        let ([a, i], mitte) = (r.rahmen, (dv + db) * 0.5);
        let name = self.g.spec.insulation_name();
        // Anteil der Rahmentiefe, der in der Dämmschicht liegt.
        let anteil = db.min(i) - dv.max(a);
        // Annahme: Die äußere Laibung trägt dieselbe Putzdicke wie die Fassade.
        let putz = self.g.spec.outside as f64;
        let ueber = r.anschlag.map_or(0., |m| (m - putz).max(0.));
        let gedeckt = ueber > RAUSCHEN;
        let gefuellt = self.a.fugendaemmung.belegt();
        let mut punkte = vec![r.punkt(mitte)];
        if anteil > RAUSCHEN {
            let x = (dv.max(a) + db.min(i)) * 0.5;
            punkte.push(r.punkt(x));
            punkte.push([x, r.stock]);
            if let Some(anschlag) = r.anschlag.filter(|_| !gedeckt) {
                let text = format!(
                    "Die Dämmung überdeckt den Rahmen nicht. Anschlag {} mm, davon {} mm Putz.",
                    zahl(anschlag),
                    zahl(putz)
                );
                self.stelle(Hinweis, ebene, r, [[a, r.stock]; 2], None, text);
            }
        } else if gedeckt {
            // Laibungsdämmung vor dem Rahmen.
            let q = r.stock + ueber * 0.5;
            punkte.push([mitte, q]);
            punkte.push([a, q]);
        } else {
            let (rand, kante) = if a >= db - RAUSCHEN { (db, a) } else { (dv, i) };
            let text = format!(
                "{name} endet bei {} mm, der Rahmen beginnt bei {} mm. Dazwischen fehlt die Dämmung.",
                zahl(rand),
                zahl(kante)
            );
            let ort = [r.punkt(rand), [kante, r.stock]];
            self.stelle(Unterbrechung, ebene, r, ort, Some((kante - rand).abs()), text);
        }
        let mitte_rahmen = (a + i) * 0.5;
        let fuge = r.luft(mitte_rahmen);
        if fuge > RAUSCHEN && !gefuellt {
            let text = format!("Die Dämmung der {} mm breiten Fuge ist nicht festgelegt.", zahl(fuge));
            let ort = [r.punkt(mitte_rahmen), [mitte_rahmen, r.fuge]];
            self.stelle(Offen, ebene, r, ort, Some(fuge), text);
        }
        let text = if gedeckt { format!("{name}, {} mm auf dem Rahmen", zahl(ueber)) } else { name.to_owned() };
        self.zug(Ebene::Daemmung, r, punkte, gefuellt, text);
    }

    /// Fester Grund neben der Öffnung: Tragschicht samt Vorwandmontage.
    fn grund(&self, r: &Rand) -> [f64; 2] {
        [r.kern[0] - self.a.vorwand.wirksam().unwrap_or(0.), r.kern[1]]
    }

    /// Festlegung des Bandes und seine Breite über die Fuge hinweg.
    fn band(&mut self, ebene: Ebene, r: &Rand, luft: f64, ort: [[f64; 2]; 2]) -> (bool, String) {
        let baender = if ebene == Ebene::Innen { &self.a.innen } else { &self.a.aussen };
        let b = baender.get(&self.anschluss).cloned().unwrap_or_default();
        if b.leer() {
            let text = format!("{} ist nicht festgelegt.", ebene.titel());
            self.stelle(Stellenart::Offen, Some(ebene), r, ort, None, text);
            return (false, "nicht festgelegt".into());
        }
        let fehlt = b.fehlt();
        let (Some(breite), Some(rahmen), Some(bauteil), true) =
            (b.breite, b.auf_rahmen, b.auf_bauteil, fehlt.is_empty())
        else {
            let text = format!("Angaben fehlen: {}.", fehlt.join(", "));
            self.stelle(Stellenart::Offen, Some(ebene), r, ort, None, text);
            return (false, "unvollständig".into());
        };
        let name = b.bezeichnung.trim();
        let bedarf = rahmen + luft + bauteil;
        if breite < bedarf - RAUSCHEN {
            let text = format!(
                "{name} ist {} mm breit. Nötig sind {} + {} + {} = {} mm für Rahmen, Fuge und Bauteil.",
                zahl(breite),
                zahl(rahmen),
                zahl(luft),
                zahl(bauteil),
                zahl(bedarf)
            );
            self.stelle(Stellenart::Ueberdeckung, Some(ebene), r, ort, Some(bedarf - breite), text);
        }
        (true, format!("{name} · {} mm", zahl(breite)))
    }

    fn innen(&mut self, r: &Rand) {
        use Stellenart::*;
        let (ebene, i, [gv, gb]) = (Some(Ebene::Innen), r.rahmen[1], self.grund(r));
        let name = self.g.spec.core_name();
        let mut punkte = vec![r.punkt(gb)];
        let (belegt, text) = if i >= gb - RAUSCHEN {
            let text =
                format!("Der Rahmen endet bei {} mm, {name} bei {} mm. Innen bleibt kein Grund.", zahl(i), zahl(gb));
            self.stelle(NichtAngeschlossen, ebene, r, [r.punkt(gb), [i, r.stock]], Some(i - gb), text);
            (false, "ohne Grund".into())
        } else if i < gv - RAUSCHEN {
            let text = format!(
                "Der Rahmen endet bei {} mm in der Dämmebene, der feste Grund beginnt bei {} mm.",
                zahl(i),
                zahl(gv)
            );
            punkte.push(r.punkt(gv));
            self.stelle(NichtAngeschlossen, ebene, r, [[i, r.fuge], r.punkt(gv)], Some(gv - i), text);
            (false, "ohne Grund".into())
        } else {
            punkte.push(r.punkt(i));
            punkte.push([i, r.stock]);
            let ergebnis = self.band(Ebene::Innen, r, r.luft(i), [r.punkt(i), [i, r.fuge]]);
            // Klebefläche auf der Rohbaulaibung hinter dem Rahmen.
            let frei = r.laenge(i, gb);
            let soll = self.a.innen.get(&self.anschluss).and_then(|b| b.auf_bauteil);
            if let Some(soll) = soll.filter(|m| *m > frei + RAUSCHEN) {
                let text = format!("Auf der Laibung sind {} mm frei, nötig sind {} mm.", zahl(frei), zahl(soll));
                self.stelle(Ueberdeckung, ebene, r, [r.punkt(i), r.punkt(gb)], Some(soll - frei), text);
            }
            ergebnis
        };
        if !self.a.luftdichte_ebene.belegt() {
            let text = match self.g.spec.material() {
                System::Masonry | System::Reinforced => {
                    "Die luftdichte Ebene der Wand ist nicht festgelegt. Zu klären ist, ob der Innenputz sie bildet."
                        .into()
                }
                _ => format!("Die luftdichte Ebene der Wand ist nicht festgelegt. Bekannt ist nur: {name}."),
            };
            self.stelle(Offen, ebene, r, [r.punkt(gb); 2], None, text);
        }
        self.zug(Ebene::Innen, r, punkte, belegt, text);
    }

    fn aussen(&mut self, r: &Rand) {
        use Stellenart::*;
        let (ebene, [a, i], [gv, gb]) = (Some(Ebene::Aussen), r.rahmen, self.grund(r));
        let mut punkte = vec![r.punkt(gv)];
        let davor = i <= gv + RAUSCHEN;
        let (belegt, text) = if davor || a >= gb - RAUSCHEN {
            let (kante, rahmen) = if davor { (gv, i) } else { (gb, a) };
            let text = format!(
                "Neben dem Rahmen ({} bis {} mm) liegt kein fester Grund. Er reicht von {} bis {} mm.",
                zahl(a),
                zahl(i),
                zahl(gv),
                zahl(gb)
            );
            let ort = [[rahmen, r.fuge], r.punkt(kante)];
            self.stelle(NichtAngeschlossen, ebene, r, ort, Some((kante - rahmen).abs()), text);
            (false, "ohne Grund".into())
        } else {
            // Liegt die Außenkante des Rahmens vor dem Grund, läuft das Band an
            // dessen Vorderkante über die Fuge. Auf dem Bauteil hat es dort
            // die ganze Außenfläche der Tragschicht zur Verfügung.
            let x = a.max(gv);
            if x > gv + RAUSCHEN {
                punkte.push(r.punkt(x));
            }
            punkte.push([x, r.stock]);
            if x > a + RAUSCHEN {
                punkte.push([a, r.stock]);
            }
            self.band(Ebene::Aussen, r, r.luft(x), [r.punkt(x), [x, r.fuge]])
        };
        self.zug(Ebene::Aussen, r, punkte, belegt, text);
    }

    /// Beide Bänder teilen sich die Rahmentiefe.
    fn rahmenflaeche(&mut self, r: &Rand) {
        let soll = |m: &std::collections::BTreeMap<Anschluss, Band>| m.get(&self.anschluss).and_then(|b| b.auf_rahmen);
        let (Some(innen), Some(aussen)) = (soll(&self.a.innen), soll(&self.a.aussen)) else { return };
        let [a, i] = r.rahmen;
        let zu_viel = innen + aussen - (i - a);
        if zu_viel > RAUSCHEN {
            let text = format!(
                "Beide Bänder brauchen {} mm auf dem Rahmen. Er ist {} mm tief.",
                zahl(innen + aussen),
                zahl(i - a)
            );
            self.stelle(Stellenart::Ueberdeckung, None, r, [[a, r.stock], [i, r.stock]], Some(zu_viel), text);
        }
    }

    /// Befunde, die alle Ebenen betreffen.
    fn grundlagen(&mut self, r: &Rand) {
        use Stellenart::*;
        let [a, _] = r.rahmen;
        for (konflikt, text) in modellbefunde(self.g, self.anschluss) {
            let art = if konflikt { Konflikt } else { Offen };
            self.stelle(art, None, r, [r.punkt(a), [a, r.stock]], None, text);
        }
        let v = &self.a.vorwand;
        let (gemeint, wirksam) = (!v.leer(), v.wirksam());
        if self.schwelle() {
            return;
        }
        if self.g.spec.material().envelope() && !self.a.laibungsprofil.belegt() {
            let text = format!(
                "{}: Ständer oder Laibungsprofil neben der Öffnung ist nicht festgelegt.",
                self.g.spec.core_name()
            );
            self.stelle(Offen, None, r, [r.punkt(r.kern[0]), r.punkt(r.kern[1])], None, text);
        }
        if gemeint && wirksam.is_none() {
            let text = "Die Vorwandmontage zählt erst mit Bezeichnung, Tiefe und Quelle.".into();
            self.stelle(Offen, None, r, [r.punkt(r.kern[0]); 2], None, text);
        }
        if let (Some(t), Some([dv, _])) = (wirksam, r.daemmung) {
            let vorn = r.kern[0] - t;
            if vorn < dv - RAUSCHEN {
                let text = format!("Die Vorwandmontage ragt {} mm vor die Dämmschicht.", zahl(dv - vorn));
                self.stelle(Konflikt, None, r, [r.punkt(vorn), r.punkt(dv)], Some(dv - vorn), text);
            }
        }
    }

    /// Dämmung und Abdichtung rund um den Kasten am Sturz.
    fn kasten(&mut self, r: &Rand) {
        let Some(t) = self.g.daten.schnitt(self.anschluss) else { return };
        let (Some(unten), Some(oben)) = (t.hoehe(Hoehenart::KastenUnten), t.hoehe(Hoehenart::KastenOben)) else {
            return;
        };
        let Some((z, _)) = rohbauhoehe(self.g, self.anschluss).filter(|_| !self.a.kasten.belegt()) else { return };
        let stock_oben = t.hoehe(Hoehenart::StockOben).unwrap_or(z);
        // Ein Vorbaukasten sitzt vor dem Stock, die anderen liegen im Anschluss.
        let (art, lage) = if unten >= stock_oben - RAUSCHEN {
            (Stellenart::Unterbrechung, "unterbricht den Anschluss")
        } else {
            (Stellenart::Offen, "liegt vor dem Rahmen")
        };
        let x = r.rahmen[0];
        let text = format!(
            "Der {} mm hohe Verschattungskasten {lage}. Dämmung und Abdichtung rundherum sind nicht festgelegt.",
            zahl(oben - unten)
        );
        let ort = [[x, z - oben], [x, z - unten]];
        self.stelle(art, Some(Ebene::Daemmung), r, ort, Some(oben - unten), text);
    }

    /// Unterkante einer Tür oder eines bodentiefen Fensters.
    fn schwellenanschluss(&mut self, r: &Rand) {
        let tief = self.g.lage.aufbau;
        let [a, i] = r.rahmen;
        let belegt = self.a.schwelle.belegt();
        if !belegt {
            let text = format!(
                "Zwischen Rahmen und Rohdecke liegen {} mm Fuge und Bodenaufbau. Der untere Anschluss ist nicht festgelegt.",
                zahl(tief + r.fuge)
            );
            let ort = [[i, r.stock], [i, -tief]];
            self.stelle(Stellenart::NichtAngeschlossen, None, r, ort, Some(tief + r.fuge), text);
        }
        let text = if belegt { self.a.schwelle.text.trim().to_owned() } else { "nicht festgelegt".into() };
        self.zug(Ebene::Innen, r, vec![[i, -tief], [i, r.stock]], belegt, text.clone());
        self.zug(Ebene::Aussen, r, vec![[a, -tief], [a, r.stock]], belegt, text);
    }
}

/// Konflikte (`true`) und offene Grundlagen aus Modell und DET-02, die ohne
/// eigene Eingabe in diesem Modul bestehen.
pub(super) fn modellbefunde(g: &Grundlage, a: Anschluss) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for b in g.daten.schnitt(a).iter().flat_map(|t| &t.befunde) {
        // Fuge und Anschlag gehen in jede Rechnung ein und brauchen eine Quelle.
        let mass = b.text.starts_with("Fuge") || b.text.starts_with("Anschlag");
        let text = if g.tuer { b.text.replace("des Fensters", "der Tür") } else { b.text.clone() };
        match b.art {
            Befundart::Konflikt => out.push((true, text)),
            Befundart::Ungeklaert if mass => out.push((false, text)),
            _ => {}
        }
    }
    if g.vorlage {
        out.push((false, "Für die Wand ist kein Aufbau gespeichert. Die Schichten folgen nur der Wanddicke.".into()));
    }
    if g.wandform {
        let text = "Bogen, Anlauf oder wechselnde Wanddicke: Der Schnitt gilt nur für eine gerade, lotrechte Wand.";
        out.push((false, text.into()));
    }
    out
}

/// Gleiche Befunde links und rechts zu einem zusammenfassen.
pub(super) fn zusammenfassen(stellen: Vec<Stelle>) -> Vec<Stelle> {
    let mut out: Vec<Stelle> = Vec::with_capacity(stellen.len());
    for s in stellen {
        let gegenueber = Stelle { seite: Some(Seite::Links), ..s.clone() };
        match out.iter_mut().find(|o| s.seite == Some(Seite::Rechts) && **o == gegenueber) {
            Some(o) => o.seite = None,
            None => out.push(s),
        }
    }
    out.sort_by_key(|s| (s.art, s.ebene));
    out
}

/// Verlauf und Befunde eines Anschlusses. `a` darf ein Entwurf sein.
pub(crate) fn ableiten(g: &Grundlage, a: &Abdichtung, anschluss: Anschluss) -> Verlauf {
    let mut s = Sammler { g, a, anschluss, zuege: vec![], stellen: vec![] };
    for r in Rand::alle(g, anschluss) {
        s.grundlagen(&r);
        if s.schwelle() {
            s.schwellenanschluss(&r);
            continue;
        }
        s.daemmung(&r);
        s.innen(&r);
        s.aussen(&r);
        s.rahmenflaeche(&r);
        s.kasten(&r);
    }
    Verlauf { anschluss, stand: stand(g, a, anschluss), zuege: s.zuege, stellen: zusammenfassen(s.stellen) }
}

/// Stand aus Modell und den Eingaben, die diesen Anschluss betreffen.
fn stand(g: &Grundlage, a: &Abdichtung, anschluss: Anschluss) -> String {
    let mut a = a.bereinigt();
    a.innen.retain(|k, _| *k == anschluss);
    a.aussen.retain(|k, _| *k == anschluss);
    if anschluss != Anschluss::Fensterbank || !g.bodentief {
        a.schwelle = Default::default();
    }
    if anschluss != Anschluss::Sturz {
        a.kasten = Default::default();
    }
    let eingabe = serde_json::to_string(&a).unwrap_or_default();
    kurzhash(&format!("{}\n{eingabe}", g.modellstand(anschluss)))
}

impl Verlauf {
    /// Gründe, die eine Freigabe verhindern. Leer heißt prüfbar, nicht richtig.
    pub(crate) fn sperren(&self, a: &Abdichtung) -> Vec<String> {
        let stellen = self.stellen.iter().filter(|s| s.art.sperrt()).map(|s| format!("{}: {}", s.titel(), s.text));
        let offen = a.offene_anforderungen().into_iter().map(|(art, t)| format!("{}: {t}", art.titel()));
        stellen.chain(offen).collect()
    }
    pub(crate) fn freigabe(&self, d: Option<&Detail>) -> Freigabestand {
        freigabestand(d.and_then(|d| d.freigabe_abdichtung.get(&self.anschluss)), &self.stand)
    }
}
