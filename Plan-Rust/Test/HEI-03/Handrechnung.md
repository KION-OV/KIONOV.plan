# HEI-03 · Handrechnung zur Fußbodenheizung

Festgelegt vor dem Programm. Alle Maße, Temperaturen und Stoffwerte sind frei gewählt und stehen für kein Projekt, kein Produkt und keine Norm.

## Grundriss

Lichte Maße, Wände 0,20 m dick, Raumhöhe 2,50 m.

| Raum | x | y | Fläche |
|---|---|---|---|
| Wohnraum | 0,00 bis 8,00 | 0,00 bis 5,00 | 40,00 m² |
| Bad | 8,20 bis 11,20 | 0,00 bis 2,50 | 7,50 m² |
| Flur | 8,20 bis 11,20 | 2,70 bis 5,00 | 6,90 m² |

Randabstand überall 0,10 m, auch um feste Einbauten. Die Tür zwischen Flur und Bad reicht von x = 9,20 bis 10,10.

## So wird verlegt

Das Rohr läuft als geschlossene Schleife um Felder mit der doppelten Weite des Verlegeabstands. Für N Felder gilt:

- belegte Fläche = N · (2 · VA)²
- Rohr im Feld = 4 · N · VA
- Kreislänge = Rohr im Feld + 2 · Anbindung

Rohr mal Verlegeabstand ergibt also wieder die belegte Fläche. Ein Feld zählt nur, wenn es ganz in der belegbaren Fläche liegt.

## Bad mit Dusche

Dusche 0,95 × 0,95 m in der Ecke oben rechts, Verlegeabstand 0,10 m, Feldweite 0,20 m.

| Schritt | Rechnung | Ergebnis |
|---|---|---|
| Fläche ohne Randstreifen | 2,80 × 2,30 | 6,44 m² |
| Dusche mit Abstand, darin | 0,95 × 0,95 | 0,9025 m² |
| Belegbar | 6,44 − 0,9025 | 5,5375 m² |
| Felder je Reihe | 2,80 / 0,20 | 14 |
| Reihen | 2,30 / 0,20 = 11,5 | 11 |
| Durch die Dusche verdeckt | 5 Spalten × 5 Reihen | 25 |
| Felder | 14 · 11 − 25 | **129** |
| Belegt | 129 · 0,04 | **5,16 m²** |
| Rohr im Feld | 4 · 129 · 0,10 | **51,60 m** |

Der Verteiler steht im Flur bei (10,70 | 5,00). Der Anschluss liegt 5 cm davor. Der Weg führt an der Türecke (10,10 | 2,70) vorbei zum untersten Rohr bei y = 2,30:
0,05 + √(0,60² + 2,25²) + 0,40 = 2,7786 m. Kreislänge 51,60 + 2 · 2,7786 = **57,157 m**.

## Wohnraum mit Kücheninsel

Insel 2,40 × 0,90 m, Mitte bei (4,00 | 2,50), Verlegeabstand 0,15 m, Feldweite 0,30 m, größte Kreislänge 100 m.

| Schritt | Rechnung | Ergebnis |
|---|---|---|
| Fläche ohne Randstreifen | 7,80 × 4,80 | 37,44 m² |
| Insel mit Abstand | 2,60 × 1,10 | 2,86 m² |
| Belegbar | 37,44 − 2,86 | 34,58 m² |
| Raster | 26 × 16 | 416 |
| Durch die Insel verdeckt | 10 × 4 | 40 |
| Felder | 416 − 40 | **376** |
| Belegt | 376 · 0,09 | **33,84 m²** |
| Rohr im Feld | 4 · 376 · 0,15 | **225,60 m** |

**Kreise:** Ein oder zwei Kreise wären länger als 100 m. Bei drei Kreisen muss der mittlere eine volle Spalte neben der Insel enthalten, sonst zerfiele er in zwei Teile. Die kleinste größte Gruppe hat dann 136 Felder: 112, 136 und 128. Das sind **67,20 m, 81,60 m und 76,80 m** im Feld.

**Anbindung** vom Verteiler in der Wand bei (4,00 | 0,00), Anschluss 5 cm davor:

| Kreis | Anbindung | Kreislänge |
|---|---|---|
| Mitte, 136 Felder | 0,175 m | **81,950 m** |
| Seite, 128 Felder | 0,05 + √(1,575² + 0,20²) = 1,6376 m | **80,075 m** |
| Seite, 112 Felder | 0,05 + √(1,875² + 0,20²) = 1,9356 m | **71,071 m** |

