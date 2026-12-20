# 100 Millionen Messpunkte in der 3D-Ansicht

**Ergebnis für GPU-06** · Das native Windows-Fenster zeigt den vorbereiteten Wohnblock nach 143 ms und verarbeitet die erste Kameradrehung nach 147 ms. Die beiden ausgewählten Quellpunkte liegen genau 500 mm auseinander. Die separate Auswertung hat jeden der 100 Millionen Datensätze, alle drei Koordinaten und jede Kachel geprüft.

[Bedienung](Punktwolke.md) · Übersicht (`0.9.7-01/01-Uebersicht.png`, lokal) · Messung an der Fassade (`0.9.7-01/02-Mass.png`, lokal) · Beispiel im schmalen Fenster (`../Fenster/0.9.7/720/Punktwolke.png`, lokal)

## Was gemessen wurde

Der [Rust-Generator](../../Aufmasskern/src/kacheln/haus.rs) erzeugt vier Fassaden mit je 10.000 × 2.500 Messpunkten. Ein Raster von 1/128 m enthält Fenster, zurückgesetzte Verglasung, Eingang und zwei markierte Stellen. Der große Ostwert prüft zusätzlich die Verwendung lokaler Koordinaten. Die Daten sind synthetisch und sehr regelmäßig. Die Kompression dieser Wiederholungen lässt keine Hochrechnung auf eine verrauschte Aufnahme zu.

| Kennwert | Erstaufbau und technischer Test | Optimierter Wiederaufruf |
|---|---:|---:|
| Erstes gezeichnetes Bild ab Kachelöffnung | 354 ms | 143 ms |
| Erste Drehung ab Kachelöffnung | 359 ms | 147 ms |
| Bilder über acht Sekunden Bewegung | 483 | 483 |
| Median | 59,96 Bilder/s | 59,97 Bilder/s |
| 95. Perzentil der Bildzeiten | 17,05 ms | 16,92 ms |
| Vergrößerung bis zum geladenen Detail | 485 ms | 250 ms |
| Zwei Quellpunkte auswählen | 131,63 ms | 6,02 ms |
| Höchster beobachteter Arbeitssatz des Prozesses | 486,46 MiB | 470,49 MiB |
| Eingereichte Punkte im vergrößerten Ausschnitt | 375.976 | 375.976 |

Windows, 1920 × 1200 physische Pixel, integrierte AMD Radeon 780M mit Vulkan. Der erste Lauf umfasst zusätzlich rund 65 Sekunden für Testanlauf, Erzeugung und einmaligen Aufbau der Punktdatei. Beim zweiten Lauf war die Datei bereits vorhanden. Zeiten ab Kachelöffnung schließen den Programmstart, das vorherige Lesen einer Scannerdatei und die Aufbereitung aus. Die Bildzeiten stammen aus den Zeichenaufrufen der Anwendung. Eine Mausbewegung bis zur physischen Anzeige wurde nicht gemessen. Auswahlzeit ist die Rechenzeit für beide programmgesteuerten Treffertests.

Die Übersicht enthält 98.304 echte Messpunkte. Bei Bewegung werden vorhandene Puffer weiterverwendet. In der achtsekündigen Kamerafahrt gab es auf beiden Durchgängen genau einen anfänglichen GPU-Upload und keinen weiteren. Nach dem Anhalten werden zusätzliche Kacheln im sichtbaren Bereich priorisiert. Das maximale gemeinsame Punktbudget liegt bei 491.520 Einträgen. Die Übersicht und Detailbereiche können dieselbe Messung enthalten. Der Test zählt die eingereichten Einträge getrennt von den eindeutig vorliegenden Quellpunkten.

## Unabhängige Kontrolle

Die Projektionsprüfung und der [zweite Leser](Pruefen.py) arbeiten außerhalb des Programms. Der Leser prüft die SHA-256-Summen von Verzeichnis und Blöcken, entpackt die getrennten Bytespalten und rekonstruiert die ursprünglichen 64-Bit-Koordinaten. Für jede Quellnummer werden Richtung und Ort erneut aus Fassadenseite, Fensterteilung und Rücksprung bestimmt. Alle 300 Millionen Koordinaten stimmen exakt überein. Alle Quellnummern waren einmal im Detailbestand vorhanden. Die Kacheldatei enthält 12.320 Detailblöcke und ist 37.354.521 Byte groß.

Beide gewählten Messpunkte tragen die ursprünglichen Nummern 12.504.969 und 12.505.033. Die Kontrolle vergleicht ihre Koordinaten, die räumliche Entfernung, die Höhendifferenz und den CSV-Auszug (`0.9.7-01/Messpunkte.csv`, lokal). In beiden Bildern wird sichtbare Geometrie verlangt. Das zweite Bild enthält beide Messmarken an den erwarteten Pixelpositionen. Die Prozesserhebung liest den höchsten Arbeitssatz während des Tests und zusätzlich das private Speichervolumen in Intervallen. Der Arbeitssatz ist keine Messung des GPU-Speichers.

- Erstlauf mit optimiertem Aufmaßkern und ohne Optimierung im UI-Code · Messung (`0.9.7/Messung.json`, lokal) · Prozess und Prüfsumme (`0.9.7/Speicher.json`, lokal) · Gegenprobe (`0.9.7/Gegenprobe.json`, lokal)
- Optimierter Durchgang · Messung (`0.9.7-01/Messung.json`, lokal) · Prozess und Prüfsumme (`0.9.7-01/Speicher.json`, lokal) · Gegenprobe (`0.9.7-01/Gegenprobe.json`, lokal)

Zum Wiederholen das [Messskript](Messen.ps1) aus dem Quellprojekt mit der jeweiligen EXE starten, zum Beispiel `./Test/GPU-06/Messen.ps1 -Programm KIONOV-plan-0.9.7.exe`. Ein neuer Versionsordner enthält die Bilder und den Prüfstand. Der Vergleich mit den vorhandenen Belegen kann mit `python Test/GPU-06/Pruefen.py 0.9.7-01` und lokalem NumPy sowie OpenCV ausgeführt werden.

## Offene Praxisprüfung

Die vollständige Kette mit echten 100 Millionen Punkten aus einer E57-, LAS- oder LAZ-Datei einschließlich Dekodieren, gemischter Punktdichte und Zeitbedarf auf verschiedenen Datenträgern bleibt offen. Der [separate Formatversuch](../AUF-09/Pruefbericht.md) belegt kleinere Eingaben aus allen fünf Formaten. Die Prüfung deckt keine physischen Geräte, keine Lasergenauigkeit und keine Linux-Treiber ab.
