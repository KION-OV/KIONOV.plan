# LAND-08 · Erschließung und Verkehrsflächen

28. Dezember 2026 · nur synthetische Daten · [Handrechnung](Handrechnung.md) · [Hanggrundstück](../LAND-05/Hanggrundstueck.csv)

## Stand der Prüfung

Die Sollwerte sind von Hand gerechnet und standen vor dem ersten Vergleich fest. Die Tests `wege_…` enthalten sie. Ausgeführt werden sie mit dem zusammengeführten LAND-Block. Bis dahin ist nur geprüft, ob Tests und App übersetzen. Am Bildschirm ist die Bedienung noch nicht abgenommen.

## Was die Aufgabe leistet

„Gelände in 3D“ hat das Werkzeug **Wege & Zufahrt**. Eine Strecke führt über Knoten vom Straßenrand zur Garage oder zum Eingang. Anfang und Ende liegen auf dem Gelände, dazwischen verteilt sich das Gefälle gleichmäßig. Das Gelände folgt der Strecke.

| Aufgabe | Bedienung | Grenze |
| --- | --- | --- |
| Zufahrt oder Weg | „Zufahrt zeichnen“ oder „Weg zeichnen“, Punkte anklicken, „Strecke anlegen“ | 12 Strecken mit je 24 Knoten |
| Höhe, Breite, Kurve, Quergefälle | Strecke wählen, Knoten aufklappen | Quergefälle bis ±20 % |
| Rampe oder Treppe | Am Knoten vor dem Abschnitt wählen | gerade Abschnitte |
| Schwelle | Anschluss aus LAND-05 oder Höhe zum EG wählen | eine je Strecke |
| Bordstein | Höhe an der Straße, links und rechts eingeben | bis 0,50 m |
| Stellplatz | Zwei Punkte der Einfahrtskante anklicken | 40 Stellplätze |
| Bewegungsfläche | Mitte anklicken, Maß eingeben | 20 Flächen |

Für die gewählte Strecke steht das Längsprofil unter dem Modell, mit Bordstein, Stufen, Schwelle und Bestand. Abweichungen sind im Modell und im Profil an ihrer Station markiert. Übernommen wird mit „Änderungen prüfen“ als ein Schritt, Strg+Z nimmt ihn zurück.

Der KI-Agent hat dafür den Fachauftrag „Erschließung und Verkehrsflächen“. Er führt dieselben Vorgänge aus und gibt die Prüfung als Auskunft zurück.

## Abnahmefall

Straßenrand bis Hauseingang und Garage auf dem Hanggrundstück, Sollwerte aus der Handrechnung:

| | Länge | Längsgefälle | Absatz an der Schwelle |
| --- | ---: | ---: | ---: |
| Zugang, Bestand | 8,00 m | −5,00 % | 4 cm |
| Zugang, EG +0,30, Gelände folgt | 8,00 m | −1,25 % | 4 cm |
| Zugang, EG +0,30, Gelände bleibt | 8,00 m | −5,00 % | 34 cm |
| Zufahrt, Bestand | 15,07 m | −3,98 % | 4 cm |
| Zufahrt, EG +0,30, Ende auf 100,70 m | 15,07 m | −1,99 % | 4 cm |

In den ersten drei Zeilen ändert sich nur die Höhe des Hauses. Das Längsprofil des Zugangs entsteht daraus neu. Die Zufahrt meldet ihren Kurvenradius von 4,50 m als Engstelle, weil das Prüffahrzeug 5,00 m braucht.

## Wie geprüft wird

- **Gefälle und Breite** alle 0,25 m und an jedem Knoten. Wände und Stützen im EG sowie Stützmauern verringern die freie Breite.
- **Schleppkurve** für ein einteiliges Fahrzeug in Vorwärtsfahrt, das am Anfang gerade in der Strecke steht. Die Vorderachse folgt der Achse der Strecke. Gemeldet wird, wie viel Breite links oder rechts fehlt und welche Wand berührt wird.
- **Stufenloser Weg** mit den Grenzwerten, die unter Barrierefreiheit im Projekt eingetragen sind. Fehlt ein Wert, bleibt das Urteil offen. Rampen teilt derselbe Rechenkern wie im Gebäude in Läufe und Podeste.
- **Bewegungsflächen** gegen Wände, Türflügel, Einbauten und Stützmauern, dazu das größte Gefälle des Geländes darunter.

## Beläge im Geländebild

Zufahrten, Wege und Stellplätze haben im 3D-Editor und im Hausmodell eigene Farben. Beim Wohnhaus am Hang (H1) bleiben Zufahrt, Zugang und Terrasse auch nach dem Koppeln der Anschlüsse erkennbar. Mit LAND-05 allein wurde das ganze Gelände grün. Folgt das Gelände einer Strecke nicht, zeigt nur ihr Umriss die Lage.

## Was fest bleibt

- Messung, Grundstücksgrenze und gesperrte Punkte behalten ihre Höhe. Braucht eine Strecke dort eine andere, wird sie mit Ort und beiden Höhen abgewiesen.
- Eine Strecke überschreibt keinen Punkt, der an einen Anschluss aus LAND-05 gekoppelt ist.
- Zwei Flächen dürfen sich nur auf gleicher Höhe überdecken.
- Projekte ohne Verkehrsflächen bleiben in der Datei unverändert.

## Offen

- Die Maße des Prüffahrzeugs sind Beispielwerte. Das Programm nennt keine Normwerte.
- Rückwärtsfahrt, Rangieren, Anhänger, Neigungswechsel mit Bodenfreiheit und Sichtdreiecke sind nicht geprüft. Der größte Neigungswechsel wird nur angezeigt.
- Seitliche Bordsteine sind Angaben zur Strecke. Sie formen das Gelände nicht.
- Entwässerung, Aufbau und Tragfähigkeit gehören nicht zu dieser Aufgabe.
