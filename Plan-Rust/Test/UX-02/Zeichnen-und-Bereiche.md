# Zeichnen am Plan und feste Arbeitsbereiche

16. Dezember 2026 · Zweig `feature/ux-02-arbeitsflaeche` · [Gestaltung](Entwurf.md) · [Fensterprüfung 0.9.5](Pruefbericht.md)

## Zeichnen und ändern

- Nach dem ersten Punkt stehen Länge und Winkel am Zeiger, beim Raum Breite und Tiefe. Tab wechselt das Feld, Enter setzt den Punkt. Ein eingetragener Wert bleibt fest, der andere folgt der Maus.
- Maßzahlen am ausgewählten Bauteil lassen sich anklicken und ändern. Bei Wänden ist wählbar, welche Seite stehen bleibt. Vor der Übernahme steht dort, wie viele Wände mitwandern.
- Rechtsklick öffnet im Grundriss und in 3D ein Menü zum getroffenen Bauteil oder zur freien Fläche. Die Befehle verwenden dieselben Operationen wie Werkzeuge und Eigenschaften und lassen sich gemeinsam zurücknehmen.

Umsetzung in [masszahl.rs](../../src/masszahl.rs) und [kontext.rs](../../src/kontext.rs), Bedienprobe in [feldeingabe.rs](../../src/interaktion/feldeingabe.rs).

## Rahmen

Farben, Radien und Titelschrift folgen dem [KIONOV-App-Standard](../../../KIONOV-Design/Standard.md). Die hervorgehobene Hauptaktion ist dunkelblau, Petrol bleibt für Auswahl und Verweise. Die Statuszeile mit Projekt, Speicherstand und Datenquelle erscheint in jeder Ansicht. Das Menü „Modell“ ist in „Bauteil“, „Ändern“ und „Bibliothek“ aufgeteilt, in schmalen Fenstern zusammengefasst unter „Mehr“. Das Löschen eines Geschosses liegt im Menü „Geschosse“ und fragt weiterhin nach.

## Arbeitsbereiche

Projekt, Aufmaß, Grundstück, Umbau, Koordination, Analyse, Kosten und Baustelle liegen in der Fläche zwischen Navigation, Kopf- und Statuszeile. Dasselbe gilt für weitere umfangreiche Werkzeuge wie Planbuch, Raumbuch, Bauteiltypen, Leitungsnetze, Aufnahmen und Scans. Navigation, Suche und Speichern bleiben erreichbar. [bereich.rs](../../src/bereich.rs) schließt beim Wechsel zuerst den offenen Bereich. Offene Eingaben halten ihn fest, bis sie übernommen oder verworfen sind.

Rechts sind die Bauteilwerkzeuge in „Form ändern“ und „Nachweise“ gegliedert.

## Ergänzung vom 17. Dezember 2026

