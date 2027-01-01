//! Übergabe der Kaltbemessung an die vorhandene Brandrechnung.
//! Getrennte Richtung je Nachweis, kein Summieren der gekreuzten Lagen.
use super::*;
use crate::{
    betonbrand::{Eingabe, Nachweis},
    entwurf::Stand,
};
use bewehrung::Brandlage;
use serde_json::Value;

fn anpassen(n: &mut Nachweis, b: &Brandlage) -> R<()> {
    if !matches!(n.typ, Typ::Platte | Typ::Durchlaufplatte | Typ::Flachdecke) {
        return Err("Für Flächen nur Platte, Durchlaufplatte oder Flachdecke wählen.".into());
    }
    if n.fck != b.fck || n.gamma_s != b.gamma_s {
        return Err("Betonfestigkeit oder γs weicht von der Flächenbemessung ab.".into());
    }
    let i = usize::from(n.y_achse);
    let [d, s, y] = b.lagen[i];
    // Konservativ nur ganze Stäbe pro Meter im ungestörten Feld.
    let anzahl = (1000. / s).floor();
    if !(1.0..=100.).contains(&anzahl) || s <= d || !(y > 0.) {
        return Err("Kein auswertbarer Meterstreifen im Feld.".into());
    }
    n.b = b.dicke_mm;
    n.deckung = b.deckung_mm;
    n.buegel = 0.;
    n.stahl = vec![Reihe {
        n: anzahl as u32,
        d,
        x: (1000. - (anzahl - 1.) * s) / 2.,
        y,
        teilung: s,
    }];
    n.as_kalt = n.as_kalt.max(b.bedarf[i]);
    let oben = |j: usize| {
        let [phi, teilung, _] = b.lagen[j + 2];
        (1000. / teilung).floor() * std::f64::consts::PI * phi * phi / 4.
    };
    if n.typ == Typ::Durchlaufplatte {
        n.vorhanden = oben(i);
        n.oben = n.oben.max(b.bedarf[i + 2]);
    }
    if n.typ == Typ::Flachdecke {
        n.oben = oben(0);
        n.vorhanden = oben(1);
        // Die Durchgängigkeit ist eine eigene Angabe. Eine größere Fläche
        // bedeutet nicht, dass die Stäbe durchlaufen.
        if n.durch_as.iter().enumerate().any(|(j, &a)| a > oben(j)) {
            return Err("Durchgehende Stützbewehrung übersteigt die obere Lage.".into());
        }
    }
    Ok(())
}

