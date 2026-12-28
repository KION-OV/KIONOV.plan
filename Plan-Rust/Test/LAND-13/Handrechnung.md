# LAND-13 · Handrechnung und Prüfblatt

Vor der Umsetzung festgelegt, 28. Dezember 2026. Grundstück, Höhen, Quellen und Luftbild sind frei erfunden. Ost und Nord zählen ab 680000 / 5150000. Das Grundstück ist der Prüffall aus [LAND-03](../LAND-03/Handrechnung.md), das Gelände der aus [LAND-04](../LAND-04/Handrechnung.md).

Lokale Meter: Die Lage hat ihren Ursprung in Ost 0 / Nord 0 und ist nicht gedreht. Damit gilt X = Ost und Y = −Nord. Projekt-Null liegt auf 100,50 m.

## 1 Luftbild mit gedrehter Nordrichtung

| Angabe | Wert |
| --- | --- |
| Bildgröße | 400 × 300 Pixel |
| Maßstab und Auflösung | 1 : 500 bei 127 dpi |
| Linke obere Bildecke | Ost 10, Nord 40 |
| Bild oben zu Gitternord | arctan(3/4) = 36,8698976458° im Uhrzeigersinn |

Meter je Pixel: 500 · 0,0254 / 127 = 0,100 m.

Sinus 0,6 und Kosinus 0,8. Bild oben zeigt nach (0,6 / 0,8), Bild rechts nach (0,8 / −0,6), jeweils Ost / Nord. Pixel zählen von der linken oberen Bildecke nach rechts (u) und nach unten (v).

| Punkt | u / v | Rechnung | Ost | Nord |
| --- | --- | --- | --- | --- |
| P1 | 100 / 50 | (10 / 40) + 10 · (0,8 / −0,6) − 5 · (0,6 / 0,8) | 15,00 | 30,00 |
| P2 | 300 / 200 | (10 / 40) + 30 · (0,8 / −0,6) − 20 · (0,6 / 0,8) | 22,00 | 6,00 |

Gegenprobe ohne Bildlage: Im Bild liegen P1 und P2 √(200² + 150²) = 250 Pixel auseinander, das sind 25,00 m. Im Gitter sind es √(7² + 24²) = 25,00 m.

Ecken im Uhrzeigersinn ab links oben: (10 / 40), (42 / 16), (24 / −8), (−8 / 16).

Das Prüfbild ist weiß. Um P1 liegt ein rotes, um P2 ein blaues Quadrat mit 8 × 8 Pixeln. Beide Farben müssen im geladenen Bild an diesen Pixeln und im Lageplan an diesen Gitterpunkten erscheinen. Auf 200 Pixel Breite verkleinert, liegen sie bei 50 / 25 und 150 / 100, die Gitterpunkte bleiben gleich.

## 2 Nachbargebäude mit belegter Höhe

Nachbarhaus 200 aus LAND-03, Ost −12 bis −4, Nord 8 bis 18. Gelände 100,40 m, Traufe 106,40 m, First 109,00 m.

| Größe | Rechnung | Wert über Projekt-Null |
| --- | --- | --- |
| Gelände laut Quelle | 100,40 − 100,50 | −0,10 m |
| Traufe | 106,40 − 100,50 | 5,90 m |
| First | 109,00 − 100,50 | 8,50 m |
| Tiefstes Gelände an den Ecken | 100 + 0,05 · (−12) = 99,40; 99,40 − 100,50 | −1,10 m |

Der Körper reicht bis zum tiefsten Geländepunkt an seinen Ecken, damit er am Hang nicht schwebt. Er steht auf X −12 bis −4 und Y −18 bis −8.

Rauminhalt des geschlossenen Körpers: 8 · 10 · (8,50 + 1,10) = 768,0 m³.

## 3 Baum ohne Höhenangabe

Birke auf Ost 40, Nord 20, ohne jede Höhe.

| Größe | Rechnung | Wert über Projekt-Null |
| --- | --- | --- |
| Fuß auf dem Gelände | 100 + 0,05 · 40 = 102,00; 102,00 − 100,50 | 1,50 m |
| Höhe | Annahme für die Darstellung | 8,00 m |
| Krone oben | 1,50 + 8,00 | 9,50 m |

Lokal X 40, Y −20. Der Baum ist in 3D blassgelb, die Legende zählt eine angenommene Höhe, im Lageplan steht „Höhe offen“. Im Projekt bleibt die Höhe leer.

Zum Vergleich die Linde mit belegter Höhe: X 46, Y −26, Fuß 102,30 − 100,50 = 1,80 m, oben 114,00 − 100,50 = 13,50 m.

## 4 Gebäude ohne Höhe außerhalb des Geländes

Schuppen auf Ost 62 bis 66, Nord 0 bis 4. Das Gelände endet bei Ost 60 mit 103,00 m. Der nächste Randpunkt gibt den Fuß: 103,00 − 100,50 = 2,50 m. Höhe angenommen 6,00 m, oben 8,50 m.

## 5 Gleiche Stelle in Lageplan und 3D

Für jedes Objekt gilt: Gitterkoordinate im Lageplan = Lage der lokalen Koordinate des 3D-Körpers, Abweichung höchstens 1 mm. Das gilt auch mit gedrehter Lage. Dafür wird die Lage auf Ursprung Ost 10 / Nord 5 und 30° gedreht gesetzt. Birke: Δ = (30 / 15). Lokal X = 30 · cos 30° + 15 · sin 30° = 33,481 m. Y nach unten = 30 · sin 30° − 15 · cos 30° = 2,010 m.

## 6 Ausgeblendete Ebene

Mit ausgeblendeter Ebene „Nachbargebäude“ fehlen beide Häuser im Lageplan und in 3D. Straße, Bäume und Bach bleiben. Ein ausgeblendetes Luftbild wird weder geladen noch gezeichnet. Ein- und Ausblenden ist ein Rücknahmeschritt.

## 7 OSM-Auszug

[Umgebung.osm](Umgebung.osm) enthält ein Gebäude, eine Straße, einen Bach, zwei Bäume und eine Straßenlaterne.

| Prüfung | Soll |
| --- | --- |
| Ebenen | je eine für Straßen, Nachbargebäude, Bäume und Gewässer |
| Bäume | 2, die Laterne ist keiner |
| Lage | Baum 2 hat dieselbe Länge und Breite wie eine Hausecke, also dieselbe Gitterkoordinate |
| Höhe | Baum 1 nennt 12 m über Boden. PLAN speichert absolute Höhen, deshalb bleibt die Höhe offen und wird gemeldet |

## Vor dem ersten Vergleich festgelegt

1. Kein Sollwert stammt aus dem Programm.
2. Die Kamera richtet sich nach dem eigenen Modell. Die Umgebung verändert den Bildausschnitt nicht.
3. Ein Bild mit falscher Prüfsumme oder anderer Pixelzahl wird nicht gezeigt.
4. Alte Projekte ohne Umgebung ergeben dieselbe 3D-Szene wie bisher.
