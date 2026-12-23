# GPU-01 · Gemeinsame 3D-Ansicht

## Bedienung

Öffne in PLAN ein Gebäude und wähle **Datei → Fachmodell in 3D**. Der Arbeitsplatz zeigt dieselbe Geometrie, die für die PLAN-Ansicht in den anderen KIONOV-Programmen bestimmt ist. Eine gespeicherte Revision trägt die Nummer des Dateistands. Sobald der Inhalt davon abweicht, bezeichnet die Leiste den **aktuellen Entwurf**. Zum Vergleichen desselben Standes in anderen Programmen dort die passende gespeicherte Datei öffnen.

Drehen mit der linken Maustaste, verschieben mit der rechten oder mittleren und zoomen mit dem Mausrad. Der Doppelklick passt das Modell ein. Oben stehen Geschossfilter, Ebenen, Ansicht, Schnitt und Messung zur Verfügung. Wähle eine Wand oder ein Fenster und nutze **Im Grundriss zeigen**. PLAN prüft die Geschosszuordnung und den Schlüssel des Bauteils vor der Auswahl. **Zurück zu PLAN** oder **Esc** verlässt die Ansicht. Hüllflächen ohne Grundrisseintrag bleiben im Gebäudemodell.

## Einbindung

Der normale CAD-Arbeitsplatz verwendet die [Bibliothek](../../module/ansicht3d/README.md) für Kamera, Koordinaten, Rasterung sowie Teile der GPU-Initialisierung, Puffer und Objektkennung. Konstruktion, CAD-Konturen, Schatten, Instanzen, Detailstufen, spezielle Zeichenprogramme und die Bearbeitung bleiben in PLAN. Der [Versionsnachweis](../../module/ansicht3d.json) hält den zugrunde liegenden Commit und die Merkmale `gpu` und `plan` fest. Änderungen an der Bibliothek erfolgen in [KION-OV/ansicht3d](https://github.com/KION-OV/ansicht3d).

Das Fachmodell stammt aus `BuildingModel::index` und `Image::from_model`. Die Revisionsnummer wird nur übernommen, wenn der Inhalt der geladenen Sitzung entspricht. Andernfalls identifiziert der aktuelle Inhaltswert den Entwurf. Die Ansicht übergibt die Objektzeilen, die Gebäudedaten und die Herkunft gemeinsam an `plan::Grundlage`. Der CAD-Ursprung liegt in der Planebene. Die Umrechnung nach rechtsorientierten Weltkoordinaten in Metern mit Z nach oben erfolgt bei der Übergabe einmal.

Die Fachansicht zeigt die für die Übergabe unterstützten Formen. Bei fehlender eindeutiger Geometrie, beispielsweise an einer gewendelten Treppe, gibt es einen Hinweis. Für die vollständige Bearbeitung und Möbeldetails dient weiterhin die CAD-Ansicht. Eine Übereinstimmung der Modellprüfwerte bestätigt ausschließlich den gemeinsamen Anzeigeumfang.

## Übernahme von 0.2.6

Am 23. Dezember 2026 wurde die eingebettete Bibliothek mit deren Übernahmewerkzeug von 0.2.1 (`4c57991`) auf 0.2.6 (`342db47`) gehoben. Die Prüfsummen aller Paketdateien stimmen mit dem Commit überein. Weitere Abhängigkeiten kamen nicht hinzu, und die Versionen von egui, eframe und wgpu sind unverändert.

Der Quellvergleich zeigt keine entfernte oder geänderte öffentliche Signatur. Die von PLAN verwendeten Strukturen `Uniform`, `Visual` und `Config`, die Kamera, die CPU-Leinwand und die Übergabe über `plan::Grundlage` haben dieselben Felder. Der CAD-Arbeitsplatz zeichnet weiter mit seinem eigenen Shader `plan.wgsl`, dessen Kamerablock zum unveränderten `Uniform` passt. Im Shader der Bibliothek kamen nur Kommentare hinzu. Der Code in PLAN musste deshalb nicht angepasst werden.

Eine Änderung wirkt sich im Fachmodell aus. Liegt eine Ecke genau auf der Schnittebene, entsteht beim CPU-Bild kein doppelter Eckpunkt mehr. Die neue Darstellung gebogener Bewehrung (`staebe`) verwendet PLAN noch nicht. Übersetzung und Tests mit der neuen Fassung stehen aus.

## Reproduzierbare Prüfung

Im Verzeichnis `Plan-Rust` die Abhängigkeiten aus `Cargo.lock` verwenden. Für die Bildprüfung jeweils eine neue PNG-Datei angeben. Der Eingabestand muss synthetisch und zur Prüfung freigegeben sein.

~~~powershell
cargo test --workspace --locked --offline --release
cargo run --locked --offline --bin kionov-plan -- --plan-3d --check Referenzhaus.kplan
cargo run --locked --offline --bin kionov-plan -- --plan-3d --capture Ansicht-GPU.png --size 1440x900 Referenzhaus.kplan
cargo run --locked --offline --bin kionov-plan -- --plan-3d --cpu --capture Ansicht-CPU.png Referenzhaus.kplan
~~~

Die Modellprobe in `modellkern::fachansicht::tests` überprüft Geschosse und Token sowie den unveränderten Entwurf. Der gemeinsame Programmvergleich `Werkzeuge/abgleich.py` im Bibliotheksrepository vergleicht Quellstände, Objektkennungen und Geometrien mit den anderen Anwendungen und prüft den Dateiwert vor und nach jedem Lauf.
