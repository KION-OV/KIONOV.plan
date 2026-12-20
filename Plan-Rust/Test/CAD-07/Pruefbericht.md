# CAD-07 · Nachweis am Anbau und an der Terrasse

Stand des Arbeitsbuilds **0.9.9 Umformen** auf dem lokalen Windows-Rechner. Bedienung und Ausgangsdatei stehen unter [Umformen](Umformen.md). Die Probe bezieht sich auf ein synthetisches Wohnhaus. Die Erweiterung neben dem vorhandenen Gebäude dient der Kontrolle von Geometrie, Typbezügen und Austausch.

## Geprüfte Dateien

| Weg | Programm | Nachweis |
|---|---|---|
| Korrigierter Maßauftrag | KIONOV.plan 0.9.9 Umformen (`../../KIONOV-plan-0.9.9-Umformen.exe`, lokal) | Änderungen (`0.9.9-Anbau-02/Schritte.json`, lokal), unabhängige Kontrolle (`0.9.9-Anbau-02/Gegenprobe.json`, lokal), Modell mit Verlauf (`0.9.9-Anbau-02/Anbau.kplan`, lokal) |
| Freier Satz mit lokaler KI | Entwicklungsbuild Drehpunkt-2 | Nummern, Vorschlag und Änderungen (`0.9.9-Lokal-02/Schritte.json`, lokal), Dateiprüfung (`0.9.9-Lokal-02/Gegenprobe.json`, lokal) |
| Kanten und Profile | Optimierter Build | Terrasse mit drei Ständen (`0.9.9-Anbau-02/Terrasse.kplan`, lokal), Rundung (`0.9.9-Anbau-02/1280-Eckradius.png`, lokal), Teilpunkt (`0.9.9-Anbau-02/720-SplineMass.png`, lokal) |

Das optimierte Programm entspricht der SHA-256-Prüfsumme `EDBB1E022C972002D14101917844633E84870DABE6A9720DE75DF8EB3CEE11AD`. Der lokale Modellversuch lief im vorangegangenen, funktional gleichen Entwicklungsstand mit `C6C8903F382A68CEDD2E12A14721A69DA108B7FB64FDBE83CF993989A7874C18`. Die erste Modellantwort im früheren Build blieb unvollständig. Die App hat die Übernahme abgelehnt. Nach Beschränkung der Antwort auf die tatsächlich benötigten Felder ordnete das lokale Modell Qwen3.5-9B unter dem Namen `kionov-local` den Satz in 47,82 s zu.

> Bitte spiegle meine Auswahl als Kopie. Die Achse soll 87 Grad haben. Der Bezugspunkt liegt auf der Waagrechten bei 18 m und auf der Senkrechten bei 4,25 m.

Die Prüfprozedur vergleicht den kompletten Vorschlag zunächst mit der direkten Eingabe. Beide Wege führen zur gleichen Kopie. Anschließend wird die Achse von 87° auf 83,5° geändert. Erst nach dieser Korrektur werden vier Wände und vier Öffnungen in einem Schritt angelegt. Der lokale Sprachtest verwendete Text. Mikrofon, ChatGPT-Anmeldung und ein externes Modell sind darin nicht enthalten.

## Acht Modellstände

| Stand | Veränderung | Geschrieben | Entfernt |
|---|---|---:|---:|
| 1 | Wohnhaus vor der Bearbeitung | 116 | 0 |
| 2 | Gruppe als Kopie spiegeln | 8 | 0 |
| 3 | Kopie zurücknehmen | 0 | 8 |
| 4 | Kopie erneut herstellen | 8 | 0 |
| 5 | Kopie um −16,5° drehen | 8 | 0 |
| 6 | Wand #122 nach 500 mm trennen | 3 | 0 |
| 7 | Ende um 450 mm verlängern | 3 | 0 |
| 8 | Stirnseite 650 mm strecken | 6 | 0 |

Die Kontrolle liest die SQLite-Datei separat. Sie prüft die Inhaltswerte der Rücknahme und Wiederholung, die Kette der Revisionen, die eindeutigen Kennungen und die Zuordnung der Öffnungen. Die Teilung durch Fenster #125 bei 2,40 m bleibt gesperrt. Die Summe der beiden Wandstücke entspricht dem Volumen vor der Teilung von **4,88736 m³**. Beim letzten Stand enthält das Haus 125 Objekte. Auch eine weitere Verschiebung der gespiegelten Tür um 125 mm erhält ihre Orientierung.

[Pruefen.py](Pruefen.py) liest die fünf Modellstände jeweils als IFC4, SVG und DXF. IfcOpenShell 0.8.5 prüft das Schema einschließlich EXPRESS-Regeln, die Zuordnung von Wand und Öffnung und den Volumenkörper. ezdxf 1.4.5 prüft die DXF-Dateien einschließlich ihrer Kreisbögen. Über alle fünf Stände wurden 43 Türschwenkbögen verglichen. Beim Vergleich von Türspitzen und Achsen beträgt die größte rechnerische Abweichung **1,78 × 10⁻¹⁵ m**. Das ist eine Kontrolle derselben synthetischen Koordinaten. Sie sagt nichts über die Genauigkeit eines Aufmaßes aus.

## Terrasse und Bedienung

Bei der Rundung mit 420 mm Radius verliert die 240 mm starke Platte rund **0,009085 m³**. Der Sollwert folgt aus `0,24 × 0,42² × (1 − π/4)`. Der neue Bogen berührt beide Schenkel tangential. Der zweite Schritt trennt eine kubische Kante nach 820 mm Weg. Eine getrennte Rechnung kontrolliert den Abstand und 101 Kurvenpunkte. Durch die Teilung bleibt das Volumen erhalten.

**753 (46 Aufmaß, 37 Geometrie, 670 Anwendung) Rust-Tests** im optimierten Lauf bestanden. Im Menütest über die echte egui-Oberfläche wurden Suche, Wahl der Gruppe, Verwerfen, Korrigieren, Übernahme, unzulässige Teilung und Rücknahme bei 1440 × 900, 1280 × 720 und 720 × 640 durchlaufen. Alle sieben Windows-Fensterläufe erzeugten jeweils 109 Ansichten. Die 763 Aufnahmen belegen den vollständigen Durchlauf. Visuell geprüft wurde eine Auswahl, darunter Spiegelachse (`0.9.9-Anbau-02/1440-100-Spiegelachse.png`, lokal), Freigabe (`0.9.9-Anbau-02/1280-Spiegelpruefung.png`, lokal) und Teilung (`0.9.9-Anbau-02/720-Teilpunkt.png`, lokal). Die Maßlinien der ursprünglichen Geometrie fallen bei der Spiegelung zu blass aus. Die Korrektur wird separat im folgenden Build geprüft.

Die aus den Änderungen abgeleiteten Raumbezüge, das Dach und die Geschossdecken sind vor einer Nutzung als zusammenhängender Bauentwurf gesondert zu prüfen. Der Prüfstand gibt weder Gründung und Tragwerk noch die Lage auf dem Grundstück frei. Eine unabhängige Übernahme in Allplan oder Revit sowie Linux- und Grat-Bedienproben bleiben offen.
