# LAND-08 · Handrechnung

28. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

Grundlage ist das [Hanggrundstück 24 × 24 m](../LAND-05/Hanggrundstueck.csv) aus LAND-05. Das Gelände fällt mit 5 % nach Süden, z = 101 − 0,05 · y. EG ±0,00 auf 100,64 m. Straßenrand bei Y 0 auf 101,00 m.

## 1 · Zugang zum Hauseingang

Gerade Achse von (12 | 0) nach (12 | 8), 2,00 m breit, Schwelle auf EG ±0,00.

| Fall | Ende des Wegs | Längsgefälle | Absatz an der Schwelle |
| --- | ---: | ---: | ---: |
| Bestand | 100,60 | (100,60 − 101,00) / 8 = **−5,00 %** | 100,64 − 100,60 = **4 cm** |
| EG +0,30, Gelände am Eingang folgt | 100,90 | −0,10 / 8 = **−1,25 %** | 100,94 − 100,90 = **4 cm** |
| EG +0,30, Gelände bleibt | 100,60 | **−5,00 %** | 100,94 − 100,60 = **34 cm** |

**Bordstein.** Liegt die Fahrbahn 3 cm tiefer, beginnt das Profil mit einer Stufe von 3 cm von 100,97 auf 101,00 m.

**Treppe.** Der Weg fällt bis (12 | 7,70) auf 100,56 m, danach führen zwei Stufen auf 100,90 m. Längsgefälle (100,56 − 101,00) / 7,70 = **−5,714 %**. Stufenhöhe 0,34 / 2 = **17 cm**, Auftritt 0,30 m. Punkt M bei Y 4 liegt auf 101,00 − 0,44 · 4 / 7,70 = **100,7714 m**.

**Quergefälle.** 2 % nach rechts am Knoten (12 | 4) auf 100,80 m. In Laufrichtung Süden liegt rechts bei X 11: 100,80 − 0,02 = **100,78 m**, links bei X 13: **100,82 m**.

**Engstelle.** Eine Wand von X 12,60 bis 12,90 und Y 3 bis 5 lässt von 2,00 m noch 12,60 − 11,00 = **1,60 m** frei.

## 2 · Zufahrt zur Garage

Achse (3 | 0) → (3 | 12) → (8 | 12), 3,00 m breit, Kurvenradius 4,50 m. Boden der Garage auf EG − 0,20 = 100,44 m.

Die Tangentenlänge der 90°-Kurve ist 4,50 m. Länge: 7,50 + 4,50 · π / 2 + 0,50 = **15,0686 m**. Sie passt zwischen die Knoten, weil 4,50 kleiner ist als 5,00.

| Fall | Ende | Längsgefälle | Absatz |
| --- | ---: | ---: | ---: |
| Bestand | 101 − 0,05 · 12 = 100,40 | −0,60 / 15,0686 = **−3,982 %** | **4 cm** |
| EG +0,30, Zufahrt endet auf 100,70 | 100,70 | −0,30 / 15,0686 = **−1,991 %** | 100,74 − 100,70 = **4 cm** |
| EG +0,30, Zufahrt bleibt | 100,40 | **−3,982 %** | **34 cm** |

Am Garagentor (Y 10,50 bis 13,50) hat der Bestand 100,475 und 100,325 m, also **5,00 %** Quergefälle. Mit fester Höhe 100,70 m und ohne Quergefälle liegen beide Ecken auf 100,70 m.

## 3 · Rampe mit Podesten

Achse (20 | 2) → (20 | 16), Länge 14 m, Läufe bis 6,00 m, Podeste 1,50 m. Zwei Läufe reichen nicht: (14 − 1,50) / 2 = 6,25 m. Drei Läufe: (14 − 3,00) / 3 = **3,6667 m**, zwei Podeste, geneigte Länge 11 m. Höhe von 100,90 auf 100,20 m: −0,70 / 11 = **−6,364 %**. Das erste Podest liegt auf 100,90 − 0,70 / 3 = **100,6667 m**.

## 4 · Schleppkurve

Die Mitte der Vorderachse folgt der Achse, die Hinterachse läuft nach. Prüffahrzeug: Radstand 3,00 m, Breite 1,80 m, Überhang vorn 0,90 m.

**Vollkreis.** Fährt die Vorderachse einen Kreis mit 5,00 m Radius, stellt sich die Hinterachse auf √(5² − 3²) = **4,00 m** ein. Innen reicht das Fahrzeug bis 4,00 − 0,90 = **3,10 m**. Die äußere vordere Ecke liegt bei √(4,90² + 3,90²) = **6,2626 m**. Von einer 3,00 m breiten Fahrbahn (3,50 bis 6,50 m) fehlen innen **0,40 m**.

**Gerade.** Steht das Fahrzeug 30° schräg zur geraden Fahrlinie, gilt tan(φ/2) = tan(15°) · e^(−s/3). Nach 3 m sind es 2 · arctan(0,26795 · 0,36788) = **11,259°**.

## 5 · Bewegungsfläche

1,50 × 1,50 m bei (12 | 6): Das Gelände hat dort im Bestand **5,00 %** Gefälle.

## 6 · Beläge

Am Wohnhaus H1 folgen die Beläge dem Raster der Außenanlagen und hängen nicht von der Höhe ab. Zufahrt X −7 bis −3, Y −10 bis −2: 4,00 · 8,00 = **32,00 m²**. Zugang X 8,55 bis 10,10, Y −10 bis 2: 1,55 · 12,00 = **18,60 m²**. Terrasse X 12 bis 16,50, Y 8 bis 11,50: 4,50 · 3,50 = **15,75 m²**. Die Werte sind vor und nach dem Koppeln der Anschlüsse gleich, ebenso mit den Strecken des Beispiels.

Auf dem Hanggrundstück belegt der Zugang 2,00 · 8,00 = **16,00 m²** und ein Stellplatz von 2,50 × 5,00 m **12,50 m²**.
