# LAND-05 · Handrechnung

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

## Prüffall 1 · Hanggrundstück 24 × 24 m

[Hanggrundstueck.csv](Hanggrundstueck.csv): Das Gelände fällt mit 5 % nach Süden, z = 101 − 0,05 · y. Straßenrand S1–S2 bei Y 0 auf 101,00 m. Eingang an der Kante H1–H2 bei Y 8 auf 100,60 m, Terrasse an der Kante H4–H3 bei Y 16 auf 100,20 m. Punkt M liegt mitten im Zugang bei Y 4 auf 100,80 m. Zwei Bruchkanten H2–G3 und H1–G4 legen die Diagonalen in den seitlichen Trapezen fest, damit die Rechnung nicht vom Netzverfahren abhängt.

EG ±0,00 zuerst auf 100,64 m. Eingang −0,04 m und Terrasse −0,44 m zum EG ergeben genau den Bestand.

| Variante | EG | Eingang | Terrasse |
| --- | ---: | ---: | ---: |
| Bestand | 100,64 | 100,60 | 100,20 |
| A · alles folgt | 100,94 | 100,90 | 100,50 |
| B · Terrasse bleibt | 100,94 | 100,90 | 100,20 |

**A gegen Bestand.** Alle vier Ecken H steigen um 0,30 m, der Rand bleibt. Der Auftrag ist ein Pyramidenstumpf: 0,30 / 3 · (24² + 8² + 24 · 8) = **83,20 m³**.

**B gegen Bestand.** Nur H1 und H2 steigen.

| Teil | Rechnung | m³ |
| --- | --- | ---: |
| Mitte 8 × 8 m, von 0,30 auf 0 | 64 · 0,15 | 9,60 |
| Nord, Trapez 24/8 m, 8 m tief | 0,30 · 8 · (24 + 2 · 8) / 6 | 16,00 |
| Ost, Dreiecke G2-H2-G3 (96 m²) und H2-H3-G3 (32 m²) | 0,30 / 3 · 128 | 12,80 |
| West, spiegelgleich | | 12,80 |
| Süd | | 0,00 |
| Summe | | **51,20** |

**B gegen A.** Unterschied nur an H3 und H4, B liegt dort 0,30 m tiefer.

| Teil | Fläche m² | m³ |
| --- | ---: | ---: |
| Mitte | 64 | 9,60 |
| Süd, Trapez 24/8 m | 128 | 16,00 |
| Ost und West, je Dreieck H2-H3-G3 | 2 · 32 | 6,40 |
| Summe, eine zusammenhängende Fläche | **256** | **32,00** |

Gegenprobe: 83,20 − 51,20 = 32,00 m³.

**Zugang Straße → Eingang**, 8 m: (100,60 − 101,00) / 8 = **−5,00 %**, nach dem Anheben (100,90 − 101,00) / 8 = **−1,25 %**. M liegt auf halbem Weg und steigt auf 100,95 m.

**M gesperrt.** M bleibt auf 100,80 m und liegt damit 0,15 m unter der gleichmäßigen Neigung. M ist mit S1, S2, H1 und H2 verbunden, die vier Dreiecke füllen 8 × 8 m. Es fehlen 0,15 · 64 / 3 = 3,20 m³, der Auftrag in A beträgt **80,00 m³**. Die steilste Stelle im Zugang liegt jetzt zwischen Straße und M mit (100,80 − 101,00) / 4 = **−5,00 %**, dahinter steigt der Weg um 2,50 %.

**Nur der Eingang, ohne Übergang.** Wird allein die Kante H1–H2 gekoppelt und um 0,30 m gehoben, bleibt M auf 100,80 m stehen. Der Auftrag beträgt 51,20 − 3,20 = **48,00 m³**.

## Prüffall 2 · Wohnhaus am Hang (H1)

Der Bestand ist eine Ebene: z = 640,90 + 0,01 · (x + 10) − 0,09 · (y + 10). EG 640,00 m, nach dem Anheben 640,30 m.

| Übergang | Straße in der Mitte | Ziel | Länge | vorher | nachher |
| --- | --- | --- | ---: | ---: | ---: |
| Zufahrt, X −5 | 640,95 | Garage EG − 0,04 | 8 m | (639,96 − 640,95) / 8 = **−12,375 %** | (640,26 − 640,95) / 8 = **−8,625 %** |
| Zugang, X 9,325 | 641,093 | Eingang EG − 0,04 | 12 m | (639,96 − 641,093) / 12 = **−9,44 %** | (640,26 − 641,093) / 12 = **−6,94 %** |

**Variante A · Gelände folgt.** Eingang, Vorgarten am Lichtschacht, Terrasse, Garagenhof und Keller steigen um 0,30 m. An Tür und Terrasse bleibt der Absatz von 4 cm.

**Variante B · Gelände bleibt.** Nur der Garagenhof folgt, weil die Zufahrt dort ankommen muss. Eingang und Terrasse bleiben auf 639,96 m, der Absatz wächst auf 0,30 + 0,04 = **0,34 m**, das sind zwei Stufen zu 17 cm. Der Zugang behält 9,44 %. Die Oberkante des Lichtschachts (EG − 0,10) liegt in A 0,08 m und in B **0,38 m** über dem Gelände, das im Ausgangsstand bei EG − 0,18 liegt.

Die Straße und die 25 Punkte der Messung ändern sich in keiner Variante.
