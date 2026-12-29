//! Ein Datenstand für die Tabellenansicht und den CSV-Export. Alle Berechnungen
//! laufen in Modellmetern. Erst die Ausgabewerte werden gerundet.
use crate::{
    ausgabe::Meta,
    detail::Book,
    gebaeude::Plate,
    kern::{Doc, Item, Kind, Pt},
    platte, raeume,
};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub info: String,
}

impl Table {
    fn new(title: &str, columns: [&str; 8], info: &str) -> Self {
        Self {
            title: title.into(),
            columns: columns.into_iter().map(str::to_owned).collect(),
            rows: Vec::new(),
            info: info.into(),
        }
    }

    fn add(&mut self, values: [String; 8]) {
        self.rows.push(values.into());
    }
}

pub(crate) fn number(m: &Meta, value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if m.lang == 2 {
        text
    } else {
        text.replace('.', ",")
    }
}

/// BIM-40: Wände, die zu einem anderen Haus zählen.
type Fremd = std::collections::BTreeSet<u32>;

fn metres(m: &Meta, x: f64) -> String {
    number(m, x, 3)
}
fn amount(m: &Meta, x: f64) -> String {
    number(m, x, 4)
}
fn dimensions(m: &Meta, a: f64, b: f64) -> String {
    format!("{} × {}", metres(m, a), metres(m, b))
}

fn floor(book: &Book, m: &Meta, index: usize) -> String {
    if let Some(h) = &book.house {
        if h.datum.names.contains_key(&index) || index < h.datum.ground {
            return book.level_label(index, m.lang, false);
        }
    }
    let index = index.saturating_sub(book.house.as_ref().map_or(0, |h| h.datum.ground));
    if index == 0 {
        return m.t("EG", "PT", "GF", "RDC").into();
    }
    match m.lang {
        1 => format!("P{index}"),
        2 => format!("L{index}"),
        3 => format!("R+{index}"),
        _ => format!("{index}. OG"),
    }
}

fn perimeter(poly: &[Pt]) -> f64 {
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .map(|(p, q)| p.dist(*q))
        .sum()
}

// Den tatsächlichen Flächenanteil des Treppenlochs je Raum bestimmen. Damit
// wird auch bei konkaven Grundrissen nur der geometrische Schnitt abgezogen.
pub(crate) fn room_cut(poly: &[Pt], (lo, hi): (Pt, Pt)) -> f64 {
    let mut ring = poly.to_vec();
    for (x, value, sign) in [
        (true, lo.x, 1.),
        (true, hi.x, -1.),
        (false, lo.y, 1.),
        (false, hi.y, -1.),
    ] {
        let dist = |p: Pt| ((if x { p.x } else { p.y }) - value) * sign;
        let mut next = Vec::new();
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let (da, db) = (dist(a), dist(b));
            if da >= 0. {
                next.push(a);
            }
            if (da < 0. && db > 0.) || (da > 0. && db < 0.) {
                next.push(a + (b - a) * (da / (da - db)));
            }
        }
        if next.len() < 3 {
            return 0.;
        }
        ring = next;
    }
    platte::flaeche(&ring)
}

fn rooms_with_cut(doc: &Doc, book: &Book, loecher: Vec<(Pt, Pt)>) -> impl Iterator<Item = (raeume::Raum, f64)> {
    raeume::im_modell(doc, book).into_iter().map(move |r| {
        let cut = loecher
            .iter()
            .map(|rect| room_cut(&r.punkte, *rect))
            // Ab 0 addieren: Die leere Summe wäre −0 und stünde so im Blatt.
            .fold(0., |a, b| a + b)
            .min(r.flaeche);
        (r, cut)
    })
}

fn room_rows(
    table: &mut Table,
    m: &Meta,
    level: &str,
    doc: &Doc,
    loecher: Vec<(Pt, Pt)>,
    book: &Book,
    ix: usize,
) {
    let (rooms, cuts): (Vec<_>, Vec<_>) = rooms_with_cut(doc, book, loecher).unzip();
    // BIM-11: Über Lufträumen und Rücksprüngen zählt die Fläche nicht,
    // unter einem Schornstein ebenso wenig (BIM-47).
    let zug = |r: &raeume::Raum| crate::schornstein::oeffnung::raumabzug(book, ix, &r.punkte);
    let cuts: Vec<f64> = rooms.iter().zip(cuts).map(|(r, c)| (c + book.teilebenen.abzug(ix, &r.punkte) + zug(r)).min(r.flaeche)).collect();
    let stamps = crate::raumdaten::stamps(book, ix, &rooms);
    for ((r, cut), stamp) in rooms.into_iter().zip(cuts).zip(stamps) {
        let basis = if r.innen {
            m.t("Innenkante", "Interno", "Inside face", "Nu intérieur")
        } else {
            m.t("Wandachse", "Asse muro", "Wall axis", "Axe du mur")
        };
        let walls = r
            .waende
            .iter()
            .map(|id| format!("W-{id:02}"))
            .collect::<Vec<_>>()
            .join(" ");
        let data = stamp.info;
        let mut row = vec![
            level.into(),
            data.number,
            basis.into(),
            metres(m, r.umfang()),
            amount(m, r.flaeche),
            amount(m, cut),
            amount(m, r.flaeche - cut),
            walls,
        ];
        if !book.rooms.is_empty() {
            row.extend([
                data.name,
                data.usage,
                if data.target > 0. {
                    amount(m, data.target)
                } else {
                    String::new()
                },
                if stamp.custom {
                    metres(m, data.offset)
                } else {
                    String::new()
                },
                data.finish,
            ]);
        }
        table.rows.push(row);
    }
}

fn quantity(
    table: &mut Table,
    m: &Meta,
    level: &str,
    name: String,
    geometry: String,
    thickness: f64,
    gross: f64,
    cut: f64,
) {
    let net = gross - cut;
    let mm = thickness * 1000.;
    table.add([
        level.into(),
        name,
        geometry,
        number(m, mm, if (mm - mm.round()).abs() < 1e-8 { 0 } else { 2 }),
        amount(m, gross),
        amount(m, cut),
        amount(m, net),
        amount(m, net * thickness),
    ]);
}

fn plate_row(
    table: &mut Table,
    m: &Meta,
    level: &str,
    code: String,
    plate: &Plate,
    loecher: &[(Pt, Pt)],
    cut: f64,
) {
    let geometry = match loecher {
        [] => format!(
            "{} {}",
            m.t("U", "P", "P", "P"),
            metres(m, perimeter(&plate.outline))
        ),
        [(lo, hi)] => format!(
            "{} {}",
            m.t("Loch", "Foro", "Void", "Trémie"),
            dimensions(m, hi.x - lo.x, hi.y - lo.y)
        ),
        // BIM-27: Die Einzelmaße stehen in der Tabelle „Treppen“.
        _ => format!("{} {}", loecher.len(), m.t("Löcher", "fori", "voids", "trémies")),
    };
    quantity(
        table,
        m,
        level,
        code,
        geometry,
        plate.slab,
        platte::flaeche(&plate.outline),
        cut,
    );
}

/// Abzug der Geschossplatte in m²: Treppenlöcher, Lufträume und Rücksprünge.
/// Tabelle und Mengenliste (KOS-02) rechnen mit demselben Wert.
pub(crate) fn plattenabzug(h: &crate::gebaeude::House, book: &Book, ix: usize) -> f64 {
    let loecher = h.loecher(ix).iter().fold(0., |s, (lo, hi)| s + (hi.x - lo.x) * (hi.y - lo.y));
    // BIM-11: ohne Lufträume und Rücksprünge
    loecher + crate::teilgeschoss::platte::abzug(book, ix, &h.levels[ix].plate.outline)
}
/// Dicke in Metern und Nettofläche in m² von Belag, Estrich und Trittschalldämmung.
pub(crate) fn bodenschichten(plate: &Plate, layout: &platte::boden::Layout) -> [(f64, f64); 3] {
    let area = layout.floor.area();
    let substrate = area + layout.raised.area();
    [
        (plate.top, area),
        (plate.screed, substrate),
        (plate.finish - plate.screed - plate.top, substrate),
    ]
}

fn openings_by_wall(doc: &Doc) -> HashMap<u32, Vec<&Item>> {
    let mut openings: HashMap<u32, Vec<&Item>> = HashMap::new();
    for item in doc.items.iter().filter(|i| i.kind.is_opening()) {
        openings.entry(item.host).or_default().push(item);
    }
    openings
}

