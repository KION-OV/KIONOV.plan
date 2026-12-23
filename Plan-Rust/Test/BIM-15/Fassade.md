# BIM-15 · Fassadenraster an Öffnungen und Geschossen

Stand: 23. Dezember 2026. Code und Tests sind geschrieben, aber noch nicht gebaut und nicht ausgeführt. Die Sollwerte unten sind von Hand gerechnet. Ob das Programm sie liefert, zeigt erst der gemeinsame Testlauf.

## Umfang

Eine Fassade ist ein eigenes Bauteil vor einer Außenwand. Gespeichert werden Bezugswand, Wandseite, Zahl der Geschosse, Typ, Rastermaß, Ausrichtung, Höhenbezug und Ränder. Feld, Platten und Profile werden daraus bei jeder Modelländerung neu berechnet. Eine versetzte Öffnung oder eine neue Geschosshöhe führt das Raster deshalb ohne eigenen Schritt nach.

- **Bauarten:** Bekleidung mit Fugen und senkrechter Unterkonstruktion sowie Pfosten und Riegel mit Füllung.
- **Feld:** bündige Wände in einer Flucht, von Außenecke zu Außenecke, über ein oder mehrere Geschosse. Oben endet es an OK Dachplatte, an einer niedrigeren Wand oder an einem schrägen Wandkopf.
- **Öffnungen:** Rohöffnung samt schräger Laibung und Anschlussfuge. Betroffene Platten werden beschnitten, geteilt oder entfallen. Tragprofile enden dort und erhalten Randprofile, Pfosten und Riegel einen Rahmen.
- **Raster:** Spalten gleichmäßig, ab Wandanfang, aus der Mitte oder ab Wandende. Reihen je Geschoss mit Fuge auf OK FFB oder durchlaufend.
- **Bedienung:** Rechtsklick auf eine Wand, „Fassade …“. Das Fenster zeigt den Entwurf farbig im Grundriss und nennt Anzahl, Fläche und schmale Reste. „Übernehmen“ ist ein Schritt im Verlauf. Agent und Fenster nutzen denselben Auftrag.
- **Ausgaben:** Grundriss, Grundrissblatt, Schnitt, Gebäudeansicht, 3D und Mengentabelle „Fassaden“ mit Anzahl, Maß, Fläche und Profillänge je Geschoss.

Die vier Typen sind Beispiele ohne Hersteller- und Nachweisbezug. Alle Maße sind Eingaben.

## Abnahmefall 1: versetzte Öffnung

Raum 6 × 4 m, Wände 36 cm dick und 2,75 m hoch. Die Außenfläche der Bezugswand läuft von −0,18 bis 6,18 m. Mit den Rändern −180 und −130 mm bleiben 6,05 m. Raster 1010 × 920 mm, Fugen 10 mm, Anschlussfuge 10 mm.

- Spalten: 6 × 1,00 m + 5 × 0,01 m = 6,05 m
- Reihen: 3 × 0,91 m + 2 × 0,01 m = 2,75 m
- Ohne Öffnung: 18 Platten zu 1000 × 910 mm

| Stand | Rohöffnung | Aussparung mit Fuge | Ergebnis | Fläche |
|---|---|---|---|---|
| vorher | 2,020 bis 3,020 m | 2,010 bis 3,030 m | Spalte 3 in Reihe 2 entfällt, 17 ganze Platten | 17 × 0,91 = 15,4700 m² |
| 505 mm versetzt | 2,525 bis 3,525 m | 2,515 bis 3,535 m | 16 ganze Platten und 2 Passstücke 495 × 910 mm | 16 × 0,91 + 2 × 0,45045 = 15,4609 m² |

Die Öffnung ist 0,91 m hoch und beginnt 0,92 m über OK FFB. Passstück links: 2,515 − 2,020 = 0,495 m. Passstück rechts: 4,030 − 3,535 = 0,495 m.

