# LAND-09 · Handrechnung

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

Dieses Blatt enthält nur die Sollwerte. Umfang und Stand der Prüfung stehen unter [Freianlagen](Freianlagen.md).

Grundlage ist das [Hanggrundstück 24 × 24 m](../LAND-05/Hanggrundstueck.csv) aus LAND-05 mit 576,00 m². Alle Flächen gelten im Grundriss, Schichtdicken lotrecht. Versiegelungsgrade, Wurzelbereich und Schutzabstand sind Prüfwerte und keine Normwerte.

## 1 · Ausgangslage

| Teil | Lage | Rechnung |
| --- | --- | ---: |
| Zugang aus LAND-08 | X 11 bis 13, Y 0 bis 8 | 2,00 · 8,00 = **16,00 m²** |
| Mauer, 25 cm dick, 1,00 m hoch | (2 &#124; 10) nach (6 &#124; 10) | 4,00 · 0,25 = **1,00 m²**, 4,00 · 0,25 · 1,00 = **1,00 m³** |
| Terrasse | X 8 bis 13, Y 16 bis 20 | 5,00 · 4,00 = **20,00 m²** |
| Pflanzfläche | X 13 bis 17, Y 16 bis 19 | 4,00 · 3,00 = **12,00 m²** |
| Rasen, gezeichnet | X 4 bis 20, Y 16 bis 24 | 16,00 · 8,00 = 128,00 m² |
| Rasen ohne Terrasse und Pflanzfläche | | 128,00 − 20,00 − 12,00 = **96,00 m²** |
| Ohne Angabe | | 576 − 16 − 1 − 20 − 12 − 96 = **431,00 m²** |

Zaun (1 &#124; 2) nach (1 &#124; 12) mit einem 1,20 m breiten Tor: 10,00 − 1,20 = **8,80 m** Zaun und **1 Tor**.

## 2 · Terrasse 2,00 m nach Osten verschieben

Die Terrasse liegt danach auf X 10 bis 15. Sie überdeckt die Pflanzfläche auf X 13 bis 15, Y 16 bis 19, also 2,00 · 3,00 = 6,00 m².

| Größe | vorher | nachher |
| --- | ---: | ---: |
| Terrasse | 20,00 m² | **20,00 m²** |
| Pflanzfläche | 12,00 m² | 12,00 − 6,00 = **6,00 m²** |
| Rasen | 96,00 m² | 128,00 − 20,00 − 6,00 = **102,00 m²** |
| Pflegefläche, Pflanzfläche und Rasen | 108,00 m² | **108,00 m²** |
| Ohne Angabe | 431,00 m² | **431,00 m²** |
| Summe mit Zugang und Mauer | 576,00 m² | **576,00 m²** |

## 3 · Schichtmengen

| Schicht | Dicke | vorher | nachher |
| --- | ---: | ---: | ---: |
| Terrasse · Betonplatten | 0,04 m | 0,80 m³ | **0,80 m³** |
| Terrasse · Splitt | 0,04 m | 0,80 m³ | **0,80 m³** |
| Terrasse · Schottertragschicht | 0,30 m | 6,00 m³ | **6,00 m³** |
| Pflanzfläche · Oberboden | 0,30 m | 3,60 m³ | **1,80 m³** |
| Rasen · Oberboden | 0,15 m | 14,40 m³ | **15,30 m³** |

Oberboden zusammen: 18,00 m³ vorher, **17,10 m³** nachher.

## 4 · Pflanzliste

Stauden mit 4 Stück je m²: 12,00 · 4 = **48 Stück** vorher, 6,00 · 4 = **24 Stück** nachher. Der Baum zählt in beiden Fällen als **1 Stück** im Bestand.

## 5 · Konflikt mit dem Baum

Der Baum steht auf (16 &#124; 20). Wurzelbereich 2,00 m und Schutzabstand 2,50 m, jeweils ab Stammmitte.

| Größe | vorher | nachher |
| --- | ---: | ---: |
| Abstand der Terrasse zum Stamm | 16 − 13 = 3,00 m | 16 − 15 = **1,00 m** |
| Schutzabstand | eingehalten | es fehlen 2,50 − 1,00 = **1,50 m** |
| Terrasse im Wurzelbereich | 0,00 m² | **1,2284 m²** |

Die Terrasse schneidet ein halbes Kreissegment ab, weil ihre Unterkante auf der Höhe des Stamms liegt: (2² · arccos(1/2) − 1 · √(2² − 1²)) / 2 = (4,18879 − 1,73205) / 2 = **1,22837 m²**.

## 6 · Versiegelung

Prüfwerte: Zugang 100 %, Terrasse 80 %, Mauer 100 %, Pflanzfläche und Rasen 0 %.

Vor und nach dem Verschieben: 16,00 + 20,00 · 0,80 + 1,00 = **33,00 m²**. Für 431,00 m² fehlt die Angabe. Diese Fläche bleibt offen und zählt nicht als unversiegelt.