fn walls_and_openings(q: &mut Table, o: &mut Table, m: &Meta, level: &str, doc: &Doc, book: &Book, fremd: &Fremd) {
    let mut walls: Vec<_> = doc.items.iter().filter(|v| v.kind == Kind::Wall && !fremd.contains(&v.id)).collect();
    walls.sort_unstable_by_key(|v| v.id);
    let mut openings = openings_by_wall(doc);
    for w in walls {
        let code = format!("W-{:02}", w.id);
        let length = w.a.dist(w.b);
        let mut cut = 0.;
        let station = |i: &Item| w.a.dist(i.a).min(w.a.dist(i.b));
        if let Some(list) = openings.get_mut(&w.id) {
            list.sort_by(|a, b| {
                station(a)
                    .total_cmp(&station(b))
                    .then_with(|| a.id.cmp(&b.id))
            });
            for item in list {
                let width = item.a.dist(item.b);
                let area = width * item.height;
                let (prefix, kind) = if item.kind == Kind::Window {
                    ("F", m.t("Fenster", "Finestra", "Window", "Fenêtre"))
                } else {
                    ("T", m.t("Tür", "Porta", "Door", "Porte"))
                };
                o.add([
                    level.into(),
                    if let Some((_, r, _)) = book.types.opening_family(item.id) {
                        format!("{prefix}-{:02} {kind} · {}", item.id, r.title())
                    } else {
                        format!("{prefix}-{:02} {kind}", item.id)
                    },
                    code.clone(),
                    metres(m, station(item)),
                    metres(m, width),
                    metres(m, item.height),
                    metres(m, item.sill),
                    amount(m, area),
                ]);
                if o.columns.len() > 8 {
                    let more = book.types.opening_family(item.id).and_then(|(_, r, _)| {
                        let frame = crate::schichten::rahmen_an(w, book, item)?;
                        let d = frame.division?;
                        let mm = |x: f64| number(m, x * 1000., 2);
                        Some([
                            r.name().to_owned(),
                            r.revision().to_string(),
                            mm(frame.fuge),
                            mm(d.frame_width()),
                            mm(d.frame_height()),
                            mm(d.rim),
                            mm(d.post),
                            number(m, r.share() as f64 / 10., 1),
                            mm(d.left),
                            mm(d.right),
                            mm(d.height),
                            amount(m, d.glass_area()),
                            r.active().to_string(),
                        ])
                    });
                    let row = o.rows.last_mut().expect("Öffnungszeile");
                    if let Some(v) = more {
                        row.extend(v)
                    }
                    row.resize(o.columns.len(), String::new());
                }
                cut += area;
            }
        }
        let offen = openings.get(&w.id).map_or(&[][..], Vec::as_slice);
        cut += crate::durchbruch::wandflaeche(book, w, offen); // KOD-06
        quantity(
            q,
            m,
            level,
            format!("{code} {}", m.t("Wand", "Parete", "Wall", "Mur")),
            dimensions(m, length, w.height),
            w.thick,
            length * w.height,
            cut,
        );
        wall_sides(q, m, level, doc, book, w, &code);
    }
}

/// BIM-13: Wandflächen zwischen Wandkrone und Dachunterseite.
/// Fenster und Öffnungen im Giebel stehen als Abzug und in der Öffnungsliste.
fn dachwaende(q: &mut Table, o: &mut Table, m: &Meta, level: &str, doc: &Doc, book: &Book, fremd: &Fremd) {
    let name = m.t("Wand bis Dach", "Parete fino al tetto", "Wall up to roof", "Mur jusqu’au toit");
    let eq = m.t("Ersatzfläche V/d", "Superficie V/d", "Equivalent area V/d", "Surface équiv. V/d");
    for k in crate::schichten::dachkoepfe(doc, book).into_iter().filter(|k| !fremd.contains(&k.wand)) {
        let (brutto, abzug) = k.flaechen();
        quantity(
            q,
            m,
            level,
            format!("W-{:02} {name}", k.wand),
            format!("{eq} · z {}", metres(m, k.hoechste())),
            k.dicke,
            brutto,
            abzug,
        );
        for e in &k.fenster {
            let v = &e.oeffnung;
            o.add([
                level.into(),
                v.name.clone(),
                format!("W-{:02}", k.wand),
                metres(m, v.seiten().0),
                metres(m, v.breite),
                metres(m, v.hoehe),
                metres(m, v.unten),
                amount(m, v.breite * v.hoehe),
            ]);
            if o.columns.len() > 8 {
                o.rows.last_mut().expect("Öffnungszeile").resize(o.columns.len(), String::new());
            }
        }
    }
}

/// BIM-10 · Für eine Wand mit eigener Wandform beide Seiten getrennt aus dem
/// Modell, abzüglich Öffnungen, dazu die Laibungsflächen und das Körpervolumen.
fn wall_sides(q: &mut Table, m: &Meta, level: &str, doc: &Doc, book: &Book, w: &Item, code: &str) {
    let Some(profile) = book.volumes.forms.0.get(&w.id) else {
        return;
    };
    let holes: Vec<&Item> = doc
        .items
        .iter()
        .filter(|o| o.kind.is_opening() && o.host == w.id)
        .collect();
    let wall = m.t("Wand", "Parete", "Wall", "Mur");
    let Ok(body) = profile.build(book, w, &holes) else {
        q.add([
            level.into(),
            format!("{code} {wall} · {}", m.t("Wandform prüfen", "Verificare la forma", "Check wall shape", "Vérifier la forme")),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]);
        return;
    };
    let x = body.quantify();
    let depth = format!(
        "{} / {}",
        number(m, body.depths[0] * 1000., 0),
        number(m, body.depths[1] * 1000., 0)
    );
    let axis = format!("L {}", metres(m, body.length()));
    for (j, side) in [
        m.t("Seite rechts von A → B", "Lato destro A → B", "Right of A → B", "Côté droit A → B"),
        m.t("Seite links von A → B", "Lato sinistro A → B", "Left of A → B", "Côté gauche A → B"),
    ]
    .into_iter()
    .enumerate()
    {
        q.add([
            level.into(),
            format!("{code} {wall} · {side}"),
            axis.clone(),
            depth.clone(),
            amount(m, x.gross[j]),
            amount(m, x.gross[j] - x.net[j]),
            amount(m, x.net[j]),
            String::new(),
        ]);
    }
    q.add([
        level.into(),
        format!("{code} {wall} · {}", m.t("Laibungen", "Imbotti", "Reveals", "Tableaux")),
        format!("{} {}", holes.len(), m.t("Öffnungen", "aperture", "openings", "baies")),
        depth.clone(),
        String::new(),
        String::new(),
        amount(m, x.laibung()),
        String::new(),
    ]);
    q.add([
        level.into(),
        format!("{code} {wall} · {}", m.t("Modellkörper", "Solido del modello", "Model solid", "Solide du modèle")),
        axis,
        depth,
        String::new(),
        String::new(),
        String::new(),
        amount(m, x.volume),
    ]);
}

