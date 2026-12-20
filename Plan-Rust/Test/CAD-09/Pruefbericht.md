# CAD-09 · Durchbruch und Bezugsgeometrie

**Arbeitsprobe für die Planung.** Geführt wurde eine schräge Extrusion durch zwei zusätzlich modellierte Decken mit jeweils einem bestehenden Loch. Die Platten stehen auf den Bezugshöhen des bewohnten Teils neben dem Anbau. Sämtliche Eingaben sind synthetisch. Die Probe belegt weder eine bauliche Genehmigung noch einen Standsicherheitsnachweis. [Anleitung](Verschneiden.md) · Prüfprojekt (`0.9.9-Schacht-02/Durchbruch.kplan`, lokal) · Ansicht (`0.9.9-Schacht-02/1440-100-Schacht.png`, lokal)

## Was wurde geprüft?

| Prüfschritt | Ergebnis |
|---|---|
| Eigener Rust-Kern | Geschlossene, gerichtete Flächen und eindeutige Randkanten für Differenz, Schnitt und Vereinigung. Auch leeres Ergebnis, Löcher, getrennte Teile und eingeschlossener Hohlraum sind Testfälle. |
| Kontakt und Genauigkeit | Punkt- und Kantenberührung, deckungsgleiche Fläche, dünne Überschneidung von 0,002 mm und große Weltkoordinaten separat geprüft. |
| Schrägschnitte | 96 Paare gedrehter, unterschiedlich geneigter Prismen in beiden Reihenfolgen mit drei Operationen und je sieben Schnittlagen. 4.032 Vergleiche mit einer separaten ebenen Schnittrechnung. |
| Projektdatei | Sieben Schreibstände in SQLite mit Öffnen und Vergleichen. Die 116 ursprünglichen Zeichnungsobjekte bleiben unverändert. Profile und Verknüpfungen gehören zum Projektbestand. Keine Kopie einer Decke für das Werkzeug. |
| Kantenbezug | Die Oberkante des ersten Werkzeugrands wächst von 1,20 auf 1,50 m. Wechsel der zugrunde liegenden Konturstruktur wird geprüft. Änderungen an Profil oder Werkzeug erzwingen eine neue Prüfung. |
| Darstellung und Ausgabe | EG (`0.9.9-Schacht-02/1280-Deckenloch.png`, lokal), Schnitt (`0.9.9-Schacht-02/1280-Hochschnitt.png`, lokal), Kante (`0.9.9-Schacht-02/720-Schachtkante.png`, lokal) und Freigabe (`0.9.9-Schacht-02/1280-Schachtpruefung.png`, lokal). Zwei interaktive Formen, CSV, vier SVG, zwei OBJ mit richtiger Orientierung und IFC4 in drei Ständen. |
| Fremdleser | IfcOpenShell 0.8.5 prüft Schema und EXPRESS-Regeln. Nettovolumina aus der gelesenen Geometrie, unveränderte Kennungen und Geschosszuordnung kontrolliert. Die freigestellten Zieldecken sind IfcSlab, das Hilfsvolumen entfällt. Mit Öffnung (`0.9.9-Schacht-02/Eingesetzt.ifc`, lokal) · Breiter (`0.9.9-Schacht-02/Verbreitert.ifc`, lokal) · Gelöst (`0.9.9-Schacht-02/Geloest.ifc`, lokal) |

## Sollwerte und unabhängige Gegenrechnung

Der Schnitt einer schrägen Extrusion mit einer waagrechten Ebene ist eine Verschiebung der Grundfigur. Für die Lage in Höhe z verschiebt sich der Querschnitt gegenüber dem Start um (z + 0,60 m) / 4,53 m mal (1,20 m, 0,50 m) zuzüglich des eingestellten Versatzes. Die Steigung ändert die erzeugte Laibungsfläche. Das herausgeschnittene Volumen folgt bei durchgehend im Material liegendem Schacht aus Querschnitt mal Plattendicke.

