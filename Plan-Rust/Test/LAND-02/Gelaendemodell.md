# LAND-02 · Geländemodell bearbeiten

27. Dezember 2026 · nur synthetische Daten · [Prüffall](Boeschung-Hof.csv) · [Netz und Eingriffe](../../src/gelaende/erdarbeit/hanghaus/formen/netz.rs) · [Abfragen](../../src/gelaende/erdarbeit/hanghaus/formen/abfrage.rs) · [Tests](../../src/gelaende/erdarbeit/hanghaus/formen/netztest.rs)

Der Bericht ergänzt [die erste Hangstudie](Pruefbericht.md) und [das freie Gelände](Freies-Gelaende.md). Dort waren innere Aussparungen und Bearbeitungsgrenzen offen.

**Prüfstand:** Release-Testprogramm mit 2.467 Tests, Windows, 27. Dezember 2026. 2.396 bestanden, 71 sind im Projekt als ignoriert markiert, keiner ist fehlgeschlagen. Darin enthalten sind 18 Tests `gelaendenetz_*`, die Tests des Imports und der Test der Prüfbilder. Im Geometriekern haben alle 50 Tests bestanden.

## Was neu ist

| Aufgabe | Von Hand in „Gelände in 3D“ | Grenze |
| --- | --- | --- |
| Punkt verschieben | **Höhenpunkt**, im Lageplan ziehen oder X und Y eingeben. In 3D zieht derselbe Griff die Höhe. | Punkte auf der Grundstücksgrenze bleiben fest. |
| Kante versetzen | **Bruchkante**, Kante anklicken, Maß quer und in der Höhe eingeben. Auf Wunsch folgt der ganze Kantenzug. | Der Pfeil im Modell zeigt die positive Richtung. |
| Kante erzwingen | Zwei Punkte anklicken. Kreuzt die Kante eine andere, nennt die Meldung Ort und beide Höhen. **Mit gemeinsamem Punkt verbinden** setzt dort einen Punkt. | Die vorhandene Kante gibt die Höhe vor. |
| Höhenlinie | **Höhenlinie zeichnen** mit einer Höhe, offen oder als Ring. Auch als Zeile `H` in der [CSV-Datei](../../src/gelaende/Austausch.md). | Kreuzt keine Kante mit anderer Höhe. |
| Aussparung | **Aussparung zeichnen**, vorhandene Punkte rasten ein. Auch als Zeile `L` in der CSV-Datei. | Höchstens 16 mit je 64 Ecken, Abstand zum Rand und untereinander. |
| Freie Diagonale | **Bruchkante**, gestrichelte Linie anklicken, **Diagonale drehen** oder **Festhalten**. Die Liste nennt den Unterschied in m³. | Berechnete Schnittpunkte und einspringende Vierecke lassen sich nicht drehen. |
| Bearbeitungsgrenze | **Grenze zeichnen**. Außerhalb und auf der Grenze bleiben Höhen, Kanten, Stützmauern und Baugruben gleich. | Mindestens 1 mm Abstand zu vorhandenen Punkten oder genau darauf. |
| Vermessung einlesen | **Gelände öffnen** mit LandXML, DXF, XYZ, ASC oder CSV, auf Wunsch auf das Grundstück zugeschnitten. [Formate](../../src/gelaende/Austausch.md) | Bis 64 MiB je Datei und 4.000 Punkte im Gelände. |
| Abfragen | **Abfrage**, Orte anklicken. Ein Punkt zeigt Höhe und Gefälle in Bestand und Planung, mehrere Punkte ergeben ein Profil unter dem Modell. | Werte aus den ebenen Dreiecken, ohne Glättung. |

**Lageplan** und **3D** zeigen dasselbe Netz. **Höhenlinien** blendet Linien mit wählbarem Abstand ein. **Rückgängig** und **Wiederholen** (Strg+Z, Strg+Y) wirken innerhalb der Vorschau. **Gelände übernehmen** schreibt einen einzigen Schritt in den Projektverlauf.

Der KI-Agent nutzt den Fachauftrag **Gelände bearbeiten**. Hand und Agent rufen dieselbe Fachoperation auf (`Study::mit` mit einem `Eingriff`). Höhen und Profile gibt der Agent als Auskunft aus, ohne etwas zu ändern.

Die Messung bleibt immer unverändert. Verschobene Punkte, Aussparungen und die Grenze stehen als Eingaben in der Projektdatei, das Netz entsteht daraus neu. Ältere Projekte enthalten diese Felder nicht und behalten ihr Netz und ihre Mengen.

