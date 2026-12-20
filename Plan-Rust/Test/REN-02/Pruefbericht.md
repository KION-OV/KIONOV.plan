# Rendern im CAD-Fenster

Das Wohnhaus öffnen (`../../KIONOV-Rendern.cmd`, lokal) · [Kamera, Material und Ausgabe bedienen](Rendern.md) · [Bildpaare mit Schieberegler](Vergleich.html) · [KI-Auftrag prüfen](../REN-03/Pruefbericht.md)

## Was aus dem Plan kommt

**REN-02** verwendet dieselben aufgelösten Bauteile wie die 3D-Ansicht. Die synthetische Eingabedatei (`0.9.9-Haus-01/Haus.kplan`, lokal) enthält unter anderem das Treppenloch, den Anbau und die modellierten Giebelflächen. Bei der Außenansicht sind es 12.562 Dreiecke und 23 Verglasungen. Der Bildkern arbeitet mit einem eigenen räumlichen Suchbaum. Ein Materialwechsel ändert die Bildparameter. Weder ein neuer Wandaufbau noch eine neue Projektfreigabe entsteht dadurch.

Ein Fingerabdruck erfasst alle Dreiecke mit ihrer Reihenfolge, Koordinaten, Materialrolle und Objektzuordnung. Das Bildrezept enthält die Kamera, Ausgabe, Material- und Lichtwerte sowie Prüfsummen von Geometrie und PNG. Ein abweichender Modellstand wird beim Laden beanstandet. Die Prüfsumme entdeckt Unterschiede. Eine Urheberschaft bestätigt sie nicht.

## Zwei Ansichten, eine Kamera

| Tag | Blaue Stunde |
| --- | --- |
| [![Haus bei Tageslicht](0.9.9-Galerie-01/Renderbild-001/Ansicht.png)](0.9.9-Galerie-01/Renderbild-001/Ansicht.png) | [![Haus in der blauen Stunde](0.9.9-Galerie-01/Renderbild-002/Ansicht.png)](0.9.9-Galerie-01/Renderbild-002/Ansicht.png) |
| [Rezept mit Kalkputz](0.9.9-Galerie-01/Renderbild-001/Ansicht.kbild) | [Rezept mit Lärche](0.9.9-Galerie-01/Renderbild-002/Ansicht.kbild) |

Beide Bilder entstanden lokal in Blender 5.1.1 mit Cycles und Open Image Denoise, je 1.920 × 1.200 Pixel und 28 Abtastungen pro Pixel. Die externe Berechnung dauerte 216 bzw. 201 Sekunden. Das Panorama zeigt eine erfundene Landschaft. Auch die 14 Lichtquellen gehören zur Visualisierung. Sie erscheinen nicht in der Elektroplanung.

[Blenderkontrolle.py](Blenderkontrolle.py) öffnete die ausgegebene Szene der Abendansicht erneut. Der Hash aus 37.686 Eckpunkten, Rollen und Objektkennungen stimmte. Die Projektion mit der tatsächlich gespeicherten Blender-Kamera wich an keinem Eckpunkt um mehr als 0,000161 Pixel vom CAD-Blick ab. Das schließt die Rückseiten ein. [Protokoll der Außenansicht](0.9.9-Galerie-01/Blenderkontrolle.json)

## Vom Grundriss in den Raum

[Innenansicht in Cycles](0.9.9-Standort-02/Renderbild-004/Ansicht.png) · [Standpunkt und Schrittweite](0.9.9-Standort-02/Bildkontrolle.json) · [Prüfung der gespeicherten Szene](0.9.9-Standort-02/Blenderkontrolle.json)

Die Prüfung umfasst Standpunkte im Erdgeschoss, Obergeschoss und Keller auf 0,00 m, +3,33 m und −2,88 m. Ein Schritt führte um 240,00009 mm weiter. CPU und Grafikkarte unterschieden sich am ersten Standpunkt im Mittel um 0,000482 von 255 Farbstufen. Das Treppenloch blieb für zwölf Prüfstrahlen frei, sechs Kontrollstrahlen trafen die Umrandung. Der künstliche Bildboden darf das Loch nicht füllen. Die Raumkamera ersetzt keine Kollisionsprüfung eines Verkehrswegs.

## Durchgehende Fassaden

Mit [Fassaden.py](Fassaden.py) werden eine Wand und dieselbe Wand aus drei Teilen bei gleichem Blick und Licht verglichen. Die neun Bildpaare ergeben 5.184.000 Pixel. Bei 154 Pixeln weicht mindestens ein Farbkanal ab, bei acht um mehr als drei Stufen. Die größte zusammenhängende Abweichung über dieser Schwelle in einer Zeile oder Spalte ist ein Pixel lang. In den sechs Gegenproben bleiben Fenster und ein echter Knick sichtbar. Ein erster Kontrollaufbau mit sehr hellem Hintergrund trennte den Knick nicht deutlich genug ab. Für die Wiederholung wurde der Bildhintergrund geändert, die Prüfschwelle blieb gleich.

