# LAND-14 · Handrechnung und Prüfblatt

Vor der Umsetzung festgelegt, 28. Dezember 2026. **Das Regelprofil „muster-ortsregel“ ist frei erfunden.** Seine Zahlen stehen in keiner Vorschrift und dürfen für kein Bauvorhaben verwendet werden. Auch Grundstück, Höhen und Dokumente sind erfunden.

Grundstück sind 201/1 und 201/2 aus [LAND-03](../LAND-03/Handrechnung.md), zusammen 1.596 m². Westgrenze bei Ost 0, Südgrenze bei Nord 0. Das Gelände ist eine schiefe Ebene, Höhe = 100,00 + 0,05 · Ost.

## Haus und Keller

| Bauteil | Maße |
| --- | --- |
| Haus, Außenflucht | Ost 4 bis 14, Nord 4 bis 12, also 10 × 8 m |
| Wände | 0,36 m dick, Achsen 9,64 × 7,64 m |
| Fußboden Erdgeschoss | 100,50 m |
| Satteldach | 45°, First von Ost nach West, Überstand 0,50 m |
| Schnitt Außenflucht mit Dachhaut | 104,10 m |
| First | 104,10 + 4,00 = 108,10 m |
| Keller mit Tiefgarage | Ost −1,50 bis 18,00, Nord 5 bis 11, Oberkante 99,60 m |

Traufseiten sind Süd und Nord, Giebelseiten West und Ost. Der Keller misst 19,50 · 6,00 = 117,00 m². Davon liegen 60,00 m² unter dem Haus und 57,00 m² daneben. Er bleibt überall unter dem Gelände, dessen tiefster Punkt über dem Keller auf 99,925 m liegt.

## Erfundene Vorgaben

| Auflage | Über Gelände | Untergeschosse |
| --- | --- | --- |
| Abstandsfläche | 0,80 · Wandhöhe, mindestens 2,50 m, ab tiefstem Gelände an der Wand | |
| · Traufseite | 0,30 der Dachhöhe zählt zur Wandhöhe | |
| · Giebelseite | 0,50 der Giebelhöhe zählt, die Tiefe folgt der Giebellinie | |
| · Dachneigung | die Anteile gelten bis 50° | |
| · Gebäudeecken | Kreisbogen mit der größeren der beiden angrenzenden Tiefen | |
| Grenzabstand | mindestens 3,25 m | mindestens 1,00 m |
| Baugrenze | Ost 3 bis 33, Nord 3 bis 22 | zählt voll |
| Schutzstreifen | Achse Ost 19, 1,75 m je Seite | 1,25 m je Seite |
| Höhe | höchstens 8,50 m über dem Mittel der Ecken | |
| Grundflächenzahl | höchstens 0,07, Dachüberstand bis 0,60 m bleibt außer Betracht | Fläche neben dem Haus zählt zur Hälfte |
| Geschossflächenzahl | höchstens 0,14 | zählt zu 0,40 |

## Traufseite Süd

| Schritt | Rechnung | Ergebnis |
| --- | --- | ---: |
| Tiefstes Gelände an der Wand | 100,00 + 0,05 · 4 | 100,20 m |
| Wand bis zur Dachhaut | 104,10 − 100,20 | 3,90 m |
| Dachhöhe bis zum First | 4,00 · tan 45° | 4,00 m |
| Anzurechnende Höhe | 3,90 + 0,30 · 4,00 | 5,10 m |
| Tiefe | 0,80 · 5,10 | **4,08 m** |
| Über der Grenze | (4,08 − 4,00) · 10,00 | 0,80 m² |

Die Nordwand hat dieselbe Höhe und Tiefe.

## Giebelseiten West und Ost

| Schritt | West | Ost |
| --- | ---: | ---: |
| Gelände an der Wand | 100,20 m | 100,70 m |
| Tiefe am Rand | 0,80 · 3,90 = **3,12 m** | 0,80 · 3,40 = **2,72 m** |
| Tiefe am First | 0,80 · (3,90 + 0,50 · 4,00) = **4,72 m** | 0,80 · (3,40 + 2,00) = **4,32 m** |

