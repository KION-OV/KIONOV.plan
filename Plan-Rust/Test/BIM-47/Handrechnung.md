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
