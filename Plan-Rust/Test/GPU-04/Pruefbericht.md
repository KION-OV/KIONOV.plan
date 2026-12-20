# GPU-04 · Detailstufen bis zum Fensteranschluss

Die Prüfung lief unter Windows mit der lokalen Radeon 780M und Vulkan. Die Anwendung erzeugte für beide Modellgrößen je 128 definierte Kamerazustände und echte Fensteraufnahmen bei 1920 × 1200. Der geprüfte Programmstand ist `KIONOV-plan-0.9.9-Baugrund.exe`, SHA-256 `73C0B5C15AAA67E6FFCEA590AA27BB0E3AA1676E11AA2D92DB087F93E3ABAEF8`.

| Messgröße | Büropark (`0.9.9-XXL-Detail-02/Gegenprobe.json`, lokal) | Komplexmodell (`0.9.9-Komplex-Detail-01/Gegenprobe.json`, lokal) |
|---|---:|---:|
| Fachobjekte | 107.904 | 500.000 |
| Fensterkennung | 107898 | 499994 |
| Wiederholt platzierte Fenster und Türen | 30.720 | 142.400 |
| Verglasungen in jeder Stufe | 15.360 | 71.200 |
| Teilkörper vor Sichttest bei voller Detaillierung | 803.616 | 3.721.475 |
| Teilkörper vor Sichttest aus der Ferne | 665.376 | 3.080.675 |
| In der Übersicht übersprungene Teilkörper | 138.240 | 640.800 |
| Unterschiedliche Mengen beim Annähern | 4 | 4 |
| Treffer auf das Zielfenster | 128 / 128 | 128 / 128 |
| Größte Abweichung der Zielmitte | 0,00734 px | 0,00725 px |
| Trefferberechnung p95 | 12,51 ms | 36,04 ms |
| Trefferberechnung Maximum | 25,91 ms | 52,25 ms |
| Unterschiedliche Pixel am Anschluss | 0 | 0 |
| Geometrie neu geladen im Zoom | 0 | 0 |

## Zoom und Auswahl

Die Fahrt nähert sich von 1 auf 64 physikalische Bildpunkte pro Meter mit zehn Schritten je Verdopplung. Bei 180 px/m erfolgt der Detailvergleich. Danach folgen dieselben 61 Zwischenstände in umgekehrter Richtung. Vergleichsbilder, erneutes Umschalten und die Ausgangsansicht ergänzen die Reihe auf 128 Zustände. Die [unabhängige Prüfung](Pruefen.py) prüft die CRC der Ausschnitte, echte Farbunterschiede, Kontinuität der Mengen, Messpunkte und Kennung des getroffenen Fensters.

Bei beiden Modellen bleiben die Endpunkte des 2,25 m breiten Fensters in allen Zuständen gleich. Die beiden Richtungen unterscheiden sich an 14 Zwischenständen. Ursache sind die 0,56 px zum Einblenden und 0,38 px zum Ausblenden. Die Nahansicht (`0.9.9-Komplex-Detail-01/Anschluss.png`, lokal) wurde im mittleren 620 × 448 px großen Ausschnitt sowohl mit allen Details (`0.9.9-Komplex-Detail-01/AnschlussVoll.png`, lokal) als auch nach erneuter Automatik verglichen. In der Ferne (`0.9.9-Komplex-Detail-01/Campus.png`, lokal) ändern sich im selben Ausschnitt gegenüber der vollen Auflösung (`0.9.9-Komplex-Detail-01/CampusVoll.png`, lokal) 12.004 Pixel, im Büropark 8.564. Vor- und Rückfahrt enden wieder beim gleichen Bild.

Die Auswahl ist eine geometrische Prüfung mit der CPU an den Originalmaßen. Das Ergebnis misst weder eine GPU-Kennungsabfrage noch die Zeit bis zur tatsächlichen Ausgabe des Monitors. Die Testreihe verwendet einen orthogonalen Blick auf die Fassaden des synthetischen Büroparks. Verdeckungen bei anderen Objektklassen und die manuelle Wahl von Fangpunkten im Schnitt erhalten eigene Prüfungen.

## Einzelne Modelländerung

Die getrennte Wiederholungsprüfung unter GPU-05 verschiebt dasselbe Fenster um 125 mm. Das sichtbare Bild bewegt sich in beiden Modellen um 23 px, erwartet sind 22,62 px. Nach der Änderung entspricht das Bild im geprüften Bereich dem vollständigen Neuaufbau. Je nach markiertem Zustand werden 1.356 oder 1.644 Byte neu übertragen.

| Modell und Zustand | Änderungen | Zeichenaufruf p95 | Höchster Wert | Folgender Aufruf p95 |
|---|---:|---:|---:|---:|
| Büropark (`../GPU-05/0.9.9-XXL-Frei-03/Gegenrechnung.json`, lokal) | 33 | 25,81 ms | 27,84 ms | 29,00 ms |
| Büropark markiert (`../GPU-05/0.9.9-XXL-Markiert-02/Gegenrechnung.json`, lokal) | 33 | 18,81 ms | 19,82 ms | 22,18 ms |
| Komplexmodell (`../GPU-05/0.9.9-Komplex-Frei-02/Gegenrechnung.json`, lokal) | 33 | 37,04 ms | 38,37 ms | 39,65 ms |
| Komplexmodell markiert (`../GPU-05/0.9.9-Komplex-Markiert-02/Gegenrechnung.json`, lokal) | 33 | 46,12 ms | 46,39 ms | 48,69 ms |

