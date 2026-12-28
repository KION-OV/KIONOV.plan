# BIM-37 · Handrechnung Keller

Festgelegt vor dem ersten Vergleich mit dem Programm. Alle Maße, Quellen und Angaben sind frei gewählte Prüfwerte.

## Prüfhaus

Außenmaß 10,00 × 8,00 m, Außenwände 0,30 m dick, Wandachsen bei 0,15 und 9,85 m sowie 0,15 und 7,85 m. X zeigt nach rechts, Y im Plan nach unten. Die Oberkante des fertigen Fußbodens im Erdgeschoss ist Projekt-Null.

| Ebene | Lichte Höhe | Rohplatte | Bodenaufbau | Fußboden |
|---|---:|---:|---:|---:|
| Keller | 2,30 m | 0,25 m | 0,15 m | −(2,30 + 0,30) = −2,60 m |
| Erdgeschoss | 2,50 m | 0,20 m | 0,10 m | 0,00 m |

Unterkante Bodenplatte: −2,60 − 0,40 = **−3,00 m**.

## Gelände

Ebene Fläche, an der Nordseite (y = 0) auf −0,30 m, an der Südseite (y = 8) auf −2,30 m. Gefälle 0,25 m je Meter. Sockelhöhe 0,30 m über Gelände.

## Abdichtungsfläche

Die Wandabdichtung beginnt an der Unterkante der Bodenplatte und endet 0,30 m über dem Gelände.

| Seite | Länge | Gelände | Oberkante Abdichtung | Mittlere Höhe | Fläche | Erdberührt |
|---|---:|---:|---:|---:|---:|---:|
| Nord | 10 m | −0,30 | 0,00 | 3,00 m | 30,00 m² | 10 · 2,70 = 27,00 m² |
| Ost | 8 m | −0,30 bis −2,30 | 0,00 bis −2,00 | 2,00 m | 16,00 m² | 8 · 1,70 = 13,60 m² |
| Süd | 10 m | −2,30 | −2,00 | 1,00 m | 10,00 m² | 10 · 0,70 = 7,00 m² |
| West | 8 m | wie Ost | wie Ost | 2,00 m | 16,00 m² | 13,60 m² |
| Summe | 36 m | | | | **72,00 m²** | **61,20 m²** |

Bodenplatte 10 · 8 = **80,00 m²**.

Zwei Kellerfenster 1,00 × 0,60 m in der Nordwand, Mitte bei x = 2,50 und 7,50 m, Brüstung 1,50 m. Unterkante −1,10 m, Oberkante −0,50 m. Beide liegen ganz unter der Oberkante der Abdichtung: 2 · 0,60 = 1,20 m² Abzug.

- Wandabdichtung 72,00 − 1,20 = **70,80 m²**
- Abdichtung zusammen 70,80 + 80,00 = **150,80 m²**
- Anschluss Boden an Wand 2 · (10 + 8) = **36,00 m**

## Lichtschächte

Je Fenster lichte Breite 1,20 m, Ausladung 0,60 m, Wand und Boden 0,10 m dick, Sohle 0,15 m unter der Brüstung, Oberkante −0,15 m.

- Sohle −1,10 − 0,15 = **−1,25 m**
- Tiefe −0,15 + 1,25 = **1,10 m**
- Rost 1,20 · 0,60 = **0,72 m²**
- Außen 1,40 × 0,70 m, von −1,35 bis −0,15 m, also 1,20 m hoch: 1,40 · 0,70 · 1,20 = 1,176 m³. Innen 1,20 · 0,60 · 1,10 = 0,792 m³. Körper **0,384 m³**

Vor dem Lichtschacht berührt die Wand kein Erdreich, auf 1,40 m Breite von −1,35 bis −0,30 m: 1,40 · 1,05 = 1,47 m² je Schacht. Die Fenster liegen darin.

- Erdberührte Wandfläche netto 61,20 − 2,94 = **58,26 m²**

## Drainage

Abstand 0,50 m vor der Außenflucht, also ein Rechteck 11 × 9 m: Länge **40,00 m**. Rohrsohle am Hochpunkt 0,20 m unter Oberkante Rohplatte (−2,75 m), also −2,95 m. Gefälle 0,5 % über die halbe Länge: 20 · 0,005 = 0,10 m. Tiefpunkt **−3,05 m**.

## Keller 0,30 m tiefer

Die lichte Höhe steigt auf 2,60 m. Fußboden −2,90 m, Unterkante Platte −3,30 m. Die Fenster behalten ihre Brüstung und liegen 0,30 m tiefer.

- Wandabdichtung 72,00 + 36 · 0,30 = 82,80 m², ohne Fenster **81,60 m²**
- Erdberührt 61,20 + 10,80 = 72,00 m². Vor den Schächten 1,40 · (−0,30 + 1,65) = 1,89 m² je Schacht, netto 72,00 − 3,78 = **68,22 m²**
- Lichtschacht: Sohle −1,55 m, Tiefe **1,40 m**, die Oberkante bleibt bei −0,15 m
- Drainage: Länge unverändert, Hochpunkt −3,25 m, Tiefpunkt −3,35 m

## Erwartete Meldungen

- Ohne Angabe zum Anschluss Boden an Wand ist die Abdichtung auf 36,00 m unterbrochen.
- Ein Fenster im Erdreich ohne Lichtschacht unterbricht die Abdichtung.
- Eine Durchdringung ohne Abdichtung unterbricht sie an dieser Stelle.
- Ohne Wassereinwirkung bleibt die Eignung offen, auch wenn der Hersteller Einwirkungen nennt.