## Abnahmefall

[Boeschung-Hof.csv](Boeschung-Hof.csv): Grundstück 40 × 30 m. Oberkante O1 bis O4 bei Y 10 m auf 104 m, Unterkante U1 bis U4 bei Y 18 m auf 100 m, dahinter der ebene Hof. Darin eine Baugrube von 12 × 6 m als Aussparung. Die Kante O2–O3 rückt um 2 m nach Norden auf Y 8 m. O1 und O4 liegen auf der Grundstücksgrenze und bleiben stehen.

| Größe | Rechnung von Hand | Sollwert |
| --- | --- | ---: |
| Geländefläche | 40 · 30 − 12 · 6 | 1.128 m² |
| Höhe bei X 20, Y 13 vorher | 104 − 3/8 · 4 | 102,50 m |
| Höhe bei X 20, Y 13 nachher | 104 − 5/10 · 4 | 102,00 m |
| Neigung vorher und nachher | 4/8 und 4/10 | 50 % und 40 % |
| Abtrag in der Mitte | 20 · (2 · 4 / 2) | 80,00 m³ |
| Abtrag je Ende, 10 m breit | 200 − (50 · 8/3 + 40 · 4/3) | 13,33 m³ |
| Abtrag gesamt | 80 + 2 · 13⅓ | 106,67 m³ |
| Mit Grenze bei X 5 und X 35, Hilfspunkt auf O1–U2 | 80 + 2 · 10 | 100,00 m³ |

An den Enden zählt der Körper über 100 m Höhe. Bisher sind es 10 · 2 · 4 + 10 · 8 · 4 / 2 abzüglich des unveränderten Dreiecks, zusammen 200 m³. Danach liegen dort zwei Dreiecke mit 50 und 40 m² Grundfläche und mittleren Höhen von 8/3 und 4/3 m.

Der Kontrollschnitt bei X 20 m liefert nachher 104,00 m bei Station 4, 103,20 m bei 10, 102,00 m bei 13 und 100,00 m bei 18. Von Station 21 bis 27 gibt es kein Gelände.

Dass kein Dreieck die Aussparung überspannt, prüft der Test nach jedem Eingriff auf zwei Wegen, die das Netz nicht verwenden: Die Dreiecksflächen ergeben zusammen genau die Geländefläche. Und auf einem Raster von 60 × 60 Orten liegt in der Aussparung kein Dreieck, außerhalb an jedem Ort genau eines.

## Grenzfälle

| Fall | Verhalten |
| --- | --- |
| Zwei Punkte an derselben Lage | Die CSV-Datei wird mit beiden Kennungen abgewiesen. Im Editor nennt die Meldung den vorhandenen Punkt. |
| Punkt auf einen anderen geschoben | Abgewiesen, die letzte gültige Vorschau bleibt stehen. |
| Zwei Bruchkanten kreuzen sich | Abgewiesen mit Ort und beiden Höhen. Mit gemeinsamem Punkt entsteht dort K1, K2 und so weiter. Diese Punkte wandern mit der vorhandenen Kante und verschwinden mit der neuen. |
| Kante über eine andere hinweg versetzt | Abgewiesen. |
| Aussparung berührt oder verlässt den Rand | Abgewiesen, in der Datei und im Editor. |
| Aussparungen überschneiden oder berühren sich | Abgewiesen mit den Nummern beider Flächen. |
| Umriss überschlägt sich oder hat gleiche Ecken | Abgewiesen. |
| Aussparung mit einspringender Ecke | Möglich, 72 m² im Test. In der Ecke bleibt Gelände. |
| Aussparung quer über eine Bruchkante | Möglich. Die Kante endet beidseits an einem berechneten Punkt auf ihrer Höhe. |
| Punkt wandert in die Aussparung | Möglich. Seine Kanten enden am Rand der Aussparung. |
| Mauer oder Baugrube über einer Aussparung | Abgewiesen, weil dort das Gelände fehlt. |
| Eingriff außerhalb der Bearbeitungsgrenze | Abgewiesen. Der Test vergleicht die Höhen außerhalb auf einem Raster von 0,50 m vor und nach dem Eingriff. |
| Grenze schneidet eine Aussparung | Abgewiesen mit der Nummer der Aussparung. |
| Ring einer Höhenlinie ohne Höhenpunkt darin | Möglich. Editor und Agent nennen die Zahl der waagrechten Dreiecke. |
| Kante der Vermessung oder Aussparung aus der Datei löschen | Abgewiesen, das Ausgangsgelände bleibt erhalten. |

