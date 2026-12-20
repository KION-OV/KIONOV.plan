# KIONOV CAD NG für Windows x64

Dieses Prüfpaket ist für einen lokalen Test im eigenen Benutzerkonto vorbereitet. Es ist unsigniert. Die Prüfung auf einem zweiten Rechner und die Lizenzfreigabe zur Weitergabe sind offen.

## Start

1. Entpacke die ZIP-Datei in einen neuen, beschreibbaren Ordner außerhalb synchronisierter Verzeichnisse. Lass eine frühere Ausgabe in ihrem eigenen Ordner.
2. Öffne **KIONOV-plan-0.9.8.exe**. Wähle **Wohnhaus mit Anbau** für den Weg vom Bestand zum Entwurf. Mit **Strg+K** und **#125** gelangst du zum Ostfenster. Unter **Aufmaß** siehst du die zugehörige Messung. Rundgang (`Beispiele/Lesen.md`, lokal) · Aufmaßübung (`Beispiele/Feldbuch.md`, lokal)
3. Im Grundriss öffnet **Strg+K** die Suche und **F1** die Tastaturhilfe. Die Menüs **Bauteil**, **Ändern** und **Bibliothek** enthalten die Fachwerkzeuge. Übungen und Kurzhandbuch (`Pilot/Start.md`, lokal)
4. Speichere Änderungen als neue Datei mit **Strg+Umschalt+S**. Wiederherstellungsstände liegen neben der Anwendung unter **Lokal/Arbeitsstaende**. Bewahre diesen Ordner auf, solange noch ungesicherte Entwürfe bestehen.

Für den 3D-Test öffne **Büropark → 3D öffnen**. Ziehen dreht das Modell und Umschalt+Ziehen verschiebt es. Mit dem Mausrad zoomst du zum Zeiger. Ein Doppelklick zeigt wieder alles. Über GPU und CPU vergleichst du beide Darstellungen bei gleicher Kamera. Die Anzeige „Vorschau“ gehört zum CPU-Modus.

## Einen Bestandsraum ändern

Über **Öffnen** das Wohnhaus mit zwei zusätzlichen Räumen (`Aufmass/Bestand.kplan`, lokal) wählen. `Bestand.kplan.Daten` muss neben der Projektdatei bleiben. Mit **Strg+K → #132** zum ersten Fenster wechseln. In **Quellen am Bauteil → Mit Scan prüfen** kannst du die gemessenen Kanten ansehen. Der Weg von der Aufnahme zur Zeichnung steht in Bestand aus dem Scan (`Aufmass/Bestand.md`, lokal).

- Bauteilquellen (`Aufmass/Bauteilquellen.md`, lokal) unterscheiden gemessene Größen, Annahmen und Änderungen.
- Änderungsfolgen (`Aufmass/Aenderungsfolgen.md`, lokal) zeigen, wie sich eine Änderung auf Zeichnungen, Mengen und Kosten auswirkt.
- Maßkontrolle (`Aufmass/Masskontrolle.md`, lokal) prüft unabhängige Messungen. Für Fertigungsmaße braucht es eine gesonderte Kontrolle vor Ort.

## Aufnahmen und Kontrollmaße

Unter **Aufmaß → Aufnahmen …** kannst du die Übung mit Fotos und Kontrollmaßen (`Mobil/Aufnahmen.md`, lokal) öffnen. Für die eigenen Versuche gibt es die mobile Erfassung (`Mobil/Aufmass.html`, lokal) und die Bedienhinweise (`Mobil/Lesen.md`, lokal). Kamera und Erfassung wurden im Browser mit synthetischen Beispielen geprüft. Die Abnahme auf einem echten Android-Gerät und iPhone steht aus.

Die Datei `.kaufnahme` ist für die Übergabe verschlüsselt. Nach der Übernahme liegen die Originale lesbar im Ordner `.kplan.Daten` neben der Projektdatei. Bewahre beide zusammen in einem geschützten lokalen Verzeichnis auf.

## Vom Foto zum Wohnhaus

**Aufmaß → Bildfolge → Bildbeispiel laden** öffnet die synthetische Fassade. Über **Raumtiefe** zuerst die Geometrie berechnen. Nach **Ausgleich & Maße** kannst du unter **Flächen** eine Tiefenkarte (`Aufmass/Tiefenkarte.md`, lokal) erzeugen. Ein Klick zeigt, welche Ansichten denselben Ort stützen. Noch sind weite Teile der Fassade offen. Der Entwicklungsstand erfüllt das Ziel für unabhängige Kontrollmaße nicht.

- Kameraprofil (`Aufmass/Kamera.md`, lokal) mit Messfeld (`Aufmass/Messfeld.svg`, lokal), Bildauswahl (`Aufmass/Bildfolge.md`, lokal), Kamerabahn (`Aufmass/Raumtiefe.md`, lokal) und Maßstab (`Aufmass/Ausgleich.md`, lokal)
- Laserscans (`Aufmass/Laserscans.md`, lokal), Punktwolken (`Aufmass/Punktwolke.md`, lokal) und Raumflächen (`Aufmass/Flaechen.md`, lokal)
- Übergänge zwischen Fassade und Keller (`Aufmass/Uebergaenge.md`, lokal) mit Punktliste (`Aufmass/Punktliste.csv`, lokal) und Projektvermessung (`Aufmass/Vermessung.md`, lokal)
- Gemeinsame Wandtypen (`Aufmass/Wandtypen.md`, lokal), Haus mit Ausnahmen (`Aufmass/Wandtypen.kplan`, lokal) und große Modelle öffnen (`Aufmass/Einstieg.md`, lokal)

Für den synthetischen Videoversuch (`Aufmass/Rundgang.mp4`, lokal) wird eine kompatible lokale FFmpeg-Laufzeit benötigt. Für das eingebaute Beispiel mit Einzelbildern ist keine Videolaufzeit erforderlich. Die Beispielprojekte dienen der Erprobung. Für ein reales Bauvorhaben sind örtliche Kontrollmessungen und fachliche Prüfungen erforderlich.

## Wechsel und Rückkehr

Vor dem Wechsel eine Kopie der Ausgangsdatei aufbewahren. Beende CAD NG nach dem Sichern. Öffne zum Zurückwechseln die ältere EXE in ihrem ursprünglichen Ordner mit der dortigen Projektkopie. Neue Datenfelder können in älteren Versionen unbekannt sein. Eine Änderung des Betriebssystems ist für das Entpacken und den Start des internen Pakets nicht vorgesehen.

## Optionale Komponenten

Die Zeichenfunktionen sind ohne KI bedienbar. Die getrennte lokale Modelllaufzeit und das Offline-Diktat sind nicht enthalten. Die Anwendung kann eine auf demselben Rechner vorhandene kompatible Laufzeit finden. Ein Test auf dem Entwicklungsrechner belegt daher keine KI-Verfügbarkeit auf einem anderen PC.

**KI und Konto** bietet einen optionalen persönlichen Zugang über den Systembrowser. Ein ChatGPT-Test setzt eine ausdrückliche Autorisierung voraus und verbraucht Kontingent. Je nach Kontoeinstellung sind zusätzliche Credits möglich. Die ersten Testdaten enthalten nur ein synthetisches Beispiel. Überprüfe vor jedem weiteren Auftrag die angezeigten Daten. Ein lokal gespeichertes Projekt enthält keine Zugangsdaten.

Die Prüfsummen in **SHA256.txt** dienen der Integritätskontrolle. Die Dateien unter **Lizenzen** dokumentieren den lokalen Abhängigkeitsstand. Das Paket bleibt intern.
