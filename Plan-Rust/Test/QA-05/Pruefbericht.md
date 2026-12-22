# Großmodelle und Dauerbetrieb

**Stand für QA-05** · Der Messlauf ist gebaut und lief 70 Minuten mit allen vier Modellgrößen, paralleler lokaler KI und Bildrekonstruktion. Bildrate im Median und Eingabelatenz erfüllen das Ziel. Bildzeit p95 und Ansichtenwechsel verfehlen es deutlich. Der Komplex mit 500.000 Objekten fällt auf die CPU-Darstellung zurück und wird in 3D nie vollständig. **Die Abnahme ist nicht belegt. QA-05 bleibt offen.**

[Verlauf über die Laufzeit](Dauerlauf-Verlauf.svg) · [Kennwerte](Dauerlauf.json) · [Abschnitte](Dauerlauf-Abschnitte.csv) · [Messskript](Messen.ps1) · [Auswertung](Auswerten.cjs) · [Messmodus](../../src/raum/messfenster/dauerbetrieb.rs)

## Gerät

AMD Ryzen 7 PRO 8840U mit 16 logischen Prozessoren, 30,7 GiB Arbeitsspeicher, integrierte AMD Radeon 780M (Vulkan, Treiber 26.12.1), Windows 10.0.26300. Bildschirm 1920 × 1200 Pixel mit 60 Hz. Das Anwendungsfenster misst ebenfalls 1920 × 1200 Pixel und liegt wie bei GPU-03 außerhalb des sichtbaren Desktops. Programm aus dem Stand vom 20. Dezember 2026 mit Release-Profil, SHA-256 `04BC97F896D068B363961D98C23275793B6943FEBB52AC4FB22F8CF2F4148850`.

Der Rechner war **kein ruhiges Referenzgerät**. Parallel kompilierten und testeten bis zu acht weitere Entwicklungssitzungen. Die CPU-Gesamtlast lag in allen 124 Stichproben im Median bei 100 %, der freie Arbeitsspeicher fiel zeitweise auf 134 MiB. Die Werte sind deshalb eine Untergrenze für dieses Gerät, keine Abnahme am Referenzgerät.

## Was gemessen wird

`--qa05` startet das echte Anwendungsfenster und arbeitet Runde für Runde vier Szenarien ab:

| Szenario | Inhalt |
|---|---|
| Wohnhaus | Referenzprojekt mit 116 Objekten |
| Büropark | Synthetischer Campus mit 107.904 Objekten auf acht Geschossen |
| Komplex | Synthetischer Campus mit 500.000 Objekten auf 25 Geschossen |
| Punktwolke | Synthetischer Wohnblock mit 100 Millionen Messpunkten, Kacheldatei außerhalb des Repositorys |

Je Szenario wird das Modell geladen, 60 Sekunden lang mit der Maus gedreht und danach die Ansicht gewechselt. Gerade Runden beginnen in der Nahansicht. Die Wechsel im Modell sind: 3D zu Grundriss, zweimal Geschosswechsel im Grundriss, Grundriss zu 3D und Startansicht mit der Taste Pos1. Bei der Punktwolke wechselt die Ansicht zwischen Fassade nah und Übersicht. Während des gesamten Laufs fragt ein eigener Faden die lokale KI (Qwen3.5-9B über llama-server, nur CPU) nach einem Grundrissvorschlag. Ein weiterer Faden rekonstruiert fortlaufend die Fassade aus sieben synthetischen Bildern.

- **Bildzeit** ist der Abstand zweier Bildbeginne in der Anwendung während der Navigation. Ein Bild beginnt, nachdem das vorherige an die Grafikschnittstelle übergeben wurde.
- **Eingabe** misst die Zeit ab dem Zeitstempel einer Mausbewegung. Ein eigener Faden erzeugt die Bewegungen mit 125 Hz unabhängig vom Bildtakt. Die Zeit endet mit dem Beginn des Bildes, das auf das Bild mit der veränderten Kamera folgt. Bewegungen ohne Kamerawirkung werden getrennt gezählt (eine von 131.839).
- **Ansichtenwechsel** misst die Zeit ab dem fälligen Befehl bis zum vollständigen Bild. In 3D gilt der Wechsel als vollständig, wenn alle Details gezeichnet sind, bei der Punktwolke, wenn alle Kacheln der neuen Ansicht geladen sind.
- Monitorlatenz, Bildschirmabtastung und Maushardware sind nicht enthalten.