pub fn tables(doc: &Doc, book: &Book, meta: &Meta) -> Vec<Table> {
    let m = meta;
    let fremd = crate::hausgruppe::fremde_waende(doc, book); // BIM-40
    let lvl = m.t("Ebene", "Piano", "Level", "Niveau");
    let gross = m.t("Brutto m²", "Lordo m²", "Gross m²", "Brut m²");
    let net = m.t("Netto m²", "Netto m²", "Net m²", "Net m²");
    let mut rooms=Table::new(m.t("Räume","Vani","Rooms","Locaux"),[
        lvl,m.t("Raum","Vano","Room","Local"),m.t("Bezug","Riferimento","Basis","Référence"),
        m.t("Umfang m","Perimetro m","Perimeter m","Périmètre m"),
        gross,m.t("Loch m²","Foro m²","Void m²","Trémie m²"),net,m.t("Wand-IDs","ID pareti","Wall IDs","ID murs")
    ],m.t(
        "Raumnummern wie im Plan. Netto nach Abzug der Treppenöffnung. Umfang ohne Lochrand. Geometrische Entwurfswerte.",
        "Numeri come in pianta. Superficie netta detratto il foro scala. Perimetro senza bordo del foro. Valori geometrici di progetto.",
        "Room numbers follow the plan. Net area excludes the stair void. Perimeter excludes the void edge. Geometric design values.",
        "Numéros du plan. Surface nette après déduction de la trémie. Périmètre hors trémie. Valeurs géométriques du projet."
    ));
    if !book.rooms.is_empty() {
        rooms.columns.extend(
            [
                m.t("Name", "Nome", "Name", "Nom"),
                m.t("Nutzung", "Uso", "Usage", "Usage"),
                m.t("Soll m²", "Prevista m²", "Target m²", "Objectif m²"),
                m.t("Ab FFB m", "Da pavimento m", "From FFL m", "Du sol fini m"),
                m.t("Bodenbelag", "Pavimento", "Floor finish", "Revêtement"),
            ]
            .map(str::to_owned),
        );
        if book.rooms.pending() > 0 {
            rooms.info.push_str(&format!(
                " {} {}",
                book.rooms.pending(),
                m.t(
                    "Zuordnungen prüfen.",
                    "assegnazioni da verificare.",
                    "assignments to review.",
                    "affectations à vérifier."
                )
            ));
        }
    }
    let mut quantities=Table::new(m.t("Bauteilmengen","Quantità per elemento","Element quantities","Quantités par élément"),[
        lvl,m.t("Bauteil","Elemento","Element","Élément"),m.t("Geometrie m","Geometria m","Geometry m","Géométrie m"),
        m.t("Dicke mm","Spessore mm","Depth mm","Ép. mm"),gross,m.t("Abzug m²","Deduz. m²","Deduct m²","Déduit m²"),net,
        m.t("Netto m³","Netto m³","Net m³","Net m³")
    ],m.t(
        "Wandachse × Höhe abzüglich Öffnungen, ohne Stoßkorrektur. Rohplatten abzüglich Treppenloch. U = Umfang.",
        "Asse × altezza meno aperture, senza correzione dei nodi. Solette al netto del foro scala. P = perimetro.",
        "Wall axis × height less openings, without junction corrections. Structural slabs exclude stair voids. P = perimeter.",
        "Axe × hauteur moins les baies, sans correction aux jonctions. Dalles brutes hors trémie. P = périmètre."
    ));
    let mut openings=Table::new(m.t("Öffnungen","Aperture","Openings","Baies"),[
        lvl,m.t("Öffnung","Apertura","Opening","Baie"),m.t("Wand","Parete","Wall","Mur"),
        m.t("Abstand m","Distanza m","Offset m","Distance m"),
        m.t("Breite m","Larghezza m","Width m","Largeur m"),m.t("Höhe m","Altezza m","Height m","Hauteur m"),
        m.t("Unterkante m","Soglia m","Bottom m","Seuil m"),m.t("Abzug m²","Deduz. m²","Deduct m²","Déduit m²")
    ],m.t(
        "Abstand vom Wandanfang bis zur ersten Laibung. Unterkante ab Fertigboden. Breite × Höhe ergibt den Wandabzug.",
        "Distanza dall’inizio della parete alla prima spalletta. Soglia dal pavimento finito. Deduzione pari a larghezza × altezza.",
        "Offset from wall start to the first jamb. Bottom above finished floor. Width × height gives the wall deduction.",
        "Distance du début du mur au premier tableau. Seuil depuis le sol fini. Déduction égale à la largeur × la hauteur."
    ));
    if book.types.uses_families() {
        openings.columns.extend(
            [
                m.t("Familie", "Famiglia", "Family", "Famille"),
                m.t("Stand", "Versione", "Version", "Version"),
                m.t("Fuge mm", "Giunto mm", "Joint mm", "Joint mm"),
                m.t("Rahmen B mm", "Telaio L mm", "Frame W mm", "Cadre L mm"),
                m.t("Rahmen H mm", "Telaio H mm", "Frame H mm", "Cadre H mm"),
                m.t("Ansicht mm", "Profilo mm", "Rim mm", "Profil mm"),
                m.t(
                    "Stulp mm",
                    "Nodo centrale mm",
                    "Meeting stile mm",
                    "Battement mm",
                ),
                m.t("Anteil A %", "Quota A %", "Share A %", "Part A %"),
                m.t("Glas A mm", "Vetro A mm", "Glass A mm", "Verre A mm"),
                m.t("Glas B mm", "Vetro B mm", "Glass B mm", "Verre B mm"),
                m.t(
                    "Glashöhe mm",
                    "Altezza vetro mm",
                    "Glass H mm",
                    "Hauteur verre mm",
                ),
                m.t(
                    "Glaslicht m²",
                    "Luce vetri m²",
                    "Glass area m²",
                    "Clair de verre m²",
                ),
                m.t(
                    "Gehflügel",
                    "Anta attiva",
                    "Active leaf",
                    "Vantail de service",
                ),
            ]
            .map(str::to_owned),
        );
        openings.info.push_str(m.t(
           " A liegt am Anfang der Wandachse. Glasbreiten beziehen sich auf die freie Sichtfläche. Keine Bestellmaße.",
           " A verso l’inizio dell’asse parete. Larghezze riferite alla luce del vetro. Non per l’ordine.",
           " A is towards the start of the wall. Glass widths are visible clearances. Not for ordering.",
           " A est côté départ du mur. Largeurs au clair de verre. Pas de cotes de commande."
       ));
    }
    if let Some(h) = &book.house {
        for (index, f) in h.levels.iter().enumerate() {
            let level = floor(book, m, index);
            // Nur die aktive Ebene liegt im übergebenen Dokument.
            let plan = h.doc(doc, index);
            let loecher = h.loecher(index);
            room_rows(&mut rooms, m, &level, plan, loecher.clone(), book, index);
            walls_and_openings(&mut quantities, &mut openings, m, &level, plan, book, &fremd);
            dachwaende(&mut quantities, &mut openings, m, &level, plan, book, &fremd);
            let id = format!(
                "P-{:02} {}",
                index + 1,
                if book
                    .volumes
                    .footings
                    .is_base(&crate::baukoerper::gruendung::Base::floor(book, index))
                {
                    m.t("Bodenplatte", "Platea", "Base slab", "Radier")
                } else {
                    m.t("Platte", "Soletta", "Slab", "Dalle")
                }
            );
            // BIM-04: Die Holzbalkendecke heißt auch in der Liste so.
            let id = if f.plate.holz.is_some() {
                format!("P-{:02} {}", index + 1, m.t("Holzbalkendecke", "Solaio in legno", "Timber joist floor", "Plancher bois"))
            } else {
                id
            };
            plate_row(&mut quantities, m, &level, id, &f.plate, &loecher, plattenabzug(h, book, index));
        }
        plate_row(
            &mut quantities,
            m,
            m.t("Dach", "Tetto", "Roof", "Toit"),
            format!("D-01 {}", m.t("Platte", "Soletta", "Slab", "Dalle")),
            &h.roof,
            &[],
            crate::dacheinbau::platte::abzug(book), // BIM-24
        );
    } else {
        let level = m.t("Plan", "Pianta", "Plan", "Plan");
        room_rows(&mut rooms, m, level, doc, vec![], book, 0);
        walls_and_openings(&mut quantities, &mut openings, m, level, doc, book, &fremd);
        dachwaende(&mut quantities, &mut openings, m, level, doc, book, &fremd);
    }
    let keile = crate::flachdach::ersetzte(book); // BIM-25
    for (n, v) in book.volumes.bodies.iter().enumerate().filter(|(_, v)| !keile.contains(&v.id.as_str())) {
        let mut level = v
            .ix(book)
            .map(|i| floor(book, m, i))
            .unwrap_or_else(|| m.t("Projekt", "Progetto", "Project", "Projet").into());
        if v.kind == crate::baukoerper::Kind::Basement {
            level = m.t("UG", "Interrato", "Basement", "Sous-sol").into();
        }
        // BIM-36: Ein Tonnendach zählt je Traufe einmal, nicht je Streifen.
        let bogen = match crate::baukoerper::dach::tonne::mengenzeile(book, v) {
            Some(None) => continue,
            zeile => zeile.flatten(),
        };
        let label = format!("B-{:02} {}", n + 1, bogen.as_ref().map_or(&v.label, |b| &b.name));
        let label = if book
            .volumes
            .footings
            .is_base(&crate::baukoerper::gruendung::Base::body(&v.id))
        {
            format!(
                "{} · {}",
                label,
                m.t("Gründung", "Fondazione", "Foundation", "Fondation")
            )
        } else {
            label
        };
        let geometry = if let Some(b) = &bogen {
            format!(
                "{} {}  ·  {}°  ·  z {}",
                m.t("Bogen R", "Arco R", "Arc R", "Arc R"),
                metres(m, b.radius),
                number(m, b.neigung, 1),
                metres(m, b.unten + v.z(book) - v.z)
            )
        } else if v.kind == crate::baukoerper::Kind::Roof {
            format!("{}°  ·  z {}", number(m, v.pitch, 1), metres(m, v.z(book)))
        } else {
            format!(
                "z {}  ·  U {}",
                metres(m, v.z(book)),
                metres(m, perimeter(&v.ring))
            )
        };
        quantity(
            &mut quantities,
            m,
            &level,
            label.clone(),
            geometry,
            v.depth,
            bogen.as_ref().map_or_else(|| v.gross(), |b| b.brutto),
            bogen.as_ref().map_or_else(|| crate::baukoerper::dach::abzug(book, v), |b| b.abzug), // BIM-13
        );
        if let Ok(Some(g)) = v.gable(book) {
            let name = m.t(
                "Giebel und Dachrand",
                "Timpani e bordo tetto",
                "Gables and eaves",
                "Pignons et rives",
            );
            let eq = m.t(
                "Ersatzfläche V/d",
                "Superficie V/d",
                "Equivalent area V/d",
                "Surface équiv. V/d",
            );
            quantity(
                &mut quantities,
                m,
                &level,
                format!("{label} · {name}"),
                format!("{eq} · z {}", metres(m, g.low)),
                g.thickness,
                g.volume / g.thickness,
                0.,
            );
        }
        if v.kind == crate::baukoerper::Kind::Basement {
            let walls = m.t("Wände", "Pareti", "Walls", "Murs");
            quantity(
                &mut quantities,
                m,
                &level,
                format!("{label} · {walls}"),
                format!("h {}", metres(m, v.clear)),
                v.wall,
                v.wall_volume() / v.wall,
                0.,
            );
        }
    }
    if book
        .volumes
        .bodies
        .iter()
        .any(|v| v.kind == crate::baukoerper::Kind::Roof)
    {
        quantities.info.push_str(m.t(
            " Freie Dächer mit geneigter Fläche und senkrechter Dicke.",
            " Tetti con area inclinata e spessore normale.",
            " Pitched roofs use slope area and normal thickness.",
            " Toits avec surface inclinée et épaisseur normale.",
        ));
    }
    for f in &book.volumes.footings.items {
        let Ok(at) = f.base.resolve(book) else {
            continue;
        };
        let level = floor(book, m, at.level);
        for (i, p) in f.parts().iter().enumerate() {
            let l = p.end - p.start;
            let code = if f.steps.is_empty() {
                f.label.clone()
            } else {
                format!("{} · {:02}", f.label, i + 1)
            };
            quantity(
                &mut quantities,
                m,
                &level,
                code,
                format!(
                    "{} · z {}",
                    dimensions(m, l, f.width),
                    metres(m, at.z - f.drop - p.depth)
                ),
                p.depth,
                l * f.width,
                0.,
            );
        }
    }
    if !book.volumes.footings.is_empty() {
        quantities.info.push_str(m.t(
            " Bei Fundamenten steht z für die jeweilige Sohle. Platten werden einmal erfasst.",
            " Per le fondazioni z indica la quota di posa. Platee computate una sola volta.",
            " Each footing segment gives its bottom elevation z. Base slabs counted once.",
            " Pour les fondations z indique la cote inférieure. Radiers comptés une seule fois.",
        ));
    }
    // BIM-12: je Schicht einer mehrschichtigen Decke eine Zeile.
    for z in crate::platte::decke::ansicht::mengenzeilen(book) {
        quantity(&mut quantities, m, &floor(book, m, z.ebene), z.name, z.geometrie, z.dicke, z.brutto, z.abzug);
    }
    // BIM-23: je Schicht der Begrünung eine Zeile, dazu der Kiesstreifen.
    for z in crate::gruendach::mengenzeilen(book, m) {
        quantity(&mut quantities, m, &floor(book, m, z.ebene), z.name, z.geometrie, z.dicke, z.flaeche, 0.);
    }
    // BIM-25: je Schicht unter und über der Gefälledämmung eine Zeile.
    for z in crate::flachdach::mengenzeilen(book, m) {
        quantity(&mut quantities, m, &floor(book, m, z.ebene), z.name, z.geometrie, z.dicke, z.flaeche, 0.);
    }
    let mut out = vec![rooms, quantities, openings];
    // CAD-13: Stück, Länge, Volumen und Masse der Stützen und Träger.
    out.extend(crate::stuetze::ansicht::tabelle(book, m));
    // BIM-14: Bestellliste der ausgestatteten Fenster und Türen.
    out.extend(crate::oeffnung::ansicht::tabelle(doc, book, m));
    // BIM-39: alle Türen und Fenster mit Bauart, Maß, Anschlag und Beschlag, dazu die Glastrennwände.
    out.extend(crate::tuer::liste::tabelle(doc, book, m));
    out.extend(crate::glaswand::ansicht::tabelle(doc, book, m));
    // BIM-16: Treppen mit Form, Steigungen, Flächen, Geländer und Volumen.
    out.extend(crate::treppe::ausstattung::tabelle(book, m));
    // BIM-11: Flächen je Geschoss und Teilgeschoss, Lufträume und Rücksprünge.
    out.extend(crate::teilgeschoss::ansicht::tabelle(doc, book, m));
    // BIM-17: Fußbodenaufbauten, Wand- und Deckenbekleidungen je Schicht.
    out.extend(crate::ausbau::ansicht::tabelle(doc, book, m));
    // BIM-15: Platten, Füllungen und Profile je Geschoss und Maß.
    out.extend(crate::fassade::mengen::tabelle(doc, book, m));
    // BIM-23: Schubschwellen und Randprofile mit Länge.
    out.extend(crate::gruendach::tabelle(book, m));
    // BIM-13: Rinnen, Fallrohre und Attikaabdeckung.
    out.extend(crate::baukoerper::dach::rand::tabelle(doc, book, m));
    out.extend(crate::baukoerper::dach::sparren::tabelle(book, m)); // BIM-36
    out.extend(crate::baukoerper::dach::rand::traufe::tabelle(book, m));
    // BIM-22: Modulfelder mit Fläche, Leistung und Eigenlast.
    out.extend(crate::solar::tabelle(book, m));
    out.extend(crate::solar::strangtabelle(book, m));
    // BIM-24: Dachfenster, Lichtkuppeln und Durchdringungen mit Öffnungsfläche.
    out.extend(crate::dacheinbau::tabelle(book, m));
    // BIM-38: Vordächer, Wintergärten und Glasdächer je Bauteil mit Kennung.
    out.extend(crate::vorbau::tabelle(doc, book, m));
    // BIM-26: Absturzsicherung, Wartungswege und Schneefang.
    out.extend(crate::dachsicherheit::tabelle(doc, book, m));
    // BIM-25: Gefälledämmung, Anstau und Notwege.
    out.extend(crate::flachdach::tabelle(book, m));
    // BIM-16: Rampen, Schächte und Aufzüge mit ihren Öffnungen.
    out.extend(crate::erschliessung::tabelle(book, m));
    // BIM-33: Achsen mit Lage, Feldweite und gebundenen Bauteilen.
    out.extend(crate::achsen::tabelle(doc, book, m));
    // BIM-35: Raum- und Geschosstypen mit ihren Vorkommen.
    out.extend(crate::raumtypen::tabelle(doc, book, m));
    // BIM-34: Einheiten mit Wohnfläche, Geschosse mit Grundflächen und Rauminhalt.
    out.extend(crate::einheiten::tabellen(doc, book, m));
    // BIM-42: Platten, Fugen, Stellplätze und Stückliste.
    out.extend(crate::halle::tabellen(book, m));
    // BIM-32: Balkone mit Aufbau, Geländer und Wandanschluss.
    out.extend(crate::balkon::tabelle(doc, book, m));
    // LAND-09: Außenanlagen, Pflanzliste und Versiegelung.
    out.extend(crate::gelaende::erdarbeit::hanghaus::formen::garten::tabelle::tabellen(book, m));
    // LAND-10: Rohrlängen, Schächte und Grabenaushub.
    out.extend(crate::aussenleitungen::tabelle(doc, book, m));
    out.extend(crate::keller::tabelle(doc, book, m)); // BIM-37
    out.extend(crate::schornstein::tabelle(doc, book, m)); // BIM-37
    out.extend(crate::fussbodenheizung::tabelle(doc, book, m)); // HEI-03
    out
}

