# LAND-02 · Geländemodell bearbeiten

26. Dezember 2026 · nur synthetische Daten · [Prüffall](Boeschung-Hof.csv) · [Netz und Eingriffe](../../src/gelaende/erdarbeit/hanghaus/formen/netz.rs) · [Abfragen](../../src/gelaende/erdarbeit/hanghaus/formen/abfrage.rs) · [Tests](../../src/gelaende/erdarbeit/hanghaus/formen/netztest.rs)

Der Bericht ergänzt [die erste Hangstudie](Pruefbericht.md) und [das freie Gelände](Freies-Gelaende.md). Dort waren innere Aussparungen und Bearbeitungsgrenzen offen.

**Prüfstand:** Release-Testprogramm mit 2.346 Tests, Windows, 26. Dezember 2026. 2.274 bestanden, 70 sind im Projekt als ignoriert markiert, 2 fehlgeschlagen. Die beiden Fehlschläge liegen im Anschlussdetail (`beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen`, `erzeugte_texte_haben_einen_eintrag_in_der_tabelle`), das dieses Paket nicht ändert. Alle 12 Tests `gelaendenetz_*` und der Test der Prüfbilder haben bestanden.

## Was neu ist

| Aufgabe | Von Hand in „Gelände in 3D“ | Grenze |
| --- | --- | --- |
| Punkt verschieben | **Höhenpunkt**, im Lageplan ziehen oder X und Y eingeben. In 3D zieht derselbe Griff die Höhe. | Punkte auf der Grundstücksgrenze bleiben fest. |
| Kante versetzen | **Bruchkante**, Kante anklicken, Maß quer und in der Höhe eingeben. Auf Wunsch folgt der ganze Kantenzug. | Der Pfeil im Modell zeigt die positive Richtung. |
| Kante erzwingen | Zwei Punkte anklicken. Kreuzt die Kante eine andere, nennt die Meldung Ort und beide Höhen. **Mit gemeinsamem Punkt verbinden** setzt dort einen Punkt. | Die vorhandene Kante gibt die Höhe vor. |
| Höhenlinie | **Höhenlinie zeichnen** mit einer Höhe, offen oder als Ring. Auch als Zeile `H` in der [CSV-Datei](../../src/gelaende/Austausch.md). | Kreuzt keine Kante mit anderer Höhe. |
| Aussparung | **Aussparung zeichnen**, vorhandene Punkte rasten ein. Auch als Zeile `L` in der CSV-Datei. | Höchstens 16 mit je 64 Ecken, Abstand zum Rand und untereinander. |
| Bearbeitungsgrenze | **Grenze zeichnen**. Außerhalb und auf der Grenze bleiben Höhen und Kanten gleich. | Gilt für das Geländenetz. Mauern und Baugruben prüft man gesondert. |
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
| Mit Grenze bei X 5 und X 35 | 80 + 2 · 6⅔ | 93,33 m³ |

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

Aufgenommen mit der Fensterprobe des Programms (`--fensterprobe=<Breite> --pruefab=257`) bei 1440, 1280 und 720 Punkten Breite. Gezeigt sind Lageplan, 3D, Abfrage und **Änderungen prüfen** nach dem Versetzen der Oberkante um 2 m mit gesetzter Bearbeitungsgrenze. Die Bilder wurden einzeln angesehen, bei 1280 stichprobenartig.

![Abfrage im Lageplan mit Profil durch Böschung, Hof und Aussparung](Gelaendenetz-Abfrage.png)

![Dasselbe Netz in 3D mit versetzter Oberkante](Gelaendenetz-Raum.png)

Die erste Aufnahme zeigte Mängel, die behoben sind: Höhenzahlen überdeckten sich, im kleinen Fenster blieb kaum Platz für den Lageplan, Meldungen blieben nach dem Werkzeugwechsel stehen, und das Profil nannte eine Stauchung „überhöht“. Bei 720 Punkten Breite liegen weiterhin eine Höhenzahl über dem Richtungspfeil der Kante und der Nordpfeil an der Geländeecke. In 3D ragt die Beschriftung der Aussparung dort leicht über ihren Rand.

## Offene Punkte

- Das Netz fasst weiterhin 128 Punkte und 384 Bruchkanten. Für größere Vermessungen braucht es ein anderes Verfahren und eine schnellere Rechnung. Das Verfahren wurde hier bewusst nicht gewechselt, weil gespeicherte Projekte ihre Mengen beim Öffnen gegen das neu gerechnete Netz prüfen.
- Die Triangulation verbindet kurze Strecken zuerst. An den Enden einer versetzten Kante hängt die Menge deshalb von der gewählten Diagonale ab. Wer eine bestimmte Form braucht, erzwingt die Kante.
- Beim Setzen einer Bearbeitungsgrenze entstehen auf ihr neue feste Punkte und Kanten. In Gelände mit verwundenen Flächen kann sich das Netz entlang der Grenze dadurch leicht ändern. Die Meldung nennt die Höhenänderung. Danach bleibt außerhalb alles gleich.
- Die Grenze schützt das Geländenetz. Für Mauern und Baugruben sperrt sie nichts.
- Höhenlinien kommen als CSV-Zeilen oder von Hand. Import aus DXF, LandXML oder einem amtlichen Höhenmodell fehlt.
- „Gelände in 3D“ gibt es bisher nur auf Deutsch. Die neuen Texte sind ebenfalls nicht übersetzt.
- Touch-Bedienung, Tastaturbedienung der Zeichenfläche, Linux und das Fenster in Grat sind nicht geprüft.
- Mit einem echten Sprachmodell und mit echten Vermessungsdaten wurde nicht geprüft. Eine unabhängige fachliche Abnahme steht aus.
