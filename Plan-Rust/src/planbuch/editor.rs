use super::fassung::{Freigabe, Geoeffnet, KURZTEXT};
use super::layout;
use super::revision::Folge;
use super::*;
use crate::detail_ui::button;

fn choices(doc: &Doc, b: &Book) -> Vec<Source> {
    let mut list = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        list.push(Source::Plan(ix));
        if b.section.is_some() {
            list.push(Source::Section(ix))
        }
    }
    for i in 0..4 {
        list.push(Source::Elevation(i))
    }
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let level = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        for w in &level.items {
            if w.kind == Kind::Window {
                for i in 0..3 {
                    list.push(Source::Detail(w.id, i));
                }
            } else if w.kind == Kind::Wall && w.thick >= 0.165 {
                list.push(Source::Detail(w.id, if ix == 0 { 3 } else { 4 }));
            }
        }
    }
    // PLN-05: Zeichnungsarten der Fachmodule.
    for art in super::blattarten::BLATTARTEN {
        for a in (art.angebot)(doc, b) {
            list.push(Source::Fach(art.name.into(), a.objekt));
        }
    }
    list
}
impl Editor {
    fn select(&mut self, ix: usize, view: usize) {
        self.page = ix;
        self.active = view;
        self.first_point = None;
        self.addition = false;
        self.message.clear();
    }
    /// PLN-05: Blätter ableiten und veraltete nachführen.
    fn ableitung(&mut self, ui: &mut Ui, doc: &Doc, b: &Book, m: &Meta, epoche: u64) {
        if self.lagen.pruefen(epoche, doc, b, &self.draft) {
            ui.ctx().request_repaint();
        }
        let n = self.lagen.anzahl();
        if n > 0 {
            let t = match n {
                1 => m.t("1 Blatt ist veraltet", "1 tavola superata", "1 sheet out of date", "1 feuille périmée").to_owned(),
                _ => format!("{n} {}", m.t("Blätter sind veraltet", "tavole superate", "sheets out of date", "feuilles périmées")),
            };
            ui.label(bold(t, 13.).color(RED));
            if button(ui, 196., m.t("Alle nachführen", "Aggiorna tutte", "Update all", "Tout actualiser"), true)
                .on_hover_text(m.t(
                    "Hebt alle abgeleiteten Blätter auf den heutigen Modellstand.",
                    "Porta tutte le tavole derivate allo stato attuale del modello.",
                    "Brings all derived sheets to the current model state.",
                    "Met toutes les feuilles dérivées à l'état actuel du modèle.",
                ))
                .clicked()
            {
                self.wunsch = Some(Auftrag::Nachfuehren { blaetter: Vec::new() });
            }
        }
        ui.collapsing(m.t("Aus dem Modell ableiten", "Deriva dal modello", "Derive from model", "Dériver du modèle"), |ui| {
            if ui
                .button(m.t("Plansatz anlegen", "Crea serie di tavole", "Create drawing set", "Créer le jeu de plans"))
                .on_hover_text(m.t(
                    "Lageplan, Grundrisse, Schnitte und vier Ansichten. Vorhandene Blätter bleiben.",
                    "Planimetria, piante, sezioni e quattro prospetti. Le tavole esistenti restano.",
                    "Site plan, floor plans, sections and four elevations. Existing sheets remain.",
                    "Plan de situation, plans, coupes et quatre façades. Les feuilles existantes restent.",
                ))
                .clicked()
            {
                self.wunsch = Some(Auftrag::Ableiten { raum: None });
            }
            ComboBox::from_id_salt("paper-room")
                .width(186.)
                .selected_text(m.t("Wände abwickeln …", "Sviluppo pareti …", "Develop walls …", "Développer les murs …"))
                .show_ui(ui, |ui| {
                    for r in super::abwicklung::raeume(doc, b) {
                        let t = format!("{}  ·  {}", b.level_label(r.ix, m.lang, false), r.label);
                        if ui.selectable_label(false, t).clicked() {
                            self.wunsch = Some(Auftrag::Abwicklung { raum: r.key });
                        }
                    }
                });
            // PLN-16
            ComboBox::from_id_salt("paper-werkblatt")
                .width(186.)
                .selected_text(m.t("Werkblätter 1:20 …", "Schede 1:20 …", "Work sheets 1:20 …", "Fiches 1:20 …"))
                .show_ui(ui, |ui| {
                    for auswahl in crate::ausfuehrung::werkblatt::Auswahl::ALLE {
                        if ui.selectable_label(false, auswahl.titel(m)).clicked() {
                            self.wunsch = Some(Auftrag::Werkblaetter { auswahl, gegenstand: None });
                        }
                    }
                });
        });
    }
    fn sidebar(&mut self, ui: &mut Ui, doc: &Doc, b: &Book, epoche: u64) {
        ui.spacing_mut().item_spacing = vec2(6., 7.);
        let mut m = b.meta.clone();
        m.lang = self.draft.ui;
        super::sprache::settings(ui, &mut self.draft, &b.meta);
        if !self.draft.log.is_empty() {
            ui.collapsing(m.t("Ausgabeprotokoll","Registro uscite","Issue log","Historique"),|ui|{
                for e in self.draft.log.iter().rev(){
                    ui.label(bold(format!("{:02} · {}",e.number,e.date),12.));
                    if let Some(f)=&e.fassung{ui.label(txt(format!("{} {}",m.t("Geprüft von","Verificato da","Checked by","Vérifié par"),f.person)));}
                    ui.label(txt(if e.sheets.is_empty(){m.t("Nur Darstellung geändert","Solo grafica modificata","Presentation only","Présentation seule").into()}else{e.sheets.join(", ")}));
                    // PLN-11: Frühere Fassungen nur zum Lesen.
                    let neu=if e.fassung.is_some(){
                        ui.small_button(m.t("Fassung öffnen","Apri versione","Open version","Ouvrir la version")).clicked().then(||Geoeffnet::aus_projekt(&self.draft,e.number))
                    }else{
                        ui.small_button(m.t("Aus Paket öffnen …","Apri dal pacchetto …","Open from package …","Ouvrir depuis le dossier …")).clicked().then(||rfd::FileDialog::new().pick_folder()).flatten().map(|dir|Geoeffnet::aus_paket(e,&dir))
                    };
                    match neu{
                        Some(Ok(f))=>self.fassung=Some(Box::new(f)),
                        Some(Err(t))=>self.message=t,
                        None=>{}
                    }
                    if ui.small_button(m.t("Paket prüfen …","Verifica pacchetto …","Verify package …","Vérifier le dossier …")).on_hover_text(&e.manifest).clicked(){
                        if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                            self.message=match super::revision::check_dir(e,&dir){
                                Ok(())=>format!("Ausgabe {:02} · Manifest und vier Dateien geprüft. Alle SHA-256-Prüfsummen stimmen.",e.number),
                                Err(e)=>e
                            };
                        }
                    }
                    ui.separator();
                }
            });
        }
        ui.label(bold(m.t("Blätter", "Tavole", "Sheets", "Feuilles"), 15.));
        self.ableitung(ui, doc, b, &m, epoche);
        self.ausfuehrung_ui(ui, doc, b, &m); // PLN-18
        let mut switch = None;
        for (i, p) in self.draft.pages.iter().enumerate() {
            let mut zeile = RichText::new(format!("{}   {}", p.nr, p.name));
            if self.lagen.veraltet(i) {
                zeile = RichText::new(format!("{}   {}   ·   {}", p.nr, p.name, m.t("veraltet", "superata", "out of date", "périmée"))).color(RED);
            }
            if ui
                .selectable_label(i == self.page, zeile)
                .clicked()
            {
                switch = Some(i)
            }
        }
        if let Some(ix) = switch {
            self.select(ix, 0);
        }
        if self.draft.pages.len() < BLAETTER
            && ui
                .button(m.t("+ Blatt", "+ Tavola", "+ Sheet", "+ Feuille"))
                .clicked()
        {
            let nr = (1..)
                .map(|i| format!("A-{i:02}"))
                .find(|nr| !self.draft.pages.iter().any(|p| &p.nr == nr))
                .unwrap();
            let ix = self.draft.pages.len();
            self.draft.pages.push(Sheet {
                nr,
                name: m
                    .t(
                        "Neues Blatt",
                        "Nuova tavola",
                        "New sheet",
                        "Nouvelle feuille",
                    )
                    .into(),
                index: b.meta.revision.clone(),
                format: 1,
                ..Default::default()
            });
            self.select(ix, 0);
        }
        if self.draft.pages.len() > 1
            && ui
                .small_button(m.t(
                    "Blatt entfernen",
                    "Rimuovi tavola",
                    "Remove sheet",
                    "Retirer la feuille",
                ))
                .clicked()
        {
            self.draft.pages.remove(self.page);
            self.select(self.page.saturating_sub(1), 0);
        }
        ui.separator();
        if self.draft.pages[self.page].ausfuehrung.is_some() {
            // PLN-18: Papier und Lage der Zeichnungen gehören zusammen.
            ui.horizontal(|ui| {
                ui.label(txt(m.t("Papier", "Carta", "Paper", "Papier")));
                self.papier_ui(ui, &m);
            });
        }
        let p = &mut self.draft.pages[self.page];
        ui.label(txt(m.t(
            "Nummer      /      Index      /      Format",
            "Numero  /  Indice  /  Formato",
            "Number  /  Index  /  Size",
            "Numéro  /  Indice  /  Format",
        )));
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut p.nr)
                    .desired_width(67.)
                    .char_limit(16),
            );
            ui.add(
                TextEdit::singleline(&mut p.index)
                    .desired_width(40.)
                    .char_limit(12),
            );
            if p.ausfuehrung.is_none() {
                ComboBox::from_id_salt("paper-format")
                    .width(59.)
                    .selected_text(format!("A{}", 3 - p.format))
                    .show_ui(ui, |ui| {
                        for i in 0..3 {
                            ui.selectable_value(&mut p.format, i, format!("A{}", 3 - i));
                        }
                    });
            } else {
                ui.label(txt(p.formatname()));
            }
        });
        ui.add(
            TextEdit::singleline(&mut p.name)
                .desired_width(198.)
                .char_limit(64)
                .hint_text(m.t("Blattname", "Titolo", "Sheet name", "Nom de feuille")),
        );
        // PLN-05: Herkunft des Blatts.
        let herkunft = match p.stand {
            Some(nr) => format!("{} {nr:02}", m.t("Modellstand", "Stato modello", "Model state", "État du modèle")),
            None => m.t("Folgt laufend dem Modell", "Segue il modello", "Follows the model", "Suit le modèle").into(),
        };
        ui.label(txt(herkunft));
        let veraltet = self.lagen.veraltet(self.page);
        if (p.stand.is_none() || veraltet)
            && ui
                .small_button(if veraltet {
                    m.t("Blatt nachführen", "Aggiorna tavola", "Update sheet", "Actualiser la feuille")
                } else {
                    m.t("Modellstand festhalten", "Fissa stato modello", "Freeze model state", "Figer l'état du modèle")
                })
                .clicked()
        {
            self.wunsch = Some(Auftrag::Nachfuehren { blaetter: vec![p.nr.clone()] });
        }
        ui.separator();
        ui.label(bold(m.t("Ansichten", "Viste", "Views", "Vues"), 15.));
        for (i, v) in p.views.iter().enumerate() {
            if ui
                .selectable_label(
                    self.active == i,
                    format!("{:02}   {}", i + 1, v.source.label(&m, b)),
                )
                .clicked()
            {
                self.active = i;
                self.first_point = None;
                self.addition = false;
            }
        }
        if p.views.len() < 24 {
            ComboBox::from_id_salt("paper-add")
                .width(196.)
                .selected_text(m.t(
                    "+ Ansicht platzieren",
                    "+ Inserisci vista",
                    "+ Place view",
                    "+ Placer une vue",
                ))
                .show_ui(ui, |ui| {
                    for s in choices(doc, b) {
                        if ui.selectable_label(false, s.label(&m, b)).clicked() {
                            self.active = p.views.len();
                            let scale = s.startmassstab(doc, b);
                            // PLN-18: Ein leeres Blatt wird mit seinem ersten
                            // Ausführungsplan selbst einer.
                            if (p.views.is_empty() && s.ausfuehrung()) || p.ausfuehrung.is_some() {
                                p.ausfuehrung.get_or_insert_with(Default::default);
                                self.wunsch = Some(Auftrag::Blattformat { blatt: p.nr.clone(), format: None, laenger: 0 });
                            }
                            p.views.push(View::new(
                                s,
                                b,
                                18. + 5. * self.active as f32,
                                32. + 6. * self.active as f32,
                                scale,
                            ));
                            self.first_point = None;
                            self.addition = false;
                        }
                    }
                });
        }
        let Some(v) = p.views.get_mut(self.active) else {
            return;
        };
        ui.separator();
        ui.label(bold(v.source.label(&m, b), 13.).color(TEAL));
        ui.horizontal(|ui| {
            ui.label(txt("X"));
            ui.add(
                DragValue::new(&mut v.x)
                    .speed(0.5)
                    .range(-1000.0..=1000.0)
                    .suffix(" mm"),
            );
            ui.label(txt("Y"));
            ui.add(
                DragValue::new(&mut v.y)
                    .speed(0.5)
                    .range(-1000.0..=1000.0)
                    .suffix(" mm"),
            );
        });
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("paper-scale")
                .width(72.)
                .selected_text(format!("1:{}", v.scale))
                .show_ui(ui, |ui| {
                    for &scale in v.source.scales() {
                        ui.selectable_value(&mut v.scale, scale, format!("1:{scale}"));
                    }
                });
            ui.label(txt(m.t("Stift", "Penna", "Pen", "Plume")));
            ui.add(
                DragValue::new(&mut v.pen)
                    .speed(0.01)
                    .range(0.10..=1.)
                    .suffix(" mm"),
            );
        });
        // DET-05: Derselbe Anschluss auf sechs Blättern, 1:100 bis 1:1.
        let quelle = v.source.clone();
        if quelle.fensteranschluss()
            && ui
                .small_button(m.t(
                    "In sechs Maßstäben",
                    "In sei scale",
                    "At six scales",
                    "À six échelles",
                ))
                .on_hover_text(m.t(
                    "Legt sechs Blätter von 1:100 bis 1:1 an. Alle lesen dieselben Maße.",
                    "Crea sei tavole da 1:100 a 1:1 con le stesse misure.",
                    "Adds six sheets from 1:100 to 1:1 with the same dimensions.",
                    "Crée six feuilles de 1:100 à 1:1 avec les mêmes cotes.",
                ))
                .clicked()
        {
            match self.draft.detailreihe(doc, b, quelle) {
                Ok(ix) => self.select(ix, 0),
                Err(e) => self.message = e,
            }
            return;
        }
        if ui
            .small_button(m.t(
                "Ansicht entfernen",
                "Rimuovi vista",
                "Remove view",
                "Retirer la vue",
            ))
            .clicked()
        {
            p.views.remove(self.active);
            self.active = self.active.saturating_sub(1);
            self.first_point = None;
            self.addition = false;
            return;
        }
        ui.separator();
        ui.label(bold(
            m.t(
                "Lokale Ergänzung",
                "Nota locale",
                "Local annotation",
                "Note locale",
            ),
            14.,
        ));
        ui.add(
            TextEdit::singleline(&mut self.caption)
                .char_limit(80)
                .desired_width(195.)
                .hint_text(m.t(
                    "Beschriftung, optional",
                    "Testo facoltativo",
                    "Optional caption",
                    "Texte facultatif",
                )),
        );
        if ui
            .selectable_label(
                self.addition,
                m.t(
                    "Linie über zwei Punkte",
                    "Linea da due punti",
                    "Two-point line",
                    "Ligne par deux points",
                ),
            )
            .clicked()
        {
            self.addition = !self.addition;
            self.first_point = None;
        }
        let len = v.marks.len();
        if len > 0 {
            for n in &v.marks {
                ui.label(txt(format!(
                    "{}   ·   {}",
                    n.author,
                    if n.text.is_empty() { "—" } else { &n.text }
                )))
                .on_hover_text(&n.basis);
            }
            if ui
                .small_button(m.t(
                    "Letzte Ergänzung entfernen",
                    "Rimuovi ultima nota",
                    "Remove last annotation",
                    "Supprimer la dernière note",
                ))
                .clicked()
            {
                v.marks.pop();
            }
        }
    }

    /// PLN-11: Was die nächste Ausgabe ändert. Hier tragen Personen Kurztexte
    /// und den Namen der prüfenden Person ein.
    fn abgleich_ui(&mut self, ui: &mut Ui, doc: &Doc, b: &Book, m: &Meta, h: f32) {
        let Some(blaetter) = &self.abgleich else { return };
        ui.label(bold(m.t("Neue Ausgabe", "Nuova emissione", "New issue", "Nouvelle émission"), 17.).color(TEAL));
        ui.label(txt(m.t(
            "Verglichen mit der letzten Ausgabe. Ein neuer Index entsteht nur, wenn sich das Modell oder der Inhalt geändert hat.",
            "Confronto con l'ultima emissione. Un nuovo indice nasce solo se cambia il modello o il contenuto.",
            "Compared with the last issue. A new revision index only follows a change of model or content.",
            "Comparé à la dernière émission. Un nouvel indice suit seulement un changement du modèle ou du contenu.",
        )));
        ui.label(txt(format!("{} {}", m.t("Ausgabedatum aus den Projektangaben:", "Data di emissione dal progetto:", "Issue date from project data:", "Date d'émission du projet :"), b.meta.date)));
        let mut eingabe = None;
        let mut sprung = None; // PLN-18
        let datum = self.draft.dates.unwrap_or(b.meta.lang);
        ScrollArea::vertical().id_salt("paper-abgleich").max_height((h - 250.).max(120.)).show(ui, |ui| {
            for a in blaetter {
                let index = match (&a.vorher, a.neue_zeile()) {
                    (Some(alt), true) => format!("{alt} → {}", a.index),
                    _ => a.index.clone(),
                };
                ui.horizontal(|ui| {
                    ui.label(bold(format!("{}   {}", a.nr, a.name), 13.));
                    ui.label(bold(index, 13.).color(if a.neue_zeile() { TEAL } else { crate::app::SUB }));
                    ui.label(txt(match a.folge {
                        Folge::Erste => m.t("Erste Ausgabe", "Prima emissione", "First issue", "Première émission"),
                        Folge::Inhalt => m.t("Inhalt geändert", "Contenuto modificato", "Content changed", "Contenu modifié"),
                        Folge::Index => m.t("Index von Hand geändert", "Indice modificato a mano", "Index changed by hand", "Indice modifié à la main"),
                        Folge::Darstellung => m.t("Nur Darstellung geändert, Index bleibt", "Solo grafica modificata, indice invariato", "Presentation only, index stays", "Présentation seule, indice inchangé"),
                        Folge::Gleich => m.t("Unverändert", "Invariato", "Unchanged", "Inchangé"),
                    }));
                });
                for t in &a.was {
                    ui.label(txt(t));
                }
                if let Some(x) = super::punkte::vor_der_ausgabe(ui, m, a, &mut self.frei, datum) {
                    sprung = Some((a.nr.clone(), x));
                }
                if a.grob && a.folge == Folge::Inhalt {
                    ui.label(txt(m.t(
                        "Die letzte Ausgabe stammt aus einer früheren Programmversion. Markiert wird die ganze Ansicht.",
                        "L'ultima emissione proviene da una versione precedente. Viene marcata l'intera vista.",
                        "The last issue comes from an earlier program version. The whole view is marked.",
                        "La dernière émission vient d'une version antérieure. Toute la vue est marquée.",
                    )));
                }
                if a.neue_zeile() {
                    let da = self.draft.pages.iter().find(|p| p.nr == a.nr);
                    let mut text = da.map(|p| p.aenderung.clone()).unwrap_or_default();
                    let feld = TextEdit::singleline(&mut text)
                        .id_salt(("paper-kurztext", &a.nr))
                        .char_limit(KURZTEXT)
                        .desired_width(420.)
                        .hint_text(a.vorschlag.as_str());
                    if ui.add(feld).on_hover_text(m.t("Kurztext im Plankopf", "Testo breve nel cartiglio", "Short text in the title block", "Texte court du cartouche")).changed() {
                        eingabe = Some((a.nr.clone(), text));
                    }
                }
                ui.add_space(6.);
            }
        });
        if let Some((nr, x)) = sprung {
            if let Some(ix) = self.draft.pages.iter().position(|p| p.nr == nr) {
                self.abgleich = None;
                self.select(ix, x.ansicht.unwrap_or(0));
                self.punkt = Some((ix, x));
                return;
            }
        }
        if let Some((nr, text)) = eingabe {
            if let Err(e) = self.draft.aenderung_setzen(&nr, &text) {
                self.message = e;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(txt(m.t("Geprüft von", "Verificato da", "Checked by", "Vérifié par")));
            ui.add(
                TextEdit::singleline(&mut self.person)
                    .char_limit(80)
                    .desired_width(230.)
                    .hint_text(m.t("Vor- und Nachname", "Nome e cognome", "First and last name", "Prénom et nom")),
            );
        });
        if !self.message.is_empty() {
            ui.label(RichText::new(&self.message).size(12.).color(RED));
        }
        ui.horizontal(|ui| {
            if ui.button(m.t("Zurück", "Indietro", "Back", "Retour")).clicked() {
                self.abgleich = None;
                self.message.clear();
            } else if button(ui, 190., m.t("Ausgabe prüfen …", "Verifica emissione …", "Review issue …", "Vérifier l'émission …"), true).clicked() {
                match Freigabe::neu(&self.person).and_then(|f| super::revision::prepare_mit(doc, b, &self.draft, &f, &self.frei)) {
                    Ok(neu) => {
                        self.review = Some(neu);
                        self.message.clear();
                    }
                    Err(e) => self.message = e,
                }
            }
        });
    }
    /// PLN-11: Eine ausgegebene Fassung ansehen. Hier lässt sich nichts ändern.
    fn fassung_ui(&mut self, ui: &mut Ui, m: &Meta, stem: &str, w: f32, h: f32) {
        let Some(f) = &mut self.fassung else { return };
        ui.label(bold(&f.titel, 17.).color(TEAL));
        ui.label(txt(format!("{}   ·   {}", f.hinweis, m.t("Nur zum Lesen", "Sola lettura", "Read only", "Lecture seule"))));
        let (body, _) = ui.allocate_exact_size(vec2(w, (h - 150.).max(120.)), Sense::hover());
        let left = Rect::from_min_max(body.min, pos2(body.left() + 226., body.bottom()));
        let right = Rect::from_min_max(pos2(left.right() + 6., body.top()), body.max);
        let mut l = ui.new_child(UiBuilder::new().max_rect(left).id_salt("fassungsleiste"));
        ScrollArea::vertical().id_salt("fassungsblaetter").show(&mut l, |ui| {
            for (i, p) in f.sheets.pages.iter().enumerate() {
                let t = format!("{}   {}   ·   {}", p.nr, p.name, p.index);
                if ui.selectable_label(i == f.seite, t).clicked() {
                    f.seite = i;
                }
            }
        });
        let fehler = match f.blatt(f.seite) {
            Ok(l) => {
                blatt_malen(ui, right, l.page, None);
                None
            }
            Err(e) => Some(e),
        };
        ui.separator();
        let mut zurueck = false;
        ui.horizontal(|ui| {
            zurueck = ui.button(m.t("Zurück", "Indietro", "Back", "Retour")).clicked();
            if button(ui, 150., m.t("Als PDF sichern …", "Salva PDF …", "Save as PDF …", "Enregistrer en PDF …"), false).clicked() {
                match f.pdf() {
                    Err(e) => self.message = e,
                    Ok(bytes) => {
                        if let Some(path) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(format!("{stem}-Fassung.pdf")).save_file() {
                            self.message = match crate::dateien::publish(&path, &bytes, |_| Ok(())) {
                                Ok(_) => "Fassung als PDF gespeichert.".into(),
                                Err(e) => e,
                            };
                        }
                    }
                }
            }
            let t = fehler.as_ref().unwrap_or(&self.message);
            ui.add(Label::new(txt(t)).truncate()).on_hover_text(t);
        });
        if zurueck {
            self.fassung = None;
            self.message.clear();
        }
    }

    fn preview(&mut self, ui: &mut Ui, area: Rect, doc: &Doc, b: &Book) {
        let layout = match layout::compose(doc, b, &self.draft, self.page) {
            Ok(l) => l,
            Err(e) => {
                ui.painter_at(area).rect_filled(area, 6, GRUND);
                self.message = e;
                return;
            }
        };
        // PLN-18: Offene Punkte stehen unter dem Blatt.
        let mut area = area;
        if let Some(status) = &layout.status {
            let oben = area.bottom() - Self::punktehoehe(&layout.offen, area.height());
            let unten = Rect::from_min_max(pos2(area.left(), oben), area.max);
            area.max.y = oben - 6.;
            let mut m = b.meta.clone();
            m.lang = self.draft.ui;
            let datum = self.draft.dates.unwrap_or(b.meta.lang);
            self.punkte_ui(ui, unten, &m, status, &layout.offen, datum);
        }
        let pen = ui.painter_at(area);
        let (paper, k) = blatt_malen(ui, area, layout.page, self.ausschnitt);
        let at = |q: Pos2| paper.min + q.to_vec2() * k;
        let pos = |q: Pos2| ((q - paper.min) / k).to_pos2();
        let mut jump = None;
        for (i, w) in layout.windows.iter().enumerate() {
            let r = Rect::from_min_max(at(w.rect.min), at(w.rect.max)).intersect(paper);
            if !r.is_positive() {
                continue;
            }
            let hit = ui
                .interact(
                    r,
                    ui.id().with(("paper-select", self.page, i)),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(if self.addition {
                    CursorIcon::Crosshair
                } else {
                    CursorIcon::Grab
                });
            if hit.hovered() || i == self.active {
                pen.rect_stroke(
                    r,
                    3,
                    Stroke::new(if i == self.active { 1.4_f32 } else { 0.7 }, TEAL),
                    StrokeKind::Inside,
                );
            }
            if hit.drag_started() && !self.addition {
                self.active = i;
                self.anchor = Some(pos2(
                    self.draft.pages[self.page].views[i].x,
                    self.draft.pages[self.page].views[i].y,
                ));
            }
            if hit.dragged() && !self.addition {
                if let Some(from) = self.anchor {
                    let v = &mut self.draft.pages[self.page].views[i];
                    let delta = ui.input(|s| {
                        s.pointer
                            .interact_pos()
                            .zip(s.pointer.press_origin())
                            .map_or(Vec2::ZERO, |(to, a)| to - a)
                    }) / k;
                    v.x =
                        (from.x + delta.x).clamp(0., (paper.width() / k - w.rect.width()).max(0.));
                    v.y = (from.y + delta.y)
                        .clamp(0., (paper.height() / k - w.rect.height()).max(0.));
                }
            }
            if let Some(p) = hit.interact_pointer_pos().filter(|_| hit.clicked()) {
                self.active = i;
                if self.addition {
                    let v = &mut self.draft.pages[self.page].views[i];
                    if !w.inside.contains(pos(p)) {
                        self.message = "Beide Punkte innerhalb der Ansicht wählen.".into();
                    } else if let Some(a) = self.first_point.take() {
                        let local = |q: Pos2| {
                            let a = (q - w.inside.min) * v.scale as f32;
                            [a.x, a.y]
                        };
                        if a.distance(pos(p)) > 0.1 && v.marks.len() < 128 {
                            v.marks.push(Addition {
                                a: local(a),
                                b: local(pos(p)),
                                text: self.caption.trim().into(),
                                author: b.meta.author.clone(),
                                basis: w.hash.clone(),
                            });
                            self.caption.clear();
                            self.addition = false;
                        }
                    } else {
                        self.first_point = Some(pos(p));
                    }
                } else if let Some(target) = w
                    .pins
                    .iter()
                    .find(|q| at(q.ort).distance(p) < (4. * k).max(8.))
                    .map(|q| &q.ziel)
                {
                    jump = layout::linked(&self.draft, target);
                    if jump.is_none() {
                        self.message = format!(
                            "{} ist noch auf keinem Blatt platziert.",
                            target.label(&b.meta, b)
                        );
                    }
                }
            }
            if i == self.active && self.addition {
                if let Some(a) = self.first_point {
                    pen.circle_filled(at(a), 3., TEAL);
                    if let Some(p) = hit.hover_pos() {
                        pen.line_segment([at(a), p], Stroke::new(1.5_f32, TEAL));
                    }
                }
            }
            if i == self.active {
                let view = &mut self.draft.pages[self.page].views[i];
                if view.marks.iter().any(|n| n.basis != w.hash) {
                    let review =
                        Rect::from_min_size(area.left_bottom() + vec2(10., -38.), vec2(255., 28.));
                    if ui
                        .put(review, Button::new("Geänderte Ergänzungen bestätigen"))
                        .clicked()
                    {
                        for n in &mut view.marks {
                            n.basis = w.hash.clone();
                        }
                    }
                }
            }
        }
        let rahmen: Vec<Rect> = layout.windows.iter().map(|w| w.rect).collect();
        self.punkt_malen(&pen, paper, k, &rahmen, &layout.offen); // PLN-18
        if let Some((ix, i)) = jump {
            self.select(ix, i);
        }
        if let Some(error) = layout.errors.first() {
            pen.rect_filled(
                Rect::from_min_size(area.min, vec2(area.width(), 27.)),
                3,
                Color32::from_rgb(255, 235, 229),
            );
            pen.text(
                area.min + vec2(9., 13.5),
                Align2::LEFT_CENTER,
                error,
                FontId::proportional(12.),
                RED,
            );
        }
    }
}
const GRUND: Color32 = Color32::from_rgb(225, 233, 238);
/// Zeichnet ein Blatt in die Fläche und liefert Lage und Maßstab.
fn blatt_malen(ui: &Ui, area: Rect, page: Page, ausschnitt: Option<Rect>) -> (Rect, f32) {
    let pen = ui.painter_at(area);
    pen.rect_filled(area, 6, GRUND);
    let teil = ausschnitt.unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(page.w, page.h)));
    let k = ((area.width() - 24.) / teil.width())
        .min((area.height() - 24.) / teil.height())
        .max(0.01);
    let paper = Rect::from_min_size(area.center() - teil.center().to_vec2() * k, vec2(page.w, page.h) * k);
    pen.rect_filled(
        paper.translate(vec2(1.7, 2.1)),
        0,
        Color32::from_black_alpha(28),
    );
    let _ = crate::planblatt::paint_page(&pen, paper, page);
    (paper, k)
}
impl Editor {
    pub(crate) fn review_prepared(&self) -> bool {
        self.review.is_some()
    }
    pub(crate) fn finish_review(&mut self, message: String) {
        self.review = None;
        self.message = message;
    }
}
impl Plan {
    pub(crate) fn write_reviewed_sheets(
        &mut self,
        dir: &std::path::Path,
    ) -> Result<String, String> {
        let draft = self.sheets.draft.clone();
        let package = self
            .sheets
            .review
            .take()
            .ok_or("Bitte den Ausgabestand erneut vorbereiten.")?;
        let msg = package.save(self, &draft, dir)?;
        self.sheets.start = self.book.sheets.clone();
        self.sheets.draft = self.sheets.start.clone();
        self.sheets.vorlage = self.sheets.start.clone();
        self.sheets.abgleich = None;
        self.sheets.person.clear(); // Jede Ausgabe wird neu geprüft.
        self.sheets.frei.clear();
        Ok(msg)
    }
    pub fn sheets_ui(&mut self, c: &Context) {
        if !self.sheets.open {
            return;
        }
        let mut e = std::mem::take(&mut self.sheets);
        let mut close = false;
        let mut commit = false;
        let mut release = None;
        let mut m = self.book.meta.clone();
        m.lang = e.draft.ui;
        let mut keep = true;
        let Vec2 { x: w, y: h } = crate::bereich::innen(c, eframe::egui::Id::new("planbuch"), vec2(676., 470.));
        let r=crate::bereich::show(c, eframe::egui::Id::new("planbuch"),|ui|{
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, m.t("Planbuch","Tavole","Drawing set","Carnet")));
                ui.add_sized(vec2((w-526.).max(122.),25.),Label::new(txt(format!("{}   ·   {}   /   {}",self.book.meta.project,e.page+1,e.draft.pages.len()))).truncate());
                ui.with_layout(egui_layout(),|ui|{
                    if e.review.is_some()||e.abgleich.is_some()||e.fassung.is_some(){return}
                    if button(ui,167.,m.t("Ausgabestand …","Nuova emissione …","Issue package …","Émission …"),false).clicked(){
                        match super::revision::abgleichen(&self.doc,&self.book,&e.draft){
                            Ok(a)=>{e.abgleich=Some(a);e.frei.clear();e.message.clear();}
                            Err(err)=>e.message=err,
                        }
                    }
                    if button(ui,136.,m.t("Planbuch als PDF","Tavole PDF","PDF drawing set","Carnet PDF"),false).clicked(){
                        let pdf=if e.draft==self.book.sheets{super::pdf(&self.doc,&self.book)}else{layout::pdf(&self.doc,&self.book,&e.draft)};
                        match pdf {
                            Err(err)=>e.message=err,
                            Ok(bytes)=>{
                                if let Some(path)=rfd::FileDialog::new().add_filter("PDF",&["pdf"]).set_file_name(format!("{}-Planbuch.pdf",self.book.meta.stem())).save_file(){
                                    e.message=match crate::dateien::publish(&path,&bytes,|_|Ok(())){Ok(_)=>"Planbuch als PDF gespeichert.".into(),Err(e)=>e};
                                }
                            }
                        }
                    }
                });
            });
            ui.separator();
            let mut zurueck=false;
            if let Some(review)=e.review.as_ref(){
                ui.label(bold(&review.title,17.).color(TEAL));
                if !self.book.media.is_empty(){ui.label(txt(m.t("Die Originalbelege werden vor der Freigabe erneut geprüft. Im Paket stehen nur Verweise.","I file originali saranno verificati. Il pacchetto contiene solo riferimenti.","Originals will be checked before approval. Only references are included.","Les originaux seront vérifiés. Le dossier contient uniquement les références.")));}
                ui.label(txt(m.t("Neuer Ordner mit Planbuch, Projektkopie, Änderungen, Schriftlizenz und Manifest. Frühere Pakete bleiben bestehen.","Nuova cartella con tavole, progetto, modifiche, licenza e manifesto.","New folder with drawings, model, changes, font licence and manifest.","Nouveau dossier avec carnet, modèle, changements, licence et manifeste.")));
                ScrollArea::vertical().id_salt("paper-notes").max_height(h-198.).show(ui,|ui|{
                    for row in &review.notes{ui.label(row);}
                });
                ui.separator();
                ui.horizontal(|ui|{
                    if ui.button(m.t("Zurück","Indietro","Back","Retour")).clicked(){zurueck=true;}
                    if button(ui,248.,m.t("Freigeben und Ordner wählen …","Conferma e scegli cartella …","Approve and choose folder …","Valider et choisir un dossier …"),true).clicked(){
                        release=rfd::FileDialog::new().pick_folder();
                    }
                });
                if zurueck{e.review=None;}
                return
            }
            if e.fassung.is_some(){e.fassung_ui(ui,&m,&self.book.meta.stem(),w,h);return}
            if e.abgleich.is_some(){e.abgleich_ui(ui,&self.doc,&self.book,&m,h);return}
            let (body,_)=ui.allocate_exact_size(vec2(w,h-93.),Sense::hover());
            let left=Rect::from_min_max(body.min,pos2(body.left()+226.,body.bottom()));
            let right=Rect::from_min_max(pos2(left.right()+6.,body.top()),body.max);
            let mut l=ui.new_child(UiBuilder::new().max_rect(left).id_salt("buchleiste"));
            ScrollArea::vertical().id_salt("buchsteuerung").show(&mut l,|ui|{ui.set_width(209.);e.sidebar(ui,&self.doc,&self.book,self.revision.epoch());});
            e.preview(ui,right,&self.doc,&self.book);
            ui.separator();
            ui.horizontal(|ui|{
                if button(ui,108.,m.t("Schließen","Chiudi","Close","Fermer"),false).clicked(){close=true;}
                if e.discard{
                    if ui.button(m.t("Verwerfen","Scarta","Discard","Annuler")).clicked(){keep=false}
                    if ui.button(m.t("Weiterarbeiten","Continua","Continue","Continuer")).clicked(){e.discard=false;}
                }else{
                    let t=if e.message.is_empty(){m.t("Ansicht ziehen oder Maß eingeben. Verknüpfte Kreise öffnen das Zielblatt.","Trascina la vista o inserisci la quota. Un cerchio collegato apre la tavola.","Drag a view or enter a dimension. Linked circles open the target sheet.","Déplacer la vue ou saisir une cote. Les cercles liés ouvrent la feuille.")}else{&e.message};
                    ui.add_sized(vec2((w-344.).max(60.),27.),Label::new(txt(t)).truncate()).on_hover_text(t);
                }
                ui.with_layout(egui_layout(),|ui|{if button(ui,174.,m.t("Blätter übernehmen","Applica tavole","Apply sheets","Appliquer les feuilles"),true).clicked(){commit=true;}});
            });
        });
        // PLN-18: Ein offener Punkt führt zu seinem Bauteil im Grundriss.
        if let Some(ziel) = e.zeigen.take() {
            if e.pending() {
                e.message = "Bitte zuerst die Blätter übernehmen. Danach führt der Punkt ins Modell.".into();
            } else {
                match self.befund_zeigen(&ziel) {
                    Ok(()) => return,
                    Err(t) => e.message = t,
                }
            }
        }
        // PLN-13: Projektwahl für alle Ausführungspläne.
        if let Some(a) = e.vorgaben.take() {
            e.message = match a.ausfuehren(self) {
                Ok(t) | Err(t) => t,
            };
        }
        if let Some(a) = e.wunsch.take() {
            e.message = match e.auftrag(self, &a) {
                Ok(t) | Err(t) => t,
            };
        }
        if let Some(dir) = release {
            self.sheets = e;
            match self.checked_release(c, crate::aufnahme::dialog::ReleaseAction::Sheets(dir)) {
                Ok(Some(msg)) | Err(msg) => self.sheets.finish_review(msg),
                Ok(None) => (),
            }
            return;
        } else if commit {
            let result = (|| {
                if self.book.sheets != e.start {
                    return Err("Das Planbuch hat sich zwischenzeitlich geändert.".into());
                }
                e.draft.kopf.ordnen(); // PLN-18
                e.draft.validate()?;
                if e.draft != e.start {
                    let mut b = self.book.clone();
                    b.sheets = e.draft.clone();
                    self.try_commit_all(self.doc.clone(), b, false)?;
                }
                Ok::<_, String>(())
            })();
            match result {
                Ok(()) => keep = false,
                Err(err) => e.message = err,
            }
        } else if close || r.should_close() {
            if e.fassung.take().is_some() || e.review.take().is_some() || e.abgleich.take().is_some() {
                e.discard = false;
            } else if e.pending() {
                e.discard = true
            } else {
                keep = false
            }
        }
        if keep {
            self.sheets = e
        }
    }
}
fn egui_layout() -> eframe::egui::Layout {
    eframe::egui::Layout::right_to_left(Align::Center)
}
