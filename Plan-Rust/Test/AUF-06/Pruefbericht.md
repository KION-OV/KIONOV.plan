# Bildabgleich an einer synthetischen Fassade

**Ergebnis für AUF-06** · Das Windows-Programm wählt in der Fotoreihe und in beiden Videos dieselben sechs Blickrichtungen aus. Ein Punktpaar wird bewusst verworfen. Die verbleibenden Zuordnungen und der manuelle Ausschluss lassen sich nach dem Speichern wiederherstellen. Der Schritt erzeugt eine überprüfbare Bildfolge. Tiefe, metrische Maße und Bauteile brauchen weitere Prüfungen.

[Anleitung](Bildfolge.md) · Prüfprotokoll des Programms (`0.9.7/Pruefung.json`, lokal) · Unabhängige Auswertung (`0.9.7/Gegenprobe.json`, lokal) · Projekt mit allen drei Folgen (`0.9.7/Aufnahme.kplan`, lokal)

## Verfahren

Die [Testgeometrie](Pruefbilder.cjs) enthält eine Fassade mit ähnlichen Fenstern, Eingang, Stützen, vorspringender Bekleidung und davorliegenden Objekten. Für sechs Kamerastandorte werden Bild, Tiefen und Kameraparameter getrennt abgelegt. Das Programm erhält die Bilder. Die [Gegenprobe](Pruefen.py) verwendet die getrennt aufbewahrten Tiefen und Kameraposen erst für die unabhängige Auswertung.

Der Rust-Kern prüft Bildschärfe, Kontrast, die räumliche Verteilung der Merkmale und die Bewegung zwischen zwei Ansichten. Er sucht Korrespondenzen in beiden Richtungen und prüft das lokale Bewegungsfeld und die gemeinsame Bildgeometrie. Ein Treffer in einem wiederkehrenden Fensterraster kann trotz ähnlichem Erscheinungsbild falsch sein. Die Überprüfung lässt sich am Bildpaar (`../Fenster/0.9.7/720/Bildpaar.png`, lokal) von Hand nachvollziehen.

Das [Video](Eingang/Rundgang.mp4) und die [MOV-Datei](Eingang/Rundgang.mov) verwenden dieselbe synthetische Szene. Beide enthalten je 54 Bilder. Die lokale Abtastung mit fünf Bildern pro Sekunde liefert je 18 Kandidaten. Der Test umfasst zwei Container desselben Motivs. Er belegt keine allgemeine Unterstützung jeder Codecvariante.

| Eingang | Kandidaten | Verwendete Bildnummern ab 1 | Paare vor manueller Prüfung | P95 auf stabilen Flächen¹ | P95 mit Kanten¹ | Über 8 px |
|---|---:|---|---:|---:|---:|---:|
| PNG-Fotos | 9 | 1, 3, 5, 6, 8, 9 | 1.187 | 0,76 px | 9,72 px | 29 |
| MP4 | 18 | 1, 5, 9, 11, 15, 17 | 1.127 | 0,76 px | 10,04 px | 31 |
| MOV | 18 | 1, 5, 9, 11, 15, 17 | 1.127 | 0,76 px | 10,04 px | 31 |

¹ Genannt ist jeweils das höchste 95. Perzentil der fünf Übergänge. Auf einer stabilen Fläche variiert die Referenztiefe in der 3 × 3 Pixel großen Umgebung um weniger als 60 mm. Der zweite Wert berücksichtigt ausdrücklich auch die Übergänge an Verdeckungen und Kanten. Bei einzelnen Punkten betrug der Abstand zur Referenzprojektion bis zu 31,93 px. Solche Punkte brauchen eine weitere Prüfung vor der Verwendung für 3D.

Über die bekannten Tiefen wird für jeden Punkt im ersten Bild berechnet, wo er in der nächsten Perspektive liegen müsste. Zusätzlich schätzt OpenCV 5.1.0 unabhängig eine Fundamentalmatrix aus den ermittelten Paaren. Die interne Prüfschwelle liegt bei mindestens 40 Paaren pro Übergang, höchstens 2,5 px für P95 auf stabilen Flächen, einem Median unter 1 px, höchstens acht Prozent groben Abweichungen und mindestens 60 Prozent Zustimmung pro Übergang im zweiten geometrischen Test. Alle drei Eingänge bestehen diese Entwicklungskriterien. Eine gute Epipolargeometrie allein garantiert keine richtige räumliche Zuordnung.

## Projekt und Wiederholung

Die Probe übernimmt jede Serie mit einem manuell abgewählten Punktpaar in das Wohnhaus, speichert und liest das Ergebnis wieder ein. Die unabhängige Prüfung kontrolliert die SQLite-Datei, vier Revisionen, 116 ursprüngliche Objekte, die drei Auswahlsätze, die Hashwerte der neun verschiedenen Quelldateien und die CSV-Daten. Sie prüft insbesondere, ob die Dopplungen und die absichtlich unscharfen Bilder fehlen und der manuelle Ausschluss erhalten bleibt.

Windows-Entwicklungsstand `Bild-1.exe` mit SHA-256 `A99E3C834429A0B5019EF6FAF9FDC6D3C3A89D6703F0227234A9679B794E9443`. Der Anwendungsteil wurde für die Funktionsprüfung ohne Optimierung gebaut. Die Leistungsziele der 3D-Ansicht beziehen sich auf optimierte Builds.

1. Die Anwendung im Quellprojekt mit `--bildfolge-test` starten. Neue Ergebnisse erhalten einen eigenen Versionsordner.
2. Mit lokal verfügbarem NumPy und OpenCV die unabhängige Prüfung ausführen, etwa `python Test/AUF-06/Pruefen.py 0.9.7`. Für einen neuen Durchgang den letzten Ordnernamen einsetzen.
3. Im normalen Projekt unter **Aufmaß → Bildfolge → Bildbeispiel laden** die Bildauswahl (`../Fenster/0.9.7/720/Bildauswahl.png`, lokal) und den Übernahmedialog (`../Fenster/0.9.7/720/Bildpruefung.png`, lokal) prüfen.

Bilder realer Gebäude, bewegte Personen, stark spiegelnde Oberflächen, schwache Beleuchtung und verschiedene Smartphones sind noch offen. Die Methodik orientiert sich am [Ablauf der Mehrbildrekonstruktion](https://colmap.github.io/tutorial.html). Für die unabhängige Gegenrechnung dient die [OpenCV-Dokumentation zur Kamerageometrie](https://docs.opencv.org/4.x/d9/d0c/group__calib3d.html), für die lokale Abtastung die [FFmpeg-Dokumentation zu Videofiltern](https://ffmpeg.org/ffmpeg-filters.html).