Der Median der Bildrate wird als 1000 durch den Median der Bildzeit gerechnet. Bei 60 Hz entspricht der Median der Bildwiederholung des Monitors. Gewertet wird ab 59,5 Bildern pro Sekunde.

## Ergebnis des Dauerlaufs

70 Minuten, vier vollständige Runden und zwei weitere Abschnitte, 63.815 Bilder in der Navigation und 131.839 Mausbewegungen. Der Lauf war auf drei Stunden angelegt und wurde nach 70 Minuten zusammen mit der Sitzung beendet. Die KI lieferte 21 Antworten und dreimal die Meldung, das Modell antworte zu langsam. Die Rekonstruktion lief 2.676-mal ohne Fehler.

| Abnahmewert | Ziel | Gemessen | Erfüllt |
|---|---:|---:|---|
| Bilder pro Sekunde im Median | 60 | 60,24 | ja |
| Bildzeit p95 | ≤ 20 ms | 25,35 ms | nein |
| Eingabe p95 | ≤ 50 ms | 39,90 ms | ja |
| Ansichtenwechsel | ≤ 100 ms | 4 von 14 Wechselarten immer darunter, 16 Wechsel ohne Abschluss | nein |
| Mehrere Stunden | ≥ 2 h | 1,2 h | nein |

| Szenario | Bilder/s Median | Bildzeit p95 | Bildzeit p99 | Eingabe p50 | Eingabe p95 | Abschnitte mit p95 ≤ 20 ms | Laden bis vollständig, Median |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wohnhaus | 60,24 | 25,20 ms | 55,25 ms | 25,40 ms | 44,35 ms | 1 von 5 | 334 ms |
| Büropark | 60,42 | 28,30 ms | 44,70 ms | 25,20 ms | 40,65 ms | 0 von 5 | 9.699 ms |
| Komplex | 60,06 | 23,40 ms | 39,55 ms | 25,15 ms | 36,30 ms | 1 von 4 | nicht vollständig |
| Punktwolke | 60,06 | 23,05 ms | 44,75 ms | 25,35 ms | 38,75 ms | 1 von 4 | 323 ms |

Die Werte der ersten 50 Minuten liegen je Abschnitt zwischen 19,4 und 28,0 ms Bildzeit p95. Danach steigen sie auf bis zu 53,3 ms. In diesen Minuten war der freie Arbeitsspeicher am kleinsten und der Arbeitssatz des CAD-Prozesses wurde vom System verkleinert. Ein Speicherleck zeigt die Messung nicht. Der private Speicher fällt bei jedem Wohnhaus wieder auf 0,6 bis 0,8 GiB und erreicht beim Komplex höchstens 1,6 GiB. Die KI belegte bis zu 8,2 GiB.

### Ansichtenwechsel

| Szenario | Wechsel | Anzahl | Median | p95 | bis 100 ms |
|---|---|---:|---:|---:|---:|
| Wohnhaus | 3D zu Grundriss | 10 | 40 ms | 57 ms | 10 |
| Wohnhaus | Geschoss im Grundriss | 10 | 39 ms | 108 ms | 9 |
| Wohnhaus | Grundriss zu 3D | 10 | 34 ms | 96 ms | 10 |
| Wohnhaus | Startansicht 3D | 10 | 45 ms | 64 ms | 10 |
| Büropark | 3D zu Grundriss | 10 | 290 ms | 807 ms | 0 |
| Büropark | Geschoss im Grundriss | 10 | 425 ms | 5.013 ms | 0 |
| Büropark | Grundriss zu 3D | 10 | 163 ms | 14.954 ms | 3 |
| Büropark | Startansicht 3D | 10 | 39 ms | 50 ms | 10 |
| Komplex | 3D zu Grundriss | 8 | 606 ms | 1.600 ms | 0 |
| Komplex | Geschoss im Grundriss | 8 | 714 ms | 958 ms | 0 |
| Komplex | Grundriss zu 3D | 8 | nicht vollständig | | 0 |
| Komplex | Startansicht 3D | 8 | nicht vollständig | | 0 |
| Punktwolke | Fassade nah | 8 | 301 ms | 620 ms | 0 |
| Punktwolke | Übersicht | 8 | 148 ms | 167 ms | 0 |

