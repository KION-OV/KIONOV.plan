# LAND-11 · Handrechnung

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

Regen und Abflussbeiwerte sind frei gewählte Rechenwerte und keine Bemessungsvorgaben.

## 1 · Zufahrt und Kellereingang

Grundlage ist das [Hanggrundstück 24 × 24 m](../LAND-05/Hanggrundstueck.csv) mit z = 101 − 0,05 · y. Das Haus steht auf X 8 bis 16 und Y 8 bis 16. Der Kellereingang nimmt die ganze Nordseite von H1 (8 | 8) bis H2 (16 | 8) ein. Seine Schwelle liegt auf 100,60 m, also genau auf Geländehöhe.

Die Zufahrt führt von (12 | 0) nach (12 | 6) und ist 4,00 m breit, X 10 bis 14.

**Vorher.** Das Ende liegt auf dem Gelände, 101 − 0,05 · 6 = 100,70 m. Das Wasser fließt überall genau nach Süden.

| Fläche | Rechnung | m² |
| --- | --- | ---: |
| Grundstück | 24 · 24 | 576 |
| Haus | 8 · 8 | 64 |
| Gelände ohne Haus | 576 − 64 | 512 |
| Einzugsgebiet Kellereingang | 8 · 8 | 64 |
| davon Zufahrt | 4 · 6 | 24 |
| davon Grünfläche | 64 − 24 | 40 |
| über die Südgrenze | 512 − 64 | 448 |

**Nachher.** Das Ende der Zufahrt liegt auf 101,30 m. Sie steigt mit 0,30 / 6 = 5 % zum Haus und fällt damit zur Straße. Ihre 24 m² laufen über die Nordgrenze. Von der Zufahrt erreicht kein Wasser mehr den Kellereingang. Die Summe aller Einzugsgebiete bleibt 512 m².

**Wassermenge.** Regen 300 l/(s·ha) über 10 min: 300 · 600 / 10 000 = 18 l/m². Abflussbeiwert Zufahrt 0,9, Grünfläche 0,3.

| | abflusswirksam | Volumen |
| --- | ---: | ---: |
| Kellereingang vorher | 24 · 0,9 + 40 · 0,3 = 33,6 m² | 33,6 · 18 = 604,8 l = **0,6048 m³** |
| Südgrenze vorher | 448 · 0,3 = 134,4 m² | 2419,2 l = **2,4192 m³** |
| Gelände gesamt, vorher und nachher | 24 · 0,9 + 488 · 0,3 = 168,0 m² | 3024 l = **3,024 m³** |
| Zufahrt über die Nordgrenze nachher | 24 · 0,9 = 21,6 m² | 388,8 l = **0,3888 m³** |

## 2 · Senke mit Volumen und Überlauf

Grundstück 10 × 10 m. Die Mitte (5 | 5) liegt auf 100,00 m, drei Ecken auf 101,00 m und die Ecke (0 | 0) auf 100,50 m. Die Senke läuft bei 100,50 m an dieser Ecke über.

- Zwei Dreiecke zwischen Mitte und zwei Ecken auf 101,00 m: Der Wasserspiegel schneidet auf halber Höhe. Volumen je 1/3 · 25 · 1,00 · (1/2)³ = 1,041667 m³, Wasserfläche je 25 / 4 = 6,25 m².
- Zwei Dreiecke mit der Ecke auf 100,50 m: Wasserfläche je 25 / 2 = 12,5 m². Die Tiefe ist an der Mitte 0,50 m und an den beiden anderen Ecken 0. Volumen je 12,5 · 0,50 / 3 = 2,083333 m³.

Volumen 2 · 1,041667 + 2 · 2,083333 = **6,25 m³**, Wasserfläche 2 · 6,25 + 2 · 12,5 = **37,5 m²**, Einzugsgebiet **100 m²**.

| Regen, Abflussbeiwert 1 | Zulauf | bleibt in der Senke | läuft über |
| --- | ---: | ---: | ---: |
| 300 l/(s·ha), 10 min | 100 · 18 l = 1,80 m³ | 1,80 m³ | 0 |
| 250 l/(s·ha), 60 min = 90 l/m² | 9,00 m³ | 6,25 m³ | **2,75 m³** |

## 3 · Bordstein lenkt um

Ebene Fläche 10 × 10 m mit 5 % Gefälle nach Süden. Eine Öffnung liegt von (4 | 8) bis (6 | 8) auf Geländehöhe.

- Ohne Bordstein: Einzugsgebiet 2 · 8 = **16 m²**.
- Bordstein von (2 | 5) nach (8 | 6). Über der Öffnung liegt er im Mittel bei Y = 5 + (5 − 2) / 6 = 5,5. Es bleiben 2 · (8 − 5,5) = **5 m²**. Das abgefangene Wasser läuft am Bordstein entlang zu (8 | 6) und dann zur Südgrenze. Die Summe bleibt 100 m².

## 4 · Rinne und Mulde

Dieselbe Fläche wie in Abschnitt 3.

- Rinne von (4 | 7) bis (6 | 7): Sie fängt 2 · 7 = **14 m²**. An der Öffnung kommen noch 2 · 1 = **2 m²** an.
- Mulde X 3 bis 7, Y 5 bis 7: Sie fängt 4 · 7 = **28 m²** samt ihrer eigenen 8 m². An der Öffnung kommen 2 · 1 = **2 m²** an.

## 5 · Öffnung mit Schwelle

Fläche und Öffnung wie in Abschnitt 3, ohne Bordstein. Liegt die Öffnung 5 cm über dem Gelände, kommt kein Wasser hinein. Das Wasser berührt sie auf 16 m² Einzugsgebiet und läuft daran entlang weiter.

## 6 · Übergabe an die Versickerung

Die Mulde aus dem Abnahmefall in Abschnitt 1 liegt auf X 9 bis 15 und Y 6 bis 7 vor dem Kellereingang. Sie fängt 6 · 7 = **42 m²**, davon Zufahrt 24 m² und Grünfläche 18 m². Abflusswirksam 24 · 0,9 + 18 · 0,3 = **27,0 m²**. Am Kellereingang bleiben 64 − 42 = **22 m²**.

Die Mulde selbst ist 6 · 1 = 6 m² Grünfläche groß, ihr Anteil beträgt 6 · 0,3 = 1,8 m². Die Bemessung einer Mulde rechnet den Regen auf ihre Versickerungsfläche schon selbst dazu. Damit er nicht doppelt zählt, erhält sie nur die übrige Fläche:

| Bauart in der Versickerung | übergebene Fläche |
| --- | ---: |
| Mulde | 27,0 − 1,8 = **25,2 m²** |
| Rigole | **27,0 m²** |

Diese Unterscheidung kam bei der Umsetzung dazu, noch vor dem ersten Programmlauf.
