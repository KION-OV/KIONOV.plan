# LAND-03 · Handrechnung

Vor der Umsetzung festgelegt, 28. Dezember 2026. Alle Flurstücke, Höhen und Quellen sind erfunden. Die Sollwerte stammen aus dieser Rechnung und nicht aus dem Programm.

Ausgang ist [Flurstuecke.geojson](Flurstuecke.geojson) in EPSG:25832. Die Rechnung verwendet Ost und Nord ab 680000 / 5150000 in Metern.

## Flächen im Kataster

| Flurstück | Ecken | Rechnung | Fläche |
| --- | --- | --- | ---: |
| 201/1 | (0, 0) (24, 0) (24, 30) (0, 26) | 24 · (26 + 30) / 2 | 672 m² |
| 201/2 | (24, 0) (54, 0) (54, 34) (24, 30), Innenring 6 × 6 | 30 · (30 + 34) / 2 − 36 | 924 m² |
| 201/3 | Enklave (36, 12) bis (42, 18) | 6 · 6 | 36 m² |
| 202 | Nordnachbar bis Nord 60 | 54 · 60 − (672 + 960) | 1.608 m² |
| 200 | Westnachbar 20 × 26 | 20 · 26 | 520 m² |
| 203 | Straße 54 × 8 | 54 · 8 | 432 m² |

## Verbinden und trennen

201/1 und 201/2 werden zu V1.

| Größe | Rechnung | Sollwert |
| --- | --- | ---: |
| Fläche V1 | 672 + 924 | 1.596 m² |
| Innenring | bleibt | 1 Ring, 36 m² |
| Außengrenze | (0, 0) (24, 0) (54, 0) (54, 34) (24, 30) (0, 26) | 6 Grenzpunkte |
| Länge der Außengrenze | 54 + 34 + √(30² + 4²) + √(24² + 4²) + 26 | 168,597 m |
| Gemeinsame Grenze, entfällt | Ost 24 von Nord 0 bis 30 | 30 m |

Der Grenzpunkt (24, 0) liegt auf einer geraden Strecke. Er bleibt trotzdem erhalten, weil er ein vermarkter Punkt sein kann. Nach dem Trennen müssen 201/1 und 201/2 Punkt für Punkt dem Kataster gleichen.

## Teilung als Entwurf

V1 wird entlang Ost 30 geteilt. Die Linie trifft die Nordgrenze bei Nord 30 + 4 · 6 / 30 = 30,8.

| Teil | Rechnung | Sollwert |
| --- | --- | ---: |
| West | 672 + 6 · (30 + 30,8) / 2 | 854,4 m² |
| Ost | 24 · (30,8 + 34) / 2 − 36 | 741,6 m² |
| Summe | | 1.596 m² |

## Gemeinsamen Grenzpunkt versetzen

(24, 30) rückt im Entwurf auf (24, 31). Der Punkt gehört zu drei Flurstücken.

| Flurstück | Rechnung | Sollwert |
| --- | --- | ---: |
| 201/1 | 24 · (26 + 31) / 2 | 684 m² |
| 201/2 | 30 · (31 + 34) / 2 − 36 | 939 m² |
| 202 | 1.608 − 12 − 15 | 1.581 m² |
| Summe | vorher und nachher | 3.204 m² |

## Grenzpunkte prüfen

- (24, 0) liegt auf der Grenze der Straße 203, dort fehlt ein Grenzpunkt. Das ist die einzige solche Stelle an 201/1 und 201/2.
- Rückt derselbe Punkt nur bei 202 auf (24,03, 30), klafft die Grenze dort um 3,0 cm.

## Buchfläche

Der Abbildungsfaktor bei Ost 680000 beträgt 0,9996 · (1 + 180072² / (2 · 6379600²)), rund 0,999998. Aus 672 m² im Gitter werden 672,00 m² in der Örtlichkeit. Eine Buchfläche von 672 m² passt, bei 675 m² fehlen 3,00 m².

## Nachbarhöhen

Erfundenes Höhensystem „Musterhöhe“, Stand 2026-11-03.

| Gebäude | Ecken | Gelände | Traufe | Oberster Punkt |
| --- | --- | ---: | ---: | ---: |
| Nachbarhaus 200 | (−12, 8) bis (−4, 18) | 100,40 m | 106,40 m | 109,00 m |
| Nachbarhaus 202 | (10, 36) bis (20, 44) | 101,20 m | 107,40 m | 110,15 m |

## Abnahme

Zwei Flurstücke mit Innenring verbinden, als Datei weitergeben, wieder einlesen und trennen. Danach stimmen Grenzverlauf, Fläche, Quelle mit Prüfsumme und Nachbarhöhen ohne jede Abweichung mit dem Ausgang überein.
