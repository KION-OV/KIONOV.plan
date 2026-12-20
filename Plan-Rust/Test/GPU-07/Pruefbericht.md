# GPU-07 · Schnittbox und Auswahl im Gebäudemodell

**13. Dezember 2026** · KIONOV.plan 0.9.9 Schnittbox (`../../KIONOV-plan-0.9.9-Schnittbox.exe`, lokal) · SHA-256 `451C66C813BCBDA20A4731EDCE324EB43CE64CA636508A74EF97E984E3171D31` · optimierter Rust-Build, Windows, Radeon 780M, Vulkan, Bildfläche 1920 × 1200.

## Auswahl an real gezeichneter Geometrie

Die ausführbare Anwendung dreht und schneidet synthetische Modelle und löst den Auswahlpfad am definierten Bildpunkt aus. Die Tiefenprüfung schreibt nur die benötigte Kennung in eine 1 × 1 Pixel große Ganzzahltextur. Die Rückgabe erfolgt asynchron. Ein verzögertes Ergebnis aus einem überholten Auftrag darf die Auswahl nicht überschreiben. Die Farbe des ausgewählten Teils wechselt per Uniform, die vorhandenen Geometriepuffer bleiben stehen.

Der unabhängige [Prüfer](Pruefen.py) rekonstruiert die erwarteten Treffer im Wohnhaus aus Blickrichtung, Begrenzungen und Ausgangsobjekten. Er prüft Kennung, Geometrievergleich, Geschoss, Auswahl, Übertragungszähler und die gespeicherten Bildausschnitte. Der Vergleich umfasst gezielte Klicks. Die Zeit endet beim Zeichnen des markierten Bilds im GPU-Aufruf. Physische Maus, Zeigertreiber, Bildwiederholung und Weg bis zum Monitor sind darin nicht enthalten.

| Modell | Richtig | Median | P95 | Maximum | ≤ 50 ms |
|---|---:|---:|---:|---:|---:|
| Wohnhaus mit Anbau, 116 Objekte (`0.9.9-Haus-03/Gegenprobe.json`, lokal) | 33/33 | 47,07 ms | 47,89 ms | 47,97 ms | 33 |
| Büropark, 107.904 (`0.9.9-XXL-03/Gegenprobe.json`, lokal) | 26/26 | 39,64 ms | 43,33 ms | 44,31 ms | 26 |
| Komplexmodell, 500.000 (`0.9.9-Komplex-03/Gegenprobe.json`, lokal) | 26/26 | 35,41 ms | 44,71 ms | 48,53 ms | 26 |

**Ergebnis** · 85 Treffer einschließlich freier Bildpunkte, alle korrekt. Bei unveränderter Geometrie kamen während dieser Auswahlfolgen keine Neuaufbauten hinzu. Die Messung gibt keine Garantie für beliebige Klickfolgen oder die allgemeine Eingabeverzögerung.

Im Haus lagen Wand #122 und Tür #127 hintereinander. Das Umschalten zwischen normal, transparent und ausgeblendet änderte die getroffene Oberfläche. Ein verschobener Schnitt traf erst die Wand, dann die Tür. Ein weiterer Strahl traf Fenster #125 oder nach der Höhenbegrenzung den freien Raum. Nach dem Wechsel in den Grundriss blieb die Zuordnung zur Tür erhalten. In den beiden größeren Fällen blieben die Fenster #107898 und #499994 über die Blickrichtungen hinweg zugeordnet.

![Geschnittener Anbau bei 720 Punkten Fensterbreite](0.9.9-Haus-03/720-Schnittkante.png)

Der vorangegangene Entwicklungsbuild Treffer-2 (`0.9.9-Komplex-02/Gegenprobe.json`, lokal) benötigte bei 500.000 Objekten noch 91,9 ms im P95. Die erste Reihe nutzte einen späteren Messendpunkt. Deshalb nur die zweite und dritte Reihe zum gleichen Endpunkt vergleichen. Im Unterschied zur zweiten ist die dritte Reihe optimiert.

## Bauteiländerungen mit und ohne Markierung

[Prüfer für Delta-Änderungen](../GPU-05/Pruefen.py) · Je 33 Schritte mit Fensterbewegung, Rücknahme, Wiederholung und Folgeserie. Je Änderung werden vier bestehende Bereiche mit zusammen 1.460 Byte aktualisiert. Der Vergleich der Ausschnitte mit dem vollen Neuaufbau ergab in allen vier Fällen null abweichende Farbwerte. Der beobachtete 125-mm-Versatz betrug 23 Pixel bei 22,62 Pixeln rechnerischer Verschiebung.

| Modell und Auswahl | Zeichnung P95 | Maximum | ≤ 50 ms |
|---|---:|---:|---:|
| 107.904, ohne Markierung (`../GPU-05/0.9.9-XXL-Frei-04/Gegenrechnung.json`, lokal) | 25,82 ms | 28,86 ms | 33/33 |
| 107.904, markiert (`../GPU-05/0.9.9-XXL-Markiert-03/Gegenrechnung.json`, lokal) | 19,87 ms | 23,36 ms | 33/33 |
| 500.000, ohne Markierung (`../GPU-05/0.9.9-Komplex-Frei-03/Gegenrechnung.json`, lokal) | 65,70 ms | 73,68 ms | 25/33 |
| 500.000, markiert (`../GPU-05/0.9.9-Komplex-Markiert-03/Gegenrechnung.json`, lokal) | 42,58 ms | 44,46 ms | 33/33 |