## Prüfbilder

Aufgenommen mit der Fensterprobe des Programms (`--fensterprobe=<Breite> --pruefab=274`) bei 1440, 1280 und 720 Punkten Breite. Gezeigt sind Lageplan, 3D, Abfrage, freie Diagonalen und **Änderungen prüfen** nach dem Versetzen der Oberkante um 2 m mit gesetzter Bearbeitungsgrenze, dazu ein großes Netz. Die Bilder wurden einzeln angesehen, bei 1280 stichprobenartig.

![Abfrage im Lageplan mit Profil durch Böschung, Hof und Aussparung](Gelaendenetz-Abfrage.png)

![Dasselbe Netz in 3D mit versetzter Oberkante](Gelaendenetz-Raum.png)

Die erste Aufnahme zeigte Mängel, die behoben sind: Höhenzahlen überdeckten sich, im kleinen Fenster blieb kaum Platz für den Lageplan, Meldungen blieben nach dem Werkzeugwechsel stehen, und das Profil nannte eine Stauchung „überhöht“. Bei 720 Punkten Breite liegen weiterhin eine Höhenzahl über dem Richtungspfeil der Kante und der Nordpfeil an der Geländeecke. In 3D ragt die Beschriftung der Aussparung dort leicht über ihren Rand.

## Nachtrag: Größe, Diagonalen, Grenze und Import

Die erste Fassung ließ vier fachliche Punkte offen. Sie sind gelöst.

### Größe des Netzes

Das Netz fasst jetzt 4.000 Punkte und 12.000 Bruchkanten statt 128 und 384. Das Verfahren ist dasselbe geblieben: Kürzere Verbindungen kommen zuerst, gespeicherte Projekte behalten ihr Netz und ihre Mengen. Neu sind nur die Suche nach Kreuzungen in einem Punktgitter und ein Zellraster in der Mengenrechnung.

Ein Vergleichsprogramm hat altes und neues Verfahren gegeneinander gerechnet:

| Vergleich | Umfang | Abweichungen |
| --- | --- | ---: |
| Triangulation, zufällige und regelmäßige Netze mit Kanten und Aussparungen | 6.407 Netze, rund 559.000 Dreiecke | 0 |
| Mengenrechnung zwischen zwei Netzen | 2.516 Vergleiche, rund 1.036.000 Teilflächen | 0 |

Der Test `gelaendenetz_grosse_aufnahme` setzt in einem Netz mit 3.364 Punkten eine Bearbeitungsgrenze, versetzt darin einen Punkt und prüft das gespeicherte Ergebnis erneut.

![Bearbeitungsgrenze in einem großen Netz](Gelaendenetz-Gross.png)

In der ersten Aufnahme verdeckten die Punkte im kleinen Fenster das Gelände und die Grenze. Punkte und Griffe werden deshalb kleiner gezeichnet, sobald sie im Bild dicht liegen. Der Griff unter dem Zeiger behält seine Größe.

### Freie Diagonalen

Wo keine Bruchkante liegt, lässt sich ein Viereck aus zwei Dreiecken auf zwei Arten teilen. Der Unterschied ist das Volumen des Tetraeders aus den vier Ecken. Am linken Ende der versetzten Oberkante liegen O1 (0 | 10 | 104), O2 (10 | 8 | 104), U2 (10 | 18 | 100) und U1 (0 | 18 | 100). Das Volumen beträgt 80 / 6 = 13,33 m³, an beiden Enden zusammen 26,67 m³.

Die Meldung nach einem Eingriff nennt diesen Betrag und die Kante mit dem größten Anteil. Das gilt auch für den KI-Agenten. Liegen zwei Vierecke am selben Dreieck, zählt nur das größere, weil sich nicht beide drehen lassen.

Als offen gilt eine Teilung, wenn die andere Diagonale höchstens doppelt so lang ist. Das ist eine eigene Festlegung. O2–U2 (10 m) trennt die ebene Böschung vom verwundenen Ende. Die Gegendiagonale O1–U3 wäre mit 31 m gut dreimal so lang und würde die Ebene zerschneiden. Sie steht deshalb nicht in der Meldung und der Liste, lässt sich im Bild aber weiterhin anklicken und drehen. **Diagonale drehen** legt die andere Teilung fest: Bei X 5 und Y 14 sinkt die Höhe von 102,00 auf 101,60 m, der Abtrag steigt von 106,67 auf 120,00 m³. **Festhalten** erzwingt die gezeigte Teilung.

