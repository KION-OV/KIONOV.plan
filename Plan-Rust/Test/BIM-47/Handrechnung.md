# BIM-47 · Handrechnung

Alle Sollwerte standen vor dem ersten Programmlauf fest. Maße, Produkte und Angaben sind frei gewählte Prüfwerte. Die Nummern folgen den Lücken, die beim Zusammenführen der Pakete offen blieben.

## 2 · Öffnungen in der Dachplatte und Leitungen

Musterhaus mit einem Geschoss und Flachdach, die Einbauten stammen aus [BIM-24](../BIM-24/Dacheinbau.md): Lichtkuppel 1,20 × 1,20 m bei x = 6 m und y = 4 m, Lüfter Ø 200 mm bei x = 9 m und y = 4 m. Die Leitungen haben keine Reserve.

| Leitung | Rechnung | Erwartet |
|---|---|---|
| Kanal 250 × 150 mm, lotrecht bei x = 6 m, ohne Lichtkuppel | Platte geschlossen | Kollision |
| derselbe Kanal mit Lichtkuppel | 6 + 0,125 = 6,125 m, Öffnung bis 6,600 m | frei |
| Kanal bei x = 6,45 m | 6,45 + 0,125 = 6,575 m | frei |
| Kanal bei x = 6,48 m | 6,48 + 0,125 = 6,605 m | Kollision |
| Leitung 100 × 100 mm im Lüfter | Ecke bei 50 · √2 = 70,7 mm, Radius 100 mm | frei |
| Leitung 150 × 150 mm im Lüfter | Ecke bei 75 · √2 = 106,1 mm | Kollision |
| waagerecht in der Platte von 5,5 bis 6,5 m | Öffnung von 5,4 bis 6,6 m | frei |
| waagerecht in der Platte von 5,5 bis 7,0 m | Rest 6,6 bis 7,0 m | Kollision, Mitte bei 6,8 m |

Dreieckiger Luftraum mit den Ecken 2 / 1, 4 / 1 und 2 / 3, seine Schräge liegt auf x + y = 5. Eine Leitung von 200 × 200 mm bei 2,5 / 1,5 hat ihre äußerste Ecke bei 2,6 + 1,6 = 4,2 und ist frei. Bei 2,95 / 1,95 liegt die Ecke bei 3,05 + 2,05 = 5,1 über der Platte.

## 1 · Einbauten in der Abschnittsgrenze zum Dach

Prüfhaus aus [BRA-01](../BRA-01/Brandabschnitte.md) mit 10 × 6 m und zwei Geschossen, darüber ein Flachdach mit 2 % Gefälle. BA 1 ist oben Raum A mit 4 × 6 m, BA 2 oben Raum B mit 6 × 6 m ohne den Schacht von 2 × 2 m. Das Maß bergauf ist im Grundriss durch √1,0004 = 1,00019998 geteilt.

| Einbau | Lage x / y | Rechnung | Fläche m² |
|---|---|---|---:|
| Lichtkuppel 1, 1,20 × 1,20 m | 7,5 / 4,0 über BA 2 | 1,44 / 1,00019998 | 1,439712 |
| Lichtkuppel 2, 1,20 × 1,20 m | 4,0 / 4,5 über der Wand | je Seite 1,439712 / 2 | 0,719856 |
| Lüfter 1, Ø 200 mm | 2,0 / 3,0 über BA 1 | π · 0,01 | 0,031416 |

| Dachfläche | Brutto m² | Einbauten m² | Netto m² |
|---|---:|---:|---:|
| BA 1 gegen außen | 4 · 6 = 24 | 0,719856 + 0,031416 = 0,751272 | 23,248728 |
| BA 2 gegen außen | 6 · 6 − 2 · 2 = 32 | 1,439712 + 0,719856 = 2,159568 | 29,840432 |

Erwartete Meldungen: Lichtkuppel 1 öffnet das Dach über BA 2 auf 1,44 m² und ist nicht belegt. Lichtkuppel 2 liegt über BA 1 und BA 2. Eine Leitung 100 × 100 mm passt durch den Lüfter, eine Leitung 250 × 250 mm nicht (halbe Seite 125 mm, Radius 100 mm).