fn material_label(m: &Meta, name: &str) -> &'static str {
    match name {
        "Ungeklärt" => m.t("Ungeklärt","Da verificare","Unresolved","À vérifier"),
        "Außenputz" => m.t(
            "Außenputz",
            "Intonaco esterno",
            "Render",
            "Enduit extérieur",
        ),
        "Innenputz" => m.t(
            "Innenputz",
            "Intonaco interno",
            "Plaster",
            "Enduit intérieur",
        ),
        "Mauerwerk" => m.t("Mauerwerk", "Muratura", "Masonry", "Maçonnerie"),
        // BIM-39
        "Trennwandglas" => m.t("Glas der Trennwand", "Vetro della parete divisoria", "Partition glass", "Verre de la cloison"),
        "Trennwandprofil" => m.t("Profile der Trennwand", "Profili della parete divisoria", "Partition profiles", "Profilés de la cloison"),
        "Brettsperrholz" => m.t(
            "Brettsperrholz",
            "Legno a strati incrociati",
            "Cross-laminated timber",
            "Bois lamellé-croisé",
        ),
        "Stahlständer" => m.t(
            "Stahlständer · Systemvolumen",
            "Montanti in acciaio · volume del sistema",
            "Steel studs · assembly volume",
            "Ossature acier · volume du système",
        ),
        "Holz-Beton-Verbund" => m.t(
            "Holz-Beton-Verbund · Systemvolumen",
            "Legno-calcestruzzo · volume del sistema",
            "Timber–concrete · assembly volume",
            "Bois-béton · volume du système",
        ),
        "Stahlbeton" => m.t(
            "Stahlbeton",
            "Cemento armato",
            "Reinforced concrete",
            "Béton armé",
        ),
        "Holzfaser" => m.t("Holzfaser", "Fibra di legno", "Wood fibre", "Fibre de bois"),
        "Mineralwolle" => m.t(
            "Mineralwolle",
            "Lana minerale",
            "Mineral wool",
            "Laine minérale",
        ),
        "Plattenrand" => m.t("Plattenrand", "Bordo solaio", "Slab edge", "Rive de dalle"),
        "Perimeterdämmung" => m.t(
            "Perimeterdämmung",
            "Isolante perimetrale",
            "Perimeter insulation",
            "Isolation périphérique",
        ),
        "Rand · Holzfaser" => m.t(
            "Rand · Holzfaser",
            "Bordo · Fibra di legno",
            "Edge · Wood fibre",
            "Rive · Fibre de bois",
        ),
        "Rand · Mineralwolle" => m.t(
            "Rand · Mineralwolle",
            "Bordo · Lana minerale",
            "Edge · Mineral wool",
            "Rive · Laine minérale",
        ),
        "Sockelputz" => m.t(
            "Sockelputz",
            "Intonaco zoccolo",
            "Plinth render",
            "Enduit de soubassement",
        ),
        "Randbohle" => m.t("Randbohle", "Tavola di bordo", "Rim board", "Planche de rive"),
        "Deckenrandputz" => m.t(
            "Deckenrandputz",
            "Intonaco sul bordo",
            "Slab edge render",
            "Enduit de rive",
        ),
        _ => m.t("Ungeschichtet", "Senza strati", "Unlayered", "Sans couches"),
    }
}

