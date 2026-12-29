# LAND-11 · Oberflächenwasser und Starkregen

28. Dezember 2026 · nur synthetische Daten · [Handrechnung](Handrechnung.md) · [Hanggrundstück](../LAND-05/Hanggrundstueck.csv)

## Stand der Prüfung

Die Sollwerte sind von Hand gerechnet und standen vor dem ersten Programmlauf fest. Die Tests `wasser_…` enthalten sie. Im ersten gemeinsamen Testlauf bestanden die Tests des Rechenkerns, der Vorgänge, der Speicherung und der Bedienung. Vier Abnahmetests scheiterten, weil das Geländenetz nicht an den Rechenkern übergeben wurde. Das ist behoben, die Sollwerte sind unverändert. Im Lauf vom 29. Dezember 2026 bestehen alle Tests. Am Bildschirm ist die Bedienung noch nicht abgenommen.

## Was die Aufgabe leistet

„Gelände in 3D“ hat das Werkzeug **Oberflächenwasser**. Es zeigt, wohin Regen auf dem geplanten Gelände läuft, und nennt Probleme mit einem Rat, zum Beispiel: „Bei Starkregen läuft Wasser von der Zufahrt (24,00 m²) und der Grünfläche (40,00 m²) zum Kellereingang „Keller“. Das Gefälle vom Haus weg führen, die Schwelle anheben oder davor eine Rinne setzen.“

| Aufgabe | Bedienung | Grenze |
| --- | --- | --- |
| Fließweg ab einer Stelle | ins Gelände klicken | 8 gleichzeitig sichtbar |
| Vorher und nachher | Tabelle je Ziel, im Bild umschalten | gespeicherter Stand gegen Vorschau |
| Ablauf | tiefsten Punkt anklicken | wirkt nur an seinem Punkt |
| Rinne | Anfang und Ende anklicken | gerade Strecke |
| Mulde, Rigole, Rückhalt | Ecken anklicken, „Anlage übernehmen“ | 3 bis 32 Punkte |
| Abgabe | Rückhaltung, Versickerung oder Einleitung wählen | eine je Anlage |
| Abflussbeiwert | je Belag Wert und Quelle eintragen | 0 bis 1 |

Bis zu 32 Anlagen sind möglich. Jede erhält eine Kennung wie OW-001, die beim Ändern bleibt und nie neu vergeben wird. Übernommen wird mit „Änderungen prüfen“ als ein Schritt, Strg+Z nimmt ihn zurück. Die Prüfansicht nennt auch geänderte Einzugsgebiete, wenn nur eine Zufahrt oder ein Höhenpunkt geändert wurde.

Der KI-Agent hat dafür den Fachauftrag „Oberflächenwasser und Starkregen“. Er führt dieselben Vorgänge aus und gibt die Prüfung oder einen Fließweg als Auskunft zurück.

## Abnahmefall

Zufahrt vor dem Kellereingang auf dem Hanggrundstück. Ihr Ende steigt von 100,70 m auf 101,30 m. Sollwerte aus der Handrechnung:

| | vorher | nachher |
| --- | ---: | ---: |
| Zufahrt zum Kellereingang | 24 m² | 0 m² |
| Zufahrt über die Nordgrenze | 0 m² | 24 m² |
| Gelände ohne Haus | 512 m² | 512 m² |
| Wasser am Kellereingang | 0,6048 m³ | |
| Wassermenge gesamt | 3,024 m³ | 3,024 m³ |

Regen und Abflussbeiwerte sind Rechenwerte. Fehlen sie, bleiben die Wassermengen offen und die Meldung nennt, was fehlt.

## Wie gerechnet wird

- **Fließwege** folgen auf jedem Dreieck des Geländenetzes dem stärksten Gefälle. Jedes Dreieck wird in Streifen geteilt, die am selben Ziel ankommen. So gehört jeder Quadratmeter genau einem Einzugsgebiet, ohne Raster und ohne Lücken.
- **Senken** haben Tiefpunkt, Überlaufhöhe, Volumen, Wasserfläche und nächstes Ziel. Volle Senken geben den Rest weiter. Senken, die ineinander überlaufen, werden zusammengefasst.
- **Hindernisse** sind das Haus, Stützmauern und die seitlichen Bordsteine der Strecken aus LAND-08.
- **Öffnungen** sind Eingang, Kellereingang und Lichtschacht aus LAND-05. Wasser gelangt hinein, wenn die Schwelle nicht über dem Gelände liegt. Läuft es nur daran entlang, steht das als offener Punkt da.
- **Wassermenge** ist Fläche mal Abflussbeiwert mal Regenhöhe. Regenspende und Regendauer kommen aus dem Bereich Regenwasser. Hier entsteht kein eigener Regen.
- Der Rechenkern kennt weder Oberfläche noch Datei. Er lässt sich damit auch beim Zeichnen mitführen.

## Kopplung an das Regenwasser

Eine Anlage mit Abgabe „Rückhaltung“ oder „Versickerung“ übergibt ihre abflusswirksame Fläche an REG-02 oder REG-03. Sie steht dort als eigene Eingabe neben Fallrohren und weiteren Flächen und folgt jeder Änderung am Gelände. Fehlt ein Abflussbeiwert, wird nicht mit einer zu kleinen Fläche gerechnet, die Bemessung bleibt offen.

Bei der Bauart Mulde zählt die Fläche der Anlage nicht mit, weil REG-03 den Regen darauf schon selbst rechnet. Dafür muss die Versickerungsfläche in REG-03 zur gezeichneten Mulde passen. Das Programm vergleicht die beiden Werte noch nicht.

Übergibt eine volle Senke Wasser an eine Anlage, steht das in den Meldungen. In der übergebenen Fläche ist es nicht enthalten.

Für REG-04 und LAND-10 liefert `wasser::uebergabe` je Anlage Kennung, Lage, Ziel, Flächen je Belag und die abflusswirksame Fläche.

## Grenzen

- Das Ergebnis folgt aus der Geländeform. Wassertiefe an Öffnungen, Geschwindigkeit, Rückstau und zeitlicher Verlauf sind nicht berechnet.
- Zufluss von Nachbargrundstücken und Versickerung unterwegs fehlen.
- Als Haus gilt der Umriss der EG-Platte. Baugruben und Bauphasen bleiben außer Betracht.
- Anlagen formen das Gelände nicht. Eine Mulde braucht abgesenkte Höhenpunkte, sonst meldet das Programm die fehlende Vertiefung.
- Dachwasser rechnet weiter REG-01. Es wird hier nicht auf das Gelände geleitet.

## Offen

- Tests und Prüfbilder „Wasser-Fliesswege“ und „Wasser-Pruefen“ laufen im gemeinsamen Block.
- Anlagen sind Planungslagen. In Schnitt, Hausmodell, Mengen und IFC erscheinen sie noch nicht.
- Versiegelungsgrade aus LAND-09 sind nicht angebunden. Die Grünfläche ist bis dahin ein einziger Belag.
- Die Leitung von der Anlage zum Kanal gehört zu LAND-10, der kontrollierte Überlauf zu REG-04.
- Eine unabhängige fachliche Gegenprobe steht aus.
