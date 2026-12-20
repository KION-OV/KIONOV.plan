# CAD-07 · Wände und Konturen nachträglich bearbeiten

## Ziel und Arbeitsweg

Eine Bestandsaufnahme liegt vor. Ein Wandzug mit Fenstern muss gespiegelt werden, eine Anschlusswand braucht mehr Länge und die Ecke eines Terrassenprofils einen Radius. Wer das bearbeitet, möchte die genaue Lage sehen und bei der Maßkorrektur weder Fenster noch ihren Bezug zur Wand verlieren.

**Umformen** ist im Grundriss über die Suche und die Eigenschaften der Auswahl erreichbar. Die Auswahl entsteht mit den schon vorhandenen Werkzeugen. Bei einer Wand umfasst sie ihre Türen und Fenster. Das Werkzeug erklärt, welche Elemente mitgehen. Es zeigt, was örtlich fest bleibt. Beim Teilen behält eine Wand ihre Kennung, das neue Stück bekommt eine eigene. Die Oberfläche nennt für jede betroffene Öffnung die Zielwand.

## Bedienung

Die Mitte zeigt eine maßstäbliche Überlagerung. Der Bestand ist blass, das neue Ergebnis petrolfarben, Drehpunkt oder Achse sind beschriftet. Eingabefelder für Punkt, Richtung, Strecke oder Teilung liefern unmittelbar dieselbe Vorschau wie das Greifen im Bild. Ein einziger Bereich hält den Arbeitsauftrag, die gewählte Seite und die Folgen für abhängige Elemente zusammen. In einem kleinen Fenster wechseln **Zeichnung** und **Maße** an derselben Stelle. Nur der letzte Schritt ändert den Plan.

Eine eindeutige Anweisung auf Deutsch oder Italienisch füllt die Werte vor. Ein Sprachmodell darf nur das gewählte Werkzeug und die angegebenen Maße zuordnen. IDs, Verbindungen und die tatsächliche Fachbearbeitung bleiben im gemeinsamen Rust-Kern. Ändert sich der Plan, wird eine alte Prüfung ungültig. Eine unzulässige Trennung in einer Öffnung oder eine unmögliche Rundung erklärt die Ursache und lässt die Geometrie unverändert.

Für Profilkanten bleiben die vorhandenen Griffe und Fanghilfen nutzbar. Abrunden übernimmt die eigentliche Kreiskurve mit zwei Tangentialpunkten. Die Prüfung umfasst die Folge für einen bereits daraus entwickelten Körper. Jede Änderung muss vor der Übernahme noch korrigierbar sein.

## Bewährungsproben

- Eine schräge Gruppe mit mindestens einer rückwärts gerichteten Tür und einem Fenster spiegeln, drehen und zurücknehmen. Anschlag, Öffnungsbreite, Wandstärke, Schichten und Typen kontrollieren.
- Eine Wand außerhalb und innerhalb einer Öffnung trennen. Nur die erste Operation darf übernommen werden. Befestigte Elemente, Bemaßung und Referenzen prüfen.
- Zwei gerade Profilkanten mit vorgegebenem Radius abrunden. Tangenten, messbare Bogenlänge, Flächen- und Volumenänderung analytisch gegenrechnen. Das Projekt erneut öffnen und das Ergebnis separat in CAD-Dateien prüfen.
- Identischen Arbeitsweg bei 720, 1.024, 1.280 und 1.440 logischen Pixeln sowie mit verschiedenen Skalierungen ausprobieren.