/// Eigene Liste, da geometrische Schichtvolumen und die Achsmaße der
/// Bauteilliste unterschiedliche Bezugsgrößen haben. Keine Doppelsumme.
pub fn materialien(doc: &Doc, book: &Book, m: &Meta) -> (Table, [(String, String); 3]) {
    let (t, summen) = schichtliste(doc, book, m);
    (t, schichtsummen(m, summen))
}
/// Alle Wände, davon Dämmung, davon mit gespeichertem Detail in m³.
pub(crate) fn schichtsummen(m: &Meta, [total, insulation, stored]: [f64; 3]) -> [(String, String); 3] {
    let metric = |name: &str, v: f64| (name.into(), format!("{} m³", amount(m, v)));
    [
        metric("Alle Wände", total),
        metric("Davon Dämmung", insulation),
        metric("Mit gespeichertem Detail", stored),
    ]
}
pub(crate) fn schichtliste(doc: &Doc, book: &Book, m: &Meta) -> (Table, [f64; 3]) {
    let fremd = crate::hausgruppe::fremde_waende(doc, book); // BIM-40
    let mut t=Table::new(m.t("Schichten","Strati","Layers","Couches"),[
        m.t("Ebene","Piano","Level","Niveau"),m.t("Bauteil","Elemento","Element","Élément"),
        m.t("Nr.","N.","No.","N°"),m.t("Material","Materiale","Material","Matériau"),
        m.t("Dicke mm","Sp. mm","Depth mm","Ép. mm"),
        m.t("Bezug m²","Rif. m²","Basis m²","Réf. m²"),
        m.t("Volumen m³","Volume m³","Volume m³","Volume m³"),
        m.t("Aufbau","Origine","Source","Source")
    ],m.t(
        "Von außen nach innen. Mit L-/T-Stößen, Öffnungsabzug, Fensterlaibungen und deckungsgleichen Plattenrändern bis OK Fertigboden. Bezug = Volumen ÷ Nenndicke. Vorlagen sind unbestätigt. Ohne Verschnitt.",
        "Dall’esterno all’interno. Nodi a L/T, aperture detratte, imbotti e bordi coincidenti fino al pavimento finito. Rif. = volume ÷ spessore nominale. Modelli da confermare. Sfridi esclusi.",
        "Outside to inside. Includes L/T joints, opening deductions, reveals and aligned slab edges up to finished floor. Basis = volume ÷ nominal thickness. Templates are unconfirmed. Excludes waste.",
        "De l’extérieur vers l’intérieur. Joints L/T, baies déduites, tableaux et rives alignées jusqu’au sol fini. Réf. = volume ÷ épaisseur nominale. Modèles à confirmer. Hors chutes."
    ));
    let mut total = 0.;
    let mut insulation = 0.;
    let mut stored = 0.;
    let h = book.house.as_ref();
    for ix in 0..h.map_or(1, |h| h.levels.len()) {
        let level = if h.is_some() {
            floor(book, m, ix)
        } else {
            m.t("Plan", "Pianta", "Plan", "Plan").into()
        };
        let mut last = None;
        let mut ordinal = 0;
        for layer in crate::schichten::mengen(h.map_or(doc, |h| h.doc(doc, ix)), book) {
            if fremd.contains(&layer.wall) {
                continue;
            }
            if last != Some(layer.wall) {
                last = Some(layer.wall);
                ordinal = 0;
            }
            ordinal += 1;
            total += layer.volume;
            if layer.confirmed {
                stored += layer.volume;
            }
            if matches!(
                layer.material,
                "Mineralwolle"
                    | "Holzfaser"
                    | "Perimeterdämmung"
                    | "Rand · Holzfaser"
                    | "Rand · Mineralwolle"
            ) {
                insulation += layer.volume;
            }
            let material = material_label(m, layer.material);
            let status = if layer.confirmed {
                m.t("Detail", "Dettaglio", "Detail", "Détail")
            } else if layer.material == "Ungeschichtet" {
                m.t("Geometrie", "Geometria", "Geometry", "Géométrie")
            } else {
                m.t("Vorlage", "Modello", "Template", "Modèle")
            };
            let source = if layer.edge == Some(false) {
                format!(
                    "{} · {}",
                    status,
                    m.t("Rand offen", "Bordo aperto", "Open edge", "Rive ouverte")
                )
            } else {
                status.into()
            };
            t.add([
                level.clone(),
                format!("W-{:02}", layer.wall),
                ordinal.to_string(),
                material.into(),
                number(m, layer.mm, 1),
                amount(m, layer.area),
                amount(m, layer.volume),
                source,
            ]);
        }
        if let Some(house) = h {
            let plate = &house.levels[ix].plate;
            if let Some(layout) = crate::platte::boden::layout(house.doc(doc, ix), book, plate, &house.loecher(ix)) {
                let names = [
                    m.t("Belag","Pavimento","Floor finish","Revêtement"),
                    m.t("Estrich","Massetto","Screed","Chape"),
                    m.t("Trittschalldämmung","Isolante anticalpestio","Impact insulation","Isolant acoustique"),
                ];
                for (j,(name,(thickness,net))) in names.into_iter().zip(bodenschichten(plate, &layout)).enumerate() {
                    if thickness <= 1e-8 || net <= 1e-8 { continue; }
                    let mut source = m.t("Wandaufstand","Appoggio parete","Wall support","Appui mural").to_owned();
                    if j == 0 {
                        if let Some(fields) = platte::boden::belag::split(house.doc(doc,ix),book,ix,&layout.floor) {
                            if !book.thresholds.is_empty(){
                                for (door,record) in platte::boden::schwelle::installed(house.doc(doc,ix),book){
                                    source.push_str(&format!(" · #{} {} × {} m",door.id,record.kind.title(),number(m,door.a.dist(door.b),3)));
                                }
                            }
                            for field in fields {
                                let title = if field.name.is_empty() {
                                    m.t("Offen","Da assegnare","Unassigned","Non affecté")
                                } else { field.name.as_str() };
                                source.push_str(&format!(" · {title} {} m²",amount(m,field.field.area())));
                            }
                        } else if book.rooms.linked_labels().any(|(i,_,r)|i == ix && !r.finish.is_empty()) {
                            source.push_str(m.t(" · Zuordnung prüfen"," · Verificare"," · Check allocation"," · Vérifier"));
                        }
                    }
                    t.add([level.clone(), format!("P-{:02}",ix+1), (j+1).to_string(),
                        name.into(), number(m, thickness*1000., 1), amount(m,net),
                        amount(m,net*thickness),
                        source]);
                }
                for (j, layer) in layout.layers.iter().enumerate() {
                    let height = if layer.raised { plate.top } else { plate.finish };
                    let net = layer.field.area();
                    if height <= 1e-8 || net <= 1e-8 { continue; }
                    let name = if layer.raised {m.t("Fuß auf Estrich","Base su massetto","Base on screed","Pied sur chape")}
                        else {m.t("Wandfuß","Base parete","Wall base","Pied de mur")};
                    t.add([level.clone(),format!("P-{:02}",ix+1),(j+4).to_string(),
                        format!("{name} · {}",material_label(m,layer.material)),number(m,height*1000.,1),
                        amount(m,net),amount(m,net*height),
                        m.t("Annahme","Ipotesi","Assumption","Hypothèse").into()]);
                }
            } else if plate.finish > 0. {
                t.info.push_str(&format!(" {level} · {}",m.t("Bodenaufbau prüfen","Verificare il pavimento","Check floor layers","Vérifier le sol")));
            }
            holzdecke(&mut t, m, &level, house, ix, book); // BIM-04
        }
    }
    if h.is_some() {
        t.info.push_str(m.t(
            " Annahme für P-Positionen – Ohne Auswahl gilt Rohdecke. Auf Estrich entfällt nur der Belag unter der Wand. Treppenloch abgezogen, Durchgänge enthalten. Am Wandfuß sind die Wandschichten nach unten verlängert. Materialkonflikte prüfen. Summen nur für W-Positionen.",
            " Ipotesi per P – Solaio grezzo se non indicato. Sul massetto si detrae solo il rivestimento. Foro scala escluso, passaggi inclusi. Strati prolungati alla base. Verificare i conflitti. Totali solo per W.",
            " P defaults to slab support. Walls on screed interrupt only the finish. Stair voids excluded, passages included. Wall layers extend to the base. Check conflicts. Totals cover W only.",
            " P suppose un appui sur dalle par défaut. Sur chape, seul le revêtement est déduit. Trémie exclue, passages compris. Couches prolongées au pied du mur. Vérifier les conflits. Totaux pour W uniquement."
        ));
    }
    (t, [total, insulation, stored])
}

