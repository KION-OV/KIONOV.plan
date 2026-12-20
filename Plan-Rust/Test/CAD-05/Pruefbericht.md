# CAD-05 · Linien, Bögen, Splines und Profile

**Ergebnis** · Der lokale Prototyp hat die Abnahme für ebene Profile bestanden. Das Referenzprojekt ist synthetisch. Die Nische ist eine eigenständige Konstruktionsgeometrie auf dem Erdgeschoss.

[Anleitung](Profile.md) · Bearbeitbares Projekt (`0.9.9-Kontur-03/Nische.kplan`, lokal) · SVG (`0.9.9-Kontur-03/Nische.svg`, lokal) · DXF (`0.9.9-Kontur-03/Nische.dxf`, lokal) · Messdaten (`0.9.9-Kontur-03/Kontrolle.json`, lokal) · Auftrag mit Korrektur (`0.9.9-Lokal-01/Mit-Auftrag.kplan`, lokal)

![Bearbeitbare Nische](0.9.9-Kontur-03/1440-100-Profil.png)

## Was wir gerechnet haben

Der Außenrand enthält neun gerade Kanten, einen Halbkreis und eine kubische Bézierkurve. Der Abzug besteht aus zwei Halbkreisen. Die Grundfläche von 6 × 5 m verkleinert sich um eine Rechtecknische von 1 × 0,60 m. Rechts kommt ein Halbkreis von 1 m Radius hinzu, unten eine Kurve mit zwei Griffen. Der Schacht hat 0,65 m Radius.

Die Kurve verläuft von (4, 5) nach (2, 5) mit X = 4 − 2 t und Y = 5 + 3 t (1 − t). Der Integralbeitrag gegenüber der geraden Sehne ist 2 ∫₀¹ 3 t (1 − t) dt = 1 m². Die Fläche ergibt sich damit direkt als 30 − 0,60 + π / 2 + 1 − π × 0,65².

| Größe | Rust | Unabhängig |
|---|---:|---:|
| Nettofläche in m² | 30,643473430653 | 30,643473425436 |
| Gesamtlänge inkl. Öffnung in m | 29,024947552513 | 29,024947539894 |
| Fläche nach Versetzen des Bogenpunkts um 250 mm in m² | 31,180513480689 | 31,180513470079 |
| Schwerpunkt in m | 3,248222 / 2,595585 | 3,248222 / 2,595585 |

Die Gegenprobe in [Pruefen.py](Pruefen.py) rekonstruiert aus den gespeicherten Werten je 65.547 Punkte. Sie prüft beide Geometrien mit der Polygonformel. Der Rust-Kern integriert Fläche und Momente analytisch und bestimmt die Länge einer kubischen Kurve mit adaptiver Quadratur. Bei 0,5, 15 und 200 mm Sehnenfehler enthält der gezeichnete Außenrand 138, 36 beziehungsweise 18 Punkte. Die fachlichen Werte bleiben gleich. Ein offener Umriss, ein Selbstschnitt und eine berührende Innenkontur bestehen die Flächenprüfung nicht.

## Speichern, prüfen und zurücknehmen

Über die normale Dateifunktion wurde das Wohnhaus mit Profil als KPLAN gespeichert und neu geöffnet. Anschließend wurde die Bogenmitte von X = 7.000 auf X = 7.250 mm verschoben und in dieselbe Datei geschrieben. Revision 3 stellt den ersten Stand wieder her. Die SQLite-Gegenprobe hat die Datenbankintegrität, die Verkettung und die Zahl der neu geschriebenen Bauteilzeilen geprüft. Die 116 ursprünglichen Bauteile wurden in Revision 1 gespeichert. In Revision 2 und 3 wurde jeweils nur das Projektbuch mit den Profiländerungen aktualisiert, keine Bauteilzeile. Ein wiederholtes Anwenden derselben Freigabe wurde gesperrt.

Eine frühere Prüfroutine übernahm nur die Modellinhalte. Der Schutz vor versehentlichem Überschreiben hat das erneute Speichern zu Recht abgelehnt. Die Prüfroutine nutzt jetzt den tatsächlichen Dateieinstieg mit Revisionsbindung.

## Austausch in unabhängigen Anwendungen

