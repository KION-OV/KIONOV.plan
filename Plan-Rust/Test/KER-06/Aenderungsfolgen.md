# Wenn ein Fenster wandert

Wandansicht (`../Fenster/0.9.8/720/Folgen.png`, lokal) · Mengen und Kosten (`../Fenster/0.9.8/1280/Wandmengen.png`, lokal) · Planverweise (`../Fenster/0.9.8/720/Planbezuege.png`, lokal) · [Prüfprotokoll](Pruefbericht.md)

## Eine Änderung prüfen

1. Im Wohnhaus **Strg+K** drücken und **125** suchen. Das Ostfenster im Anbau auswählen. Bei einer einfachen Zeichnung genügt ein Klick auf eine Wand, eine Tür oder ein Fenster.
2. **Änderungsfolgen** in den Eigenschaften oder über die Suche öffnen. Bei einer Öffnung erscheint ihre Trägerwand. Ohne Auswahl beginnt der Vergleich im aktiven Geschoss. Oben zwischen einzelner Wand, zugeordnetem Gebäudeteil, Geschoss und Projekt wechseln.
3. **Wand prüfen** oder **Bereich prüfen** wählen. Die zweite Ansicht bestätigt nur den internen Vergleichsstand. Danach mit **Zum Plan** zurückkehren. Die Reihenfolge spielt eine Rolle. Erst nach dieser Bestätigung steht ein früherer Wert zum Vergleichen zur Verfügung.
4. Fenster 125 auf der Ostwand manuell 125 mm in Richtung Achsende B versetzen. Die Innenkante liegt im Beispiel vorher bei 800 mm und danach bei 925 mm ab A. Das zweite Ende wandert von 3.600 auf 3.725 mm. Die Öffnung bleibt 2.800 mm breit. Für diese Probe alternativ einen ausgewählten Fachauftrag verwenden und seine konkreten Koordinaten vor der Übernahme prüfen.
5. Die Eigenschaften zeigen **Änderungsfolgen prüfen**. Bei Auswahl des Projekts stehen die geänderten Wände zuerst. In der Wandansicht ist die frühere Lage gelb markiert. Die aktuelle Öffnung anklicken, um die Maßkette und den Vergleich zu lesen. Im schmalen Fenster **Werte** wählen.
6. Unter **Mengen & Kosten** die Nettofläche auf der Wandachse mit den Materialmengen vergleichen. Die Nettofläche enthält den vollen Abzug der Öffnung. Die Schichten folgen dagegen den tatsächlichen Gehrungen und Laibungen. Die Abrechnungsmenge berücksichtigt zusätzlich die eingestellte Grenze für das Übermessen. Ein fehlender Preis bleibt offen.
7. Unter **Planbezüge** einen betroffenen Inhalt öffnen. Geschosspläne und die am Bauteil gezeichneten Details sind direkt zugeordnet. Schnitte und Fassaden sind Prüfhinweise. Maßgeblich ist die tatsächliche Sichtbarkeit. Nicht platzierte Ansichten besitzen noch keinen Planverweis.
8. Vor dem Bestätigen bei Bedarf mit **Bericht …** die bisherigen und die neuen Werte lokal sichern. Enthalten sind alle Wände des gewählten Bereichs, auch unveränderte, mit ihren Kennungen, Schichten, Öffnungen und Preisquellen. **Abbrechen** erhält die offene Prüfung. **Strg+Z** im Plan nimmt eine Bestätigung gemeinsam zurück.

Nützlich zum Nachvollziehen ist die Messreihe mit zwei Gebäuden (`0.9.8-01/Gegenrechnung.json`, lokal). Das Endprojekt (`0.9.8-01/Wandvergleich.kplan`, lokal) enthält zusätzlich zum Wohnhaus eine separate Testwand mit Tür auf dem Nebengrundstück und drei synthetische Planblätter. Die Beträge sind frei gewählt. Im fertigen Projekt sind die Vergleiche bereits bestätigt. Die Zwischenstände sind im [Protokoll](Pruefbericht.md) verlinkt.
