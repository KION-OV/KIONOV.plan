# Gelände und Freiform lokal austauschen

Im Fenster **Standort** öffnen die Reiter **Gelände und Varianten** sowie **Freiform** je eine Vorschau. Die Projektdatei hält alle Punkte und Netzflächen. Beim erneuten Öffnen des Projekts werden keine Quelldateien geladen. Eine Übernahme lässt sich in einem Schritt rückgängig machen.

## Gelände und Varianten

Die Gelände-CSV verwendet UTF-8 und Semikola als Trennzeichen. X wächst nach rechts, Y nach unten und Z nach oben. Alle Koordinaten stehen in lokalen Metern. Ein Dezimalpunkt oder Dezimalkomma ist möglich. Kommentare beginnen mit `#`.

```text
P;A;0;0;0.10
P;B;16;0;0.25
P;C;16;14;-0.05
P;D;0;14;-0.30
P;E;8;7;0.20
B;A;E
B;E;C
G;A;B;C;D
```

- `P` enthält eine eindeutige Punktkennung und die drei Koordinaten X, Y, Z.
- `B` verbindet zwei vorhandene Punkte als Bruchlinie. An jeder Kreuzung ist ein gemeinsamer Höhenpunkt nötig.
- `H` setzt eine Höhenlinie: zuerst die Höhe, dann X und Y der Punkte in Laufrichtung, zum Beispiel `H;101,5;5;2;5;10;5;18`. Die Punkte erhalten die Kennungen `H1.1`, `H1.2` und so weiter, die Verbindungen gelten als Bruchlinien. Für einen Ring den ersten Punkt am Ende wiederholen. Trifft die Linie einen vorhandenen Punkt, müssen beide Höhen gleich sein.
- `L` nimmt eine Fläche aus dem Gelände. Die Kennungen folgen dem Umlauf, der erste Punkt steht nur einmal da: `L;G1;G2;G3;G4`. Eine Datei kann bis zu 16 Aussparungen mit je 64 Ecken enthalten. Sie dürfen weder den Rand des Grundstücks noch einander berühren.
- `G` folgt den Punkten der Grundstücksgrenze ohne wiederholten Schlusspunkt. Eine Datei enthält genau ein Grundstück.

Beim Export stehen Höhenlinien als Punkte und Bruchlinien in der Datei. Ein Beispiel mit Aussparung ist die [Böschung mit Hof](../../Test/LAND-02/Boeschung-Hof.csv).

Die lokale Studie verarbeitet bis zu 4.000 Punkte und 12.000 Bruchlinien. Die Triangulation behält Grenz- und Bruchlinien bei. Sie ergänzt die kürzesten kreuzungsfreien Verbindungen zuerst. Die angezeigten Höhen entstehen durch lineare Interpolation innerhalb der Dreiecke. Grundstücksfläche und geneigte Geländeoberfläche sind getrennte Größen.

### LandXML, DXF, XYZ und ASC

**Gelände öffnen** und **Datei öffnen …** in den Erdarbeiten lesen neben der CSV-Datei auch Dateien aus der Vermessung, bis 64 MiB:

| Format | Gelesen wird | Hinweis |
| --- | --- | --- |
| LandXML `.xml`, `.landxml` | Dreiecksfläche, sonst Punkte, Bruchlinien, Höhenlinien und Rand | Nur Meter. Koordinaten stehen als Nord, Ost, Höhe. |
| DXF `.dxf` als Text | `3DFACE`, sonst `POINT`, `LINE`, `LWPOLYLINE` und `POLYLINE` mit Höhe | Andere Elemente und Elemente ohne Höhe nennt die Meldung. |
| Punktliste `.xyz`, `.txt` | Ost, Nord, Höhe je Zeile, auf Wunsch mit Kennung davor | Regelmäßige Punkte gelten als Raster. |
| Höhenraster `.asc` | Raster mit Kopfzeilen, Lücken als `NODATA_value` | Zu dichte Raster werden ausgedünnt. |

Eine vorhandene Dreiecksfläche bleibt Dreieck für Dreieck erhalten. Kanten, die das eigene Verfahren anders legen würde, stehen danach als Bruchlinien im Gelände. Aus Punkten und Linien entsteht das Netz wie bei der CSV-Datei.

Mit **Grundstücksgrenze behalten** wird die Aufnahme genau auf das vorhandene Grundstück zugeschnitten. Die Höhen auf der Grenze folgen der Aufnahme. Deckt sie das Grundstück nicht ganz ab, bleibt das Gelände unverändert, und eine Meldung nennt den Grund. Ohne die Auswahl gilt die ganze Datei.

