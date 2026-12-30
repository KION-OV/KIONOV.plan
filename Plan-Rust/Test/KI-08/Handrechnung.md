# KI-08 · Handrechnung zu den beiden Gebäuden

Die Sollwerte wurden vor dem ersten Vergleich mit dem Programm festgelegt. Ein Wert wurde danach berichtigt, siehe Abschnitt 3. Beschreibung und Gebäude sind erfunden.

> Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau

## 1 Verstanden und angenommen

| Angabe | Wert | Herkunft |
| --- | --- | --- |
| Wohnungen | 6 | Text |
| Barrierefrei geplant | 2 | Text |
| Gelände | Hang | Text |
| Bauweise | Holz | Text |
| Zimmer je Wohnung | 3 | Annahme |
| Wohnfläche je Wohnung | 75 m² | Annahme |
| Geschosse, Dach | je Variante | Annahme |
| Untergeschoss | ja, wegen Hang | Annahme |
| Aufzug | nein | Annahme |
| Balkone | ja | Annahme |

Vier Angaben stammen aus dem Text, sieben sind angenommen.

## 2 Kompaktes Haus mit Treppenraum

Zwei Wohnungen je Geschoss ergeben 6 / 2 = 3 Wohngeschosse. Dazu kommt das Untergeschoss, zusammen 4 Geschosse. Der Treppenraum ist 5,50 m breit und 6,00 m tief, jeweils in den Achsen. Eine Wohnung reicht 6,30 m bis zur Achse des Treppenraums, das Haus ist 11,20 m tief.

Breite: 2 × 6,30 + 5,50 = 18,10 m in den Achsen.

Wanddicken: außen 400 mm, Treppenraum und Wohnungstrennwand 240 mm, tragende Innenwand 140 mm, leichte Wand 120 mm. Abgezogen wird jeweils die halbe Dicke.

| Raum | Rechnung in m | Fläche |
| --- | --- | ---: |
| Flur | (6,30 − 1,50 − 0,06 − 0,12) × (1,80 − 2 × 0,07) = 4,62 × 1,66 | 7,669 m² |
| Wohnen, Essen, Kochen | (6,30 + 2,75 − 0,12 − 3,06) × (5,20 − 0,20 − 0,07) = 5,87 × 4,93, abzüglich 0,05 × 2,75 unter der dickeren Wand des Treppenraums | 28,802 m² |
| Schlafen | (4,10 − 0,20 − 0,06) × (4,20 − 0,20 − 0,07) = 3,84 × 3,93 | 15,091 m² |
| Kind | (3,00 − 0,20 − 0,06) × 4,93 = 2,74 × 4,93 | 13,508 m² |
| Bad | (2,20 − 0,06 − 0,12) × 3,93 = 2,02 × 3,93 | 7,939 m² |
| Abstellraum | (1,50 − 0,20 − 0,06) × 1,66 = 1,24 × 1,66 | 2,058 m² |
| **Wohnung** | | **75,067 m²** |

Alle sechs zusammen: 6 × 75,067 = 450,402 m², das sind 0,402 m² mehr als verlangt.

Bruttofläche: 4 × (18,10 + 0,40) × (11,20 + 0,40) = 4 × 214,60 = 858,40 m².

## 3 Südriegel mit Flur

√(6 / 1,5) = 2 Wohngeschosse mit je 3 Wohnungen. Am Hang liegt das untere davon als Hanggeschoss unter dem Eingang. Zusammen sind es 2 Geschosse. Eine Wohnung ist 11,30 m breit, das Haus 9,40 m tief.

Breite: 5,50 + 3 × 11,30 = 39,40 m in den Achsen.

Die Südräume wachsen gleichmäßig von 4,20 + 2,70 + 3,30 = 10,20 m auf 11,30 m, also um den Faktor 1,10784. Daraus folgen die Achsmaße 4,653 m, 2,991 m und 3,656 m. Die Räume sind 9,40 − 4,40 − 0,20 − 0,07 = 4,73 m tief.

