# CAD NG 0.9.2 · Große Gebäude und lokale KI

12. Dezember 2026 · Windows x64 · AMD Ryzen 7 PRO 8840U mit Radeon 780M · 16 logische Prozessoren

Windows-Anwendung (`../../KIONOV-plan-0.9.2.exe`, lokal) · [Messwerte](Messwerte.md) · KI-Protokoll (`ki.json`, lokal) · Geometrieprüfung (`IFC-Geometrie.txt`, lokal) · [Offene Abnahmen](../../Freigabematrix.md)

## Selbst ausprobieren

1. Im Startfenster (`Start.png`, lokal) **Büropark** wählen. Das Modell hat acht Geschosse, 54.144 Objekte und 7.776 automatisch erkannte Räume. Der gleiche Befehl ist über Strg+K erreichbar.
2. In der Übersicht (`Uebersicht.png`, lokal) mit dem Mausrad zum ersten Flügel zoomen. Im Ausschnitt (`Ausschnitt.png`, lokal) ist Fenster 18 an der oberen Außenwand markiert. Unten „Verschiebe dieses Fenster um 12,5 cm nach rechts“ eingeben. Die direkte Vorschau ohne Sprachmodell zeigt das Ziel vor der Übernahme.
3. Über **Modell** das Raumbuch (`Raumbuch.png`, lokal) öffnen. Geschoss und Suchbegriff eingrenzen. Bei der Auswahl bleiben die ursprünglichen Bezüge erhalten. Die Liste zeichnet nur sichtbare Zeilen.
4. Zum Belastungstest über **Datei öffnen** das XXL-Modell (`Bueropark-xxl.json`, lokal) auswählen. Eine eigene Arbeitskopie außerhalb des Testordners speichern. Die Proben erzeugen die hier benannten Testdateien erneut.

## Was im größten Modell steckt

Die 107.904 Zeichnungsobjekte sind 46.464 Wände sowie jeweils 15.360 Fenster, Türen, Leuchten und Luftauslässe. Das aktive Geschoss enthält 13.488 Objekte. Jedes der acht Geschosse hat zwölf Flügel mit je zwei Büroreihen und einem 2,50 m breiten Mittelgang zwischen den Wandachsen. Die Leuchten und Auslässe sind mit den technischen Datensätzen verbunden. Das Prüfmuster verwendet wiederholte geradlinige Büros, durchgehende rechteckige Platten auch über den Zwischenräumen und keine vollständige Erschließungs- oder Anlagenplanung. Die Plattenfläche dient deshalb nicht als Sollwert für die Raumfläche.

**Flächenkontrolle je Geschoss.** Die 48 Randbüros messen innen jeweils 4,245 × 5,73 m. Dazu kommen 1.872 Büros mit 4,35 × 5,73 m sowie zwölf Flure mit 359,64 × 2,32 m. Zusammen sind das 57.840,4584 m². Die Prüfung verlangt für alle 1.932 Räume Innenkanten. Die Summe darf pro Geschoss höchstens 0,00001 m² vom mathematischen Sollwert des künstlichen Rasters abweichen. Diese Toleranz gilt ausschließlich für den Rechentest.

In allen vier Größen stimmen nach dem Speichern und erneuten Öffnen die vollständigen Projektdaten und sämtliche Geschossflächen. Eine [zweite Kontrolle in JavaScript](Gegenprobe.cjs) zählt Typen, prüft Bezugswände und Öffnungsgrenzen, ordnet alle Technikpunkte zu und vergleicht den dekodierten Inhalt mit der alten Version. Nur die jeweils neu erzeugte Projektkennung wurde für diesen Vergleich ausgelassen. Ergebnis (`Gegenprobe.json`, lokal)

## Messreihen auf demselben PC

