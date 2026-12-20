//! Druckansicht ohne externe Ressourcen, aktivierbare Inhalte oder Werkstattdaten außerhalb des Entwurfs.
use super::*;
pub(super) fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
const HEAD: &str = r##"<!doctype html><html lang="de"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline'"><title>KIONOV.plan · Tischlerei</title>
<style>
*{box-sizing:border-box}body{margin:0 auto;background:#edf2f2;color:#182f39;font:15px/1.45 'Segoe UI',sans-serif;max-width:970px}section{margin:22px auto;padding:5%;background:white;break-before:page}section:first-child{break-before:auto}header,footer{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap}header{color:#08786e;border-bottom:1px solid #bdd4d2;padding-bottom:14px}header b{font-size:20px;letter-spacing:-.7px}footer{margin-top:24px;color:#516872;font-size:13px}h1{font-size:clamp(22px,4vw,36px);line-height:1.2;letter-spacing:-.7px;margin:32px 0 8px}h2{font-size:17px;margin:26px 0 10px}p{margin:6px 0 18px}h1,p,td{overflow-wrap:anywhere}table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}th,td{text-align:left;padding:7px 4px;border-bottom:1px solid #dfe7e7}tr{break-inside:avoid}th{color:#516872;font-size:12px}a{color:#006961;text-decoration:underline}svg{width:100%;max-height:39vh;margin:16px 0;background:#f7f9f9}aside{border-left:3px solid #b9742a;padding:8px 12px;color:#734415;margin:18px 0}li{margin:4px 0}
@media print{@page{size:A4;margin:16mm}body{font-size:10pt;background:white}section{margin:0;padding:0}svg{max-height:97mm}header b{font-size:15pt}h1{font-size:20pt;margin-top:8mm}a{text-decoration:none}th,td{padding:4px}thead{display:table-header-group}}
</style><body>"##;
impl Design {
    pub(super) fn sheets(&self, size: [i32; 3], digest: &str) -> String {
        let [x, y, z] = size;
        let header = format!(
            "<header><b>KIONOV.plan</b><span>Tischlerei · Prüfstand {}</span></header>",
            &digest[..10]
        );
        let mut html=format!("{HEAD}<section>{header}<h1>{}</h1><p>{x} × {y} × {z} mm · {} Platten</p><aside>Entwurf zur Prüfung. Keine CNC-Freigabe. Aufmaß, Verbindungen, Beschläge und Geräte vor der Fertigung klären.</aside>",esc(&self.name),self.boards.len());
        html += "<p><a href=\"Zuschnitt.html\">Plattenaufteilung öffnen →</a></p>";
        if self.boards.iter().any(|a|a.origin.is_some()){
            html += "<p><a href=\"Modellvergleich.csv\" download>3D-Maße und Abweichungen als CSV</a> · <a href=\"Entwurf.kmoebel\" download>Bearbeitbare Werkstattkopie</a></p>";
        }
        if let Some(s) = &self.system {
            html+="<h2>Module von links nach rechts</h2><table><thead><tr><th>Modul</th><th>Funktion</th><th>Breite</th><th>Beginn X</th></tr></thead>";
            let mut start = 0;
            for (i, b) in s.bays.iter().enumerate() {
                html += &format!(
                    "<tr><td>M{:02}</td><td>{}</td><td>{} mm</td><td>{start} mm</td></tr>",
                    i + 1,
                    b.kind.title(),
                    b.width
                );
                start += b.width
            }
            html += "</table>"
        }
        if let Ok(rows) = self.boxes() {
            if !rows.is_empty() {
                html+="<h2>Holzschubkästen · mm</h2><p>Untergesetzter Boden. Nummerierung von unten. Montage, Führung und Bohrbild offen. <a href=\"Schubkaesten.csv\">Kastenliste</a></p><table><thead><tr><th>Kasten</th><th>Außen B × T × H</th><th>Innen B × T × H</th><th>Hinten frei</th></tr></thead>";
                for row in rows {
                    let [w, d, h] = row.outside;
                    let [u, v, t] = row.inside;
                    html+=&format!("<tr><td><a href='#{}'>{}</a></td><td>{w} × {d} × {h}</td><td>{u} × {v} × {t}</td><td>{}</td></tr>",row.id.replace(' ',""),row.id,row.rear);
                }
                html += "</table>"
            }
        }
        if !self.orders.is_empty() {
            html += "<h2>Zukauf und offene Punkte</h2><ul>";
            for o in &self.orders {
                html += &format!("<li>{}</li>", esc(o))
            }
            html += "</ul>"
        }
        html+="<p>Kontur und Bohrungen sind in Fertigmaßen angegeben. Alle Werte in mm. Ursprung hinten links unten. X nach rechts, Y nach vorne, Z nach oben. B ist in derselben Projektion wie A dargestellt. Die Zeichnungen sind nicht maßstäblich.</p>";
        if !self.boards.is_empty() {
            html+="<h2>Teileverzeichnis</h2><table><thead><tr><th>Teil</th><th>Name</th><th>U × V × Dicke</th></tr></thead>";
            for (i, a) in self.boards.iter().enumerate() {
                let [u, v, t] = a.uv();
                html+=&format!("<tr><td><a href='#T{0:03}'>T{0:03}</a></td><td>{1}</td><td>{u} × {v} × {t}</td></tr>",i+1,esc(&a.name))
            }
            html += "</table>";
        }
        html += "</section>";
        if let Ok(rows) = self.boxes() {
            for row in rows {
                html += &row.sheet(&self.boards, &header);
            }
        }
        for (i, a) in self.boards.iter().enumerate() {
            let id = format!("T{:03}", i + 1);
            let [u, v, t] = a.uv();
            let [l, w] = a.blank().map(|n| n as f64 / 10.);
            let [px, py, pz] = a.pos;
            let [aa, bb, cc, dd] = a.edge.map(|n| n as f64 / 10.);
            let (axis, side) = [("Y / Z", "X"), ("X / Z", "Y"), ("X / Y", "Z")][a.axis];
            let k = (600. / u as f64).min(255. / v as f64);
            let (du, dv) = (u as f64 * k, v as f64 * k);
            let (left, top) = (380. - du / 2., 164. - dv / 2.);
            let bottom = top + dv;
            let grain = if a.grain { "V ↑" } else { "U →" };
            html += &format!(
                r##"<section id="{id}">{header}<h1>{id} · {}</h1><p>{} · {} · {} mm</p>
<svg viewBox="0 0 760 340" role="img" aria-label="Fertigkontur {id}"><rect x="{left}" y="{top}" width="{du}" height="{dv}" stroke="#22515b" stroke-width="1.5" fill="#e1eeec"/><g text-anchor="middle" fill="#204853" font-size="16"><text x="380" y="23">U · {u}</text><text transform="translate(40 164) rotate(-90)">V · {v}</text><text x="380" y="325">Faser {grain}</text></g><circle cx="{left}" cy="{bottom}" r="3" fill="#204853"/>"##,
                esc(&a.name),
                esc(&a.substrate),
                a.surface().0,
                t
            );
            for b in &a.holes {
                html += &format!(
                    r##"<circle cx="{}" cy="{}" r="{}" stroke="{}" stroke-width="1.6" fill="none"/>"##,
                    left + b.u as f64 * k,
                    bottom - b.v as f64 * k,
                    (b.diam as f64 * k / 2.).max(1.5),
                    if b.reverse { "#b56825" } else { "#00766c" }
                )
            }
            html+=&format!("</svg><table><tr><th>Fertig</th><td>{u} × {v}</td><th>Roh</th><td>{l:.1} × {w:.1}</td></tr><tr><th>U min / max</th><td>{aa:.1} / {bb:.1}</td><th>V min / max</th><td>{cc:.1} / {dd:.1}</td></tr><tr><th>U / V</th><td>{axis}</td><th>X / Y / Z</th><td>{px} / {py} / {pz}</td></tr></table>");
            if !a.holes.is_empty() {
                html+=&format!("<h2>Bohrungen ab Fertigkante · A (+{side}) grün, B (−{side}) orange</h2><table><thead><tr><th>Seite</th><th>U</th><th>V</th><th>Ø</th><th>Tiefe</th></tr></thead>");
                for h in &a.holes {
                    html += &format!(
                        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        if h.reverse { "B" } else { "A" },
                        h.u,
                        h.v,
                        h.diam,
                        h.depth
                    )
                }
                html += "</table>"
            }
            if let Some(origin)=&a.origin{
                html+=&format!("<p>{} · <a href='Modellvergleich.csv' download>Maßvergleich</a></p>",esc(&origin.label()));
            }
            html+=&format!("<footer><a href='#'>Zum Verzeichnis</a><span><a href='{id}.dxf' download>{id}.dxf</a> · Entwurf ohne Maschinenfreigabe</span></footer></section>");
        }
        html += "</body></html>";
        html
    }
}
