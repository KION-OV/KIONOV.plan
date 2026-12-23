# BAA-01 · Bewegungsflächen für die Barrierefreiheit

Stand: 23. Dezember 2026

**Prüfstatus:** Programm und Tests sind geschrieben, aber noch nicht übersetzt und noch nicht ausgeführt. Dieser Bericht nennt deshalb erwartete Werte und keine Testergebnisse. Auch die Bedienung wurde noch nicht im laufenden Programm geprüft.

PLAN trifft hier keine Aussage zur Erfüllung einer Norm oder Vorschrift. Das Programm enthält keine geforderten Maße. Es berechnet nur, wo und wie weit eine eingegebene Fläche mit dem Modell überschneidet.

## Umfang

| Bereich | Umsetzung |
|---|---|
| Form | Rechteck mit Breite und Tiefe oder Kreis mit Durchmesser, Drehung um die eigene Mitte |
| Lage | an einer Tür (Wandseite wählbar), an der Vorderkante eines Möbels oder Sanitärobjekts oder frei im Raum |
| Maß | Eingabe in Metern mit Quelle und Stand. Neue Flächen beginnen leer oder mit dem zuletzt in dieser Sitzung eingegebenen Maß |
| Hindernisse | Wände, überstrichene Fläche der Türflügel, Möbel, Sanitärobjekte, Stützen des Geschosses |
| Ergebnis | überschnittene und freie Fläche, Anteil je Art, Fläche und Ort je Hindernis, Berührungen, kleinster Abstand |
| Bedienung | Rechtsklick auf Tür, Möbel oder Raum, Befehlssuche „Bewegungsflächen“, direktes Verschieben im Grundriss, Entf, Strg+Z |

Eine Bewegungsfläche an einer Tür gehört zur Wandseite. Wechselt die Öffnungsrichtung der Tür, bleibt die Fläche liegen und nur das Ergebnis ändert sich. Fehlt später die Tür oder das Möbel, bleibt die Fläche an ihrer letzten Lage gestrichelt sichtbar und wird nicht gerechnet.

Hand und Agent verwenden dieselben Aufträge `anlegen`, `aendern`, `verschieben` und `entfernen` mit Prüfung, Vorschau ohne Planänderung und Rücknahme als ein Schritt. Der Agent hat noch keinen eigenen Aufruf in seiner Werkzeugliste.

## Rechnung

Jede Bewegungsfläche ist ein Schritt `bf_<Nummer>` im Rechenstand aus RECH-01.

| Eingabe | Einheit | Herkunft |
|---|---|---|
| Breite, Tiefe, Durchmesser | m | Quelle, Stand der Quelle und Eingaberevision |
| Quelle eingetragen | 1 | wie das Maß, 0 oder 1 |
| Mitte und Winkel | m, ° | Tür, Möbel oder freie Lage, Eingaberevision und Prüfsumme der Lage |
| Punkte der Hindernisse | m | Kennung des Bauteils und Prüfsumme seiner Geometrie |

Die Eingaberevision steigt mit jeder Änderung an einer Fläche um eins. Nur Teile bis 10 cm um die Bewegungsfläche gehen in die Rechnung ein. Eine geänderte Tür macht daher nur die Flächen in ihrer Nähe veraltet.

Ergebnisse sind Fläche, Überschneidung, freie Fläche, die Anteile für Wand, Türflügel, Möbel, Sanitärobjekt und Stütze sowie die Anzahl betroffener Hindernisse. Zwischenwerte sind Schnittfläche, Schwerpunkt oder nächste Stelle und Abstand je Hindernis.

- Teilen sich mehrere Hindernisse einen Bereich, zählt er in der Summe einmal.
- Ab 1 mm² gilt eine Überschneidung. Darunter gilt bis 0,1 mm Abstand eine Berührung.
- Bögen werden als einbeschriebene Vielecke mit angestrebten 0,02 mm Pfeilhöhe gerechnet. Die Schnittfläche ist dadurch eher zu klein. Die größte mögliche Abweichung steht als Zwischenwert `bogenfehler` im Ergebnis. Der Näherungsfehler gekrümmter Wände bis 0,1 mm Pfeilhöhe ist darin nicht enthalten.
- Fehlt die Quelle oder ihr Stand, enthält der Lauf eine Warnung. Grundriss, Liste und Fenster nennen das Maß ohne Quelle und das Ergebnis ungeklärt.

