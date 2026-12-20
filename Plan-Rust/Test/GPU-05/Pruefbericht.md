# Änderung am Fenster in der laufenden 3D-Ansicht

**Windows · Radeon 780M · Vulkan · AMD 26.11.2 · 0.9.9-Fenster · 13. Dezember 2026**

In vier Reihen mit je 33 Änderungen erreichte die CAD-Anwendung den ersten GPU-Zeichenaufruf in weniger als 50 ms. Der langsamste der 132 Schritte brauchte 35,27 ms. In jedem Vergleich war der Bildausschnitt der Teilaktualisierung pixelgleich mit dem neu berechneten Modell.

## Zeit ab Beginn der Modelloperation

| Synthetisches Haus | Zustand | Objekte | Modell P95 | Zeichnen Median | Zeichnen P95 | Maximum | Nächster UI-Aufruf P95 |
|---|---|---:|---:|---:|---:|---:|---:|
| Büropark (`0.9.9-XXL-Frei-02/Gegenrechnung.json`, lokal) | Frei | 107.904 | 11,97 ms | 17,00 ms | 22,72 ms | 23,23 ms | 24,55 ms |
| Büropark (`0.9.9-XXL-Markiert-01/Gegenrechnung.json`, lokal) | Markiert | 107.904 | 9,98 ms | 14,28 ms | 17,78 ms | 17,86 ms | 19,41 ms |
| Komplexmodell (`0.9.9-Komplex-Frei-01/Gegenrechnung.json`, lokal) | Frei | 500.000 | 22,50 ms | 30,26 ms | 34,46 ms | 35,27 ms | 37,56 ms |
| Komplexmodell (`0.9.9-Komplex-Markiert-01/Gegenrechnung.json`, lokal) | Markiert | 500.000 | 19,99 ms | 26,63 ms | 32,23 ms | 34,03 ms | 34,59 ms |

Das Modell ist für diese Prüfung bereits geladen. Die Ansicht zeigt die letzte Fensteröffnung des obersten Geschosses. Der Test verschiebt sie um 125 mm, nimmt die Bewegung zurück, wiederholt sie und verschiebt abwechselnd in beide Richtungen. Die Zeiten sind kumulativ ab Aufruf der Änderung. „Zeichnen“ bezeichnet den ersten zugehörigen Renderaufruf mit aktualisierten Puffern. Die Zeit bis zur tatsächlichen Lichtabgabe am Monitor und der Weg vom physischen Eingabegerät zum Ereignis sind nicht gemessen. Die Auswertung ermittelt die Perzentile aus allen Einzelwerten. Kein Abschnitt wurde verworfen.

## Geänderte Geometrie

| Modell | Auswahl | Gesamtpuffer | Je Schritt geschrieben | Bereiche | Veränderte Pixel* | Kontrollaufbau |
|---|---|---:|---:|---:|---:|---:|
| Büropark | Frei | 36.759.552 B | 1.356 B | 4 | 31.297 | 1.179 ms |
| Büropark | Markiert | 36.759.840 B | 1.644 B | 3 | 33.286 | 1.207 ms |
| Komplexmodell | Frei | 170.187.388 B | 1.356 B | 4 | 31.303 | 5.519 ms |
| Komplexmodell | Markiert | 170.187.676 B | 1.644 B | 3 | 33.285 | 5.931 ms |

\* Differenz von mehr als 12 Farbwerten in mindestens einem RGB-Kanal gegenüber dem Ausgangsausschnitt. Der Kontrollaufbau ist ein bewusst ausgelöster kompletter Neuaufbau nach dem letzten Testschritt. Während der 132 Änderungen gab es keinen vollständigen Neuaufbau. Die Speicherwerte beschreiben die protokollierten Geometriepuffer.

Im vorbereiteten Büropark betrifft die Bewegung Fenster #107898 im achten Geschoss, im Komplexmodell #499994 im 25. Geschoss. Bei der gewählten Projektion ergeben sich rechnerisch 22,619 Pixel. Das Minimum des Farbunterschieds im verschobenen Fensterband liegt in allen vier Fällen bei 23 Pixeln. Die im CAD-Modell gespeicherte Strecke bleibt 125 mm. Das gleiche Objekt wird wieder getroffen.

![Vor der Änderung](0.9.9-XXL-Frei-02/Ausgang.png)

![Fenster um 125 mm verschoben](0.9.9-XXL-Frei-02/Versetzt.png)

## Umfang und Grenzen

Die App aktualisiert beim Verschieben einer einzelnen Öffnung die Bezugswand und deren weitere Öffnungen. Geometrie, Scheiben, Kanten und Instanzplatzierungen werden wiederverwendbaren Pufferbereichen zugeordnet. Die räumlichen Hüllbereiche werden konservativ erweitert. Pro Änderung ist das Datenpaket auf 64 KiB begrenzt. Ändert sich die Struktur der Geometrie, passt die Instanz nicht mehr zum Muster oder fehlt ein sicherer Bezug, verwendet die App den vollständigen Neuaufbau. Die geprüfte Zeit gilt für diese einzelne Öffnungsänderung im vorbereiteten Modell. Für eine beliebige Wandkreuzung oder einen geschossübergreifenden Umbau gibt es daraus keine Zusage.

Die korrekte Fensterauswahl wurde mit der vorhandenen Strahlprüfung am Modell kontrolliert. Eine Objekt-ID-Auswahl durch die GPU bleibt Teil von GPU-07. Die Tests liefen parallel zur Übersetzung der Rust-Testversion. Die protokollierten Maxima des Prozessarbeitssatzes lagen im Büropark zwischen 629 und 662 MiB, im Komplexmodell zwischen 1.361 und 1.364 MiB. Eine markierte Öffnung hat einen anderen Renderpfad. Aus der Reihenfolge lässt sich kein genereller Geschwindigkeitsvorteil einer Markierung ableiten.

## Nachvollziehen

In PowerShell aus dem Projektordner `& .\Test\GPU-05\Vergleich.ps1 -Version 0.9.9-Fenster -Modell Beide -Python 'Pfad zum Python-Interpreter'` starten. Der Interpreter braucht NumPy und OpenCV. Das [Messskript](Vergleich.ps1) kontrolliert die Programmdatei je Lauf. Die [unabhängige Auswertung](Pruefen.py) prüft 1.920 × 1.200 Pixel, sechs Ansichten je Reihe, Prüfsummen, Treffer, Versatz und Zeitstempel.

Programmdatei mit SHA-256 `BED4BE3E5C9586AB44F2F6FEB774E904E446881CF1282F3531E27037A968CEB4`. Die Rohmessung (`0.9.9-Komplex-Frei-01/Messung.json`, lokal) und der Startnachweis (`0.9.9-Komplex-Frei-01/Herkunft.json`, lokal) gehören zusammen. Im ersten Entwicklungsdurchlauf ohne Optimierung (`0.9.9-XXL-Frei-01/Gegenrechnung.json`, lokal) lagen nur vier von 33 Schritten innerhalb des Ziels. Dieser ältere Lauf bleibt separat erhalten.
