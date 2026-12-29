# PLN-18 · Handrechnung

Stand 29. Dezember 2026. Die Sollwerte wurden vor dem ersten Lauf von Hand gerechnet und werden nicht an das Programm angepasst. Alle Maße in Millimetern auf dem Papier, x von links, y von oben.

## Ränder und Plankopf

| Größe | Wert |
|---|---:|
| Heftrand links | 20 |
| Übrige Ränder | 10 |
| Plankopf | 180 × 105 |
| Abstand der Zeichnung zum Rahmen und zur rechten Spalte | 5 |

Die rechte Spalte ist so breit wie der Plankopf. Beide enden am rechten Rahmen. Plankopf und rechter Rand sind zusammen 190 breit und damit genau ein Faltfeld.

| Blatt | Breite × Höhe | Rahmen x | Rahmen y | Plankopf x | Plankopf y | Zeichenfläche x | Zeichenfläche y | Zeichenfläche |
|---|---|---|---|---|---|---|---|---|
| A3 | 420 × 297 | 20 bis 410 | 10 bis 287 | 230 bis 410 | 182 bis 287 | 25 bis 225 | 15 bis 282 | 200 × 267 |
| A2 | 594 × 420 | 20 bis 584 | 10 bis 410 | 404 bis 584 | 305 bis 410 | 25 bis 399 | 15 bis 405 | 374 × 390 |
| A1 | 841 × 594 | 20 bis 831 | 10 bis 584 | 651 bis 831 | 479 bis 584 | 25 bis 646 | 15 bis 579 | 621 × 564 |
| A0 | 1189 × 841 | 20 bis 1179 | 10 bis 831 | 999 bis 1179 | 726 bis 831 | 25 bis 994 | 15 bis 826 | 969 × 811 |

Rechnung für A1: 841 − 10 = 831 rechter Rahmen. 831 − 180 = 651 linke Kante des Plankopfs. 594 − 10 = 584 unterer Rahmen, 584 − 105 = 479 obere Kante. Zeichenfläche: 651 − 5 − 25 = 621 breit, 584 − 5 − 15 = 564 hoch.

Bei 1:50 zeigt A1 damit 31,05 × 28,20 m, A0 48,45 × 40,55 m.

## Faltung auf 210 × 297 mit Heftrand

Das Blatt wird zuerst in der Breite wie ein Fächer gelegt, dann in der Höhe nach hinten. Ein Feld nach rechts zählt plus, ein Feld zurück minus. Die Summe muss 210 ergeben, der Plankopf liegt oben. Das Feld zurück darf den Heftrand von 20 nicht zudecken, also höchstens 190 breit sein.

Summe aller Felder = Breite B, Summe mit Vorzeichen = 210. Die Felder zurück sind zusammen (B − 210) / 2 breit.

| Blatt | Felder zurück zusammen | Felder | Summe | Mit Vorzeichen | Falten bei x |
|---|---:|---|---:|---|---|
| A3 | (420 − 210) / 2 = 105 | 125, 105, 190 | 420 | 125 − 105 + 190 = 210 | 125, 230 |
| A2 | (594 − 210) / 2 = 192 | 210, 192, 192 | 594 | 210 − 192 + 192 = 210 | 210, 402 |
| A1 | (841 − 210) / 2 = 315,5 = 125,5 + 190 | 210, 125,5, 125,5, 190, 190 | 841 | 210 − 125,5 + 125,5 − 190 + 190 = 210 | 210, 335,5, 461, 651 |
| A0 | (1189 − 210) / 2 = 489,5 = 109,5 + 2 × 190 | 210, 109,5, 109,5, 190, 190, 190, 190 | 1189 | 210 − 109,5 + 109,5 − 190 + 190 − 190 + 190 = 210 | 210, 319,5, 429, 619, 809, 999 |

Bei A2 bleiben 210 − 192 = 18 vom Heftrand frei. Das reicht für die Lochung.

Auf A1 und A0 liegt die letzte Falte bei x = 651 und x = 999, genau an der linken Kante des Plankopfs. Er bleibt ungefaltet.

In der Höhe wird von unten alle 297 gefaltet:

| Blatt | Falten bei y |
|---|---|
| A3 | keine |
| A2 | 420 − 297 = 123 |
| A1 | 594 − 297 = 297 |
| A0 | 841 − 297 = 544 und 544 − 297 = 247 |

Der Plankopf auf A1 beginnt bei y = 479, auf A0 bei y = 726. Beide liegen ganz im untersten Feld ab y = 297 und y = 544.

## Verlängerte Blätter

A2, A1 und A0 lassen sich in Schritten von 190 bis 950 verlängern. A3 bleibt fest. Wird ein Restfeld schmaler als 80, teilen sich zwei Paare den Rest und ein ganzes Feld.

