# Kameraprüfung mit unabhängiger Bildserie

Die [Anleitung](Kamera.md) beschreibt den Einstieg. Die [synthetischen Messfelder](Messfeld/) sind eigene, lokal erzeugte Rasterbilder. Die acht PNG-Dateien im Bedienbeispiel bilden eine Teilmenge. Der Aufruf `--kamera-test` prüft zusätzlich JPEG und HEIC anhand zweier weiterer Blickrichtungen. [Sollwerte](Sollwerte.json) sind ausschließlich dem Kontrollprogramm bekannt. Die Anwendung erhält die Bilder und den nominellen Punktabstand.

## Verfahren und Grenzen

1. Das orientierte Graubild erhält einen Helligkeitsschwellwert. Zusammenhängende Punktflächen liefern subpixelgenaue Schwerpunkte. Die Zuordnung zum 8 × 6-Raster beruht auf einer ebenen Perspektivabbildung. Bei Bedarf lassen sich die vier Ecken manuell wählen. [Punktsuche](../../src/kamera/messfeld.rs)
2. Je Aufnahme fließen 37 der 48 Punkte in die Berechnung ein. Eine Schätzung über planare Homografien initialisiert die Kamera. Der [Rust-Ausgleich](../../src/kamera/ausgleich.rs) verbessert die acht gemeinsamen optischen Parameter und sechs Lageparameter je Bild durch eine gedämpfte iterative Ausgleichung. Die Positionen sind in Einheiten des Punktabstands gespeichert.
3. Elf Punkte je Bild bleiben für eine gesonderte Auswertung zurück. Ein Test verändert nur diese Kontrollpunkte. Weder die geschätzte Optik noch die Kameraposen ändern sich dadurch. Sie stammen weiterhin aus denselben Fotos. Eine physisch unabhängige Kontrolle am Bauwerk folgt separat.
4. Das [Optikmodell](../../src/kamera/linse.rs) rechnet den Sichtstrahl iterativ zurück. In diesem Entwicklungsstand sind mehr als 1,5 px RMS, 2 px p95 oder 4 px maximaler Kontrollfehler Ausschlusskriterien der Bildprüfung. Das sind interne Arbeitsgrenzen, keine zugesicherte Aufmaßgenauigkeit. Unsichere Blickrichtung, Bildmaßstab und verdeckte Bauteilschichten erfordern weitere Informationen.
5. Originaldaten und Projekt (`0.9.7/Pruefung.json`, lokal) werden nach KPLAN-Speicherung, erneutem Öffnen und Rücknahme abgeglichen. Der [unabhängige Prüfer](Pruefen.cjs) liest die SQLite-Datei separat, überprüft die zehn SHA-256-Werte und projiziert alle Punkte mit einer eigenständigen Drehmatrix. Die Gegenprobe (`0.9.7/Gegenprobe.json`, lokal) enthält die Ergebnisse je Datei.

## Ergebnis am ersten Windows-Teststand

| Messung | Soll | Rust | Differenz |
|---|---:|---:|---:|
| fx in px | 1140 | 1140,02198 | +0,02198 |
| fy in px | 1128 | 1128,01992 | +0,01992 |
| cx in px | 647 | 646,99681 | −0,00319 |
| cy in px | 473 | 473,00507 | +0,00507 |
| k1 | −0,128 | −0,128071 | −0,000071 |
| k2 | +0,036 | +0,036184 | +0,000184 |
| p1 | +0,0013 | +0,001299 | −0,000001 |
| p2 | −0,0019 | −0,001902 | −0,000002 |

Alle 480 Marken wurden zugeordnet. Die größte Abweichung vom Bildgenerator betrug 0,0152 px, aufgerundet. 370 Punkte ergaben 0,00531 px RMS. Die getrennten 110 Kontrollen lagen bei 0,00975 px im 95. Perzentil und 0,01291 px im Maximum. Die 221 Rückprojektionen einschließlich der Bildränder hatten einen maximalen Fehler unter 0,000001 px. Die synthetische HEIC-Datei wurde mit FFmpeg und separat mit libheif dekodiert. Reale Geräte, mehrere Bildquellen in einem HEIC-Container, abweichende Kamerasoftware und die Messgenauigkeit an Gebäuden sind offen.

## Wiederholen

Im Entwicklungsordner das lokale Windows-Programm mit `--kamera-test` starten. Ein neuer Unterordner im Muster `0.9.7-01` entsteht. Den tatsächlichen Namen an `node --no-warnings Test/AUF-05/Pruefen.cjs 0.9.7-01` übergeben. [Pruefbilder.cjs](Pruefbilder.cjs) erläutert die Herstellung der Muster. Eine Änderung der Quelldateien verändert die Prüfsummen und erfordert einen neuen Durchlauf.