Landeskoordinaten passen zur Lage des Grundstücks, sobald diese über die Flurstücke bekannt ist. ETRS89 / UTM 32 und 33 werden ineinander umgerechnet. Für andere Bezugssysteme, die ein amtliches Gitter brauchen, erscheint eine Fehlermeldung. Ohne bekannte Lage setzt PLAN einen Nullpunkt auf volle 100 m und schreibt ihn in die Quellenangabe.

Beim Ausdünnen eines Rasters nennt die Meldung die neue Weite und die größte Abweichung von den Rasterpunkten. Synthetische Beispiele liegen unter [Test/LAND-02/Import](../../Test/LAND-02/Import/).

**Beispiel laden** erzeugt drei Varianten für dasselbe Grundstück. Die Vergleichsfläche entspricht der Länge mal Breite an den Wandachsen, multipliziert mit der Geschosszahl. Sie dient der Entwurfsentscheidung. Der Bezug des fertigen Fußbodens liegt in der gewählten Geländehöhe. Bei einer neuen Zeichnung entstehen nur auf ausdrückliche Auswahl die Geschosse der aktiven Variante mit 24 cm starken Wänden, 22 cm Rohplatte und 11 cm Fußbodenaufbau. Im Bestand können zusätzlich freie Geschossplatten eines separaten Flügels entstehen. Die vorhandenen Geschosse bleiben erhalten.

## Freiform und OBJ

**OBJ öffnen** liest ein lokales Flächennetz ein. **OBJ exportieren** schreibt eine neue Datei mit unveränderten Quellkoordinaten, Dreiecken und einer Kommentarzeile mit Projektdaten. Dateien müssen kleiner als oder gleich 8 MiB sein. Die Referenz umfasst höchstens 25.000 Punkte und 50.000 Dreiecke. Die Punktreihenfolge bleibt beim Export erhalten. Material- und Texturpfade werden ignoriert. Einzelne Kurven oder Linien vor dem Austausch in Flächen umwandeln.

```obj
# KIONOV-OBJ-1 {"source":"Dach.obj","unit":"m","version":1,"matrix":[[1,0,0,0],[0,-1,0,0],[0,0,1,0],[0,0,0,1]]}
v 0 0 3
v 4 0 3.2
v 1 -3 4
f 1 3 2
```

Die Quelle ist der ursprüngliche Dateiname. Zulässige Einheiten sind `m`, `cm` und `mm`. Die 4×4-Matrix steht zeilenweise im Kommentar. Zuerst werden die Quellkoordinaten in Meter umgerechnet, dann multipliziert die Matrix den Spaltenvektor (X, Y, Z, 1). Die letzte Spalte enthält die Verschiebung in Metern. Die Standardmatrix spiegelt Y für den Wechsel vom rechtshändigen Quellsystem in den Grundriss.

### Rückgabe aus einem Modellierungsprogramm prüfen

1. Im Reiter **Freiform** das asymmetrische Beispieldach laden und die Kontrollpunkte 1 bis 3 ablesen.
2. **OBJ exportieren** wählen. Beim Import und Export im Modellierungsprogramm übereinstimmende Achseinstellungen mit Y vorwärts, Z oben und Skalierung 1 verwenden.
3. Einen anderen Dachpunkt bearbeiten. Die ersten drei Eckpunkte und ihre Reihenfolge möglichst beibehalten. Das ausgewählte Flächennetz in eine neue OBJ-Datei schreiben.
4. Über **OBJ aktualisieren** die Rückgabe prüfen. Der Vorgang behält die ursprüngliche Quelle, Einheit und Projektmatrix und erhöht die Version um eins. Dies funktioniert auch bei entfernten Kommentarzeilen.
5. Die ersten drei Punkte, Höhen und Orientierung vor der Übernahme vergleichen. Eine geänderte Punktreihenfolge kann auch bei unveränderter Geometrie eine Abweichung verursachen.

Nur bei einem zusammenhängenden Netz mit zwei entgegengesetzt orientierten Flächen je Kante wird ein geometrischer Volumenhinweis berechnet. Die Prüfung deckt Selbstüberschneidungen des Netzes nicht ab. Offene Netze erhalten keine Volumenangabe. Eine Freiform bleibt eine Referenz außerhalb der Baustoffmengen. Die [Probe mit Blender 5.1.1](../../Test/Blender/README.md) dokumentiert eine Änderung um 125 mm und die Rückübernahme durch den CAD-Editor.