| Blatt | Breite | Felder zurück zusammen | Felder | Summe |
|---|---:|---|---|---:|
| A2 + 190 | 784 | 287 = 97 + 190 | 210, 97, 97, 190, 190 | 784 |
| A1 + 190 | 1031 | 410,5 = 30,5 + 2 × 190, Rest zu schmal: (30,5 + 190) / 2 = 110,25 | 210, 4 × 110,25, 190, 190 | 1031 |
| A1 + 380 | 1221 | 505,5 = 125,5 + 2 × 190 | 210, 125,5, 125,5, 4 × 190 | 1221 |
| A2 + 380 | 974 | 382 = 2 + 2 × 190, Rest zu schmal: (2 + 190) / 2 = 96 | 210, 4 × 96, 190, 190 | 974 |

## Format und Platz der Zeichnung

Gesucht ist das kleinste Blatt, das die Zeichnung im vollen Maßstab fasst. Ein verlängertes Blatt zählt das 1,3-Fache seiner Fläche, damit die üblichen Formate Vorrang haben. Die Zeichnung steht in der Mitte der Zeichenfläche.

| Zeichnung mit Titel | Kandidaten | Blatt | Lage links oben |
|---|---|---|---|
| 300 × 250 | A3 fasst 200 × 267, zu schmal. A2 fasst 374 × 390. | A2 | x = 25 + (374 − 300) / 2 = 62, y = 15 + (390 − 250) / 2 = 85 |
| 600 × 500 | A2 zu klein, A2 + 380 fasst 754 × 390, zu niedrig. A1 fasst 621 × 564. | A1 | x = 25 + 21 / 2 = 35,5, y = 15 + 64 / 2 = 47 |
| 700 × 500 | A1 zu schmal. A1 + 190 fasst 811 × 564, Fläche 1,031 × 0,594 = 0,6124 m², mal 1,3 = 0,796. A0 hat 1,189 × 0,841 = 1,000 m². | A1 + 190 | x = 25 + 111 / 2 = 80,5, y = 47 |
| 900 × 700 | Nur A0 ist hoch genug: 969 × 811. | A0 | x = 25 + 69 / 2 = 59,5, y = 15 + 111 / 2 = 70,5 |

Zwei Zeichnungen von 280 × 200 und 280 × 220 stehen auf A1 nebeneinander: 280 + 280 + 6 Abstand = 566 von 621. Die freien 55 verteilen sich links und rechts gleich: x₁ = 25 + 27,5 = 52,5, x₂ = 52,5 + 286 = 338,5. Die höhere bestimmt die Reihe: y = 15 + (564 − 220) / 2 = 187. A2 reicht nicht: Nebeneinander 566 von 374, untereinander 200 + 220 + 6 = 426 von 390. A2 + 190 fasst nebeneinander 566 von 374 + 190 = 564 und damit 2 zu wenig. A2 + 380 fasst 754 × 390, Fläche 0,974 × 0,420 = 0,409 m², mal 1,3 = 0,532. A1 hat 0,841 × 0,594 = 0,4996 m² und ist kleiner.

## Prüfung der Maßketten

Außenwand Süd, Rohbaukanten in Metern: 0,000 · 1,135 · 2,145 · 4,885 · 6,895 · 8,240

| Feld | Maß |
|---|---:|
| Pfeiler | 1,135 |
| Fenster 1 | 1,010 |
| Pfeiler | 2,740 |
| Fenster 2 | 2,010 |
| Pfeiler | 1,345 |
| Summe | 8,240 |

1,135 + 1,010 = 2,145. 2,145 + 2,740 = 4,885. 4,885 + 2,010 = 6,895. 6,895 + 1,345 = 8,240.

| Eingriff | Erwartete Meldung |
|---|---|
| Keiner | keine |
| Zahl 2,740 entfernt | ein fehlendes Maß im dritten Feld |
| Zahl 2,740 als 2,750 geschrieben | Zahl weicht um 10 mm ab, Kette ergibt 8,250 statt 8,240 |
| Kante bei 4,885 entfernt, Feld 2,740 + 2,010 = 4,750 | linke Kante von Fenster 2 steht in keiner Kette |

Erlaubt ist eine Abweichung bis 1 mm, weil jede Zahl für sich gerundet ist.

## Übrige Befunde

| Eingriff am Musterblatt | Erwartete Meldung |
|---|---|
| Brüstung von Fenster 1 nicht geschrieben | Brüstung fehlt |
| Brüstung 0,90 geschrieben, Modell 0,875 | Brüstung weicht um 25 mm ab |
| Baustoff „Sonderstein“ ohne Schraffur | Baustoff unbekannt |
| Bodenaufbau eines Raums leer | Raum ohne Bodenaufbau |
| Schnitt A–A ohne Zielblatt | Verweis A offen |
| Text mit 1,8 mm | zu kleine Schrift |

Mit mindestens einem Befund trägt das Blatt „VORABZUG“. Ohne Befund steht „ZUR PRÜFUNG“, bis eine Person das Blatt freigibt.
