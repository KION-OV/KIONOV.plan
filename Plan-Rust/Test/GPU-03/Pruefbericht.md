# Große 3D-Modelle auf der Radeon 780M

13. Dezember 2026 · Windows, Vulkan und lokale synthetische Projekte · [GPU-Grundlage](../GPU-01/Pruefbericht.md) · [Prüfung der Raumfahrt](Entwurf.md)

## Messbedingungen

Die Anwendung steuert die Kamera im echten eframe-Fenster und speichert das Fensterbild einschließlich Leisten über den Renderpfad. Die Kamerazeit ist der Abstand zwischen Aufrufen im WGPU-Renderpass. Beim CPU-Vergleich wird die Übernahme eines neuen Rasterbilds gemessen. Bildschirmaufnahme, PNG-Codierung und Schreiben liegen außerhalb der Fahrzeit. Die Werte zeigen weder die reine Ausführungszeit der Grafikkarte noch die Zeit vom Mausklick bis zur sichtbaren Reaktion am Monitor.

Die Referenzgröße beträgt 1920 × 1200 Gerätepixel für das vollständige App-Fenster. Der tatsächlich gezeichnete Modellbereich ist im Messprotokoll in Pixelkoordinaten enthalten. Das Prüfsystem ist ein genutzter Bürorechner unter wechselnder Last. Die protokollierten Speicherdaten und die CPU-Gesamtauslastung erlauben keine eindeutige Zuordnung einzelner Ausreißer.

## Zweistündige Dauerlast

Alle 120 Abschnitte (`Dauer/Messung.json`, lokal) · Leistung und Arbeitsspeicher (`Dauer-Last.json`, lokal) · Nach Bewegungsart (`Dauer-Auswertung.json`, lokal) · Lokale Betriebswerte (`Dauer/Rechner.csv`, lokal)

Der optimierte Messstand `0.9.5 · Referenz-3` verwendet dieselbe Zeichnung mit 107.904 Objekten in acht Geschossen während der ganzen Fahrt. Er wechselt jede Minute zwischen Drehung und Annäherung. Parallel erkennt ein eigener Rust-Thread in einem unabhängigen Grundriss fortlaufend Räume. Die Fensteraufnahme zeichnet nur die Anwendung auf. Das Rechnerprotokoll beginnt später und enthält nur die Gesamtlast, freie Ressourcen und Werte des laufenden CAD-Prozesses.

In 7.201,25 s Kameraaktivität entstanden 414.708 GPU-Aufrufe und 8.489 Raumläufe. Bei der Fahrt gab es keine erneute Übertragung der Geometrie. Die erste vereinfachte 3D-Ansicht des Testfalls erschien nach 490,18 ms ab Beginn der Modellerzeugung, die vollständige nach 1.640,52 ms.

| Kennzahl | Ergebnis |
|---|---:|
| Mittlere Bildfolge über die gesamte Fahrt | 57,59 je Sekunde |
| Median der 120 einzelnen Minutenraten | 59,89 je Sekunde |
| Schwächste Minute nach Bildfolge | 22,68 je Sekunde |
| Minuten mit p95 der Bildabstände bis 20 ms | 76 von 120 |
| Median der 120 p95-Werte | 18,88 ms |
| Größter p95-Wert einer Minute | 131,78 ms |
| Arbeitsspeicher der Anwendung in 198 Stichproben | 501 bis 541 MiB |
| Stichproben mit mindestens 95 % CPU-Gesamtauslastung | 94 von 198 |

**Die 20-ms-Vorgabe wurde unter dieser Last wiederholt verfehlt.** Das schnellste Fenster erreichte 17,36 ms als 95. Perzentil. Ein globales Perzentil aller 414.708 Aufrufe lässt sich aus den gespeicherten Minutenwerten nicht rekonstruieren. Die zeitweilige Speicherauslastung des ganzen Rechners war hoch. Das Minimum des freien physischen Speichers lag bei 386 MiB.

## Referenzfahrten und Modellaufbau

