# Gemeinsame Geometrie für wiederkehrende Bauteile

Windows-Zwischenstand (`../../KIONOV-plan-0.9.8-Bauteilquellen.exe`, lokal) · Unabhängige Auswertung (`0.9.8-01/Gegenrechnung.json`, lokal) · [Prüfprogramm](Pruefen.py) · Rohdaten Raum (`0.9.8-01/Raum/Netze/Messung.json`, lokal) · Rohdaten Gesamtmodell (`0.9.8-01/Gesamt/Netze/Messung.json`, lokal)

Am 13. Dezember 2026 lief die optimierte Fassung Netze-2 lokal auf dem Referenz-PC mit Radeon 780M und Vulkan. Die EXE hat den SHA-256-Wert `4726CE1BEF6FECDD85C3FDBEAD5D2B76C2E3E094B5F1F0B227F221917A49F37E`. In der Regression bestanden 606 Rust-Tests. Der Vergleich nutzt denselben Build, dieselbe Kamerabahn, 1.920 × 1.200 Bildpunkte und 25 Geschosse mit synthetischen 500.000 BIM-Objekten. Je Testfenster liefen zwei Kamerafahrten von etwa acht Sekunden.

## Wie viel muss auf die GPU?

Die 71.200 Fenster und 71.200 Türen bestehen hier aus 996.800 Teilkörpern. Der bisherige Pfad liefert dafür 51.833.600 Byte. Der neue Pfad benötigt 3.417.600 Byte für die 142.400 einzelnen Lagen, Richtungen und Kennungen und 2.560 Byte für die drei vollständigen Geometrievorlagen. Das spart **93,4 Prozent** für diese Körper. Die gesamte Szene einschließlich anderer Geometrie sinkt im Fall mit Dach von 218.601.308 auf 170.187.868 Byte, also um 22,1 Prozent. Hinzu kommt der gemeinsame Indexpuffer von 3.840 Byte statt historisch 60 Byte. Zwei kleine Kamera- und Einstellungsblöcke sind in den Geometriewerten nicht enthalten.

| Situation | Einzelteile, Median Bilder/s | Instanzen, Median Bilder/s | Einzelteile P95 ms | Instanzen P95 ms | Zeichenaufrufe zuletzt, vorher → jetzt |
|---|---:|---:|---:|---:|---:|
| Ohne Dach, Überblick | 60,00 | 59,99 | 17,60 | 18,07 | 638 → 455 |
| Ohne Dach, Raum | 59,92 | 60,08 | 17,77 | 18,15 | 23 → 17 |
| Mit Dach, Überblick | 59,85 | 59,89 | 17,77 | 18,47 | 684 → 472 |
| Mit Dach, Fassade | 59,93 | 59,96 | 17,71 | 17,82 | 133 → 41 |

Gemessen wurden Abstände der nativen GPU-Zeichenaufrufe. Das ist keine Messung der tatsächlichen Bildausgabe am Panel. Die gemeinsame Geometrie reduziert Datenmenge und Zeichenaufrufe. Im 95. Perzentil ist der alte Pfad hier geringfügig schneller. Beide bleiben in diesen Läufen unter 20 ms, einzelne Bilder darüber. Der strenge Wert von mindestens 60,00 im Median wird nicht in allen Fahrten erreicht. Beim Umlauf gab es in beiden Pfaden keine erneuten Modellübertragungen und keine CPU-Vorschau.

Die höchste von Windows gemeldete Arbeitsspeicherbelegung des separaten Testprozesses lag ohne Dach bei 1.311 → 1.191 MiB und mit Dach bei 1.334 → 1.190 MiB. Das ist keine direkte Messung des GPU-Speichers. Aus dem bereits im Arbeitsspeicher erzeugten Modell entstand die erste Ansicht nach 914 bzw. 978 ms, die vollständige Geometrie nach 5,93 bzw. 5,21 s. Für den Start aus einer gespeicherten Datei gelten die gesonderten [Messungen](../GPU-08/Pruefbericht.md).

## Bild- und Objektkontrolle

[Pruefen.py](Pruefen.py) dekodiert die Renderbilder, kontrolliert Prüfsummen und Kontrast, berechnet Zeitperzentile aus den einzelnen Bildabständen und vergleicht acht Bildpaare in Ruhe und Bewegung. In einem Bereich von 829.280 Pixeln unterscheiden sich höchstens 248 Pixel. Höchstens 16 pro Bild weichen um mehr als 16 Kanalstufen ab. Der größte Unterschied ist 133 von 255, der höchste mittlere absolute Fehler kleiner als 0,001 von 255. Die Prüfschranke liegt bei einem Mittel unter 0,1 und weniger als 0,1 Prozent mit mehr als 16 Stufen. Die Darstellung ist also sehr ähnlich. Vollständige Pixelgleichheit liegt hier nicht vor.

Die Tests in [instanzen/tests.rs](../../src/raum/gpu/instanzen/tests.rs) vergleichen transformierte Ecken und Materialien mit den Einzelkörpern. Sie wählen gezielt unterschiedliche Vorkommen, ändern ein einzelnes Element und prüfen die übrigen. Ein verdrehtes Möbel und ein technischer Einbau dienen als eigene synthetische Netzproben. Eine interaktiv platzierbare Möbelbibliothek bleibt Teil der weiteren CAD-Arbeit. Der Renderer prüft jede transformierte Ecke auf höchstens 0,125 mm Abweichung je Achse. Bei ungeeigneter Geometrie verwendet er Einzelkörper. Maße, Punkte und die fachliche Auswahl beziehen sich weiterhin auf das exakte Modell. Die Auswahl läuft noch über den geometrischen Strahltest.

## Ablauf für die Wiederholung

Im ursprünglichen Arbeitsordner führt [Vergleich.ps1](Vergleich.ps1) beide Fahrten mit und ohne gemeinsame Geometrie aus und schreibt die Messprotokolle der ersten zwei Schritte. Zum Beispiel `./Test/GPU-02/Vergleich.ps1 -Reihe 3`. Die Nummer muss noch frei sein. Die EXE muss im zugehörigen Quellordner gebaut worden sein, da sie die Messdaten dort ablegt.

1. Im Ordner Plan-Rust mit der geprüften EXE für `--gpu-raum-komplex` und `--gpu-komplex` je einen Lauf mit `--instanzvergleich --messreihe=2 --gpu-einzelteile` und einen zweiten ohne `--gpu-einzelteile` starten. Eine noch freie Nummer verwenden.
2. Je Prozess Speichermaximum, EXE-Prüfsumme und Aufruf als `Prozess.json` erfassen. Die erfassten Felder (`0.9.8-01/Gesamt/Netze/Prozess.json`, lokal) gehören zum Nachweis.
3. Das Prüfprogramm mit Python, NumPy und OpenCV und dem Unterordnernamen ausführen. Für die dokumentierte Reihe lautet er `0.9.8-01`.

Die frühere Entwicklungsmessung (`0.9.8/Gegenrechnung-Raum.json`, lokal) ohne volle Optimierung fiel bei der Navigation deutlich zurück. Danach wurde die räumliche Reihenfolge der Bauteile an der Geschosskante verbessert. Da auch die Compileroptimierung wechselte, darf der Unterschied nicht allein der Sortierung zugeschrieben werden.
