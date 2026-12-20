# AUF-07 · Reproduzierbare Kamerabahn

**Ergebnis am synthetischen Fassadenrundgang** · 13. Dezember 2026

Aus [Ausgangsfotos und zwei einzeln geprüften Videodateien](../AUF-06/Eingang/Sollwerte.json) werden jeweils sechs Ansichten gewählt. Ausschließlich die Bilddaten, das Kameraprofil und die verwendeten Punktpaare gehen in den Rust-Kern. Die Soll-Positionen und Tiefenkarten werden nur in der [unabhängigen Prüfung](Pruefen.py) geöffnet.

| Ergebnis | PNG-Folge | MP4 | MOV |
|---|---:|---:|---:|
| Berechnete Standorte | 6 | 6 | 6 |
| Zusammenhängende Punktspuren | 748 | 730 | 730 |
| Davon aus mindestens drei Bildern | 249 | 234 | 234 |
| Ohne geometrischen Warnhinweis | 204 | 196 | 196 |
| Bildfehler als quadratischer Mittelwert | 0,2774 px | 0,2699 px | 0,2699 px |
| Größte Ortsabweichung der Kamera nach Maßstabsabgleich | 13,82 mm | 18,59 mm | 18,59 mm |
| Relativer Tiefenfehler in ruhigen Bereichen, P95 | 2,63 % | 1,99 % | 1,99 % |
| Größter Tiefenfehler einschließlich Kanten | rund 44 % | rund 55 % | rund 55 % |

**Grenzen.** Die mm-Angabe bezieht sich ausschließlich auf die Kamerastandorte nach nachträglicher Skalierung der Referenz. Sie ist keine Maßkontrolle eines Bauteils. Für die eigene Fehlerauswertung prüft das Skript für jede Sicht das 3 × 3-Feld der bekannten synthetischen Tiefenkarte. Eine Spanne unter 60 mm gilt hier als ruhiger Bereich. Die größten Abweichungen werden zusätzlich über alle Beobachtungen ausgewiesen. Die Anzeige filtert mit bildbasierter Sichtprüfung, ohne Zugriff auf diese Tiefenkarten. Die beiden Videos verwenden dieselbe synthetische Szene. Aufnahmen mit realen Objektiven, Glas, wechselnder Brennweite oder Sensorbewegung sind offen.

## Verfahren und Nachweis

- Eigene relative Orientierung mit kalibrierten Strahlen, robuster Hypothesenauswahl und Prüfung der positiven Tiefe. Der erste Kameraabstand definiert die Einheit. Weitere Standorte schließen über gemeinsame Merkmale und Lageoptimierung an. Die Schnittpunkte verwenden alle verfügbaren Beobachtungen ihrer Spur.
- Geometrie (`0.9.7/fotos/Raumtiefe.json`, lokal) und Bildbezug (`0.9.7/fotos/Beobachtungen.csv`, lokal) enthalten Nummern, Residuen und Sichtprüfungen. Der Lauf (`0.9.7/Pruefung.json`, lokal) nimmt anschließend jeweils das dritte akzeptierte Punktpaar der ersten Zuordnung heraus, berechnet neu, prüft die Änderung und speichert sie im Projekt (`0.9.7/Kamerabahn.kplan`, lokal). Alle drei Serien bestehen Rücknahme, Wiederholung, erneutes Öffnen und Prüfung der neun Originaldateien.
- Die Gegenrechnung (`0.9.7/Gegenprobe.json`, lokal) vergleicht Rotationen und Positionen mit dem unveränderten Sollweg. Alle Sichtpunkte müssen vor der jeweiligen Kamera liegen. Sie projiziert jede Sicht separat, prüft die CSV-Dateien und liest die korrigierten Punkte direkt aus SQLite. Zusätzlich werden fünf paarweise Schätzungen pro Eingabepfad mit [OpenCV](https://docs.opencv.org/4.x/d9/d0c/group__calib3d.html) dokumentiert. Sie liefern einen Verfahrensvergleich. Der gemeinsame Bezug bleibt die bekannte Szene. Eine methodische Übersicht bietet das [COLMAP-Tutorial](https://colmap.github.io/tutorial.html).
- Die Kerntests erzwingen Fehler bei reiner Drehung, fehlender Verbindung, doppelten Merkmalen, ungültigen Quellbezügen, übermäßig spitzen Winkeln und negativer Tiefe. Die Desktopprüfung navigiert bei 1440 × 900 und 720 × 640 über **Raumtiefe → Geometrie berechnen → Zum Bildpaar → Punkt verwerfen** bis zur erneuten Berechnung und Übernahme.

**Wiederholen.** Im Projektverzeichnis den gebauten Windows-Stand mit `--raumtiefe-test` starten. Neue Ausgaben erhalten einen freien nummerierten Ordner. Dann `python Test/AUF-07/Pruefen.py 0.9.7` mit dem jeweiligen Ordnernamen ausführen. Für die Gegenrechnung werden NumPy und OpenCV benötigt. Die Desktopanwendung verwendet beide Bibliotheken nicht. Zum Lesen der Videos ist der lokale Decoder wie in der [Bildprüfung](../AUF-06/Bildfolge.md) erforderlich.

[Bedienung](Raumtiefe.md) · [Rust-Kern](../../Aufmasskern/src/raumlage.rs) · 3D-Ansicht (`../Fenster/0.9.7/720/Raumtiefe.png`, lokal) · Freigabe (`../Fenster/0.9.7/720/Raumpruefung.png`, lokal)