Nach [PR 1](https://github.com/KION-OV/plan/pull/1) auf `feature/ux-02-zeichnen-im-plan` geprüft. Der [Inspektor](../../src/inspektor/zeichnen.rs) nennt den nächsten Schritt und zeigt Maße zur aktuellen Mausposition oder zur Zahleneingabe. Beispiele und Einheiten stehen in der aufklappbaren Eingabehilfe.

- **Wände und Linien** lassen sich im Inspektor beenden oder zum Anfangspunkt schließen. Die Schlusskante ist ein eigener rückgängig zu machender Schritt. Für die Prüfung auf Überdeckung gilt dieselbe [Geometrieprüfung](../../src/verbinden.rs) wie für das Verbinden.
- **Türen und Fenster** lassen sich per Rechtsklick auf die Wand mittig einsetzen. Maßgeblich ist die Mitte der gesamten Wandachse. Die Breite stammt aus dem jeweiligen Werkzeug. Bei einer bestehenden Öffnung hält „Mittig ausrichten“ die Breite und bei Türen Band und Öffnungsseite fest. Eine belegte Mitte lässt das Modell unverändert.
- **Maßbezug** ist bei vier Wänden das Rechteck zwischen den Wandachsen. Die Bruttofläche einer Wand ergibt sich aus Achslänge mal Höhe. Für die Raumfläche im fertigen Grundriss gilt weiterhin die Raumermittlung.

### Bedienproben

Alle 15 gezielten Tests bestanden. Darunter sind 11 [Bedientests](../../src/interaktion/feldeingabe.rs), drei Maßprüfungen und ein Test der Messwerte im Inspektor. Im synthetischen Hanghaus wurde eine 90 cm breite Tür mittig in eine vier Meter lange Wand eingesetzt. Nach Wechsel ins nächste Geschoss und zurück sowie nach dem Speichern und Laden der `.kplan`-Datei stimmten Modell und Projektdaten überein. Das erneute Öffnen wurde auch nach dem Ändern einer Wandlänge von 6 auf 7,5 m geprüft.

### Regression für den Quellstand `c3b9eda`

| Prüfung | Ergebnis |
| --- | --- |
| `cargo test --workspace --locked --offline --release -- --test-threads=3 --quiet` | 1.247 bestanden, 0 Fehler, 68 ausgenommen. Davon 1.133 im Hauptprogramm, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern |
| Debug-Testprogramm von KIONOV.plan mit zwei Testthreads | 1.133 bestanden, 0 Fehler, 68 ausgenommen |
| `node Roadmap/Bauen.cjs` und `node Roadmap/Test.cjs --edge` | 246 Pakete, Abhängigkeiten, fünf Breiten, Filter und Direktlink geprüft |

Die ausgenommenen Tests umfassen unter anderem Sprach- und Kontotests mit externen Diensten. Die Ergebnisse belegen keine aktuelle Freigabe für diese Dienste.

### Windows-Fenster

Der Lauf mit `--fensterprobe=1440-100 --pruefab=197 --cpu` und den Varianten `1280-100`, `1024-100`, `720-100` und `720-150` lieferte jeweils das Einstiegsbild und 19 weitere Zustände. Stichproben der Bilder zeigten bei 1440 und 1024 Pixeln für 3,25 m Achslänge und 3 m Höhe die erwarteten 9,75 m². Bei 1280 Pixeln war „Mittig ausrichten“ im Türmenü sichtbar, bei 720 Pixeln waren beide Befehle im Wandmenü bei 100 und 150 % Skalierung erreichbar.

Der lokale Einstieg über `KIONOV-Raumentwurf.cmd --cpu` zeigte „Wohnhaus am Hang · Raumentwurf“ links mit EG und rechts mit 1. OG. Die Schnittlinie A–A überlagert dort noch eine Flächenangabe im Flur. Der Beispielauftrag blieb im Eingabefeld. Es wurden weder Mikrofon noch externe KI eingeschaltet.

## Prüfung vom 16. Dezember 2026

| Prüfung | Ergebnis |
| --- | --- |
| [Zeichenfelder, Maßzahlen, Rechtsklick](../../src/interaktion/feldeingabe.rs) | 7 Bedientests bestanden |
| [Wechsel der Bereiche](../../src/bereich/probe.rs) in vier Fenstergrößen, Schutz offener Eingaben, Esc und Befehlssuche | 3 Bedientests bestanden |
| Gesamtlauf `cargo test --workspace --release` | 1242 Tests bestanden, kein Fehler, 68 übersprungen. Das Hauptprogramm lief siebenmal hintereinander fehlerfrei |
| [Fensterprobe](../../src/fensterprobe/bedienbild.rs) im echten Windows-Fenster mit 1440, 1280, 1024 und 720 Pixeln Breite | Je 19 Zustände aufgenommen. Kontrolliert wurden die Arbeitsbereiche bei 1440 und 720 Pixeln sowie eine Auswahl bei 1280 und 1024 Pixeln |

Die Bilder erzeugt `--fensterprobe=1440 --pruefab=197`. Sie liegen lokal unter `Test/Fenster` und werden nicht eingecheckt. Dabei gefundene Fehler sind behoben. Die Fußzeile war im Planbuch abgeschnitten, ein unverändertes Planbuch hielt den Wechsel auf, und bei 720 Pixeln lagen Hauptaktionen außerhalb des Fensters. Ein Schranktest wartete unter Last zu kurz auf den im Hintergrund berechneten Zuschnitt. Er wartet nun auf dessen Ende.

## Offen

- Umformen, Profileditor, Fensterfamilien, Gründung, Bauteilserie, Versatz und einige weitere Fachwerkzeuge öffnen noch als Dialog.
- Bei 720 Pixeln scrollen die Kostentabelle und die Fußzeile im Umbau seitlich. Lange Erläuterungen auf der Startseite und einzelne Legenden sind gekürzt.
- Das Rechtsklickmenü verdeckt in schmalen Fenstern einen Teil des gewählten Bauteils.
- Die Rückmeldung aus der täglichen Arbeit, Linux, Grat, weitere Systemskalierungen und der native GPU-Pfad bleiben für diese Änderung offen.
