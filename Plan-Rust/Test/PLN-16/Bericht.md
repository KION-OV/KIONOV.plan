# PLN-16 · Fenster, Türen, Treppen und Bäder 1:20

**Stand 29. Dezember 2026:** Umgesetzt. Programm und Tests übersetzen ohne Fehler. Die Tests sind noch nicht gelaufen, die Prüfbilder noch nicht aufgenommen. Die gezeichneten Blätter hat noch niemand angesehen. Das folgt im gemeinsamen Lauf des Blocks.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und im [Prüfblatt](Pruefblatt.csv). Sie lagen vor dem ersten Lauf fest.

## Was neu ist

Das Planbuch kennt vier weitere Blätter. Alle stehen im Maßstab 1:20, wählbar sind auch 1:10, 1:25 und 1:50.

| Blatt | Nummer | Inhalt |
|---|---|---|
| Fensterblatt, Türblatt | FE-01, TU-01 | Je Typ eine Ansicht von außen, dazu je Wandaufbau ein senkrechter und ein waagrechter Schnitt. Rohbaumaß, Rahmenaußenmaß, lichtes Maß, Teilung, Brüstung, Sturz, Lage des Rahmens in der Wand, Öffnungsart und Anschlag. Glas, Beschlag, Schließung, Schutz und Verschattung, soweit eingetragen. Stückzahl und Tabelle der Einbauorte. |
| Treppenplan | TR-01 | Grundriss mit nummerierten Steigungen, Lauflinie, Deckenöffnung und Wandabständen. Schnitt entlang der Lauflinie mit jeder Steigung und jedem Auftritt, Läufen, Podest, Laufplatte, Durchgangshöhe, Geländer und Höhen über ±0,00. |
| Badplan | BA-01 | Grundriss und alle Wandseiten von innen, im Uhrzeigersinn. Sanitärobjekte mit Achsen, Anschlüsse mit Höhe über dem fertigen Fußboden, Vorwand, Belag und Bewegungsflächen. |

**Gleiche Typen.** Öffnungen mit gleicher Bauart, gleichen Maßen und gleicher Teilung stehen gemeinsam auf einem Blatt. Was sich von Ort zu Ort unterscheidet, etwa Wandaufbau, Brüstung oder Anschlag, steht als eigene Spalte in der Tabelle. Wird eine Öffnung geändert, bildet sie einen eigenen Typ. Das bisherige Blatt gilt dann als veraltet und nennt nach dem Nachführen die richtige Stückzahl.

**Werte aus den Listen.** Nummern, Raumbezug, Anschlag, Beschlag und Schutz liest das Blatt aus der Tür- und Fensterliste (PLN-08). Räume und Wandseiten des Bads stammen aus der Wandabwicklung (PLN-05).

**Fehlendes bleibt offen.** Was im Modell nicht eingetragen ist, steht unter der Zeichnung als offener Punkt und wird weder geschätzt noch gezeichnet.

**Legende und Aufbauten.** Alle vier Blätter sind Ausführungsblätter im gemeinsamen Blattaufbau (PLN-18). In der Zeichnung steht keine eigene Legende. Das Blatt meldet dem Planbuch, welche Schraffuren, Linienarten, Zeichen, Kürzel und Aufbauten vorkommen. Die Schichten der Wände, der Vorwand und der Beläge stehen dadurch in der gemeinsamen Aufbautenliste, in der Zeichnung nur ihr Kürzel und Name.

**Prüfung vor der Ausgabe.** Jede Maßkette geht mit ihren geschriebenen Zahlen an das Planbuch. Als Pflichtmaße gemeldet sind die Rohbaukanten der gezeichneten Öffnung sowie im Bad die Achsen der Objekte, die Kanten der Öffnungen und die Anschlüsse. Der Treppenplan meldet nur seine Ketten.

## Bedienung

Im Planbuch unter „Aus dem Modell ableiten“ legt „Werkblätter 1:20 …“ für Fenster, Türen, Treppen oder Bäder alle Blätter an, die noch fehlen. Einzelne Blätter lassen sich wie jede andere Zeichnung über die Quelle einer Ansicht wählen. Der KI-Agent nutzt im Fachauftrag „Planbuch“ dieselbe Fachoperation und kann zusätzlich einen einzelnen Gegenstand nennen, zum Beispiel F-01. Jeder Auftrag ist ein Schritt für Strg+Z.

