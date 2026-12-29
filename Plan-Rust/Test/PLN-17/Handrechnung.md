# PLN-17 · Handrechnung

Alle Werte sind vor dem ersten Programmlauf von Hand gerechnet. Kennungen wie `B1` stehen mit Toleranz im [Prüfblatt](Pruefblatt.csv). Weicht das Programm ab, wird die Ursache gesucht und nicht der Sollwert geändert.

Die Gebäude sind erfunden. Gefälle, Dicken und Maße sind frei gewählte Prüfwerte ohne Normbezug.

## 1 Erdgeschoss des Referenzwohnhauses

Neubau ohne den späteren Umbau. Höhen über ±0,00 = Oberkante Fertigfußboden Erdgeschoss, y zeigt im Plan nach unten.

### Räume

Außenwände 36 cm, Wand zum Flur 24 cm, übrige Innenwände 12 cm, Anbau 30 cm. Innenmaße in m:

| Raum | Länge × Breite | m² |
|---|---|---:|
| Nordwest | 5,76 × 3,20 | 18,4320 |
| Nordost | 3,76 × 3,20 | 12,0320 |
| Flur | 9,64 × 2,22 | 21,4008 |
| Südwest | 3,76 × 2,86 | 10,7536 |
| Südost | 5,76 × 2,86 | 16,4736 |
| Anbau | 3,67 × 3,70 | 13,5790 |
| **Summe (B5)** | | **92,6710** |

Die Treppenöffnung im Flur misst 3,51 × 1,10 = 3,8610 m² (B4). Dieselbe Öffnung liegt in der Decke über dem Erdgeschoss.

### Fußböden

| Raum | Aufbau | m² |
|---|---|---:|
| Nordwest, Südost | FB-01 Parkett auf Zementestrich | 18,4320 + 16,4736 = 34,9056 (B1) |
| Nordost, Flur | FB-02 Fliesen auf Zementestrich | 12,0320 + 21,4008 − 3,8610 = 29,5718 (B2) |
| Südwest, Anbau | offen | 10,7536 + 13,5790 = 24,3326 (B3) |

Probe: 34,9056 + 29,5718 + 24,3326 + 3,8610 = 92,6710 = B5.

**Raumbuch (B16).** Das Raumbuch führt seit PLN-08 den Boden, den es wirklich gibt, und zieht die Treppenöffnung ab: 92,6710 − 3,8610 = 88,8100 m². Vor dem Abzug steht dort B5. B16 kam nach dem ersten gemeinsamen Testlauf dazu. Vorher verglich der Test die Fläche nach Abzug mit B5.

**Belagswechsel (B6, B7).** Zwei Türen verbinden Parkett und Fliesen: Nordwest–Flur und Flur–Südost. An der Tür Nordost–Flur liegt beidseits FB-02, dort wechselt nichts. Zwei Türen führen zu einem Raum ohne Fußboden: Flur–Südwest und Südost–Anbau.

**Sockelleiste im Raum Südost (B8).** Umfang 2 × (5,76 + 2,86) = 17,240 m. Abzüge in Rohbaubreite: Hebeschiebetür 2,510 m, Tür zum Anbau 1,760 m, Innentür 0,885 m. Es bleiben 12,085 m.

**Höhen (B9, B10).** Fußbodenzone 0,11 m, Oberkante Rohboden −0,110 m. FB-01 hat 35 + 60 + 15 = 110 mm, FB-02 hat 30 + 65 + 15 = 110 mm. Beide enden auf ±0,000.

**Stufe (B15).** Heizestrich FB-04 hat 40 + 30 + 70 + 15 = 155 mm. Neben FB-02 entsteht eine Stufe von 155 − 110 = 45 mm.

### Gefälle zum Ablauf im Raum Nordost

Der Raum reicht von x = 6,06 bis 9,82 m und von y = 0,18 bis 3,38 m. Der Ablauf liegt in der Mitte bei 7,94 / 1,78 m. Der Raumrand bleibt waagerecht auf ±0,000. Das Gefälle von 1,5 % gilt auf dem längsten Weg.

- Weg zur Ecke: √(1,88² + 1,60²) = √6,0944 = 2,4687 m (B11)
- Oberkante Rost: 0 − 0,015 × 2,4687 = −0,0370 m (B12)
- Kürzester Weg 1,60 m zur Längswand, dort 0,03703 / 1,60 = 2,3144 % (B13)
- Estrich am Ablauf: 65 − 37,03 = 27,97 mm (B14)

### Decken

| Raum | Bekleidung | m² |
|---|---|---:|
| Nordwest | DB-04 Rasterdecke 625 × 625 | 18,4320 (D1) |
| Nordost | DB-02 abgehängte Gipskartondecke | 12,0320 (D2) |
| Flur | DB-01 Deckenputz | 21,4008 − 3,8610 = 17,5398 (D3) |
| Südwest, Südost, Anbau | offen | 10,7536 + 16,4736 + 13,5790 = 40,8062 (D4) |