Vergleich mit der CPU (`Referenz/Messung.json`, lokal) · Parallel berechnete Räume (`Probelauf/Messung.json`, lokal) · 500.000 Objekte auf 25 Geschossen (`Komplex/Messung.json`, lokal) · Auswertung (`Auswertung.json`, lokal)

Der optimierte Stand **0.9.5 · Referenz-4** entspricht der lokal startbaren Anwendung (`../../KIONOV-plan-0.9.5.exe`, lokal). Jede Vergleichsfahrt läuft acht Sekunden, die Kurzprobe mit paralleler Raumberechnung fünf. Beim Zoom des Komplexmodells endete die Annäherung an der Fassade. Eine gezielte Fahrt bis ins Zimmer braucht eine gesonderte Prüfung.

| Modell und Ansicht | Pfad | Bilder/s im Mittel | Median aus Bildabständen in Bildern/s | p95 in ms | Geometrie erneut übertragen |
|---|---|---:|---:|---:|---:|
| Haus am Hof · Übersicht | WGPU | 60,30 | 59,98 | 16,89 | 0 |
| Haus am Hof · Übersicht | CPU | 59,77 | 60,01 | 17,45 | 0 |
| Haus am Hof · Annäherung | WGPU | 60,32 | 59,98 | 16,85 | 0 |
| Haus am Hof · Annäherung | CPU | 39,08 | 30,93 | 33,98 | 0 |
| Büropark XXL · Übersicht | WGPU | 60,37 | 59,95 | 16,95 | 0 |
| Büropark XXL · Übersicht | CPU | 31,12 | 30,06 | 34,19 | 0 |
| Büropark XXL · Annäherung | WGPU | 60,37 | 59,96 | 17,12 | 0 |
| Büropark XXL · Annäherung | CPU | 29,70 | 30,02 | 49,83 | 0 |
| Büropark XXL · Übersicht mit Rechenlast | WGPU | 60,46 | 59,95 | 17,52 | 0 |
| Büropark XXL · Annäherung mit Rechenlast | WGPU | 60,48 | 59,98 | 17,97 | 0 |
| Komplexmodell · Übersicht | WGPU | 60,32 | 60,04 | 18,48 | 0 |
| Komplexmodell · Annäherung | WGPU | 60,25 | 59,90 | 18,11 | 0 |

Das Komplexmodell zeigte nach 1.071,35 ms die erste bedienbare Geometrie, nach 4.673,22 ms den vollständigen Stand. Zum Ende der Annäherung gelangten 10.737 von 3.721.475 Körperinstanzen dieser Detaillierungsstufe in 133 Zeichenaufrufen zur Ausgabe. Instanzen beschreiben Teilkörper und dürfen nicht mit der Anzahl von BIM-Objekten gleichgesetzt werden. Der Büropark mit 107.904 Objekten brauchte in der separaten Kurzprobe mit paralleler Raumberechnung 299,01 ms bis zur bedienbaren und 742,18 ms bis zur vollständigen Ansicht.

Übersicht des Komplexmodells (`Komplex/Komplex-GPU-Gesamt-Ruhe.png`, lokal) · Fassadenansicht (`Komplex/Komplex-GPU-Zoom-Bewegung.png`, lokal) · XXL auf der GPU (`Referenz/XXL-GPU-Gesamt-Ruhe.png`, lokal) · XXL auf der CPU (`Referenz/XXL-CPU-Gesamt-Ruhe.png`, lokal)

Die erste bedienbare 3D-Geometrie enthält bei großen Modellen eine schnelle Darstellung der Wände, Öffnungen und Platten. Konstruktive Anschlüsse und Beschläge werden im Hintergrund berechnet. Der erste Aufbau beginnt mit dem Modellwechsel einschließlich Erzeugung des synthetischen Modells im Arbeitsspeicher. Davon zu unterscheiden sind der Programmstart, das Öffnen einer [großen KPLAN-Datei](../KER-09/Pruefbericht.md) und die reine Navigation nach dem Aufbau.

