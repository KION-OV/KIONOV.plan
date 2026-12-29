# PLN-16 · Handrechnung

Festgelegt am 29. Dezember 2026, vor dem ersten Lauf. Grundlage sind nur die eingegebenen Maße der erfundenen Referenzgebäude. Kein Wert stammt aus dem Programm. Maschinenlesbar in [Pruefblatt.csv](Pruefblatt.csv).

## 1. Fenster am Referenzwohnhaus

Zweiflügeliges Fenster im Erdgeschoss, Nordwand, Mitte bei x = 1,80 m. Außenwand 36 cm: Putz 1,5, Dämmung 9, Mauerwerk 24, Putz 1,5.

Eingabe: Rohbau 1,51 × 1,385 m, Brüstung 0,90 m über Fertigfußboden. Rahmen 8 cm breit und 8 cm tief, Pfosten 10 cm. Fuge seitlich und oben 1,5 cm, unten 3 cm.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Rahmenaußenmaß Breite | 1510 − 2 · 15 | 1480 mm |
| Rahmenaußenmaß Höhe | 1385 − 15 − 30 | 1340 mm |
| Lichtes Maß Breite | 1480 − 2 · 80 | 1320 mm |
| Lichtes Maß Höhe | 1340 − 2 · 80 | 1180 mm |
| Flügelfeld | (1320 − 100) / 2 | 610 mm |
| Kette waagrecht | 15 + 80 + 610 + 100 + 610 + 80 + 15 | 1510 mm |
| Kette senkrecht | 30 + 80 + 1180 + 80 + 15 | 1385 mm |
| Unterkante Sturz über OKFF | 900 + 1385 | 2285 mm |
| Sturz bis Unterkante Decke | 2730 − 2285 | 445 mm |
| Brüstung über OKRD | 900 + 110 Bodenaufbau | 1010 mm |
| Rahmen ab Wandaußenfläche | 15 + 90 − 15 bis + 80 | 90 bis 170 mm |

Von innen gesehen steht links der Drehflügel und rechts der Dreh-Kipp-Flügel. In der Ansicht von außen ist es umgekehrt. Beide gehen nach innen auf, die Öffnungslinien sind von außen gesehen gestrichelt.

Stückzahl: Erdgeschoss Nord 3 und Süd 1, im Obergeschoss dieselben 4. Zusammen **8**. Unterschied im Typ: 4 Stück in Mauerwerk 36, 4 Stück in Brettsperrholz 36.

**Änderung:** Das Fenster bei x = 1,80 wird 1,76 m breit. Rahmenaußenmaß 1730, lichtes Maß 1570, Flügelfeld (1570 − 100) / 2 = 735 mm. Der neue Typ hat 1 Stück, der alte 7. Die Fensterliste nennt weiterhin 8 zweiflügelige Fenster, eines davon mit 1760 × 1385.

## 2. Tür am Referenzwohnhaus

Innentür mit Drehflügel, Rohbau 0,885 × 2,01 m. Zarge 3 cm breit und 10 cm tief, Fuge seitlich und oben 1 cm, unten kein Rahmen.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Rahmenaußenmaß Breite | 885 − 2 · 10 | 865 mm |
| Rahmenaußenmaß Höhe | 2010 − 10 | 2000 mm |
| Lichte Breite | 865 − 2 · 30 | 805 mm |
| Lichte Höhe | 2000 − 30 | 1970 mm |
| Kette waagrecht | 10 + 30 + 805 + 30 + 10 | 885 mm |
| Kette senkrecht | 1970 + 30 + 10 | 2010 mm |

Stückzahl nach dem Umbau: Keller 2, Erdgeschoss 4, Obergeschoss 4 und die neue Tür in der Trennwand. Zusammen **11**. In der 24er Wand steht eine im Keller, je zwei stehen im Erdgeschoss und im Obergeschoss, also 5. In 12er Wänden stehen 6. Bestand 10, neu 1.

## 3. Treppe am Referenzwohnhaus

