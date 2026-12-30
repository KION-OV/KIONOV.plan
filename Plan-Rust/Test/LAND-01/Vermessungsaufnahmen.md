# LAND-01 · Vermessungsaufnahmen und Höhenbezug

Stand 30. Dezember 2026 · [Handrechnung](Handrechnung.md) · [Beispieldaten](Aufnahmen/) · [Modell](../../src/gelaende/aufnahmen.rs) · [Vergleich](../../src/gelaende/aufnahmen/abgleich.rs) · [Tests](../../src/gelaende/aufnahmen/tests.rs)

## Ablauf

1. „Standort“ öffnen, „Kataster und OSM“, Reiter „Aufnahmen“. Eine Vermessungsdatei einlesen.
2. Die Quelle bleibt unverändert und trägt Dateiname, Prüfsumme, Messdatum und Meldungen. Art, Achsen, Einheit, Lagebezug, Höhensystem, Höhenversatz und Genauigkeit stehen getrennt davon in der Zuordnung.
3. PLAN vergleicht die Aufnahme mit allen anderen und mit dem heutigen Gelände. Die Karte zeigt den Höhenunterschied je Punkt.
4. Erst danach wird die Aufnahme zum Gelände. Bei vertauschten Achsen, falscher Einheit oder verschiedenen Höhensystemen ist die Übernahme gesperrt. Bei einem Höhenversatz verlangt sie eine Begründung.

Jeder Schritt ist genau ein Rücknahmeschritt. Der KI-Agent verwendet mit dem Fachauftrag „Vermessungsaufnahmen“ dieselbe Operation. Er sieht keine Koordinaten und liest keine Dateien ein.

## Formate

| Format | Gelesen wird |
|---|---|
| CSV und TXT mit Kopfzeile | Nummer, Ost, Nord, Höhe, Genauigkeit, GNSS-Lösung, Code sowie Lagebezug, Höhenbezug, Einheit und Messdatum aus den Kopfangaben |
| Leica GSI-8 und GSI-16 | fertige Koordinaten, keine Richtungen und Strecken |
| LandXML | Fläche, Vermessungspunkte, Lagebezug und Höhensystem |
| DXF, XYZ, ASC | wie bisher bei „Gelände öffnen“, Raster werden auf das Grundstück zugeschnitten |
| E57, LAS, LAZ, PLY, große XYZ | Punktwolke, je Zelle bleibt ein gemessener Punkt mit mittlerer Höhe |

## Wie der Vergleich entscheidet

Gleiche Punktnummern am selben Ort werden direkt verglichen, sonst liegt die eine Aufnahme als Fläche unter den Punkten der anderen. Versatz ist der Median der Höhenunterschiede, Streuung der Median der Abstände dazu. Die Grenze ist das Dreifache der gemeinsamen Standardabweichung, mindestens 10 mm bei gleichen Nummern und 100 mm über einer Fläche. Passen die Höhen nicht, prüft PLAN, ob vertauschte Achsen oder eine andere Einheit den Unterschied erklären. Es schlägt die Berichtigung vor und wendet sie nicht selbst an.

## Schnitte und Ansichten

Ausführungsschnitte und Ansichten zeigen das übernommene Gelände. Ihre Zeichnung ist unverändert. Fehlt eine Angabe, steht der Grund auf der Liste der offenen Punkte: keine Geländehöhen, Aufnahme noch nicht übernommen oder ±0,00 ohne absolute Höhe.

## Prüfung

Am 30. Dezember 2026 liefen auf einem Linux-Baurechner die Tests der berührten Bereiche Gelände, Grundstück, Fachaufträge, Ausführungsschnitte und Fensterprobe. Alle 273 bestanden. 15 davon prüfen die Aufnahmen, ein weiterer das Gelände in Schnitt und Ansicht. Der vollständige Testlauf aller Pakete gehört nicht dazu.

| Fall | Erwartung aus der Handrechnung | Ergebnis |
|---|---|---|
| GNSS gegen Tachymeter | Versatz 0, Streuung 3 mm | erreicht, Übernahme möglich |
| GNSS um 0,300 m höher | +300 mm, Streuung 3 mm | Höhenversatz genannt, Übernahme nur mit Begründung |
| Ost und Nord vertauscht | nach dem Tauschen 0 und 3 mm | gesperrt, Tauschen vorgeschlagen |
| beide Fehler zugleich | nach dem Tauschen +300 mm | beide Fehler genannt |
| GNSS gegen Festpunkte | +2 mm, Streuung 2 mm, Grenze 45,4 mm | erreicht |
| GNSS um 0,300 m höher gegen Festpunkte | +302 mm | Höhenversatz genannt |
| Achsen in örtlichen Koordinaten vertauscht | Streuung 340 mm an der falschen Stelle | gesperrt, Tauschen vorgeschlagen |
| Werte in Millimetern | nach der Zuordnung wie im ersten Fall | gesperrt, Millimeter vorgeschlagen |
| Schnitt bei x = 1,80 | −0,280 und −0,520 m über ±0,00 | erreicht |

Geprüft sind außerdem die Leser für CSV, GSI, LandXML, Raster und XYZ-Punktwolke, Speichern und Öffnen, die Rücknahme der Übernahme und der Weg über den KI-Agenten.

Die ersten beiden Läufe deckten Fehler im Programm auf. Der Vergleich bildete aus Punktlisten keine Fläche, der Lagebezug ließ sich nach der Auswahl nicht zurücklesen, und eine Vergleichsaufnahme in Millimetern erschien als Höhenversatz. Die Fehler sind behoben. Die Sollwerte blieben unverändert, der letzte Fall kam in der Handrechnung hinzu.

Nicht geprüft sind die Bedienung am Bildschirm, die beiden neuen Bilder der Fensterprobe mit dem Auge, der Bau unter Windows sowie E57, LAS, LAZ und PLY auf dem neuen Weg.

## Grenzen

- PLAN rechnet Höhensysteme nicht ineinander um. Ein Versatz braucht einen Beleg.
- Rohmessungen auswerten und Punktwolken von Bewuchs und Gebäuden bereinigen bleibt Aufgabe der Vermessung und von SURVEY. Eine direkte Übergabe aus SURVEY gibt es noch nicht, der Weg führt über die Datei.
- Koordinaten in Grad werden für Aufnahmen abgelehnt.
- Bei gleichem Gefälle in beide Richtungen lassen sich vertauschte örtliche Achsen aus den Höhen nicht erkennen. PLAN weist darauf hin.
- Alle Prüfdaten sind synthetisch. Eine Abnahme mit echten Dateien eines Vermessungsbüros und die unabhängige fachliche Prüfung stehen aus.