## Sichtbarkeit

Die [räumliche Unterteilung](../../src/raum/gpu/sicht.rs) sortiert Körper nach dreidimensionaler Lage. Für die Sichtprüfung zählt die gesamte Ausdehnung eines Blocks. An Bildrändern bleibt ein Sicherheitsspielraum. Nur vollständig von einer geschlossenen rechteckigen Platte verdeckte Bereiche entfallen. Bei einer schiefen Platte oder einer Treppenöffnung wird diese Abkürzung nicht verwendet. Drehen und Annähern verwenden dieselben Geometriepuffer. Unveränderte Grundrisse ruhender Geschosse werden zwischen den Modellständen geteilt. Das vollständige CPU-Bild steht weiterhin über die Auswahl in der 3D-Fläche zur Verfügung.

## Vom Gesamtmodell ins Zimmer

Zusätzliche Windows-Messung mit dem optimierten Entwicklungsstand 0.9.7 „Geschosse-1“ (SHA-256 `C3D12559A1EF50876718D2F971F8B647549DB31D83F8015759C08391EAA34168`). Beide Läufe bewegen die Kamera aus der Übersicht bis in einen Raum im obersten Geschoss bei geöffnetem Dach. Das echte Fenster misst 1920 × 1200 Pixel einschließlich Werkzeugleisten. Bei der Zielposition entsprechen 88,59 Pixel einem Meter. Die Fahrt beginnt am bereits aufgebauten Modell. Dateizeit, Mausklick bis Monitorbild und Rechnerleistung anderer Systeme sind damit nicht gemessen.

| Synthetisches Modell | Orbitalbewegung, Median | Bildintervall p95 | Annäherung, Median | Bildintervall p95 | Leuchte im Ziel | Lagefehler im Bild |
|---|---:|---:|---:|---:|---|---:|
| 107.904 Objekte (`Zimmer-XXL/Messung.json`, lokal) | 59,99/s | 17,35 ms | 59,98/s | 17,20 ms | #106201 im 7. OG (`Zimmer-XXL/XXL-GPU-Zoom-Bewegung.png`, lokal) | 0,51 px |
| 500.000 Objekte (`Zimmer-Komplex/Messung.json`, lokal) | 59,90/s | 18,49 ms | 60,06/s | 18,76 ms | #498108 im 24. OG (`Zimmer-Komplex/Komplex-GPU-Zoom-Bewegung.png`, lokal) | 0,50 px |

Der größere Fall hat 3.721.475 Zeicheninstanzen. Am Ziel werden noch 1.943 Instanzen berücksichtigt. Bei den vier Kamerafahrten wurde die unveränderte Geometrie kein zweites Mal auf die GPU übertragen. [Zimmer.cjs](Zimmer.cjs) liest Messreihen und PNGs unabhängig, projiziert die tatsächlichen Modellkoordinaten der Leuchte und vergleicht den erwarteten Ort mit dem farbigen Symbol. Die Gegenprobe (`Zimmer-Gegenprobe.json`, lokal) enthält beide Ergebnisse. Ein halber Pixel Abweichung am Schwerpunkt ist plausibel. Das ist eine Kontrolle der Darstellung, keine Vermessungsgenauigkeit.

[Grenzfälle für die Sichtbarkeit](../../src/raum/gpu/sicht.rs) prüfen zusätzlich einen nur teilweise sichtbaren Block am Bildrand, eine darunterliegende Ebene mit Treppenloch, geschlossene Platten und schräg liegende Körper. Die Bewegung in den Raum und die Prüfungen am Rand bilden die Abnahme für GPU-03. Selbst bei erfülltem Kurztest bleibt das unter Dauerlast überschrittene 20-ms-Ziel offen.

Die Aufrufe für diese zwei Fahrten sind `--gpu-raum-xxl` und `--gpu-raum-komplex`. Anschließend im Entwicklungsordner `node Test/GPU-03/Zimmer.cjs` ausführen.

