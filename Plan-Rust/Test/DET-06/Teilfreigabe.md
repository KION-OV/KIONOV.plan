# DET-06 · Teilfreigabe von Detailserien

Stand 29. Dezember 2026

**Prüfstand:** Programm, Tests und Prüfbilder sind geschrieben. Der Übersetzungslauf endete ohne Fehler. Ob er die Tests einschließt, ist noch zu bestätigen. Kein Test ist gelaufen, kein Prüfbild aufgenommen. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und entstanden vor dem Code.

## Gruppen

| Gruppe | Inhalt | Hängt an |
|---|---|---|
| Lage | Einrückung, Rahmentiefe, Fuge, Glas | – |
| Dämmanschluss | Überdämmung, Dämmung der Fuge, Vorwandmontage | Lage |
| Abdichtung | Bänder, luftdichte Ebene und übrige Angaben aus DET-03 | Lage, Dämmanschluss |
| Fensterbank | Überstand, Neigung | – |

Eine Entscheidung gilt für alle markierten Fenster, die Werte bleiben je Fenster.

## Bedienung

1. Unter „Fensterdetails“ eine Serie vorschlagen und die Prüfung öffnen.
2. Je Gruppe „Übernehmen“ oder „Zurückweisen“ wählen. „Im Bauteil ändern“ öffnet das Detail oder „Anschluss ausarbeiten“.
3. Zur Übernahme gehören die Quelle der Prüfung und der Name der prüfenden Person.
4. Hängt eine gewählte Gruppe an einer zurückgewiesenen oder offenen, nennt die App den Grund und bietet eine passende Auswahl an.
5. „Auswahl übernehmen“ ist ein Schritt im Verlauf. Strg+Z nimmt ihn als Ganzes zurück.

Eine Korrektur nach der Entscheidung öffnet die Gruppe und alle abhängigen wieder. Offene Gruppen bleiben nach der Übernahme als Vorschlag liegen. Zurückgewiesene Werte stehen mit Grund im Verlauf des Details.

Der KI-Agent bereitet Gruppen über den Fachauftrag „Detailserie für Fenster“ mit derselben Operation vor. Freigeben kann er nicht.

## Maße und Texte im Detail versetzen

Der offene Punkt aus dem [Bericht zu PLN-07](../PLN-07/Beschriftung.md) ist umgesetzt. In „Anschluss ausarbeiten“ lassen sich Maßzahlen, Seitennamen und Textspalten ziehen, in allen sechs Maßstäben. Ein Rechtsklick ordnet sie wieder automatisch an. Die Lage gilt für Fenster, Schnitt und Maßstab und erscheint auch auf dem Planblatt. Maßtafel und Nummern stehen fest. Blätter ohne versetzten Text sollen unverändert bleiben.

## Tests

| Datei | Prüft |
|---|---|
| `src/anschlussdetail/teilfreigabe/tests.rs` | Abnahmefall, Abhängigkeiten, Pflichtangaben, Serie mit zwölf Fenstern, KI-Agent |
| `src/anschlussdetail/teilfreigabe/bedientest.rs` | Abnahme mit Maus und Tastatur |
| `src/anschlussdetail/beschriftungstest.rs` | Weg auf dem Blatt, Kennungen in vier Sprachen, Ziehen und Rechtsklick |

Fünf Prüfbilder sind in `src/fensterprobe/serienbild.rs` vorbereitet.

## Grenzen

- Vorschläge zu den Angaben und Entscheidungen je Gruppe gehören zur Sitzung. Sie werden nicht mit dem Projekt gespeichert.
- Die Befestigung aus DET-04 gehört zu keiner Gruppe.
- Kommt die Rahmentiefe aus dem Fenstertyp, muss sie dort geändert werden.
- Entspricht ein vorgeschlagenes Maß dem Detail, weicht aber ein eingetragener Freiraum ab, gilt es als unverändert.
- Während der Prüfung einer Serie ruht das Versetzen der Texte. Sockel und Deckenrand haben dafür kein Fenster.
- Frühere Programmversionen lesen ein Projekt mit versetzten Detailtexten nicht. Ältere Projekte brauchen kein neues Feld.

## Offen

- Übersetzung der Tests bestätigen
- Gemeinsamer Lauf der Tests und Prüfbilder
- Prüfung am Ausdruck, Praxistest und Gegenlesen der neuen Texte in Italienisch, Englisch und Französisch