Die Referenz (`Referenz-091/xxl.json`, lokal) ist eine lokale Kopie der 0.9.1-Quellen mit dem zusätzlichen Messprogramm. Ihr SHA-256-Wert lautet `B318390FF5F690945DFA00E1B71CFB4FC3393B17B6E9DE104F73B5B183BB8A1E`. Das Programm 0.9.2 hat die Prüfsumme `623F5E3F98808ADE07512170F1C0DF3BD8186DC67D6A75BA38AD18F383EC46D3`. Der Ausgangsstand erkannte bei mehr als 384 Wänden keine Räume. Die neue Erkennung prüft räumlich benachbarte Segmente. Schutzgrenzen für extrem viele Schnittpunkte und Überlagerungen bleiben bestehen.

| XXL · Median pro Reihe in ms | 0.9.1 | 0.9.2 · 1 (`Reihe-1/xxl.json`, lokal) | 0.9.2 · 2 (`Reihe-2/xxl.json`, lokal) | 0.9.2 · 3 (`Reihe-3/xxl.json`, lokal) |
| --- | ---: | ---: | ---: | ---: |
| Räume des aktiven Geschosses ermitteln | keine erkannt | 17,25 | 20,43 | 12,87 |
| Fang und Treffertest | 0,50 | 1,32 | 1,02 | 0,62 |
| Gezoomten Ausschnitt aufbereiten | 16,84 | 2,44 | 3,89 | 1,22 |
| Gesamten Grundriss aufbereiten | 56,50 | 63,05 | 43,86 | 43,24 |
| Fenster verschieben und zurücknehmen | 109,40 | 55,96 | 30,57 | 29,88 |
| Direkte Vorschau DE und IT einschließlich Verwerfen | entfällt | 25,69 | 16,60 | 14,85 |
| Projekt dekodieren und vergleichen | 350,70 | 253,02 | 228,81 | 186,82 |

Die [Messwerttabelle](Messwerte.md) zeigt den letzten Lauf für alle Größen. Jedes Verfahren hat einen Warmlauf. Die Zeiten zum Schwenken umfassen die Grundrissgeometrie samt CPU-Tessellierung bei 1.440 × 900 logischen Bildpunkten. Bedienleisten, Raumtexte, 3D-Vorschau, Grafiktreiber und Anzeige sind ausgeklammert. Kleine Symbole werden in der weit herausgezoomten Übersicht vereinfacht. Aus diesen Messungen lässt sich keine Bildrate für die komplette Anwendung ableiten. Die Systemlast schwankte. Ein zusätzlicher Lauf unter Last (`Unter-Last/xxl.json`, lokal) bleibt getrennt.

Die vollständige Übersicht ist weiterhin langsamer als ein Ausschnitt. Bei Verschieben und Rücknahme erreichte das 95. Perzentil im ersten XXL-Lauf 126,61 ms. Der Fangtest ist gegenüber der einzelnen Referenzmessung in allen drei Reihen langsamer. Das XXL-Projekt belegt mit kompakter JSON-Schreibweise 21.970.397 statt 56.958.529 Bytes. Das Dateilimit von 64 MiB bleibt bestehen.

## Echte Modellaufträge im XXL-Projekt

Die drei Modellaufträge (`ki.json`, lokal) liefen mit der lokalen Laufzeit auf dem PC. Sie nutzen die Anwendungsschritte zum Beauftragen, Prüfen und Entscheiden. Die Entscheidung wurde im Test automatisiert. Bei allen drei Fällen blieb das Ziel vor einer Freigabe vor Änderungen durch den Agenten geschützt. Die Messung schließt die Wartezeit und beim ersten Auftrag den Modellstart ein. Andere Prozesse, darunter zeitweise ein Compiler, belasteten das Gerät.

