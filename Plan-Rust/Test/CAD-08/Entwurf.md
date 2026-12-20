# CAD-08 · Aus dem Profil ein Bauteil entwickeln

Der vorhandene Grundriss dient als Ausgangspunkt. Dietmar hat eine Platte, eine gedrehte Abdeckung oder ein Profil für einen gebogenen Rand im Kopf. Er wählt die geschlossene Kontur einmal und kann sie auch nach der ersten Übernahme korrigieren. Er muss weder Dreiecke markieren noch Modellpunkte nachzeichnen.

## Fachlicher Ablauf

**Profile zeichnen** bleibt das Werkzeug für die Außenkontur, bemaßte Knoten, Aussparungen und exakte Kurven. **Körper aus Profil** führt zur Auswahl von Geschoss, gespeichertem Profil und Verfahren. Der Dialog ist über Modell sowie die Befehlssuche erreichbar. Fehlt ein Profil, führt die erste Aktion zurück zum Zeichnen. Im leeren Projekt lassen sich mit einem eindeutig gekennzeichneten Beispiel alle Verfahren ausprobieren.

- Für eine Extrusion legt der Planer die Unterkante über dem Geschoss, die Höhe und auf Wunsch den seitlichen Versatz fest. Das Loch im Profil bleibt in jeder Höhe frei.
- Für ein Drehteil setzt er die Drehachse außerhalb des Querschnitts, Start- und Öffnungswinkel sowie die Lage. In der Querschnittszeichnung ist die Achse sichtbar. Der Querschnitt bleibt auch bei einem Teilbogen konstant.
- Bei einer Profilführung bleibt der Querschnitt normal zur Führung. Zulässige Abschnitte und Übergänge sind vor der Übernahme eindeutig. Eine Schleife, die das Profil in sich selbst führen würde, braucht eine Korrektur.

## Darstellung

Der größte Bereich bleibt dem Arbeitsobjekt vorbehalten. In der Vorschau kann man den Körper drehen und eine Schnittlage wählen. Am Maßstab des Profils lässt sich die Abweichung zur Polygonansicht kontrollieren. Die Vorschau zeigt Durchbrüche mit nachvollziehbaren Innenkanten. Die abgeleitete Schnittfläche steht neben Höhe und Volumen. Unterschiedliche Darstellungsgenauigkeiten ändern keine Modellwerte.

Der Eigenschaftenbereich ordnet zuerst das Verfahren und seine benötigten Maße an. Darunter folgen Querschnitt und Berechnung. Schmale Fenster wechseln zwischen Objekt und Eingabe. Ein lokal verstandener Maßauftrag erzeugt ebenfalls einen Entwurf. Die Ansicht zeigt die Quelle, das bisherige und das vorgeschlagene Volumen sowie die geänderten Parameter. Bis zur Übernahme bleibt das Projekt unverändert.

## Modell und Fehlerfälle

Der Körper kennt die stabile Kennung des Geschosses und des Quellprofils. Eine Änderung am Profil aktualisiert die abhängigen Körper gemeinsam oder wird vor der Übernahme mit benannter Ursache abgelehnt. Ein verwendetes Profil lässt sich nur nach dem Auflösen der Abhängigkeit löschen. Eine Rücknahme stellt Referenzen und Geometrie wieder her. Die Körper sind in KPLAN und im 3D-Modell enthalten. Die geometrische Menge erhält ihre Einheit aus der Konstruktion.

Prüfstücke sind ein Prisma mit Schacht, ein orthogonaler und ein schief geführter Querschnitt, ein Vollring und ein Segment sowie die Nische aus CAD-05. Handrechnung und Schnittkontrolle sind von der Darstellung getrennt. Das Prüfprotokoll nennt die Grenzen der Geometrie und den Umfang der Ausgabe.