Gerade Massivtreppe vom Erdgeschoss ins Obergeschoss. Antritt x = 3,50, Austritt x = 7,82, 17 Steigungen, Breite 1,00 m, drei Auftritte unter der Decke, Rand der Öffnung seitlich 5 cm.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Geschosshöhe | 2,73 + 0,22 + 0,11 | 3,06 m |
| Steigung | 3,06 / 17 | 18,0 cm |
| Lauflänge | 7,82 − 3,50 | 4,32 m |
| Auftritt | 4,32 / 16 | 27,0 cm |
| Schrittmaß | 2 · 18 + 27 | 63 cm |
| Neigung | arctan(18 / 27) | 33,7° |
| Durchgangshöhe | 2,73 − 3 · 0,18 | 2,19 m |
| Öffnung in der Decke | 4,32 − 3 · 0,27 = 3,51 und 1,00 + 2 · 0,05 | 3,51 × 1,10 m |

Geländer, Handlauf und Unterschneidung sind nicht eingegeben und bleiben offen.

## 4. Treppe am Referenzhotel

Zweiläufige Treppe mit Podest, 20 Steigungen, Breite 1,25 m, Auftritt 29 cm, Auge 10 cm, Geländer aufwärts links 1,10 m.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Waagrechte Flächen | 20 Steigungen − 1, davon 1 Podest | 19 |
| Auftritte je Lauf | (19 − 1) / 2 | 9 |
| Lauflänge | 9 · 0,29 | 2,61 m |
| Podesthöhe | 10 von 20 Steigungen | halbe Geschosshöhe |
| Breite beider Läufe | 1,25 + 0,10 + 1,25 | 2,60 m |

Jeder Lauf hat 10 Steigungen und 9 Auftritte.

## 5. Bad im Referenzhotel

Bad des Zimmers 101 im 1. Obergeschoss, Raum 101.B. Trennwände 12 cm, Flurwand 20 cm. Licht x = 3,10 bis 4,94 und y = 3,86 bis 5,90.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Breite | 4,94 − 3,10 | 1,84 m |
| Tiefe | 5,90 − 3,86 | 2,04 m |
| Länge aller Abwicklungen | 2 · (1,84 + 2,04) | 7,76 m |
| Lichte Höhe | eingegeben | 2,77 m |
| Tür in der Ostwand | Mitte y = 4,90, Breite 0,885 | 0,5975 + 0,885 + 0,5575 = 2,04 m |

Das Referenzhotel enthält keine Sanitärobjekte, keine Vorwand und keine Anschlüsse. Der Badplan nennt sie dort als offen. Für die Abnahme setzt der Prüffall sie ein:

| Eingabe | Lage |
|---|---|
| Installationsvorwand 15 cm | vor der Nordwand, y = 3,86 bis 4,01 |
| WC 0,40 × 0,68 m | Mitte x = 3,45, Rückseite an der Vorwand |
| Waschtisch 0,78 × 0,49 m | Mitte x = 4,30, Rückseite an der Vorwand |
| Dusche 0,95 × 0,95 m | Ecke Südwest, x = 3,10 bis 4,05, y = 4,95 bis 5,90 |
| Wandfliesen 1,2 cm, 2,00 m hoch | West-, Süd- und Ostwand |
| Anschlüsse am Waschtisch | Trinkwasser bei x = 4,30 in 0,55 m, Abwasser in 0,50 m über OKFF |
| Bewegungsfläche 0,60 × 0,40 m | vor dem Waschtisch |

| Abwicklung, von links nach rechts | Rechnung | Ergebnis |
|---|---|---|
| Nordwand, Achsen | 0,35 bis WC, 0,85 bis Waschtisch, 0,64 bis Ecke | 1,84 m |
| Ostwand | 0,5975 + 0,885 + 0,5575 | 2,04 m |
| Südwand | 0,89 frei, 0,95 Dusche | 1,84 m |
| Westwand | 0,95 Dusche, 1,09 frei einschließlich 0,15 Vorwand | 2,04 m |
| Tiefe vor der Vorwand | 2,04 − 0,15 | 1,89 m |

Die Nordwand trägt keinen Belag. Das bleibt offen.
