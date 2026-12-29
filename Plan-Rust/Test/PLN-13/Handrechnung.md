# PLN-13 · Handrechnung

Stand 29. Dezember 2026. Die Sollwerte wurden vor dem ersten Lauf von Hand gerechnet und werden nicht an das Programm angepasst. Gebäude und Räume sind erfunden. Lagen in Millimetern ab dem Schnittpunkt der Achsen Nord und West des Referenzwohnhauses, x nach rechts, y nach unten.

## Schreibweise der Maße

| Maß in mm | Baumaß | Millimeter |
|---:|---|---|
| 5 | 0 mit hochgestellter 5 | 5 |
| 115 | 11 mit hochgestellter 5 | 115 |
| 365 | 36 mit hochgestellter 5 | 365 |
| 1000 | 1,00 | 1000 |
| 1135 | 1,13 mit hochgestellter 5 | 1135 |

1 m in drei gleichen Teilen: Die Teilpunkte liegen bei 0, 333,3, 666,7 und 1000. Gerundet werden die Teilpunkte, nicht die Teile. Das ergibt 333, 334 und 333, zusammen 1000.

## Referenzwohnhaus, Erdgeschoss nach dem Umbau

### Rohbaukanten der Wände

Außenwand 360: Putz 15, Dämmung 90, Mauerwerk 240, Putz 15. Die Achse liegt in der Mitte, die Außenseite 180 davor. Das Mauerwerk beginnt 180 − 15 − 90 = 75 vor der Achse und endet 240 − 75 = 165 dahinter.

Anbau 300: Putz 20, Dämmung 160, Brettsperrholz 100, Putz 20. Das Brettsperrholz beginnt 150 − 20 − 160 = −30, also 30 hinter der Achse, und endet bei 130.

Innenwand A 240: Putz 15, Mauerwerk 210, Putz 15. Kern ±105. Innenwände B, C, D 120: Kern ±50.

| Wand | Achse | Kern von | Kern bis |
|---|---|---:|---:|
| Nord | y 0 | −75 | 165 |
| Süd | y 9000 | 8835 | 9075 |
| West | x 0 | −75 | 165 |
| Ost | x 10000 | 9835 | 10075 |
| A | y 3500 | 3395 | 3605 |
| B | y 5900 | 5850 | 5950 |
| C | x 6000 | 5950 | 6050 |
| D | x 4000 | 3950 | 4050 |
| Anbau Nord | y 4500 | 4530 | 4630 |
| Anbau Ost | x 14000 | 13870 | 13970 |
| Anbau Süd | y 8500 | 8370 | 8470 |

Der Umbau bricht Wand B von x 5000 bis 8000 ab. Es bleiben zwei Stücke mit freien Enden bei 5000 und 8000.

Gesamt in x: 13970 + 75 = 14045. Gesamt in y: 9075 + 75 = 9150.

### Öffnungen

Lage = Mitte ± halbe Breite. Die Brüstung ab Rohdecke ist die Brüstung ab Fertigfußboden und 110 Fußbodenaufbau.

| Ort | Mitte | Breite | von | bis | Höhe | Brüstung | ab Rohdecke |
|---|---:|---:|---:|---:|---:|---:|---:|
| Nord | x 1800 | 1510 | 1045 | 2555 | 1385 | 900 | 1010 |
| Nord | x 4300 | 1510 | 3545 | 5055 | 1385 | 900 | 1010 |
| Nord | x 8000 | 1510 | 7245 | 8755 | 1385 | 900 | 1010 |
| Süd | x 2000 | 1510 | 1245 | 2755 | 1385 | 900 | 1010 |
| Süd | x 7000 | 2510 | 5745 | 8255 | 2260 | 0 | 110 |
| Anbau Süd | x 12000 | 1010 | 11495 | 12505 | 2260 | 0 | 110 |
| A | x 1500 | 885 | 1057,5 | 1942,5 | 2010 | Tür | |
| A | x 8800 | 885 | 8357,5 | 9242,5 | 2010 | Tür | |
| B | x 2000 | 885 | 1557,5 | 2442,5 | 2010 | Tür | |
| B | x 8900 | 885 | 8457,5 | 9342,5 | 2010 | Tür | |
| West | y 1800 | 1010 | 1295 | 2305 | 1385 | 900 | 1010 |
| West | y 4900 | 1135 | 4332,5 | 5467,5 | 2260 | Tür | |
| West | y 7400 | 1010 | 6895 | 7905 | 1385 | 900 | 1010 |
| Ost | y 1800 | 1010 | 1295 | 2305 | 1385 | 900 | 1010 |
| Ost, zum Anbau | y 7000 | 1760 | 6120 | 7880 | 2135 | Tür | |
| Anbau Ost | y 6500 | 2510 | 5245 | 7755 | 1385 | 900 | 1010 |

