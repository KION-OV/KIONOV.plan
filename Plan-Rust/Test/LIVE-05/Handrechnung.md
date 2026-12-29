# LIVE-05 · Handrechnung zu den Abnahmefällen

Stand 29. Dezember 2026 · Diese Werte stehen vor dem ersten Programmlauf fest. Sie stammen aus den Formeln der Normen und einem eigenen Rechenblatt ohne Aufruf des Programms. Den Stand des Vergleichs nennt der [Bericht](Stuetzen-Holz-Dach.md).

Teilsicherheitsbeiwerte überall 1,35 für ständige und 1,5 für veränderliche Lasten, DIN EN 1990/NA.

## 1 · Holzbalken der Decke im Referenzumbau

Balken 10/20 cm aus C24, Achsabstand 62,5 cm, Spannweite 5,00 m zwischen Außenwand und tragender Mittelwand.

| Last | Rechnung | Wert |
| --- | --- | --- |
| Beplankung, Untersicht, Füllung | 5 · 0,025 + 5 · 0,025 + 1 · 0,10 · (1 − 0,10/0,625) | 0,334 kN/m² |
| Aufbau wie LIVE-02 | 22 · 0,015 + 22 · 0,06 + 1 · 0,035 | 1,685 kN/m² |
| Ständig je Balken | 0,625 · 2,019 + 5 · 0,10 · 0,20 | **1,362 kN/m** |
| Nutzlast je Balken | 0,625 · 1,5 | **0,938 kN/m** |

W = 666,7 cm³, I = 6667 cm⁴, A = 200 cm².

| Prüfung | Rechnung | Auslastung |
| --- | --- | --- |
| Biegung, DIN EN 1995-1-1 6.1.6 | M = 3,245 · 5² / 8 = 10,14 kNm, 15,2 N/mm² gegen 24 · 0,8 / 1,3 = 14,8 N/mm² | **1,03** |
| Biegung nur ständig, kmod 0,6 | 5,75 kNm, 8,6 gegen 11,1 N/mm² | 0,78 |
| Schub, 6.1.7 mit kcr = 2,0 / 4,0 | V = 8,11 kN, 1,22 gegen 2,46 N/mm² | **0,49** |
| Durchbiegung sofort, 7.2, l/300 | 26,1 mm mit Schubanteil gegen 16,7 mm | 1,57 |
| Durchbiegung am Ende, l/200 | 26,1 + 0,6 · 18,7 = 37,4 mm gegen 25,0 mm | 1,49 |
| Durchbiegung netto, l/300 | 1,6 · 18,7 = 29,9 mm gegen 16,7 mm | **1,79** |

Maßgebend ist die Durchbiegung. Mit 24 cm Höhe bleiben 1,06, mit 26 cm **0,84**. Bis zur Spannweite 5,00 m reichen also 26 cm.

## 2 · Sparren im Referenzumbau

Neigung 45°, Achsabstand 80 cm, Sparren 8/20 cm aus C24. Kniestock und First tragen, im Grundriss 5,00 m, in der Schräge 7,07 m. Keine Mittelpfette.

| Last | Rechnung | Wert |
| --- | --- | --- |
| Dachaufbau je m² Dachfläche | Ziegel 0,55 + Lattung 0,05 + Unterdeckplatte 2 · 0,06 + Dämmung 1 · 0,20 · 0,9 + Lattung 0,05 + Gipskarton 9 · 0,015 | 1,085 kN/m² |
| Ständig je m Grundriss | (1,085 · 0,80 + 5 · 0,08 · 0,20) / cos 45° | **1,341 kN/m** |
| Schnee, DIN EN 1991-1-3 5.3 | sk 0,85 · μ 0,8 · (60 − 45) / 30 · 0,80 | **0,272 kN/m** |

Die Momente gleichen denen des waagerechten Trägers über 5,00 m. Längs der Schräge wirken p · cos² 45°.

| Prüfung | Rechnung | Auslastung |
| --- | --- | --- |
| Biegung nur ständig, kmod 0,6 | 1,35 · 1,341 · 5² / 8 = 5,66 kNm, 10,6 gegen 11,1 N/mm² | **0,96** |
| Biegung mit Schnee, kmod 0,9 | 6,93 kNm, 13,0 gegen 16,6 N/mm² | 0,78 |
| Durchbiegung sofort, l/300 | 45,3 gegen 23,6 mm | 1,92 |
| Durchbiegung netto, l/300 | 1,6 · 37,7 = 60,2 gegen 23,6 mm | **2,56** |