## Abnahme

| Prüfung | Handrechnung |
|---|---|
| Fenster 1,51 × 1,385 m | Rahmen 1480 × 1340, licht 1320 × 1180, Flügelfeld 610 mm, 8 Stück |
| Dasselbe Fenster mit 1,76 m Breite | Rahmen 1730, Flügelfeld 735 mm. 1 Stück im neuen Typ, 7 im alten. Die Liste nennt weiter 8. |
| Innentür 0,885 × 2,01 m | Rahmen 865 × 2000, licht 805 × 1970 mm, 11 Stück |
| Treppe im Wohnhaus | 17 × 18,0 cm = 3,06 m und 16 × 27,0 cm = 4,32 m, Durchgang 2,19 m |
| Treppe im Hotel | 2 Läufe mit je 10 Steigungen und 9 Auftritten, je 2,61 m |
| Bad 101 im Hotel | Nordwand 0,35 + 0,85 + 0,64 = 1,84 m, Ostwand 0,5975 + 0,885 + 0,5575 = 2,04 m |

Das Referenzhotel enthält keine Sanitärobjekte. Für die Abnahme setzt der Prüffall Vorwand, Fliesen, WC, Waschtisch, Dusche, Anschlüsse und eine Bewegungsfläche ein.

## Tests

| Prüfung | Datei |
|---|---|
| Maße von Fenster, Tür, beiden Treppen und Bad gegen das Prüfblatt | `src/ausfuehrung/werkblatt/tests.rs` |
| Geändertes Fenster ändert Zeichnung, Stückzahl und Liste | `src/ausfuehrung/werkblatt/tests.rs` |
| Leeres Bad nennt alles Fehlende, jedes Blatt ist lesbar | `src/ausfuehrung/werkblatt/tests.rs` |
| Keine zweite Legende, Ketten und Gesamtmaße gehen auf, jedes Pflichtmaß steht in einer Kette | `src/ausfuehrung/werkblatt/tests.rs` |
| Anlegen, Rücknahme, Veralten, Nachführen, Speichern, Blattformat | `src/planbuch/werkblatttest.rs` |
| Fünf Prüfbilder | `src/fensterprobe/werkblattbild.rs` |

## Grenzen

- **Fenster und Türen:** Werkstoff und Profil des Rahmens, Glasaufbau und Dicke des Türblatts führt das Modell nicht. Der Schnitt zeigt den Rahmen als Rechteck. Fensterbank, Abdichtung und Befestigung gehören ins Detail 1:5.
- **Treppe:** Unterschneidung, Belag der Stufen, Profil des Handlaufs und Bewehrung fehlen im Modell und stehen als offen auf dem Blatt. Die Laufplatte erscheint nur bei geraden Massivtreppen. Der bestehende Gebäudeschnitt zeichnet sie noch vereinfacht mit 10 cm, der Treppenplan mit denselben 18 cm wie die Mengen.
- **Bad:** Fliesenteilung, Fugen, Gefälle, Abdichtung und Armaturen führt das Modell nicht. Waagrechte Maße gelten ab der Wandfläche ohne Vorwand und Belag. Das steht auf dem Blatt.
- **Rechte Spalte:** Auf diesem Zweig fehlen Legende und Aufbauten noch auf dem Blatt. Die Angaben dafür liefert die Zeichnung schon. Sichtbar werden sie erst, wenn der eingebundene Blattaufbau von PLN-18 dazukommt. „Werkblätter 1:20 …“ legt bis dahin Blätter im bisherigen Format an.
- **Sprache:** Die Namen der Blätter gibt es in vier Sprachen, die Beschriftung in der Zeichnung bisher nur auf Deutsch.
- **Große Blätter:** Räume mit vielen Wandseiten passen bei 1:20 möglicherweise nicht auf A1. Der Auftrag wählt dann 1:25 oder 1:50.

## Offener Prüfstand

1. Tests im gemeinsamen Lauf ausführen, zusammen mit PLN-18.
2. Die fünf Prüfbilder aufnehmen und ansehen. Besonders zu prüfen sind Überdeckungen von Maßzahlen, die Länge der Legende in der rechten Spalte, die Lage der Anschlusshöhen und die Blattgröße des Bads.
3. Ausdruck durch Bauleitung oder Polier beurteilen lassen.