/// BIM-04: Rohdecke der Holzbalkendecke als eigene P-Zeilen. Die Balken
/// stehen mit laufenden Metern und Holzvolumen in der Liste.
fn holzdecke(t: &mut Table, m: &Meta, level: &str, house: &crate::gebaeude::House, ix: usize, book: &Book) {
    use crate::platte::balken::Teil;
    let plate = &house.levels[ix].plate;
    let Some(h) = &plate.holz else { return };
    let hole = house.cut_area(ix);
    let luft = crate::teilgeschoss::platte::abzug(book, ix, &plate.outline);
    let netto = (platte::flaeche(&plate.outline) - hole - luft).max(0.);
    let verlegung = h.verlegen(&plate.outline, &platte::balken::im_geschoss(house, book, ix));
    let wechsel = verlegung.wechsel_laufmeter();
    for (k, p) in h.posten(&verlegung, netto).into_iter().enumerate() {
        if p.dicke <= 1e-8 || p.flaeche <= 1e-8 {
            continue;
        }
        let (name, source) = match p.teil {
            Teil::Untersicht => (m.t("Untersicht", "Controsoffitto", "Ceiling lining", "Sous-face").to_string(), String::new()),
            Teil::Balken => (
                format!("{} {:.0}/{:.0}", m.t("Holzbalken", "Travi in legno", "Timber joists", "Solives bois"), h.breite * 1000., h.hoehe * 1000.),
                if wechsel > 1e-9 {
                    format!(
                        "{} lfm · e = {} mm · {} {} lfm",
                        amount(m, p.laufmeter),
                        number(m, h.abstand * 1000., 0),
                        m.t("davon Wechsel", "di cui travi di bordo", "incl. trimmers", "dont chevêtres"),
                        amount(m, wechsel)
                    )
                } else {
                    format!("{} lfm · e = {} mm", amount(m, p.laufmeter), number(m, h.abstand * 1000., 0))
                },
            ),
            Teil::Fuellung => (m.t("Einschub · Dämmung", "Riempimento · isolante", "Infill · insulation", "Remplissage · isolant").to_string(), String::new()),
            Teil::Beplankung => (m.t("Beplankung", "Tavolato", "Sheathing", "Voligeage").to_string(), String::new()),
        };
        let status = m.t("Annahme", "Ipotesi", "Assumption", "Hypothèse");
        t.add([
            level.into(),
            format!("P-{:02}", ix + 1),
            format!("R{}", k + 1),
            name,
            number(m, p.dicke * 1000., 1),
            amount(m, p.flaeche),
            amount(m, p.volumen),
            if source.is_empty() { status.into() } else { format!("{status} · {source}") },
        ]);
    }
}

