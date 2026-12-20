# Laserscans einpassen

**KIONOV.plan → Wohnhaus mit Anbau → Aufmaß → Laserscans**

## Zwei Stationen im selben Raum prüfen

1. **Beispiel laden** zeigt zwei synthetische Messungen des Eingangs. Petrol steht für den Bezug A, Orange für den zweiten Standpunkt B. A, B oder beide lassen sich getrennt anzeigen. Ziehen dreht, Umschalt und Ziehen verschiebt, das Mausrad vergrößert. **Übersicht** setzt den Blick zurück. **Von oben** zeigt die Draufsicht.
2. **Punktpaare** öffnet die gemeinsamen Stellen. Fünf Passpunkte bestimmen die Lage. Drei unabhängige Kontrollen bleiben bei deren Berechnung unberücksichtigt. Entweder Werte in Metern eingeben oder **In A wählen** und **In B wählen** anklicken. Ein Klick in die Punktwolke liest einen dargestellten Messpunkt aus. Bei Überdeckung eine zweite Blickrichtung prüfen. Der Klick trifft den in der Ansicht nächstgelegenen Punkt der Auswahl.
3. Über **Einpassen** die Stationen zusammenführen. **Vorher** zeigt die ursprüngliche Lage. Bei kleinen Fenstern führt **Stationen und Werte** zu den Kennzahlen. Unter **Punktpaare** lassen sich die Abweichungen für jede Messstelle einzeln prüfen. Eine Änderung verwirft die berechnete Zuordnung. **Lage verfeinern** lässt einen zusätzlichen Abgleich gemeinsamer Messpunkte zu.
4. Zum Gegencheck eine Y-Koordinate von K2 um 0,027 m verändern und erneut einpassen. Die Lage bleibt gleich und die Kontrolle fällt auf. Den Wert zurücksetzen oder das Beispiel neu öffnen.
5. Unter **Lage** den Bezug zum Gebäude wählen. **Eigener Ursprung** lässt den Projektbezug bewusst offen. **Lokal einsetzen** verwendet die Position des Stationsursprungs in den Projektachsen und einen Winkel. **Landeskoordinaten** setzt einen geprüften Projektbezug voraus. Die App rechnet nur mit dem gewählten lokalen Bezug. Sie führt keine Transformation zwischen verschiedenen nationalen Systemen durch.
6. **Bericht …** sichert den gewählten Stand einschließlich der räumlichen Drehmatrix, Verschiebung und Prüfsummen in einem neuen Ordner. **Stand prüfen** zeigt die vorgesehenen Verknüpfungen, Lage und Kontrollen. Ist noch kein Projektpfad vorhanden, zunächst **Projekt speichern …** wählen. Dann **Scanstand übernehmen**, das Aufmaß schließen und die Projektdatei speichern. Ein ungeprüfter Stand bleibt als solcher sichtbar. Die Übernahme fügt keine konstruktiven Bauteile hinzu.
7. **Strg+Z** löst die Verknüpfung. Die Originalbelege bleiben erhalten. Zum Verschieben eines Projekts die Datei und ihren benachbarten Ordner mit der Endung `.kplan.Daten` zusammenhalten. Beim nächsten Öffnen prüft **Laserscans** die Originale und lädt die letzte Zuordnung. **Gespeichert** zeigt weitere Stände.

## Eigene Daten

**A öffnen …** liest auch einen einzelnen Scan. Vor der Auswahl die Eingabeeinheit festlegen. Bei einer falschen Einheit die Aufnahme mit korrigierter Einheit erneut einlesen. Über **Depot** stehen bereits eingelesene Dateien aus der mobilen Erfassung zur Auswahl. **B öffnen …** ergänzt eine zweite Station. Für weitere Vergleiche kann A wiederverwendet werden.

| Format | Verwendete Daten | Grenzen dieses Standes |
| --- | --- | --- |
| E57 | Gültige kartesische und umgerechnete sphärische Punkte. Eingebettete Stationslagen werden einmal angewandt. | Meter, maximal 4.096 interne Stationen. Eine E57-Datei gilt als gemeinsamer Bestand. Bilder und Scannerparameter werden nicht ausgewertet. |
| LAS und LAZ | Dekodierte Koordinaten nach Skalierung und Offset, Farbe falls vorhanden. Als zurückzuhalten gekennzeichnete Punkte bleiben ungenutzt. | Einheit und Höhenbezug am Original prüfen. Attribute wie Klassifikation oder Wellenform bleiben in der Originaldatei. |
| PLY | ASCII sowie binär in beiden Byte-Reihenfolgen, benannte skalare x-, y-, z- und optionale Farbspalten. | Der erste Datenblock muss die Punkte enthalten. Nachfolgende Flächen werden nicht als Flächenmodell übernommen. |
| XYZ | Eine Zeile pro Punkt, X Y Z, optional Intensität und/oder RGB im Bereich 0 bis 255. | Dezimalpunkt. Trennzeichen sind Leerraum, Komma oder Semikolon. Eine optionale Punktanzahl in der ersten Zeile muss stimmen. |

**Vorlage …** schreibt eine CSV mit Beispieldaten. Spaltenfolge und Zuordnung B nach A beibehalten. Als Bezeichnung der Punktart sind Pass oder P sowie Kontrolle oder K zulässig. Die Zahlen in dieser Liste stehen unabhängig vom Dateiformat immer in Metern. Dezimalpunkt und Dezimalkomma sind bei Semikolon als Spaltentrenner zulässig. Die Einpassung skaliert das Ergebnis nicht. Drei nicht kollineare, räumlich verteilte Passpunkte sind das Minimum. Für die Lageprüfung mindestens zwei zusätzliche, unabhängig gewählte Punkte erfassen.

Pro Vergleich werden für die Vorschau und Verfeinerung bis zu 49.152 Punkte je Datei reproduzierbar ausgewählt. Alle gültigen Punkte fließen in die Anzahl und die Grenzen der Aufnahme ein. Diese Ansicht ist eine erste Prüfung des Zusammenhangs. Maßgebende Fertigungsmaße sind gesondert vor Ort zu bestätigen.
