# LAND-01 · Handrechnung zum Vergleich zweier Aufnahmen

Festgelegt am 29. Dezember 2026, bevor das Programm gerechnet hat. Alle Daten sind synthetisch.

## Gelände und Punkte

Das Gelände ist eine Ebene. Mit e = Ost − 675 000 und n = Nord − 5 151 000 gilt

**H = 640 + 0,05 · e + 0,02 · n**

[Aufnahme A](Aufnahmen/Tachymeter.csv) hat neun Punkte genau auf der Ebene, e = 0, 20, 40 und n = 0, 15, 30. [Aufnahme B](Aufnahmen/GNSS.csv) hat fünf andere Punkte mit kleinen Messabweichungen. [Festpunkte](Aufnahmen/Festpunkte.csv) liegen genau auf der Ebene und tragen Nummern aus B.

| Punkt in B | e | n | Ebene m | Abweichung mm | Höhe in B m |
|---|---:|---:|---:|---:|---:|
| 201 | 10 | 8 | 640,660 | +4 | 640,664 |
| 202 | 30 | 5 | 641,600 | −6 | 641,594 |
| 203 | 25 | 12 | 641,490 | +2 | 641,492 |
| 204 | 8 | 22 | 640,840 | 0 | 640,840 |
| 205 | 35 | 25 | 642,250 | −3 | 642,247 |

Versatz ist der Median der Abweichungen, Streuung der Median der Abstände dazu.

## Sollwerte

| Fall | Grundlage | Versatz mm | Streuung mm | Grenze Höhe mm | Erwartung |
|---|---|---:|---:|---:|---|
| 1 · B wie gemessen gegen A | Fläche, 5 Punkte | 0 | 3 | 100 | Übernahme möglich |
| 2 · B um 0,300 m höher | Fläche, 5 Punkte | +300 | 3 | 100 | Höhenversatz, Übernahme nur mit Begründung |
| 3 · Ost und Nord in B vertauscht | Fläche nach dem Tauschen | 0 | 3 | 100 | gesperrt, Tauschen vorgeschlagen |
| 4 · beides zugleich | Fläche nach dem Tauschen | +300 | 3 | 100 | beide Fehler werden genannt |
| 5 · B gegen Festpunkte | Nummern 201, 203, 205 | +2 | 2 | 45,4 | Übernahme möglich |
| 6 · B um 0,300 m höher gegen Festpunkte | Nummern | +302 | 2 | 45,4 | Höhenversatz |

Fall 1: sortiert −6, −3, 0, +2, +4. Median 0. Abstände 0, 2, 3, 4, 6. Median 3.
Fall 5: +4, +2, −3. Median +2. Abstände 0, 2, 5. Median 2.
Grenze bei gemeinsamen Nummern: 3 · √(2² + 15²) = 45,4 mm. Beim Vergleich mit einer Fläche gelten mindestens 100 mm, weil zwischen den Messpunkten gerade verbunden wird. 3 · √(5² + 15²) = 47,4 mm liegt darunter.
Nennt eine Datei keine Genauigkeit, gilt eine Annahme: Geländemodell 30 mm, Höhenraster 150 mm. Gegen GNSS sind das 3 · √(30² + 15²) = 100,6 mm und 3 · √(150² + 15²) = 452,2 mm.

## Vertauschte Achsen in örtlichen Koordinaten

Ohne die großen Zahlen der Landeskoordinaten verrät der Wertebereich nichts. Gelesen wird e aus der Spalte Nord und umgekehrt. Differenz B − A an der falschen Stelle:

| Punkt | gelesen bei e / n | A dort m | B − A mm |
|---|---|---:|---:|
| 201 | 8 / 10 | 640,600 | +64 |
| 202 | 5 / 30 | 640,850 | +744 |
| 203 | 12 / 25 | 641,100 | +392 |
| 204 | 22 / 8 | 641,260 | −420 |
| 205 | 25 / 35 | außerhalb | |

Median +228, Streuung (164 + 516) / 2 = 340 mm. Das liegt über 100 mm, die Lesart fällt aus. Nach dem Tauschen gelten wieder Versatz 0 und Streuung 3.

Bei einer Ebene mit gleichem Gefälle in beide Richtungen, etwa H = 640 + 0,05 · e + 0,05 · n, sind beide Lesarten gleich gut. Das Programm muss diese Unsicherheit nennen.

## Übernahme und Schnitt

Lage des Grundstücks: lokaler Nullpunkt bei Ost 675 010, Nord 5 151 020, ohne Drehung, Y nach unten. Damit ist e = x + 10 und n = 20 − y, also **H = 640,900 + 0,05 · x − 0,02 · y**.

Schnitt bei x = 1,80 von y = −1,50 bis y = 10,50, Projekt-Null auf 641,300 m:

| Station m | y | H m | über ±0,00 m |
|---:|---:|---:|---:|
| 0 | −1,50 | 641,020 | −0,280 |
| 12 | 10,50 | 640,780 | −0,520 |

## Einheiten

Dieselben Punkte in örtlichen Millimetern sind um den Faktor 1 000 zu groß. Punkt 202 hat dann die Werte 30 000 / 5 000 / 641 594. Mit der Einheit Millimeter gelten wieder die Sollwerte aus Fall 1.

Ergänzt am 30. Dezember 2026 nach einem fehlgeschlagenen Testlauf: Liegt stattdessen Aufnahme A in Millimetern vor und wird in Metern gelesen, behält die Ebene ihr Gefälle, H = 640 000 + 0,05 · e + 0,02 · n. Die Streuung bleibt bei 3 mm, der Versatz ist 640 − 640 000 = −639 360 m. Die Streuung allein verrät den Fehler nicht, der Abstand der Höhen schon.
