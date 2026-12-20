# KI-05 · Während des Zeichnens eine Wand korrigieren

Im Grundriss erscheint der Status laufender Plan- und Detailaufträge automatisch. **Agenten** neben der KI-Auswahl öffnet die Wandbegleitung. Oben stehen der aktuelle Dienst, die Nummer des laufenden Details, die ersten vier wartenden Objekte in Reihenfolge, die Anzahl fertiger Entwürfe und Rückfragen. Ein Klick auf die Detailzeile öffnet die bestehende Auftragsliste.

## Ausprobieren

1. Im Beispielprojekt **Agenten** öffnen. **Nächste Wand** bindet die erste anschließend fertig gezeichnete Wand. Bei einer vorhandenen Wand zuerst auswählen und **Auswahl binden** drücken.
2. Für Sprachsteuerung unter Windows **Zuhören** aktivieren. Vor jedem Folgesatz kurz pausieren. Alternativ die Sätze einzeln im Feld **Wandauftrag** mit Enter absenden oder die drei Direkttasten benutzen.
3. Den ersten Punkt setzen und „Nein, das soll eine Innenwand sein“ sagen. Der Auftrag wartet auf den zweiten Punkt. Danach die eingeblendete Wandnummer prüfen.
4. Eine zweite Wand zeichnen. „Und Bezugslinie soll gespiegelt sein“ und „Füge gleich richtige Materialien hinzu“ bleiben auf die fixierte erste Wand bezogen.
5. Die Befehlsfolge, den letzten erkannten Satz und die Änderungswerte prüfen. **Letzten zurück** entfernt den letzten Schritt. **Verwerfen** beendet auch die Aufnahme und löst die Bindung. **Wand übernehmen** übernimmt den geprüften Vorschlag als einen rückgängig machbaren Schritt. Bei einem Konflikt verwerfen und neu binden.
6. **Stopp** beendet das Zuhören und verwirft ausstehende Transkripte. Zum Wechsel der Wand zuerst stoppen und offene Vorschläge abschließen.

## Freie Formulierungen

Ein nicht erkannter Satz lässt sich mit **Satz bearbeiten** in das Eingabefeld zurückholen. Für eine gebundene Wand ohne offene Befehlsfolge lässt sich der Text über **Detail-KI lokal** an das auf dem Gerät verfügbare Sprachmodell geben. Der bestehende Detaildienst prüft die Voraussetzungen und legt seinen Vorschlag unter **Detailaufträge** ab. Bei einer geänderten Wand muss das Ziel neu gebunden werden. Die Schaltfläche verwendet auch bei aktivem ChatGPT das lokale Modell.

## Was die App ausführt

Whisper transkribiert kurze Abschnitte lokal. Die Aufnahme läuft während der Erkennung weiter. Die Warteschlange fasst bis zu drei weitere Abschnitte. Volle Warteschlange, Gerätefehler oder fehlende Laufzeit beenden die Aufnahme. Beim Fokusverlust und Verlassen des Grundrisses stoppt die Aufnahme ebenfalls. Beim Projektwechsel wird die Sitzung verworfen. Die App speichert die Aufnahme nicht als Datei.

Die Wandfolge nutzt deutsche Schlüsselwörter. Sie läuft auch bei ausgewähltem ChatGPT lokal. Die Befehle werden der Reihe nach auf einen Vorschlag angewendet. Geometrie und Schichtaufbau werden parallel geprüft. Das sind zwei Rust-Prüfungen. Für einen separaten ChatGPT-Auftrag gilt weiterhin die Datenfreigabe. Die Statuszeile zeigt die beobachtbaren Arbeitsstände der Anwendung.

Der Musteraufbau enthält 115 mm Mauerwerk und beidseits 15 mm Innenputz. Der Materialschritt ergänzt die Bruttomengen, ohne konkrete Produkte oder eine bautechnische Eignung zu bestätigen. Spiegeln kehrt die Richtung der mittigen Achse um. Die Achse bleibt am selben Ort. Bei einem symmetrischen Aufbau sieht die Wand deshalb unverändert aus. Freie Bezugskanten, Typbindungen und Öffnungen sind für diesen Ablauf offen.

## Prüfung auf Windows

Die Rust-Tests in `src/begleitung.rs` prüfen die Folge am synthetischen Modell, eine konkurrierende Wandänderung, die Reihenfolge eingehender Transkripte und den Stopp. Aufruf über `cargo test --locked --offline -p kionov-plan -- begleitung`.

Die lokale Whisper-Laufzeit verarbeitete eine synthetische WAV-Datei. Die installierte englische Stimme sprach die deutschen Testwörter nur näherungsweise aus. Nur „Materialien“ wurde korrekt erkannt. Die Tests mit vorgegebenen deutschen Transkripten ersetzen keine Prüfung am echten Mikrofon. Deutsche und italienische Sprachabnahme bleiben offen.

Im gestarteten Windows-Beispiel „Haus am Hof“ wurde Wand 12 gebunden und danach die Auswahl aufgehoben. Die Direkttasten ergaben weiterhin für Wand 12 die Folge Innenwand → Spiegeln → Material. Angezeigt wurden 120 → 145 mm, B → A, 1,12 m³ Kern und 19,50 m² Putz. Die Vorschau blieb zur Prüfung offen. Im Test mit dem Rust-Kern wurden Übernahme, Rücknahme, erneutes Einlesen, Mengen und IFC-Ausgabe geprüft. 26 gezielte Tests bestanden. Die neue Übergabe eines freien Satzes an das lokale Modell wurde auf Konfliktabweisung geprüft. Eine erfolgreiche Inferenz über diese neue Schaltfläche ist noch offen.
