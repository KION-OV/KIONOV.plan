# Freies Gelände, Baugrund und mehrere Baugruben

14. Dezember 2026 · [Roadmap](../../Roadmap.md) · [Erster Prüffall am Hang](Pruefbericht.md) · [Modell](../../src/gelaende/erdarbeit/hanghaus/formen.rs) · [Geländeschnitt](../../src/gelaende/erdarbeit/hanghaus/formen/grube.rs)

Der folgende Bericht hält den damaligen Stand fest. Die [Folgeprüfung am Hang](../LAND-07/Bauphasen.md) ergänzt freie Grubensohlen, Bauphasen, interpolierte Bodenschichten und die rechnerische Vorprüfung einer Flanke.

## Den Hof ausprobieren

Im Startfenster **Wohnhaus am Hang** wählen. Rechts im Modell auf **Gelände in 3D bearbeiten** und anschließend im Bereich **Höhenpunkt** auf **Hof mit zwei Gruben** klicken. Die Vorlage ersetzt die aktuelle Vorschau. Die beiden Gruben lassen sich über **Auswahl 1 / 2** einzeln bearbeiten. Am Höhenbezug 640,00 m zeigt die synthetische Studie folgende Werte.

| Größe | Ergebnis |
|---|---:|
| Abtrag für das Endgelände | 152,16 m³ |
| Auftrag für das Endgelände | 49,05 m³ |
| Überschuss vor dem Aushub | 103,11 m³ |
| Grube 1 | 511,26 m³ |
| Grube 2 | 6,88 m³ |
| Aushub beider Gruben | 518,14 m³ |
| Sohlenfläche gesamt | 121,00 m² |
| Eingriffsfläche gesamt | 232,80 m² |

Die Abtrags- und Auftragsbilanz vergleicht Planung und Bestand. Beide Baugruben beziehen sich auf das geplante Endgelände. Ihr Aushub ist separat ausgewiesen. Für jede weitere Grube vergleicht der Kern den Einzelaushub mit dem zusätzlichen Volumen im bereits angeschnittenen Modell. Bei einer Überschneidung über der numerischen Toleranz von 0,000001 m³ sperrt der Editor die Übernahme. Die letzte gültige Oberfläche bleibt sichtbar.

Unter **Baugrund** steht B1 bei X 6 m und Y 4 m. Das synthetische Profil enthält Oberboden, Kies und Schluff. Die angenommene Messung liegt 1,60 m unter der Bestandsoberfläche von 639,80 m. Daraus ergeben sich 638,20 m und damit 1,60 m über der ersten Sohle. Der Vergleich gilt ausschließlich an dieser Stelle. Die Software interpoliert zwischen Bohrungen keinen Grundwasserstand.

**Änderungen prüfen** zeigt die geänderten Parameter. **Korrigieren** führt zur Bearbeitung zurück. **Gelände übernehmen** schreibt einen gemeinsamen Modellschritt. Strg+Z nimmt ihn zurück. Erst die Dateiaktion **Speichern** sichert den übernommenen Stand in einer `.kplan`-Datei. Eine fachliche Freigabe wird dadurch nicht erteilt.

## Ein eigenes Grundstück bearbeiten

1. Im Bereich **Grundstück** die Gelände-CSV öffnen, den Messbezug kontrollieren und den Bestand übernehmen. Zum Test eignet sich der [L-förmige Hof](L-Hof.csv). Er hat eine einspringende Ecke und 1.220 m² Fläche. Am besten mit einem leeren Projekt beginnen. Das Ersetzen eines bestehenden Grundstücks entfernt dessen Erdarbeiten einschließlich Formen und Bohrprofilen aus dem aktuellen Modellstand.
2. Im Standortdialog **In 3D bearbeiten** wählen oder über Strg+K **Gelände in 3D bearbeiten** suchen. Der Editor übernimmt die Ausdehnung und Höhenlage des vorhandenen Planungsnetzes oder des Bestands. Falls ein Planum vorliegt, bleibt es mit seinem ursprünglichen Auftrag als Ausgangsbasis hinterlegt.
3. Unter **Höhenpunkt → Neuen Punkt setzen** auf eine Dreiecksfläche klicken. X, Y und die interpolierte Ausgangshöhe lassen sich bei neuen Punkten numerisch korrigieren. Den Versatz über den Griff oder in Zentimetern ändern. Punkte auf der Grenze bleiben fixiert. Der unveränderte Messdatensatz bleibt getrennt.
4. Unter **Bruchkante** zwei Punkte nacheinander anklicken. Die neue Linie erzwingt die Kante im Netz. Falls sich zwei Kanten kreuzen, zuerst am Schnitt einen gemeinsamen Punkt anlegen. Importierte Kanten bleiben erhalten. Nur im H1-Beispiel entfallen bei der ersten eigenen Kante die künstlichen Hilfslinien des Rasters.
5. Unter **Böschung** zwei innere Punkte als gegenüberliegende Ecken verwenden. Die Neigung gilt entlang X oder Y. Die Rechtecke dürfen keine Höhenpunkte gemeinsam beanspruchen. Das Netz verbindet die geänderten Koten. Einzelne Versätze wirken danach.
6. Unter **Stützmauer** die Endpunkte der Achse ziehen oder Koordinaten eingeben. Die vollständige Breite muss innerhalb des Grundstücks liegen. Unter **Baugrube** die Sohle verschieben und die Abmessungen festlegen. Beim eigenen Grundstück übernimmt der Editor beim Anlegen die interpolierte Höhe am Mittelpunkt als festen Bezug. Liegt der anfängliche Mittelpunkt außerhalb des Netzes, ist die Mitte des Höhenbereichs vorbelegt. Bezug und tatsächliche Sohlhöhe vor der Übernahme kontrollieren.
7. Unter **Baugrund** die Lage, Quelle, das Messdatum und die Schichten mit zunehmender Unterkantentiefe eintragen. Das Datum ist ein Textfeld. Bei fehlender Messung bleibt der Wasserstand unbekannt. Die Bezugshöhe für das Wasser kommt aus dem Bestand.

