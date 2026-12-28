# LAND-07 · Prüfblatt Keller und Anbau

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm von Hand gerechnet · alle Daten synthetisch · [unabhängiges Raster](Keller-Anbau.cjs)

## Vorgaben

Ebenes Grundstück 60 × 40 m auf 100,00 m. Vier Bohrungen bei (5 | 5), (55 | 5), (55 | 35) und (5 | 35) mit Oberboden bis 0,30 m, Kies bis 2,00 m und Fels bis 6,00 m. Der Fels beginnt also auf 98,00 m.

| | Keller | Anbau |
|---|---|---|
| Bauwerk | X 20 bis 30, Y 14 bis 22 | X 30 bis 36, Y 15 bis 20 |
| Arbeitsraum | 0,60 m rundum | 0,60 m an drei Seiten, am Keller keiner |
| Sohle | 11,20 × 9,20 m auf 97,00 m | 6,60 × 6,20 m auf 98,50 m |
| Ausladung der Böschung | 0,50 m je Meter Höhe | 0,50 m je Meter Höhe, am Keller senkrecht |
| Aushub | Phase 1 | Phase 3 |
| Hinterfüllung bis Gelände, Kies | Phase 2 | Phase 4 |

h ist die Höhe über der jeweiligen Sohle.

## Phase 1 · Aushub Keller

A(h) = (11,2 + h)(9,2 + h), V(h) = 103,04 h + 10,2 h² + h³ / 3

| Material | Rechnung | m³ |
|---|---|---:|
| Fels, h 0 bis 1 | 103,04 + 10,2 + 0,333333 | 113,573333 |
| Kies, h 1 bis 2,7 | 359,127 − 113,573333 | 245,553667 |
| Oberboden, h 2,7 bis 3 | 409,920 − 359,127 | 50,793000 |
| Summe | V(3) = 309,12 + 91,8 + 9 | 409,920000 |

## Phase 2 · Hinterfüllung Keller

409,92 − 10 · 8 · 3 = **169,92 m³**

## Phase 3 · Aushub Anbau in der Hinterfüllung

Gesamter Querschnitt (6,6 + h/2)(6,2 + h), bis h = 1,5 also 61,38 + 10,9125 + 0,5625 = **72,855 m³**.

Der Rand der Kellergrube liegt bei X = 30,6 + (h + 1,5) / 2 = 31,35 + h/2. In Y reicht sie über den Anbau hinaus. Der wieder ausgehobene Anteil hat den Querschnitt (1,35 + h/2)(6,2 + h), der gewachsene 5,25 (6,2 + h).

| Material | Rechnung | m³ |
|---|---|---:|
| Hinterfüllung aus Phase 2 | 12,555 + 5,00625 + 0,5625 | 18,123750 |
| Kies, h 0 bis 1,2 | 39,06 + 3,78 | 42,840000 |
| Oberboden, h 1,2 bis 1,5 | 54,73125 − 42,84 | 11,891250 |
| Fels | Sohle liegt 0,50 m über dem Fels | 0 |

Bleibt die Kellergrube offen, entstehen in der Folgephase nur 54,73125 m³. Beide Gruben zusammen ergeben dann 464,65125 m³.

## Phase 4 · Hinterfüllung Anbau

72,855 − 6 · 5 · 1,5 = **27,855 m³**

## Getrennte Bilanz

Geplant sind in Phase 1 die Abfuhr von 113,5 m³ Fels und 60 m³ Boden, in Phase 2 der Wiedereinbau von 169,92 m³ Boden, in Phase 4 der Wiedereinbau von 20 m³ Boden und die Zufuhr von 5 m³. Alle Mengen gelten als feste Masse ohne Auflockerung. Wieder ausgehobene Hinterfüllung zählt zum Boden.

| Lager nach Phase | Oberboden | Boden | Fels |
|---|---:|---:|---:|
| 1 | 50,793000 | 185,553667 | 0,073333 |
| 2 | 50,793000 | 15,633667 | 0,073333 |
| 3 | 62,684250 | 76,597417 | 0,073333 |
| 4 | 62,684250 | 56,597417 | 0,073333 |

In Phase 4 bleiben 27,855 − 20 − 5 = **2,855 m³** der Hinterfüllung ohne Herkunft. Das muss sichtbar sein.

## Belastungsfläche

X 10 bis 25, Y 5 bis 35, vom Gelände bis 1,00 m Tiefe. In der Kellergrube zählt h 2 bis 3 mit dem Querschnitt (5,6 + h/2)(9,2 + h): 51,52 + 25,5 + 3,166667 = **80,186667 m³**.

## Verbau, eigener Rechenfall

Sohle 8 × 6 m, 2 m tief, Ausladung 0,50 m je Meter.

| Fall | Rechnung | Sollwert |
|---|---|---:|
| Eine 8 m lange Seite verbaut, Aushub | ∫ (8 + h)(6 + h/2) dh von 0 bis 2 = 96 + 20 + 4/3 | 117,333333 m³ |
| Zugehörige Verbaufläche | ∫ (8 + h) dh von 0 bis 2 | 18 m² |
| Alle Seiten verbaut, Aushub | 8 · 6 · 2 | 96 m³ |
| Zugehörige Verbaufläche | 2 · (8 + 6) · 2 | 56 m² |