## Referenzfall von Hand

Die Wandachse liegt auf y = 0, die Wand ist 0,20 m dick. Die Tür reicht von x = 2,00 m bis 3,00 m, das Band liegt bei (2,00; 0). Die Testfläche von 1,50 × 1,50 m liegt auf der Plusseite an der Wand an: x von 1,75 bis 3,25 m, y von 0,10 bis 1,60 m. Dieses Maß ist ein Testwert.

| Fall | Rechnung | Erwartet |
|---|---|---|
| Tür öffnet zur Fläche | π/4 − (0,1 · √0,99 + arcsin 0,1) / 2 | 0,685565 m² |
| Tür öffnet zur anderen Seite | Flügel liegt bei y ≤ 0 | 0 m², Abstand 0,10 m |
| Fläche liegt an der Wand an | gemeinsame Kante bei y = 0,10 m | 0 m², Berührung |
| Kreis Ø 1,00 m, Mitte 0,50 m vor der Wandfläche | ein Berührpunkt | 0 m², Berührung |
| Derselbe Kreis 1 mm weiter weg | | getrennt, Abstand 1 mm |
| Derselbe Kreis 1 cm in der Wand | r² arccos((r − h)/r) − (r − h) √(2rh − h²) | rund 0,00133 m² |

Die Gegenrechnung im Test zerlegt die Fläche in 200.000 waagrechte Streifen und summiert die gemeinsame Breite zweier Intervalle. Sie verwendet weder die Vielecke noch die Flächenverschneidung des Rechenkerns. Sie wird für Rechteck und Kreis gegen den Türflügel genutzt.

## Geschriebene Tests

| Datei | Inhalt |
|---|---|
| [tests.rs](../../src/barrierefrei/tests.rs) | beide Öffnungsrichtungen, Berührung, Kreis gegen Türflügel, Wandecke und Türöffnung, Summe ohne Doppelzählung, Sanitärobjekt und Stütze, zweiflügelige Tür und Schiebetür, fehlende Quelle, gezieltes Neurechnen und Wiederholung eines Laufs |
| [bedientest.rs](../../src/barrierefrei/bedientest.rs) | Aufträge und Eingabeprüfung, fehlender Bezug, Rücknahme und Wiederholung, Speichern und Laden, altes Projekt ohne das neue Feld, Rechtsklick an der Tür, Verschieben, Abbruch mit Esc und Löschen über echte Zeiger- und Tasteneingaben |

Aufruf für die spätere Prüfung im Ordner `Plan-Rust`:

```powershell
cargo test barrierefrei
```

## Grenzen

- Türflügel werden bis 90° geöffnet gerechnet. Der Radius entspricht dem Grundrisssymbol, bei der einfachen Tür der Rohbaubreite ab Wandachse. Flügeldicke, Drücker und größere Öffnungswinkel fehlen.
- Der geöffnete Teil von Schiebetüren, Fensterflügel, Treppen, Träger und Referenzmodelle zählen nicht als Hindernis.
- Wände werden am Fußboden geschnitten. Fenster unterbrechen sie nicht, auch keine bodentiefen.
- Möbel und Sanitärobjekte zählen mit ihrer ganzen Grundrissfläche, unabhängig von der Höhe. Unterfahrbare Bereiche werden nicht erkannt.
- Außenecken werden zwischen genau zwei geraden Wänden mit gemeinsamem Achspunkt ergänzt. Bei geformten Wänden und Knoten mit mehr Wänden kann außen ein kleines Stück fehlen.
- Der Rechenstand wird beim Öffnen neu aufgebaut. Läufe und ihr Archiv stehen nicht in der Projektdatei. Gespeichert werden die Eingaben mit Quelle und Eingaberevision.
- Die Quelle wird nur auf Vollständigkeit geprüft. Ob Dokument, Stand und Maß zutreffen, entscheidet die verantwortliche Person.

## Offen

- Übersetzen, Tests ausführen und die Bedienung im laufenden Programm prüfen.
- Bewegungsflächen in Planausgabe und 3D zeigen.
- Die Aufträge in die Werkzeugliste des Agenten aufnehmen.
- Fang freier Flächen an Wänden und Möbeln.
