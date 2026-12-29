# ENT-04 · Handrechnung und zulässige Abweichungen

Festgelegt vor dem ersten Lauf. Kein Wert stammt aus dem Programm.

## Prüfvorlage

Grundlage ist das Erdgeschoss des erfundenen [Referenzwohnhauses](../BIM-20/Referenzwohnhaus.md) ohne Anbau, dazu die Treppe ins Obergeschoss. Das Blatt misst 1782 × 1260 Bildpunkte, das ist das Seitenverhältnis 1 : √2 eines DIN-Blatts. Ein Bildpunkt entspricht 10 mm. Der Modellnullpunkt liegt bei Bildpunkt 400 | 250. Wände sind schwarz gefüllt, Linien sind zwei Bildpunkte breit.

| Fassung | Entstehung |
| --- | --- |
| Sauber | Direkte Ausgabe, schwarz auf weiß |
| Scan | Um 1,2 Grad gedreht, weichgezeichnet, Rauschen, Flecken und Helligkeit von links nach rechts um 50 Stufen abfallend |
| Foto | Blattecken bei 260 \| 210, 2170 \| 120, 2290 \| 1640 und 140 \| 1530 in einem Bild von 2400 × 1800 Bildpunkten, dunkler Tisch, Lichtabfall |

## Sollwerte in Metern

| Wand | Achse | Dicke |
| --- | --- | --- |
| Nord, Ost, Süd, West | y 0, x 10, y 9, x 0 | 0,36 |
| A | y 3,50 von x 0 bis 10 | 0,24 |
| B | y 5,90 von x 0 bis 10 | 0,12 |
| C | x 6,00 von y 0 bis 3,50 | 0,12 |
| D | x 4,00 von y 5,90 bis 9 | 0,12 |

Das sind 8 Wände. Sie bilden 5 Räume.

| Öffnung | Mitte | Breite | Art |
| --- | --- | --- | --- |
| Nord | x 1,80 · 4,30 · 8,00 | 1,51 | Fenster |
| Ost | y 1,80 | 1,01 | Fenster |
| Süd | x 2,00 · 7,00 | 1,51 · 2,51 | Fenster, verglast |
| West | y 1,80 · 7,40 | 1,01 | Fenster |
| West | y 4,90 | 1,135 | Tür |
| A | x 1,50 · 8,80 | 0,885 | Tür |
| B | x 2,00 · 8,90 | 0,885 | Tür |

Das sind 13 Öffnungen, davon 8 verglaste und 5 Türen. Die Hebeschiebetür im Süden zeigt im Plan nur Glaslinien. Sie muss als Fenster erscheinen, eine Person ändert die Art.

| Raum | Rechnung | Fläche |
| --- | --- | --- |
| Nordwest | (6 − 0,18 − 0,06) × (3,5 − 0,18 − 0,12) = 5,76 × 3,20 | 18,432 m² |
| Nordost | (4 − 0,18 − 0,06) × 3,20 = 3,76 × 3,20 | 12,032 m² |
| Flur | 9,64 × (2,40 − 0,12 − 0,06) = 9,64 × 2,22 | 21,401 m² |
| Südwest | (4 − 0,18 − 0,06) × (3,1 − 0,18 − 0,06) = 3,76 × 2,86 | 10,754 m² |
| Südost | (6 − 0,18 − 0,06) × 2,86 = 5,76 × 2,86 | 16,474 m² |

**Treppe.** 17 Linien im Abstand von 0,27 m, also 16 Auftritte und 17 Steigungen. Länge 16 × 0,27 = 4,32 m von x 3,50 bis 7,82, Breite 1,00 m von y 3,70 bis 4,70. Ein Grundriss sagt ohne Pfeil nicht sicher, wo oben ist. Die Laufrichtung muss deshalb offen bleiben.

**Maßketten.** Oben K1 über alles: −0,18 bis 10,18 = 10,36 m. Darunter K2: 0,36 + 5,76 + 0,12 + 3,76 + 0,36 = 10,36 m. Links K3: 0,36 + 3,20 + 0,24 + 2,22 + 0,12 + 2,86 + 0,36 = 9,36 m.