**Mit Bewegungsfuge:** Ist ein Estrichfeld höchstens 6,00 m lang, teilt eine Fuge den Raum bei x = 4,00. Je Seite bleiben 13 · 16 − 5 · 4 = 188 Felder, zusammen wieder 376. Ein Kreis je Seite hätte 112,80 m. Es werden je zwei Kreise mit 96 und 92 Feldern, also 57,60 m und 55,20 m.

**Verschobene Wand:** Rückt die Wand zum Bad um 0,50 m nach links, bleiben 7,50 m Raumlänge. 24 Spalten zu 16 Reihen ergeben 384 Felder. Am günstigsten beginnt das Raster rechts, dann verdeckt die Insel 9 · 4 = 36. Es bleiben **348** Felder, 31,32 m² und 208,80 m Rohr.

## Leistung

Mittlere Übertemperatur Δθ = (θV − θR) / ln((θV − θi) / (θR − θi)). Die Wärme geht durch vier Widerstände in Reihe und den Übergang an der Oberfläche:

- Estrich über der Rohrachse: (d_E − d_a / 2) / λ_E
- Belag: Σ d / λ
- Rohrlage: VA · ln(VA / (π · d_a)) / (2π · λ_E)
- Rohrwand: VA · ln(d_a / d_i) / (2π · λ_R)
- Oberfläche: q = 8,92 · (θF − θi)^1,1

Gesucht ist q aus (q / 8,92)^(1/1,1) + q · R = Δθ. Rohr 16 × 2 mm mit λ 0,35, Estrich mit λ 1,2, Fliesen mit λ 1,0, Parkett mit λ 0,2.

| Größe | Bad 35/30 °C | Bad 45/40 °C | Wohnraum 35/28 °C |
|---|---|---|---|
| Raum | 24 °C | 24 °C | 20 °C |
| Estrich / Belag | 65 mm / Fliesen 15 mm | wie links | 70 mm / Parkett 15 mm |
| R in m²K/W | 0,084705 | 0,084705 | 0,168040 |
| Δθ in K | 8,248977 | 18,386834 | 11,135704 |
| q in W/m² | 45,478619 | 105,513382 | 41,953682 |
| Boden in °C | 28,3967 | **33,4494** | 24,0858 |
| belegt in m² | 5,16 | 5,16 | 33,84 |
| Leistung in W | **234,67** | siehe unten | **1419,71** |

**Grenzfall Oberflächentemperatur:** Im Bad sind hier 33 °C als zulässig eingetragen. Bei 45/40 °C würde der Boden 33,45 °C warm. Angerechnet wird nur bis 33 °C: q = 8,92 · 9^1,1 = 100,0073 W/m², das sind **516,04 W** statt 544,45 W.

## Heizlast der beiden Räume

Nach den Regeln aus HEI-01: außen −12 °C, unter dem Boden 8 °C, Flur 20 °C, Luftwechsel 0,5 je Stunde, Luft 0,35 Wh/(m³K). U-Werte: Außenwand 0,25, Innenwand 1,5, Tür 2,0, Dach 0,2, Boden 0,3.

| Anteil | Wohnraum | Bad |
|---|---|---|
| Außenwand | 21,6 · 2,5 · 0,25 · 32 = 432,0 | 5,9 · 2,5 · 0,25 · 36 = 132,75 |
| Dach | 40 · 0,2 · 32 = 256,0 | 7,5 · 0,2 · 36 = 54,0 |
| Boden | 40 · 0,3 · 12 = 144,0 | 7,5 · 0,3 · 16 = 36,0 |
| Zwischen Wohnraum und Bad | 2,7 · 2,5 · 1,5 · (−4) = −40,5 | +40,5 |
| Zum Flur | 0 | 6,2 · 1,5 · 4 + 1,8 · 2,0 · 4 = 51,6 |
| Luft | 100 · 0,5 · 0,35 · 32 = 560,0 | 18,75 · 0,5 · 0,35 · 36 = 118,125 |
| **Summe in W** | **1351,5** | **432,975** |

**Deckung:** Im Wohnraum bleiben 1419,71 − 1351,50 = **68,21 W** Reserve. Im Bad fehlen bei 35/30 °C 432,975 − 234,67 = **198,31 W**. Bei 45/40 °C reicht es mit 516,04 − 432,975 = 83,06 W Reserve, aber nur an der Grenze der Bodentemperatur.