pub(super) fn berechnen(a: &Auftrag, t: &Körper, b: Option<&Brandlage>) -> R<Brand> {
    let mut z = Brand::default();
    let Some(e) = a
        .stand
        .betonbrand
        .as_ref()
        .filter(|e| e.teile.iter().any(|n| n.objekt == t.id))
    else {
        if brandpflicht(a, t) {
            z.offen.push("Brandnachweis vorgeschrieben. Brandabschnitt und Lastfälle für diese Fläche ergänzen.".into());
        } else {
            z.grenzen.push(grenze(OHNE_BRAND));
        }
        return Ok(z);
    };
    let Some(b) = b else {
        z.offen.push("Brand · Horizontale Platte mit Verlegeachsen in den Schalenachsen und mindestens zwei Stäben je Lage erforderlich.".into());
        return Ok(z);
    };
    if e.land != b.land
        || e.region != b.region
        || a.netz.rahmen.get(&t.id).is_none_or(|r| r[2][2] < 1. - 1e-8)
    {
        z.offen
            .push("Brand · Land, Region oder Orientierung der Schalenachsen abgleichen.".into());
        return Ok(z);
    }
    let mut s = a.stand.system.clone();
    s.teile
        .iter_mut()
        .find(|q| q.id == t.id)
        .ok_or("Decke fehlt.")?
        .b = b.dicke_mm / 1000.;
    let mut probe = e.clone();
    probe.teile.retain(|n| n.objekt == t.id);
    let mut richtungen = [false; 2];
    let mut beide = false;
    for n in &mut probe.teile {
        if e.teile
            .iter()
            .filter(|p| p.id.trim() == n.id.trim())
            .count()
            != 1
        {
            z.offen
                .push(format!("Brand · {} · Kennung nicht eindeutig.", n.id));
        }
        richtungen[usize::from(n.y_achse)] = true;
        beide |= n.vier || n.zwei || n.typ == Typ::Flachdecke;
        if !n.fem {
            z.offen.push(format!("Brand · {} · Brand- und Kaltfall aus dem Gebäudelauf zuordnen. Manuelle Schnittgrößen bleiben offen.",n.id));
        }
        let alt = n.clone();
        if let Err(x) = anpassen(n, b) {
            z.offen.push(format!("Brand · {} · {x}", n.id));
            return Ok(z);
        }
        if *n != alt && matches!(n.typ, Typ::Durchlaufplatte | Typ::Flachdecke) {
            z.offen.push(format!(
                "Brand · {} · Stützdetail und Weiterführung der geänderten Lagen neu belegen.",
                n.id
            ));
        }
        n.stand.clear();
    }
    if beide && !richtungen.into_iter().all(|x| x) {
        z.offen
            .push("Brand · Beide Plattenrichtungen getrennt nachweisen.".into());
    }
    let r = betonbrand::ausgabe(&probe, &s, a.run, a.netz, a.lauf);
    z.grenzen.push(format!("Brand · {} · {} · {} · {} · Tabellenverfahren am angegebenen Feldschnitt. Je Meter nur ganze Stäbe der gewählten Richtung angesetzt.",e.land,e.norm,e.geltung,e.ndp));
    for (i, n) in probe.teile.iter().enumerate() {
        let c = &r["checks"][i];
        let name = format!("Brand · {} · {} / {}", n.id, n.fall, n.referenz);
        let Some(issues) = c["issues"].as_array() else {
            z.offen.push(format!(
                "{name} · {}",
                c["blocked"].as_str().unwrap_or("Kein Rechenergebnis.")
            ));
            continue;
        };
        let reihe = &n.stahl[0];
        z.grenzen.push(format!("{name} · {} · {} · {} Ø {:.1} mm/m · a {:.2} mm · As,erf {:.2} mm²/m · ηfi {:.3} · σfi/fyk {:.3} · {}",if n.y_achse{"Y"}else{"X"},c["tableClass"].as_str().unwrap_or_default(),reihe.n,reihe.d,reihe.y,n.as_kalt,c["details"]["etaFi"],c["details"]["sigmaFiOverFyk"],n.quelle));
        for x in issues {
            let x = x.as_str().unwrap_or("Unlesbares Kriterium");
            let ziel = if BAULICH.iter().any(|g| x.starts_with(g)) {
                &mut z.fehler
            } else {
                &mut z.offen
            };
            ziel.push(format!("{name} · {x}"));
        }
    }
    Ok(z)
}

pub(in crate::bemessung) fn uebernehmen(ziel: &mut Option<Eingabe>, id: &str, v: &Value) -> R<()> {
    let Some(e) = ziel else { return Ok(()) };
    for n in e.teile.iter_mut().filter(|n| n.objekt == id) {
        let b: Brandlage =
            serde_json::from_value(v["brand"].clone()).map_err(|_| "Brandlagen fehlen.")?;
        anpassen(n, &b)?;
        n.stand.clear();
    }
    Ok(())
}
pub(in crate::bemessung) fn geaendert(s: &Stand, id: &str, v: &Value) -> R<bool> {
    let mut vorher = s.betonbrand.clone();
    if let Some(e) = &mut vorher {
        for n in e.teile.iter_mut().filter(|n| n.objekt == id) {
            n.stand.clear();
        }
    }
    let mut neu = vorher.clone();
    uebernehmen(&mut neu, id, v)?;
    Ok(neu != vorher)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brandlage_nur_eine_richtung_und_keine_erfundene_durchgaengigkeit() {
        let b = Brandlage {
            dicke_mm: 240.,
            deckung_mm: 30.,
            lagen: [
                [12., 150., 36.],
                [10., 125., 47.],
                [16., 125., 38.],
                [12., 150., 52.],
            ],
            bedarf: [380., 490., 620., 310.],
            fck: 30.,
            gamma_s: 1.15,
            land: "DE".into(),
            region: "Bayern".into(),
        };
        let mut n = Nachweis {
            typ: Typ::Platte,
            fck: 30.,
            gamma_s: 1.15,
            ..Default::default()
        };
        anpassen(&mut n, &b).unwrap();
        assert_eq!((n.stahl[0].n, n.stahl[0].y, n.as_kalt), (6, 36., 380.));
        n.y_achse = true;
        anpassen(&mut n, &b).unwrap();
        assert_eq!((n.stahl[0].n, n.stahl[0].y, n.as_kalt), (8, 47., 490.));
        n.typ = Typ::Flachdecke;
        n.durch_as = [0., 700.];
        assert!(anpassen(&mut n, &b).is_err());
        n.durch_as = [0.; 2];
        anpassen(&mut n, &b).unwrap();
        assert_eq!(n.durch_as, [0.; 2]);
        assert!((n.oben - 512. * std::f64::consts::PI).abs() < 1e-8);
        n.gamma_s = 1.;
        assert!(anpassen(&mut n, &b).is_err());
    }
}