Im Westen steigt die Tiefe um 1,60 m auf 4,00 m Länge. Sie erreicht die Grenze (4,00 m) nach (4,00 − 3,12) / 0,40 = 2,20 m vom Rand. Über der Grenze liegt ein Dreieck mit 2 · 1,80 = 3,60 m Breite und 0,72 m Höhe, also 1,296 m².

## Gebäudeecke

An der Südwestecke stoßen 4,08 m (Süd) und 3,12 m (West) zusammen. Der Bogen hat den Radius 4,08 m und die Fläche π · 4,08² / 4 = 13,074 m². Jede Seite der Grenze schneidet davon einen halben Kreisabschnitt ab:

½ · (4,08² · arccos(4,00 / 4,08) − 4,00 · √(4,08² − 4,00²)) = 0,04296 m²

Das trifft viermal zu: Südwestecke nach Süden und Westen, Nordwestecke nach Westen, Südostecke nach Süden.

**Summe auf fremdem Grund: 1,296 + 0,800 + 4 · 0,04296 = 2,268 m².** Das Programm zeichnet den Bogen als Vieleck in Schritten von 1°, zulässige Abweichung deshalb 0,002 m².

## Übrige Sollwerte

| Prüfung | Haus | Untergeschosse |
| --- | --- | --- |
| Abstandsfläche | 2,268 m² auf fremdem Grund, **Abweichung** | |
| Grenzabstand | 4,00 m, eingehalten, mit Dachüberstand 3,50 m | 1,50 m jenseits der Grenze, **Abweichung**, es fehlen 2,50 m |
| Baugrenze | 0,00 m² außerhalb, eingehalten | (3,00 + 1,50) · 6,00 = 27,00 m² außerhalb, **Abweichung** |
| Schutzstreifen | 19 − 14 = 5,00 m, eingehalten | 19 − 18 = 1,00 m, **Abweichung**, es fehlen 0,25 m |
| Höhe | 108,10 − (100,20 + 100,70) / 2 = 7,65 m, eingehalten | |
| Grundflächenzahl | (80 + 0,50 · 57) / 1.596 = 0,06798, eingehalten | in der Zahl enthalten |
| Geschossflächenzahl | (80 + 0,40 · 117) / 1.596 = 0,07945, eingehalten | in der Zahl enthalten |

Auf fremdem Grund stehen 1,50 · 6,00 = 9,00 m² Keller. Das sperrt die Freigabe auch dann, wenn alle Auflagen eine belegte Ausnahme haben.

## Schnitt an der Grenze

Der Schnitt läuft bei Nord 8 durch First und Keller. Station 0 ist die Westgrenze, positiv zeigt zum Nachbarn.

| Punkt | Station |
| --- | ---: |
| Haus | −14,00 bis −4,00 m |
| Keller | −18,00 bis +1,50 m |
| Ende der Abstandsfläche am First | −4,00 + 4,72 = +0,72 m |

## Abwandlungen

| Fall | Erwartung |
| --- | --- |
| Giebelanteil über die ganze Breite | West überall 4,72 m tief, 0,72 · 8,00 = 5,76 m² über der Grenze. Mit Eckbögen aus 4,72 m und 4,32 m zusammen 5,76 + 0,80 + 3 · 1,22236 + 0,35076 = 10,578 m² |
| Traufanteil fehlt | Der Giebel West allein ergibt 1,296 m². Die **Abweichung** steht fest |
| Giebelanteil fehlt | Traufseite und Bögen ergeben 0,800 + 4 · 0,04296 = 0,972 m². Die **Abweichung** steht fest |
| Beide Anteile fehlen | keine Fläche über der Grenze, **offen** |
| Anteile gelten nur bis 40° | wie ohne Anteile, **offen** |
| Eckbogen nicht festgelegt, Anteile fehlen | **offen** |
| Walmdach 45° | alle vier Seiten sind Traufseiten. Süd, Nord und West 4,08 m, Ost 0,80 · (3,40 + 1,20) = 3,68 m |
| Pultdach 10°, Faktor 0,50 | Seiten mit ungleich hohen Traufen sind nicht unterstützt, **offen** und benannt |
| Grenzabstand 3,75 m, kein Ansatz für den Dachüberstand | Wand 4,00 m hält ein, Dach 3,50 m nicht, **offen** |
| Grenzabstand 3,75 m, Überstand bis 0,60 m bleibt außer Betracht | 4,00 m, eingehalten |
| Grenzabstand 3,75 m, Überstand bis 0,40 m bleibt außer Betracht | der Überstand zählt voll, 3,50 m, **Abweichung**, es fehlen 0,25 m |
| Kein Ansatz für Untergeschosse | Grenzabstand, Baugrenze und Schutzstreifen der Untergeschosse **offen**, das Haus bleibt eingehalten |
| Unbelegte Ausnahme für das Untergeschoss | wirkt nicht und sperrt die Freigabe |
| Untergeschoss genau unter dem Haus, Grenzabstand ohne Ansatz für Untergeschosse | kein eigener Befund beim Grenzabstand, Geschossflächenzahl (80 + 0,40 · 80) / 1.596 = 0,07018 |