**Absichtlicher Lesefehler.** In K2 steht 3,67 statt 3,76. Die Abweichung beträgt 3,67 − 3,76 = −0,09 m. Die Summe der Einzelmaße ist dann 10,27 m statt 10,36 m. Beides muss gemeldet werden.

**Maßstab und unabhängige Kontrolle.** Den Maßstab setzt K1 mit 10,36 m. Die Gegenprobe steht senkrecht dazu und wird nicht zum Skalieren benutzt: K3 mit 9,36 m und die lichte Flurbreite mit 2,22 m.

## Zulässige Abweichungen

| Größe | Sauber | Scan | Foto |
| --- | --- | --- | --- |
| Wandachse | 10 mm | 20 mm | 30 mm |
| Wanddicke | 20 mm | 30 mm | 30 mm |
| Mitte einer Öffnung | 20 mm | 30 mm | 40 mm |
| Breite einer Öffnung | 30 mm | 40 mm | 50 mm |
| Unabhängiges Kontrollmaß | 20 mm | 40 mm | 50 mm |

**Begründung.** Ein Bildpunkt sind 10 mm. Eine Kante liegt auf einen halben Bildpunkt genau, eine Achse als Mittel zweier Kanten ebenso, dazu kommt ein halber Bildpunkt aus dem Maßstab: 10 mm. Die Dicke enthält zwei Kanten: 20 mm. An Öffnungen liegt eine zwei Bildpunkte breite Linie, deshalb 30 mm für die Breite. Beim Scan kommt durch Drehen und Weichzeichnen ein Bildpunkt je Lage dazu. Beim Foto kommen zwei Umrechnungen und das Setzen der Blattecken auf einen Bildpunkt genau dazu, also zwei Bildpunkte gegenüber der sauberen Fassung.

**Überlagerung.** Dieselbe Wand darf zwischen Scan und Foto höchstens 20 + 30 = 50 mm auseinanderliegen.

**Räume.** Verschiebt sich jede Wandfläche um 10 mm, ändert sich die Fläche um Umfang × 0,01. Der größte Umfang hat der Flur mit 2 × (9,64 + 2,22) = 23,72 m, also 0,24 m². Für die saubere Fassung gelten 0,25 m² je Raum.

**Gelesene Maße.** Ein Maß gilt als stimmig, wenn die Abweichung höchstens 2 Bildpunkte + 5 mm + 0,5 % der Länge beträgt. Zwei Bildpunkte sind die beiden Maßstriche, 5 mm die Rundung der Beschriftung, 0,5 % das Arbeiten von Papier. Bei 3,76 m sind das 20 + 5 + 18,8 = 43,8 mm. Der Lesefehler von 90 mm liegt darüber.

## Verdeckte und fehlende Teile

| Eingriff am Blatt | Erwartung |
| --- | --- |
| Tür in Wand A bei x 1,50 ohne Türsymbol, nur die Lücke | Öffnung bleibt da, Art offen, keine Tür behauptet |
| Wand C zwischen y 1,00 und 2,00 weiß überdeckt | Lücke von 1,00 m als offene Stelle, keine durchgehende Wand |
| Tür in Wand B bei x 2,00 zugezeichnet | 12 Öffnungen, Raum Südwest erhält den Hinweis „ohne Tür“ |

## Ausrichten zweier Geschosse

Zwei gemeinsame Punkte: Blatt (1,00 | 1,00) und (9,00 | 1,00), Modell (2,00 | 3,00) und (2,00 | 11,00). Die Strecke im Blatt beträgt 8 m, im Modell 8 m. Die Drehung ist 90 Grad, denn (8 | 0) wird zu (0 | 8). Ein Blattpunkt (x | y) wird mit (−y | x) gedreht, der Versatz ist (2 | 3) − (−1 | 1) = (3 | 2). Kontrolle: (9 | 1) wird zu (−1 + 3 | 9 + 2) = (2 | 11). Ein dritter Punkt (9,00 | 7,00) muss auf (−7 + 3 | 9 + 2) = (−4 | 11) liegen. Ist er im Modell mit (−4,05 | 11,00) angegeben, verteilt der Ausgleich die 50 mm und meldet eine Restabweichung.
