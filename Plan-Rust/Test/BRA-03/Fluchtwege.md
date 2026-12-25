# BRA-03 · Fluchtwege

Stand: 24. Dezember 2026

**Prüfstand:** Übersetzt. 16 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

- Gemeinsame Wegsuche in `src/wegsuche` für Fluchtwege und barrierefreie Wege. Sie arbeitet auf den Raumumrissen, Türöffnungen und Treppen des Modells.
- Je Raum: kürzester Weg vom entferntesten Punkt zum nächsten Ausgang oder gesicherten Bereich, engste Stelle und ein Weg zu einem anderen Ausgang.
- Eingaben: Ausgänge ins Freie, gesicherte Räume, gesperrte Türen und drei Grenzwerte (Weglänge, zweiter Weg, lichte Breite).
- Bedienung im Fenster „Brandabschnitte“, Bereich „Fluchtwege“. Der gewählte Raum zeigt beide Wege, die engste Stelle und die Unterbrechung im Grundriss.
- Agent und Hand verwenden denselben Auftrag: `{"auftrag":"fluchtweg","vorgang":{…}}`.

## Verfahren

| Schritt | Verfahren |
|---|---|
| Freie Fläche | Räume und Türöffnungen ohne Wände, Möbel, Sanitärobjekte, Stützen, Treppenläufe, Treppenöffnungen, Lufträume und Teilgeschosse. Der Rand entsteht aus den Kanten des Modells, ohne Raster. |
| Kürzester Weg | Sichtbarkeitsnetz über alle Ecken, an denen ein Weg abknicken kann, dann Dijkstra. Bei Gleichstand entscheidet die Nummer, jede Wiederholung liefert denselben Weg. |
| Treppe | Lauflinie des Treppenmodells, Läufe schräg und Podeste waagrecht gemessen. |
| Entferntester Punkt | Alle freien Ecken, dazu ein Raster von 0,50 m und eine Nachsuche bis 0,1 mm. |
| Geforderte Breite | Jeder schmalere Spalt wird zur Sperre. Gibt es so keinen Weg, zeigt PLAN den kürzesten Weg und seine erste zu schmale Stelle. |
| Zweiter Weg | Zuerst ohne alle Türen und Treppen des ersten Wegs, sonst mit gemeinsamer Strecke. Die gemeinsamen Türen und Treppen werden genannt. |
| Rechenstand | Die Länge wird aus den Eckpunkten im gemeinsamen Rechenstand gebildet und ist wiederholbar. |

Die Verfahren sind allgemeine Geometrie und Graphensuche. PLAN bringt keinen Grenzwert mit. Jeder Grenzwert braucht Zahl, Fundstelle, Stand und ein gewähltes Regelprofil. Wechselt die Fassung oder ändert sich das Profil, ist der Vergleich wieder offen.

## Festlegungen

- Ein Weg endet in der Mitte der Tür auf der Wandachse.
- Der Weg läuft dicht an Ecken vorbei. Er ist die kürzeste mögliche Länge ohne Abstand zu Wänden. Ob das Regelwerk so misst, entscheidet die Fachperson.
- Türflügel zählen nicht als Hindernis, weil sie sich öffnen lassen. Die Öffnungsrichtung wird nicht bewertet.
- Ohne Ausstattung kennt PLAN nur das Rohbaumaß einer Tür. Ist schon das zu klein, ist es eine Abweichung. Sonst bleibt die Breite offen.
- Ein zweiter Weg mit gemeinsamer Tür oder Treppe bleibt offen, auch wenn seine Länge passt.

## Handrechnung am Prüfhaus

Zwei Räume, 10 × 6 m Achsmaß, Wände 0,20 m. Tür 21 im Westen, Tür 22 im Osten ins Freie, Tür 11 dazwischen.

| Größe | Rechnung | Soll |
|---|---|---:|
| Raum A, erster Weg | √(3,9² + 4,4²) | 5,880 m |
| Raum A, zweiter Weg | 1,9 + 0,2 + √(5,9² + 0,5²) | 8,021 m |
| Raum A, Tür 21 gesperrt | √(3,8² + 2,9²) + √(6,1² + 1,5²) | 11,062 m |
| Raum B, Ecke bis Tür 21 | √(5,8² + 2,9²) + 0,2 + √(3,9² + 1,5²) | 10,863 m |

**Abnahme:** Tür 21 wird gesperrt und verschwindet aus dem Wegenetz. Der bisherige zweite Weg über Tür 22 wird der erste, ein weiterer fehlt und wird gemeldet.

**Grenzfälle:** Weglänge gleich Grenzwert gilt als eingehalten, 1 mm mehr ist eine Abweichung. Ein Durchgang von genau 1,00 m erfüllt 1,00 m, aber nicht 1,001 m. Hindernisse, die sich nur berühren, sind kein Durchgang.

**Gegenproben:** Ein Rasterweg mit 0,10 m Zellen und 16 Richtungen kennt nur die Rohmaße und muss die genaue Länge eingrenzen. Der Punkt zwischen zwei Ausgängen wird getrennt durch Halbieren bestimmt. Eine Gegenprobe durch eine Fachperson steht aus.

## Tests

Alle bestanden:

- `src/wegsuche/tests.rs`: 8 Tests zu Hindernissen, Breiten, Berührung, Türen, Fernpunkt, Raster, Treppe und Grenzwert.
- `src/brandschutz/tests/fluchtwege.rs`: 8 Tests zu Abnahme, Grenzfall, fehlenden Angaben, Rohbaumaß und lichtem Maß, gesichertem Bereich, Treppe, Veralten nach Modelländerung, altem Projekt, JSON-Auftrag und Bedienung mit echten Klicks.

## Änderungen an gemeinsamen Dateien

- `src/main.rs`: `mod wegsuche;`
- `src/app.rs`: Beim Laden eines Projekts wird der Sitzungszustand des Fensters „Brandabschnitte“ zurückgesetzt.
- `src/barrierefrei.rs`, `src/barrierefrei/umgebung.rs`: Hindernisse am Boden und Türöffnungen für die Wegsuche freigegeben.

Neue Projektfelder liegen unter `brandschutz.fluchtwege`. Sie sind optional und werden ohne Inhalt nicht gespeichert.

## Grenzen und offene Punkte

- Teilgeschosse und Treppen, die dort enden, werden nicht durchsucht und als Hinweis genannt.
- Deckenöffnungen aus dem Deckenmodell, die weder Treppe noch Luftraum sind, zählen nicht als Hindernis.
- Fenster als Anleiterstelle, Personenzahlen, Stauung und Räumungszeit sind nicht enthalten.
- Ein Geschoss mit mehr als 1.500 Eckpunkten wird mit einer Meldung abgelehnt.
- Der Weg vom gesicherten Bereich ins Freie wird nur auf Vorhandensein geprüft, nicht auf Länge.
- Alle Ergebnisse sind Vorbemessung, bis eine Fachperson sie freigibt.