## Weitere Dachformen, Vorbauten und Häuser

Ergänzt am 29. Dezember 2026, vor dem ersten Lauf der Tests. Haus, Grundstück und Vorgaben wie oben, Schnitt der Außenflucht mit der Dachhaut immer 104,10 m.

| Fall | Erwartung |
| --- | --- |
| Zeltdach 45°, Spitze 4,00 m über der Traufe | alle vier Seiten sind Traufseiten. Süd, Nord und West 4,08 m, Ost 3,68 m wie beim Walmdach |
| Mansarddach, unten 2 : 1 bis 2,00 m, oben 2 : 3, First 4,00 m über der Traufe, Anteile bis 70° | Traufseite 4,08 m. Giebel West am Rand 3,12 m, am Knick 0,80 · (3,90 + 0,50 · 2,00) = 3,92 m, am First 4,72 m |
| · Fläche auf fremdem Grund | Grenze erreicht bei 1,00 + 0,08 / 0,26667 = 1,30 m. Dreieck 2,70 · 0,72 = 1,944 m², zusammen 1,944 + 0,800 + 4 · 0,04296 = **2,916 m²** |
| Dasselbe Mansarddach, Anteile nur bis 50° | unten 63,4°, die Anteile gelten nicht. Keine Fläche über der Grenze, **offen** |
| Tonnendach, an der Traufe 53,13° | gewölbte Dächer sind nicht unterstützt. Die Wände zählen bis 104,10 m, West also 3,12 m, **offen** und benannt |
| Sheddach 2 : 5, Faktor 0,50 | die Seiten mit Sägezahnlinie sind nicht unterstützt, **offen** und benannt |
| Balkon im Westen, Ost 2,50 bis 4,00, Nord 7 bis 9 | Haus 4,00 m, mit Balkon 2,50 m. Grenzabstand **offen**, weil die Regel zum Balkon fehlt. Baugrenze ebenso, mit Balkon 0,50 · 2,00 = 1,00 m² außerhalb |
| · Grundflächenzahl | mit Balkon (83 + 0,50 · 54) / 1.596 = 0,06892, auch so eingehalten. Es bleibt bei 0,06798 |
| Balkon im Osten, Ost 14 bis 15,50 | Grenzabstand 4,00 m und Schutzstreifen 5,00 m bleiben eingehalten |
| Balkon im Westen bis Ost −0,50 | 0,50 · 2,00 = 1,00 m² außerhalb des Baugrundstücks, sperrt die Freigabe |
| Loggia innerhalb der Außenflucht | kein Vorbau |
| Wintergarten im Süden, 4,00 m breit, 2,00 m tief | Außenflucht des Hauses bleibt 80 m². Grenzabstand mit Wintergarten 2,00 m, **offen**. Geschossflächenzahl 0,07945, **offen** |
| Zweites Haus im Projekt | jede Auflage ohne Abweichung ist **offen** und nennt das Haus |

Die Werte aus [LAND-04](../LAND-04/Handrechnung.md) bleiben unverändert. Deren erfundene Regel sieht ausdrücklich keine Eckbögen vor.
