# PLN-08 · Listen und Raumbuch

**Stand 29. Dezember 2026:** Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.csv). Sie sind von Hand gerechnet und lagen vor dem ersten Programmlauf fest.

## Was neu ist

**Eine gemeinsame Zeile.** Räume, Türen, Fenster und Bauteile stehen in derselben Zeilenform. Jede Zeile trägt die dauerhafte Kennung des Bauteils, seine Bezugsgeometrie, den Bauzustand und zu jeder Menge den Rechenweg mit den einzelnen Abzügen. Fenster, Planblatt, CSV-Datei und KI-Agent lesen dieselben Zeilen. Im Projekt gespeichert ist davon nichts, die Listen entstehen bei jeder Änderung neu.

**Vier Listen.**

| Liste | Inhalt | Quelle im Modell |
|---|---|---|
| Raumbuch | Fläche, Umfang, lichte Höhe, Inhalt, Wandfläche, Beläge, Türen, Fenster, Ausstattung, Raumtyp, Einheit | Raumerkennung, Ausbau (BIM-41), Raumtypen (BIM-35), Nutzungseinheiten (BIM-34) |
| Türliste | Bauart, Räume auf beiden Seiten, Maße, Anschlag, Beschlag, Schließung, Schutz | Tür- und Fensterliste (BIM-39) |
| Fensterliste | wie Türen, dazu Brüstung | Tür- und Fensterliste (BIM-39) |
| Bauteilliste | Wände, Glaswände, Decken, Ausbau, Balkone, Vorbauten, Dach und weitere Teile mit Mengen | Mengenliste (KOS-02) |

**Bauzustand.** Mit einem festgehaltenen Bestand gibt es die Sichten Endstand, Bestand, Rückbau und Neubau. Das Programm ordnet alte und neue Öffnungen einander zu.

**Planblatt.** Eine Liste lässt sich auf A3-Blätter legen und folgt dort dem Modell. Lange Listen laufen über mehrere Blätter. Wird eine Liste länger, als Blätter da sind, meldet das Planbuch die fehlende Fortsetzung.

## Bedienung

„Listen und Raumbuch“ steht im Projektbrowser unter den Geschossen und in der Befehlssuche. In der Ausgabe führt „Je Bauzustand“ von den bisherigen Listen dorthin. Ein Klick auf eine Zeile öffnet das Geschoss und wählt das Bauteil aus. Wer ein Bauteil im Grundriss auswählt, sieht seine Zeile markiert. Unter der Liste stehen alle Angaben der gewählten Zeile mit Rechenweg.

Das Auflegen auf Planblätter ist ein Schritt für Strg+Z. Fenster und KI-Agent (Fachauftrag „Listen und Raumbuch“) nutzen dieselbe Fachoperation. Der Agent kann außerdem die Zahlen je Bauzustand abfragen. Das ändert nichts am Projekt.

## Begriffe

| Begriff | Bedeutung |
|---|---|
| ersetzt | Alte und neue Öffnung gleicher Art haben in derselben Wandachse eine gemeinsame Fläche. |
| umgebaut | Wie ersetzt, aber aus einem Fenster wird eine Tür oder umgekehrt. |
| geändert | Dasselbe Bauteil hat andere Maße. Es zählt im Rückbau und im Neubau und ist getrennt ausgewiesen. |
| entfällt, neu | Ohne Gegenstück im anderen Stand. |
| Endstand | Alles außer dem Rückbau. |
| Bestand | Was bleibt und was zurückgebaut wird. |

Ein Raum „bleibt“, wenn Umriss und Öffnungen gleich sind. Ein geänderter Raum behält Nummer und Namen in beiden Ständen.

## Abnahme 1: Türen im Referenzumbau

Von Hand gezählt nach der Beschreibung in [BIM-31](../BIM-31/Referenzumbau.md).

| | EG | OG | DG | Summe |
|---|---:|---:|---:|---:|
| Bestand | 7 | 4 | 0 | 11 |
| Rückbau | 3 | 0 | 0 | 3 |
| Neubau | 3 | 1 | 3 | 7 |
| Endstand | 7 | 5 | 3 | 15 |

- Rückbau: Ladentür, Haustür und die Tür in Wand D.
- Neubau: Ladentür und Haustür als Ersatz, die Tür zum Anbau anstelle des Nordfensters, dazu vier Türen in den neuen Wänden E, F und G.
- **Ersetzt sind 2 Türen.** Eine entfällt ohne Ersatz, eine entsteht aus einem Fenster, vier haben keinen Vorgänger.