Beim Komplex erschien das erste Bild der 3D-Ansicht nach höchstens 1,7 s, die Startansicht nach höchstens 60 ms. Bei der Punktwolke zeigt das erste Bild die neue Ansicht nach höchstens 33 ms mit der Übersichtsdichte. Die Kacheln werden erst geladen, wenn die Kamera 115 ms ruht. Die Wartezeit ist Teil der Gestaltung und allein schon länger als das Ziel.

## Gefundene Engpässe

1. **Komplex nur auf der CPU.** Die GPU-Szene des Komplexes braucht 443,6 MiB: 199,0 MiB für 3,73 Millionen Körper, 217,8 MiB für 14,3 Millionen Eckpunkte der Decken und Böden sowie 24,4 MiB für Linien. `Mesh::new` in `src/raum/gpu/mesh.rs` lehnt Szenen über 320 MiB ab. Das Modell fällt deshalb auf die CPU-Rasterung zurück und erreicht in 3D nie den vollständigen Stand. In GPU-03 lief dasselbe Modell auf der GPU mit 4,7 s bis zur vollständigen Ansicht. Die Deckenpunkte sind seitdem gewachsen. Der Büropark braucht 95,8 MiB und bleibt auf der GPU. Die Navigation im Komplex läuft über die vereinfachte Vorschau und hält trotzdem 60 Bilder pro Sekunde.
2. **Grundriss großer Modelle.** Wechsel in den Grundriss und zwischen Geschossen brauchen im Büropark 150 bis 800 ms, im Komplex bis 1,6 s. Die Teilzeiten der Oberfläche zeigen den Hauptanteil nach den Werkzeugleisten, also beim Zeichnen des Grundrisses. Vermutlich trägt die Raumerkennung bei, die nach einem Geschosswechsel im Bildthread neu läuft.
3. **3D nach einem Geschosswechsel.** `switch_floor` verwirft die 3D-Szene. Die Rückkehr in 3D baut im Büropark bis zu 15 s neu auf, unter Last 6 bis 11 s.
4. **Bildzeit unter Vollast.** Ohne KI lag die Bildzeit p95 im Wohnhaus bei 17,4 ms und im Büropark bei 18,1 ms (Kurzlauf, 15 Sekunden je Abschnitt). Mit KI, Rekonstruktion und den anderen Sitzungen liegt sie bei 20 bis 28 ms. Die KI läuft ohne gesenkte Priorität neben dem CAD-Prozess.

Diese Punkte betreffen den Renderer, die Grundrissdarstellung und die KI-Anbindung. Sie liegen außerhalb des abgegrenzten QA-05-Umfangs und wurden nicht verändert.

## Wiederholen

```powershell
./Test/QA-05/Messen.ps1 -Programm target/release/kionov-plan.exe -Ablage <Ordner außerhalb des Repositorys> -Minuten 180 -Sekunden 60
node Test/QA-05/Auswerten.cjs <Messordner> Dauerlauf
```

`-Szenarien Komplex,Punktwolke` wiederholt einzelne Szenarien, `-OhneKi` und `-OhneRekonstruktion` schalten die Parallellast ab. Das Skript kopiert die EXE in die Ablage, protokolliert alle 30 Sekunden Arbeitsspeicher und CPU von CAD-Prozess und KI und schreibt Rohdaten nur in die Ablage. Die erste Runde erzeugt dort die 37 MB große Punktdatei.

## Offen

- Abnahme am ruhigen Referenzgerät über mindestens zwei Stunden, nach Behebung der Engpässe 1 bis 3.
- GPU-Budget des Komplexes: Deckengeometrie für Großmodelle vereinfachen oder das Budget gerätebezogen festlegen.
- Grundriss großer Modelle und Raumerkennung aus dem Bildthread nehmen. Die 3D-Szene beim Geschosswechsel teilweise behalten.
- KI-Prozess mit niedrigerer Priorität oder begrenzter Kernzahl betreiben.
- Echte Punktwolken aus E57-, LAS- oder LAZ-Dateien und andere Grafikadapter.