/// Summen für die Listenansicht. Die Tabellenzellen sind bereits gerundet
/// und dürfen deshalb nicht als Rechengrundlage dienen.
pub fn totals(doc: &Doc, book: &Book, meta: &Meta, tab: usize) -> [(String, String); 3] {
    summen(doc, book, tab).texte(meta, tab)
}
/// BIM-40: Ungerundete Summen, damit sich Häuser addieren lassen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Summen {
    pub raeume: usize,
    pub raumflaeche: f64,
    pub treppenoeffnung: f64,
    pub wandvolumen: f64,
    pub plattenvolumen: f64,
    pub plattenflaeche: f64,
    pub fundamente: Option<f64>,
    pub tueren: usize,
    pub fenster: usize,
    pub wandabzug: f64,
}
pub(crate) fn summen(doc: &Doc, book: &Book, tab: usize) -> Summen {
    let fremd = crate::hausgruppe::fremde_waende(doc, book); // BIM-40
    let mut rooms = 0usize;
    let (mut room_area, mut void_area) = (0., 0.);
    let (mut wall_volume, mut slab_volume, mut slab_area) = (0., 0., 0.);
    let (mut doors, mut windows, mut deduction) = (0usize, 0usize, 0.);
    let house = book.house.as_ref();
    for ix in 0..house.map_or(1, |h| h.levels.len()) {
        let plan = house.map_or(doc, |h| h.doc(doc, ix));
        let loecher = house.map_or(vec![], |h| h.loecher(ix));
        if tab == 1 {
            for (r, cut) in rooms_with_cut(plan, book, loecher) {
                rooms += 1;
                let zug = crate::schornstein::oeffnung::raumabzug(book, ix, &r.punkte); // BIM-47
                room_area += (r.flaeche - cut - zug).max(0.);
                void_area += cut;
            }
            continue;
        }
        let openings = openings_by_wall(plan);
        for w in plan.items.iter().filter(|w| w.kind == Kind::Wall && !fremd.contains(&w.id)) {
            let mut cut = 0.;
            for item in openings.get(&w.id).into_iter().flatten() {
                if item.kind == Kind::Door {
                    doors += 1;
                } else {
                    windows += 1;
                }
                cut += item.a.dist(item.b) * item.height;
            }
            deduction += cut;
            wall_volume += (w.a.dist(w.b) * w.height - cut) * w.thick;
        }
        if tab == 2 {
            wall_volume += crate::schichten::dachkoepfe(plan, book).iter().filter(|k| !fremd.contains(&k.wand)).map(|k| k.volumen()).sum::<f64>();
        }
        if tab == 3 {
            // BIM-13: Fenster und Öffnungen im Giebel.
            for o in crate::schichten::dachkoepfe(plan, book).iter().filter(|k| !fremd.contains(&k.wand)).flat_map(|k| &k.fenster) {
                windows += usize::from(o.oeffnung.art == crate::baukoerper::dach::giebel::Giebelart::Fenster);
                deduction += o.oeffnung.breite * o.oeffnung.hoehe;
            }
        }
        if let (2, Some(h)) = (tab, house) {
            let plate = &h.levels[ix].plate;
            let cut = h.cut_area(ix);
            let net = platte::flaeche(&plate.outline) - cut - crate::teilgeschoss::platte::abzug(book, ix, &plate.outline); // BIM-11
            slab_area += net;
            slab_volume += net * plate.slab;
        }
    }
    // Die Dachplatte steht einmal in der Mengenliste und hat kein Treppenloch.
    // BIM-24: Dacheinbauten öffnen sie.
    if let (2, Some(h)) = (tab, house) {
        let area = platte::flaeche(&h.roof.outline) - crate::dacheinbau::platte::abzug(book);
        slab_area += area;
        slab_volume += area * h.roof.slab;
    }
    if tab == 2 {
        for v in &book.volumes.bodies {
            let net = crate::baukoerper::dach::brutto(book, v) - crate::baukoerper::dach::abzug(book, v); // BIM-13
            slab_area += net;
            slab_volume += net * v.depth;
            wall_volume += v.wall_volume();
            if let Ok(Some(g)) = v.gable(book) {
                wall_volume += g.volume;
            }
        }
    }
    let f = &book.volumes.footings;
    Summen {
        raeume: rooms,
        raumflaeche: room_area,
        treppenoeffnung: void_area,
        wandvolumen: wall_volume,
        plattenvolumen: slab_volume,
        plattenflaeche: slab_area,
        fundamente: (tab == 2 && !f.items.is_empty()).then(|| f.total()),
        tueren: doors,
        fenster: windows,
        wandabzug: deduction,
    }
}
impl Summen {
    pub fn plus(&self, o: &Self) -> Self {
        Self {
            raeume: self.raeume + o.raeume,
            raumflaeche: self.raumflaeche + o.raumflaeche,
            treppenoeffnung: self.treppenoeffnung + o.treppenoeffnung,
            wandvolumen: self.wandvolumen + o.wandvolumen,
            plattenvolumen: self.plattenvolumen + o.plattenvolumen,
            plattenflaeche: self.plattenflaeche + o.plattenflaeche,
            fundamente: match (self.fundamente, o.fundamente) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0.) + b.unwrap_or(0.)),
            },
            tueren: self.tueren + o.tueren,
            fenster: self.fenster + o.fenster,
            wandabzug: self.wandabzug + o.wandabzug,
        }
    }
    pub fn texte(&self, meta: &Meta, tab: usize) -> [(String, String); 3] {
        let measure = |label: &str, value, unit: &str| {
            (label.to_owned(), format!("{} {unit}", amount(meta, value)))
        };
        match tab {
            1 => [
                ("Räume".into(), self.raeume.to_string()),
                measure("Raumfläche netto", self.raumflaeche, "m²"),
                measure("Treppenöffnung", self.treppenoeffnung, "m²"),
            ],
            2 => [
                measure("Wandvolumen netto", self.wandvolumen, "m³"),
                match self.fundamente {
                    None => measure("Plattenvolumen netto", self.plattenvolumen, "m³"),
                    Some(f) => measure("Platten und Fundamente", self.plattenvolumen + f, "m³"),
                },
                measure("Plattenfläche netto", self.plattenflaeche, "m²"),
            ],
            3 => [
                ("Türen".into(), self.tueren.to_string()),
                ("Fenster".into(), self.fenster.to_string()),
                measure("Wandabzug", self.wandabzug, "m²"),
            ],
            _ => Default::default(),
        }
    }
}

// CSV-Felder bleiben auch bei Anführungszeichen und importierten Projekttexten
// in genau einer Zelle. Tabellenkalkulationen dürfen keine Formeln ausführen.
fn field(value: &str, separator: char) -> String {
    let first = value.trim_start_matches(|c: char| {
        c.is_whitespace()
            || c.is_control()
            || matches!(
                c,
                '\u{feff}' | '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{2060}'
            )
    });
    let guard = matches!(
        first.chars().next(),
        Some('=' | '+' | '-' | '@' | '＝' | '＋' | '－' | '＠')
    ) || matches!(value.chars().next(), Some('\t' | '\n' | '\r'));
    let mut cell = String::new();
    if guard {
        cell.push('\'');
    }
    for c in value.chars() {
        cell.push(if c.is_control() { ' ' } else { c });
    }
    if cell.contains(separator) || cell.contains('"') || cell.trim() != cell {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell
    }
}

