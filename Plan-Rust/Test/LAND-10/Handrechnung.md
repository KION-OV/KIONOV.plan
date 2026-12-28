# LAND-10 · Handrechnung

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

Grundlage ist das [Prüfgrundstück 40 × 30 m](Grundstueck.csv). Das Gelände fällt mit 5 % nach Süden, z = 102 − 0,05 · y. Alle Höhen sind absolut, Längen in Metern. Mindestmaße und Quellen sind frei gewählte Prüfwerte, keine Normwerte.

## Baugrube und Stützmauer

Bauwerk X 14 bis 24, Y 8 bis 16. Mit 0,60 m Arbeitsraum liegt die Sohle in X 13,40 bis 24,60 und Y 7,40 bis 16,60 auf 98,50. Die Böschung ist je Meter Höhe 0,50 m ausgeladen. Westlich der Sohle gilt also z = 98,50 + (13,40 − x) / 0,50, an den anderen Seiten entsprechend.

Die Stützmauer steht auf Y 22 von X 16 bis X 26, 0,30 m breit und 1,20 m hoch. Dort liegt das Gelände auf 102 − 1,10 = 100,90. Ihre Gründungstiefe ist nicht eingetragen.

## AL-01 · Regenwasserkanal, Bestand, Lage und Höhe gemessen

Von (2 | 12) bis (38 | 12), Sohle 100,10 bis 99,38, außen 0,200 m, innen 0,188 m. Die Rohrwand ist (0,200 − 0,188) / 2 = 0,006 m dick. Das Gelände liegt auf 101,40.

| Größe | Rechnung | Ergebnis |
| --- | --- | ---: |
| Gefälle | (100,10 − 99,38) / 36 | 2,000 % |
| Scheitel am Anfang | 100,10 − 0,006 + 0,200 | 100,294 |
| Überdeckung am Anfang | 101,40 − 100,294 | 1,106 m |
| Überdeckung am Ende | 101,40 − (99,38 + 0,194) | 1,826 m |
| Oberkante Böschung West | x = 13,40 − (101,40 − 98,50) · 0,50 = 11,95 | Station 9,950 |
| Oberkante Böschung Ost | x = 24,60 + 1,45 = 26,05 | Station 24,050 |
| Rohr frei ab | 98,50 + 2 (13,40 − x) = 100,334 − 0,02 x, x = 24,966 / 1,98 | Station 10,609 |
| Rohr frei bis | 98,50 + 2 (x − 24,60) = 100,334 − 0,02 x, x = 51,034 / 2,02 | Station 23,264 |
| Freigelegte Länge | 23,264356 − 10,609091 | 12,655 m |
| Unterhöhlt von, bis | dieselbe Rechnung mit der Unterkante, 0,200 m tiefer | 10,710 bis 23,165 |
| Rohrlänge | √(36² + 0,72²) | 36,0072 m |

## AL-02 · Gasleitung, Bestand, Lage aus Plan, Tiefe unbekannt

Von (20 | 30) nach (20 | 1), außen 0,063 m. Sie quert zuerst die Stützmauer und dann die Baugrube.

| Größe | Rechnung | Station |
| --- | --- | ---: |
| Achse der Mauer | 30 − 22 | 8,000 |
| Oberkante Böschung Süd | 98,50 + 2 (y − 16,60) = 102 − 0,05 y, y = 36,70 / 2,05 = 17,902439 | 12,097561 |
| Oberkante Böschung Nord | 98,50 + 2 (7,40 − y) = 102 − 0,05 y, y = 11,30 / 1,95 = 5,794872 | 24,205128 |
| Querung mit AL-01 | 30 − 12 | 18,000 |

Ohne Tiefe gibt es an diesen vier Stellen keine Zahl, sondern vier Ortungen. Eine Annahme aus der Nachbarleitung oder einer üblichen Verlegetiefe ist ein Fehler.

Danach werden drei Ortungen bestätigt. Gemessen ist jeweils die Überdeckung gegen das Bestandsgelände:

| Ort | Gelände | Überdeckung | Scheitel |
| --- | ---: | ---: | ---: |
| (20 \| 22) | 100,90 | 1,10 | 99,80 |
| (20 \| 18) | 101,10 | 1,20 | 99,90 |
| (20 \| 5) | 101,75 | 1,25 | 100,50 |

- Nach der ersten Ortung ist nur die Stelle an der Mauer bekannt. Mauerfuß bis Scheitel: 100,90 − 99,80 = 1,100 m. An der Baugrube bleibt die Tiefe offen.
- Nach allen drei Ortungen liegt der Scheitel bei Y 12 auf 99,90 + 0,60 · 6 / 13 = 100,176923.
- Dort liegt der Scheitel von AL-01 auf 100,10 − 0,36 + 0,194 = 99,934. Lichter Abstand 100,176923 − 0,063 − 99,934 = 0,179923 m. Verlangt sind im Prüffall 0,20 m, das ist eine Abweichung.

## AL-03 · Hausanschluss Schmutzwasser, geplant

Von (25 | 10), Sohle 99,80, über (35 | 10), Sohle 99,60, zum Schacht AS-01 (38 | 12), Zulauf 99,55. Außen 0,160 m, innen 0,150 m, Rohrwand 0,005 m. Der Schacht hat den Deckel auf 101,40 und die Sohle auf 99,38, Tiefe 2,020 m.

| Größe | Rechnung | Ergebnis |
| --- | --- | ---: |
| Länge zweiter Abschnitt im Grundriss | √(3² + 2²) | 3,605551 m |
| Gefälle | 0,20 / 10 und 0,05 / 3,605551 | 2,000 % und 1,387 % |
| Mindestgefälle im Prüffall 1,50 % | zweiter Abschnitt | Abweichung |
| Überdeckung | 101,50 − 99,955 · 101,50 − 99,755 · 101,40 − 99,705 | 1,545 · 1,745 · 1,695 m |
| Mindestüberdeckung im Prüffall 1,60 m | erster Punkt | Abweichung |
| Rohrlänge | √(10² + 0,20²) + √(3,605551² + 0,05²) | 13,607898 m |

Rohrgraben 0,80 m breit, senkrechte Wände, 0,10 m Bettung. Die Grabensohle liegt 0,105 m unter der Rohrsohle.

- Tiefen 1,805, 2,005 und 1,955 m. Querschnitt entlang der Achse 10 · 1,905 + 3,605551 · 1,980 = 26,188991 m², mal 0,80 m ergibt 20,951193 m³.
- Die ersten 1,10 m liegen in der östlichen Böschung der Baugrube (Oberkante bei x = 26,10). Deren Oberfläche ist 99,30 + 2 s, die Grabensohle 99,695 − 0,02 s. Bis s = 0,395 / 2,02 = 0,195545 liegt der Aushub schon tiefer als der Graben.
- Dort bleiben ½ · (1,10 − 0,195545) · 1,827 = 0,826220 m² statt 1,997600 m². Abzug 1,171380 · 0,80 = 0,937104 m³.
- **Grabenaushub 20,014089 m³.** Baugrube und Graben zählen denselben Boden nicht doppelt.
