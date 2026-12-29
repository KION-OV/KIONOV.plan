# STR-09 · Handrechnung zu den drei Umbauzuständen

Stand 29. Dezember 2026 · Diese Werte stehen vor dem ersten Programmlauf fest. Sie folgen aus den Maßen des [Referenzumbaus](../BIM-31/Referenzumbau.md) und den Lastannahmen aus [LIVE-05](../LIVE-05/Handrechnung.md). Den Stand des Vergleichs nennt der [Bericht](Umbauzustaende.md).

## 1 · Aufgabe

Im Erdgeschoss des Referenzumbaus wird die tragende Wand A (y 5,00) zwischen x 8,50 und 11,50 abgebrochen. Die Tür bei x 9,50 entfällt vorher. Danach trägt dort ein Stahlträger HEB 300 mit 3,00 m Länge. Während des Umbaus stehen zwei Abfangungen mit je 3,00 m Länge bei y 4,40 und y 5,60.

Betrachtet wird die Holzbalkendecke über dem Erdgeschoss mit den Achsmaßen 12,00 × 10,00 m. Die Balken spannen von Nord nach Süd. Jeder Balken liegt von Auflager zu Auflager, über inneren Auflagern gilt ein Gelenk.

## 2 · Lasten

| Last | Rechnung | G | Q |
| --- | --- | ---: | ---: |
| Decke | 5 · (0,10 · 0,20 / 0,625 + 0,025) + 1 · 0,10 · 0,84 + 5 · 0,025 + 1,685 | 2,179 kN/m² | 1,5 kN/m² |
| Wand 24 cm, 3,24 m hoch | (18 · 0,21 + 20 · 0,03) · 3,24 | 14,191 kN/m | |
| Wand 12 cm, 3,24 m hoch | (18 · 0,10 + 20 · 0,02) · 3,24 | 7,128 kN/m | |
| Außenwand 50 cm, 3,24 m hoch | (18 · 0,32 + 20 · 0,04 + 1 · 0,14) · 3,24 | 21,708 kN/m | |

Die Treppe spart in beiden Decken die Fläche x 3,82 bis 7,33 und y 3,75 bis 4,85 aus. Das sind 3,861 m². Je Decke bleiben 116,139 m². Auf der Breite 3,51 m hängen die Balken im Nordfeld nur an einem Auflager: 3,75 m gehen zur Nordwand, 0,15 m zu Wand A.

Einzugsflächen der ungestörten Decke:

- Nordwand 8,49 · 2,5 + 3,51 · 3,75 = 34,388 m²
- Wand A 8,49 · 2,5 + 3,51 · 0,15 + 12 · 2,5 = 51,752 m²
- Südwand 12 · 2,5 = 30,000 m²

**Aus dem Obergeschoss** stehen auf der Decke:

| Wand | Lage | G | Q |
| --- | --- | ---: | ---: |
| A | y 5,00, 12 m | 14,191 + 51,752 · 2,179 / 12 = 23,589 kN/m | 51,752 · 1,5 / 12 = 6,469 kN/m |
| B | y 2,60, 12 m | 7,128 kN/m | |
| C | x 6,00, y 0 bis 2,60 | 7,128 kN/m | |
| D | x 8,00, y 5,00 bis 10,00 | 7,128 kN/m | |
| Nord | über der Nordwand | 260,496 + 74,930 = 335,426 kN | 51,581 kN |
| Süd | über der Südwand | 260,496 + 65,370 = 325,866 kN | 45,000 kN |

Kniestock und Dach stehen genau über Nord- und Südwand, die Giebel über West- und Ostwand. Diese Kräfte gehen ohne Umweg über die Decke hinunter und bleiben in allen drei Zuständen gleich. Sie sind hier abgezogen, im Test ebenso. West- und Ostwand nehmen aus der Decke nichts auf, weil die Balken parallel dazu laufen.

## 3 · Vor dem Umbau

