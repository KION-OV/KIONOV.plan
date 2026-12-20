# ENT-01 · Fenster im Vorentwurf

## Ausprobieren

Über die Befehlssuche **Gebäude entwerfen** auf einem leeren Blatt starten. Für den lokalen Vergleich 12 m Achsbreite und 9 m Tiefe einstellen. Als Auftrag eingeben

> Wohnen 30 m² Süd, Küche 13 m² neben Wohnen, zwei Schlafzimmer je 14 m², Bad 7 m², Eingang West, Fensteranteil 22 %, Brüstung 60 cm, Fensterhöhe 1,80 m

1. **Lokal entwerfen** wählen und die drei Vorschläge im **Flächenvergleich** gegenüberstellen.
2. In Variante B den **Grundriss** öffnen. Ein Fenster anklicken oder in der Liste auswählen. **Mitte** misst ab Anfang der Wandachse. Breite und Höhe beziehen sich auf die Öffnung. Die Brüstung wird ab Geschossnull gemessen.
3. Fenster 1 um 100 mm schmaler machen und die Mitte um 50 mm in Achsrichtung verschieben. Brüstung auf 0,75 m und Höhe auf 1,65 m stellen. Die Oberkante bleibt bei 2,40 m. Raumbezug und tatsächlichen Fensteranteil prüfen. Wenn eine zum Ziel passende Breite im lokalen Suchbereich liegt, lässt sie sich im Vorschlag prüfen.
4. **3D** wählen. Ziehen dreht, das Mausrad zoomt, ein Doppelklick stellt die Kamera zurück. Zwischen den Varianten wechseln. Die Korrektur gehört zu B. In derselben Variante bleibt die Auswahl beim Ansichtswechsel erhalten.
5. Mit **Ins Modell übernehmen** die geprüfte Variante als bearbeitbares Geschoss übernehmen. Strg+Z nimmt die Übernahme als Ganzes zurück. Im Projekt bleibt die übernommene Geometrie erhalten. Der Variantenvergleich ist eine Vorschau für die laufende Sitzung.

## Berechnung und Grenzen

Die lokale Suche ist regelbasiert und benötigt kein Konto. Sie teilt die Räume entlang eines Flurs auf und vergleicht Anordnung und Orientierung. Für jeden Raum außer dem Flur teilt sie die gewünschte Öffnungsfläche durch die Fensterhöhe. Die Breite wird auf 1 bis 3 m und die verfügbare Achslänge abzüglich 0,70 m begrenzt. Ein ausdrücklich gesetztes Prozentziel beeinflusst die Bewertung der Varianten. Im erzeugten CAD-Modell wird die Summe der tatsächlichen Außenfensteröffnungen durch die berechnete Raumfläche geteilt. Abweichungen über einem Prozentpunkt werden bei vorgegebenem Ziel gemeldet.

Ohne Angaben gilt für die Suche ein Richtwert von 16 %, 0,90 m Brüstung und 1,50 m Höhe. Die lokalen Vorgaben gelten gemeinsam für alle Räume. Änderungen an einzelnen Fenstern prüft der CAD-Kern gegen Wand, benachbarte Öffnungen und Innenachsen. Ein Sprung in einen anderen Raum bei der direkten Fensterkorrektur wird abgewiesen. Die Flächenquote enthält auch den späteren Rahmenanteil. Sie liefert keinen Tageslichtnachweis. Das Beispiel umfasst ein einzelnes Geschoss mit Bodenplatte, ohne Dach und Verschattung.

Bei strukturierten Vorschlägen ist `window_z` optional. Jeder Eintrag enthält Brüstung und Höhe in Metern in derselben Reihenfolge wie `windows`. Bei alten Vorschlägen ohne diese Liste gelten die CAD-Standardwerte. Ein externer Modellaufruf erfordert weiterhin die Freigabe am Konto.

## Wiederholen

Im Ordner Plan-Rust mit eingerichteter Rust-Umgebung ausführen. Die Umgebungsvariable ist optional. Sie aktiviert den zusätzlichen Speichertest in einem vorhandenen lokalen Ausgabeordner. Der Test wählt einen freien Dateinamen.

```powershell
$env:KIONOV_ENT_FENSTER=(Resolve-Path ../../output).Path
cargo test --locked --offline -p kionov-plan -- entwurf --test-threads=3
```

## Prüfprotokoll vom 14. Dezember 2026

Der vollständige Workspace-Lauf bestand 915 Tests. Davon entfallen 801 auf die Anwendung, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Die interaktive Roadmap bestand den Offline-Test in Edge bei fünf Breiten. Der Journaltext steht in Roadmap.md. Das erzeugte Roadmap.html mit dem unveränderten Paketbestand blieb bytegleich.

Der lokale Durchlauf erzeugt drei Varianten für dasselbe Raumprogramm. In B ändert der Test nur das erste Fenster. Die Rückkehr zu A liefert wieder dessen ursprüngliches CAD-Modell. Unzulässige Maße, fehlerhafte Einheiten, widersprüchliche Vorgaben und eine unvollständige Höhenliste werden zurückgewiesen. Die Änderung beeinflusst die gerenderte Geometrie. Nach Übernahme, Rücknahme, Wiederherstellung und Speichern stimmen die erneut geladenen Bauteile sowie das Raumbuch mit dem übernommenen Stand überein.

Die Gegenprobe mit `python Test/ENT-01/Fenster-Pruefen.py <Datei.kplan>` öffnet die synthetische Ausgabedatei nur lesend. Sie berechnet Mitte und Breite aus den Endpunkten, vergleicht die Wandreferenzen und prüft die gespeicherten Parameter. Variante B enthält fünf Fenster mit insgesamt 14,700 m² Öffnungsfläche. Das erste misst 2,800 × 1,650 m bei 0,750 m Brüstung. Sämtliche Oberkanten liegen bei 2,400 m. Die einseitige Raumaufteilung von B verfehlt die gewünschte Südausrichtung des Wohnzimmers.

Der lokale Windows-Start mit B wurde am geöffneten Grundriss kontrolliert. Der manuelle 3D-Wechsel wurde wegen gleichzeitiger Desktopnutzung abgebrochen. Die 3D-Prüfung erfolgte im automatisierten Bedienablauf und mit dem Rust-Renderer. Linux, Grat, reale GPU-Bildraten und ein autorisierter Astra-Liveauftrag wurden hier nicht geprüft.

Nach Erweiterung der Testfälle bestanden alle 27 gefilterten Entwurfstests. Der Bedienungstest wählt Fenster 1 über das Menü und prüft die Auswahl nach dem Wechsel in 3D und zurück im Grundriss bei 1440 × 900, 1280 × 720 und 720 × 640. Die unabhängige Gegenprobe für A ergibt fünf Fenster mit 16,453 m² Gesamtöffnung. Der Westeingang und die Nachbarschaft von Küche und südlichem Wohnzimmer sind bestätigt. Wohnen erreicht 31,58 m² und 17,1 % Fensteranteil. Im Bad sind es 26,4 %. Die Begrenzung auf eine Öffnung mit 1 bis 3 m Breite pro Raum erklärt, warum das Ziel von 22 % für diese beiden Räume offen bleibt. Die gerenderte 3D-Ansicht des wieder geöffneten Modells wurde visuell geprüft. A und B wurden als getrennte Projekte lokal gestartet.
