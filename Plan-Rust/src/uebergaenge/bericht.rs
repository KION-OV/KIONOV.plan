use super::*;
use crate::ausgabe::Files;
use std::fmt::Write as _;
fn joined_cloud(rows: &[(Xyz, [u8; 3])]) -> Vec<u8> {
    let mut out=format!("ply\nformat ascii 1.0\ncomment KIONOV project axes Z up metres working sample\nelement vertex {}\nproperty double x\nproperty double y\nproperty double z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n",rows.len());
    for (p, rgb) in rows {
        let [x, y, z] = *p;
        let [r, g, b] = *rgb;
        writeln!(&mut out, "{x:.9} {y:.9} {z:.9} {r} {g} {b}").unwrap();
    }
    out.into_bytes()
}
impl Atlas {
    fn fetch(
        &self,
        book: &Book,
        path: Option<&Path>,
        sets: &[InputSet],
        pr: &Progress,
        cloud: bool,
    ) -> Result<Vec<(usize, &'static str, usize, Xyz, [u8; 3])>> {
        let mut points = vec![];
        let ready = self.available(sets);
        for (i, b) in self.bindings.iter().enumerate() {
            pr.check()?;
            if !b.bound() {
                continue;
            }
            if !ready[i] {
                return Err(format!(
                    "{} · Die Aufnahme hat sich geändert. Bereich neu verbinden.",
                    self.nodes[i].label
                ));
            }
            let path = path.ok_or("Projekt mit Aufnahmeordner speichern.")?;
            let sensor = sets
                .iter()
                .find(|q| q.binding == *b)
                .ok_or("Beleg fehlt.")?;
            match &sensor.points {
                Points::Photo(m) => {
                    let Binding::Photo { id, .. } = b else {
                        return Err("Kein Bildbeleg.".into());
                    };
                    let dense = crate::bildserie::anschluss::points_for_join(path, book, id, pr)?;
                    if cloud {
                        for (&n, &p) in m.iter() {
                            points.push((i, "Bildspur", n as usize, p, [70, 176, 207]));
                        }
                        for (n, p, rgb) in dense {
                            points.push((i, "Tiefenkarte", n, p, rgb));
                        }
                    }
                }
                Points::Scan(scan) => {
                    let ids = self.nodes[i].ties.iter().filter_map(|t| t.point).collect();
                    let (values, sample) = crate::laserscan::anschluss::points_for_join(
                        path,
                        &book.media,
                        scan,
                        &ids,
                        pr,
                    )?;
                    for t in &self.nodes[i].ties {
                        if t.point
                            .and_then(|n| values.get(&n))
                            .is_none_or(|v| distance(*v, t.at) > 1e-8)
                        {
                            return Err(format!(
                                "{} stimmt nicht mit dem Originalscan überein.",
                                t.code
                            ));
                        }
                    }
                    if cloud {
                        for p in sample {
                            points.push((
                                i,
                                "Scan",
                                p.row as usize,
                                p.xyz,
                                p.rgb.unwrap_or([203, 205, 192]),
                            ));
                        }
                    }
                }
            }
            if points.len() > 400000 {
                return Err("Die kombinierte Punktprobe ist für den Bericht zu groß. Weniger Bereiche gemeinsam ausgeben.".into());
            }
        }
        Ok(points)
    }
    pub(super) fn check_inputs(
        &self,
        book: &Book,
        path: Option<&Path>,
        pr: &Progress,
    ) -> Result<()> {
        let sources = choices(book)?;
        let _ = self.solve(&sources)?;
        self.fetch(book, path, &sources, pr, false)?;
        Ok(())
    }
    pub(super) fn files(&self, book: &Book, path: Option<&Path>, pr: &Progress) -> Result<Files> {
        let sets = choices(book)?;
        let net = self.solve(&sets)?;
        // Nur den geprüften Teil der Struktur ausgeben. Ein fehlender
        // Medienbeleg beendet die Ausgabe, eine Lücke bleibt eine leere Zelle.
        let data = self.fetch(book, path, &sets, pr, true)?;
        let mut files = vec![];
        let mut status = String::new();
        let mut observations="Bereich;Bezug;Einheit;Nummer;Marke;Rolle;X;Y;Z;Projekt_X_m;Projekt_Y_m;Projekt_Z_m\r\n".to_owned();
        let mut checks =
            "Von;Nach;Weg;Marke;Rolle;dX_mm;dY_mm;dZ_mm;Abstand_mm;Hinweis\r\n".to_owned();
        let mut evidence =
            "Nr;Bereich;Herkunft;Originalzeile_oder_Zelle;Projekt_X_m;Projekt_Y_m;Projekt_Z_m\r\n"
                .to_owned();
        writeln!(
            &mut status,
            "Gemeinsamer Bezug · {} von {} Bereichen · {} von {} Kontrollvergleichen bis 20 mm",
            net.located,
            self.nodes.len(),
            net.within,
            net.controls
        )
        .unwrap();
        writeln!(&mut status,"Lage im lokalen Achsensystem des Projekts in Metern. X nach rechts, Y nach oben im Grundriss, Z Höhe. Für die Zeichenfläche Y spiegeln. Keine Umrechnung in ein amtliches Koordinatensystem.").unwrap();
        writeln!(&mut status,"Die Kontrollpunkte sind von der Einpassung ausgeschlossen. Ein Übergang ohne Kontrollpunkt bleibt offen. Kontrolle und Genauigkeit der Aufnahmen sind getrennt zu prüfen.").unwrap();
        writeln!(
            &mut status,
            "{}\n",
            if net.complete() {
                "Keine offenen Übergänge. Keine Freigabe zur Ausführung."
            } else {
                "Arbeitsstand mit Lücken oder Warnungen. Gemeinsame Punktwolke gesperrt."
            }
        )
        .unwrap();
        let mut points = vec![];
        for (i, s) in self.nodes.iter().enumerate() {
            let binding = self.bindings[i].display();
            let route = if let Some(location) = net.locations[i] {
                let target = location
                    .via
                    .map(|k| self.nodes[k].label.as_str())
                    .unwrap_or("Ursprung");
                format!(
                    "über {target} · {:.9} m je Einheit · größter Passfehler {:.3} mm",
                    location.scale, location.fit_mm
                )
            } else {
                "Keine Lage im Projekt".into()
            };
            writeln!(&mut status, "{} · {binding} · {route}", s.label).unwrap();
            let unit = if s.relative { "rel" } else { "m" };
            for t in &s.ties {
                let [x, y, z] = t.at;
                let id = t.point.map(|n| n.to_string()).unwrap_or_default();
                let mut values = ";;".to_owned();
                if let Some(q) = net.map(i, t.at) {
                    let [a, b, c] = q;
                    values = format!("{a:.9};{b:.9};{c:.9}");
                    if !self.bindings[i].bound() {
                        points.push((
                            q,
                            if t.role == Role::Anchor {
                                [17, 182, 182]
                            } else {
                                [244, 165, 73]
                            },
                        ));
                        write!(
                            &mut evidence,
                            "{};{};Marke;{};{values}\r\n",
                            points.len(),
                            s.label,
                            t.code
                        )
                        .unwrap();
                    }
                }
                write!(
                    &mut observations,
                    "{};{binding};{unit};{id};{};{};{x};{y};{z};{values}\r\n",
                    s.label,
                    t.code,
                    liste::role(t.role)
                )
                .unwrap();
            }
        }
        for l in &net.links {
            let a = &self.nodes[l.left].label;
            let b = &self.nodes[l.right].label;
            let warn = l.warning.as_deref().unwrap_or("");
            if !warn.is_empty() {
                writeln!(&mut status, "{a} → {b} · {warn}").unwrap();
            }
            let usage = if l.used { "Einpassung" } else { "Vergleich" };
            if l.deltas.is_empty() {
                write!(&mut checks, "{a};{b};{usage};;;;;;;{warn}\r\n").unwrap();
            }
            for v in &l.deltas {
                let [x, y, z] = v.delta_mm;
                write!(
                    &mut checks,
                    "{a};{b};{usage};{};{};{x:.6};{y:.6};{z:.6};{:.6};{warn}\r\n",
                    v.code,
                    liste::role(v.role),
                    v.mm
                )
                .unwrap();
            }
        }
        if net.complete() {
            for (i, what, id, p, color) in data {
                let q = net
                    .map(i, p)
                    .ok_or("Punkt außerhalb des Projektbereichs.")?;
                let [x, y, z] = q;
                points.push((q, color));
                write!(
                    &mut evidence,
                    "{};{};{what};{id};{x:.9};{y:.9};{z:.9}\r\n",
                    points.len(),
                    self.nodes[i].label
                )
                .unwrap();
            }
            if !points.is_empty() {
                writeln!(&mut status,"\n{} Punkte in einer gemeinsamen PLY. Abgeleitete und gemessene Punkte sind in der Zeilenliste getrennt. Bis zu 49.152 Originalpunkte pro Scan. Bildspuren in Blau, dichte Bildpunkte mit Originalfarbe. Stationsmarken aus manuellen Listen können doppelt vorkommen.",points.len()).unwrap();
                files.push(("Arbeitsstand.ply".to_owned(), joined_cloud(&points)));
                files.push(("Punktherkunft.csv".to_owned(), evidence.into_bytes()));
            }
        }
        if let Some(text) = liste::manual(self) {
            files.push(("Punktliste.csv".into(), text.into_bytes()));
        }
        let doc=serde_json::to_vec_pretty(&serde_json::json!({"ausgabe":1,"eingabe":self,"lage":net,"ohne_warnung":net.complete()})).map_err(|e|e.to_string())?;
        files.extend([
            ("Aufnahmebereiche.json".into(), doc),
            ("Uebergaenge.txt".into(), status.into_bytes()),
            ("Abweichungen.csv".into(), checks.into_bytes()),
            ("Beobachtungen.csv".into(), observations.into_bytes()),
        ]);
        pr.check()?;
        Ok(files)
    }
}