## Speicherbudget für das Komplexmodell

23. Dezember 2026 · Alle Tests bestanden. **Gemessener Bedarf des Komplexmodells: 286,8 MiB** (300.679.488 Byte) bei einer Grenze von 320 MiB, vorher 443,6 MiB. Der Aufbau dauerte 1,4 s, während auf dem Rechner weitere Builds liefen. Die Tabellen unten nennen die Rechenwerte vor der Messung.

### Ursache

Das Komplexmodell mit 500.000 Objekten brauchte 443,6 MiB und lag damit über der Grenze von 320 MiB. Es fiel deshalb auf die CPU-Darstellung zurück. Davon entfielen 199,0 MiB auf 3,73 Millionen Körper, 217,8 MiB auf 14,3 Millionen Eckpunkte der Decken und Böden und 24,4 MiB auf Linien.

Zwei Dinge trieben den Wert hoch. Jedes Dreieck der Flächen führte seine drei Ecken einzeln mit, auch wenn Nachbarn dieselbe Ecke in derselben Farbe verwenden. Außerdem zählte die Prüfung jeden Teilkörper einer Tür oder eines Fensters voll, obwohl gleiche Bauteile beim Zeichnen längst ein gemeinsames Netz nutzen.

### Änderung

| Thema | Umsetzung |
|---|---|
| Flächen | [Gemeinsame Ecken mit Index](../../src/raum/gpu/flaechen.rs). Zusammengelegt werden nur Ecken mit bitgleicher Lage und Farbe. Ein Abschnitt umfasst höchstens 65.536 Ecken, dadurch genügen 2 Byte je Index. |
| Reihenfolge | Die Dreiecke bleiben in der bisherigen Reihenfolge. Bei gleicher Tiefe liegt weiter dieselbe Fläche oben. |
| Prüfung | [Der Bedarf](../../src/raum/gpu/mesh.rs) wird nach dem Zusammenfassen gleicher Bauteile und Ecken bestimmt. Eine untere Schranke weist aussichtslose Szenen vorher ab, der Aufbau bricht bei Überschreitung ab. |
| Grenze | 320 MiB für die ganze Szene bleiben unverändert, ebenso die Gerätegrenze je Puffer. |
| Ansichtsdatei | `.kview` erhält Schema 5 mit Ecken, Indizes und Abschnitten. Dateien der Schemata 2 bis 4 bleiben lesbar und werden beim Laden umgestellt. Inzwischen gilt [Schema 6](#laibungen-an-lufträumen-und-stirnbänder-der-holzbalkendecke). |
| Teilaktualisierung | Unverändert. Änderungen an Platten führen wie bisher zum vollständigen Aufbau. |

Kantenkörper, Farben, Auswahl, Maße und Fangpunkte verwenden weiter ihre bisherigen Daten. Der Messmodus schreibt zusätzlich `flaechen_ecken` und `flaechen_bytes`.

### Referenzfälle von Hand

Eine Ecke belegt 16 Byte, ein Index 2 Byte.

| Fall | Bisher | Jetzt |
|---|---:|---:|
| Geschlossener Randstreifen aus vier Rechtecken, 8 Dreiecke | 24 · 16 = 384 Byte | 8 · 16 + 24 · 2 = 176 Byte |
| Rechteckplatte ohne Bodenaufbau, 18 Dreiecke | 54 · 16 = 864 Byte | 36 · 16 + 54 · 2 = 684 Byte |
| Ungünstigster Fall ohne gemeinsame Ecke, je Dreieck | 48 Byte | 54 Byte |
| 30.000 getrennte Dreiecke, Grenzfall des Index | ein Aufruf | Abschnitte mit 65.535 und 24.465 Ecken |

Bei der Rechteckplatte hat jede Seite einen eigenen Lichtwert. Deshalb teilen sich nur die zwei Dreiecke eines Bandes ihre Ecken: 4 oben und 4 · 2 · 4 an den Seiten.

### Überschlag für das Komplexmodell

Dieser Überschlag ist keine Messung.

| Bestandteil | Bisher | Erwartet | Annahme |
|---|---:|---:|---|
| Körper | 199,0 MiB | etwa 149 MiB | 996.800 Teilkörper gleicher Öffnungen nach [GPU-02](../GPU-02/Pruefbericht.md) nutzen gemeinsame Netze |
| Flächen | 217,8 MiB | 100 bis 112 MiB | Bodenfelder mit einem Deckdreieck und drei Bändern je Umrisskante, übrige Flächen mit 1 bis 2 Ecken je Dreieck |
| Linien und Glas | etwa 27 MiB | etwa 27 MiB | unverändert |
| **Summe** | **443,6 MiB** | **276 bis 288 MiB** | Grenze 320 MiB |

Der Abstand zur Grenze beträgt danach rund 30 bis 45 MiB. Zusätzliche Bauteile im Referenzmodell können ihn aufbrauchen. Das erkennt der Test mit einem hochgerechneten Geschoss.

### Tests

Alle Tests bestanden im gemeinsamen Release-Lauf am 23. Dezember 2026, auch der separate Lasttest mit 500.000 Objekten.

| Test | Prüfung |
|---|---|
| `haus_treppe_und_wohnhaus_zeichnen_dieselben_dreiecke` | Lage, Farbe und Reihenfolge Bit für Bit gegen eine unabhängige Nachbildung der bisherigen Ausgabe |
| `randstreifen_teilt_seine_acht_ecken`, `rechteckplatte_von_hand_gerechnet` | Referenzfälle der Tabelle |
| `abschnitt_endet_vor_dem_letzten_index` | Übergang bei 65.536 Ecken, leere Liste, unvollständiges Dreieck |
| `farbe_und_kleinste_lageabweichung_trennen_ecken` | Keine Zusammenlegung bei anderer Farbe, Lichtfunktion oder kleinster Lageabweichung |
| `beschaedigte_abschnitte_werden_abgewiesen` | Lücken, falsche Indizes und ungültige Zahlen |
| `grenze_zaehlt_nach_dem_zusammenfassen` | Der errechnete Bedarf passt genau, ein Byte weniger führt auf die CPU |
| `komplex_passt_hochgerechnet_in_das_budget` | Ein Geschoss des Komplexmodells mal 25 |
| `komplex_500000_bleibt_auf_der_gpu` | Vollständiges Modell, Bedarf vorher und nachher, Aufbauzeit. Separater Lasttest |
| `kview_vier_wird_beim_laden_auf_gemeinsame_ecken_umgestellt` | Alte Datei ergibt dieselben Dreiecke und beim Speichern dieselbe neue Datei |

[Pruefen.cjs](../GPU-08/Pruefen.cjs) liest Schema 5 unabhängig und kontrolliert Indizes und Abschnitte. Auch dieser Lauf steht aus.

```powershell
cargo test --release --locked --offline raum::gpu
cargo test --release --locked --offline komplex_500000 -- --ignored --nocapture
```

### Offen

- Aufbauzeit des Komplexmodells auf einem unbelasteten Rechner. Das Zusammenlegen kostet beim Aufbau zusätzliche Rechenzeit und vorübergehend Arbeitsspeicher.
- Zeit bis zur vollständigen Ansicht und p95 der Bildzeit auf der Radeon 780M, am besten mit `--gpu-komplex` und dem Komplexabschnitt aus QA-05.
- Bildvergleich vor und nach der Änderung für Haus, Büropark und Wohnhaus.

## Laibungen an Lufträumen und Stirnbänder der Holzbalkendecke

23. Dezember 2026 · Alle Tests bestanden im gemeinsamen Release-Lauf am 23. Dezember 2026. Der erste Lauf mit dem ganzen Haus fand eine Lücke, die das kleine Prüfprogramm nicht zeigen konnte: An der Kante eines Luftraums fehlten die Seiten des Bodenaufbaus. Durch den 11 cm hohen Spalt war in der CPU-Ansicht der Hintergrund und in der GPU-Ansicht die Innenseite der Plattenkante zu sehen, in einer Blickrichtung 576 Bildpunkte. Belag, Estrich und Dämmung schließen die Kante jetzt in beiden Ansichten, auch an Rücksprüngen.

### Ursache und Änderung

Die GPU-Ansicht zeichnete nur den Außenrand und das Treppenloch einer Platte, beide in der Betonfarbe. An Lufträumen und Rücksprüngen (BIM-11) fehlten die senkrechten Flächen. Die Stirn einer Holzbalkendecke (BIM-04) erschien als graues Betonband.

| Thema | Umsetzung |
|---|---|
| Ränder | [Mesh::deck](../../src/raum/gpu/mesh.rs) zeichnet wie die [CPU-Ansicht](../../src/raum.rs) nacheinander Außenrand, Treppenloch, Lufträume und Rücksprünge. Ein Luftraum zeigt in die Öffnung, ein abgetrennter Plattenteil nach außen. |
| Schichten | Untersicht, Balkenlage und Beplankung erhalten je ein Band in ihrer Farbe, darüber folgt der Belagsrand. Bänder ohne Höhe entfallen. |
| Randlinien | Am aktiven Geschoss erhalten auch Lufträume ihre Randlinien. |
| Bedarf | Die Reservierung zählt die zusätzlichen Kanten und Bänder mit. Die Grenze von 320 MiB bleibt. |

### Gespeicherte Ansichten

Ältere `.kview`-Dateien gelten als veraltet. Die Revision des Projekts ändert sich durch das Programm nicht, und eine passende Datei wurde nach dem Öffnen bisher nicht neu geschrieben. Die fehlenden Flächen wären also bis zum nächsten Speichern geblieben.

- Neue Dateien tragen **Schema 6**. Der Aufbau entspricht Schema 5.
- Dateien der Schemata 2 bis 5 dienen noch einmal als gesperrte Vorschau. Nach dem Öffnen schreibt die App sie neu. Verworfen werden sie nicht, denn der Ersatz direkt aus der Projektdatei zeigt weniger Geschosse.
- Beim Speichern der Ansicht fehlten die Bereiche der Lufträume. Die Platte war dort in der Vorschau geschlossen. [Sie werden jetzt übergeben.](../../src/raum/einstieg.rs)

### Referenzfälle von Hand

Rechteckplatte 4 × 6 m ohne Bodenaufbau, Rohdecke von 3,00 bis 3,10 m, Belag bis 3,30 m.

| Fall | Rechnung | Ergebnis |
|---|---|---:|
| Luftraum 2 × 2 m, Dreiecke | 8 oben + 8 Kanten · 2 Bänder · 2 | 40 |
| Luftraum, Speicher | (8 + 16 · 4) · 16 + 120 · 2 Byte | 1.152 + 240 Byte |
| Laibung mit Normale +y, Beton [146, 166, 178] | Dunkelanteil 0,22 − 0,81 · 0,16 = 0,0904 | [137, 157, 169] |
| Außenkante mit Normale −y, Beton | Dunkelanteil 0,22 + 0,81 · 0,16 = 0,3496 | [111, 131, 144] |
| Holzbalkendecke, Dreiecke | 2 oben + 4 Kanten · 4 Bänder · 2 | 34 |
| Balkenlage an der Kante −y, Holz [196, 150, 96] | Dunkelanteil 0,3496 | [144, 121, 91] |
| Randfall ohne Untersicht | 34 − 4 · 2 Dreiecke | 26 |

### Tests

| Test | Prüfung |
|---|---|
| `luftraum_laibung_von_hand_gerechnet` | Referenzfall, umgekehrter Umlaufsinn, Randlinien am aktiven Geschoss |
| `stirnbaender_der_holzbalkendecke_von_hand_gerechnet` | Referenzfall und Decke ohne Untersicht |
| `abgetrennter_plattenteil_und_doppelte_ecke_am_rand` | Außenrand eines zweiten Plattenteils, Kante ohne Länge, leere Kontur |
| `luftraum_oeffnet_die_geschossplatte_im_3d_bild` | Seiten des Bodenaufbaus am Luftraum: Umfang 11 m mal Aufbauhöhe |
| `luftraum_und_holzbalkendecke_sehen_auf_cpu_und_gpu_gleich_aus` | Haus mit Luftraum und Holzbalkendecke. CPU-Zeichnung und GPU-Dreiecke laufen aus vier Blickrichtungen durch denselben Tiefenpuffer |
| `kview_vier_und_fuenf_sind_lesbar_und_gelten_als_veraltet` | Alte Dateien ergeben dieselben Dreiecke und werden zum Neuschreiben vorgemerkt |
| `gespeicherte_ansicht_enthaelt_den_luftraum` | Die gespeicherte Datei entspricht der Ansicht aus dem vollständigen Projekt |

### Ergebnis

- `cargo check --tests` für die ganze App: fehlerfrei.
- Prüfprogramm mit `Mesh::deck`, `Faces` und der CPU-Zeichnung `Canvas::deck`: Beide Referenzfälle, der Fall mit abgetrenntem Plattenteil und die bisherige Rechteckplatte bestanden.
- Bildvergleich im Prüfprogramm an einer Platte 4 × 6 m mit Luftraum 2 × 2 m und Holzbalkendecke, 960 × 640 Bildpunkte:

| Blickrichtung (Drehung, Neigung in rad) | Abweichende Bildpunkte jetzt | Ohne die neuen Flächen |
|---|---:|---:|
| −0,65 · 0,69 | 0 | 14.478 |
| 0,90 · 0,40 | 0 | 17.310 |
| 2,40 · 1,10 | 0 | 4.863 |
| 4,00 · 0,25 | 0 | 17.485 |

Der Vergleich prüft Flächen, Farben und Tiefenreihenfolge. Er ist keine Aufnahme von der Grafikkarte.

**Speicherbedarf des Komplexmodells:** Das Referenzmodell enthält weder Lufträume noch Holzbalkendecken. Diese Änderung fügt dort kein Dreieck hinzu, der Überschlag von 276 bis 288 MiB bleibt also gültig. Die Messung ergab 286,8 MiB.

### Offen

- Vergleich im echten Fenster an einem Projekt mit Luftraum und Holzbalkendecke.
- Beim ersten Öffnen ohne gespeicherte Ansicht liest die App nur einen Ausschnitt der Projektdatei. Lufträume sind darin nicht enthalten, die Platte erscheint bis zum vollständigen Aufbau geschlossen.

## Nachvollziehen

Aus dem Entwicklungsordner starten die Argumente `--gpu-referenz`, `--gpu-komplex` und `--gpu-dauer-kurz` jeweils einen eigenen Messlauf. Der Langversuch verwendet `--gpu-dauer`. Das Programm schreibt in feste Messordner. Vor einer Wiederholung die vorhandenen Ergebnisse in einen separaten Ordner kopieren. Für den Langversuch wurde zusätzlich [Umgebung.ps1](Umgebung.ps1) verwendet.

```powershell
node Test/GPU-03/Pruefen.cjs
node Test/GPU-03/Pruefen.cjs Dauer
node Test/GPU-03/Last.cjs
```

[Die Auswertung](Pruefen.cjs) prüft Gerätepfad, reale Bildgrößen, Anzahl der Kamerabewegungen, Kontrast, Bildwechsel und erneute Übertragungen. Für kurze Fahrten wird das 95. Perzentil aus sämtlichen gespeicherten Einzelabständen erneut berechnet. Beim Dauerlauf liefert [Last.cjs](Last.cjs) die Verteilung der Minutenwerte. Vorherige Entwicklungsversuche mit abweichender Auflösung oder unter anderer Last bleiben über separate Ordner im lokalen Prüfarchiv erhalten.