| Anteil G in kN | Nord | Wand A | Süd |
| --- | ---: | ---: | ---: |
| Decke | 74,930 | 112,767 | 65,370 |
| Wand B, Hebel 2,6 / 5, neben der Treppe ganz zur Nordwand | 54,067 | 31,469 | |
| Wand C | 18,533 | | |
| Wand D | | 17,820 | 17,820 |
| Wände A, Nord, Süd im Obergeschoss | 335,426 | 283,062 | 325,866 |
| **Summe G** | **482,956** | **445,118** | **409,056** |
| **Summe Q** | **103,163** | **155,255** | **90,000** |

Zusammen G 1337,130 kN und Q 348,417 kN. Das entspricht den Lasten.

Auf den 3,00 m, die entfallen, liegen davon G 15 · 2,179 + 3 · 3,707 + 3 · 23,589 = 114,570 kN und Q 22,5 + 19,407 = 41,907 kN. Das sind **52,2 kN je Meter**.

## 4 · Während des Umbaus mit Abfangung

Im Streifen von 3,00 m haben die Balken nun Felder von 4,40, 1,20 und 4,40 m. Die Einzugslängen sind 2,2, 2,8, 2,8 und 2,2 m.

| Anteil G in kN | Nord | A links | A rechts | Abfangung y 4,40 | Abfangung y 5,60 | Süd |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Decke | 72,969 | 74,634 | 5,448 | 18,304 | 18,304 | 63,409 |
| Wand B, im Streifen Hebel 2,6 / 4,4 | 52,551 | 18,496 | 1,853 | 12,636 | | |
| Wand C | 18,533 | | | | | |
| Wand D | | 17,820 | | | | 17,820 |
| Wände im Obergeschoss | 335,426 | 200,502 | 11,794 | 35,383 | 35,383 | 325,866 |
| **Summe G** | **479,479** | **311,452** | **19,095** | **66,323** | **53,686** | **407,095** |
| **Summe Q** | **101,813** | **106,363** | **6,984** | **22,303** | **22,303** | **88,650** |

Zusammen wieder G 1337,130 kN und Q 348,417 kN.

Bemessungslast der Abfangung bei y 4,40: 1,35 · 66,323 + 1,5 · 22,303 = 122,99 kN, also **41,0 kN je Meter**. Bei einem Stützenabstand von 1,00 m trägt jede Stütze 41,0 kN. Bei y 5,60 sind es 35,3 kN.

## 5 · Nach dem Umbau mit Träger

| kN | Nord | A links | A rechts | Träger | Süd | Summe |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **G** | **482,956** | **311,452** | **19,095** | **114,570** | **409,056** | 1337,129 |
| **Q** | **103,163** | **106,363** | **6,984** | **41,907** | **90,000** | 348,417 |

Der Träger wiegt 0,01491 m² · 78,5 kN/m³ = 1,170 kN/m, zusammen 3,51 kN. Jedes Ende gibt G 59,04 kN und Q 20,95 kN an die Wandreste ab. Bemessungslast des Trägers: 1,35 · 118,08 + 1,5 · 41,907 = **222,3 kN**.

## 6 · Grenzfall ohne Abfangung

Ohne Abfangung spannt die Decke im Streifen über **10,00 m** statt 5,00 m. Nord erhält G 540,242 kN und Q 124,117 kN, Süd G 466,341 kN, die Wandreste bleiben bei 330,547 kN. Die Summe ist wieder 1337,130 kN. Das rechnerische Gleichgewicht allein zeigt den Mangel also nicht. Erwartet wird deshalb eine Warnung mit diesen Angaben:

- betroffen ist die Decke über dem Erdgeschoss,
- 3,00 m der Wand haben im Bauzustand kein Auflager und keine Abfangung,
- dort lagen bisher rund 52 kN je Meter,
- der ungünstigste Zustand ist „während des Umbaus“.

Steht nur eine der beiden Abfangungen, bleibt es bei einer Warnung. Über der Wand gestoßene Balken verlieren auf der freien Seite ihr Auflager.

## 7 · Toleranz

Zugelassen sind 0,5 % je Auflagerkraft, mindestens 0,5 kN, und 0,01 % für die Summe der Lasten. Die Toleranz deckt gerundete Maße der Treppenöffnung ab. Sie wurde vor dem ersten Lauf festgelegt.
