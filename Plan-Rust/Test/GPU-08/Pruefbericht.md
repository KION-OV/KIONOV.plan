# Große KPLAN-Dateien im echten Fenster

**Ergebnis für GPU-08** · Im optimierten Entwicklungsstand von 0.9.7 erreicht die erste Drehung für beide Modelle die vereinbarten Zeitziele. Die vollständige Bearbeitung wird deutlich später verfügbar, beim halben Millionenmodell nach rund zehn Sekunden. Diese Wartezeit bleibt ein Thema für die nächsten Optimierungen.

## Messung

Windows, integrierte AMD Radeon 780M, Vulkan 26.11.2, 1920 × 1200 physische Pixel. Prüfprogramm `Einstieg-2.exe` aus dem lokalen Messordner. SHA-256 `5E811C91C89204B733854930E27658A4C6F3574A3C3E81E01609C9EDFCEE0D06`. Die beiden Projekte sind die im [Speichertest](../KER-09/Pruefbericht.md) erstellten SQLite-Dateien aus Version 0.9.6.

| Projekt und Vorbereitung | Erstes Bild | Erste Drehung | Projekt geprüft | Modell übernommen | Detailansicht und Cache bereit |
|---|---:|---:|---:|---:|---:|
| 107.904 · ohne Vorschau | 968 ms | 972 ms | 2.812 ms | 2.923 ms | 4.214 ms |
| 107.904 · vorbereitet 1 | 124 ms | 133 ms | 2.018 ms | 2.054 ms | 3.191 ms |
| 107.904 · vorbereitet 2 | 122 ms | 140 ms | 1.941 ms | 1.967 ms | 3.096 ms |
| 107.904 · vorbereitet 3 | 86 ms | 104 ms | 1.939 ms | 1.962 ms | 3.013 ms |
| 500.000 · ohne Vorschau | 1.299 ms | 1.315 ms | 9.621 ms | 9.717 ms | 14.519 ms |
| 500.000 · vorbereitet 1 | 390 ms | 395 ms | 9.417 ms | 9.480 ms | 14.959 ms |
| 500.000 · vorbereitet 2 | 381 ms | 387 ms | 10.286 ms | 10.467 ms | 16.436 ms |
| 500.000 · vorbereitet 3 | 363 ms | 368 ms | 11.364 ms | 11.440 ms | 16.599 ms |

Die Uhr startet beim Öffnungsauftrag in einem laufenden Fenster. Der erste Durchgang hat keine zuvor gespeicherte Ansicht. Ein leerer Dateicache des Betriebssystems wurde nicht erzwungen. Danach wird das Modell geschlossen und dreimal erneut geöffnet. Jede Wiederholung prüft die zuvor gespeicherte Blickrichtung. Das Abnahmekriterium bezieht sich auf die erste durch die Anwendung ausgelöste und auf der GPU gezeichnete Drehung. Die Frist beträgt zwei Sekunden ohne vorbereitete Ansicht und 500 ms mit vorbereiteter Ansicht. Ein Programmstart, eine physische Mausbewegung und die Ausgabe am Bildschirm sind andere Messgrößen.

Die Projektgrößen betragen 35.532.800 und 166.989.824 Byte. Die beiden komprimierten Darstellungen benötigen 2.014.000 und 9.253.985 Byte. Die kleine separate Kameradatei lässt sich unabhängig aktualisieren. Änderungen des Modells werden erst nach dem Speichern als neuer Darstellungsstand abgelegt.

## Gegenprobe und Nachweise

Die unabhängige Prüfung liest die Anzahl der Objekte und die letzte Revision direkt aus der SQLite-Datei. Sie entpackt die gespeicherte Geometrie, kontrolliert die SHA-256-Summen von Szene und Kamera, prüft die Puffergrenzen und dekodiert die aufgenommenen PNG-Dateien. Die Ansicht muss sich nach der Kameraänderung sichtbar unterscheiden. Eine automatisierte Pixelprüfung kann die fachliche Sichtprüfung der Modellinhalte nur ergänzen.

- Büropark mit 107.904 Objekten (`0.9.7-XXL-02/Gegenprobe.json`, lokal) · Vorschau (`0.9.7-XXL-02/01-Vorschau.png`, lokal) · geladenes Modell (`0.9.7-XXL-02/01-Modell.png`, lokal)
- Komplexmodell mit 500.000 Objekten (`0.9.7-Komplex/Gegenprobe.json`, lokal) · Vorschau (`0.9.7-Komplex/01-Vorschau.png`, lokal) · geladenes Modell (`0.9.7-Komplex/01-Modell.png`, lokal)
- [Ablauf in der Anwendung](Einstieg.md) · [Prüfprogramm](Pruefen.cjs)

Der erste Versuch wurde wegen der Windows-Skalierung mit einer falschen Fenstergröße verworfen. Die Prüfung wartet nun die tatsächliche Skalierung des ersten Fensters ab und korrigiert die Größe vor dem Messbeginn. Die zweite Büroparkmessung im Ordner `0.9.7-XXL-01` war eine technische Vorprobe mit einem unoptimierten Anwendungsteil und ist getrennt dokumentiert.

## Wiederholung nach der Umstellung auf Geometrieinstanzen

Unter 0.9.8 mit **Netze-2** war der Büropark mit 107.904 Objekten (`0.9.8-XXL/Gegenprobe.json`, lokal) beim ersten Aufruf nach 234 ms drehbar. Mit vorbereitetem Ansichtsstand dauerte das 105, 109 und 117 ms. Die neue Datei im Format KPLVIEW3 enthält hier 2.014.003 Byte. Für die Orientierung reicht die Gebäudehülle. Die wiederkehrenden Türen und Fenster erscheinen erst im nachgeladenen Modell. Im ersten Durchlauf war es nach 1,60 Sekunden bearbeitbar, die vollständige Darstellung nach 2,76 Sekunden verfügbar. Die [Instanzmessung](../GPU-02/Pruefbericht.md) bezieht sich auf diesen detaillierten Zustand.

## Wiederholen

Im Quellprojekt mit einer lokal gebauten Anwendung die Optionen `--start-xxl` und `--start-komplex` nacheinander ausführen. Für jeden Lauf legt die Anwendung einen neuen Unterordner in `Test/GPU-08` an. Der folgende Aufruf prüft die oben dokumentierten Stände. Bei einem neuen Durchgang die beiden Ordnernamen anpassen.

```powershell
node --no-warnings Test/GPU-08/Pruefen.cjs 0.9.7-XXL-02 0.9.7-Komplex
```

Die Stichprobe umfasst je ein Projekt, ein Gerät, eine erste Öffnung und drei Wiederholungen. Daraus folgt keine Leistungszusage für andere Rechner, für Linux, für leistungsschwache Treiber oder für Modelle mit anderer Geometrie. Eingabe- und Anzeigelatenzen einer physischen Maus sowie Wechsel zwischen frei definierten Ansichten bleiben gesondert zu prüfen.
