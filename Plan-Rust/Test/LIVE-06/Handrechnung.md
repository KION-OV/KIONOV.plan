# LIVE-06 · Handrechnung

Die Sollwerte stammen aus einem eigenen Rechenblatt und lagen vor dem ersten Programmlauf fest. Das Rechenblatt trifft die Werte aus [LIVE-05](../LIVE-05/Handrechnung.md): Biegung 0,96 und Durchbiegung 2,56.

## Dach

Satteldach 30°, Grundriss 8,00 × 8,08 m, Traufe 3,00 m, First 5,31 m. Elf Sparrenpaare 8/20 cm aus C24 im Abstand von 0,80 m, ohne Überstand. Dachgewicht 1,085 kN/m². Stützweite in der Schräge 4,00 / cos 30° = 4,619 m. Ständige Last quer zum Sparren 0,821 kN/m.

## Standorte

| | Ort A | Ort B |
| --- | --- | --- |
| Schneezone | Deutschland, Zone 2 | Italien, Zone I Alpin |
| Meereshöhe | 300 m | 1200 m |
| Schnee am Boden | 0,25 + 1,91 · ((300 + 140) / 760)² = 0,890 kN/m² | 1,39 · (1 + (1200 / 728)²) = 5,167 kN/m² |
| Wind | Zone 2 Binnenland, 0,65 kN/m² | Zone 1, offenes Feld, 0,745 kN/m² |
| Lastdauer Schnee | kurz, ψ0 = 0,5, ψ2 = 0 | mittel, ψ0 = 0,7, ψ2 = 0,2 |

Wind an Ort B nach NTC 2018 § 3.3: ca = 1 + 0,40 · (1200 / 1000 − 1) = 1,08, vb = 27 m/s, qr = 0,4556 kN/m². Kategorie IV mit z = 8 m ergibt ce = 1,634.

Zum Vergleich 300 m Meereshöhe im offenen Feld: Kategorie II, z = 5,30 m, qp = 0,767 kN/m².

## Sparren

| Lastfall | Nachweis | Ort A | Ort B |
| --- | --- | --- | --- |
| Schnee | Biegung | 0,526 | 1,635 |
| | Querkraft | 0,274 | 0,849 |
| | Durchbiegung | 0,887 | 2,228 |
| Schnee + 0,6 · Wind | Biegung | 0,628 | 1,570 |
| | Querkraft | 0,333 | 0,823 |
| | Durchbiegung | 0,996 | 2,404 |
| Wind + ψ0 · Schnee | Biegung | 0,600 | 1,312 |
| | Querkraft | 0,322 | 0,694 |
| | Durchbiegung | 0,954 | 2,019 |

Winddruck: cpe 0,7 auf den ersten 0,808 m, danach 0,4, dazu 0,3 von innen. Maßgebend ist an beiden Orten Schnee + 0,6 · Wind.

## Abheben

1,5 · Sog − 0,9 · Gewicht, quer zum Sparren. Einflussfläche 0,80 · 4,619 / 2 = 1,85 m². Daraus cpe F −1,393, G −1,840, H −1,093, dazu 0,2 von innen.

| Größte Kraft je Auflager | Ort A | Ort B |
| --- | --- | --- |
| Randsparren am Giebel, First | 1,767 kN | 2,273 kN |
| Randsparren am Giebel, Traufe | 1,365 kN | 1,812 kN |
| Übrige Sparren | 0,623 kN | 0,962 kN |

## Referenzumbau mit Dach 45°

Sparren 8/20 cm wie in LIVE-05, Stützweite 7,071 m in der Schräge, ohne Wind. Formbeiwert 0,4.

| Ort | Schnee am Boden | Biegung | Durchbiegung |
| --- | --- | --- | --- |
| Startannahme | 0,85 kN/m² | 0,958 | 2,556 |
| A, 300 m | 0,890 kN/m² | 0,958 | 2,556 |
| B, 1200 m | 5,167 kN/m² | 1,702 | 3,568 |

Bei wenig Schnee entscheidet die ständige Last. Deshalb unterscheiden sich die ersten beiden Zeilen nicht. Nach einem Umzug von A auf 700 m Höhe in derselben Zone sind es 0,25 + 1,91 · ((700 + 140) / 760)² = 2,583 kN/m² am Boden.

## Weitere Schneelasten am Boden

| Zone und Höhe | Sollwert |
| --- | --- |
| Italien, Alpin, 262 m | 1,570 kN/m² |
| Italien, Mediterran, 600 m | 2,691 kN/m² |
| Italien, II, 600 m | 2,173 kN/m² |
| Italien, III, 600 m | 1,304 kN/m² |
| Deutschland, 3, 800 m | 4,762 kN/m² |
| Deutschland, 1a, 500 m | 1,044 kN/m² |

Das Südtiroler Dekret vom 18.10.2002 verlangt mindestens 1,293 · (1 + (as / 728)²). Der Wert aus der NTC 2018 liegt immer darüber.
