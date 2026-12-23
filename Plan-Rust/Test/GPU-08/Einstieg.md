# Große Projekte öffnen

Im Projektfenster über **Datei → Öffnen** eine große lokale `.kplan` wählen. Bei aktiviertem GPU-Modus und lokalem Arbeitsordner startet ab 3 MiB ein eigener Einstieg. Derselbe Weg gilt für den Start mit einem Projektpfad.

**Vorschau · nur Ansicht** erscheint, sobald die ersten darstellbaren Bauteile verfügbar sind. Die linke Maustaste dreht, Umschalt und Ziehen verschiebt den Ausschnitt, das Rad zoomt. **Übersicht** führt zurück zur Ausgangsansicht. Der letzte Blickwinkel wird nach einer kurzen Pause gespeichert. Der Dateiname und die Nummer der zur Prüfung eingelesenen Revision stehen im Fenster.

- Beim ersten Öffnen liest die App zunächst einen Ausschnitt der Geometrie. Andere Geschosse, technische Objekte und Details können bis zum vollständigen Aufbau fehlen.
- Ein vorbereitetes Projekt lädt eine vereinfachte 3D-Szene und die zuletzt passende Kamera. Der Stand ist an den Speicherort und den Fingerabdruck der Revision gebunden. Bei einem neuen Stand baut die App die Vorschau wieder auf. Eine Vorschau aus einer älteren Programmversion wird noch einmal angezeigt und nach dem Öffnen neu geschrieben. Bis dahin können Laibungen an Lufträumen fehlen und Holzbalkendecken am Rand grau erscheinen.
- Während der Vorschau kannst du navigieren. Auswählen, Messen, Ändern und Freigeben sind erst am geprüften Modell möglich. Für eine Maßprüfung warten, bis der betreffende Bereich vollständig sichtbar und anwählbar ist.
- **Abbrechen** oder die Escape-Taste beendet das Öffnen und bringt dich zum vorherigen Stand zurück. Das gilt auch, wenn die Projektprüfung einen Fehler meldet.

Die Dateien `.kview` und `.blick` liegen am Arbeitsplatz im Unterordner `3D` der lokalen Arbeitsstände. Sie enthalten abgeleitete Gebäudedaten und gehören auf denselben geschützten Rechner wie die Zeichnung. Zum Übergeben des Projekts werden die `.kplan` und ihr zugehöriger Medienordner benötigt. Die Vorschau lässt sich daraus neu aufbauen.
