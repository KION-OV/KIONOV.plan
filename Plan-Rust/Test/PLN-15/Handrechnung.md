# PLN-15 · Handrechnung

Stand 29. Dezember 2026. Die Werte stehen vor dem ersten Lauf fest und werden nicht an das Programm angepasst. Das Prüfhaus ist synthetisch, alle Maße sind frei gewählt.

## Prüfhaus

Rechteck 8,00 × 6,00 m außen, Nullpunkt an der Außenecke. Zwei Geschosse, EG und 1. OG.

| Bauteil | Maß |
|---|---|
| Außenwände W-01 bis W-04 | 0,24 m, Achsen auf 0,12 / 7,88 und 0,12 / 5,88 |
| Innenwand W-05 | 0,24 m, Achse X 5,00 |
| Lichte Höhe EG | 2,60 m |
| Fußbodenaufbau | 0,11 m in beiden Geschossen |
| Bodenplatte | 0,25 m |
| Decke über EG | 0,20 m |
| Unterzug T-01 | 0,30 × 0,50 m, Achse Y 3,00 von X 0,24 bis 4,88 |
| Stütze S-01 | 0,30 × 0,30 m bei X 2,56 / Y 3,00, unter dem Unterzug |
| Luftraum in der Decke | X 6,00 bis 7,00, Y 1,00 bis 3,40 |
| Deckendurchbruch | 0,30 × 0,20 m, Mitte X 2,00 / Y 1,50 |
| Wanddurchbruch in W-05 | 0,40 × 0,25 m, Mitte Y 2,24, 2,30 m über Fertigfußboden |

W-01 bis W-05 sind als tragend belegt.

## Höhen

| Höhe | Rechnung | Wert |
|---|---|---|
| OK Rohboden EG | 0,00 − 0,11 | −0,110 |
| UK Bodenplatte | −0,11 − 0,25 | −0,360 |
| UK Decke über EG | 0,00 + 2,60 | +2,600 |
| OK Rohdecke über EG | 2,60 + 0,20 | +2,800 |
| Fertigfußboden 1. OG | 2,80 + 0,11 | +2,910 |
| UK Unterzug | 2,60 − 0,50 | +2,100 |

## Decke über EG

| Größe | Rechnung | Wert |
|---|---|---|
| Brutto | 8,00 × 6,00 | 48,0000 m² |
| Luftraum | 1,00 × 2,40 | 2,4000 m² |
| Durchbruch | 0,30 × 0,20 | 0,0600 m² |
| Netto | 48,00 − 2,40 − 0,06 | 45,5400 m² |
| **Beton** | 45,54 × 0,20 | **9,1080 m³** |
| Außenrand | 2 × (8,00 + 6,00) | 28,0000 m |

Die Mengenliste führt Beton, Nettofläche und Außenrand. Diese drei Werte müssen gleich sein.

### Schalfläche

Auf tragenden Wänden und Unterzügen braucht die Decke keine Schalung.

| Teil | Rechnung | Wert |
|---|---|---|
| Auflager Außenwände | 48,00 − 7,52 × 5,52 | 6,4896 m² |
| Auflager W-05 | 0,24 × 5,52 | 1,3248 m² |
| Unterzug | 0,30 × 4,64 | 1,3920 m² |
| Untersicht | 45,54 − 6,4896 − 1,3248 − 1,392 | 36,3336 m² |
| Deckenrand | 28,00 × 0,20 | 5,6000 m² |
| Ränder der Öffnungen | (6,80 + 1,00) × 0,20 | 1,5600 m² |
| **Schalfläche** | 36,3336 + 5,60 + 1,56 | **43,4936 m²** |

Die Stütze steht ganz unter dem Unterzug und zählt nicht noch einmal.

Unterzug für sich: Beton 0,30 × 0,50 × 4,64 = 0,6960 m³. Seiten und Boden (2 × 0,50 + 0,30) × 4,64 = 6,0320 m², ohne Abzug des Stützenkopfs.

## Durchbrüche

| Angabe | Decke | Wand W-05 |
|---|---|---|
| Lage | X 2,00 − 0,15 = 1,850 m und Y 1,50 − 0,10 = 1,400 m ab Deckenrand | 2,24 − 0,20 − 0,24 = 1,800 m ab Innenkante W-01 |
| Rest bis zur anderen Kante | X 5,850 m, Y 4,400 m | 5,76 − 2,44 = 3,320 m |
| Kontrolle | 1,85 + 0,30 + 5,85 = 8,00 und 1,40 + 0,20 + 4,40 = 6,00 | 1,80 + 0,40 + 3,32 = 5,52 |
| Breite × Höhe | 300 × 200 mm | 400 × 250 mm |
| Tiefe | 200 mm | 240 mm |
| UK über Rohdecke | entfällt | 2,30 − 0,125 + 0,11 = 2,285 m |
| UK über ±0,00 | +2,600 | +2,175 |

## Fundamente

Oberkante aller Fundamente ist die Unterkante der Bodenplatte bei −0,360.

| Fundament | Lage | Breite × Höhe | Unterkante | Beton |
|---|---|---|---|---|
| SF 01 | Y 0,12, X −0,13 bis 8,13, Länge 8,26 m | 0,50 × 0,80 | −1,160 | 3,3040 m³ |
| SF 02 | Y 5,88, X −0,13 bis 8,13, ab 4,00 m tiefer | 0,50 × 0,80 / 1,10 | −1,160 / −1,460 | 0,50 × (4,00 × 0,80 + 4,26 × 1,10) = 3,9430 m³ |
| SF 03 | X 0,12, Y 0,37 bis 5,63, Länge 5,26 m | 0,50 × 0,80 | −1,160 | 2,1040 m³ |
| SF 04 | X 7,88, sonst wie SF 03 | 0,50 × 0,80 | −1,160 | 2,1040 m³ |
| EF 01 | Mitte X 2,56 / Y 3,00 | 1,00 × 1,00 × 0,50 | −0,860 | 0,5000 m³ |

- Fundamente zusammen: 3,304 + 3,943 + 2 × 2,104 + 0,500 = 11,9550 m³
- Bodenplatte: 48,00 × 0,25 = 12,0000 m³
- Projektnull 412,30 m: Unterkante SF 01 = 412,30 − 1,16 = 411,14 m
- Überstand der Fundamente vor der Außenkante: 0,25 − 0,12 = 0,13 m

## Papiermaße bei 1:50

- Decke 8,00 × 6,00 m: 160 × 120 mm
- Deckendurchbruch 300 × 200 mm: 6 × 4 mm
- Wanddurchbruch im Grundriss 0,40 × 0,24 m: 8 × 4,8 mm
