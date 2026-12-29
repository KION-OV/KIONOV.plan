# PLN-11 · Revision am Blatt

**Stand 29. Dezember 2026:** Programm und Tests übersetzen. Kein Test dieses Pakets ist bisher gelaufen, die Prüfbilder sind noch nicht aufgenommen. Beides folgt im gemeinsamen Lauf des Blocks.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem Programmcode fest.

## Was neu ist

**Vergleich mit der letzten Ausgabe.** PLAN zeichnet jede Ansicht zweimal: mit dem ausgegebenen und mit dem heutigen Modell, beide mit heutigem Maßstab, Stift und Schriftfeld. Verglichen wird vor der Anordnung der Texte aus PLN-07. Übrig bleibt, was aus dem Modell kommt.

| Unterschied | Markierung |
|---|---|
| Linien und Flächen | Wolke mit 2 mm Rand und Dreieck mit neuem Index |
| Text, Maß, Wert in einer Tabelle | Rahmen mit 0,8 mm Rand |
| Neue Ansicht auf dem Blatt | Wolke um die ganze Ansicht |
| Entfallene Ansicht oder Listenzeile | keine Stelle auf dem Blatt, steht im Änderungsprotokoll |

**Index.** Er steigt nur, wenn sich das Modell oder der Inhalt geändert hat. Blattname, Format, Datum, Platz einer Ansicht, Maßstab und eine versetzte Beschriftung lassen ihn stehen. Im Protokoll heißt das „Nur die Darstellung ist geändert“. Von Hand lässt sich der Index weiterhin erhöhen.

**Plankopf.** Eine Tabelle zeigt die letzten vier Ausgaben des Blatts mit Index, Datum, Änderung und prüfender Person. Sie erscheint ab der ersten Ausgabe in der Sprache des Blatts. Ohne eigenen Kurztext nennt sie die geänderten Ansichten.

**Freigabe.** „Ausgabestand …“ zeigt zuerst je Blatt, was sich geändert hat. Dort stehen die Felder für Kurztext und Name. Der Name ist Pflicht und nie vorbelegt. Danach folgt die bisherige Prüfansicht mit der Ordnerwahl. Der Name steht im Plankopf, im Manifest und in `Aenderungen.txt`. Es bleibt ein Entwurf ohne Ausführungsfreigabe.

**KI-Agent.** Er liest, was sich seit der letzten Ausgabe geändert hat, und kann den Kurztext setzen. Dafür nutzt er dieselbe Fachoperation wie die Bedienung von Hand. Einen Auftrag zum Ausgeben oder Freigeben gibt es für ihn nicht.

**Frühere Fassungen.** Jede Ausgabe behält im Protokoll ihre Blätter, ihren Modellstand und ihre Markierungen. „Fassung öffnen“ zeigt sie nur zum Lesen. Beim Sichern als PDF vergleicht PLAN die Prüfsumme mit dem ausgegebenen Planbuch. Ausgaben aus früheren Programmversionen öffnet „Aus Paket öffnen …“ aus ihrem Ordner.

## Dateien

| Datei | Aufgabe |
|---|---|
| [`src/planbuch/vergleich.rs`](../../src/planbuch/vergleich.rs) | Vergleich zweier Zeichnungen, Wolken und Rahmen |
| [`src/planbuch/fassung.rs`](../../src/planbuch/fassung.rs) | Festgehaltene Fassungen, Freigabe, Öffnen |
| [`src/planbuch/revision.rs`](../../src/planbuch/revision.rs) | Index, Ausgabe, Manifest |
| [`src/planbuch/layout.rs`](../../src/planbuch/layout.rs) | Blatt mit Markierungen und Revisionstabelle |
| [`src/planbuch/editor.rs`](../../src/planbuch/editor.rs) | Vergleichsliste, Prüfung, frühere Fassung |

Eine zweite Ablage gibt es nicht. Die Fassungen nutzen das Ausgabeprotokoll und die Modellstände aus PLN-05.

## Abnahme

| Prüfung | Test |
|---|---|
| Laibung geändert, Lage und Größe nach Handrechnung, D-02 bleibt bei A | `geaenderte_laibung_ist_genau_auf_ihren_blaettern_markiert` |
| Verschobene Ansicht und neuer Blattname ohne Index | `verschobene_ansicht_und_neuer_name_sind_keine_modellaenderung` |
| Versetzte Beschriftung und neues Datum ohne Index | `versetzte_beschriftung_und_neues_datum_lassen_den_index_stehen` |
| Ausgegebene Fassung öffnet bitgleich, Speichern und Öffnen | `ausgegebene_fassung_oeffnet_unveraendert` |
| Projekt ohne Fassungen | `projekt_aus_frueherer_version_bleibt_lesbar` |
| Rücknahme in einem Schritt, Paket öffnen | `ausgabe_ist_ein_schritt_und_das_paket_laesst_sich_oeffnen` |
| Kurztext durch den Agenten wie von Hand | `agent_setzt_den_kurztext_ueber_denselben_weg` |
| Freigabe nur mit Personenname | `nur_eine_person_kann_freigeben` |
| Tabelle im Plankopf | `plankopf_zeigt_die_letzten_vier_ausgaben` |
| Verdeckte Linien, vertauschte Räume, Listenzeilen, wandernder Nullpunkt | `planbuch::vergleich::tests` |

Alle Tests stehen in [`revisionstest.rs`](../../src/planbuch/revisionstest.rs) und [`vergleich/tests.rs`](../../src/planbuch/vergleich/tests.rs).

## Prüfbilder

Vorbereitet in [`src/fensterprobe/revisionsbild.rs`](../../src/fensterprobe/revisionsbild.rs), noch nicht aufgenommen: Laibung, Grundriss, Abgleich, Freigabe, Plankopf, frühere Fassung.

## Für die fachliche Prüfung offen

- **Maßstab:** Ein anderer Maßstab gilt vorerst als reine Darstellung, der Index bleibt. Bei Details ändert sich mit dem Maßstab aber auch die gezeigte Tiefe (DET-05). Zu entscheiden ist, ob ein neuer Maßstab einen neuen Index verlangt.

## Grenzen

- Der Name der prüfenden Person ist eine Eingabe. PLAN weist übliche Bezeichnungen des KI-Agenten zurück, prüft aber keine Identität und ersetzt keine Unterschrift.
- Nach einer Ausgabe aus einer früheren Programmversion kennt PLAN nur Prüfsummen. Bei der nächsten Ausgabe ist die ganze Ansicht markiert, auch wenn sie nur verschoben wurde.
- Der Gebäudeschnitt passt seine Schraffur an die Gebäudegröße an. Ändert sich die Gesamtgröße, können dort mehr Stellen markiert sein als geändert.
- Reine Strichstärke und Schriftgröße zählen nicht als Änderung. Linien unter 0,02 mm Abweichung gelten als gleich.
- Bei mehr als 60 Bereichen in einer Ansicht fasst PLAN benachbarte zusammen.
- Alle Modellstände zusammen dürfen gepackt 32 MiB belegen. Darüber entfallen die ältesten Fassungen aus dem Projekt, mit Hinweis im Protokoll. Ihre Pakete bleiben.
- Zeichnet eine spätere Programmversion eine Fassung anders, verweigert PLAN das PDF aus dem Projekt und verweist auf den Paketordner.
- Frühere Programmversionen lesen Projekte mit den neuen Angaben nicht.
