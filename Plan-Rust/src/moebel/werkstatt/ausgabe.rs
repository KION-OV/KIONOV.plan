//! Eigenständige Werkstattmappe je Stand, ohne Positions- und Projektdaten.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema: u32,
    sha256: String,
    design: Design,
}
pub(super) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub(super) fn cell(s: &str) -> String {
    let guard = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", s.replace('"', "\"\""))
}
fn io(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn put(p: &Path, b: &[u8]) -> R<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(io)?;
    file.write_all(b).and_then(|_| file.sync_all()).map_err(io)
}
fn dxf(a: &Board) -> String {
    let [u, v, _] = a.uv();
    let mut out =
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n"
            .to_string();
    for (x, y, x2, y2) in [(0, 0, u, 0), (u, 0, u, v), (u, v, 0, v), (0, v, 0, 0)] {
        out += &format!("0\nLINE\n8\nFERTIG_MM\n10\n{x}\n20\n{y}\n11\n{x2}\n21\n{y2}\n")
    }
    for hole in &a.holes {
        let side = if hole.reverse { "B" } else { "A" };
        out += &format!(
            "0\nCIRCLE\n8\nBOHR_{side}_T{}\n10\n{}\n20\n{}\n40\n{:.1}\n",
            hole.depth,
            hole.u,
            hole.v,
            hole.diam as f64 / 2.
        )
    }
    out += "0\nENDSEC\n0\nEOF\n";
    out
}
impl Design {
    pub(super) fn read(path: &Path) -> R<Self> {
        let f = std::fs::File::open(path).map_err(io)?;
        let mut data = vec![];
        f.take(4_194_305).read_to_end(&mut data).map_err(io)?;
        if data.len() > 4_194_304 {
            return Err("Vorlage größer als 4 MiB.".into());
        }
        let saved: File = serde_json::from_slice(&data).map_err(io)?;
        if saved.schema != 1
            || saved.sha256 != hash(&serde_json::to_vec(&saved.design).map_err(io)?)
        {
            return Err("Vorlage oder Prüfsumme ungültig.".into());
        }
        saved.design.check()?;
        Ok(saved.design)
    }
    #[cfg(test)]
    pub(super) fn pack(&self, dir: &Path) -> R<PathBuf> {
        self.pack_with(dir, zuschnitt::Stock::default())
    }
    pub(super) fn pack_with(&self, dir: &Path, stock: zuschnitt::Stock) -> R<PathBuf> {
        let [x, y, z] = self.check()?;
        let layout = stock.layout(&self.boards)?;
        let stamp = hash(&serde_json::to_vec(self).map_err(io)?);
        let blob = serde_json::to_vec(&File {
            schema: 1,
            sha256: stamp.clone(),
            design: self.clone(),
        })
        .map_err(io)?;
        if blob.len() > 4_194_304 {
            return Err("Vorlage größer als 4 MiB.".into());
        }
        let dest = dir.join(format!(
            "Werkstatt-{}-{}",
            &stamp[..10],
            crate::baukoerper::uid()
        ));
        std::fs::create_dir(&dest).map_err(io)?;
        let mut manifest = String::new();
        let mut save = |name: &str, data: &[u8]| -> R<()> {
            put(&dest.join(name), data)?;
            manifest += &format!("{}  {name}\n", hash(data));
            Ok(())
        };
        save("Entwurf.kmoebel", &blob)?;
        if let Some(data)=self.comparison(){
            save("Modellvergleich.csv",data.as_bytes())?;
        }
        if let Some(data) = self.box_list()? {
            save("Schubkaesten.csv", data.as_bytes())?
        }
        save("Werkstatt.html", self.sheets([x, y, z], &stamp).as_bytes())?;
        let (csv, html) = layout.export(self, &stamp);
        save("Zuschnitt.csv", csv.as_bytes())?;
        save("Zuschnitt.html", html.as_bytes())?;
        let mut parts="\u{feff}ID;Teil;Traeger;Dekor;Fertig_U;Fertig_V;Dicke;Roh_U;Roh_V;Kante_U_min;Kante_U_max;Kante_V_min;Kante_V_max;Faser;X;Y;Z;Achsen_UV;Quelle\r\n".to_owned();
        let mut drilling = "\u{feff}Teil;Seite;U;V;Durchmesser;Tiefe\r\n".to_owned();
        let mut materials = std::collections::BTreeMap::new();
        for (i, a) in self.boards.iter().enumerate() {
            let id = format!("T{:03}", i + 1);
            let [u, v, t] = a.uv();
            let [l, w] = a.blank();
            let [ex, ey, ez, ew] = a.edge.map(|e| e as f64 / 10.);
            let [px, py, pz] = a.pos;
            let grain = if a.grain { "V" } else { "U" };
            let axes = ["YZ", "XZ", "XY"][a.axis];
            let decor = a.surface().0;
            let links = [url(a.decor), Ply::named(&a.substrate).source().to_owned()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" | ");
            parts+=&format!("{id};{};{};{};{u};{v};{t};{:.1};{:.1};{ex:.1};{ey:.1};{ez:.1};{ew:.1};{grain};{px};{py};{pz};{axes};{}\r\n",cell(&a.name),cell(&a.substrate),cell(decor),l as f64/10.,w as f64/10.,links);
            let m = materials
                .entry((&a.substrate, decor, t))
                .or_insert((0usize, 0f64, 0f64));
            m.0 += 1;
            m.1 += l as f64 * w as f64 / 1e8;
            for (i, e) in a.edge.iter().enumerate() {
                if *e > 0 {
                    m.2 += (if i < 2 { v } else { u }) as f64 / 1000.
                }
            }
            for b in &a.holes {
                drilling += &format!(
                    "{id};{};{};{};{};{}\r\n",
                    if b.reverse { "B" } else { "A" },
                    b.u,
                    b.v,
                    b.diam,
                    b.depth
                )
            }
            save(&format!("{id}.dxf"), dxf(a).as_bytes())?;
        }
        let mut totals =
            "\u{feff}Traeger;Dekor;Dicke;Teile;Rohflaeche_m2;Kantenlaenge_m\r\n".to_string();
        for ((mat, decor, t), (count, area, edge)) in materials {
            totals += &format!(
                "{};{};{t};{count};{area:.6};{edge:.3}\r\n",
                cell(mat),
                cell(decor)
            )
        }
        let mut orders = "\u{feff}Zukauf_und_Pruefpunkte;Quelle\r\n".to_string();
        for o in &self.orders {
            let mut link = String::new();
            for (name, src) in HINGES.into_iter().chain(SLIDES) {
                if o.contains(name) {
                    link = src.to_string()
                }
            }
            for (_, code) in METOD {
                if o.contains(code) {
                    link = ikea(code)
                }
            }
            orders += &format!("{};{link}\r\n", cell(o))
        }
        for (name, data) in [
            ("Teile.csv", parts),
            ("Material.csv", totals),
            ("Bohrungen.csv", drilling),
            ("Zukauf.csv", orders),
        ] {
            save(name, data.as_bytes())?
        }
        let info=format!("KIONOV.plan · {} · {x} × {y} × {z} mm\nStand {stamp}\nPRÜFSTAND · KEINE MASCHINENFREIGABE\n
Nur vollständig mit SHA256.txt. Prüfsummen vor Übernahme vergleichen.
Maße in mm, Punkt als Dezimalzeichen. Ursprung hinten links unten. X rechts, Y nach vorne, Z oben.
U und V entlang der angegebenen positiven Achsen. Seite A an der positiven Dickenachse, B gegenüber.
Alle Bohrungen in der gleichen Projektion ab Fertigkante. Bei B vor Maschinenübergabe umspannen und Koordinaten umrechnen.
DXF zeigt Fertigkontur und Bohrungen beider Seiten, keine Werkzeugwege. Rohmaß = Fertigmaß abzüglich bekannter Kanten. Keine Bearbeitungszugaben.
Zuschnitt.html und Zuschnitt.csv enthalten einen Vorschlag für die Rohplatten. Offene Teile, Format, Faserrichtung, Sägefuge, Besäumung und Reststreifen im Betrieb prüfen.
Vor Fertigung am Bauteil prüfen: Aufmaß, Träger und Dekor, Faser, Fugen, Kanten, Befestigung, Tragfähigkeit, Verbindungen und Bohrbilder.
Geräte, Ausschnitte, Lüftung, Leitungen und Beschlagartikel separat planen. Nur eingetragene Bohrungen sind enthalten.
Nur in Schubkaesten.csv aufgeführte Holzschubkästen sind als Baugruppe ausgearbeitet. Bei übrigen Auszügen die Kästen separat planen. Führungen, Belastbarkeit, Verbindungen und Frontbefestigung sind offen.
Herstellerbezeichnungen sind Referenzen. Bei Einzelbearbeitung Zukaufpositionen erneut prüfen.\n",self.name);
        save("Pruefen.txt", info.as_bytes())?;
        put(&dest.join("SHA256.txt"), manifest.as_bytes())?;
        Ok(dest)
    }
}