[Aufbau](0.9.9-GPU-03/Fassaden/Modellvergleich.json) · [Bildvergleich](0.9.9-GPU-03/Fassaden/Pixel.json) · [Schnelle 3D-Ansicht, Giebel und IFC](../REN-01/Pruefbericht.md)

## Geschwindigkeit und Grenzen

Die Radeon 780M rechnete unter gleichzeitiger Last wie folgt. Gemessen wurde der Bildauftrag mit Rückübertragung der Pixel. Diese Zeiten sind keine Messung der gesamten Mausbewegung bis zur Bildschirmausgabe.

| Lange Kante | Anzahl | Median | 95. Perzentil |
| --- | ---: | ---: | ---: |
| 512 px in Bewegung | 60 | 15,70 ms | 30,74 ms |
| 640 px in Bewegung | 45 | 16,04 ms | 36,20 ms |
| 1.024 px Vorschau | 10 | 64,77 ms | 81,12 ms |

Ein [4K-Bild](0.9.9-GPU-03/Renderbild-008/Ansicht.png) dauerte in diesem Durchlauf 3,63 s. Beim Vergleich zweier weiterer Bildpaare mit 1.280 × 800 Pixeln betrug die mittlere Abweichung zwischen CPU und GPU höchstens 0,003 von 255 Stufen. An einzelnen Kanten beträgt der Unterschied bis zu 25 Stufen. Die beiden Verfahren zeichnen nicht bitgleich. Für anspruchsvolle indirekte Beleuchtung steht Cycles zur Verfügung.

[Messwerte unter Last](0.9.9-GPU-03/Bildkontrolle.json) · Früherer Durchlauf (`0.9.9-GPU-02/Bildkontrolle.json`, lokal) · Sechs Ausgaben des Hausfalls (`0.9.9-Haus-01/Bildkontrolle.json`, lokal) · [Prüfprogramm](Pruefen.py)

Im separaten Versuchsprogramm trat nach der Bildausgabe einmal ein Windows-Fehler beim Beenden auf. Die Wiederholung und die anschließenden Ausgaben im CAD-Programm liefen durch. Eine Ursache ließ sich nicht belegen. Die Obergrenze des Bildfensters liegt bei 65.536 Zeichnungsobjekten. Die Tests großer Büroparks betreffen die navigierbare CAD-Ansicht. Das schnelle Bildfenster unter Last erreicht das Ziel von 20 ms im 95. Perzentil bislang nicht verlässlich.

## Optimierte Windows-Fassung

Renderstudio starten (`../../KIONOV-Rendern.cmd`, lokal) öffnete im Test die eigene Übungskopie `Lokal/Uebungen/0.9.9-Renderstudio.kplan`. Die erste Kopie `0.9.9-Rendern.kplan` blieb erhalten. Der geprüfte Stand KIONOV-plan-0.9.9-Renderstudio.exe (`../../KIONOV-plan-0.9.9-Renderstudio.exe`, lokal) hat den SHA-256-Wert `C5F1C50BEB230DE7C3E0F8A82038A627B4551D2650B87D3602B4651ED86AB1BF`.

Alle 820 Tests des optimierten Builds bestanden. Die Aufteilung beträgt 712 im Hauptprogramm, 46 im Aufmaßkern, 50 im Geometriekern und 12 im Bildkern. Unter Windows liefen jeweils 160 Zustände in sieben Fenster- und Skalierungskombinationen durch. Der Bildtest (`Rendern-1/Fensterkontrolle.json`, lokal) prüft in jedem Lauf die 13 Renderzustände auf sichtbare Bedienelemente, Bildinhalt, Kamerawerte, Korrektur und Freigabe. Die kompakte Oberfläche ordnet die Kameraeingaben links an. Die Prüffläche war bei 1.024 Punkten Breite zunächst zu weit rechts angesetzt. Nach Sichtkontrolle wurde ihre Lage korrigiert, der Grenzwert blieb gleich.

Alle gespeicherten Zustände (`Rendern-1/AlleFenster.json`, lokal) enthalten pro Fenster 158 verschiedene PNG-Dateien. Die Testnamen „Bildpruefung“ und „Bildkorrektur“ kamen je zweimal vor. Die älteren Ansichten an Position 31 und 68 wurden durch die Renderaufnahmen ersetzt. Der nächste Fensterlauf verwendet eigene Namen und prüft vorab auf doppelte Bezeichnungen.

## Bedienung

Der Fensterlauf (`Atelier-5/Fensterkontrolle.json`, lokal) erfasst 13 Zustände in drei Fenstergrößen. Dazu gehören die manuelle Materialauswahl, die Prüfung vor einer Übernahme, der Standpunkt im Grundriss und die Bildausgabe. Der [separate Bildvergleich](Vergleich.html) läuft direkt als lokale Datei. Sechs Fenstergrößen (`Vergleich-Test.json`, lokal) werden mit [Vergleich.cjs](Vergleich.cjs) geprüft. Ein Test im Browser ersetzt keinen Test des nativen CAD-Fensters. Windows ist hier das geprüfte System. Linux, Grat und die fachliche Freigabe durch ein Planungsbüro sind offen.