| Querschnitt | Fläche je Platte | Volumen EG | Volumen OG | Gesamt |
|---|---:|---:|---:|---:|
| Vorher, nur Treppenloch | 66,76 m² | 17,3576 m³ | 14,6872 m³ | 32,0448 m³ |
| 1,20 × 0,80 m | 65,80 m² | 17,1080 m³ | 14,4760 m³ | 31,5840 m³ |
| 1,50 × 0,80 m | 65,56 m² | 17,0456 m³ | 14,4232 m³ | 31,4688 m³ |

Das [Prüfskript](Pruefen.py) liest die gespeicherten Zustände, IFC-, SVG-, OBJ- und Mengendateien ohne den Rust-Kern. Es prüft außerdem Lage, Neigung, Randflächen und geschlossene Hüllen des gespeicherten Ergebnisses. Messwerte (`0.9.9-Schacht-02/Gegenprobe.json`, lokal) · Schrittfolge (`0.9.9-Schacht-02/Schritte.json`, lokal) · Änderung in 3D (`0.9.9-Schacht-02/Verbreitert.obj`, lokal)

## Bedienung und Agent

Ein direkter Auftrag setzt X auf +240 mm, Y auf −80 mm und Z auf 0 mm. Im Gegenlauf ordnete das lokale Sprachmodell Qwen3.5-9B über den lokalen Dienst „kionov-local“ die drei Angaben aus einem frei formulierten Satz am Rechner zu. Laufzeit des Agentenabschnitts im Entwicklungsprogramm rund 75,74 s. Beide Wege ließen sich vor der Übernahme auf +320 mm in X korrigieren. Sie lieferten dieselben Materialmengen wie die manuelle Einstellung. Das Sprachmodell erhielt keine Schreibberechtigung. Der Test umfasst auch das Verwerfen, geänderte Auswahl und nachträglich veränderte Geometrie.

Lokaler KI-Auftrag (`0.9.9-Lokal-01/Schritte.json`, lokal) · Gegenrechnung (`0.9.9-Lokal-01/Gegenprobe.json`, lokal) · Zurückgewiesener Versatz (`0.9.9-Schacht-02/720-Schachtfehler.png`, lokal)

## Versionen und Reichweite

Der Windows-Build **0.9.9-Verschneidung** mit SHA-256 `7BC9AC45B0A8E14543C36F092B0D6D208A1E1E94A89CD419BE7416EB77E8CE92` bestand 777 optimierte Rust-Tests und die Fensterprobe mit 118 Motiven für sieben Einstellungen. Der freigelegte Körper war im Editor und in der Ausgabe korrekt. Die allgemeine Hausansicht übernahm beim Kopieren der Darstellungsdaten die Profile ohne deren Verknüpfung. Deshalb ist für die Hausansicht der nachfolgende Stand erforderlich.

Im nachfolgenden Entwicklungsstand **Massgriff-1** wurde die Verknüpfung in die Vorschau des Hauses übernommen. Die zusätzliche Prüfung vergleicht die vollständigen Dreieckskoordinaten der Hausansicht und des aktiven Geschosses mit der Geometrie der freigelegten Platten, auch nach erneutem Öffnen. Protokoll (`0.9.9-Schacht-03/Schritte.json`, lokal) mit 544 Dreiecken für beide Platten am gesamten Haus, darunter 36 am neuen Ausschnitt. Im EG sind es 268 Dreiecke, darunter 20 am Ausschnitt. Die unabhängige Auswertung (`0.9.9-Schacht-03/Gegenprobe.json`, lokal) ergibt erneut 31,5840 und 31,4688 m³. Die spätere Windows-Ausgabe mit Bauteilgriffen enthält diese Korrektur.

Grenzen gelten für Profile mit geraden Kanten, höchstens 16 Ziele und ein Werkzeug. Bei der Vereinigung ist es ein Ziel. Innenkonturen sind erlaubt. Eine automatische Folge beliebig vieler boolescher Operationen, gekrümmte Mantelflächen und der Eingriff in die regulären Standardplatten sind offen. Die Berechnung verwendet Gleitkommazahlen und maßstabsabhängige Toleranzen. Bei uneindeutigem Rand oder zu hoher Komplexität wird der Vorgang abgebrochen. Die Prüfung umfasst keine Herstellerprogramme, fremde Gebäudedaten oder reale Eingriffsgenehmigungen.