Auflagerkraft an der Traufe je Sparren: 3,35 kN ständig und 0,68 kN Schnee. Eine Mittelpfette halbiert die Spannweite. Die Durchbiegung sinkt dann etwa auf ein Achtel bis ein Zehntel.

## 3 · Stütze im Referenzbüro

30/30 cm, C25/30, B500, vier Eckstäbe Ø 20 mit Achsabstand 25 + 8 + 10 = 43 mm vom Rand. Beidseitig gelenkig gehalten, φeff 2,0. Verfahren mit Nennkrümmung, DIN EN 1992-1-1 5.8.8.

- As = 1257 mm², fcd = 0,85 · 25 / 1,5 = 14,2 N/mm², ω = 0,429, zentrischer Widerstand 1821 kN.
- Geschosshöhe 3,50 m: Schlankheit 40,4, ei = l0/400 = 8,8 mm, e2 = 14,9 mm. Bei N = 1341 kN wird M = 31,7 kNm gegen MRd = 49,4 kNm. Die zweiachsige Bedingung 5.39 mit Exponent 1,56 ist damit gerade erfüllt.
- Größte Last bei 3,50 m: **1341 kN**. Bei 3,09 m: **1402 kN**.
- 40/40 cm mit vier Ø 25 bei 3,50 m: 2574 kN.

Aus den Einzugsflächen folgt für eine Innenstütze mit einer Decke über ihr grob N_Ed = 5,5 · 6 · (1,35 · 9,2 + 1,5 · 2) ≈ 510 kN. Im Erdgeschoss sammeln sich vier Decken. Eine Auslastung deutlich über 1 ist dort zu erwarten.

## 4 · Unterzug im Referenzbüro

Das Referenzbüro hat keinen Unterzug. Geprüft wird deshalb eine ergänzte Variante zwischen den Stützen bei x = 24 und 30 m, 30/50 cm, 6,00 m, C25/30, unten sechs Ø 20 in einer Lage, oben zwei Ø 16, Bügel Ø 10 alle 10 cm. Lastannahme für den Einzelfall g = 30 und q = 10 kN/m.

| Prüfung | Rechnung | Auslastung |
| --- | --- | --- |
| Biegung, DIN EN 1992-1-1 6.1 | 55,5 · 6² / 8 = 249,8 kNm gegen 314,5 kNm, d = 455 mm | **0,79** |
| Bügel, 6.2.3 mit cot θ = 1,2 | V = 166,5 kN, z = 390 mm, nötig 409 mm²/m je Schenkel gegen 785 mm²/m | **0,52** |
| Druckstrebe, 6.2.3 | 611 kN | 0,27 |
| Biegeschlankheit, 7.4.2 | l/d = 13,2 gegen 14,4 bei ρ = 1,10 % | **0,91** |

## 5 · Durchstanzen

Decke 30 cm, C25/30, obere Lagen Ø 10 alle 10 cm. d = 270 mm, k = 1,861, ρl = 0,291 %. DIN EN 1992-1-1/NA 6.4.4: vRd,c = max(0,433; vmin 0,444) = **0,444 N/mm²**.

| Fall | Rechnung | ohne Durchstanzbewehrung | höchstens 1,4 · vRd,c |
| --- | --- | --- | --- |
| Innenstütze 30/30, V = 600 kN, β = 1,10 | u1 = 4593 mm, vEd = 0,532 | **1,20** | **0,86** |
| Freies Wandende 24 cm, V = 150 kN, β = 1,35 | halbe Fläche 48 × 24 cm, doppelte Last auf u1 = 4833 mm, vEd = 0,310 | **0,70** | 0,50 |

Der erste Fall heißt: Ohne Durchstanzbewehrung reicht die Decke an dieser Stütze nicht. Mit Durchstanzbewehrung ist sie noch ausführbar.

## 6 · Holz- und Stahlstütze

| Fall | Rechnung | Auslastung |
| --- | --- | --- |
| Holz 16/16 cm, GL24h, 3,00 m, G 60 und Q 40 kN | λ = 65, kc = 0,740, 5,51 gegen 10,93 N/mm², DIN EN 1995-1-1 6.3.2 | **0,50** |
| Stahl HEB 200, S235, 3,00 m, N = 1000 kN | λ̄ = 0,631, Linie c, χ = 0,767, Nb,Rd = 1279 kN, DIN EN 1993-1-1 6.3.1 | **0,78** |
