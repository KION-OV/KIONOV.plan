use super::*;

fn geraet(
    ui: &mut Ui,
    typ: &str,
    wert: &mut Option<Geraet>,
    punkte: &BTreeMap<Id, Node>,
    q: &Analysis,
) {
    let auswahl = wert.as_ref().map_or_else(
        || format!("{typ} wählen"),
        |g| format!("{typ} {} · {}", g.id, g.name),
    );
    ComboBox::from_id_salt(typ)
        .selected_text(auswahl)
        .show_ui(ui, |ui| {
            ui.selectable_value(wert, None, "Zuordnung lösen");
            for n in punkte.values() {
                if let Some(g) = Geraet::lesen(n, q) {
                    ui.selectable_value(
                        wert,
                        Some(g),
                        format!("{} · {} · {}", n.id, n.name, q.rooms[&n.id]),
                    );
                }
            }
        });
}

fn feld(ui: &mut Ui, t: &str, wert: &mut String, w: f32) {
    ui.label(t);
    ui.add(TextEdit::singleline(wert).desired_width(w).char_limit(64));
}

impl Network {
    pub(in crate::netze) fn betrieb_ui(&mut self, ui: &mut Ui, h: f32, q: &Analysis, b: &Book) {
        ScrollArea::vertical().id_salt("anlagen").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.label("Quelle für Lasten, Rohrdaten und Regelung");
                ui.add(TextEdit::singleline(&mut self.betrieb.quelle).desired_width(300.).char_limit(128));
            });
            ui.separator();
            ui.strong("Heizung");
            ui.small("Vor- und Rücklauf im Grundriss zeichnen. An den Anschlüssen die Sollmenge in l/h und den Faktor eintragen. Das Zeitprofil beschreibt die Wärmeanforderung je Verbraucher.");
            let mut gruppen=self.points.values().filter(|n|n.s==Heat).map(|n|n.group).collect::<BTreeSet<_>>();
            gruppen.extend(self.betrieb.erzeuger.keys());
            for nr in gruppen {
                ui.push_id(("erzeuger",nr),|ui|{
                    if !self.betrieb.erzeuger.contains_key(&nr) {
                        if ui.button(format!("Strang {nr} · Erzeuger ergänzen")).clicked(){
                            self.betrieb.erzeuger.insert(nr,Erzeuger::default());
                        }
                        return;
                    }
                    ui.collapsing(format!("Strang {nr} · Erzeuger und Abgleich"),|ui|{
                        let e=self.betrieb.erzeuger.get_mut(&nr).unwrap();
                        ui.horizontal_wrapped(|ui|{
                            ui.label("Leistungsgrenze");
                            ui.add(DragValue::new(&mut e.kw).speed(0.1).range(0.0..=1e9).suffix(" kW"));
                            ui.label("Zeitschritt");
                            ui.add(DragValue::new(&mut e.minuten).suffix(" min"));
                        });
                        ui.small("Optionale Pumpenkennlinie für Wasser mit 1000 kg/m³. Bei fester Drehzahl mindestens zwei Punkte als l/h:Pa durch Leerzeichen trennen. Die Prüfung gilt für die Sollmenge. Je Ventil den kleinsten und größten einstellbaren Kv in m³/h angeben.");
                        ui.add(TextEdit::singleline(&mut e.pumpe).desired_width(360.).char_limit(4096).hint_text("Pumpenpunkte in l/h:Pa"));
                        ui.small("Je Intervall ein Wert in kW, getrennt durch Leerzeichen. Alle Reihen beginnen gleichzeitig.");
                        let mut aktiv=BTreeSet::new();
                        for n in self.points.values().filter(|n|n.group==nr && n.s==Heat && n.role==End){
                            aktiv.insert(n.id);
                            ui.horizontal_wrapped(|ui|{
                                ui.label(format!("Vorlauf {} · {}",n.id,n.name));
                                let Some(paar)=e.paare.get_mut(&n.id) else {
                                    if ui.button("Lastgang eintragen").clicked(){e.paare.insert(n.id,Paar::default());}
                                    return;
                                };
                                ComboBox::from_id_salt(("rueck",n.id)).selected_text(if paar.ruecklauf==0{"Rücklauf wählen".into()}else{format!("Rücklauf {}",paar.ruecklauf)}).show_ui(ui,|ui|{
                                    for r in self.points.values().filter(|r|r.s==Return && r.group==nr && r.role==End && r.ix==n.ix){
                                        ui.selectable_value(&mut paar.ruecklauf,r.id,format!("{} · {}",r.id,r.name));
                                    }
                                });
                                ui.add(TextEdit::singleline(&mut paar.ventil).desired_width(140.).char_limit(96).hint_text("Kv min max"));
                                ui.add(TextEdit::singleline(&mut paar.gang).desired_width(250.).hint_text("Lastgang in kW"));
                            });
                        }
                        ui.small("Rohrwiderstand je Meter in Pa/(m³/h)²/m einschließlich anteiliger Formstücke. Δp = Länge × Widerstand × Volumenstrom².");
                        let mut leitungen=BTreeSet::new();
                        for l in self.links.values().filter(|l|self.points.get(&l.a).is_some_and(|n|n.group==nr && matches!(n.s,Heat|Return))){
                            leitungen.insert(l.id);
                            ui.horizontal(|ui|{
                                ui.label(format!("{} · Strecke {} · {} → {}",self.points[&l.a].s.title(),l.id,l.a,l.b));
                                if let Some(v)=e.rohr.get_mut(&l.id){ui.add(DragValue::new(v).speed(0.1));}
                                else if ui.button("Widerstand eintragen").clicked(){e.rohr.insert(l.id,0.);}
                            });
                        }
                        if (e.paare.keys().any(|id|!aktiv.contains(id)) || e.rohr.keys().any(|id|!leitungen.contains(id))) && ui.button("Eingaben zu entfernten Netzteilen löschen").clicked(){
                            e.paare.retain(|id,_|aktiv.contains(id));
                            e.rohr.retain(|id,_|leitungen.contains(id));
                        }
                        if ui.button("Erzeuger mit Lastgängen und Widerständen entfernen").clicked(){self.betrieb.erzeuger.remove(&nr);}
                    });
                });
            }
            ui.separator();
            ui.strong("Gebäudeautomation");
            ui.small("Manuelle Schaltprobe ohne Geräteansteuerung. Nur Netzpunkte mit eindeutigem Raum sind wählbar. Bei Gleichheit bleibt der Aktor aus.");
            let mut entfernen=None;
            for (i,r) in self.betrieb.regeln.iter_mut().enumerate(){
                ui.push_id(("regel",i),|ui|{
                    ui.horizontal_wrapped(|ui|{
                        feld(ui,"Regelzone",&mut r.zone,100.);
                        geraet(ui,"Sensor",&mut r.sensor,&self.points,q);
                        geraet(ui,"Aktor",&mut r.aktor,&self.points,q);
                        if ui.button("Regel entfernen").clicked(){entfernen=Some(i);}
                    });
                    ui.horizontal_wrapped(|ui|{
                        feld(ui,"Messgröße",&mut r.groesse,110.);
                        feld(ui,"Einheit",&mut r.einheit,55.);
                        feld(ui,"Ist",&mut r.ist,65.);
                        ui.selectable_value(&mut r.oberhalb,false,"Ein unter");
                        ui.selectable_value(&mut r.oberhalb,true,"Ein über");
                        feld(ui,"Soll",&mut r.soll,65.);
                    });
                    if let Some(alt)=&r.vorher {
                        ui.small(format!("Bisher · {} · S{} {} ({}) · A{} {} ({}) · {} in {} · {}",
                            alt.zone,alt.sensor.id,alt.sensor.name,alt.sensor.raum,alt.aktor.id,alt.aktor.name,alt.aktor.raum,
                            alt.groesse,alt.einheit,r.vergleich().unwrap_or_default()));
                    }
                    if r.vorher.is_none() {
                        if let Some(stand)=r.zuordnung() {
                            if ui.button("Zuordnung für Gerätevergleich merken").clicked(){r.vorher=Some(stand);}
                        }
                    } else if ui.button("Vergleichsstand entfernen").clicked() {r.vorher=None;}
                });
            }
            if let Some(i)=entfernen{self.betrieb.regeln.remove(i);}
            if ui.button("Schaltregel ergänzen").clicked(){self.betrieb.regeln.push(Regel::default());}
            if !self.betrieb.leer(){
                ui.separator();
                let stand=self.betriebsstand(q,b);
                ui.strong(format!("Entwurfsrechnung · Stand {stand}"));
                let id = ui.make_persistent_id("anlagenvorschau");
                type Vorschau = (String, std::sync::Arc<Vec<String>>);
                let cache = ui.data_mut(|d| d.get_temp::<Vorschau>(id));
                let zeilen = match cache {
                    Some((key,zeilen)) if key == stand => zeilen,
                    _ => {
                        let zeilen = std::sync::Arc::new(self.auswertung(q,b,24,|_,_,_| {}));
                        ui.data_mut(|d| d.insert_temp(id,(stand,zeilen.clone())));
                        zeilen
                    }
                };
                for zeile in zeilen.iter().take(100){
                    if zeile.starts_with("Offen") || zeile.starts_with("Konflikt"){ui.colored_label(RED,zeile);}
                    else {ui.label(zeile);}
                }
                ui.small("Vorschau mit bis zu 24 Schritten und 100 Zeilen. „Schema und Listen sichern“ schreibt alle Schritte in Lastgang.csv, die Zweige in Abgleich.csv und die Schaltregeln in Datenpunkte.csv.");
            }
        });
    }
}
