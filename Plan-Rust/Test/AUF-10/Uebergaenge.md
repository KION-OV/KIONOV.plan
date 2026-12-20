# Aufnahmen über Geschosse hinweg verbinden

Ein Eingangsportal ist von der Straße und aus dem Treppenhaus sichtbar. Zwischen Treppenhaus und Keller gibt es ein zweites Portal. Über diese gemeinsamen Stellen lassen sich die Aufnahmen zu einem Gebäude zusammenführen. Jede Station behält ihre Rohkoordinaten.

## Rundgang im Wohnhaus

1. **Aufmaß → Übergänge** öffnen. Alternativ über **Strg+K** nach **Übergänge im Aufmaß** suchen.
2. **Rundgang laden** öffnet eine synthetische Probe. Eine vorhandene Arbeitskopie wird erst nach Rückfrage ersetzt. Die erste Zeile steht für die lokalen Projektachsen. Fassade, Treppenhaus und Keller folgen als drei getrennte Bereiche.
3. In **Bezug** zwischen **Grundriss** und **Schnitt** wechseln. Ein Kreis markiert einen Passpunkt, ein Quadrat eine Kontrolle. Den Zeiger darüber halten, um die zugehörigen Beobachtungen zu lesen. Rechts zeigen die Stationen, welchen Weg CAD für die Einpassung verwendet. Unter **Restfehler je Marke** lassen sich die Abweichungen getrennt vergleichen.
4. Über **Marken** das Treppenhaus auswählen. Bei **T03** und **T04** jeweils **Entfernen → Ja, lösen**. In der Übersicht fehlen nun die Lage des Treppenhauses und die des Kellers. Zwei Passpunkte bestimmen die räumliche Drehung um ihre gemeinsame Achse nicht. Die Eingangskontrollen dürfen diese Lücke nicht schließen.
5. Mit **Bericht …** die Unterbrechung festhalten. Über **Rundgang laden → Entwurf ersetzen** lässt sich die vollständige Ausgangslage noch einmal laden.
6. **Stand prüfen** zeigt die Änderungen je Punkt und die bisherigen Bezüge. Mit **Übergänge übernehmen** gelangt der Entwurf in den Modellverlauf. **Strg+Z** nimmt die gesamte Änderung zurück. Das Projekt danach speichern.

## Eigene Messungen

Die Projektachsen verwenden Meter. X zeigt nach rechts, Y nach oben im Grundriss und Z nach oben im Gebäude. In der Zeichenoberfläche ist das Bildschirm-Y umgekehrt. Der Projektbezug ist lokal. Eine Vermessung im amtlichen Netz wird getrennt eingerichtet.

Unter **Marken → Marke hinzufügen** zuerst mindestens drei gut verteilte Passpunkte im Projekt anlegen. Weitere Punkte ausschließlich als unabhängige Kontrollen aufnehmen. Geeignet sind eindeutige, dauerhaft wiederauffindbare Marken mit ausreichendem Abstand. Möglichst viele Richtungen und unterschiedliche Höhen einbeziehen.

Unter **Bereiche → Bereich hinzufügen** den Standort und die Quelle auswählen. Beim Ergebnis jeder übernommenen Messung sind die Nummer und die Koordinate überprüfbar.

| Quelle | Vorgehen |
|---|---|
| Manuell | Beleg benennen und die lokalen Koordinaten eingeben. Meter für metrische Aufnahmen wählen. „Relative Kameraeinheiten“ ist für unskalierte Bildreihen vorgesehen. |
| Bildfolge | Unter **Aufmaß → Bildfolge** eine Kamerabahn berechnen, prüfen und mit dem Projekt sichern. Unter **Übergänge** die Serie auswählen und über die Nummern aus der Raumtiefe passende Punkte zuordnen. Punkte mit zu wenigen Ansichten oder Sichtwarnungen sind gesperrt. |
| Laserscan | Den Scan mit Einheit im Projekt sichern. In der Punktwolke die Nummer eines Originalpunkts ablesen. Unter **Marken** die Nummer in **Originalzeile** eingeben und **Zeile aus Scan lesen** wählen. Die Übernahme prüft den Punkt erneut am gespeicherten Scan. |

Für den nächsten Bereich dieselbe Markennummer aus **Andere Bereiche** wählen und die dortige Beobachtung angeben. Die Rolle einer Marke ist in allen Bereichen gleich. Ein Kontrollpunkt beeinflusst weder die gewählte Verbindung noch Drehung, Versatz oder Maßstab. Bewegliche Objekte oder verschiedene Stellen mit gleichem Namen ergeben fehlerhafte Zuordnungen.

Ein Punkt mit unbekannter Lage bleibt lokal. Nach Änderung einer verknüpften Kamera oder eines Scanbezugs muss die Verbindung geprüft und gegebenenfalls neu aufgebaut werden. **Bericht …** speichert die Arbeitsunterlagen in einen eigenen lokalen Ordner. Der Bericht enthält die Bereiche, die Projektkoordinaten der erreichbaren Punkte, Abweichungen und alle Bezüge. Eine gemeinsame PLY erscheint nur bei vollständiger, kontrollierter Verbindung. Die PLY enthält eine Stichprobe der Scans, die nutzbaren Bildspuren und gegebenenfalls das nachgerechnete Innere der [Tiefenkarte](Tiefenkarte.md). Die getrennte Genauigkeit der Aufnahmen bleibt zu prüfen.

## CSV für manuelle Punktlisten

Die Beispieldatei (`Punktliste.csv`, lokal) als UTF-8 mit Semikolon als Feldtrenner speichern. Die erste Zeile enthält die Überschriften. Zuerst den Projektbereich mit dem Beleg **Projekt** und Einheit **m** angeben. Für weitere Bereiche einen gemeinsamen Beleg je Bereich und die Einheit **m** oder **rel** verwenden. Zahlen erlauben Dezimalpunkt oder Dezimalkomma. Die Rollen heißen **Passpunkt** und **Kontrolle**. Markennummern bestehen aus Buchstaben A bis Z, Ziffern, Punkt, Bindestrich oder Unterstrich.

Das Format speichert freie Koordinaten. Für die Verknüpfung eines Bildpunkts oder einer Scanoriginalzeile die jeweilige Quelle direkt im Projekt wählen. Diese Belege lassen sich über die manuelle Liste nicht erzeugen.
