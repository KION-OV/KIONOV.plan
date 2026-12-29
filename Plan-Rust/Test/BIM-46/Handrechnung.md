# BIM-46 · Handrechnung

Festgelegt vor dem ersten Lauf der Tests. Alle Maße sind frei gewählte Prüfwerte.

## Prüfmodell

Drei Wände, je 0,30 m dick und 2,50 m hoch: Außenputz 15 mm, Dämmung 100 mm, Tragschicht 170 mm, Innenputz 15 mm. Jede hat ein Fenster 1,20 × 1,30 m mit 0,90 m Brüstung in Wandmitte. Innen liegt bei allen drei Wänden in Richtung y.

| Wand | Verlauf | Form | Fenster |
|---|---|---|---|
| 1 | (0; 0) nach (4; 0) | Neigung 0,10 m je m Höhe nach innen | 11, x von 1,40 bis 2,60 |
| 2 | (0; 4) nach (6; 4) | Bogen mit 1,00 m Stich nach innen | 12, in Bogenmitte |
| 3 | (0; 10) nach (4; 10) | gerade | 13, x von 1,40 bis 2,60 |

Fenster je 1,20 · 1,30 = 1,56 m² und 1,56 · 0,30 = **0,468 m³**.

Putz und Dämmung der Laibung liegen wie an jeder Wand in der lichten Öffnung. Sie zählen in den folgenden Volumen und Schnittflächen nicht mit.

## Wand 1, geneigt

Eine Neigung verschiebt jede waagrechte Scheibe und lässt ihre Fläche gleich. Das Volumen entspricht der lotrechten Wand.

- Brutto 4,00 · 0,30 · 2,50 = **3,000 m³**
- Netto 3,000 − 0,468 = **2,532 m³**
- Wandseite, Faktor √(1 + 0,1²) = 1,0049875621: (10,00 − 1,56) · 1,0049875621 = **8,482095 m²** je Seite
- Neigungswinkel arctan 0,1 = 5,7°
- Versatz der Oberkante 2,50 · 0,10 = **0,25 m**

### Schnitt quer zur Wand, Weg ab y = −1

| Stelle | Außenseite | Innenseite |
|---|---:|---:|
| Fuß | 0,85 m | 1,15 m |
| Brüstung, 0,90 m | 0,94 m | 1,24 m |
| Sturz, 2,20 m | 1,07 m | 1,37 m |
| Oberkante, 2,50 m | 1,10 m | 1,40 m |

- Durch das Fenster, x = 2: 0,30 · (0,90 + 0,30) = **0,36 m²**
- Neben dem Fenster, x = 0,5: 0,30 · 2,50 = **0,75 m²**
- Probe: 0,75 · 2,80 + 0,36 · 1,20 = 2,532 m³

### Ansicht von der Stirnseite

Parallelogramm 0,30 m breit und 2,50 m hoch, oben um 0,25 m versetzt. Gesamtbreite 0,55 m.

## Wand 2, gebogen

Sehne 6,00 m, Stich 1,00 m.

- Radius (3² + 1²) / (2 · 1) = **5,00 m**, Mittelpunkt (3; 0)
- Halber Öffnungswinkel arcsin(3/5) = 0,6435011088
- Achse 2 · 5 · 0,6435011088 = **6,4350110879 m**
- Radius außen 4,85 m, innen 5,15 m

Beide Wandseiten liegen gleich weit von der Achse. Das Volumen ist Achslänge · Dicke · Höhe.

- Brutto 6,4350110879 · 0,30 · 2,50 = **4,826258 m³**
- Netto 4,826258 − 0,468 = **4,358258 m³**
- Außen (6,4350110879 · 2,50 − 1,56) · 4,85/5 = **14,091702 m²**
- Innen (6,4350110879 · 2,50 − 1,56) · 5,15/5 = **14,963354 m²**

### Schnitt quer zur Sehne, Weg ab y = 3

- Im Scheitel, x = 3: Außenseite 1,85 m, Innenseite 2,15 m, durch das Fenster **0,36 m²**
- Bei x = 1, 2,00 m neben dem Mittelpunkt: außen √(4,85² − 2²) = 4,418427, innen √(5,15² − 2²) = 4,745788. Der Schnitt trifft die Wand schräg und ist 0,327360 m breit, Weg 1,418427 bis 1,745788. Fläche 0,327360 · 2,50 = **0,818401 m²**
- Das Fenster reicht am Bogen ±0,12 rad um den Scheitel, bei x = 1 ist die Wand voll

### Ansicht in Richtung y

Die Innenseite beginnt am Anfang bei A + 0,15 · (−3/5; 4/5) = (−0,09; 4,12). Sie reicht von x = **−0,09 bis 6,09 m**.

## IFC

Der Körper der Öffnung steht wie bei der geraden Wand auf jeder Seite 5 mm über. Er ist 0,31 m tief, bei beiden Wänden 1,56 · 0,31 = **0,4836 m³**. Der Überstand liegt außerhalb der Wand und zählt nicht zu ihrem Volumen.

| Körper | Volumen |
|---|---:|
| Wand 1 brutto | 3,000 m³ |
| Wand 2 brutto | 4,826258 m³ |
| Öffnung 11 und 12 | je 0,4836 m³ |

## Genauigkeit

Mengen rechnen den Bogen genau. 3D, Schnitt und IFC teilen ihn in Sehnen. Der Stich je Sehne beträgt höchstens 1 mm in 3D und im Grundriss und 0,15 mm im Schnitt und in der IFC-Datei. Das Volumen einer Bogenwand fällt dadurch bei R = 5 m um höchstens den Anteil 2 · Stich / (6 · R) kleiner aus: in 3D 0,00007, in IFC 0,00001. Bei 4,83 m³ sind das 0,0004 und 0,00005 m³. Geneigte Wände sind genau.
