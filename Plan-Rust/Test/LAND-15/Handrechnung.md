# LAND-15 · Handrechnung

Vor der Umsetzung festgelegt, 28. Dezember 2026. Alle Flurstücke, Höhen und Quellen sind erfunden. Die Sollwerte stammen aus dieser Rechnung und nicht aus dem Programm.

Ausgang ist der [Prüffall aus LAND-03](../LAND-03/Flurstuecke.geojson) in EPSG:25832. Ost und Nord zählen ab 680000 / 5150000 in Metern.

## Zwei Flurstücke mit Innenring

| Flurstück | Grenzpunkte (Ost, Nord) | Rechnung | Fläche |
| --- | --- | --- | ---: |
| 201/1 | (0, 0) (24, 0) (24, 30) (0, 26) | 24 · (26 + 30) / 2 | 672 m² |
| 201/2 | (24, 0) (54, 0) (54, 34) (24, 30) | 30 · (30 + 34) / 2 − 36 | 924 m² |
| Innenring von 201/2 | (36, 12) (36, 18) (42, 18) (42, 12) | 6 · 6 | 36 m² |

## Teilungsentwurf

201/2 wird bei Ost 48 von Süd nach Nord geteilt, die Linie läuft von (48, −1) bis (48, 40). Die Nordgrenze steigt auf 30 m um 4 m. Bei Ost 48 liegt sie auf Nord 30 + 4 · 24 / 30 = 33,2.

| Teil | Grenzpunkte (Ost, Nord) | Rechnung | Fläche |
| --- | --- | --- | ---: |
| T West | (24, 0) (48, 0) (48, 33,2) (24, 30), Innenring bleibt | 24 · (30 + 33,2) / 2 − 36 | 722,4 m² |
| T Ost | (48, 0) (54, 0) (54, 34) (48, 33,2) | 6 · (33,2 + 34) / 2 | 201,6 m² |
| Summe | | | 924 m² |

201/1 bleibt amtlich. 201/2 steht weiter als amtliches Flurstück in der Datei, denn das Kataster ändert sich durch einen Entwurf nicht.

## Werte in der Datei

| Angabe | Sollwert |
| --- | --- |
| Erster Grenzpunkt von 201/2 | Ost 680024, Nord 5150000, in dieser Reihenfolge |
| Punkt auf der neuen Grenze | Ost 680048, Nord 5150033,2 |
| Einheit | Meter. In DXF steht `$INSUNITS` auf 6. |
| Bezugssystem | EPSG:25832. Die Achsen sind Ost, dann Nord. |
| Linde, Punkt der Umgebung | Ost 680046, Nord 5150026, Gelände 102,30 m, oberster Punkt 114,00 m, „Musterhöhe“, Stand 2026-11-03 |

Amtlich sind sechs Flurstücke, dazu kommen zwei Entwürfe. Die Umgebung hat fünf Ebenen mit zusammen sechs Objekten: ein Weg, zwei Nachbarhäuser, ein Baum, ein Bach und ein Grenzpunkt.

## Vergleich

- Die Prüfung liest Koordinaten direkt aus dem Text der Datei, ohne den Leser von PLAN, und rechnet die Fläche mit der Gaußschen Trapezformel. Zulässig sind 0,1 mm je Grenzpunkt und 0,01 m² je Fläche.
- Nach dem Einlesen ist das Grundstück ohne jede Abweichung gleich dem Ausgang.
- Amtlich sind danach genau die sechs Flurstücke des Katasters. T West und T Ost sind Entwürfe aus 201/2.
- Vertauschte Achsen, eine andere Einheit, eine veränderte Fläche und ein zum amtlichen Flurstück umbenannter Entwurf werden abgewiesen.
