# BIM-48 · Handrechnung

Festgelegt vor dem ersten Lauf der Tests. Nach dem ersten gemeinsamen Lauf kam der Abschnitt „Gerades Stück am Ende des Bogens“ dazu. Alle Maße sind frei gewählte Prüfwerte.

## Abnahmeraum

Vier Wände, je 0,30 m dick und 2,50 m hoch: Außenputz 15 mm, Dämmung 100 mm, Tragschicht 170 mm, Innenputz 15 mm. Die Innenseite liegt links der Planrichtung.

| Wand | Verlauf | Form | Tür |
|---|---|---|---|
| 1 | (0; 0) nach (6; 0) | Bogen, Stich 1,00 m nach außen | 11, 1,00 × 2,10 m in Wandmitte |
| 2 | (6; 0) nach (6; 5) | gerade | |
| 3 | (6; 5) nach (0; 5) | Neigung 0,10 m je m Höhe nach innen | 13, 1,00 × 2,10 m in Wandmitte |
| 4 | (0; 5) nach (0; 0) | gerade | |

Der Bogen hat den Radius (3² + 1²) / 2 = **5,00 m** und den Mittelpunkt (3; 4).

## Umriss im Abstand e von den Wandachsen

e zählt nach außen positiv. An der Außenseite ist e = 0,15, an der Innenseite −0,15. In der Höhe z begrenzen ihn die Geraden x = −e und x = 6 + e, oben y = 5 + e − 0,1 · z und unten der Kreis mit R = 5 + e. Mit der halben Breite c = 3 + e trifft der Kreis die Seiten bei

y_c = 4 − √(R² − c²)

A(e; z) = 2c · (5 + e − 0,1 · z − y_c) + R² · arcsin(c/R) − c · √(R² − c²)

Über die Höhe nimmt nur der erste Teil linear ab:

V(e) = 2,50 · A(e; 0) − 2c · 0,1 · 2,50² / 2

### Gerades Stück am Ende des Bogens

Die Bogenwand endet an ihrem Achspunkt. Dahinter läuft jede Schichtgrenze gerade in Richtung des Wandendes weiter, bis sie die Nachbarwand trifft. So legt das Modell es fest. Für e > 0 liegt der Schnittpunkt hinter dem Wandende. Statt des Kreises gilt dort seine Tangente, der Umriss wird etwas größer. Für e ≤ 0 ändert sich nichts.

Der Radius am Wandende hat die Richtung (0,6; −0,8). Die Tangente beginnt bei x = 6 + 0,6 · e und reicht bis x = 6 + e. Ihre Länge ist s = 0,4 · e / 0,8 = 0,5 · e. Zwischen Tangente und Kreis liegt je Ecke rund s³ / (6 · R). Mit der senkrechten Seite genau gerechnet:

| Grenze | s | Zuschlag für beide Ecken |
|---|---:|---:|
| Außenseite | 0,0750 m | 0,0000275 m² |
| Außenputz / Dämmung | 0,0675 m | 0,0000201 m² |
| Dämmung / Tragschicht | 0,0175 m | 0,0000004 m² |

Die folgende Tabelle enthält diese Zuschläge. Ohne sie wären es außen 37,534731 m², also 0,3 cm² weniger.

| Grenze | e | y_c | A(e; 0) | V(e) |
|---|---:|---:|---:|---:|
| Außenseite | 0,150 | −0,074310 | 37,534758 m² | 91,868146 m³ |
| Außenputz / Dämmung | 0,135 | −0,066940 | 37,182657 m² | 90,997267 m³ |
| Dämmung / Tragschicht | 0,035 | −0,017462 | 34,877216 m² | 85,296166 m³ |
| Wandachse | 0 | 0 | 34,087528 m² | 83,343819 m³ |
| Tragschicht / Innenputz | −0,135 | 0,068079 | 31,125225 m² | 76,022437 m³ |
| Innenseite | −0,150 | 0,075717 | 30,804284 m² | 75,229459 m³ |