### Maßketten außen

Jede Zeile von links nach rechts oder von oben nach unten.

| Kette | Maße | Summe |
|---|---|---:|
| Oben, Öffnungen | 1120, 1510, 990, 1510, 2190, 1510, 1320, 3895 | 14045 |
| Oben, Wandanschlüsse | 240, 5785, 100, 3785, 240, 3795, 100 | 14045 |
| Unten, Öffnungen | 1320, 1510, 2990, 2510, 1820, 1420, 1010, 1465 | 14045 |
| Unten, Wandanschlüsse | 240, 3785, 100, 5785, 240, 3795, 100 | 14045 |
| Links, Öffnungen | 1370, 1010, 2027,5, 1135, 1427,5, 1010, 1170 | 9150 |
| Links, Wandanschlüsse | 240, 3230, 210, 2245, 100, 2885, 240 | 9150 |
| Rechts, Öffnungen | 1370, 1010, 2225, 715, 2510, 715, 605 | 9150 |
| Rechts, Wandanschlüsse | 240, 3230, 1135, 100, 3740, 100, 605 | 9150 |

Rechts steht die Diele hinter dem Anbau. Ihre Kanten bei 3605 und 5850 sind dort nicht zu sehen und stehen nur links.

### Raum oben links

Zwischen den fertigen Wänden: x von 180 bis 5940, y von 180 bis 3380. 5,76 × 3,20 = 18,432 m². Umfang 2 × (5,76 + 3,20) = 17,92 m. Lichte Höhe 2,73 m. Fertigfußboden ±0,000, Rohdecke −0,110.

### Treppe

Geschosshöhe 2,73 + 0,22 + 0,11 = 3,06 m. 3,06 / 17 = 0,18. Lauflänge 7,82 − 3,50 = 4,32 m, 16 Auftritte zu 0,27.

## Schräge Wand

Haus mit den Achsen (0, 0), (6, 0), (9, 4), (0, 4), alle Wände 300 ohne festgelegten Aufbau. Die Ostwand läuft 3 nach rechts und 4 nach unten, Länge 5,00 m. Winkel zur Senkrechten: arctan(3/4) = 36,87°.

Ecke (6, 0): Innenwinkel 180° − 53,13° = 126,87°. Die Außenkante beginnt 150 / tan(63,435°) = 75 vor der Achsecke. Ecke (9, 4): Innenwinkel 53,13°. Die Außenkante endet 150 / tan(26,565°) = 300 hinter der Achsecke. Außenlänge 5000 + 75 + 300 = 5375.

Fenster 1000 breit mit der Mitte bei 2500: 2000 + 75 = 2075, 1000, 2000 + 300 = 2300. Summe 5375.

## Gebogene Wand

Sehne 4,00 m, Stich 0,60 m. Radius (2,00² + 0,60²) / (2 × 0,60) = 4,36 / 1,20 = 3,633 m. Halber Winkel arcsin(2,00 / 3,6333) = 0,5829. Bogenlänge 2 × 0,5829 × 3,6333 = 4,236 m.