Unterkonstruktion mit 40 mm Breite und höchstens 600 mm Achsabstand: 13 Achsen. In beiden Ständen laufen 10 durch, 3 enden über und unter der Aussparung, 2 Randprofile stehen daneben. Das sind 18 Profile mit 10 × 2,75 + 6 × 0,91 + 2 × 0,93 = 34,82 m.

## Abnahmefall 2: geänderte Geschosshöhe

Derselbe Raum mit zwei gleichen Geschossen, Raster 1010 × 780 mm. Geschossplatte 0,33 m, Dachplatte 0,20 m. Je Geschoss gilt: Reihenzahl = aufgerundet((Höhe + Fuge) / 0,78).

| Lichte Höhe EG | OK FFB 1. OG | EG | 1. OG | Platten | Fläche |
|---|---|---|---|---|---|
| 2,75 m | 3,08 m | 4 Reihen zu 760 mm | 4 Reihen zu 730 mm, ab 3,08 m | 48 | 35,76 m² |
| 2,95 m | 3,28 m | 5 Reihen zu 646 mm | 4 Reihen zu 730 mm, ab 3,28 m | 54 | 36,90 m² |

Erdgeschoss nachher: 5 × 0,646 + 4 × 0,01 = 3,27 m, darüber liegt die Fuge bis 3,28 m.

## Weitere Prüffälle

Alle Fälle stehen in `src/fassade/tests.rs`.

| Fall | Sollwert |
|---|---|
| Tür 1,00 × 2,10 m in einer Platte 6,00 × 2,75 m | eine ausgeklinkte Platte, 16,5 − 1,02 × 2,11 = 14,3478 m² |
| wandhohe Öffnung | zwei getrennte Stücke, zusammen 13,695 m² |
| Wandkopf von 2,75 auf 1,75 m fallend, 6,00 m lang | 7 ganze und 4 schräge Platten, zusammen 13,50 m² |
| Pfosten und Riegel auf 6,00 × 2,75 m | 10 Felder 1140 × 1300 mm, 6 Pfosten, 15 Riegel, Summe der Ansichtsflächen 16,50 m² |
| derselbe Fall mit Fenster 0,80 × 1,00 m | Summe 15,70 m², also keine Lücke und keine Überdeckung |
| Bezugswand gelöscht | Fassade bleibt, Meldung „Zuordnung prüfen“ |
| ungültige Aufträge | Stand bleibt unverändert |
| JSON, Rücknahme, Wiederholen, Speichern und Laden | gleicher Stand |
| Grundriss, Schnitt, Ansicht, 3D und Mengen vor und nach dem Versetzen | folgen dem Modell |

## Grenzen und offene Punkte

- Gebogene, geneigte und verjüngte Wände werden mit einer Meldung abgewiesen.
- Pfosten und Riegel brauchen gleich hohe, bündige Wände über die ganze Länge. Unter einem schrägen Wandkopf sind sie noch offen.
- Die Unterkonstruktion ist senkrecht. Waagerechte Lagen, Wandhalter, Eckprofile und Befestigungsmittel fehlen. An einem Rücksprung im oberen Geschoss entsteht kein eigenes Randprofil.
- Rahmen eng benachbarter Öffnungen können sich überdecken. Fassaden an Gebäudeecken und Verschattungskästen werden nicht auf Kollision geprüft.
- Nach dem Teilen oder Ersetzen der Bezugswand ist die Zuordnung von Hand zu prüfen. Kopierte Geschosse gehören erst nach Erhöhen der Geschosszahl zur Fassade.
- Der Bodenaufbau und das Gelände begrenzen die Unterkante nicht. Sie wird eingegeben.
- Statik, Brandschutz, Windlast und zulässige Plattenmaße sind nicht nachgewiesen. Der IFC-Export der Fassade fehlt.
- Darstellung und Bedienung wurden noch nicht am laufenden Programm angesehen.