Eine zweite Rechnung mit einem Vieleck aus 200.000 Sehnen ergibt für den Kreis allein dieselben Flächen.

## Raum

- Fläche am Boden **30,804284 m²**
- Umfang: Bogen 2 · 4,85 · arcsin(2,85 / 4,85) = 6,092815, zwei Seiten je 4,85 − 0,075717 = 4,774283, gerade Seite 5,70, zusammen **21,341382 m**
- Inhalt **75,229459 m³**
- Wandseiten brutto: 6,092815 · 2,50 + 2 · (4,774283 · 2,50 − 0,1 · 2,50² / 2) + 5,70 · 2,50 · √1,01 = 52,799527 m²
- Tür 11 auf der Innenseite 2,10 · 4,85 / 5 = 2,037000 m², Tür 13 in der Neigung 2,10 · √1,01 = 2,110474 m²
- Wandseiten netto **48,652053 m²**

Zum Vergleich mit der Sehne und ohne Neigung: 5,70 · 4,70 = 26,79 m² und 66,975 m³.

## Schichten

Jede Schicht füllt den Raum zwischen zwei Umrissen. Damit zählt jede Ecke genau einmal. An der Bogenwand ist die Tür in der Schicht um den Faktor 1 + e_m / 5 breiter, e_m ist die Mitte der Schicht. An der geneigten Wand bleibt ihr Volumen gleich.

| Schicht | Brutto | Tür 11 | Tür 13 | Netto | Zulässige Abweichung |
|---|---:|---:|---:|---:|---:|
| Außenputz | 0,870878 | 0,032398 | 0,031500 | **0,806980 m³** | 0,00001 |
| Dämmung | 5,701102 | 0,213570 | 0,210000 | **5,277532 m³** | 0,0002 |
| Tragschicht | 9,273729 | 0,353430 | 0,357000 | **8,563299 m³** | 0,0006 |
| Innenputz | 0,792978 | 0,030602 | 0,031500 | **0,730876 m³** | 0,00001 |
| Summe | 16,638687 | 0,630000 | 0,630000 | **15,378687 m³** | 0,0008 |

Die Abweichung kommt aus der Stirnfläche der Bogenwand. Das Programm führt sie zwischen zwei Schichtgrenzen gleichmäßig über Achslänge und Tiefe. In der Tragschicht liegt sie dadurch höchstens 0,2 · 0,085 · 0,17 / 4 = 0,7 mm neben der Geraden der Handrechnung. Auf 0,19 m Länge, 2,50 m Höhe und zwei Ecken sind das 0,0005 m³.

## Platte und Hülle

- Geschossplatte und Dachplatte auf den Wandachsen: 30 + 25 · arcsin(0,6) − 12 = **34,087528 m²** statt 30 m²
- Brutto-Grundfläche an der Außenseite am Wandfuß **37,534758 m²** statt 6,30 · 5,30 = 33,39 m²

## Schnitt quer durch die Mitte

Weg bei x = 3 ab y = −3. Die Innenseite der Bogenwand liegt bei y = −0,85, die der geneigten Wand am Fuß bei 4,85. Der Raum reicht im Schnitt von **2,15 bis 7,85 m**.

## Derselbe Raum mit geraden Wänden

Rechtecke (6 + 2e) · (5 + 2e), Türen je 2,10 m².

| Größe | Brutto | Netto |
|---|---:|---:|
| Außenputz | 0,3471 · 2,50 = 0,867750 | **0,804750 m³** |
| Dämmung | 2,2680 · 2,50 = 5,670000 | **5,250000 m³** |
| Tragschicht | 3,6720 · 2,50 = 9,180000 | **8,466000 m³** |
| Innenputz | 0,3129 · 2,50 = 0,782250 | **0,719250 m³** |
| Raumfläche, Umfang, Inhalt | | **26,79 m², 20,80 m, 66,975 m³** |
| Wandseiten | 52,00 | **47,80 m²** |
| Platte, Brutto-Grundfläche | | **30,00 m², 33,39 m²** |
