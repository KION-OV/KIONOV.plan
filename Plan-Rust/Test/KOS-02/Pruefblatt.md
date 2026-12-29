# KOS-02 · Prüfblatt mit Handrechnung

Festgelegt am 28. Dezember 2026, bevor die Berechnung im Programm entstand. Alle Preise sind erfunden und dienen nur der Rechenprobe. Kein Wert stammt aus einer Programmausgabe.

## Gegenstand

Ein Raum, licht 5,00 × 4,00 m, Wandhöhe 2,60 m, kein Geschossmodell. Vier Außenwände gegen den Uhrzeigersinn, zwei Fenster und eine Bodenplatte unter der Außenkante.

| Angabe | Wert |
|---|---|
| Wandaufbau von außen | Außenputz 10 mm, Mineralwolle 120 mm, Mauerwerk 240 mm, Innenputz 20 mm |
| Wanddicke | 390 mm |
| Außenmaß | 5,78 × 4,78 m |
| Fenster 1 in der langen Südwand | 1,20 × 1,40 m, Brüstung 0,90 m |
| Fenster 2 in der langen Nordwand | 1,20 × 1,40 m, Brüstung 0,90 m |
| Fenstereinbau | 115 mm hinter der Außenfläche, Rahmentiefe 82 mm, Fuge 12 mm, Überdeckung 28 mm |
| Bodenplatte | 5,78 × 4,78 m, Dicke 200 mm |

## Wandflächen je Schicht

Die Ecken sind auf Gehrung geteilt. Maßgebend ist die Länge in der Mitte der Schicht. Abstand der Schichtmitte von außen: Außenputz 5 mm, Dämmung 70 mm, Mauerwerk 250 mm, Innenputz 380 mm. Länge = Außenmaß − 2 × Abstand.

Zuschlag in der Laibung eines Fensters: Die Dämmung überdeckt den Rahmen mit einem 31 mm breiten Streifen, davor liegen 9 mm Putz, beide 112 mm tief. Innen läuft der 20 mm dicke Putz 193 mm tief in die Laibung (390 − 115 − 82 mm). Gerechnet an zwei Seiten und am Sturz, die Ecken zählen nur beim Sturz. Der Zuschlag steht als Volumen geteilt durch die Nenndicke der Schicht.

| Schicht | Laibung je Fenster 1,20 × 1,40 | Lange Wand | Kurze Wand |
|---|---|---|---|
| Außenputz | (2 × 0,009 × 1,36 + 1,20 × 0,009) × 0,112 ÷ 0,01 = 0,395136 m² | 5,77 × 2,60 − 1,68 + 0,395136 = 13,717136 m² | 4,77 × 2,60 = 12,402 m² |
| Dämmung | (2 × 0,031 × 1,36 + 1,20 × 0,031) × 0,112 ÷ 0,12 = 0,113419 m² | 5,64 × 2,60 − 1,68 + 0,113419 = 13,097419 m² | 4,64 × 2,60 = 12,064 m² |
| Mauerwerk | keine | 5,28 × 2,60 − 1,68 = 12,048 m², × 0,24 = 2,89152 m³ | 4,28 × 2,60 = 11,128 m², × 0,24 = 2,67072 m³ |
| Innenputz | (2 × 0,02 × 1,38 + 1,20 × 0,02) × 0,193 ÷ 0,02 = 0,76428 m² | 5,02 × 2,60 − 1,68 + 0,76428 = 12,13628 m² | 4,02 × 2,60 = 10,452 m² |

Gegenprobe Mauerwerk über die Ringfläche: (5,52 × 4,52 − 5,04 × 4,04) × 2,60 × 1 − 2 × 1,68 × 0,24 = 4,5888 × 2,60 − 0,8064 = 11,12448 m³. Aus den Einzelwänden: 2 × (2,89152 + 2,67072) = 11,12448 m³.

## Bodenplatte

Fläche 5,78 × 4,78 = 27,6284 m². Volumen × 0,20 = 5,52568 m³. Umfang 21,12 m, Randschalung × 0,20 = 4,224 m².

## Erfundene Preise

| Leistung | Preis |
|---|---|
| Mauerwerk 24 cm | 300,00 EUR/m³ |
| Dämmsystem 10 cm mit Außenputz | 80,00 EUR/m² |
| Zulage je weiteren Zentimeter Dämmung | 3,00 EUR/m² |
| Innenputz | 25,00 EUR/m² |
| Anstrich innen | 6,00 EUR/m² |
| Fenster | 500,00 EUR/m² |
| Beton der Bodenplatte | 150,00 EUR/m³ |
| Randschalung | 30,00 EUR/m² |
| Betonstahl | 2,00 EUR/kg, angenommener Gehalt 80 kg/m³ |

Der Außenputz gehört zum Dämmsystem und kostet nicht extra. Der Betonstahl rechnet seit [KOS-04](../KOS-04/Bericht.md) mit dem angenommenen Gehalt, bis jemand einen eigenen Wert einträgt.

## Kosten

Jeder Betrag wird je Bauteil und Position auf Cent gerundet und danach addiert.

| Bauteil | Mauerwerk | Dämmsystem | Zulage 2 cm | Innenputz | Anstrich | Summe |
|---|---|---|---|---|---|---|
| Lange Wand | 867,46 | 1.047,79 | 78,58 | 303,41 | 72,82 | 2.370,06 |
| Kurze Wand | 801,22 | 965,12 | 72,38 | 261,30 | 62,71 | 2.162,73 |

