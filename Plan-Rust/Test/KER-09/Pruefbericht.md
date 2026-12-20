# Große KPLAN-Projekte und getrennte Aufnahmen

13. Dezember 2026 · lokaler Windows-Prüfstand · [Übung mit Aufnahmen](Aufnahmen.md) · [Dateiformat der Sicherung](../../Mobil/Format.md) · [KPLAN-Implementierung](../../src/modellkern/speicher.rs)

## Speichern während der Arbeit

Die Messung verwendet den optimierten Zwischenstand `Referenz-1` von 0.9.6 mit SHA-256 `BE031CAB0C6BA83154A1C912CCD879FAE68B4033CB79B3E7D007598623E13A4D`. Gleichzeitig liefen der grafische Dauertest und der Rust-Build auf demselben Rechner. Die Stichproben sind klein. Gemessen wurde die Zeit im Rust-Speicheraufruf. Ein Dateidialog, die Modellübernahme und die Anzeige des Ergebnisses gehören nicht zu dieser Messung.

| Wiederholbarer Versuch | Büropark XXL | Komplexmodell |
|---|---:|---:|
| Zeichnungsobjekte | 107.904 | 500.000 |
| Geschosse | 8 | 25 |
| Dateigröße ohne externe Medien, Bytes | 35.532.800 | 166.989.824 |
| Vor und zurück an Fenster | #13482 | #19994 |
| Versatz entlang der Wand | 125 mm | 125 mm |
| Öffnen mit vollständiger Prüfung | 1.706,87 ms | 7.929,74 ms |
| Sitzungsbasiertes Speichern, einzelne Änderung | 8 Läufe | 2 Läufe |
| Schnellster und langsamster Aufruf | 169,53 bis 286,28 ms | 1.043,80 bis 1.102,40 ms |
| Median | 200,24 ms | 1.073,10 ms |
| Ohne Sitzung, 2 Aufrufe im Median | 4.111,96 ms | nicht erhoben |
| Nochmals ohne Änderung sichern | 8,57 ms | 11,67 ms |
| Erneutes Öffnen mit Rückvergleich | 1.694,97 ms | 10.741,92 ms |
| Unabhängig kontrollierte Revisionen | 11 | 3 |

XXL-Messreihe (`Speicher-0.9.6/Vergleich.json`, lokal) · XXL-Gegenprobe (`Speicher-0.9.6-Gegenprobe.json`, lokal) · Komplexmodell (`Komplex-0.9.6/Vergleich.json`, lokal) · Gegenprobe mit beiden Fotos (`Komplex-0.9.6-Gegenprobe.json`, lokal)

**Was der Test belegt.** In der geprüften Sitzung wurde pro Fensterverschiebung genau eine Geometriezeile codiert, geschrieben und aus SQLite zurückgelesen. Ohne Sitzung wurden beim Vergleich mit dem ursprünglichen Stand und bei der Rückprüfung 215.808 Zeilen gelesen. In beiden Fällen blieben dieselben beiden Inhaltsprüfwerte erhalten. Die letzte Revision entspricht der ersten. Der unveränderte Speicheraufruf erzeugte keine Revision. Die eigene Gegenprobe in [Speicher.cjs](Speicher.cjs) liest SQLite mit Node im Nur-Lese-Modus, durchläuft alle Objekte in Schlüsselreihenfolge und berechnet Inhaltswert, Revisionskette, Öffnungsmaße und Medienprüfsummen unabhängig vom Rust-Code.

**Was weiterhin Zeit kostet.** Die Revisionskette bindet den gesamten Inhalt einschließlich seiner Reihenfolge. Die Prüfsumme über den kompletten Stand und die fachliche Gültigkeitsprüfung bleiben vom Umfang des Modells abhängig. Neue Objekte, geänderte Typen, Projektkopien und Änderungen am Projektkopf nehmen den vollständigen internen Aufbau. Beim Lesen prüft die Anwendung das gesamte Modell. Die Zielzeit von 500 ms bis zu einem bedienbaren vorbereiteten Stand bleibt offen. Ein Anzeigecache muss revisionsgebunden arbeiten.

## Schutz vor widersprüchlichen Ständen

Eine geöffnete Sitzung hält den geprüften Basisstand und eine SQLite-Verbindung. Erst mit der Schreibsperre prüft sie Pfad, Dateikennzeichen, Datenbankgeneration und Revision. Bei Änderungen außerhalb der Anwendung wird der Inhalt neu geprüft. Eine abweichende Revision blockiert die Übernahme. Geänderte Wände lösen die Neuberechnung der lokalen Parameter aller zugehörigen Öffnungen aus. Wird der Schreibvorgang unterbrochen, behält die Datenbank die letzte vollständig abgeschlossene Revision. Die Revisionsprüfwerte sind keine digitale Signatur.

## Aufnahmen vor der Ausgabe prüfen

Die [Übung](Aufnahmen.md) lässt sich mit dem Prüfpaket wiederholen. Die größere Entwicklungsprobe (`0.9.6-02/Ergebnis.json`, lokal) übernimmt zusätzlich eine 72.900.214 Byte große PLY-Datei. Der Rückvergleich (`0.9.6-02-Gegenprobe.json`, lokal) liest die SQLite-Datei und prüft die Inhalte und Medienkopien separat. Die beiden Bilder und die Scanpunkte liegen im Datenordner. Die KPLAN-Datei enthält Verweise und Prüfsummen.

Die Vorschau darf bei fehlenden Belegen geöffnet bleiben. Vor dem Schreiben von Messbericht, Ausgabepaket und Planbuch sowie vor dem Übernehmen des Planstands liest die Anwendung die Originaldateien im Hintergrund neu. Selbst bei gleicher Länge und gleichem Zeitstempel erkennt sie geänderte Bytes. Wird die Prüfung abgebrochen oder die Vorschau geändert, bleibt der letzte Stand erhalten. Diese Prüfung bewertet die Integrität der Datei. Ob die Aufnahme das richtige Fenster zeigt und wie zuverlässig das Maß ist, entscheidet die fachliche Prüfung.

## Wiederholen

1. Im Ordner Plan-Rust `KIONOV-plan-0.9.6.exe --speicher-test` für das XXL-Projekt oder `--speicher-komplex` für den 25-geschossigen Büropark starten. Die internen Prüffunktionen benötigen den Entwicklungsordner und synthetische Quellen. Die Anwendung erzeugt ein neues Unterverzeichnis unter `Test/KER-09`.
2. Im selben Entwicklungsordner `node Test/KER-09/Speicher.cjs Speicher-0.9.6` beziehungsweise `node Test/KER-09/Speicher.cjs Komplex-0.9.6` ausführen. Für einen wiederholten Versuch den neuen Ordnernamen einschließlich des angehängten Zählers verwenden.
3. Der vollständige Softwaretest umfasst außerdem eine ungültige Achse, Konflikte zwischen zwei Sitzungen, geänderte Positionen in der Zeichenreihenfolge und einen Objektaustausch bei unveränderter Objektzahl.
