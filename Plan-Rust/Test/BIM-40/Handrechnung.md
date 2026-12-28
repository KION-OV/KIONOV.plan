# BIM-40 · Handrechnung zur Reihe aus drei Häusern

Aufgestellt am 28. Dezember 2026 vor dem ersten Programmlauf. Alle Werte folgen aus den Eingaben, keiner stammt aus dem Programm.

## Eingaben

| Angabe | Wert |
|---|---|
| Hausaußenmaß | 6,00 × 10,00 m |
| Außenwände | 0,30 m |
| Schale der Haustrennwand | 0,175 m |
| Gebäudefuge | 0,040 m |
| Geschosse | EG licht 2,60 m, OG licht 2,50 m |
| Platten EG und OG | Rohdecke 0,22 m, Bodenaufbau 0,11 m |
| Dachplatte | 0,20 m |
| Innenwand quer, je Geschoss | Achse y = 5,00 m, 0,12 m |
| Öffnungen EG | Haustür 1,00 × 2,10 m vorn, Fenster 2,00 × 1,40 m hinten, Innentür 0,90 × 2,10 m |
| Öffnungen OG | Fenster 1,20 × 1,40 m vorn, Fenster 2,00 × 1,40 m hinten, Innentür 0,90 × 2,10 m |
| Haus 1 | Bezugshaus, Trennwand rechts |
| Haus 2 | gespiegelt, 0,40 m höher, Trennwand links und rechts |
| Haus 3 | wie Haus 1, Höhe 0, Trennwand links |

Mengenregel des Programms: Wandachse × Höhe abzüglich Öffnungen, ohne Stoßkorrektur. Plattenkontur auf den Wandachsen. Die Außenflucht der Häuser bleibt beim Wechsel der Schalendicke stehen.

## Lage

Achsabstand der Häuser 6,00 + 0,04 = 6,04 m. Haus 2 liegt bei x = 6,04 m, Haus 3 bei x = 12,08 m. Die Reihe ist 3 × 6,00 + 2 × 0,04 = 18,08 m lang.

## Achslängen

| | Haus 1 und 3 | Haus 2 |
|---|---:|---:|
| Front, Rückwand, Innenwand | 6,00 − 0,15 − 0,0875 = 5,7625 m | 6,00 − 2 × 0,0875 = 5,825 m |
| Seitenwände | 10,00 − 0,30 = 9,70 m | 9,70 m |

## Wände in m³

| Wand | Haus 1 und 3 | Haus 2 |
|---|---:|---:|
| EG vorn, 0,30 | (14,9825 − 2,10) × 0,30 = 3,86475 | (15,145 − 2,10) × 0,30 = 3,9135 |
| EG hinten, 0,30 | (14,9825 − 2,80) × 0,30 = 3,65475 | (15,145 − 2,80) × 0,30 = 3,7035 |
| EG Giebelwand, 0,30 | 25,22 × 0,30 = 7,566 | – |
| EG Schalen, 0,175 | 25,22 × 0,175 = 4,4135 | 2 × 4,4135 = 8,827 |
| EG innen, 0,12 | (14,9825 − 1,89) × 0,12 = 1,5711 | (15,145 − 1,89) × 0,12 = 1,5906 |
| OG vorn, 0,30 | (14,40625 − 1,68) × 0,30 = 3,817875 | (14,5625 − 1,68) × 0,30 = 3,86475 |
| OG hinten, 0,30 | (14,40625 − 2,80) × 0,30 = 3,481875 | (14,5625 − 2,80) × 0,30 = 3,52875 |
| OG Giebelwand, 0,30 | 24,25 × 0,30 = 7,275 | – |
| OG Schalen, 0,175 | 24,25 × 0,175 = 4,24375 | 2 × 4,24375 = 8,4875 |
| OG innen, 0,12 | (14,40625 − 1,89) × 0,12 = 1,50195 | (14,5625 − 1,89) × 0,12 = 1,5207 |
| **Summe** | **41,39055** | **35,4363** |

Alle drei Häuser zusammen 2 × 41,39055 + 35,4363 = **118,2174 m³**.

## Platten

| | Haus 1 und 3 | Haus 2 | Alle |
|---|---:|---:|---:|
| Eine Platte | 5,7625 × 9,70 = 55,89625 m² | 5,825 × 9,70 = 56,5025 m² | |
| Drei Platten | 167,68875 m² | 169,5075 m² | 504,885 m² |
| Volumen × (0,22 + 0,22 + 0,20) | 35,7736 m³ | 36,1616 m³ | 107,7088 m³ |

## Räume

Je Geschoss zwei Räume, je 4,64 m tief (4,94 − 0,30 und 9,70 − 5,06).

| | Haus 1 und 3 | Haus 2 | Alle |
|---|---:|---:|---:|
| Lichte Breite | 5,7625 − 0,15 − 0,0875 = 5,525 m | 5,825 − 0,175 = 5,65 m | |
| Ein Raum | 25,636 m² | 26,216 m² | |
| Vier Räume | 102,544 m² | 104,864 m² | 309,952 m² |

## Öffnungen

Je Haus 3 Türen und 3 Fenster, 2,10 + 2,80 + 1,89 + 1,68 + 2,80 + 1,89 = 13,16 m². Alle Häuser 9 Türen, 9 Fenster und 39,48 m².

## Gebäudefuge

Haus 1 reicht von −0,33 m (Unterkante Bodenplatte) bis 2,93 + 2,50 + 0,20 = 5,63 m. Haus 2 reicht von 0,07 m bis 6,03 m.

| | Je Fuge | Beide Fugen |
|---|---:|---:|
| Länge | 10,00 m | 20,00 m |
| Höhe mit beiden Schalen | 5,63 − 0,07 = 5,56 m | |
| Fläche | 55,60 m² | 111,20 m² |
| Volumen | 55,60 × 0,04 = 2,224 m³ | 4,448 m³ |

Unten steht Haus 1 und 3 je 0,40 m allein, oben Haus 2.

## Raumhülle, vorderer Raum an der Trennwand

Breite der Wandfläche auf der Achse 5,00 − 0,15 = 4,85 m. Beheizt gilt der Bereich von OK Fertigboden EG bis zur lichten Oberkante OG, bei Haus 1 von 0 bis 5,43 m und bei Haus 2 von 0,40 bis 5,83 m.

| Raum | Wandfläche | Zum beheizten Nachbarhaus | An Außenluft |
|---|---:|---:|---:|
| Haus 1 EG | 12,61 m² | 4,85 × 2,20 = 10,67 m² | 1,94 m² |
| Haus 1 OG | 12,125 m² | 12,125 m² | 0 |
| Haus 2 EG, je Seite | 12,61 m² | 12,61 m² | 0 |
| Haus 2 OG, je Seite | 12,125 m² | 4,85 × 2,10 = 10,185 m² | 1,94 m² |

## Änderung an einem Haus

Die Haustür von Haus 2 wird 1,10 statt 1,00 m breit. Der Abzug wächst um 0,10 × 2,10 = 0,21 m², das Wandvolumen von Haus 2 sinkt um 0,063 auf 35,3733 m³, die Summe auf 118,1544 m³. Haus 1 und 3 bleiben gleich. Nach der Rücknahme gelten wieder 35,4363 und 118,2174 m³, ebenso nach dem erneuten Öffnen.

## IFC

Ein Projekt, ein Grundstück, drei `IfcBuilding`, sechs Geschosse, 30 Wände, 18 Öffnungen und zwei Fugen als eigene Bauteile. Haus 2 liegt bei (6,04 | 0 | 0,40), Haus 3 bei (12,08 | 0 | 0).