Unterkante Rohdecke 2,730 m. Rasterdecke 215 mm: 2,515 m (D5). Gipskartondecke 212,5 mm: 2,5175 m (D6).

**Raster in 5,76 × 3,20 m.** In der Länge passen 9 Felder (5,625 m), der Rest von 0,135 m ergäbe Streifen von 6,75 cm. Deshalb 8 ganze Felder, Rand (5,76 − 5,00) / 2 = 0,38 m (D9). In der Breite passen 5 Felder (3,125 m), der Rest ergäbe Streifen von 3,75 cm. Deshalb 4 ganze Felder, Rand (3,20 − 2,50) / 2 = 0,35 m (D10). Ganze Felder 8 × 4 = 32 (D7), alle Felder 10 × 6 = 60, davon Randfelder 28 (D8).

## 2 Geneigte Dächer des Referenzwohnhauses

**Satteldach 35°.** Hausmaß außen 10,36 × 9,36 m, Überstand 0,50 m.

- Halbe Haustiefe 4,68 m. Oberkante Dachhaut in der Außenwandflucht 6,267 m
- First: 6,267 + 4,68 × tan 35° = 6,267 + 3,277 = 9,544 m (G1)
- Traufkante: 6,267 − 0,50 × tan 35° = 6,267 − 0,350 = 5,917 m (G2)
- Grundfläche je Seite: 11,36 × (4,68 + 0,50) = 58,8448 m² (G3)
- In der Neigung: 58,8448 / cos 35° = 71,8363 m² (G4), Länge vom First zur Traufe 5,18 / cos 35° = 6,3236 m (G5)
- Aufbau Ziegel auf Sparren 415 mm (G6)

**Pultdach 10° über dem Anbau.** Aufbau 389 mm senkrecht zur Fläche.

- Tiefpunkt: 2,73 + 0,389 / cos 10° = 3,125 m (G8)
- Hochpunkt: 3,125 + 3,97 × tan 10° = 3,825 m (G7)

## 3 Flaches Dach mit Gefälledämmung

Fläche innerhalb der Attika 10,00 × 6,00 m = 60 m² (F1). Attika 25 cm breit und 25 cm hoch. Ein Ablauf in der Mitte, 2 % Gefälle, 120 mm Dämmung am Ablauf (F2), Bezugshöhe 3,000 m an der Traufe außen.

Die Dämmung steigt vom Ablauf in vier Flächen an. Maßgebend ist jeweils der größere Achsabstand vom Ablauf:

- Schmalseite und Ecken, Abstand 5 m: 120 + 0,02 × 5000 = 220 mm (F3)
- Mitte der Längsseite, Abstand 3 m: 120 + 0,02 × 3000 = 180 mm (F4)
- Die vier Kehlen laufen unter 45° zur Längsseite und fallen mit 2 / √2 = 1,4142 % (F10, F11)

**Volumen (F5).** Der größere Achsabstand über einem Viertel von 5 × 3 m: für x bis 3 m ist ∫ (x² / 2 + 4,5) dx = 4,5 + 13,5 = 18. Für x von 3 bis 5 m ist es 3 × (25 − 9) / 2 = 24. Vier Viertel ergeben 4 × 42 = 168. Volumen 60 × 0,12 + 0,02 × 168 = 7,20 + 3,36 = 10,56 m³.

**Höhen.** Das Dach im Modell hat selbst 2 % Neigung, der Aufbau ist 485 mm dick und wird senkrecht dazu gemessen (Faktor √1,0004). Seine Unterkante liegt auf 3,000 − 0,485 × √1,0004 = 2,5149 m. Darüber liegen 220 mm Stahlbeton, 5 mm Dampfsperre, die Dämmung und 10 mm Abdichtung.

- Abdichtung am Ablauf: 2,5149 + 0,220 + 0,005 + 0,120 + 0,010 = 2,8699 m (F6)
- Abdichtung am Hochpunkt: 2,8699 + 0,100 = 2,9699 m (F7)
- Oberkante Attika: 3,000 + 0,02 × 6,25 + 0,25 = 3,375 m (F8), das sind 0,4051 m über der Abdichtung am Hochpunkt (F9)
- Notüberlauf in der Mitte der Westseite, 30 mm über der Abdichtung: 2,9699 + 0,030 = 2,9999 m (F12)

## 4 Aufbautenblatt

Gezeichnet im Maßstab 1:10. FB-01 ist 11,0 mm hoch: 3,5 mm Trittschall, 6,0 mm Estrich, 1,5 mm Parkett. Das Satteldach ist 41,5 mm hoch. Schichten unter 7 mm erscheinen als Strich und behalten ihre Dicke in der Liste. Jedes Kürzel des Projekts steht genau einmal auf den Blättern.
