# KOD-07 · Freigegebene Referenzpakete

**Stand 30. Dezember 2026:** Umgesetzt. Die App ist übersetzt. Die 10 neuen Tests und die Tests der berührten Bereiche sind unter Linux bestanden, zusammen 380. Der volle Lauf und ein Windows-Build folgen mit dem gemeinsamen Block. Prüfbilder am laufenden Programm fehlen noch.

**Nachtrag vom selben Tag, noch nicht übersetzt und nicht getestet:** Ein Fach, das im Projekt nicht vorkommt, kann mit Begründung entfallen. Das betrifft `src/uebergabe/entfall.rs`, die Prüfung, das Fenster und das Verzeichnis des Pakets. Dazu kommt ein Test, der noch nicht gelaufen ist. Die Angaben oben gelten für den Stand ohne diesen Nachtrag.

Der Bericht beschreibt Aufbau und Prüfung eines Pakets. Welche Freigaben ein Zweck braucht, steht im [Bericht zu PLN-12](../PLN-12/Bericht.md).

## Inhalt eines Pakets

Ein Paket ist ein Ordner. Er lässt sich kopieren, packen und auf einem anderen Rechner wieder auspacken.

| Datei | Inhalt |
|---|---|
| `Blatt-X-01-Index-A.pdf` | Je gewähltes Blatt eine Datei mit Nummer und Index |
| `Raeume.csv`, `Mengen.csv`, `Oeffnungen.csv` | Mengen aus demselben Projektstand |
| `Kosten.csv` | Gewählter Kostenstand mit den Preisen seines Tages |
| `Uebersicht.txt` | Zweck, Blätter, Kosten, Freigaben, entfallene Fächer und Hinweise zum Lesen ohne PLAN |
| `Aenderungen.txt`, `Planbuch-Manifest.json` | Änderungsbericht und Verzeichnis der Planbuch-Ausgabe |
| `Projekt.kionov.json` | Projektkopie zum Öffnen in PLAN |
| `Inter-Lizenz.txt` | Lizenz der Schrift in den PDF-Dateien |
| `Manifest.json` | Verzeichnis des Pakets |

Das Verzeichnis nennt Zweck, Projektkennung, Nummer und Prüfsumme der Planbuch-Ausgabe, je Blatt Nummer, Index, Maßstab, Format, Prüfer und Datum, den Kostenstand, die Freigaben mit Person und Datum, entfallene Fächer mit Begründung und jede Datei mit Umfang und SHA-256.

Die Projektkopie enthält die letzte Planausgabe und nur den gewählten Kostenstand. Gespräche mit dem KI-Agenten, Budget, andere Kostenstände und das Register bleiben im Ursprungsprojekt.

## Wann ein Stand einheitlich ist

Verglichen wird das heutige Projekt mit der letzten Ausgabe des Planbuchs:

- Jedes Blatt hat denselben Index und denselben Inhalt.
- Kein Bauteil ist neu, geändert oder entfernt.
- Die Listen für Räume, Mengen und Öffnungen sind gleich.
- Der Kostenstand hat je Bauteil dieselben Leistungen und Mengen wie das Modell. Ein neuer Einzelpreis allein stört nicht.
- Der gewählte Ordner gehört zu genau dieser Ausgabe und ist unverändert.

Vor dem Schreiben zeichnet PLAN das Planbuch aus dem festgehaltenen Stand noch einmal. Erst wenn daraus Byte für Byte dieselbe Datei entsteht, gelten auch die einzelnen Blätter als dieser Stand. Der fertige Ordner wird zurückgelesen und geprüft. Danach kommt der Eintrag in das Register, als ein Schritt für Strg+Z.

## Prüfung auf einem anderen Rechner

„Paket öffnen und prüfen …“ braucht nur den Ordner. PLAN meldet:

| Befund | Ergebnis |
|---|---|
| Datei fehlt oder hat einen anderen Inhalt | Fehler mit Dateiname |
| Index, Ausgabe, Kostenstand oder ein entfallenes Fach passt nicht zur Projektkopie | Fehler |
| Datei liegt im Ordner, steht aber nicht im Verzeichnis | Hinweis |
| Verzeichnis fehlt, ist beschädigt oder stammt aus einer anderen Fassung | Meldung, keine weitere Prüfung |

Stimmt alles, lässt sich die Projektkopie als Import öffnen. Das Paket bleibt dabei unverändert. Bei einem Fehler gibt es diesen Weg nicht.

Dateinamen im Verzeichnis dürfen nur aus Buchstaben, Ziffern, Punkt und Strichen bestehen. Namen mit Ordner oder Laufwerk werden abgelehnt.

## Abnahme

| Prüfung | Erwartet |
|---|---|
| Index von A-01 weicht von der Ausgabe ab | Keine Ausgabe, Meldung nennt Blatt und Weg, Zielordner bleibt leer |
| Wand nach der Ausgabe geändert | Bauteile, Mengen und Kosten gemeldet |
| Ordner von Ausgabe 01, im Projekt gilt Ausgabe 02 | Abgelehnt |
| `Planbuch.pdf` fehlt oder ein Bit ist anders | Abgelehnt mit Dateiname |
| Kostenstand oder Blatt fehlt | Abgelehnt mit Ort |
| Paket in leeren Ordner kopiert, Ursprungsprojekt und Planbuch-Ordner entfernt | Ohne Fehler geprüft, Projektkopie öffnet sich mit gleicher Zeichnung |
| Ein Bit in `Kosten.csv` geändert, ein Byte an ein Blatt angehängt, `Mengen.csv` gelöscht | Je genau ein Fehler |
| Index oder Ausgabe im Verzeichnis geändert | Widerspruch zur Projektkopie |
| Entfallenes Fach aus dem Verzeichnis entfernt | Widerspruch zur Projektkopie |
| Prüfername im Verzeichnis geändert | Nur an der Prüfsumme des Verzeichnisses erkennbar |
| Fünf unzulässige Dateinamen im Verzeichnis | Abgelehnt, nichts gelesen |
| Leerer Ordner, Ordner einer Planbuch-Ausgabe | Eigene Meldung |

Die Tests stehen in `src/uebergabe/tests.rs`. Der zweite Rechner ist dort ein leerer Ordner, in den nur die Dateien des Pakets kopiert sind.

## Grenzen

- **Prüfsumme des Verzeichnisses.** Wer Dateien und Verzeichnis zusammen ändert, kann ein in sich stimmiges Paket erzeugen. Deshalb zeigt PLAN die SHA-256 von `Manifest.json`. Sie steht auch im Register des Absenders und ist mit ihm zu vergleichen. Eine Signatur ist das nicht.
- **Originalaufnahmen.** Fotos, Scans und andere Medien liegen nicht bei.
- **Ordner statt Archivdatei.** PLAN schreibt und liest einen Ordner. Ein ZIP-Archiv vorher auspacken.
- **Größe.** Höchstens 96 MiB je Datei und 64 MiB für die Projektkopie.
- **Verweise.** Verweise auf andere Blätter bleiben in den Einzelblättern lesbar, führen dort aber nirgendwohin.
