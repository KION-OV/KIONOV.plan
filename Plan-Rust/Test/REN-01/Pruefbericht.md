# Durchgehende Außenflächen und geschlossene Giebel

**Arbeitsstand 0.9.9 · Windows, Radeon 780M.** Die CAD-Ansicht und die neue Bildberechnung verwenden dasselbe Haus. Im Altprojekt bleibt die Dachergänzung eine bewusste Modelländerung.

[Neun weitere Vergleiche im Bildfenster](../REN-02/Pruefbericht.md) · [Wandstöße mit Schieberegler prüfen](../REN-02/Vergleich.html) · [KI-Varianten und Korrekturen](../REN-03/Pruefbericht.md)

## Am eigenen Modell

1. **3D → Kompakt** zeigt die zusammenhängende Fassade. Eine Markierung lösen, um den Putz ungestört zu beurteilen. Bei einer explodierten Darstellung sind die Geschosse absichtlich unterscheidbar.
2. Falls über der oberen Geschossdecke der Dachraum offen ist, mit **Strg+K → Giebel schließen** das Satteldach bearbeiten. Dicke, Vorschau, Auflager im Schnitt und die neuen Mengen prüfen. Bei kleinen Arbeitsflächen im rechten Teil nach unten blättern.
3. **Übernehmen** ergänzt die Wand bis an die geneigte Dachunterseite. **Entwurf verwerfen** lässt den Ausgangsstand unverändert. Eine übernommene Änderung lässt sich mit Strg+Z zurücknehmen. Ändert sich nachträglich die Dachform, werden die Wandteile neu abgeleitet.
4. Zum Vergleich Gartenhaus.kplan (`0.9.9-Giebel-01/Gartenhaus.kplan`, lokal) öffnen. Das Anbauhaus ist synthetisch und hat bereits einen 360 mm starken Dachabschluss. Hier sind Gartenseite (`0.9.9-Giebel-01/720-GiebelGarten.png`, lokal), Stirnansicht (`0.9.9-Giebel-01/720-GiebelSued.png`, lokal) und Wanddicke außerhalb des Dachüberstands (`0.9.9-Giebel-01/720-GiebelFehler.png`, lokal) zu sehen.

## Sichtbare Stöße

Bei der alten Beleuchtung bekam jede Teilfläche eigene Randstriche und einen Helligkeitsverlauf entlang der lokalen Höhe. Selbst die Stücke unmittelbar oberhalb und unterhalb von Öffnungen zeichneten sich voneinander ab. Zusätzlich waren die übrigen Geschosse im kompakten Modus farbig getönt. Beispiel vor der Korrektur (`Ausgang/1280-SchachtImHaus.png`, lokal).

Im neuen Wandschattierer bestimmt die gemeinsame Flächennormale den Lichteindruck. Die Information über ein Wandstück bleibt im Bauteilpuffer. Laibungen, Stufen, Auswahl, Schnittbox und Bauteilgriffe können damit weiterhin auf einzelne Objekte reagieren. Der Sockel wird am Randaufbau erkannt. Die neue Regel greift auch bei der schnellen Anzeige und beim Wiederöffnen gespeicherter Ansichten.

Der Test vergleicht dieselbe Wand aus einem Stück und aus drei bündigen Teilen. Weitere Paare enthalten ein Fenster oder eine schräge Wand. [Gegenprobe.py](Gegenprobe.py) liest die unveränderten Pixel aus den Programmfenstern und erfasst je Pixel die größte Abweichung in einem Farbkanal. Der Ausschnitt umfasst 12 bis 88 Prozent der Breite und 30 bis 73 Prozent der Höhe. Ein Rücksprung, echte Kanten und Öffnungen bilden die Positivkontrolle.

| Messung | Beobachtung |
|---|---|
| Breiten in logischen Pixeln | 720, 1024, 1280, 1440, zusätzlich 720 und 1280 bei 150 %, 1440 bei 100 % |
| 21 Bildpaare (`Aussen-2/Pixel.json`, lokal) | 9.393.006 überprüfte Pixel, 29 mit einer Abweichung |
| Ebene Wand ohne und mit Fenster | Keine Differenz größer als drei von 255 Farbstufen |
| Schräge Wand | Zwölf einzelne Pixel über drei Stufen, höchstens eines in derselben Zeile oder Spalte des jeweiligen Bilds |
| Gesamtansichten vor dem Giebel | 987 Aufnahmen aus sieben Fensterläufen am Stand Bauteilgriffe |
| Giebel | 42 zusätzliche Bilder aus der Programmdatei Giebel, sechs Ansichten je Größe |

Der Vergleich belegt die getesteten Ausschnitte. Reale Versätze, abweichende Schichtstärken, offen endende Bauteile und das absichtlich abgesetzte Dach des Anbaus können weiterhin sichtbar sein.

## Geometrie, Mengen und IFC

Der Dachabschluss folgt den sechs Kanten der L-förmigen oberen Platte. Außen beginnt die Wand an deren Unterkante. Innen setzt sie auf der Oberkante an. Die Oberseite wird an der geneigten Dachunterseite und am First aufgeteilt. Die herausgerechnete Stufe lässt das Deckenvolumen unverändert. Die Dicke wird symmetrisch zur Kontur angesetzt. Selbstüberschneidungen, fehlender Überstand und unpassende Bezüge führen zu einer Meldung.

Die Windows-Probe `--giebel-test` erzeugt einen Verlauf mit sechs Ständen (`0.9.9-Giebel-01/Wohnhaus.kplan`, lokal). Sie prüft zwei Rücknahmen, eine Wiederholung und das Öffnen der Datenbank. [Giebel.py](Giebel.py) vergleicht die exportierten IFC-Dateien mit IfcOpenShell 0.8.5 und einer unabhängigen Integration des Querschnitts. Der Ausgangsstand enthält die Ergänzung noch nicht.

| Fall | Volumen IFC in m³ | Volumen Vergleich in m³ | Außenfläche in m² |
|---|---:|---:|---:|
| 360 mm, mittiger First (`0.9.9-Giebel-01/Giebel.ifc`, lokal) | 18,3295166775 | 18,3295166776 | 53,817971 |
| 400 mm, First bei 36 % (`0.9.9-Giebel-01/First.ifc`, lokal) | 33,4786873707 | 33,4786873711 | 87,907370 |

Beide Varianten haben dieselbe IFC-Kennung. Jedes Netz besitzt 42 Eckpunkte, 84 Dreiecke und 126 paarweise entgegengesetzt durchlaufene Kanten. Einzelwerte und Schnitt (`0.9.9-Giebel-01/Kontrolle.json`, lokal) · Bearbeitungsfolge (`0.9.9-Giebel-01/Schritte.json`, lokal).

**Grenzen.** Der geschlossene Rand ist ein geometrisches Wandbauteil für diese Art von Satteldach und Platte. Schichten, Feuchtenachweis, Lastabtrag, Befestigungen und die baurechtliche Prüfung sind damit offen. Bei verdeckten Fehlstellen muss die zugrunde liegende Modellgeometrie geprüft werden.

**Programmprüfung.** `KIONOV-plan-0.9.9-Giebel.exe` mit SHA-256 `F7CDA11FB9CF77F595CD60A140446497076BFF5154AF6647C1389F370961941B` wurde mit dem Übungsprojekt geöffnet. Alle 796 Rust-Tests des zugehörigen Quellstands waren erfolgreich. Tests liefen unter Windows. Linux, Grat und die visuelle Freigabe durch ein unabhängiges Architekturbüro stehen aus.
