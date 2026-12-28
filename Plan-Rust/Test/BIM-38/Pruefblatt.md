# BIM-38 · Prüfblatt

Festgelegt vor dem ersten Vergleich mit dem Programm. Die Werte stammen aus
[Handrechnung.py](Handrechnung.py), das keine Zeile des Programms verwendet.
Haus und Maße sind frei erfunden.

## Ausgangslage

Haus 10,00 × 8,00 m außen, Außenwände 0,40 m, lichte Höhe 2,80 m, Flachdach.
Im Grundriss zeigt y nach unten. Norden liegt bei y = 0, Süden bei y = 8.
Der Eingang sitzt in der Nordwand.

| Bauteil | Eingaben |
|---|---|
| Vordach | 2,40 m breit, 1,20 m ausladend, 5° Gefälle nach außen, Unterkante an der Wand 2,40 m über dem Fußboden. Glas mit 3 Feldern, Sprossen und Randprofil 5 cm |
| Wintergarten | 4,00 m breit und 3,00 m tief ab Außenseite der Südwand. Wände 10 cm dick und 2,20 m hoch. Unterkante des Glasdachs an der Hauswand 2,65 m. 4 × 2 Felder, Sprossen 6 cm, Randprofil 8 cm. Bodenplatte 20 cm |
| Lichtband | 1,20 × 4,80 m im Flachdach. 4 Felder in der Länge, Sprossen und Randprofil 6 cm |

## Rechenweg

Ein Glasfeld der Breite B und Länge L in der Dachebene hat das Randprofil r
ringsum, n Felder in der Breite, m Felder in der Länge und Sprossen der
Ansichtsbreite s.

- Dachfläche = B · L
- Glas = (B − 2r − (n − 1)s) · (L − 2r − (m − 1)s)
- Rahmen = Dachfläche − Glas
- Sprossenlänge = (n − 1)(L − 2r) + (m − 1)(B − 2r − (n − 1)s)

Die Länge in der Dachebene folgt aus dem Satz des Pythagoras. Ein Giebeldreieck
über der Seitenwand hat ringsum 5 cm Rahmen. Sein Glas ist das ähnliche Dreieck
mit dem um 5 cm verkleinerten Inkreisradius.

## Sollwerte

| Nr. | Größe | Soll |
|---|---|---:|
| V1 | Vordach, Länge in der Dachebene | 1,204584 m |
| V2 | Vordach, Dachfläche | 2,891001 m² |
| V3 | Vordach, Glas | 2,430084 m² |
| V4 | Vordach, Rahmen und Sprossen | 0,460917 m² |
| V5 | Vordach, Sprossen | 2,209168 m |
| V6 | Vordach, Unterkante an der Vorderkante | 2,295014 m |
| V7 | Vordach, Regenfläche im Grundriss | 2,880000 m² |
| W1 | Wintergarten, Länge des Glasdachs | 3,033562 m |
| W2 | Wintergarten, Glasdach | 12,134249 m² |
| W3 | Wintergarten, Glas im Dach | 10,297638 m² |
| W4 | Wintergarten, Rahmen im Dach | 1,836611 m² |
| W5 | Wintergarten, Giebel je Seite | 0,675000 m² |
| W6 | Wintergarten, Glas je Giebel | 0,389745 m² |
| W7 | Wintergarten, Raumfläche | 11,020000 m² |
| W8 | Wintergarten, mittlere Raumhöhe | 2,432500 m |
| W9 | Wintergarten, Raumvolumen | 26,806150 m³ |
| W10 | Wintergarten, Bodenplatte | 12,000000 m² |
| W11 | Wintergarten, Glas der drei Wände | 16,926000 m² |
| W12 | Wintergarten, Rahmen der drei Wände | 5,074000 m² |
| L1 | Lichtband, Fläche | 5,760000 m² |
| L2 | Lichtband, Glas | 4,860000 m² |
| L3 | Lichtband, Rahmen und Sprossen | 0,900000 m² |
| L4 | Dachfläche 10 × 8 m ohne Lichtband, Dach ohne Gefälle | 74,240000 m² |
| L5 | Dieselbe Dachfläche in der Dachebene bei 2 % Gefälle | 74,255998 m² |

Vermerk vom 29. Dezember 2026: L5 kam nach dem ersten Testlauf dazu. Die
Ausgangslage nannte kein Gefälle, das Flachdach hat aber 2 %. In der Dachebene
gilt 10 · 8 · √(1 + 0,02²) − 1,20 · 4,80 = 74,255998 m². L4 bleibt der Wert
ohne Gefälle. Der Test vergleicht mit L5. Seine frühere Formel rechnete das
Gefälle falsch zurück und ergab 74,2423 m².

### Nach dem Verbreitern auf 5,00 m

| Nr. | Größe | Soll |
|---|---|---:|
| B1 | Glasdach | 15,167811 m² |
| B2 | Glas im Dach | 13,111200 m² |
| B3 | Rahmen im Dach | 2,056611 m² |
| B4 | Raumfläche | 13,920000 m² |
| B5 | Raumvolumen | 33,860400 m³ |
| B6 | Bodenplatte | 15,000000 m² |
| B7 | Glas der drei Wände | 18,876000 m² |
| B8 | Giebel je Seite, unverändert | 0,675000 m² |

Nach der Rücknahme gelten wieder W1 bis W12, ebenso nach Speichern und Öffnen.

### Raumhülle

Bauteile zwischen zwei Räumen rechnet die Raumhülle bis zu den Wandachsen,
Dächer über der lichten Raumfläche.

| Nr. | Größe | Soll |
|---|---|---:|
| H1 | Glasdach über dem Raum | 11,143285 m² |
| H2 | Hauswand zwischen Haus und Wintergarten | 10,335000 m² |
| H3 | Streifen der Hauswand über dem Glasdach, an Außenluft | 0,585000 m² |

Zulässige Abweichung: 0,00001 in der jeweiligen Einheit.