### Lokales CSV-Format

Die Eingabe verwendet Meter, X nach rechts, Y nach unten und Z nach oben. Ein Punkt beginnt mit `P`, eine Bruchkante mit `B` und der Grenzring mit `G`. Die Kennungen der Grenzpunkte stehen in Umlaufrichtung, der erste Punkt wird am Ende nicht wiederholt. Ein einzelner Ring darf konkav sein. Das Beispiel enthält keine amtliche Georeferenzierung.

## Prüfumfang und Grenzen

- [Modelltests](../../src/gelaende/erdarbeit/hanghaus/formen/tests.rs) prüfen zwei Böschungen, zwei Mauern, eine erzwungene Kante, ein Bohrprofil, korrigierte Höhen und die unveränderten Messpunkte am L-Hof. Sie speichern die Kombination in einer temporären Projektdatei, öffnen sie erneut und prüfen die Rücknahme. Die alte Darstellung mit einzelnen Formen wird als JSON-Testdatensatz eingelesen.
- Auf der ebenen Fläche beträgt das analytische Volumen je Grube bei 8 × 6 m Sohle, 2 m Tiefe und 0,50 m Ausladung je Höhenmeter 126⅔ m³. Zwei getrennte Gruben ergeben 253⅓ m³. Überlappende Gruben, eine Grube über der einspringenden Ecke, eine über die Grenze führende Mauer, eine kreuzende Bruchkante und eine falsche Schichtfolge müssen scheitern.
- Der [Zeigertest](../../src/gelaende/erdarbeit/hanghaus/formen/ansicht.rs) setzt zwei freie Punkte mit Mausereignissen und verbindet sie zu einer Bruchkante. Die [Einstiegstests](../../src/einstieg.rs) öffnen die Hofvorlage bei 1440 × 900, 1280 × 720 und 720 × 640, wechseln die Werkzeuge und prüfen Übernahme, Rücknahme und Wiederholen.

### Ergebnisse am 14. Dezember 2026

- Die [Gegenrechnung für den L-Hof](L-Hof.cjs) liest die CSV-Datei separat, prüft die Fläche des Polygons und ermittelt den Aushub über ein 1-cm-Raster. Mit `node Test/LAND-02/L-Hof.cjs` im Verzeichnis Plan-Rust ergaben sich 253,3336 m³ für zwei getrennte Gruben. Nach dem Verschieben der zweiten Grube auf X 119 m ergeben sich nur noch 249,5002 m³ gemeinsamer Eingriff. Der Editor blockiert diese Überschneidung. Er verrechnet die beiden Gruben in diesem Fall nicht.
- Der abschließende Durchlauf mit `cargo test --workspace --locked --offline -- --test-threads=3` bestand unter Windows im Entwicklungsprofil alle 879 Rust-Tests. Davon entfallen 765 auf die Anwendung, 46 auf das Aufmaß, 18 auf die Bildverarbeitung und 50 auf den Geometriekern.
- Die gezielte Windows-Prüfung mit `cargo test --locked --offline -p kionov-plan -- hanghaus gelaende:: einstieg:: --test-threads=3` bestand alle 45 Tests. Darunter sind der Import der echten Testdatei über die Standortlogik, die getrennte Höhe einer Grube bei Projektnull 0 m und Gelände 35 m sowie die Wiederherstellung eines Planums.
- Windows wurde über das Startfenster bedient. Die gemeinsame Hofvorschau, die Grubenauswahl, der Gesamtwert von 518,14 m³ und die Schichten der Bohrung B1 mit dem örtlichen Wasservergleich waren sichtbar. Die Vorlage blieb unbestätigt. Der CSV-Dateiauswahldialog, der separate CMD-Aufruf, der optimierte Build, Linux und Grat wurden für diese Fassung nicht manuell geprüft.
- Die Offline-Roadmap bestand den Edge-Test mit fünf Breiten. Die Rechenproben für die ursprünglichen 81 Höhenlagen und die erste Hangvariante blieben unverändert.

### Noch ausstehende Praxisprüfung

Der Stand ist ein lokaler Vorentwurf. Pro Netz gelten die bisherigen Grenzen von 128 Punkten und 384 Bruchkanten. Die Studie unterstützt bis zu 32 Böschungen, 32 gerade Mauern, 16 achsparallele Gruben und 32 Bohrungen mit jeweils höchstens 32 Schichten. Die Mengen umfassen keine Verbau- oder Hinterfüllungsplanung. Die Darstellung sortiert Flächen nach Tiefe. Bei flachen Blickwinkeln können Überdeckungsfehler auftreten.

Offen bleiben insbesondere frei geformte Gruben, innere Aussparungen im Grundstück, durchgängige Bauphasen, Bodenklassen für die Mengenbilanz, räumliche Schichtmodelle, statische und geotechnische Nachweise sowie die unabhängige Fachabnahme. Der Hinweis auf die ausstehende Standsicherheitsprüfung ist ein fester Prüfhinweis. Die Software prüft und zertifiziert keine Gutachten. Es gab keine externe KI-Verarbeitung.
