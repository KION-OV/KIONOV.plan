# Wohnhaus mit Anbau

Das Übungsprojekt verbindet eine Bestandsaufnahme im Modell mit dem Entwurf eines Wintergartens. Es enthält keine Daten eines realen Gebäudes. Die Maße und Verbraucherwerte sind erfunden. Der Stand ist zum Entwerfen und Prüfen gedacht.

## Ein Rundgang in sieben Schritten

1. Im Einstieg **Wohnhaus mit Anbau** wählen. Mit der Maus drehen, mit Umschalt und Ziehen verschieben und mit dem Mausrad zum Bauteil zoomen. Doppelklick passt das Haus ein. **Explodiert** trennt die Ebenen für die Bearbeitung. Die Höhen im Plan bleiben dabei erhalten.
2. **Grundriss** öffnen und mit **Strg+K** nach **#125** suchen. Das Ostfenster liegt im Erdgeschoss des Anbaus. Seine Brüstung beträgt 0,72 m. Ändere sie auf 0,86 m und prüfe die Eingabe mit **Anwenden**. Mit **Strg+Z** lässt sich der Schritt rückgängig machen.
3. **Datei → Projektstruktur** zeigt die Zuordnungen zu Grundstück, Wohnhaus, Haupthaus, Anbau und Zonen. Das Fenster lässt sich einem anderen Bereich zuordnen. Die Vorschau nennt alten und neuen Pfad. Eine gelöschte Referenz bleibt bis zur Klärung als offener Bezug sichtbar.
4. **Bestand und Umbau** zeigt auf der Ostseite des Haupthauses den Rückbau von Fenster 24 und die neue Tür 127. Für einen direkten Vergleich derselben Stelle den Ausschnitt beibehalten. Die Mengen behandeln die Öffnung getrennt von der Wand.
5. Über **Strg+K → Leitungsnetze** die Verbindungen aus dem Keller aufrufen. Ändere einen Anschlusswert und prüfe, welcher Strang sich ändert. Das Netz ist eine Topologie für Übungen. Geräte, Querschnitte, Schutzmaßnahmen, Lasten und Leitungswege sind nicht bemessen.
6. Unter **Aufmaß** den Unterschied zwischen Modell und Messung an der Ostwand prüfen. Er beträgt 27 mm. In der [Anleitung zum Feldbuch](../AUF-01/Feldbuch.md) findest du eine Übung zur Korrektur von Belegen und zur unabhängigen Kontrolle des Maßstabs.
7. Über **Planausgabe** die drei Grundrisse prüfen. Das Erdgeschoss mit Anbau benötigt in diesem Beispiel A2 bei 1:50. Die Zielwerte für Türen und Brüstungen sind Projekteinstellungen, keine baurechtlichen Vorgaben. Unter **Datei → Speichern unter** eine eigene KPLAN-Kopie anlegen.

## Was das Modell enthält

| Bezug | Im Entwurf |
|---|---|
| Keller | 2,55 m lichte Höhe, Technik und Nebenräume, Oberkante Fertigfußboden −2,88 m |
| Erdgeschoss | 3,00 m lichte Höhe, Wohnräume, Anbau mit 4 × 6 m Achsmaßen, Eingang bei ±0,00 m |
| Obergeschoss | 2,75 m lichte Höhe, Schlafzimmer und Galerie, Oberkante Fertigfußboden +3,33 m |
| Dach | Satteldach am Haupthaus und separate Flachdachplatte über dem Anbau |
| Haustechnik | Strom, Zu- und Abluft, Heizungs-Vor- und Rücklauf, Wasser und Abwasser |
| Messbezüge | Geländehöhe am Eingang, Installationszone und Fensterbank als Arbeitsebenen |
| Feldbuch | Zwei Gebäudekontrollen, eine Detailkontrolle und ein ungeprüftes Fertigungsmaß |

Die Gebäudeteile teilen sich die Geschosshöhen des Projekts. Eine Zuordnung ändert keine Geometrie. Die Geschossansicht, der Grundriss und die Listen verwenden dieselben Bauteilreferenzen. Die Phasenansicht deckt die Wände, Öffnungen und Plansymbole ab. Freie Dachkörper und Leitungen bleiben in ihren jeweiligen Bearbeitungsbereichen.

## Technische Kontrolle

Der Aufruf `KIONOV-plan-0.9.5.exe --wohnhaus-test` erzeugt einen neuen Ordner in diesem Verzeichnis. Die Anwendung erzeugt das Projekt, prüft die Geschoss- und Treppengeometrie, schreibt Pläne und Listen, exportiert IFC und liest die SQLite-Datei erneut. Der Rückvergleich betrifft das gesamte lokale Modell samt stabilen Kennungen. Die IFC-Prüfung in diesem Lauf ist eine interne Prüfung und umfasst keinen Import in einem fremden Planungsprogramm.

Die zweite Prüfung mit `node Test/Wohnhaus/Pruefen.cjs 0.9.5-01` liest unabhängig vom Rust-Kern die erzeugten Dateien und vergleicht Maße, Höhen, Phasen, Zuordnungen, Netzverbindungen und alle vier Belege. Prüfwerte (`0.9.5-01-Gegenprobe.json`, lokal) · KPLAN öffnen (`0.9.5-01/Wohnhaus.kplan`, lokal) · Geometrieprüfung (`0.9.5-01-Geometrie.json`, lokal) · Drei Grundrisse (`0.9.5-01/Plan-WH-01-A-DE.pdf`, lokal)

Mit `node Test/Wohnhaus/Geometrie.cjs 0.9.5-01` liest Node die SQLite-Projektdatei im Lesemodus. Der Test berechnet First und Traufe aus Geschosshöhen, Dachaufbau und Neigung. Er prüft für alle 38 Öffnungen die Zuordnung zur Bezugswand, die Mitte, Breite und Richtung. Die Tür zum Anbau öffnet vom Aufgang weg. Das sind geometrische Prüfungen am Entwurf. Die Zugänglichkeit oder die baurechtliche Zulässigkeit des Grundrisses sind offen.

Die erste Testausgabe im Unterordner 0.9.5 bleibt als Vergleich erhalten. Zum Weiterarbeiten bitte das korrigierte Modell 0.9.5-01 oder das Beispiel im Einstieg öffnen.
