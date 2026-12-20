# KI-Rendering im Wohnhaus

[Bilder direkt vergleichen](../REN-02/Vergleich.html) · Im CAD-Programm ausprobieren (`../../KIONOV-Rendern.cmd`, lokal) · [Anleitung](../REN-02/Rendern.md) · [Bildgeometrie und Laufzeiten](../REN-02/Pruefbericht.md)

## Vom Satz zur prüfbaren Variante

Im echten Windows-Programm wurde mit dem lokalen Modell Qwen3.5-9B über den eingerichteten Namen `kionov-local` folgender Auftrag ausgeführt.

> Die Sonne ist schon untergegangen, der Himmel tiefblau. Mach aus den hellen Außenwänden senkrechte Holzschalung. Die Fensterrahmen sollen sehr dunkel sein. Hinter dem Glas soll warmes Licht leuchten. Der Bildausschnitt und das Dach bleiben wie sie sind.

Die lokale Antwort brauchte 143,97 s. Der Agent änderte nur die Darstellungsparameter. Die Kamera war gesperrt. Die Übernahme bezieht sich auf ein Bildrezept und gilt weder als Umplanung noch als Freigabe zur Ausführung.

| Einstellung | Ausgang | KI-Vorschlag | Manuelle Korrektur |
| --- | --- | --- | --- |
| Fassade | Kalkweiß | Holzschalung | Holzschalung |
| Rahmen | Eiche | Anthrazit | Bronze |
| Lichtstimmung | Tag | Blaue Stunde | Blaue Stunde |
| Sonnenhöhe im Bild | 36° | 4° | 4° |
| Licht hinter den Fenstern | 0 % | 70 % | 48 % |
| Dach | Zink | Zink | Zink |
| Kamera | 42 mm, 1,60 m | gleicher Blick | gleicher Blick |

[Ausgang](../REN-02/0.9.9-KI-03/Renderbild-001/Ansicht.png) · [Antwort](../REN-02/0.9.9-KI-03/Renderbild-002/Ansicht.png) · [Korrektur](../REN-02/0.9.9-KI-03/Renderbild-003/Ansicht.png) · [Von Hand](../REN-02/0.9.9-KI-03/Renderbild-004/Ansicht.png)

Die Korrektur änderte 30.572 von 576.000 Pixeln um mehr als drei Stufen. Die vollständig von Hand eingestellte Variante und die korrigierte KI-Variante stimmen an allen Pixeln überein. Das erneute Berechnen erfolgte mit denselben Ausgabeeinstellungen. Das Modell mit 12.562 Dreiecken, die Bauteildefinitionen und die Revision blieben unverändert. Verwerfen, Zurücknehmen und der Schutz bei zwischenzeitlich geändertem Projekt werden zusätzlich im deterministischen Hausfall geprüft.

Originalauftrag und Werte (`../REN-02/0.9.9-KI-03/Schritte.json`, lokal) · [Gegenprobe](../REN-02/0.9.9-KI-03/Bildkontrolle.json) · Hausfall ohne Modell (`../REN-02/0.9.9-Haus-01/Schritte.json`, lokal)

Zwei frühe Antworten ließen die dunklen Rahmen (`../REN-02/0.9.9-KI-01/Vorschlag.json`, lokal) bzw. das Holz (`../REN-02/0.9.9-KI-02/Vorschlag.json`, lokal) aus. Seitdem erhält der Agent die verfügbaren Material- und Lichtwerte mit klaren Bezeichnungen. Bei festem Blick sind die Kamerafelder aus seinem Antwortformat entfernt. Ein separater Test mit drei freien Aufträgen (`Sprachprobe-01/Pruefung.json`, lokal) am selben Auftragsmodul prüfte Holz in der blauen Stunde, eine salbeigrüne Fassade mit roten Ziegeln und eine Variante mit Sand, Bronze und Kupfer im Abendlicht. Alle drei trafen die geforderten Werte. Das ist eine kleine synthetische Stichprobe. Eine persönliche Sichtprüfung bleibt wichtig.

## Neuronale Bildbearbeitung

Die lokale Cycles-Ausgabe mit Open Image Denoise verwendet Farbe, Albedo und Oberflächennormalen. Sie steht auch rein manuell erstellten Varianten zur Verfügung.

| Verfahren | Dauer | Mittlere Farbabweichung zur Referenz | An erkannten Kanten |
| --- | ---: | ---: | ---: |
| [6 Abtastungen](../REN-02/0.9.9-Cycles-01/Renderbild-001/Ansicht.png) | 24,38 s | 3,99 | 16,76 |
| [6 mit KI](../REN-02/0.9.9-Cycles-01/Renderbild-002/Ansicht.png) | 28,66 s | 1,13 | 5,95 |
| [64 als Referenz](../REN-02/0.9.9-Cycles-01/Renderbild-003/Ansicht.png) | 108,22 s | – | – |

Bei den 221.989 Pixeln in vergleichsweise gleichmäßigen Flächen sank die gemessene Streuung von 3,88 auf 0,54 Farbstufen. Das sind rund 86 % weniger bei dieser Szene mit 704 × 440 Pixeln. Die Referenz enthält selbst Rauschen. Die Glättung kann auch feine Materialdetails abschwächen. Für Geometriekontrollen dienen die 3D-Ansicht und die Maße im Plan.

[Messung](../REN-02/0.9.9-Cycles-01/Bildkontrolle.json) · [Testverfahren](../REN-02/Pruefen.py) · [Erneut in Blender geprüft](../REN-02/0.9.9-Galerie-01/Blenderkontrolle.json)

## Datengrenze

Die lokalen Testfälle verwendeten ausschließlich das synthetische Haus und die eigenen Textaufträge. Die lokale Bildberechnung übermittelt keine Projektbilder. Für den alternativen Weg über ChatGPT wäre nach dem persönlichen Anmelden eine separate, sichtbare Freigabe der Textanfrage nötig. Dieser Weg und die Verfügbarkeit von Astra und Sol im Konto sind offen. Freie Bildsynthese aus beliebigen Referenzfotos ist kein Bestandteil dieses Tests. Die für das Bild verwendete Landschaft ist frei gestaltet.
