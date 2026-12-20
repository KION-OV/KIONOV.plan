# Woher stammt dieser Wert?

Öffne **Wohnhaus mit Anbau**. Suche mit **Strg+K** nach **#122** und wähle die Ostwand im Erdgeschoss aus. In den Eigenschaften steht **Quellen am Bauteil**. Dieselbe Ansicht erreichst du über die Suche oder über **Aufmaß → Bauteilquellen** für die gerade ausgewählte Messung. Eine Öffnung und ihre Wand kannst du oben im Auswahlfeld wechseln. Die Angaben sind auf Wände, Türen, Fenster und Längen von Strecken beschränkt.

## Zahlen, die du vergleichen kannst

- Die Wand ist im Grundriss 6.000 mm lang. Das synthetische Lasermaß WH-122 beträgt 5.973 ± 2 mm. Die Differenz von 27 mm ist größer als die angegebene Messunsicherheit und liegt auch außerhalb des Projektziels von 20 mm. Die Messunsicherheit ist keine Bautoleranz.
- Wähle **Nettofläche**. Von 6 × 3 m werden 2,8 × 1,58 m für das Fenster 125 abgezogen. Es bleiben 13,576 m² auf der Wandachse. Die Materialmengen enthalten zusätzlich Laibungen, Stöße und Plattenränder.
- Wähle **Tragschicht**. Die Wand ist als Mauerwerk geplant. Ob dort wirklich Mauerwerk vorhanden ist, bleibt ohne eigenen Beleg ungeklärt. Eine Längenmessung bestätigt keinen Baustoff.

Bei schmaler Ansicht führt eine gewählte Zeile zum Beleg. Über **Alle Werte** gelangst du zur Liste zurück.

## Einen Verdacht festhalten, prüfen oder verwerfen

1. Wähle die Eigenschaft, dann **Beleg ergänzen**. Als Annahme kannst du zum Beispiel „Mauerwerk hinter dem Putz vermutet, Öffnung an der Laibung prüfen“ eingeben.
2. **Beleg prüfen** zeigt den vorgesehenen Eintrag. Mit **Korrigieren** gehst du zurück. **Abbrechen → Ja, verwerfen** lässt den bisherigen Stand erhalten.
3. **Beleg übernehmen** sichert den Eintrag im aktuellen Entwurf. Die Projektdatei speicherst du danach wie gewohnt mit **Strg+S** oder als neue Kopie mit **Strg+Umschalt+S**.
4. Eine belegte Beobachtung kann später über **Planwert bestätigen** mit Quelle und Protokoll festgehalten werden. War ein Beleg falsch zugeordnet, wähle **Angabe verwerfen** und gib den Grund an. Im **Verlauf** bleiben die früheren Einträge mit ihren damaligen Werten erhalten. Im Plan nimmt **Strg+Z** den letzten Schritt zurück.

## Ein Maß in den Plan übernehmen

Wähle die Zeile **Länge** und **Maß übernehmen**. Kontrolliere Instrument, Messwert, Unsicherheit und Protokoll. Wähle **Beleg prüfen**. Bei eingeschaltetem *Wandanschlüsse mitziehen* bleibt Punkt A fest, Punkt B wandert 27 mm. Auch Wand 123 und Tür 126 verschieben sich. Die Türbreite bleibt erhalten. Bei einer offenen Maßbindung oder einem ungültigen Anschluss kann die Änderung scheitern. Die Änderung des Modells und der zugehörige Beleg werden gemeinsam übernommen.

Die bisherige Messung bleibt im Feldbuch. Da sie zur Anpassung diente, gilt sie für dieses Bauteil nicht mehr als unabhängige Kontrolle. Für eine neue unabhängige Prüfung die Strecke erneut vor Ort messen und eine eigene Belegnummer und Quelle verwenden. Das Kopieren oder bloße Umbenennen eines alten Protokolls liefert keine neue Messung. Ein Fertigungsmaß braucht weiterhin eine gesonderte Kontrolle vor Ort.

## Ein Vorschlag aus dem Detail

Ein offener Detailauftrag lässt sich beim betreffenden Wert ansehen. Übernommen wird er nach der Prüfung im Detail oder beim gemeinsamen Wandtyp. Mit **Verlauf** lassen sich der vorherige Wert, die vorgeschlagene Änderung und die tatsächlich übernommene Fassung unterscheiden. Die Herkunft *KI-Vorschlag* bleibt auch nach einer eigenen Korrektur erkennbar. Sie ersetzt keine Materialprüfung am Bestand.

**Bericht …** erzeugt im gewählten Ordner ein eigenes Verzeichnis. Es enthält die heutigen Werte und den Prüfverlauf als CSV sowie die numerischen Einzelangaben als JSON. Längen im JSON sind in Mikrometern gespeichert, die Werte der ursprünglichen Feldbuchmessung sind als Millimeter gekennzeichnet. Die Ausgabe kann Belegtexte und den Auftrag aus der Detailprüfung enthalten. Sie bleibt lokal. Die Prüfsummen im Projekt dienen der Integritätskontrolle, eine Signatur oder Identitätsprüfung des Prüfers ist damit nicht verbunden.
