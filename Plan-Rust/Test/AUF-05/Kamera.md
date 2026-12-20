# Aufmaß mit einer kalibrierten Kamera

**KIONOV.plan → Wohnhaus mit Anbau → Aufmaß → Kameraprofil**

Der Bildsatz bestimmt die optischen Eigenschaften einer Aufnahme. Er enthält keine Koordinaten eines Gebäudes. Die App rechnet links oben ab der äußeren Bildkante. Der erste Pixel hat seinen Mittelpunkt bei 0,5 / 0,5. Für ein metrisches Gebäudemodell sind zusätzlich geeignete Aufnahmen verschiedener Standorte und unabhängige Längen erforderlich.

## In zwei Minuten ausprobieren

1. **Beispiel laden** öffnet acht synthetische Messfeldfotos mit 1280 × 960 Pixeln. Das dauert kurz und lässt sich mit **Stoppen** abbrechen.
2. Mit den Pfeilen und der Bildauswahl die Auswertung vergleichen. Runde Markierungen sind die 37 verwendeten Punkte je Bild. Elf quadratische Markierungen bleiben zur Kontrolle zurück. Die Liste zeigt verwendete und übersprungene Dateien. **Verwenden** schließt unpassende Fotos aus.
3. **Profil berechnen** ermittelt Brennweiten, Hauptpunkt und vier Verzeichnungsparameter. Die Kontrolle zeigt die Zahl der Beobachtungen, den quadratischen Mittelwert der Anpassungsfehler sowie 95. Perzentil und Maximum der Kontrollabweichung in Pixeln. Bei wenig Platz **Profil und Kontrolle** wählen.
4. Vor **Profil übernehmen** die Spalten Bisher und Auswahl vergleichen. Bei gleicher Bezeichnung ersetzt die Übernahme das betreffende Profil samt dessen Nachweis. Die anderen Profile bleiben bestehen. Die Zeichnung bleibt unverändert. Das Übungsprofil ist zum Rechnen mit realen Bestandsfotos gesperrt.
5. Über **Zum Aufmaß** oder nach der Übernahme im Aufmaß **Schließen** wählen. Strg+Z nimmt die Übernahme zurück. Beim Speichern als KPLAN bleiben Profil, Dateinamen, SHA-256, Bildmaße, zugeordnete Punkte und Kameraposen erhalten. Es gibt bis zu 16 Profile pro Projekt.

## Eigenes Messfeld aufnehmen

- **Messfeld sichern …** legt ein Blatt `Messfeld.svg` in einem neuen Unterordner ab. A4 quer bei 100 % und ohne Seitenanpassung drucken. Eine starre, ebene Unterlage verwenden. Auf dem Blatt misst die lange Achse zwischen den äußersten Punktmitten nominell 175 mm, die kurze 125 mm. Das entspricht sieben bzw. fünf Abständen von 25 mm. Papier in beiden Richtungen prüfen. Bei ungleichmäßigem Maßstab neu drucken.
- Die nominelle Schrittweite durch den tatsächlich gemessenen Punktabstand ersetzen. Kamera, Objektiv, Fokus, Auflösung, Bildorientierung, Zoom und Kameramodus während der Serie konstant halten. Für einen anderen digitalen Beschnitt oder ein anderes Objektiv ein eigenes Profil anlegen.
- Das Feld in mindestens fünf, höchstens 24 Aufnahmen aus unterschiedlichen Perspektiven aufnehmen. Geradeaus beginnen, anschließend um beide Achsen kippen und verschiedene Bildbereiche bis nahe zum Rand abdecken. Alle 48 Punkte brauchen einen sichtbaren weißen Rand. Spiegelungen, geknicktes Papier und Bewegungsunschärfe vermeiden.
- **Fotos wählen …** liest JPEG, PNG und bei kompatiblem lokalem Decoder auch HEIC. Bis zu 64 MiB pro Foto, höchstens 48 Megapixel und maximal 16.384 Pixel Kantenlänge für das Profil. JPEG-Orientierung vor dem Vergleichen kontrollieren. Für HEIC nutzt die Windows-Fassung eine vorhandene lokale FFmpeg-Installation, zum Beispiel die WinGet-Verknüpfung. Bei einem anderen Installationsort kann vor dem Start der absolute Pfad in `KIONOV_FFMPEG` gesetzt werden. Das Windows-Paket enthält keinen Codec für HEIC.
- Bei übernommenen mobilen Aufnahmeprojekten steht **Aus Aufnahmen** zur Wahl. Die zugehörigen Originale werden mit ihrer gespeicherten Prüfsumme verglichen. Separat geöffnete Bilddateien bleiben an ihrem ursprünglichen Ort. Das Kameraprofil speichert keine Kopie eines externen Fotos.
- Erfasst die Automatik störende Punkte, **Ecken zuordnen** wählen. Vier Eckmarken nacheinander anklicken. Erst entlang der acht Punkte, dann quer zu den sechs, dann zur gegenüberliegenden Ecke. Jeder erkannte Punkt darf nur einmal in der Zuordnung vorkommen.
- Bei unzureichender Bildabdeckung oder zu ähnlichen Blickrichtungen erneut fotografieren. Die App weist doppelte Bilder, ungültige Zuordnungen und optisch unplausible Ergebnisse zurück. Aufnahmen einer anderen Kamera bei gleicher Bildgröße kann die Software nicht verlässlich selbst erkennen.

## Bereits bekannte Werte eingeben

**Werte eingeben** erlaubt die manuelle Eingabe der Bildgröße, der Brennweiten fx/fy und des Hauptpunkts cx/cy in Pixeln sowie der dimensionslosen Parameter k1, k2, p1 und p2 für radiale und tangentiale Verzeichnung. Das Modell nimmt rechtwinklige Pixelachsen an. Eine manuelle Eingabe besitzt keine Kontrolle aus Vergleichsbildern. Die anfänglichen Werte sind eine geometrische Ausgangseinstellung. Sie ersetzen keine Kalibrierung der eigenen Kamera.

Das Profil wird lokal erzeugt. Die Aktion erfordert keine Anmeldung. Es werden keine Bilder an einen Dienst übertragen.
