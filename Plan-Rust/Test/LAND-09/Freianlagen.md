# LAND-09 · Freianlagen und Garten

28. Dezember 2026 · nur synthetische Daten · [Handrechnung](Handrechnung.md) · [Hanggrundstück](../LAND-05/Hanggrundstueck.csv)

## Stand der Prüfung

Die Sollwerte sind von Hand gerechnet und standen vor dem ersten Vergleich fest. Die Tests `garten_…` enthalten sie. Im ersten gemeinsamen Testlauf vom 28. Dezember 2026 ist davon einer fehlgeschlagen: Beim IFC-Vergleich zählte er die fünf Türen des Beispielhauses zum Gartentor dazu. Die Zählung ist berichtigt, der Sollwert von einem Tor bleibt. Im Lauf vom 29. Dezember 2026 bestehen alle Tests, auch der neue für mehrere Häuser. Am Bildschirm ist die Bedienung noch nicht abgenommen.

## Was die Aufgabe leistet

„Gelände in 3D“ hat das Werkzeug **Freianlagen**. Flächen, Schichten, Versiegelung und Pflanzliste entstehen beim Zeichnen und folgen jeder Änderung.

| Aufgabe | Bedienung | Angaben |
| --- | --- | --- |
| Terrasse, Belag, Pflanzfläche, Rasen | Ecken anklicken, „Teil anlegen“ | Aufbau, Versiegelungsgrad, Pflege, Pflanzen |
| Weg oder Stellplatz aus LAND-08 | „Aufbau für … eintragen“ | Aufbau und Versiegelungsgrad, die Lage bleibt bei LAND-08 |
| Mauer im Freien, Zaun, Tor | Achse anklicken, „Teil anlegen“ | Höhe, Dicke, Baustoff |
| Baum | Art eintragen, Stamm anklicken | Größe, Höhe, Krone, Wurzelbereich, Schutzabstand |
| Baum aus der Umgebung (LAND-03) | Art eintragen, „Übernehmen“ | wird als Bestand geführt |
| Leuchte, Ausstattung | Baustoff eintragen, Standort anklicken | Maße, Drehung, Baustoff |

Jedes Teil ist Bestand, Planung oder entfällt. Je Art sind 60 Teile möglich. Versiegelungsgrad, Krone, Wurzelbereich, Schutzabstand und Stück je m² gelten nur mit Quelle. Das Programm nennt keine Normwerte. Unvollständige Eingaben bleiben im Feld stehen und werden erst übernommen, wenn sie vollständig sind.

Übernommen wird mit „Änderungen prüfen“ als ein Schritt, Strg+Z nimmt ihn zurück. Der KI-Agent hat dafür die Fachaufträge „Freianlagen“ und „Bäume im Garten“. Er führt dieselben Vorgänge aus wie die Hand.

## Abnahmefall

Die Terrasse rückt 2,00 m nach Osten an den Baum heran. Sollwerte aus der Handrechnung:

| | vorher | nachher |
| --- | ---: | ---: |
| Terrasse | 20,00 m² | 20,00 m² |
| Pflanzfläche | 12,00 m² | 6,00 m² |
| Rasen | 96,00 m² | 102,00 m² |
| Pflegefläche | 108,00 m² | 108,00 m² |
| Oberboden | 18,00 m³ | 17,10 m³ |
| Stauden | 48 Stück | 24 Stück |
| Versiegelt, soweit angegeben | 33,00 m² | 33,00 m² |
| Versiegelungsgrad offen | 431,00 m² | 431,00 m² |
| Abstand der Terrasse zum Stamm | 3,00 m | 1,00 m, es fehlen 1,50 m |
| Terrasse im Wurzelbereich | 0,00 m² | 1,23 m² |

Der Konflikt erscheint beim Baum und bei der Terrasse, im Lageplan rot. Die Meldung nennt das Problem und was hilft.

## Wie gerechnet wird

- **Jede Stelle zählt einmal.** Es gilt die Reihenfolge Gebäude, Stützmauern, Mauern, Wege und Stellplätze, dann die Gartenflächen: Planung vor Bestand und darin Terrasse, Belag, Pflanzfläche, Rasen. Ein Rasen darf deshalb unter allem durchlaufen. Der Rest steht als „ohne Angabe“ da und gilt nicht als unversiegelt.
- **Flächen** gelten im Grundriss, **Schichten** liegen lotrecht unter der fertigen Oberfläche.
- **Stückzahlen** aus Stück je m² werden je Fläche auf ganze Pflanzen aufgerundet.
- **Konflikte** entstehen zwischen geplanten Bauteilen und Bäumen, die bleiben oder neu kommen. Der Anteil im Wurzelbereich ist genau gerechnet. Fehlt ein Wert, bleibt die Prüfung offen. Reicht eine Krone im Grundriss über das Gebäude, steht das als offener Punkt da.
- **Kennungen** wie `GA-001` und `GA-001/2` bleiben beim Ändern, Verschieben und Umbenennen erhalten. Eine frei gewordene Kennung kommt nicht wieder.

## Wo die Freianlagen erscheinen

- Lageplan und 3D im Geländewerkzeug, 3D-Modell am Haus sowie Schnitt und Ansicht, die dieses Modell lesen.
- Mengenauszug mit den Tabellen „Außenanlagen“, „Pflanzliste“ und „Versiegelung“ in vier Sprachen.
- IFC4 und IFC4.3 am Grundstück, mit Maßen, Schichten, Baustoff und Kennung als Eigenschaften. Bei mehreren Häusern steht der Garten nur einmal in der Datei, an der Stelle des Hauses, zu dem das Gelände gehört.
- `garten::bilanz::versiegelung` gibt jede Außenfläche mit Umriss, Größe, Grad und Quelle für die Regenwasserrechnung und LAND-11 zurück.

Projekte ohne Freianlagen bleiben in der Datei unverändert.

## Offen

- Bei mehreren Häusern zieht die Flächenbilanz nur den Grundriss des Hauses ab, zu dem das Gelände gehört. Die Grundflächen der übrigen Häuser zählen noch als Außenfläche.
- Der Aushub für den Aufbau unter Terrassen und Belägen steht nicht in den Erdmassen.
- Die Bemessung von Mauern gehört zum Tragwerk, die Stützwand der Baugrube zu LAND-07. Leuchten haben noch keinen Stromanschluss, Leitungen folgen mit LAND-10.
- Bäume erscheinen in 3D nur mit Höhe und Krone. Stamm und Kronenform sind Sinnbilder.
- Entfällt ein Teil, stehen in den Mengen seine Hauptmaße. Der Rückbau der Schichten ist gesondert zu erfassen.
- In der Karte unter „Grundstück“ sind die Freianlagen noch nicht eingezeichnet.
- Baustoffe stehen im IFC als Eigenschaft und nicht als `IfcMaterial`.