pub fn csv(table: &Table, meta: &Meta) -> String {
    let m = meta;
    let separator = if m.lang == 2 { ',' } else { ';' };
    let mut out = String::from("\u{feff}");
    let mut emit = |values: &[&str]| {
        for i in 0..table.columns.len().max(values.len()) {
            if i > 0 {
                out.push(separator);
            }
            if let Some(cell) = values.get(i) {
                out.push_str(&field(cell, separator));
            }
        }
        out.push_str("\r\n");
    };
    emit(&[&table.title]);
    emit(&[
        m.t("Projekt", "Progetto", "Project", "Projet"),
        &m.project,
        m.t("Code", "Codice", "Code", "Code"),
        &m.code,
        m.t("Revision", "Revisione", "Revision", "Révision"),
        &m.revision,
    ]);
    emit(&[
        m.t("Verfasser", "Autore", "Author", "Auteur"),
        &m.author,
        m.t("Datum", "Data", "Date", "Date"),
        &m.date,
    ]);
    emit(&[m.t("Hinweis", "Nota", "Note", "Note"), &table.info]);
    for row in std::iter::once(&table.columns).chain(table.rows.iter()) {
        emit(&row.iter().map(String::as_str).collect::<Vec<_>>());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beispiel, gebaeude::House, treppe::Stair};

    fn meta(lang: usize) -> Meta {
        let mut m = Meta::default();
        m.project = "Haus am Hof".into();
        m.code = "P-042".into();
        m.revision = "B".into();
        m.author = "Testbüro".into();
        m.date = "2026-12-12".into();
        m.lang = lang;
        m
    }

    fn row<'a>(table: &'a Table, code: &str) -> &'a [String] {
        table.rows.iter().find(|r| r[1].starts_with(code)).unwrap()
    }

    #[test]
    fn totals_cover_both_floors_and_the_roof_with_one_stair_void() {
        let mut doc = beispiel::haus();
        let area: f64 = raeume::erkennen(&doc).iter().map(|r| r.flaeche).sum();
        let mut h = House::new(&doc).unwrap();
        h.add(&doc, true).unwrap();
        h.stairs.push(Stair::sample());
        let mut book = Book {
            house: Some(h),
            ..Default::default()
        };
        let m = meta(0);
        let rooms = totals(&doc, &book, &m, 1);
        assert_eq!(rooms[0].1, "10");
        assert_eq!(rooms[1].1, format!("{} m²", amount(&m, 2. * area - 3.4944)));
        assert_eq!(rooms[2].1, "3,4944 m²");
        let parts = totals(&doc, &book, &m, 2);
        assert_eq!(
            parts.clone().map(|p| p.1),
            ["85,5288 m³", "55,5512 m³", "260,5056 m²"]
        );
        let openings = totals(&doc, &book, &m, 3);
        assert_eq!(openings.clone().map(|p| p.1), ["10", "14", "65,0400 m²"]);
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        assert_eq!(rooms, totals(&doc, &book, &m, 1));
        assert_eq!(parts, totals(&doc, &book, &m, 2));
        assert_eq!(openings, totals(&doc, &book, &m, 3));
    }

    #[test]
    fn boden_in_vier_sprachen_und_nach_geschosswechsel() {
        let (mut d,mut b) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        for (lang,finish) in ["Belag","Pavimento","Floor finish","Revêtement"].into_iter().enumerate() {
            let m = meta(lang);
            let (table,_) = materialien(&d,&b,&m);
            let h = b.house.as_ref().unwrap();
            for (ix,f) in h.levels.iter().enumerate() {
                let id = format!("P-{:02}",ix+1);
                let rows = table.rows.iter().filter(|r| r[1]==id).collect::<Vec<_>>();
                assert_eq!(rows.len(),6);
                assert_eq!(rows[0][3],finish);
                let (prefix, materials) = [
                    ("Wandfuß", ["Mauerwerk", "Ungeschichtet", "Innenputz"]),
                    ("Base parete", ["Muratura", "Senza strati", "Intonaco interno"]),
                    ("Wall base", ["Masonry", "Unlayered", "Plaster"]),
                    ("Pied de mur", ["Maçonnerie", "Sans couches", "Enduit intérieur"]),
                ][lang];
                for (row, label) in rows[3..].iter().zip(materials) {
                    assert_eq!(row[3], format!("{prefix} · {label}"));
                }
                let number = |s:&str| s.replace(',',".").parse::<f64>().unwrap();
                let area = platte::flaeche(&f.plate.outline)-h.cut_area(ix);
                let foot:f64 = rows[3..].iter().map(|r|number(&r[5])).sum();
                // Vier auf 0,0001 m² gerundete Werte, sechs Volumina.
                assert!((number(&rows[0][5])+foot-area).abs()<0.00021);
                let volume:f64 = rows.iter().map(|r| number(&r[6])).sum();
                assert!((volume-area*f.plate.finish).abs()<0.00031);
            }
            assert!(csv(&table,&m).contains(finish));
            let h = b.house.as_mut().unwrap();
            h.switch(&mut d,(h.active+1)%h.levels.len());
            assert_eq!(materialien(&d,&b,&m).0,table);
        }
    }

    #[test]
    fn totals_round_after_summing_model_dimensions() {
        let mut doc = Doc::default();
        for (host, y) in [(1, 0.), (3, 4.)] {
            doc.items.push(Item {
                id: host,
                a: Pt::new(0., y),
                b: Pt::new(4.00006, y),
                ..Default::default()
            });
            doc.items.push(Item {
                id: host + 1,
                host,
                kind: Kind::Window,
                a: Pt::new(1., y),
                b: Pt::new(2., y),
                sill: 0.9,
                height: 1.00004,
                ..Default::default()
            });
        }
        let book = Book::default();
        let m = meta(2);
        let t = tables(&doc, &book, &m);
        assert!(t[1].rows.iter().all(|r| r[7] == "2.6400"));
        assert!(t[2].rows.iter().all(|r| r[7] == "1.0000"));
        let parts = totals(&doc, &book, &m, 2);
        assert_eq!(parts.map(|p| p.1), ["5.2801 m³", "0.0000 m³", "0.0000 m²"]);
        let openings = totals(&doc, &book, &m, 3);
        assert_eq!(openings[1].0, "Fenster");
        assert_eq!(openings.map(|p| p.1), ["0", "2", "2.0001 m²"]);
        assert_eq!(totals(&doc, &book, &meta(3), 3)[2].1, "2,0001 m²");
    }

    #[test]
    fn openings_link_to_wall_and_deduct_once() {
        let doc = beispiel::haus();
        let t = tables(&doc, &Book::default(), &meta(0));
        // BIM-39: Die Tür- und Fensterliste steht hinter den Öffnungen und
        // nennt dieselben zwölf, hier alle ohne Bauart.
        assert_eq!(t.len(), 4);
        assert_eq!(t[3].title, "Tür- und Fensterliste");
        assert_eq!(
            (t[0].rows.len(), t[1].rows.len(), t[2].rows.len(), t[3].rows.len()),
            (5, 12, 12, 12)
        );
        assert!(t[3].rows.iter().all(|r| r[1].ends_with("ohne Bauart")));
        for table in &t {
            assert_eq!(table.columns.len(), 8);
            assert!(table.rows.iter().all(|r| r.len() == 8));
        }
        let window = row(&t[2], "F-19 ");
        assert_eq!(
            &window[2..],
            ["W-06", "3,600", "0,800", "1,500", "0,900", "1,2000"]
        );
        let wall = row(&t[1], "W-06 ");
        assert_eq!(&wall[4..], ["24,0000", "4,4250", "19,5750", "7,0470"]);
        let door = row(&t[2], "T-13 ");
        assert_eq!(
            &door[2..],
            ["W-03", "0,650", "1,100", "2,250", "0,000", "2,4750"]
        );
        assert_eq!(row(&t[1], "W-03 ")[5], door[7]);
        assert!(t[0].rows.iter().any(|r| r[7] == "W-01 W-06 W-07 W-09"));
    }

    #[test]
    fn hanghaus_wandfuss_materialmengen() {
        let (doc, book) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        let house = book.house.as_ref().unwrap();
        let (table, _) = materialien(&doc, &book, &meta(2));
        for (i, level) in house.levels.iter().enumerate() {
            let code = format!("P-{:02}", i + 1);
            let rows = table.rows.iter().filter(|r| r[1] == code && r[3].starts_with("Wall base · ")).collect::<Vec<_>>();
            assert!(rows.len() >= 2, "{code} {rows:?}");
            let area = crate::platte::flaeche(&level.plate.outline) - house.cut_area(i);
            let finish = table.rows.iter().find(|r| r[1] == code && r[2] == "1").unwrap()[5].parse::<f64>().unwrap();
            let volume: f64 = rows.iter().map(|r| r[6].parse::<f64>().unwrap()).sum();
            assert!((volume - (area - finish) * level.plate.finish).abs() <= 0.00005 * (rows.len()+1) as f64);
            println!("{code} {rows:?}");
        }
    }

    #[test]
    fn stair_cut_is_on_upper_floor_and_switch_does_not_change_results() {
        let mut doc = beispiel::haus();
        let mut h = House::new(&doc).unwrap();
        h.add(&doc, true).unwrap();
        h.stairs.push(Stair::sample());
        h.check(&doc).unwrap();
        let mut book = Book {
            house: Some(h),
            ..Default::default()
        };
        let m = meta(2);
        let t = tables(&doc, &book, &m);
        assert_eq!(
            (t[0].rows.len(), t[1].rows.len(), t[2].rows.len()),
            (10, 27, 24)
        );
        assert_eq!(row(&t[1], "P-01 ")[5], "0.0000");
        assert_eq!(row(&t[1], "D-01 ")[5], "0.0000");
        let slab = row(&t[1], "P-02 ");
        assert_eq!(slab[0], "L1");
        assert_eq!(&slab[4..], ["88.0000", "3.4944", "84.5056", "18.5912"]);
        let cut: Vec<_> = t[0].rows.iter().filter(|r| r[5] != "0.0000").collect();
        assert_eq!(cut.len(), 1);
        assert_eq!(cut[0][0], "L1");
        assert_eq!(cut[0][5], slab[5]);
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        assert_eq!(t, tables(&doc, &book, &m));
    }

    #[test]
    fn localized_csv_uses_the_displayed_numbers_and_escapes_metadata() {
        let doc = beispiel::haus();
        for (lang, title) in ["Öffnungen", "Aperture", "Openings", "Baies"]
            .into_iter()
            .enumerate()
        {
            let mut m = meta(lang);
            m.project = "=1+1".into();
            m.author = "  @X".into();
            m.code = "A,B;\"C\"".into();
            m.revision = "B\r\n+2".into();
            let t = tables(&doc, &Book::default(), &m);
            let o = &t[2];
            assert_eq!(o.title, title);
            let text = csv(o, &m);
            assert!(text.starts_with('\u{feff}'));
            assert!(text.ends_with("\r\n"));
            assert_eq!(text.matches("\r\n").count(), o.rows.len() + 5);
            assert!(text.contains("'=1+1") && text.contains("'  @X"));
            assert!(text.contains("\"A,B;\"\"C\"\"\""));
            assert!(text.contains("2026-12-12"));
            let separator = if lang == 2 { "," } else { ";" };
            assert!(text.contains(&o.columns.join(separator)));
            assert!(text.contains(&row(o, "F-19 ").join(separator)));
            assert!(text.contains(if lang == 2 {
                ",0.800,1.500,"
            } else {
                ";0,800;1,500;"
            }));
        }
        for bad in ["+1", "-1", "=2+2", "@foo", "\t=2", "\u{feff}=2"] {
            assert!(field(bad, ';').starts_with('\''));
        }
    }

    #[test]
    fn room_cut_handles_two_separate_intersections() {
        let poly = [
            (0., 0.),
            (6., 0.),
            (6., 4.),
            (4., 4.),
            (4., 1.),
            (2., 1.),
            (2., 4.),
            (0., 4.),
        ]
        .map(|(x, y)| Pt::new(x, y));
        let cut = room_cut(&poly, (Pt::new(1., 2.), Pt::new(5., 3.)));
        assert!((cut - 2.).abs() < 1e-8);
        let empty = tables(&Doc::default(), &Book::default(), &meta(0));
        assert!(empty.iter().all(|t| t.rows.is_empty()));
    }
}