Das Bild zeigt den Prüffall mit gesetzter Bearbeitungsgrenze. Der Hilfspunkt teilt jedes Ende, offen sind dann noch vier Diagonalen mit je 3,33 m³. Zusammen zählen 6,67 m³, weil sich je Ende nur eine drehen lässt.

![Vier freie Diagonalen an den Enden der versetzten Oberkante](Gelaendenetz-Diagonale.png)

### Bearbeitungsgrenze

Beim Setzen hält die Grenze jetzt auch das Netz außerhalb fest. Kreuzt eine Netzkante die Grenze, entsteht dort ein Hilfspunkt auf der vorhandenen Fläche. Im Prüffall mit der Grenze bei X 5 und X 35 liegt er auf O1–U2 bei (5 | 14 | 102). Der Abtrag je Ende beträgt damit 10 m³, zwischen den 6,67 und 13,33 m³ der beiden Teilungen ohne diesen Punkt. Insgesamt sind es 80 + 2 · 10 = 100 m³ statt 93,33 m³ in der ersten Fassung. Im verwundenen Gelände des Tests bleiben die Höhen außerhalb auf einem Raster von rund 0,5 m beim Setzen, bei drei Eingriffen und beim Neuzeichnen der Grenze gleich. **Grenze aufheben** entfernt alle Hilfspunkte und stellt den Stand vor dem Setzen wieder her.

Innerhalb der Grenze kann sich verwundenes Gelände beim Setzen leicht ändern, weil dort neu geteilt wird. Die Meldung nennt den Betrag. Im großen Netz oben sind es höchstens 0,01 m und 0,08 m³ auf 5.735,50 m².

Stützmauern und Baugruben, die beim Setzen außerhalb liegen oder hinausreichen, sind bis zum Aufheben gesperrt. Neue müssen ganz innerhalb liegen, bei Baugruben einschließlich der Flanken. Ältere Projekte öffnen unverändert. Ihre Grenze schützt weiterhin nur das Netz, ein Hinweis empfiehlt das Neuzeichnen.

### Import

Die Beispiele sind synthetisch: [Hang.xml](Import/Hang.xml) und [Hang.dxf](Import/Hang.dxf) zeigen dieselbe Böschung mit einer Teilung, die das eigene Verfahren anders legen würde. [Kuppe.asc](Import/Kuppe.asc) ist ein Raster mit 61 × 51 Punkten.

| Fall | Sollwert von Hand | Ergebnis |
| --- | --- | --- |
| Dreiecksnetz der Datei bleibt erhalten | 12 Punkte, 14 Dreiecke, 101,60 m im linken Ende | gleich |
| Zuschnitt auf 16 × 20 m | 16 · (4 · 4 + 10 · 4 / 2) = 576 m³ über 100 m | gleich |
| Um 30° gedrehtes Grundstück | Höhen aus der Lage im Gitter | gleich |
| Datei in UTM 33, Projekt in UTM 32 | wird umgerechnet und gemeldet | erfüllt |
| Raster mit 3.111 Punkten | auf 2 m ausgedünnt, Abweichung wird genannt | erfüllt |
| Raster auf 30 × 20 m | 31 · 21 = 651 Punkte, Abweichung 0 | gleich |
| Aufnahme deckt das Grundstück nicht ab | Abweisung mit Grund | erfüllt |
| Fuß, binäres DXF, senkrechte Flächen, sich überdeckende Dreiecke, fehlende Punkte | Abweisung mit Grund | erfüllt |

## Offene Punkte

- „Gelände in 3D“ gibt es bisher nur auf Deutsch. Die neuen Texte sind ebenfalls nicht übersetzt.
- Touch-Bedienung, Tastaturbedienung der Zeichenfläche, Linux und das Fenster in Grat sind nicht geprüft.
- Mit einem echten Sprachmodell und mit echten Vermessungsdaten wurde nicht geprüft. Die Importformate sind nach ihrer Beschreibung umgesetzt und mit synthetischen Dateien geprüft, nicht mit Ausgaben bestimmter Vermessungsprogramme.
- Eine unabhängige fachliche Abnahme steht aus.
- Aussparungen aus LandXML-Dateien ohne Dreiecke werden gemeldet, nicht übernommen. GeoTIFF und binäres DXF werden nicht gelesen. Gauß-Boaga braucht ein amtliches Gitter und wird abgewiesen.
