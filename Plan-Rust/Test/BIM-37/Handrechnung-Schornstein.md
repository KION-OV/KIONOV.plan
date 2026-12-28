# BIM-37 · Handrechnung Schornstein

Festgelegt vor dem ersten Vergleich mit dem Programm. Alle Maße, Quellen und Angaben sind frei gewählte Prüfwerte.

## Prüfhaus

Keller und Erdgeschoss aus der [Handrechnung Keller](Handrechnung-Keller.md): Fußboden Keller −2,60 m, Erdgeschoss 0,00 m, lichte Höhe Erdgeschoss 2,50 m. Dazu:

- Decke über dem Keller: Rohplatte 0,20 m, Bodenaufbau 0,10 m, zusammen von −0,30 bis 0,00 m
- Dachplatte über dem Erdgeschoss: 0,20 m, von 2,50 bis 2,70 m
- Satteldach über 10,00 × 8,00 m, Neigung 3 : 4 (cos 0,8), Traufe 3,00 m, First entlang x bei y = 4, Überstand 0,50 m, Dachtyp „Ziegeldach · Sparren 200“

First: 3,00 + 4 · 0,75 = **6,00 m**.

## Zug

Mitte bei x = 6,00 m, y = 2,50 m. Er steht auf dem Kellerboden, Fuß 0,00 m über dem Fußboden.

| Schale | Dicke |
|---|---:|
| Innenrohr Schamotte | 0,02 m |
| Wärmedämmung | 0,04 m |
| Mantelstein Leichtbeton | 0,06 m |

Lichter Querschnitt 0,20 × 0,20 m, 0,04 m². Außenmaß 0,20 + 2 · 0,12 = **0,44 × 0,44 m**. Oberkante 1,60 m über der Dachfläche an der Mitte.

- Dachfläche an der Mitte: 3,00 + 2,50 · 0,75 = 4,875 m
- Oberkante 4,875 + 1,60 = **6,475 m**, über First 6,475 − 6,00 = **0,475 m**
- Zuglänge 6,475 + 2,60 = **9,075 m**

| Schale | Querschnitt | Volumen |
|---|---:|---:|
| Innenrohr | 0,24² − 0,20² = 0,0176 m² | 0,15972 m³ |
| Wärmedämmung | 0,32² − 0,24² = 0,0448 m² | 0,40656 m³ |
| Mantelstein | 0,44² − 0,32² = 0,0912 m² | 0,82764 m³ |
| Summe | 0,1536 m² | **1,39392 m³** |

## Aussparungen

Fuge zu massiven Decken 0,02 m, Abstand zu Holz 0,05 m.

- Decke über dem Keller und Dachplatte: 0,44 + 2 · 0,02 = 0,48 m, je 0,48² = **0,2304 m²**. Bei 0,20 m Dicke je 0,04608 m³
- Dach, waagerecht gemessen: 0,44 + 2 · 0,05 = 0,54 m, 0,54² = 0,2916 m²
- In der Dachebene: 0,2916 / 0,8 = **0,3645 m²**

Der Zug schneidet zwei Platten und eine Dachfläche. Die Bodenplatte im Keller bleibt geschlossen.

Eine Abdichtung unter der Bodenplatte wird vom Zug nicht berührt.

## Feuerstätte

Ofen im Erdgeschoss, Mitte bei x = 6,00 m, y = 3,60 m, 0,50 m breit, 0,45 m tief, 1,10 m hoch. Rauchrohr mit 0,15 m Durchmesser, Anschluss 1,50 m über dem Fußboden.

- Lotrecht ab Oberkante Ofen: 1,50 − 1,10 = 0,40 m
- Waagerecht bis zur Außenseite des Zugs: 3,60 − (2,50 + 0,22) = 0,88 m
- Rauchrohr **1,28 m**

## Keller 0,30 m tiefer

- Fußboden Keller −2,90 m, Oberkante unverändert 6,475 m, Zuglänge **9,375 m**
- Volumen 0,1536 · 9,375 = **1,44 m³**
- Die Aussparungen behalten Lage und Größe

## Dach 0,50 m höher

- Traufe 3,50 m, Oberkante 6,975 m, Zuglänge **9,575 m**. Die Höhe über der Dachfläche bleibt 1,60 m

## Erwartete Meldungen

- Ohne Abstand zu Holz bleibt der Abstand am Dach offen. Die Öffnung hat dann nur das Außenmaß 0,44 × 0,44 m
- Ohne Reinigungsöffnung bleibt sie offen
- Steht der Zug unter dem First, ist die Dachdurchführung ungültig und schneidet keine Öffnung
- Ohne Dachmodell endet der Zug über der Dachplatte und der Dachanschluss bleibt offen
