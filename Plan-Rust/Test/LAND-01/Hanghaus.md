# LAND-01 · Wohnhaus am Hang

Der Prüffall verbindet das dreigeschossige Wohnhaus mit Keller, zwei Wohnebenen, Anbau, Treppen, Satteldach und Technik mit einem synthetischen Hanggrundstück. Die Garage besitzt vier bearbeitbare Wände, eine Toröffnung, eine Nebentür, ein Fenster, eine Bodenplatte und ein Flachdach. Die Zufahrt, der Zugang und die Terrasse sind im Gelände abgegrenzte Belagsflächen. Die restliche Grünfläche zeigt den Garten.

## Direkt ausprobieren

1. Im Windows-Startfenster **Wohnhaus am Hang** wählen. Alternativ über **Strg+K** suchen oder nach dem lokalen Build [KIONOV-Hanghaus.cmd](../../KIONOV-Hanghaus.cmd) verwenden. Aus den Quellen im Verzeichnis Plan-Rust mit `cargo run --locked -- --hanghaus` starten.
2. In 3D unter **Eigenschaften → Grundstück** zuerst **Zufahrt**, dann **Garten** wählen. Die Garage steht auf der Straßenseite. Die Terrasse schließt an den Wintergarten an. **Geschosse** öffnet die üblichen Hausdaten. Bei ausgewähltem Bauteil über **‹ Geschosse** zur Übersicht zurückkehren.
3. **+30 cm** und **Höhe prüfen** wählen. Die rechte Spalte zeigt die Änderung für das gesamte Haus einschließlich Garage, den Weg, die Terrasse und die Erdmengen. Der 3D-Bereich zeigt bis zur Übernahme den gespeicherten Modellstand. Das überhöhte Geländeprofil rechts zeigt die vorgeschlagene Oberfläche bei X = 12 m.
4. Über **Verwerfen** zur Ausgangslage zurückkehren. Mit **Saldo minimieren** den lokalen Rechenkern eine Höhenlage vorschlagen lassen. Für eine eigene Variante das Zentimeterfeld ziehen oder anklicken und einen Wert zwischen −40 und +40 eingeben. Die Zahl ist immer auf 640,00 m bezogen.
5. Mit **Höhe übernehmen** den Vorschlag als einen Schritt in das Modell übernehmen. Strg+Z nimmt die Änderung zurück. Datei → Speichern sichert das Modell als `.kplan`.
6. **Höhenlinien und Erdmengen** öffnet die ausführliche Karte des übernommenen Stands. Die Messfläche, die geplante Fläche und die Differenz lassen sich dort getrennt untersuchen.

## Messdaten und Höhenbezug

**H1** ist ein frei gewählter lokaler Übungsbezug. Im Modell ist die Oberkante des fertigen Erdgeschossbodens ±0,00. Der Ausgangswert entspricht in H1 einer Höhe von 640,00 m. Eine Variante ordnet dem Projekt-Null eine neue H1-Höhe zu. Die Gebäudegeometrie behält ihre lokalen Koordinaten. Die Messung bleibt fest. Nur die Planung zwischen den Anschlusspunkten und den festen Außenrändern wird neu gerechnet. Der Höhenplan wird auf Millimeter gerundet.

- [Bestand.csv](Bestand.csv) enthält 25 synthetische Messpunkte über 30 × 30 m. X zeigt nach Osten, Y nach Süden, Z nach oben. Der Bestand sinkt nach Süden um 9 % und steigt nach Osten um 1 %.
- [Kontrolle.csv](Kontrolle.csv) enthält vier zusätzliche Prüfwerte. Die Kontrollpunkte werden weder zur Bildung des Netzes noch zur Einstellung der Höhe verwendet.
- Im Dialog **Erdarbeiten** unter **Bestand → Unabhängige Höhenkontrolle** eine lokale CSV mit `K;ID;X;Y;Z` in Metern öffnen. Die Kontrolle ist auch für andere Bestandsnetze verfügbar. Sie zeigt die interpolierte Höhe minus Kontrollhöhe in Millimetern an. Bei unbekanntem Lage- oder Höhenbezug zuerst die Vermessungsunterlagen prüfen.
- Pro Prüfung sind maximal 256 getrennte Kontrollpunkte möglich. Die Kontrolle bleibt im offenen Dialog. Bei Austausch des Bestands beginnt sie neu. Doppelte Kennungen, identische Messorte und Punkte außerhalb des Netzes werden abgewiesen.

## Wie die Varianten entstehen

80 Höhenpunkte und feste Bruchlinien definieren die Planung. Der Straßenrand bleibt fest. Das Garagentor liegt nach 8 m Zufahrt, der Hauseingang nach 12 m Zugang. Beide Außenanschlüsse liegen 4 cm unter dem Erdgeschossboden. Die 3,50 m tiefe Terrasse fällt um 2 % zum Garten. Negative Prozentwerte bedeuten ein Gefälle von der Straße zum jeweiligen Gebäude.

**Saldo minimieren** bewertet ausschließlich die Differenz von Abtrag und Auftrag. Die Suche schätzt den Nulldurchgang im erlaubten Bereich aus den beiden Randlagen und rechnet die benachbarten Zentimeterstufen nach. Die manuelle Übernahme und der lokale Vorschlag verwenden denselben Rust-Kern. Es sind kein Konto und kein Datentransfer erforderlich.

## Grenzen

Die Bilanz vergleicht zwei Geländeoberflächen einschließlich der Gebäudegrundfläche. Kellerbaugrube, Materialschichten, Auflockerung und Gründung sind nicht abgezogen. Die Garage nutzt eine Türöffnung als Tor. Der Garten ist eine modellierte Oberfläche ohne Pflanzenkatalog. Die Anschlusspunkte sind für dieses Beispiel festgelegt. Nach dem Verschieben von Bauteilen sind sie erneut zu prüfen. Wird ein anderes Bestands- oder Zielnetz eingesetzt, entfällt die spezielle Höhenvariante. Die allgemeinen Erdarbeiten bleiben verfügbar.

Die Zufahrt fällt zum Garagentor. Entwässerung, barrierefreie Erschließung, Lichtschächte für die Kellerfenster, Stützkonstruktionen und Baugrund müssen gesondert geplant werden. Das Modell dient der Entwurfsprüfung. [Prüfergebnisse](Pruefbericht.md) und [weitere Arbeitspakete](../../Roadmap.md#grundstück-und-gelände).