| Raum | Rechnung in m | Fläche |
| --- | --- | ---: |
| Flur | (11,30 − 2,60 − 1,70 − 0,12) × (2,40 − 0,12 − 0,07) = 6,88 × 2,21 | 15,205 m² |
| Wohnen, Essen, Kochen | (4,653 − 0,12 − 0,06) × 4,73 | 21,157 m² |
| Kind | (2,991 − 0,12) × 4,73 | 13,581 m² |
| Schlafen | (3,656 − 0,06 − 0,12) × 4,73 | 16,441 m² |
| Bad | (2,60 − 0,12 − 0,06) × 2,21 = 2,42 × 2,21 | 5,348 m² |
| Abstellraum | (1,70 − 0,06 − 0,12) × 2,21 = 1,52 × 2,21 | 3,359 m² |
| **Wohnung** | | **75,091 m²** |

Die östliche Wohnung jedes Geschosses grenzt an die 400 mm dicke Außenwand statt an eine 240 mm dicke Trennwand. Abstellraum und Schlafzimmer sind dort 0,08 m schmaler: 0,08 × (2,21 + 4,73) = 0,555 m². Diese Wohnung hat 75,091 − 0,555 = 74,536 m². Alle sechs zusammen: 4 × 75,091 + 2 × 74,536 = 449,436 m², das sind 0,564 m² weniger als verlangt.

**Berichtigung:** In der ersten Fassung galt 75,091 m² für alle Wohnungen des Riegels. Der Vergleich mit dem Programm zeigte 0,555 m² Abweichung bei der östlichen Wohnung. Ursache war die übersehene Außenwand in dieser Rechnung, nicht das Programm.

Bruttofläche: 2 × (39,40 + 0,40) × (9,40 + 0,40) = 2 × 390,04 = 780,08 m².

## 4 Tageslicht

Entwurfsregel: Fensterfläche mindestens ein Achtel der Bodenfläche, also 0,125. Das ist eine Vorgabe dieses Entwurfs und kein Nachweis.

| Raum | Nötig | Gewählt | Anteil |
| --- | ---: | --- | ---: |
| Haus 1, Wohnen, Süden | 3,600 m² | Hebeschiebetür 2,51 × 2,26 = 5,673 m² | 0,197 |
| Haus 1, Schlafen, Norden | 1,886 m² | Fenster 1,51 × 1,385 = 2,091 m² | 0,139 |
| Haus 1, Kind, Süden | 1,689 m² | Fenster 2,091 m² | 0,155 |
| Haus 2, Wohnen, Süden | 2,645 m² | Hebeschiebetür 5,673 m² | 0,268 |
| Haus 2, Kind, Süden | 1,698 m² | Fenster 2,091 m² | 0,154 |
| Haus 2, Schlafen, Süden | 2,055 m² | Fenster 2,091 m² | 0,127 |

## 5 Holzbalkendecke

Größte Stützweite: 6,00 m im Treppenraum. Balken 120 × 280 mm alle 0,625 m, ständige Last 2,3 kN/m², Nutzlast 1,5 kN/m². Das ist eine Entwurfsrechnung für einen einzelnen Balken und kein Nachweis.

- Bemessungslast: (1,35 × 2,3 + 1,5 × 1,5) × 0,625 = 3,35 kN/m
- Biegemoment: 3,35 × 6,00² / 8 = 15,1 kNm
- Widerstandsmoment: 0,12 × 0,28² / 6 = 1,568 · 10⁻³ m³
- Biegespannung: 15,1 / 1,568 = 9,6 N/mm². Mit 14,8 N/mm² zulässig (C24, mittlere Lastdauer) sind das 65 %.
- Durchbiegung: 5 × 2,375 × 6,00⁴ / (384 × 11 · 10⁶ × 2,195 · 10⁻⁴) = 0,0166 m, also 1/361 der Stützweite

Mit 240 mm Höhe wären es rund 1/230. Deshalb gelten 280 mm.

## 6 Zulässige Abweichung

Längen und Flächen dürfen um höchstens 0,02 m oder 0,02 m² abweichen, Stückzahlen gar nicht.