Gegenprobe: 11 − 3 + 7 = 15. Bei den Fenstern sind es 16 − 9 + 12 = 19, davon 8 ersetzt. Die Zahlen passen zu den Zeilen Z1 bis Z8 im Prüfblatt von BIM-31.

## Abnahme 2: Raumbuch

Eine Innentür hat das Rohbaumaß 0,885 × 2,01 m = 1,77885 m², das Fenster 1,51 × 1,385 m = 2,09135 m².

| Größe | Hotelzimmer 101 | Bad 101 | Büro 2 (1.02) |
|---|---:|---:|---:|
| Fläche | 3,80 × 5,70 − 1,96 × 2,16 = 17,4264 m² | 1,84 × 2,04 = 3,7536 m² | 2,88 × 4,74 = 13,6512 m² |
| Umfang | 19,00 m | 7,76 m | 15,24 m |
| Lichte Höhe | 2,77 m | 2,77 m | 3,09 m |
| Inhalt | 48,2711 m³ | 10,3975 m³ | 42,1822 m³ |
| Wand vor Abzug | 52,6300 m² | 21,4952 m² | 47,0916 m² |
| Öffnungen | 2 Türen, 1 Fenster = 5,6491 m² | 1 Tür = 1,7789 m² | 1 Tür, 1 Fenster = 3,8702 m² |
| Wandfläche | 46,9810 m² | 19,7164 m² | 43,2214 m² |
| Bodenbelag | offen | offen | Teppichfliesen |

## Tests

| Prüfung | Datei |
|---|---|
| Türen und Fenster je Bauzustand, gegenseitiger Verweis | `src/listen/tests.rs` |
| Raumbuch Hotelzimmer, Bad und Büro | `src/listen/tests.rs` |
| Klick zeigt das Bauteil, Änderung und Rücknahme an der Zeile | `src/listen/tests.rs` |
| Auswahl im Grundriss markiert die Zeile | `src/listen/tests.rs` |
| Offene Werte, Tabelle in vier Sprachen, Spaltenbreiten | `src/listen/tests.rs` |
| Auflegen in einem Schritt, Speichern, Rücknahme | `src/listen/tests.rs` |
| KI-Agent mit Vorschlag, Übernahme und Rücknahme | `src/listen/tests.rs` |
| Lange Listen, fehlende Fortsetzung, umsortierte Geschosse | `src/planbuch/listenblatt.rs` |

Für die Fensterprobe gibt es sieben Bilder (`src/fensterprobe/listenbild.rs`).

## Grundlage für das Leistungsverzeichnis (PLN-09)

`listen::zeilen` liefert je Zeile Kennung, Teil des Bauteils, Bezugsgeometrie, Bauzustand und Mengen. Eine Menge nennt Bruttowert, einzelne Abzüge mit der abgezogenen Öffnung und den Rechenweg. Damit lassen sich Öffnungen später nach einer belegten Regel übermessen. Eine solche Regel ist hier nicht enthalten.

## Grenzen

- **Alter Bestand.** Der festgehaltene Bestand enthält keine Raumhöhe. Bei Räumen im Rückbau bleiben Höhe, Inhalt und Wandfläche offen. Raumnamen gibt es nur, wenn der Raum einen Nachfolger hat.
- **Lichte Höhe.** Sie bleibt offen unter Dachschrägen, bei Teilgeschossen, unter einem Luftraum und wenn ein Aufbau nur für einen Teil des Raums gilt. Inhalt und Wandfläche sind dann ebenfalls offen.
- **Wandflächen** gelten ohne Laibungen. Der Umfang zieht Türen nicht ab.
- **Bauteile ohne Umriss.** Bei Vorbauten, Hallen, Treppen, Stützen und einigen weiteren Teilen öffnet der Klick nur das Geschoss. Das Programm sagt das dazu.
- **Rechenzeit.** Die Bauteilliste rechnet bei offenem Reiter nach jeder Änderung im Vordergrund. Bei großen Projekten kann das spürbar sein. Gemessen ist es nicht.
- **Sprache.** Überschriften und Bauzustände gibt es in vier Sprachen. Texte aus dem Modell und Rechenwege sind deutsch.
- **Planblatt.** Zu lange Texte sind auf dem Blatt gekürzt. Das Blatt weist darauf hin, die CSV-Datei enthält sie vollständig.
- **Bisherige Listen.** Die Listen in der Ausgabe bleiben für den Endstand bestehen.
