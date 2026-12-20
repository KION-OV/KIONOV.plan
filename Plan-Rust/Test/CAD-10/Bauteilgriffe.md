# Ein Fenster direkt am Bauteil ändern

## Der kurze Weg

1. Eine **Kopie** von Wand-122.kplan (`0.9.9-Fenster-02/Wand-122.kplan`, lokal) öffnen. Im Erdgeschoss über **Strg+K** nach **125** suchen und das Fenster an der östlichen Außenwand des Anbaus auswählen. **Am Bauteil ändern** öffnen. Derselbe Befehl steht auch in der Suche bereit. Bei einer anderen Vorauswahl oben im Editor **Fenster #125** wählen.
2. **Mitte** und **Sturz fest** wählen. Im 3D-Bild die Unterkante am farbigen Griff nach oben ziehen. Oder direkt in die Maßzahl klicken, **105 cm** eintippen und mit **Enter** einsetzen. Beim Wechsel in den **Schnitt** bleibt der ungespeicherte Entwurf sichtbar.
3. Unter **Ansicht** oder **Grundriss** die Breite anklicken und **2,60 m** setzen. Ohne Einheit gilt Millimeter. Die Mitte bleibt auf der Wandachse in 2.200 mm Abstand ab Wandanfang A. Jede Laibung rückt um 100 mm nach innen.
4. Über **Maße prüfen** den Stand mit der Ausgangsgeometrie vergleichen. Bei Bedarf **Korrigieren** wählen. Erst **Fenster übernehmen** ändert das Projekt. Das geänderte Fenster bleibt ausgewählt. **Strg+Z** nimmt die gesamte Bearbeitung zurück.

Bei wenig Platz zwischen **Zeichnung** und **Maße** umschalten. **Einpassen** zeigt wieder die ganze Wand. Im freien Teil der 3D-Ansicht mit der Maus drehen, mit Umschalt verschieben und mit dem Rad zoomen. Ist eine Achse kaum sichtbar, die Ansicht drehen oder die Zahl direkt eingeben. Die Zeichnung zeigt die gewählte Wand mit ihren Öffnungen. Für die Einordnung im ganzen Haus den Editor verlassen und 3D öffnen.

## Dieselbe Aufgabe als Text oder per Sprache

**Auftrag eingeben** öffnen. Auf einem schmalen Bildschirm heißt die Aktion **Auftrag**. **Beispieltext** setzt einen eindeutigen Satz ein. Alternativ über **Diktieren** einen Satz einsprechen und die Transkription vor der Prüfung lesen.

> Fenster Brüstung 1050 mm, Breite 2600 mm, Sturz fest, Mitte halten

**Auftrag prüfen** verarbeitet diesen Text direkt auf dem Rechner. **Freies Beispiel → Lokale KI beauftragen** lässt das ausgewählte lokale Modell die Maße eines frei formulierten Auftrags zuordnen. In beiden Fällen zeigt der Entwurf die herangezogenen Angaben. Mit **Bisher** und **Vorschlag** die Unterschiede kontrollieren. Über **In den Entwurf** die Werte weiterbearbeiten. Bei Ablehnung bleibt der bisherige Entwurf erhalten.

Für ChatGPT unter **KI und Konto** anmelden und das für dieses Konto verfügbare Modell testen. **ChatGPT-Freigabe prüfen** zeigt den genauen Auftrag und die Anweisung. Nur **Einmal senden** übergibt den angezeigten Text. Der Text selbst kann vertrauliche Angaben enthalten. Der Agent kann weder das Haus freigeben noch das Fenster ohne deine Übernahme ändern.

## Was ändert sich?

| Maß | Bisher | Vorschlag | Nach manueller Korrektur |
|---|---:|---:|---:|
| Rohbaubreite | 2.800 mm | 2.600 mm | 2.600 mm |
| Brüstung ab Geschoss | 720 mm | 1.050 mm | 1.080 mm |
| Oberkante | 2.300 mm | 2.300 mm | 2.300 mm |
| Öffnungshöhe | 1.580 mm | 1.250 mm | 1.220 mm |
| Fläche der Öffnung | 4,424 m² | 3,250 m² | 3,172 m² |
| Rahmen außen bei umlaufend 19 mm Fuge | 2.762 × 1.542 mm | 2.562 × 1.212 mm | 2.562 × 1.182 mm |

Mit **Höhe fest** wandert die Oberkante beim Anheben der Brüstung mit. Mit **Sturz fest** bleibt die Oberkante auf 2.300 mm. Werden bei der Breite **Anfang** oder **Ende** gewählt, bleibt die entsprechende Laibung in Richtung A nach B fest. Die Bildschirmseite hängt vom Blick auf die Wand ab.

## Die Tür daneben

Bei Tür #126 ist der Bandpunkt in Richtung der Wand #123 am Anfang der Öffnung. **Anfang** wählen und die Breite von 2.600 auf 2.100 mm ändern. Die Tür öffnet weiterhin in derselben Richtung. Wird eine Tür in umgekehrter Richtung gezeichnet, zum Fixieren des Bandpunkts **Ende** wählen.

**Prüfumfang** · Der Editor dient der geometrischen Bearbeitung von Fenstern und Türen. Ein unveränderter Sturzbezug ist keine Aussage zur Tragfähigkeit. Anschlüsse, Schutzanforderungen, erforderliche Freiräume und Bestellmaße benötigen eigene fachliche Prüfung. [Prüfbericht](Pruefbericht.md) · [Verlauf](../KER-07/Verlauf.md) · [Schichten und Typen](../KER-05/Wandtypen.md)