| Gruppe | Rechnung | Betrag in EUR |
|---|---|---|
| Wände | 2 × 2.370,06 + 2 × 2.162,73 | 9.065,58 |
| Fenster | 2 × 1,68 × 500 | 1.680,00 |
| Bodenplatte ohne Stahl | 828,85 + 126,72 | 955,57 |
| Netto ohne Betonstahl | | 11.701,15 |
| Betonstahl | 5,52568 × 80 × 2 | 884,11 |
| **Netto vollständig** | | **12.585,26** |

Bruttogrundfläche 27,6284 m², Kosten 12.585,26 ÷ 27,6284 = 455,52 EUR/m².

Mit gewählten Aufschlägen von 10 % Nebenkosten und 10 % Mehrwertsteuer: 1.258,53 und (12.585,26 + 1.258,53) × 0,10 = 1.384,38, zusammen 15.228,17 EUR. Beide Sätze sind nur Prüfwerte.

## Fenster 1 von 1,20 auf 1,80 m verbreitern

Fensterfläche 1,80 × 1,40 = 2,52 m².

| Teil der langen Wand | Neue Menge | Neuer Betrag | Änderung |
|---|---|---|---|
| Mauerwerk | 13,728 − 2,52 = 11,208 m², 2,68992 m³ | 806,98 | −60,48 |
| Dämmsystem | 12,274779 m² | 981,98 | −65,81 |
| Zulage 2 cm | 12,274779 m² | 73,65 | −4,93 |
| Innenputz | 11,41208 m² | 285,30 | −18,11 |
| Anstrich | 11,41208 m² | 68,47 | −4,35 |
| Wand gesamt | | 2.216,38 | **−153,68** |
| Fenster | 2,52 m² | 1.260,00 | **+420,00** |
| Gebäude | | 12.851,58 | **+266,32** |

Alle übrigen Bauteile bleiben unverändert. Erlaubte Abweichung bei Mengen: 0,000001 in der jeweiligen Einheit. Bei Beträgen: keine.

## Bestand, Rückbau und Neubau

Derselbe Raum als festgehaltener Bestand, danach Fenster 1 verbreitert. Bestehende Wände zählen nicht zu den Kosten. Erwartet werden: Rückbau des alten Fensters 1 Stück, Durchbruch im Mauerwerk auf der Wandachse 0,60 × 1,40 × 0,39 = 0,3276 m³, neues Fenster 2,52 m². Die Bodenplatte gilt als ungeklärt, bis jemand Bestand oder Neubau wählt.

## Neuere Module

Diese Sollwerte stammen aus den Handrechnungen der Fachmodule. Hier steht nur, was davon in die Kosten eingeht. Festgelegt vor dem ersten Lauf.

| Fall | Rechnung | Sollwert |
|---|---|---|
| Balkon, Beton ([BIM-32](../BIM-32/Balkone.md)) | 1,3104 + 0,0231 | 1,3335 m³ |
| Balkon, Umfang der Platte | 2 · (4,00 + 1,80) | 11,60 m |
| Balkon, Belag und Abdichtung | 4,00 · 1,80 | je 7,20 m² |
| Balkon, Geländer und Trennung | 4,00 + 2 · 1,80 und 4,00 | 7,60 m und 4,00 m |
| Halle, Wand ohne Tor ([BIM-42](../BIM-42/Hallen-und-Tiefgaragen.md)) | 422,832 + 212,520 − 18,00 | 617,352 m² |
| Garage, Stellplätze | 4 · 5 | 20 Stück |
| Glastrennwand, Glas ([BIM-39](../BIM-39/Pruefblatt.md)) | siehe dort, Fall B | 14,285 m² |
| Glastrennwand, Profile | 21,00 + 11,30 | 32,30 m |
| Sockelleiste ([BIM-41](../BIM-41/Pruefblatt.md)) | 22,00 − 1,00, Höhe 0,06 m | 21,00 m und 1,26 m² |
| Doppelboden, Hohlboden und Decken, Raum 6,00 × 5,00 m ([BIM-41](../BIM-41/Pruefblatt.md)) | 6,00 · 5,00 | je Schicht 30,00 m² |
| Vordach 0,60 × 0,50 m, 3° | 0,60 · 0,50 ÷ cos 3° | 0,300412 m² |
| Zeltdach, Gratsparren ([BIM-36](../BIM-36/Dachformen.md)) | 4 · √(5² + 4² + 3²) | 28,284 m |
| Zeltdach, Sparrenschicht | 2 · ½ · 10 · 5 + 2 · ½ · 8 · √34 | 96,648 m² |
| Sheddach, Glas | 3 · 4,424251 | 13,272752 m² |
| Zwei Häuser mit einschaliger Trennwand | eine Wand je Geschoss, zwei Geschosse | 2 Wände nur beim ersten Haus |

Ergänzt am 29. Dezember 2026 nach dem ersten gemeinsamen Lauf: die Zeile zu Doppelboden, Hohlboden und Decken. Der Prüfkatalog hat eine weitere erfundene Zeile je Stück, damit der Import die Sprache erkennt. Sie gehört zu keinem Bauteil. Kein Sollwert wurde geändert.