**Offen** · In der dritten Reihe wurde das 50-ms-Ziel verfehlt. Bei der Analyse getrennt berücksichtigen, wie viel Zeit bis zur Modelländerung und anschließend bis zum Bild vergeht. Die Reihen liefen nacheinander unter wechselnder Last. Aus der Reihenfolge folgt keine kausale Aussage zur Markierung.

## Navigation mit 500.000 Objekten

Acht Sekunden pro Fahrt, dieselbe Anwendung und Geometrie. Beim ersten Durchgang lief zeitweise der Compiler des Testprogramms. Während der Wiederholung lief kein eigener Rust-Build. Andere Last auf dem PC wurde nicht ausgeschaltet.

| Ansicht und Fahrt | 43 (`../GPU-04/Bildzeiten-0.9.9-43.json`, lokal) Median Bilder/s | P95 ms | 44 (`../GPU-04/Bildzeiten-0.9.9-44.json`, lokal) Median Bilder/s | P95 ms | Bilder über 20 ms in 44 |
|---|---:|---:|---:|---:|---:|
| Raum, Übersicht | 60,35 | 20,72 | 59,97 | 20,73 | 33/476 |
| Raum, Zoom | 60,26 | 21,52 | 60,02 | 19,94 | 22/473 |
| Gesamt, Übersicht | 61,13 | 24,25 | 60,21 | 19,14 | 7/482 |
| Gesamt, Zoom | 60,68 | 21,40 | 60,31 | 18,98 | 7/480 |

Die Zahlen messen Abstände der Zeichenaufrufe. Das 20-ms-Ziel im P95 wurde bei drei der acht Fahrten eingehalten. Kanten und Licht sind aktiv. Im ersten Durchgang lag der maximale Arbeitsspeicher der Anwendung bei rund 1.270 MiB, im zweiten bei 1.290 MiB. Während der Bewegungen gab es keinen erneuten Geometrie-Upload.

## Projektstart mit aktualisierter Darstellung

Zwei bestehende Projektdateien aus 0.9.6 wurden über den Öffnen-Dialogpfad der Version 0.9.9 eingelesen. Für jedes Modell zuerst eine neue lokale Vorschau aufbauen und anschließend dreimal mit dieser Vorschau öffnen. Alle acht Durchläufe prüften Bilddaten und Drehung. Erst nach vollständiger Prüfung des Gebäudemodells stehen die Bearbeitungswerkzeuge bereit. Die Zeitwerte laufen ab dem Öffnungsauftrag im Prozess.

| Dateistand | Erste Drehung, ohne Vorschau | Drei Wiederholungen mit Vorschau | Modell übernommen, alle vier Läufe | Details und Cache fertig |
|---|---:|---:|---:|---:|
| 107.904 Objekte (`../GPU-08/0.9.9-XXL/Gegenprobe.json`, lokal) | 568 ms | 111, 115, 128 ms | 1,62–2,35 s | 2,94–4,02 s |
| 500.000 Objekte (`../GPU-08/0.9.9-Komplex/Gegenprobe.json`, lokal) | 2.178 ms | 382, 415, 435 ms | 9,64–10,64 s | 17,11–17,69 s |

Alle Wiederholungen lagen im Ziel bis 500 ms. Das größte Modell überschritt beim ersten Aufruf das 2-s-Ziel. Während des Versuchs lief im Hintergrund auch der Compiler. Die Vorschauversion KPLVIEW4 speichert die Bauteilkennungen für die Auswahl. Die [unabhängige Kontrolle](../GPU-08/Pruefen.cjs) liest den Cache, die Bildausschnitte und das Ausgangsprojekt separat.

## Wiederholen und Grenzen

1. Im Projektstamm nacheinander `--gpu-treffer`, `--gpu-treffer-xxl` und `--gpu-treffer-komplex` mit der oben verlinkten Windows-Version ausführen. Jede Reihe erhält ein unbenutztes Unterverzeichnis.
2. `python Test/GPU-07/Pruefen.py 0.9.9-Haus-03 0.9.9-XXL-03 0.9.9-Komplex-03` mit verfügbaren lokalen Prüfbibliotheken aufrufen. Bei neu erzeugten Reihen die Namen entsprechend ersetzen.
3. Shaderprüfung (`Shader.rs`, lokal) mit Naga 24 prüft WGSL vor dem Start. 18 Einstiegspunkte wurden eingelesen. Anschließend bestanden alle 744 Rust-Tests im optimierten Build, davon 46 für das Aufmaß, 37 für den Geometriekern und 661 für die Anwendung. Sieben Windows-Durchläufe der Fensterprobe schrieben je 98 Bilder. Die [Bedienanleitung](Schnittbox.md) zeigt die geprüften Schritte.
4. Einschränkungen bei freien Netzen, fehlende physische Latenzmessung sowie die offenen Windows-Dauerprüfungen, Linux und Grat bleiben separat. Die neue Fensterposition bei geringer Breite wird im folgenden Bearbeitungsstand geprüft.
