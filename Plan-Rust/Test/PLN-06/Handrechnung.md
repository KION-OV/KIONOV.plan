# PLN-06 · Handrechnung zu Bewehrungs- und Montageplan

Gerechnet am 29. Dezember 2026, vor dem ersten Programmlauf. Die Werte werden nicht an das Programm angepasst.

## Prüfdecke aus Stahlbeton

Platte 5,00 × 4,00 m, d = 200 mm. Betondeckung unten und oben 30 mm, an den Stirnseiten 35 mm. Unten Ø 10 im Abstand von höchstens 150 mm, oben Ø 8 im Abstand von höchstens 200 mm, jeweils in beiden Richtungen. Die Stäbe längs x liegen außen. Stahldichte 7850 kg/m³.

Regel: Randabstand der Stabachse r = 35 mm + Ø/2. Zahl der Felder n = aufgerundet (B − 2r) / s. Stückzahl n + 1. Stablänge L − 2r.

| Pos. | Lage | Ø | r | Verteilbreite | Felder | Stück | Abstand | Länge | Gesamtlänge | Masse |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | unten, längs x | 10 | 40 mm | 3920 mm | 27 | 28 | 145,19 mm | 4920 mm | 137,760 m | 84,934 kg |
| 2 | unten, längs y | 10 | 40 mm | 4920 mm | 33 | 34 | 149,09 mm | 3920 mm | 133,280 m | 82,172 kg |
| 3 | oben, längs x | 8 | 39 mm | 3922 mm | 20 | 21 | 196,10 mm | 4922 mm | 103,362 m | 40,785 kg |
| 4 | oben, längs y | 8 | 39 mm | 4922 mm | 25 | 26 | 196,88 mm | 3922 mm | 101,972 m | 40,237 kg |

Metergewicht: Ø 10 = π/4 · 0,010² · 7850 = 0,616538 kg/m, Ø 8 = 0,394584 kg/m.

| Durchmesser | Länge | Masse |
|---|---|---|
| Ø 8 | 205,334 m | 81,022 kg |
| Ø 10 | 271,040 m | 167,106 kg |
| Summe | | **248,128 kg** |

Höhe der Stabachsen: unten längs x 35 mm und unten längs y 45 mm über der Unterseite. Oben längs x 34 mm und oben längs y 42 mm unter der Oberseite.

## Holzbalkendecke

Feld 5,00 × 4,00 m, Balken 10/20 cm längs x, Achsabstand 0,625 m. Nach der Verlegeregel aus BIM-04 liegt der erste Balken einen Achsabstand vom Plattenrand entfernt, der Rand selbst liegt auf der Wand.

- Reihen quer zu 4,00 m: abgerundet 4,00 / 0,625 = 6,4, also **6 Balken** bei 0,625 bis 3,75 m.
- Je Balken 5,00 m und 0,10 · 0,20 · 5,00 = 0,100 m³, zusammen **30,00 m und 0,600 m³**.
- Eine Masse gibt es nicht. Die Balkenlage hat keine Festigkeitsklasse und damit keine Rohdichte.

## Holzträger

BSH 16/32 cm, 4,00 m lang, Rohdichte in der Bauteilbibliothek 465 kg/m³.

- Volumen 0,16 · 0,32 · 4,00 = 0,2048 m³
- Masse 0,2048 · 465 = **95,232 kg**

## Stahlträger

HEA 240, 4,00 m lang, h = 230 mm, b = 240 mm, Steg 7,5 mm, Flansch 12 mm, ohne Ausrundungen, 7850 kg/m³.

- Fläche 2 · 0,240 · 0,012 + (0,230 − 0,024) · 0,0075 = 0,007305 m²
- Metergewicht 57,344 kg/m
- Masse 4,00 · 57,344 = **229,377 kg**

Tabellenwerte der Hersteller enthalten die Ausrundungen und liegen darüber. Für die Bestellung gilt der Tabellenwert.
