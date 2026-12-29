# PLN-07 · Handrechnung

Alle Werte wurden vor dem ersten Lauf festgelegt. Kein Programmwert dient als Sollwert. Die Beispiele sind synthetisch.

## 1. Zwei Texte am selben Ort

Zwei Felder, je 20 breit und 4 hoch, Mindestabstand 0,5.

| Schritt | Rechnung | Ergebnis |
|---|---|---|
| Nötiger Abstand der Mitten | 2 + 2 + 0,5 | 4,5 |
| Suchringe | 0,7 × halbe Höhe 2 | alle 1,4 |
| Erster freier Ring | 4 × 1,4, denn 3 × 1,4 = 4,2 reicht nicht | 5,6 |
| Neue Mitte, zuerst über der Zeile | 0 − 5,6 | y = −5,6 |
| Beginn der Hinweislinie am Text | −5,6 + 2 | y = −3,6 |
| Ende am stehenden Text mit halbem Abstand | −(2 + 0,25) | y = −2,25 |

Test: `text::anordnung::tests::zweites_feld_rueckt_mit_hinweislinie_aus`

## 2. Versetzte Maßzahl am Referenzwohnhaus

Erdgeschoss, mitlaufendes Maß von der Achse der Westwand (x = 0) zur Achse der Innenwand D (x = 4) auf der Linie y = 8 m.

| Zustand | Wand D | Maß | Bezugspunkt der Maßzahl | Mitte der Maßzahl |
|---|---|---|---|---|
| Ausgang | 4,00 m | 4,00 | 4,00 / 2 = 2,00 m | automatisch |
| Maßzahl versetzt | 4,00 m | 4,00 | 2,00 m | (2,00 \| 11,00) |
| Wand D um 0,50 m nach Osten | 4,50 m | 4,50 | 4,50 / 2 = 2,25 m | (2,00 \| 11,00) |

Die Maßlinie hängt an der Westwand. Deren Mitte liegt bei y = 9 / 2 = 4,5 m, die Wand läuft nach Norden. Der Versatz der Maßlinie ist daher 4,5 − 8 = −3,5 m.

Toleranz der Lage: 2 mm im Modell, weil Papierlagen mit einfacher Genauigkeit gerechnet werden. Die Werte „4,00“ und „4,50“ werden als Text verglichen.

Test: `text::plantests::wand_verschieben_mass_folgt_text_bleibt`

## 3. Unabhängige Prüfung auf Überlagerung

Der Prüfer liest nur die fertigen Marken der Zeichnung. Er nutzt weder die Felder noch das Trennverfahren der Anordnung. Für jeden Text bildet er das Rechteck aus Textbreite und 0,84 × Schriftgröße und schneidet jedes Paar an den Kanten ab. Mehr als 0,01 mm² gemeinsame Fläche gilt als Überlagerung.

| Kontrolle des Prüfers | Rechnung | Soll |
|---|---|---|
| Quadrate 2 × 2, um 1 in x und y versetzt | 1 × 1 | 1 |
| Quadrate 2 × 2, Kante an Kante | keine gemeinsame Fläche | 0 |
| Quadrat 2 × 2 und dasselbe um 45° gedreht | 4 − 4 × (√2 − 1)² | 3,3137 |

Beim letzten Fall schneidet jede Seite der Raute eine Ecke ab. Das Dreieck hat die Höhe √2 − 1, seine Grundseite ist doppelt so lang, die Fläche also (√2 − 1)².

Geprüft werden alle Geschosse und je zwei Schnitte der fünf Referenzgebäude in 1:50 und 1:100.

## 4. Zeichenzeit im Referenzhotel

| Größe | Festlegung |
|---|---|
| Zeit je Bild bei 60 Hz | 1000 / 60 = 16,7 ms |
| Median der Geschosse | höchstens 4 ms, also ein Viertel |
| Langsamstes Geschoss | höchstens 8 ms, also die Hälfte |
| Messung | 21 Bilder je Geschoss nach drei Bildern Vorlauf, davon der Median |

Die Grenzen gelten für den optimierten Bau. Der gemeinsame Testlauf optimiert schwächer als das ausgelieferte Programm, die gemessene Zeit liegt daher auf der sicheren Seite. Ohne Optimierung gibt der Test die Zeiten nur aus.

## 5. Platz für ein Verweiszeichen

Zeichen 11 × 11 mm, Text 2,5 mm hoch, beide am selben Ort.

| Schritt | Rechnung | Ergebnis |
|---|---|---|
| Halbe Höhe des Textfelds | 2,5 × 0,55 | 1,375 mm |
| Nötiger Abstand der Mitten | 5,5 + 1,375 + 0,3 | 7,175 mm |
| Suchringe | 0,7 × 1,375 | alle 0,9625 mm |
| Erster freier Ring | 8 × 0,9625, denn 7 × 0,9625 = 6,74 reicht nicht | 7,7 mm |

Test: `text::papierbild::tests::text_macht_platz_fuer_ein_verweiszeichen`

## 6. Einzahl und Mehrzahl

0 Räume, 1 Raum, 2 Räume. Test: `text::schild::tests::einzahl_und_mehrzahl`