| Auftrag an Fenster 13.482 | Kontext | Ergebnis | Dauer |
| --- | --- | --- | ---: |
| Deutsch, 100 mm nach rechts | 24 Objekte, 3.337 Byte Nutzdaten | Exakte Verschiebung vorgeschlagen, anschließend verworfen | 252,4 s |
| Italienisch, 150 mm nach rechts | Fenster und Wand, 381 Byte | Währenddessen Fenster 4 von Hand um 125 mm nach links verschoben. Vorschlag auf 175 mm korrigiert, übernommen, neu dekodiert und getrennt zurückgenommen | 57,8 s |
| Deutsch, 200 mm nach rechts | Fenster und Wand, 378 Byte | Währenddessen dasselbe Fenster von Hand geändert. Die veraltete Antwort wurde vor der Vorschau verworfen. Die inhaltliche Richtigkeit der verworfenen Antwort wurde nicht bewertet | 22,9 s |

Der Vorablauf (`Vorab-092/ki.json`, lokal) benötigte 105,5, 46,9 und 15,3 Sekunden. Die Antwortlatenz bleibt für einfache Maßänderungen zu hoch. Deshalb erkennt die direkte Vorschau eindeutige Verschiebungen auf Deutsch und Italienisch ohne Modell. Für die Modellversuche wurde jeweils ausdrücklich die Operation „move“ angefordert. Der Test verlangt einen laufenden Modellauftrag und bricht ab, falls eine direkte Ausführung an die Stelle des Modellaufrufs tritt.

Während jeder Anfrage wurden 40 Treffer- und Ausschnittberechnungen ausgeführt. Die 95. Perzentile betrugen 5,78, 6,40 und 6,93 ms. Die beiden parallelen Handänderungen dauerten 84 und 82 ms. Die Stichproben decken den Beginn der Aufträge ab. Der Modellprozess belegte bei einer separaten Beobachtung rund 8 GiB Arbeitsspeicher. Er ist in den Speicherwerten des CAD-Prozesses nicht enthalten.

## IFC4 und Anwendungsgrenzen

Das mittlere Modell (`Bueropark-mittel.json`, lokal) wurde mit 10.176 Zeichnungsobjekten als IFC4-Datei (`Bueropark-mittel.ifc`, lokal) ausgegeben. Die Inventur (`IFC.json`, lokal) ergab 338.271 STEP-Einträge, 1.464 Räume, 4.416 Wände und 2.880 Öffnungen. Ein separater lokaler Geometrieprüfer (`../IFC-Geometrie/src/main.rs`, lokal) hat 11.649 von 11.649 Körpern mit 352.716 Dreiecken verarbeitet und bei 4.444 Sollwerten keine Auffälligkeit gemeldet. Der Prüfer unterstützt eine Teilmenge. Die Datei enthält dieselbe Geometrie wie der letzte Modelllauf, gehört aber zu einem eigenen synthetischen Testprojekt mit eigener Projektkennung.

Ein einzelner IFC-Export des XXL-Modells wurde nicht bestätigt. Die lokale IFC-Prüfung begrenzt die STEP-Einträge auf 700.000. Ein unabhängiger Import in Revit oder Allplan bleibt offen. Ebenso offen bleiben die Dauerleistung der 3D-Ansicht und Tests mit freigegebenen, unregelmäßig aufgebauten Büromodellen. Die drei KI-Fälle verwenden Text, kein Live-Mikrofon.

## Wiederholen

Ab dem Ordner Plan-Rust unter Windows mit der lokalen EXE. Die ersten beiden Befehle lesen die vorhandenen Ergebnisse. Der letzte Befehl erzeugt die synthetischen Projekte und Protokolle neu und startet die lokale KI. Vor eigenen Modelländerungen eine Kopie anlegen.

```powershell
.\Test\Campus\Pruefen.ps1 -MitModell
node .\Test\Campus\Gegenprobe.cjs
.\Test\Campus\Pruefen.ps1 -Neu -MitModell
```

[Prüfskript](Pruefen.ps1) · [Messaufbau](../../src/messung/campus.rs) · [Modellaufträge](../../src/messung/campus/ki.rs) · [Auswertung](Auswerten.cjs) · Windows-Paket (`../../Paket/Protokoll.md`, lokal)