- [DXF-Leser](DXF.py) mit ezdxf 1.4.5 hat die Datei als AC1015 in Metern (`0.9.9-Kontur-03/DXF-Leser.json`, lokal) ohne Fehler oder Reparatur gelesen. Neun LINE, drei ARC und eine kubische SPLINE, getrennt auf zwei Ebenen. Der Leser hat 13.260 Punkte ausgewertet und 30,643473431816 m² netto ermittelt.
- [SVG im Browser](SVG.cjs) mit Chromium 147 (`0.9.9-Kontur-03/SVG-Browser.json`, lokal) hat bei neun Punkten die Füllung innerhalb und außerhalb der Ränder, die Ausdehnung von 7 × 5,75 m, die Bogenmitte und die gerade noch sichtbaren schmalen Bereiche geprüft. Die Längenfunktion des Browsers liefert einen Näherungswert von 29,02597 m. Es gab keine externen Anfragen.
- Die Plausibilitätsprüfung bezieht sich auf diese Nische. Ein erfolgreicher Import einschließlich weiterer Objekte und Maßbezüge in Revit, Allplan oder eine andere Fachanwendung ist weiterhin offen.

## Lokaler Modellauftrag

Mit dem getrennten Lauf für freie Sprache (`0.9.9-Lokal-01/Kontrolle.json`, lokal) hat der lokale Dienst über sein Modellprofil `kionov-local` die Zielwerte eines Rechtecks mit Schacht in **85,941 s** zugeordnet. Die Vergleichsgeometrie von Hand ist ein 6.000 × 5.000 mm großes Rechteck am Ursprung mit dem 1.300-mm-Schacht um (2.000, 2.000) mm. Der angenommene Vorschlag entsprach vor der Korrektur dieser Geometrie. Ein nachträglich auf X = 6.100 mm gesetzter Eckpunkt blieb zusammen mit dem ursprünglichen Auftrag gespeichert. Eine Rücknahme entfernte den zweiten Entwurf vollständig.

Der Dienst erhielt nur den synthetischen Satz. Der separate Prüflauf prüft keine Spracherkennung und keinen Kontozugang. Die Zuordnung von Zahlen zu Achsen und Maßen braucht weiterhin eine Sichtkontrolle. Die Anwendung prüft auf fehlende und zusätzliche Werte sowie die Gültigkeit der Kontur.

## Version und Wiederholung

| Build | SHA-256 |
|---|---|
| KIONOV-plan-0.9.9-Profile.exe, optimiert | `DCA05D37E15678F18355758643D3120F94CC06D07F0E2ACF49354083F7CF5086` |
| Nische-2, lokaler Modellauftrag vor Optimierung | `DEE9555CE7C6134131259E6243BD192F65AB2AD5346FDAA73001B6A6E1AB983F` |

Die optimierte Version bestand 46 Tests im Aufmaßkern, 13 im Geometriekern und 618 in der Anwendung. Die sieben Windows-Durchläufe bei 720, 1.024, 1.280 und 1.440 logischen Pixeln mit verschiedenen Skalierungen erzeugten jeweils 77 Bilder. Geprüfte Stichproben zeigen Auftragsprüfung (`0.9.9-Kontur-03/720-Profilauftrag.png`, lokal), Freigabe (`0.9.9-Kontur-03/720-Profilpruefung.png`, lokal) und Grundriss (`0.9.9-Kontur-03/1280-ProfilImPlan.png`, lokal). Auf dem schmalen Bildschirm lagen zuvor zwei Schaltflächen teilweise außerhalb des Inhalts. Sie stehen jetzt fest im Fußbereich. Ein eigener Fensterlauf unter Linux und in Grat bleibt offen.

Aus dem Entwicklungsordner laufen die Proben mit `--profil-test` beziehungsweise `--profil-ki-test`. Die Tests erzeugen einzelne Unterordner. Die Gegenrechnungen starten über `python Test/CAD-05/Pruefen.py Kontur`, `python Test/CAD-05/Pruefen.py Lokal`, `python Test/CAD-05/DXF.py` und `node Test/CAD-05/SVG.cjs`. Der unabhängige DXF-Test nutzt das lokale Testverzeichnis mit ezdxf, NumPy und Hilfsbibliotheken. Der SVG-Test verwendet das vorhandene Playwright. Beide bleiben außerhalb der ausgelieferten CAD-Anwendung.
