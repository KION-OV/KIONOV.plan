# BRA-02 · Bauteileigenschaften

Stand 24. Dezember 2026 · Paket BRA-02 · nur synthetische Daten

**Prüfstand:** Übersetzt. 6 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht hat am Bildschirm noch niemand geprüft. Alle Zahlen unten sind Sollwerte aus der Handrechnung.

## Umfang

Zu jedem Bauteil einer Brandabschnittsgrenze führt PLAN neben dem Feuerwiderstand drei weitere Eigenschaften. Anforderung und Nachweis stehen getrennt, jeweils mit Quelle und Stand.

| Eigenschaft | Bauteile | Angabe |
| --- | --- | --- |
| Feuerwiderstand | Wand, Decke, Tür, Fenster, Leitung | Minuten, aus BRA-01 unverändert |
| Baustoffverhalten | Wand, Decke, Tür, Fenster | Klasse im Wortlaut des Belegs, oder „nicht gefordert“ |
| Rauchschutz | Tür, Fenster | Ja oder Nein |
| Selbstschluss | Tür | Ja oder Nein |

Die Daten stehen im optionalen Feld `book.brandschutz.eigenschaften`. Verfahren und Vergleich liegen in [eigenschaften.rs](../../src/brandschutz/eigenschaften.rs), die Eingabe in [eigenschaftsdialog.rs](../../src/brandschutz/eigenschaftsdialog.rs).

## Verfahren

Verglichen werden nur zwei belegte Angaben. Das Verfahren kennt keine Normtabelle und keine Rangfolge von Klassen.

| Anforderung | Nachweis | Ergebnis |
| --- | --- | --- |
| fehlt | fehlt oder vorhanden | offen |
| Ja, Klasse oder Minuten | fehlt | offen |
| nicht gefordert | beliebig | nicht gefordert |
| Ja | Ja | Nachweis deckt die Anforderung |
| Ja | Nein | Nachweis weicht ab |
| Klasse | dieselbe Klasse, ohne Rücksicht auf Leerzeichen und Großschreibung | Nachweis deckt die Anforderung |
| Klasse | andere Klasse | offen, Klassen fachlich zuordnen |
| Minuten | gleich viele oder mehr | Nachweis deckt die Anforderung |
| Minuten | weniger | Nachweis weicht ab |

Das Wort „erfüllt“ kommt in keinem Ergebnis vor. Bauteile zur Außenluft zählen erst, wenn zu ihnen eine Angabe vorliegt.

Je Seitenpaar mit mindestens einer Eigenschaft entsteht der Rechenschritt `eigenschaften_<Seite>_<Seite>` mit Anzahl, belegt, nicht gefordert, abweichend und ungeklärt. Quelle, Stand und Klasse stehen im Laufprotokoll. Ändert sich eine Angabe, rechnet nur dieser Schritt neu. Ohne Eigenschaften bleibt das Rechenmodell aus BRA-01 unverändert.

## Handrechnung

Prüfhaus aus BRA-01, Grenze BA 2 | BA 3 im Erdgeschoss: Wand 6 und Wand 7 mit je einem Merkmal, Tür 12 mit drei Merkmalen, zusammen fünf.

| Bauteil | Merkmal | Anforderung | Nachweis | Soll |
| --- | --- | --- | --- | --- |
| Wand 6 | Baustoffverhalten | Muster 1 | Muster 2 | offen |
| Wand 7 | Baustoffverhalten | Muster 1 | muster1 | gedeckt |
| Tür 12 | Baustoffverhalten | nicht gefordert | – | nicht gefordert |
| Tür 12 | Rauchschutz | Ja | Ja | gedeckt |
| Tür 12 | Selbstschluss | Ja | Nein | weicht ab |

Summe: 2 belegt, 1 nicht gefordert, 1 abweichend, 1 ungeklärt. Der Befund an Tür 12 liegt bei x 5,00 und y 2,00.

**Grenzfall:** 60 Minuten gefordert und 60 nachgewiesen decken sich, 59 nicht. **Gegenprobe:** Die Entscheidungstafel ist im Test mit allen zwölf Fällen von Hand ausgeschrieben und wird unabhängig vom Prüfhaus verglichen. Eine Gegenprobe durch eine Fachperson steht aus.

## Bedienung

Im Fenster „Brandabschnitte“ öffnet ein Klick auf das Bauteil seine Eigenschaften. „Eigenschaft prüfen“ zeigt Vorher und Nachher, „Übernehmen“ ändert das Projekt in einem Schritt. Abweichende Nachweise stehen als Liste mit Geschoss, Punkt und Grund über den Bauteilen. Der Grundriss kreist das gewählte Bauteil ein und beschriftet Abweichungen. Offene Angaben stehen nur in der Liste.

## Tests

Sechs Tests in [tests/eigenschaften.rs](../../src/brandschutz/tests/eigenschaften.rs): Entscheidungstafel, Handrechnung mit Ort und Laufprotokoll, gleiche Minuten, gezieltes Veralten, falsche Eingaben mit Rücknahme, Datei und altem Projekt, Bedienung mit echten Klicks. Alle bestanden.

## Änderungen an gemeinsamen Dateien

Keine.

## Grenzen und offene Punkte

- Eine höhere Klasse gilt nicht von selbst als ausreichend. Die Rangfolge ist eine fachliche Zuordnung und bleibt offen.
- Rauchschutz und Selbstschluss werden bei Wänden und Decken nicht geführt.
- Der Nachweis gilt je Bauteil, nicht je Einbausituation oder Anschluss.
- Eine Freigabe durch eine Fachperson ist nicht angeschlossen. Alle Ergebnisse bleiben eine Vorbemessung.