Alle 132 Änderungen gelangten innerhalb von 50 ms bis zum Zeichenaufruf. Bis zum folgenden Aufruf wurde einmal ein Wert von 54,77 ms gemessen. Der vollständige Neuaufbau als Gegenprobe dauerte am Komplexmodell 7,60 bis 8,33 Sekunden.

## Bewegte Ansicht

Fahrten mit in der Zeit fortschreitender Kamera und die Auswahl bei festen Zoomstufen werden getrennt ausgewertet. Für die bewegte Ansicht prüft [Bildzeiten.py](Bildzeiten.py) die Rohintervalle, die Bildzahl, den Raumbezug und die Fensteraufnahmen. Median und p95 sind Rangwerte der Einzelintervalle, die mittlere Bildrate ist die Bildzahl geteilt durch die Dauer der jeweiligen Fahrt.

Am 13. Dezember 2026 liefen zwei Durchgänge mit je vier Fahrten über acht Sekunden und 500.000 Fachobjekten bei 1920 × 1200 px. In Reihe 41 (`Bildzeiten-0.9.9-41.json`, lokal) lief gleichzeitig der Compiler für den Profilkörper-Test. Die Wiederholung 42 (`Bildzeiten-0.9.9-42.json`, lokal) folgte um 10.52 Uhr Ortszeit auf demselben PC ohne diesen Compilerlauf. Weitere Last auf dem PC blieb unkontrolliert. Raum öffnet den Blick ins oberste Geschoss und fährt zum Zielfenster. Gesamt zeigt das komplette Modell und vergrößert den Bildausschnitt um den Mittelpunkt.

| Reihe | Ansicht | Bilder | Median Bilder/s | Mittel Bilder/s | p95 ms | Maximum ms | Intervalle über 20 ms |
|---|---|---:|---:|---:|---:|---:|---:|
| 41 | Raum · Übersicht | 481 | 60,32 | 60,05 | 21,39 | 29,23 | 47 |
| 41 | Raum · Zoom | 482 | 59,97 | 60,24 | 19,61 | 24,94 | 17 |
| 41 | Gesamt · Übersicht | 481 | 61,07 | 60,11 | 21,81 | 37,76 | 54 |
| 41 | Gesamt · Zoom | 483 | 59,98 | 60,30 | 19,17 | 27,90 | 12 |
| 42 | Raum · Übersicht | 480 | 61,26 | 59,86 | 22,88 | 31,11 | 66 |
| 42 | Raum · Zoom | 483 | 60,03 | 60,29 | 20,36 | 24,72 | 30 |
| 42 | Gesamt · Übersicht | 482 | 60,87 | 60,17 | 22,33 | 34,61 | 66 |
| 42 | Gesamt · Zoom | 444 | 59,62 | 55,42 | 29,78 | 65,36 | 95 |

Alle acht Fahrten liefen ohne neue Geometrieübertragung und ohne CPU-Vorschaubild. Der maximale beobachtete Arbeitsspeicher der Prozesse betrug knapp 1,23 GiB. Nur zwei von acht Fahrten erreichten das Entwicklungsziel von höchstens 20 ms beim 95. Perzentil. Ein Zusammenhang mit der Compilerlast lässt sich aus dem Vergleich nicht ableiten. Die Intervalle messen die Zeichenaufrufe der Anwendung. Die Latenz zwischen Mausbewegung und physischer Bildausgabe ist damit noch offen.

## Wiederholen

Die Prüfaufrufe gehören zum lokalen Entwicklungsstand. Die Fensteraufnahme verwendet das Windows-Programm am PC. Bei der Wiederholung jeweils den neu erzeugten Unterordner für die Nachprüfung wählen. Der Python-Prüfer braucht NumPy und OpenCV zum Lesen der PNG-Dateien.

```powershell
.\KIONOV-plan-0.9.9-Baugrund.exe --gpu-detail
.\KIONOV-plan-0.9.9-Baugrund.exe --gpu-detail-komplex
python .\Test\GPU-04\Pruefen.py 0.9.9-XXL-Detail-02 0.9.9-Komplex-Detail-01
.\Test\GPU-04\Bildzeiten.ps1 -Reihe 43
python .\Test\GPU-04\Bildzeiten.py 0.9.9-43
```

[Bedienung](Detailstufen.md) · Rohdaten Büropark (`0.9.9-XXL-Detail-02/Messung.json`, lokal) · Rohdaten Komplexmodell (`0.9.9-Komplex-Detail-01/Messung.json`, lokal) · [Änderungsprüfung](../GPU-05/Pruefbericht.md)
