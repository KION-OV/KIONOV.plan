# LAND-05 · Gebäude und Freiflächen am Hang

28. Dezember 2026 · nur synthetische Daten · [Handrechnung](Handrechnung.md) · [Hanggrundstück](Hanggrundstueck.csv)

## Stand der Prüfung

Die Sollwerte sind von Hand gerechnet und standen vor dem ersten Vergleich fest. Die Tests `hang_…` enthalten sie. Ausgeführt werden sie mit dem zusammengeführten LAND-Block. Bis dahin ist nur geprüft, ob Tests und App übersetzen.

## Was die Aufgabe leistet

„Gelände in 3D“ hat das Werkzeug **Anschlüsse**. Ein Anschluss fasst einen Geländepunkt, eine Kante oder eine Fläche an Eingang, Keller, Lichtschacht, Terrasse, Hof oder Straße zusammen. Seine Höhe folgt dem EG, ist fest oder bleibt, wie sie ist. Ein Übergang verbindet zwei Anschlüsse mit gleichmäßigem Gefälle.

| Aufgabe | Bedienung | Grenze |
| --- | --- | --- |
| Anschluss anlegen | Punkte anklicken, Art wählen, „Anschluss anlegen“. Das Gelände ändert sich dabei nicht. | 32 Anschlüsse mit je 64 Punkten |
| EG heben oder senken | Maß eingeben. Das Häkchen je Anschluss legt fest, ob das Gelände folgt. | ±10 m je Schritt |
| Höhe und Gefälle ändern | Anschluss wählen, Versatz, feste Höhe oder Gefälle eingeben | Gefälle bis ±50 % |
| Übergang | Zwei Anschlüsse wählen, auf Wunsch mit eigenem Höchstwert | 32 Übergänge |
| Höhe sperren | Punkte anklicken, „Höhe sperren“. Gilt in allen Varianten. | 1.000 Punkte |
| Variante | Name eingeben, „Anlegen“ | 8 Varianten |
| Vergleich | Zweite Variante wählen. Differenzflächen erscheinen farbig im Modell, Mengen, Anschlüsse und Übergänge in der Leiste. | je zwei Varianten |

Das Haus steht immer auf der Höhe der gewählten Variante. Beide Varianten bleiben im Projekt gespeichert. Übernommen wird mit „Änderungen prüfen“ als ein Schritt, Strg+Z nimmt ihn zurück.

Der KI-Agent hat dafür den Fachauftrag „Gebäude und Freiflächen am Hang“. Er führt dieselben Vorgänge aus, auch mehrere nacheinander, und vergleicht zwei Varianten als Auskunft.

## Abnahmefall

Eingang 30 cm höher auf dem Hanggrundstück, Sollwerte aus der Handrechnung:

| | A · alles folgt | B · Terrasse bleibt |
| --- | ---: | ---: |
| EG | 100,94 m | 100,94 m |
| Auftrag gegen Bestand | 83,20 m³ | 51,20 m³ |
| Zugang Straße → Eingang | −1,25 % | −1,25 % |
| Absatz an der Terrasse | 4 cm | 34 cm |

Die Varianten unterscheiden sich auf einer zusammenhängenden Fläche von 256 m² um 32,00 m³ und höchstens 0,30 m. Geändert ist allein der Anschluss der Terrasse. Mit gesperrtem Punkt M bleibt dieser auf 100,80 m, der Auftrag in A beträgt 80,00 m³.

Am Wohnhaus am Hang (H1) legt „Anschlüsse des Beispiels“ sieben Anschlüsse und zwei Übergänge an. Folgt das Gelände, sinkt das Gefälle des Zugangs von 9,44 auf 6,94 %. Bleibt es stehen, entstehen am Eingang 34 cm Absatz.

## Was fest bleibt

- Die Messung und die Grundstücksgrenze ändert kein Vorgang. Ein Anschluss auf der Grenze kann dem Haus nicht folgen und wird mit Punkt und Grund abgewiesen.
- Ein gesperrter Punkt behält seine Höhe. Braucht ein Anschluss dort eine andere, wird die Änderung abgewiesen.
- Eine Bearbeitungsgrenze aus LAND-02 gilt weiter. Außerhalb ändert sich nichts.
- Gekoppelte Punkte lassen sich mit den übrigen Werkzeugen nicht versetzen. „Kopplungen aufheben“ löst sie und behält die Höhen.
- Die EG-Höhe eines Projekts mit Varianten lässt sich nur über die Variante ändern.
- Projekte ohne Anschlüsse bleiben in der Datei unverändert.

## Offen

- Der eigene Höchstwert eines Übergangs ist keine Normprüfung. Längsprofil, Engstellen und stufenlose Wege folgen mit LAND-08.
- Entwässerung, Standsicherheit und Baugrund sind nicht geprüft.
