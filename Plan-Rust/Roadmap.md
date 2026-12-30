# KIONOV CAD NG · Entwicklungsroadmap

Stand 29. Dezember 2026 · Entwicklungsstand 0.9.9 · [Interaktive Ansicht](Roadmap.html) · [Bauen und starten](../README.md) · [Prüfprotokoll](Pruefung.md) · [Bedienung](Liesmich.md) · [Freigabematrix](Freigabematrix.md) · [Pilotmappe](Test/Pilot/Start.md)

## CAD, BIM und Einrichtung · P0

**Zwischenstand am 18. Dezember.** Zwei parallele Läufe haben die neue CAD-Arbeitsoberfläche (UX-03), die Typwahl beim Zeichnen (UX-04), Wandformen (BIM-10), den Grundstücksimport (ENT-02) und den Rechenstand (RECH-01) ergänzt. Danach wurden alle Werkzeuge der Palette echte Werkzeuge: Decke (BIM-12), Dach (BIM-13), Treppe (BIM-16), Stütze und Träger (CAD-13) sowie Text und Beschriftung (CAD-14). Ein dritter Lauf brachte Öffnungen mit Verschattung (BIM-14), Luftraum und Split-Level (BIM-11), Formtreppen in 3D und Schnitt (BIM-16), die Bedienrunde (UX-05) und die neue Oberfläche mit Agentenpanel (UX-06). Ein vierter Lauf brachte den Schnitt durch Wand und Decke in Ordnung (BIM-21) und schloss offene Punkte dieser Pakete. Der fünfte Lauf setzte den Randbeton auf die Rohdecke (BIM-04), brachte den Detailauftrag nach Änderung (DET-01) und den Innenausbau mit Fußbodenaufbau und Bekleidungen (BIM-17). Der sechste Lauf ergänzte die Holzbalkendecke (BIM-04), den Dachrand im Schnitt (BIM-21), IFC2x3 in Fuß (IFC-08), Bestand und Schäden (BIM-18) und eine erste Messung an Großmodellen (QA-05), siehe Arbeitsjournal. Stand vom 17. Dezember: Das synthetische [Wohnhaus H1](Test/ENT-01/Moebel.md) umfasst drei Geschosse, 18 Räume, zwei Treppenläufe und 48 Möbel einschließlich Küchenzeile und Kühlschrank. Der lokale Befehl „Richte das ganze Haus ein“ und das Möbelwerkzeug verwenden dieselbe Planung. Bestehende Möbel bleiben beim Ergänzen erhalten.

**Geprüft im Modell.** Bei geöffnetem OG lässt sich die Küchenwand im EG um 40 cm Richtung Küche versetzen. Die raumweise Wegeprüfung fand vor der Änderung und nach dem Wiederöffnen keine blockierten Ziele bei 60 cm Wegbreite. Rücknahme stellt Grundriss, Möbel und Leitungsnetz wieder her. Der gezielte Test ersetzt keine fachliche Abnahme.

**Beim Wiedereinstieg zuerst** den H1-Start am Desktop prüfen, die Anschlüsse nach dem Versatz im Schnitt und in 3D kontrollieren und zusammenhängende Wege zwischen Räumen und Ebenen untersuchen. Die [Wandtypen](Test/BIM-10/Buerotypen.md) und die folgenden Aufgaben bleiben in Arbeit.

| Priorität | Nächster nachweisbarer Schritt |
|---|---|
| Zeichnen und Bauteile | Bei Wand- und Öffnungsänderungen markiert der Plan verschobene und blockierte Möbel. Als Nächstes schon beim Ziehen die betroffene Raumseite zeigen und geänderte Raumgrenzen nach dem Teilen einer Wand neu zuordnen. |
| Material- und Bauteilbibliotheken | [Baustoffe](Test/BIM-10/Baustoffe.md) lassen sich an Wandtypen und einzelnen Wänden tauschen. Für Innenwände mit Mauerwerkskern und beidseitigem Putz stehen Schichtmengen aus dem Modell zur Verfügung. Als Nächstes freie Schichtfolgen, unterschiedliche Oberflächen je Wandseite und die Schichtgrenzen im Gebäudeschnitt prüfen. |
| Automatische Einrichtung | Der [Variantenvergleich](Test/ENT-01/Moebel.md) prüft Wege innerhalb eines Raums. Als Nächstes Wege über Türschwellen hinweg verbinden, Nutzung und Wendeflächen getrennt prüfen und benachbarte Möbel bei Platzmangel gemeinsam neu anordnen. |
| Küchen und Tischlerei | [Wand, Leitung und Küche](Test/ENT-01/Tischlerei.md) gemeinsam beauftragen. [3D-Schränke](Test/ENT-01/Moebel.md) als eigene Werkstattkopie mit Modellvergleich, Trägern und Sichtkanten vorbereiten. Rahmen und Böden getrennt bemustern, Nenndicken und gemischte Plattenformate im Zuschnitt prüfen. P0 bleiben reale Führungen und Verbindungen, Beschlagartikel mit vollständigen Bohrbildern, Geräte und Ausschnitte, Wandhängung und Ecklösungen. |
| Hersteller und Fertigung | Den lokalen Startbestand um versionierte Produktdaten für Möbel, Bauprodukte und Materialstärken erweitern. Lieferbarkeit und Lizenz je Land dokumentieren. Mit einer Tischlerei Fertigmaße, Rohlinge, Kantenzugaben, Faser, Teilekennzeichnung und Maschinenimport am Musterstück abnehmen. |
| Innenausbau | BIM-17 verbindet Einbauten mit Belägen, Vorwänden, Decken und den Fachanschlüssen. Bei geändertem Raumzuschnitt die Zuordnung neu prüfen. |

## KI-07 · Anbieterwahl im lokalen Entwicklungszweig

Die [Einrichtung](Test/KI-05/Astra.md) verbindet den Planauftrag und das Zeichengespräch mit ChatGPT, der lokalen CAD-Laufzeit oder einem selbst gewählten Modell über eine Basis-URL. Manuelles Arbeiten bleibt möglich. Beim ersten Start liegt die Auswahl über dem sichtbaren Einstieg. Die Prüfung mit einem echten Modellserver und eine neue Anmeldung stehen aus.

## Entwerfen mit dem KI-Agenten · P0

Drei gleichrangige Einstiege führen in denselben bearbeitbaren Entwurf. Die Skizze des Architekten bleibt beim Entwerfen sichtbar. Im Bestand bleiben Messung, Ableitung und ergänzte Annahme unterscheidbar.

| Start | Arbeitsschritte | Pakete |
|---|---|---|
| Handskizze und Grundstück | Kataster importieren oder OpenStreetMap als Kontext wählen, Skizze ausrichten, Baukörper erzeugen und innen per Text weiterplanen | ENT-01, ENT-02, ENT-03 |
| Freie Beschreibung | Ohne Bild und ohne vordefinierten Grundriss Varianten aus Lage, Geschossen, Räumen, Licht und Nutzungswünschen entwickeln | ENT-01, KI-08 |
| Scan oder Foto eines Papierplans | Plan entzerren, skalieren, Wände und Öffnungen als Modell rekonstruieren, mit Fotos und Video verfeinern | ENT-04, ENT-05, KI-09 |

Für alle drei Wege gelten Vorschau, Quellen, manuelle Korrektur, Ablehnung, Versionsprüfung und gemeinsame Rücknahme. Der KI-Agent wird nur nach Modelltest und Freigabe der tatsächlich gezeigten Daten verwendet. Die Tabelle im Arbeitsvorrat führt den Status.

Nach dem Entwurf übernehmen Agenten im Hintergrund die Detaillierung bis zum Werkplan. Ablauf, Rollen und feste Regeln stehen in [Agenten im Hintergrund](Agenten.md), der Status bei KI-10 bis KI-17 und KOS-05.

## Grundstück und Gelände

Der Arbeitsbereich **Grundstück** muss auch bei einem leeren Projekt, bei Umbauten und ohne KI vollständig nutzbar sein. In der [interaktiven Roadmap](Roadmap.html) zeigt der Fachfilter **Grundstück und Gelände** die neuen LAND-Pakete. Bereits vorhandene Grundlagen und angrenzende Fachpakete behalten ihre Kennungen.

| Planungsfrage | Grundlage und nächster Ausbau |
|---|---|
| Wo liegen die Grenzen und wie hoch ist das Gelände? | KER-08, GEO-01 und [BIM-08](Test/BIM-08/Gelaende.md) sind im bisherigen Prototypumfang erledigt. ENT-02 und LAND-01 bis LAND-03 erweitern Kataster, Vermessung, Umgebung und digitales Geländemodell. LAND-13 zeigt die Umgebung mit Luftbild und in 3D. |
| Wo passt das Gebäude hin? | LAND-04 verbindet Baufenster, Abstände und Auflagen mit EUR-08. LAND-14 ergänzt Dachanteile und Untergeschosse. LAND-05 untersucht, wie verschiedene Höhenlagen von Haus und Garten zusammenpassen. |
| Wie verändern wir das Gelände? | LAND-06 und LAND-07 führen Baugrund, Baugrube, Böschungen, Stützwände und Erdmengen zusammen. [Bauphasen am Hang ausprobieren](Test/LAND-07/Bauphasen.md). |
| Wie funktionieren Zufahrt, Garten, Leitungen und Wasser? | LAND-08 bis LAND-11 verbinden Außenanlagen mit BAA-01, den Fachmodellen und REG-01 bis REG-04. |
| Was bekommt die Baustelle? | LAND-12 liefert Lageplan, Schnitte, Absteckung, Mengen und einen kontrollierten Austausch mit der Vermessung. LAND-15 gibt Flurstücke als DXF und GML weiter. |

**Durchgängige Abnahme** · Ein synthetisches Hanggrundstück über zwei Flurstücke mit Bestandswohnhaus, Keller, Anbau, Garage, Nachbargebäude und erhaltenswertem Baum planen. Die Eingangshöhe um 30 cm ändern. Zufahrt, Terrassenanschluss, Entwässerung, Erdbilanz und Schnitte müssen sich aktualisieren oder als ungeprüft erscheinen. Die vermessene Oberfläche bleibt unverändert. Eine unsichere Leitung und eine ungeklärte Grundstücksauflage bleiben offen.

**Von Hand und mit Agent** · Punkte, Kanten und Gefälle direkt im Lageplan, Schnitt und 3D bearbeiten. Der Agent soll aus denselben Messpunkten und den vorgegebenen Anschlusshöhen zwei Geländevorschläge vorbereiten. Vor der Übernahme sind veränderte Höhen, betroffene Flächen, Mengendifferenzen, Konflikte und verwendete Quellen sichtbar. Einzelne Änderungen lassen sich korrigieren, verwerfen und gemeinsam zurücknehmen. Kein automatischer Versand von Ortsdaten.

## Zielbild

Eine Planerin beginnt mit einem leeren Blatt oder einem Referenzmodell. Sie zeichnet Achsen, Wände und Öffnungen exakt von Hand, legt Geschosse an und entwickelt den Entwurf bis zum kontrollierten Ausführungsplan. Dabei arbeiten Architektur, Tragwerkskoordination, Elektro und Gebäudetechnik mit derselben Geometrie, denselben Bauteilkennungen und demselben Änderungsverlauf. Simulationen folgen, sobald das Eingabemodell belastbar ist. Für freie Formen wird ein Austausch mit Blender erprobt.

Das erste vollständige Referenzprojekt ist ein mehrgeschossiges Wohnhaus mit Bestand, Keller, Dach, Anbau, Sanierung und moderner Gebäudetechnik. Architektur, Tragwerk, Elektro und Gebäudetechnik haben getrennte, verknüpfte Fachmodelle. Pro Fachmodell schreibt eine Person. Alle anderen sehen den veröffentlichten Referenzstand.

Ein lokaler oder ausdrücklich autorisierter Agent übernimmt im Hintergrund konkrete Arbeitsgänge. Eine Planänderung kann etwa einen neuen Fensteranschluss, eine Mengenänderung und einen Konflikt mit einer Lüftungsleitung auslösen. Jeder Vorschlag zeigt Anlass, Ausgangsstand, betroffene Bauteile, Änderungen, Unsicherheiten und Folgewirkungen. Eine Person entscheidet, korrigiert oder verwirft. Die manuelle Bearbeitung bleibt vollständig zugänglich. Sprache ist ein weiterer Weg zum selben Werkzeug.

Die ursprünglichen 59 Pakete beschreiben den Prototyp mit 44 abgeschlossenen Arbeiten und 15 laufenden Praxisprüfungen. Die zusätzlichen Pakete führen bis zur professionellen Wohnbauplanung. Eine fachliche oder gerätespezifische Freigabe erfordert einen eigenen Nachweis. Alle Rechenverfahren brauchen analytische Fälle, Grenzfälle, unabhängige Gegenrechnung und fachliche Abnahme.

KIONOV Core führt Projekte und Kunden. GRAT bleibt das übergeordnete AI OS. Diese Roadmap betrifft den eigenständigen CAD-Arbeitsbereich. Eine spätere Anbindung, einschließlich Berechtigungen und Übertragung, braucht einen separaten Auftrag. Die Baustelle erhält später einen gemeinsamen Arbeitsbereich für Pläne, Protokolle, Bautagebuch und Mängel. Im CAD liegt zunächst nur die Übergabe. Der bestehende Hygrothermik-Solver ist ein eigenständiges Vorhaben.

## So arbeiten wir ab jetzt

1. **Starten.** Wähle die früheste offene Ausbaustufe. Nimm zuerst ein freies P0-Paket. Bei paralleler Arbeit maximal drei aktive Pakete mit klar getrennten Zuständigkeiten für dieselben Rust-Dateien. Offene Bedienproben werden separat verfolgt. Bei einem nachgewiesenen Fehler bleibt die Fachabnahme offen.
2. **Spuren hinterlassen.** Ersetze in der jeweiligen Paketzeile den Stand durch Aktiv. Notiere betroffene Dateien, Testmodell und offene Entscheidungen unter der Paketnummer im Arbeitsjournal am Ende. Ein Paket in Prüfung braucht ein ausführbares Beispiel. Ein blockiertes Paket erhält einen konkreten Grund und eine Bedingung für die Fortsetzung.
3. **Prüfen.** Führe erst den kleinen Fachtest und dann den gesamten lokalen Regressionstest aus. Prüfe Direkteingabe, ungültige Daten, Abbruch, Übernahme, Rücknahme, erneutes Öffnen und relevante Exporte. Bei KI kommen Modelländerungen während der Ausführung und ein Test ohne verfügbaren Agenten hinzu. Für Oberflächen mindestens 1024 × 620 und 1440 × 900 prüfen.
4. **Abschließen.** Erst nach der genannten Abnahme auf Erledigt setzen. Den Nachweis verlinken, bewusst offene Punkte als eigenes Paket aufnehmen, die Vorschau mit `node Roadmap/Bauen.cjs` im Ordner Plan-Rust aktualisieren und die neue Version lokal starten. Eine Stufe ist erreicht, wenn ihre Pflichtpakete erledigt sind und die gemeinsame Probe gelingt. Neue Wünsche bekommen eine Kennung und eine Stufe.
5. **Status pflegen.** Diese Datei ist die maßgebliche Liste. Die HTML-Ansicht liest den zuletzt gebauten Stand. Dort kannst du nach Fachgebiet, Kennung, Reifegrad und direkt startbaren Paketen filtern. Die Kennungen bleiben auch bei Umplanung stabil. Unter „Voraussetzung“ stehen technische Abhängigkeiten. Die Reihenfolge der Stufen ist eine vorgeschlagene Produktentscheidung, keine Terminzusage.

**Aufwand.** S bedeutet eine überschaubare Änderung an einer Stelle, M verbindet mehrere Werkzeuge, L berührt Modell, Oberfläche oder Austausch gemeinsam. L-Pakete vor der Umsetzung in prüfbare Teilaufgaben schneiden. P0 schützt Daten oder schaltet den nächsten nutzbaren Arbeitsablauf frei. P1 gehört zur geplanten Stufe. P2 ist optional. Aufwand und Reihenfolge sind Einschätzungen.

## Messlatte für den Pilotbetrieb

- **Zeichnen.** Drei Planer sollen ohne Einführung einen Raum mit Trennwand, Tür und zwei Fenstern zeichnen, die lichte Breite ändern und einen bemaßten Plan ausgeben. Ziel sind drei abgeschlossene Aufgaben ohne Hilfestellung. Zeit und Fehlklicks protokollieren.
- **Planänderung.** Vergleiche dieselbe Änderung an zwölf Fenstern per Direkteingabe und per Agent. Inklusive Kontrolle soll die KI bei der Serienaufgabe mindestens 25 Prozent der Bearbeitungszeit sparen. Kein stiller Verlust zwischenzeitlicher Arbeit ist zulässig. Eine einzelne Maßänderung bleibt per Direktzugriff erreichbar.
- **Austausch.** Zwei Büros mit unterschiedlichen Werkzeugen prüfen ein freigegebenes oder synthetisches Gebäude. Stückzahlen, Geschosshöhen, Türen, Treppenloch und zehn Referenzmaße dokumentieren. Jede Abweichung hat einen reproduzierbaren Testfall. Drei Ausgaben desselben Modells dürfen allein durch Sprachwechsel keine neuen Objektkennungen erzeugen.
- **Regionen.** Deutschland, Österreich und Italien werden parallel bearbeitet. Für jede Region müssen Fachpersonen die geltenden Anforderungen und Quellen prüfen. Südtirol bleibt der erste vorhandene Bürodatensatz. Die bisherigen Zielwerte zeigen ausschließlich Projektabweichungen.
- **Betrieb.** Nur freigegebene lokale KIONOV-Daten und synthetische Modelle verwenden. Vor jedem Versionswechsel den vorherigen Stand aufbewahren. Keine fremden Forschungsdaten, automatischen Uploads oder externen Nachrichten.

## Arbeitsvorrat

### 0.7 · Gemeinsames Beispielhaus

Arbeitsstand im lokalen Prototyp. Die Abnahme dieser Zeilen gilt für den jeweils beschriebenen Ausschnitt. Die Praxistauglichkeit in anderen CAD-Systemen und die Freigabe für echte Bauprojekte sind offen.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| BAS-01 | Zeichnen, Geschosse und Schnitt | Erledigt | P0 | L | – | Rust-Kern mit Ebenen, Fang, orthogonalem und freiem Zeichnen, Maßangaben, Wänden, Öffnungen, Platten, gerader Treppe, Schnitt und 3D. | Im Haus am Hof bleiben Schnitt, Treppenöffnung und obere Raumfläche nach einer Änderung konsistent. Nachweise in Pruefung.md. |
| BAS-02 | Planblatt und Projektziele | Erledigt | P0 | M | BAS-01 | Mehrseitige Pläne, Räume, Mengen und Öffnungen aus demselben Bestand. Freie Projektziele für Rohbreite und Brüstung. | Beide Geschosse als PDF in vier Sprachfassungen. T-15 korrigieren, Menge vergleichen und zurücknehmen. Test/Europa.txt. |
| CAD-01 | Parallelversatz und Reihen | Erledigt | P1 | M | BAS-01 | In src/versatz.rs eine Wand oder Linie versetzen, wahlweise als Hilfslinie. Achsabstand oder lichten Abstand und Kopien einstellen. | Bei schräger Wand mit 360 mm, Kopie mit 120 mm und Lichtmaß 1.200 mm liegt die erste Achse 1.440 mm entfernt. Eine Rücknahme löscht die ganze Reihe. |
| BIM-01 | Öffnungsserie mit Projektvorlagen | Erledigt | P1 | M | BAS-01 | In src/serie.rs mehrere Fenster oder Türen über Geschosse gemeinsam ändern und geprüfte Maße als Vorlage speichern. | Vier Beispielfenster auf 2.200 mm Breite und 850 mm Unterkante setzen. Die Öffnungsfläche steigt um 1,4 m². Ein Konflikt muss die Gesamtübernahme stoppen. |
| ELT-01 | Leuchten und Stromkreise | Erledigt | P1 | M | BAS-01 | Modellpunkte in src/technik.rs zu Stromkreisen ordnen. Leistung, Reihenfolge, schematischer Weg und CSV sind bearbeitbar. | Die Musterbelegung des EG weist 96 W aus. Änderung übernehmen, erneut öffnen und zugehörige Trassen prüfen. |
| LUE-01 | Luftauslässe und Volumenstrom | Erledigt | P1 | M | BAS-01 | Auslässe platzieren, System zuordnen und Volumenströme sowie horizontale Wege verfolgen. | Der Musterwert im EG beträgt 70 m³/h. Ein neuer Punkt bleibt bis zur Übernahme in der Vorschau. |
| IFC-01 | Geometrische IFC-Referenz | Erledigt | P1 | L | BAS-01 | Eigenes IFC4 exportieren, Referenz als Dreiecksnetz laden, filtern und Objekte mit GlobalId untersuchen. Einfachen rechteckigen Vollwandfall nach Prüfung rekonstruieren. | Beispiel mit 23 Wänden und 23 Öffnungsbezügen laden. Gefilterte Wandansicht und isolierter Test einer gedrehten Vollwand in src/ifc_modell.rs. |
| KI-01 | Geschossübergreifende Detailserie | Erledigt | P1 | M | BIM-01 | In src/werkstatt.rs mehrere Fenster direkt oder per lokalem Agenten detaillieren, Vorschläge ändern und als Gruppe übernehmen. | Vier manuelle Fensterdetails in einem Schritt rückgängig machen. Eine zwischenzeitliche Änderung im OG sperrt die Gruppenausführung. KI-Lauf in Test/Werkstatt.txt. |

### 0.8 · Stabiler Alltag im Entwurf

Gemeinsame Probe. Das Team zeichnet aus einem leeren Dokument, öffnet eine ältere Datei, verschiebt eine Wandgruppe, stellt einen unterbrochenen Stand wieder her und erklärt die Abweichungen zur IFC-Referenz. Keine Kennung wird unbemerkt neu vergeben.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| KER-01 | Dauerhafte Objektkennungen und Dateiversion | Erledigt | P0 | L | BAS-01 | Zuerst in detail.rs und gebaeude.rs eine Versionskennung und stabile IDs für Geschosse, Platten und Treppen einführen. Verweise aus Technik, Details, Räumen und IFC zentral abbilden. Migration auf Kopien testen. | Zwei alte Projekte öffnen, speichern und erneut laden. Nach Löschen und neuem Einfügen einer Ebene behält jeder unveränderte Körper seine Kennung. Ein Ersatz bekommt eine neue. Unbekannte Dateiversionen werden lesbar abgewiesen. |
| CAD-02 | Auswahlrahmen und Mehrfachänderung | Erledigt | P0 | M | CAD-01 | Auswahl per Klick, Umschalttaste, Fenster und kreuzendem Rahmen. In flaeche.rs Vorschau für Verschieben und Kopieren einer Gruppe. Vorschau an den bestehenden Transaktionskern übergeben. | Drei Wände mit zwei Fenstern zusammen kopieren. Jedes Fenster hat die richtige neue Bezugswand. Abbruch lässt das Original unverändert. Eine Rücknahme entfernt die Gruppe. |
| IFC-02 | Prüfkorpus für echte Referenzfälle | Erledigt | P0 | M | IFC-01 | Unabhängige synthetische Dateien für mm und m, gedrehte lokale Achsen, verschachtelte Platzierung, falsche IDs und fehlende Körper erstellen. Erwartete Koordinaten außerhalb des Exportcodes festhalten. | Mindestens sechs Fälle automatisiert prüfen. Abweichungen, nicht lesbare Elemente und Teilergebnisse sind sichtbar. Keine Maßstabsänderung um Faktor 1.000 bleibt unentdeckt. |
| KER-02 | Speichern, Wiederherstellen und Projektwechsel | Erledigt | P0 | M | KER-01 | Temporär schreiben und validieren, dann atomar ersetzen. Lokale Wiederherstellung und Dialog bei Dokumentwechsel. Nicht übernommene Vorschläge ausdrücklich trennen. | Prozess während eines synthetischen Schreibvorgangs unterbrechen. Der letzte gültige Stand lässt sich eindeutig wiederherstellen. Keine doppelte KI-Ausführung nach Neustart. |
| CAD-03 | Trimmen, Verlängern und Verbinden | Erledigt | P1 | M | CAD-02 | Schnittpunkt, verworfenen Abschnitt und betroffene Öffnungen vor dem Schnitt anzeigen. L-, T- und Kreuzanschlüsse mit Wandstärken und Seitenwahl bearbeiten. | Zwölf gezeichnete Anschlüsse einschließlich schräger Fälle prüfen. Keine gelöste Öffnung, keine Nullkante. Manuelles Trimmen und Agentenbefehl liefern denselben Plan. |
| KI-02 | Aufträge zuverlässig fortsetzen | Erledigt | P1 | M | KER-02, KI-01 | Je Auftrag Ausgangsversion, Status, Abbruch, Konflikt und erneuten Start ablegen. Wartende Arbeit für mehr als 16 Elemente in sichtbare Gruppen zerlegen. Manuelle Korrekturen priorisieren. | Lokales Modell während eines Auftrags stoppen. Nach dem Wiederanlauf bleiben Entwürfe erhalten. Kein Element wird doppelt übernommen. Ein geändertes Fenster braucht eine neue Prüfung. |
| UX-01 | Einstieg und präzise Eingabe | In Prüfung | P1 | M | CAD-02 | Zwischen leerem Blatt, letzter lokaler Datei und Beispiel wählen. Befehlsuche mit Kürzeln, mm/cm/m, Dezimalkomma und sichtbarem Fanggrund für Maus und Tastatur. | Drei Testpersonen schaffen die erste Zeichenaufgabe. 900 mm, 90 cm und 0,9 m erzeugen dieselbe Breite. Die wesentlichen Aktionen sind bei 1024 × 620 erreichbar. |

### 0.9 · Architektur mit durchgängigen Bauteilen

Gemeinsame Probe. Ein Wohnhaus wird umgebaut. Eine Typänderung, ein neuer Raum, ein versetztes Fenster und eine geänderte Decke aktualisieren Schnitte, Mengen und Beschriftungen. Bestehende und neue Bauteile bleiben unterscheidbar.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| BIM-02 | Bauteiltypen und lokale Ausnahmen | Erledigt | P0 | L | KER-01, BIM-01 | Vorlagen zu echten Typen für Wände, Türen und Fenster ausbauen. Instanzen mit Abweichungen markieren, Typwechsel mit betroffenen Geschossen und Mengen vorab anzeigen. | Einen Fenstertyp mit zwölf Instanzen ändern. Zwei lokale Ausnahmen bleiben erhalten. Für jede Instanz sind Quelle und Abweichung auch nach dem Öffnen erkennbar. |
| BIM-03 | Räume mit Nutzung und dauerhaftem Stempel | Erledigt | P0 | M | KER-01 | Raumnummer, Name, Nutzung, Sollfläche, Höhenbezug und Bodenbelag speichern. Bei Teilung oder Zusammenlegung Zuordnung zur Prüfung vorlegen. Projektweit filtern. | Wand verschieben, Raum teilen und wieder zusammenführen. Namen gehen nie still verloren. Flächen stimmen in Plan, Liste und IFC mit der definierten Bezugsfläche überein. |
| CAD-04 | Assoziative Maßketten und Abhängigkeiten | Erledigt | P0 | L | CAD-03, KER-01 | Maße an Achsen, Bauteilkanten und Laibungen binden. Feste Abstände, Parallelität und rechte Winkel anbieten. Bei Widerspruch die betroffenen Bindungen anzeigen. | Flurbreite von 1,50 auf 1,60 m setzen. Türen und Nachbarwände folgen genau einmal. Eine überbestimmte Variante bleibt ohne Teiländerung. |
| BIM-04 | Mehrschichtige Anschlüsse im Modell | Erledigt | P1 | L | BIM-02, CAD-03 | Tragende Schicht, Dämmung, Bekleidungen und Bekleidungsabschlüsse an Ecken, Laibungen, Sockel und Deckenrand verbinden. Schnitt aus denselben Schichten ableiten. | L- und T-Anschlüsse in drei Wandtypen prüfen. Die Schichten überlappen sich nicht ungewollt. Eine Dickenänderung erscheint in Grundriss, 3D, Detail und Materialmenge. |
| BIM-05 | Geschosse, freie Platten und Dächer | Erledigt | P1 | L | KER-01, CAD-03 | Untergeschosse, mehrere Platten je Ebene, freie Konturen und Aussparungen zulassen. Geneigte Dachflächen über Traufe, First und Neigung aufbauen. | Keller und L-förmiges Dach über zwei Baukörpern modellieren. Zwei Öffnungen schneiden nur die zugehörige Platte. Schnitt und Nettoflächen sind reproduzierbar. |
| BIM-06 | Treppen, Podeste und Öffnungen | Erledigt | P1 | L | BIM-05 | Mehrläufige Treppe mit Podest, Geländer als Bauteil und durchgehendem Bewegungsraum modellieren. Agent schlägt Varianten für vorgegebene Entwurfsmaße vor. | L- und U-Treppe mit zwei Geschosshöhen durchspielen. Ein Konflikt an einer Platte wird räumlich markiert. Geometrie und Aussparungen lassen sich gemeinsam zurücknehmen. |
| BIM-07 | Bestand, Rückbau und Neubau | Erledigt | P1 | M | KER-01, BIM-03 | Umbauphasen je Bauteil halten. Für neue Öffnungen in Bestandswänden Rückbauvolumen und Bauteilhistorie getrennt führen. | Drei Planstände und getrennte Mengen für eine versetzte Tür und eine entfernte Trennwand ausgeben. Kein Objekt wird doppelt gezählt. |
| KI-03 | Detaillierung mit Abhängigkeiten | Erledigt | P1 | L | KI-02, BIM-04 | Agent erkennt eine geänderte Fensterlage, erstellt Anschlüsse für Sturz, Sohle und Laibung und legt Abweichungen zur Projektvorlage nebeneinander. Gemeinsame Änderungen an der Wand kennzeichnen. | Bei zwölf Fenstern mit zwei abweichenden Wandtypen bleiben Ausnahmen getrennt. Gleichzeitig geänderte Bauteile werden als Konflikt zurückgestellt. Jeder übernommene Wert hat eine Herkunft. |

### 0.9.4 · GPU, Projektkern und ChatGPT

Dasselbe Wohnhaus und denselben Büropark im Windows-Programm über GPU und CPU drehen. Das Altprojekt importieren, ändern, zurücknehmen und schließen. Ein persönlich autorisierter ChatGPT-Test bleibt eine eigene Abnahme.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| GPU-01 | Geometrie auf der GPU | Erledigt | P0 | L | KER-01 | Einen wgpu-Renderpass mit persistenten Puffern aus der bestehenden Szene speisen. CPU-Detail und Bewegungsvorschau bleiben für den Vergleich auswählbar. | Bei identischer Kamera Haus und 107.904 Objekte auf dem Grafikadapter navigieren. Im Orbit keine erneuten Geometrieuploads. Bild, Treiber und p95 sichern. |
| KER-03 | Parametrischer Bestand und gekapselte Migration | Erledigt | P0 | L | KER-02 | Wand und Öffnung über dauerhafte Kennungen bearbeiten. Eingabedatei schützen, neue SQLite-Datei samt Objektprüfsummen verifizieren. | Altprojekt und Büroparkstufen erneut öffnen. Identität und Inhalt vergleichen. Gleichzeitige Fremdänderung und ungültige Geometrie ohne Teilübernahme abweisen. |
| KI-07 | ChatGPT-Konto und Planungsauftrag | In Prüfung | P0 | L | KI-02 | PKCE im Browser, verifizierte Identität, geschützte Sitzung, Kontoliste und Test mit dem gewählten Modell. Einzelmodus mit Daten- und Änderungsvorschau, alternativ expliziter Sitzungsstart für begrenzte Wandaktionen mit direkter Rücknahme. | Persönlich mit ChatGPT anmelden, erlaubte Modelle laden, geprüften Versatz um 125 mm ausführen. Kontowechsel, Limit, Abbruch, Konflikt und Abmeldung belegen. |

### 0.9.5 · Manuelles Modell und Aufmaßgrundlagen

Vom leeren Grundstück bis zum geänderten Dach im Modell arbeiten. Ein Objekt durch Grundriss, Schnitt und 3D verfolgen. Bestandsmaße mit Herkunft und Unsicherheit neben der Geometrie sehen.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| UX-02 | Gemeinsame KIONOV-Arbeitsfläche | In Prüfung | P0 | L | UX-01 | Weiße obere Leiste, ein- und ausklappbare Fachbereiche, ein einziger Ansichtswechsel, Eigenschaften am Objekt und Status unten. | Leeres Blatt, Planungsauftrag und 3D bei 1440 × 900, 1280 × 720 und schmalem Feld erreichen. Auswahl und Maße behalten. |
| UX-03 | CAD-Arbeitsoberfläche | In Prüfung | P0 | L | UX-02 | Feste Werkzeugpalette mit Kurzbefehlen links, Projektbrowser für Geschosse, Ansichten, Schnitte und Pläne, Infoleiste zum aktiven Werkzeug oben, Eigenschaften rechts und Reiter für Grundriss, 3D und Schnitt. Seltene Befehle in der Befehlssuche statt in Fachmenüs. | Raum mit Trennwand, Tür und zwei Fenstern nur über Palette, Infoleiste und Kurzbefehle zeichnen. Bei 1440 × 900, 1024 × 620 und schmalem Fenster bleibt jedes Werkzeug erreichbar. |
| UX-04 | Bauteiltyp beim Zeichnen | In Prüfung | P0 | M | UX-02, KER-05 | Typ für Wand, Raum, Tür und Fenster vor und während des Zeichnens wählen, mit Suche, Schichtvorschau und Gesamtdicke. Referenzlinie und Höhe festlegen, Typ am fertigen Bauteil wechseln und die letzte Wahl je Werkzeug im Projekt speichern. | Wandzug mit gewähltem Typ zeichnen, Typ wechseln, zurücknehmen, speichern und wieder öffnen. Dicke, Aufbau und lokale Ausnahmen bleiben korrekt. |
| UX-05 | Bedienrunde CAD | In Prüfung | P0 | M | UX-03, UX-04 | Ein Haus vollständig von Hand über Kurzbefehle zeichnen und Bedienlücken schließen: Höhe am Zeiger, Grundtypen im neuen Blatt, Stützentypen in der Typliste, gemeinsames Beenden der Werkzeuge. | Vom leeren Blatt bis zum gespeicherten Haus mit Wänden, Öffnungen, Decke, Dach, Treppe, Stützen und Text ohne Dialogumweg. |
| UX-06 | Oberfläche und Agentenintegration | In Prüfung | P0 | L | UX-03 | Agent als Panel mit Gesprächsverlauf, Bezug zur Auswahl und Vorschlagskarte mit Vorher und Nachher im Plan. Eigenschaften als direkt editierbare Tabelle, seltene Befehle im Menü, Werkzeugmenü im schmalen Fenster, Befehlssuche für Werkzeuge und Agent. | Vorschlag des Agenten im Plan prüfen, annehmen und mit einem Schritt zurücknehmen. Wert in der Tabelle ändern. Werkzeug bei 720 px wählen. |
| KER-04 | Grundstück, Gebäude und freie Höhen | Erledigt | P0 | L | KER-03 | Gebäudeteile, Ebenen, Zonen und Räume mit eigenen Kennungen und relativen oder absoluten Höhen verknüpfen. | Keller, versetztes Zwischengeschoss und ein neuntes Obergeschoss sichern, sortieren und löschen. Anschlüsse betroffener Ebenen neu prüfen. |
| KER-05 | Typ, Instanz und Schichten | Erledigt | P0 | L | KER-03 | Materialschlüssel, Anschlüsse, Aufbau und Ausnahmen von Mauerwerk, Stahlbeton, Holz, Stahl und Mischbau in Typen und Instanzen trennen. | Typänderung verteilt sich auf alle vorgesehenen Wände. Die lokale Abweichung bleibt im Schnitt, im Aufmaß und im Export erhalten. |
| KER-06 | Abhängigkeitsgraph | Erledigt | P0 | L | KER-03 | Änderungen an Bauteilen invalidieren genau betroffene Mengen, Pläne, Ausgaben, Berechnungen und Vorschläge. | Ein verschobenes Fenster aktualisiert seine Laibung und die Nettofläche. Ein anderes Gebäude behält seinen gültigen Rechenstand. |
| KER-07 | Objektjournal und Revisionen | Erledigt | P0 | L | KER-06 | Gemeinsame fachliche Transaktionen mit Feldwerten vor und nach der Änderung, Versionsprüfung und kompakter Rücknahme. | Ein über zwei Geschosse verteilter Auftrag lässt sich als Ganzes rückgängig machen. Fehlgeschlagene Übernahme hinterlässt keine Teiländerung. |
| KER-08 | Lokal- und Landeskoordinaten | Erledigt | P0 | L | KER-04 | Vermessungspunkt, Projektnorden, geografische Orientierung und Höhenbezug vom lokalen Modell trennen. | Kontrollpunkte bei großen Koordinaten vorwärts und rückwärts transformieren. Kein sichtbares Zittern bei Detailvergrößerung. |
| KER-09 | Inkrementelle Projektdaten und Medien | Erledigt | P0 | L | KER-03 | Nur geänderte Objekte lesen und schreiben. Inhaltsadressierte Mediendateien referenzieren und vor Freigabe prüfen. | Projekt über 64 MiB mit getrennten Bildern öffnen. Bei fehlender oder veränderter Quelle weiterzeichnen und die betroffenen Nachweise sperren. |
| GPU-02 | Instanzen statt Geometriekopien | Erledigt | P0 | L | GPU-01 | Fenster, Türen, Möbel und Techniktypen als gemeinsame Netze mit individuellen Transformationen darstellen. | 100.000 wiederkehrende Bauteile vergleichen. Uploadmenge und Speicher messen. Die richtige Instanz bleibt einzeln auswählbar. |
| GPU-03 | Sichtbarkeit und räumlicher Index | Erledigt | P0 | L | GPU-01 | Räumliche Teilmengen je Ebene vorhalten, nicht sichtbare Gruppen früh verwerfen und Nahbereiche priorisieren. | Fahrt aus der Übersicht in ein Zimmer bei 100.000 und 500.000 Objekten. Ein sichtbarer Randkörper darf nicht verschwinden. |
| GPU-04 | Maßstabsabhängige Darstellung | Erledigt | P0 | L | GPU-03 | Detailtiefe aus projizierter Größe und Entfernung mit getrennten Schwellen für das Umschalten bestimmen. | Vom Campus an einen Fensteranschluss zoomen. Öffnungen bleiben sichtbar. Die Maße und Fangpunkte sind bei jeder Stufe gleich. |
| GPU-05 | Szenenänderung pro Bauteil | Erledigt | P0 | L | GPU-02, KER-06 | SceneDelta aus der Modelltransaktion auf betroffene Pufferbereiche begrenzen. Uploads pro Bild budgetieren. | Ein Fenster im Büropark bis zur ersten sichtbaren Änderung messen. Ziel höchstens 50 ms ohne Neuaufbau des Campus. |
| GPU-07 | Treffer, Schnitte und Kanten | Erledigt | P0 | L | GPU-01 | Objekt-IDs im Tiefentest auswerten, Schnittbox, Konturen, Licht und transparente Ebenen mit der exakten Auswahl abgleichen. | Eine Tür hinter einem ausgeblendeten Bauteil wählen, Schnitt verschieben und die Auswahl im Grundriss prüfen. Zeit bis zur Markierung messen. |
| GPU-08 | Schneller Wiedereinstieg | Erledigt | P0 | L | GPU-03, KER-09 | Prüfsummengebundene erste Szene und letzte Ansicht speichern. Sichtbare Daten priorisiert ergänzen. | Vorbereiteter Stand innerhalb 500 ms bedienbar, neuer Großstand in 2 s. Bei unbekannter Revision den Cache verwerfen. |
| REN-01 | Durchgehende Oberflächen | Erledigt | P0 | L | GPU-07 | Künstliche Fugen und abschnittsweise Lichtverläufe in 3D beseitigen. Schnitt, echte Kanten und Auswahl bewahren. | Gleiche verputzte Wand aus einem und mehreren Teilen sowie Laibung und Versprung aus mehreren Blickrichtungen kontrollieren. |
| REN-02 | Architekturvisualisierung | Erledigt | P0 | L | GPU-01 | Einen Blick aus dem Modell mit Perspektive, Materialwahl, Beleuchtung, Schatten, Hintergrund und Bildausgabe vorbereiten. | Referenzhaus mit zwei Lichtvarianten rendern. Projekt unverändert, Öffnungen und Ansichtsgeometrie überprüfbar, Rezept reproduzierbar. |
| REN-03 | KI-Rendering | Erledigt | P0 | L | REN-02 | Ein Agent gestaltet Varianten für den gewählten Blick. Lokale neuronale Bildverarbeitung, Vergleich, Korrektur und getrennte Bildfreigabe. | Freien Auftrag ausführen, Kamerastand prüfen, Änderung zurückweisen und korrigieren. Geometrie bewahren und Bildwirkung unabhängig vergleichen. |
| REN-04 | Teilflächen der Fassade gestalten | In Prüfung | P0 | L | REN-03 | Eine Fläche des Hauses im Bild wählen und gezielt manuell oder mit KI anders gestalten. | Anbau gestalten und in drei Renderverfahren vergleichen. Geteilte Wandflächen ohne Scheinfuge, Fenster und übriges Haus erhalten. |
| CAD-05 | Kurven und geschlossene Konturen | Erledigt | P0 | L | KER-03 | Linie, Bogen, Spline und Polylinie zu präzisen Profilen mit Löchern zusammensetzen. | Eine unregelmäßige Nische schließen. Fläche analytisch prüfen. Selbstschnitt und offene Kontur vor Extrusion melden. |
| CAD-06 | Präzision am Cursor | Erledigt | P0 | L | CAD-05 | Koordinaten, Abstand, Neigung, Höhe, temporäre Maße, Hilfslinien und Fangpriorität direkt am Zeiger steuern. | Schiefe Bestandsecke mit Tastatur und Fang konstruieren. Fangpunkt beim Zoomen und Umschalten bewahren. |
| CAD-07 | Umformen und Trennen | Erledigt | P0 | L | CAD-05 | Drehen, Spiegeln, Strecken, Teilen und Abrunden auf Einzelobjekten und Gruppen samt Verweisen abbilden. | Gespiegelte Öffnung behält Wandbezug, Abrundung tangiert beide Schenkel und Rücknahme stellt das Original her. |
| CAD-08 | Profil zum Volumen | Erledigt | P0 | L | CAD-05 | Exakte Flächen, Extrusion, Rotation und Profilführung unabhängig vom Anzeigedreiecksnetz vorhalten. | Prisma mit Loch und gedrehter Querschnitt stimmen in Volumen und Schnitt mit der Handrechnung überein. |
| CAD-09 | Verschneiden von Körpern | Erledigt | P0 | L | CAD-08 | Vereinigung, Differenz und Schnittmenge mit konsistenten Flächen und stabilen Bezugskanten berechnen. | Schräger Schacht durch zwei Platten. Tangentialer Kontakt und fast deckungsgleiche Flächen liefern keine offenen Körper. |
| CAD-10 | Direkte Eingabe in 3D und Schnitt | Erledigt | P0 | L | GPU-07, KER-03 | Am Objekt greifen, numerisch ändern, in Grundriss, Ansicht und Schnitt dieselbe Transaktion verwenden. | Ein Haus von Hand modellieren. Brüstung in 3D anpassen und die Änderung in Schnitt und Fensterliste prüfen. |
| CAD-11 | Bauteilfamilien und Varianten | Erledigt | P1 | L | KER-05 | Versionierte Parameterfamilien mit Vorgaben, Wertebereichen und Varianten lokal ablegen. | Zweiflügeliges Fenster in zwei Projekten verwenden. Ein Bibliotheksupdate verändert keinen freigegebenen Stand. |
| CAD-12 | Blender-Rückgabe | In Prüfung | P1 | L | GEO-02, CAD-08 | Freiformteile samt Einheiten, Achsen und Herkunft abgeben und als neue Variante einlesen. | Gezielt geänderte Oberfläche aus Blender zurückführen. Unveränderte Bauteile und Referenzen bleiben identisch. Stand und Tests im [Bericht](Test/CAD-12/Blender-Rueckgabe.md). Der Lauf mit echtem Blender ist offen. |
| CAD-13 | Stützen und Träger | In Prüfung | P0 | M | CAD-09, KER-05 | Stützen einzeln und als Raster mit Fang an Wandecken und Achsen setzen, Träger von Stütze zu Stütze ziehen. Typen für Stahlbeton, Stahl und Holz, Anzeige in Grundriss, 3D, Schnitt, Mengen und IFC. | Stützenraster 3 × 2 mit Trägern unter der Decke setzen, Querschnitt wechseln und zurücknehmen. Mengen und IFC stimmen mit dem Modell überein. |
| CAD-14 | Text und Bauteilbeschriftung | In Prüfung | P0 | M | UX-03 | Text direkt im Plan schreiben, Größe in Papier-mm, Rahmen und Hinweislinie. Verknüpfte Beschriftung für Wand, Öffnung und Raum, die sich mit dem Bauteil ändert. Vorstufe zu PLN-07. | Wanddicke ändern, die Beschriftung zieht nach. Text in 1:50 und 1:100 auf dem Papier gleich groß, Umlaute im PDF lesbar. |
| AUF-01 | Messungen und Kontrollmaße | Erledigt | P0 | L | KER-03 | Beobachtung, Quelle, räumlichen Bezug, Messunsicherheit und die Rollen für Skalierung und unabhängige Prüfung getrennt speichern. | Einen bekannten Raum erfassen. Dieselbe Messung darf niemals zugleich Skalierungsmaß und unabhängige Kontrolle sein. |

### 0.9.6 · Offline erfassen und Scans zuordnen

Android und iPhone liefern getrennt je ein verschlüsseltes Aufnahmeprojekt mit und ohne Tiefensensor. Am Desktop einen Messpunkt und seine Quelle wiederfinden.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AUF-02 | Mobile Aufnahme und lokale Warteschlange | In Prüfung | P0 | L | AUF-01 | Fassade, Geschoss, Raum und Übergang anlegen. Einzelbilder und Videos mit Uhrzeit und Orientierung aus Android und iPhone übernehmen. | Flugmodus, Neustart und unvollständige Aufnahme pro Plattform erproben. Kein Bild verschwindet nach einem Prozessabbruch. |
| AUF-03 | Abdeckung, Schärfe und Tiefensensor | Geplant | P0 | L | AUF-02 | Abdeckung je Seite, unscharfe Bilder, Sensorzeit und gültige Tiefe anzeigen. Fehlende Perspektive zum konkreten Raum zuordnen. | Mit verdeckter Ecke und unscharfem Bild nachführen. Geräte ohne Tiefensensor erhalten dieselbe Aufgabe mit Kontrollmaß. |
| AUF-04 | Verschlüsselte Übergabe | Geplant | P0 | L | AUF-02, KER-09 | Datei- und LAN-Transfer mit authentifizierter Verschlüsselung, Medienmanifest und Wiederaufnahme nach Unterbrechung. | Abgebrochenen Transfer fortsetzen. Falscher Schlüssel, ein beschädigter Block und schon übertragene Bilder erzeugen kein Teilprojekt. |
| AUF-09 | Punktwolken lesen und registrieren | Erledigt | P0 | L | AUF-01, KER-08 | E57, LAS, LAZ, PLY und XYZ einzeln importieren. Maßstab, Transformationskette und Registrierungsresiduen dokumentieren. | Zwei bekannte Scanpositionen zusammenführen und an unabhängigen Punkten prüfen. Mehrdeutige Ausrichtung zurückweisen. |
| GPU-06 | Gekachelte Punktwolke | Erledigt | P0 | L | GPU-03, AUF-09 | Räumliche Blöcke mit Punktbudget, Priorität aus dem Sichtfeld und stufenweiser Verfeinerung laden. | 100 Millionen Punkte lokal durchfahren. Erstes bedienbares Bild, Spitzenverbrauch, Treffer und Messmaß protokollieren. |

### 0.9.7 · Eigene fotogrammetrische Rekonstruktion

Innenräume und Außenfassade eines kontrollierten Beispiels in einen gemeinsamen metrischen Bezug bringen. Nicht zur Berechnung verwendete Kontrollmaße separat ausweisen.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AUF-05 | Kameramodell und Eingangsprüfung | Erledigt | P0 | L | AUF-01 | JPEG, PNG und HEIC lesen. Orientierung, Brennweite, Hauptpunkt und Linsenverzeichnung mit einem Kalibriermuster schätzen. | Synthetische Projektion mit Verzeichnung zurückrechnen. Fehlende Kalibrierung und unbekannten Maßstab kennzeichnen. |
| AUF-06 | Videobilder und Merkmalsabgleich | Erledigt | P0 | L | AUF-05 | MP4 und MOV lokal decodieren. Bilder nach Schärfe und Überlappung auswählen, wiederkehrende Punkte finden und Ausreißer filtern. | Je ein Video und eine Fotoreihe mit Wiederholstruktur getrennt prüfen. Unscharfe und identische Bilder tragen keine künstliche Basis bei. |
| AUF-07 | Kameraposen und Triangulation | Erledigt | P0 | L | AUF-06 | Relativlagen aus Punktpaaren ermitteln, ausreichend getrennte Sichtstrahlen schneiden und eine dünne Punktwolke berechnen. | Bekannte Kamerabahn rekonstruieren, Verdeckung und reine Rotation erkennen. Punkte hinter der Kamera verwerfen. |
| AUF-08 | Gemeinsame geometrische Optimierung | Erledigt | P0 | L | AUF-07 | Kameraposen und Objektpunkte gemeinsam mit robusten Fehlergewichten verbessern. Skalierung gesondert einführen. | Ausgangsfehler und Endfehler je Bild mit unabhängiger Referenz vergleichen. Kontrollmaße fließen nicht in die Optimierung ein. |
| AUF-10 | Dichte Geometrie und Innen-Außen-Bezug | Erledigt | P0 | L | AUF-08, KER-08 | Tiefen aus mehreren Bildern ermitteln, widersprüchliche Sichtlinien kennzeichnen und über gemeinsame Übergänge zusammenführen. | Keller, Treppenhaus und Fassade mit Kontrollpunkten verbinden. Ein fehlender Übergang darf keinen frei erfundenen Versatz ergeben. |
| AUF-11 | Ebenen, Kanten und Oberflächen | Erledigt | P0 | L | AUF-01 | Orientierte Flächen in Punktmengen schätzen, Inlier, Streuung und belastbare Ausdehnung erfassen. Schiefe Bauteile erhalten. | Bekannte Wand mit Ausreißern und nicht rechtwinklige Ecke rekonstruieren. Doppelte und kollineare Punkte bleiben ungeklärt. |

### 0.9.8 · Bearbeitbarer Bestand

Ein unabhängiger Prüfer kann zu jeder gemessenen Wand den Ausschnitt, den Fehler und die menschliche Entscheidung wiederfinden. Unbekannte Schichten bleiben offen.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AUF-12 | Quellen am Bauteil | Erledigt | P0 | L | AUF-11, KER-03 | Gemessene, abgeleitete, vorgeschlagene, bestätigte und ungeklärte Aussagen pro Eigenschaft mit Beleg und Unsicherheit verbinden. | Eine manuell veränderte Wandfläche behält den ursprünglichen Messbeleg. Keine Verwechslung zwischen Materialannahme und Messung. |
| AUF-13 | Visueller Bestandsagent | In Prüfung | P0 | L | AUF-12, KI-07 | Nur freigegebene Ausschnitte, Schnitte und Messwerte zur Klassifikation nutzen. Rohvideos und Audios bleiben lokal. | Einen Bildausschnitt freigeben, die Klassifikation korrigieren und die Alternative lokal übernehmen. Ein abgelehnter Ausschnitt verlässt das Gerät nicht. |
| AUF-14 | Raum und Gebäudehülle rückmodellieren | Erledigt | P0 | L | AUF-12, KER-04 | Wände, Decken, Böden, Fenster und Türen aus benachbarten Flächen parametrisieren. Öffnungskanten mit Messpunkten verknüpfen. | Schiefe Wohnung mit Nischen und verschiedenen Raumhöhen nachmodellieren, Maße manuell korrigieren und erneut gegen die Punkte rechnen. |
| AUF-15 | Tragwerk, Dach und sichtbare Anlagen | Geplant | P1 | L | AUF-14 | Stützen, Unterzüge, Treppen, Dächer, Heizkörper, Sanitärobjekte und sichtbare Leitungen als Kandidaten mit Klasse und Unsicherheit liefern. | Überdeckte Leitung bleibt Annahme. Eine bestätigte Stütze kann mit ihrem gemessenen Querschnitt direkt geändert werden. Stand und Tests im [Bericht](Test/AUF-15/Kandidaten.md). Teilstand mit Stützen, Unterzügen und Leitungen. Treppen, Dächer, Heizkörper, Sanitärobjekte und ein echter Scan offen. |
| AUF-16 | Unabhängige Maßkontrolle | In Prüfung | P0 | L | AUF-01, AUF-12 | Getrennte Prüfmengen und Fehlerschwellen für Gesamtmodell, Anschlussdetail und Fertigungsmaß anwenden. Nachmessstellen verorten. | Mindestens 95 Prozent innerhalb 20 mm am Gebäude und 5 mm am separat erfassten Detail. Fehlende Kontrolle oder ungeprüftes Fertigungsmaß sperrt dessen Freigabe. |
| ENT-01 | Gemeinsamer Gebäudeentwurf | Aktiv | P0 | L | KER-05, KER-07 | Aus Text oder Bild einen strukturierten KI-Vorschlag erzeugen. Geometrie, Räume, Türen und Fenster im selben Rust-Kern wie manuelle Änderungen prüfen. 122 3D-Möbelvorlagen mit veränderlicher Fachteilung anbieten, alle Geschosse aus dem Raumbuch möblieren, Möbel bei Wandänderungen mitführen und Wege zu Türen, Treppen und Möbeln je Raum vergleichen. H1 mit 48 Möbeln auf drei Ebenen als Referenz nutzen. Wand, Elektro und Küche gemeinsam beauftragen und Herstellerplatten für Rahmen und Böden im Zuschnitt trennen. | Eingerichtetes 3D-Modell öffnen, korrigieren und speichern. Bibliotheksmöbel und Schrankspalten im Grundriss oder in 3D anklicken oder beim Sprechen zeigen. Stellplätze relativ zur Front verschieben, drehen und prüfen. Vorgaben der Spalte je Schublade überschreiben. Regalböden einzeln zurücksetzen. Auszüge und Böden oberhalb oder unterhalb eines gezeigten Teils einfügen, kopieren und einzeln entfernen. Feste Bezüge und individuelle Werte der Nachbarteile erhalten. Stärken von Korpus, Fronten, Rückwand und Regalböden einstellen und die Plattenliste aus dem 3D-Modell prüfen. Eine Werkstattkopie mit Kanten und Träger erstellen und Rundung je Teil nachweisen. Beim Weiterzeichnen im OG den Zuschnitt im Hintergrund ermitteln, Änderungen am Schrank erkennen und die Kopie getrennt öffnen oder verwerfen. Offene Träger nach Format, Faserrichtung und Nenndicke ergänzen und bereits belegte Teile schützen. Rückwände auf Trennwänden von Hand oder nach Herstellerformat teilen. Stöße beim Spiegeln und Ändern der Spalten mitführen. Sichtbare Fronten, Griffe und Böden in 3D gezielt bearbeiten. Spalten verschieben, kopieren, leer einfügen oder entfernen. Spalte oder Schrank spiegeln. Bei Spiegelkopien Anschläge, Griffe, lichte Breiten und Öffnungsraum prüfen. Lichte Fachbreiten festlegen und den Rest proportional verteilen. Anschläge, Böden und Auszüge mit dem KI-Agenten oder direkt ändern und während der Arbeit im OG gezielt zurücknehmen. Feste Abstände von oben und unten bei neuer Schrankhöhe beibehalten. Beim Wandversatz die aktive Möbelspalte mitführen. Wand und Fachteilung unabhängig zurücknehmen. Fixierte Möbel erhalten. Maßänderungen nur auf Wunsch. Küche, Leitung und Wand im EG während der Arbeit im OG einzeln zurücknehmen. Schwenkweg und Auszugsraum am aufgestellten Schrank prüfen. Öffnungswinkel und Auszugsweg je Spalte einstellen oder maximieren. Teile und Innenmaße prüfen. Auftrag ohne Konto, Abbruch, Konflikt und fehlerhafte Modellantwort prüfen. |
| ENT-02 | Baugrundstück aus Kataster und OpenStreetMap | In Prüfung | P0 | L | BIM-08 | Kataster als GeoJSON, DXF und GML importieren. OSM-Auszug oder Kartenausschnitt mit Quellenhinweis, Bezugssystem, Nordrichtung und Maßstab zuordnen. Amtliche Grenzen getrennt halten. | Zwei Flurstücke wählen, mit Kontrollstrecke prüfen und Lage bearbeiten. Innenringe, falsches Bezugssystem und Grenzübertritt erkennen. |
| ENT-03 | Handskizze zum Gebäude mit Innenausbau | Geplant | P0 | L | ENT-01, ENT-02 | Skizze zeichnen oder fotografieren, auf Grundstück verankern. Der KI-Agent entwickelt Kubatur, Dach und Geschosse. Textauftrag für Räume, Erschließung und Ausstattung bei gesperrter Außenkontur. | L-förmiges Haus auf schrägem Grundstück, Küche und Bad ändern. Fixierte Außenmaße und Öffnungen bleiben erhalten. |
| KI-08 | Generativer Gebäudeentwurf allein aus Text | In Prüfung | P0 | L | ENT-01 | Aus einer freien Beschreibung ohne Bild oder Vorlage mehrere vollständige Varianten mit Geschossen, Hülle, Raumprogramm, Erschließung und Tageslichtbezug entwickeln. | Zwei unterschiedliche Gebäude aus demselben Text vergleichen. Flächenbilanz, Zielabweichungen, Teilübernahme und manuelle Korrektur prüfen. Umgesetzt, Stand im [Bericht](Test/KI-08/Entwurf-aus-Text.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| ENT-04 | Papiergrundriss als bearbeitbares Bestandsmodell | In Prüfung | P0 | L | ENT-01, AUF-12 | Scan, PDF oder schräges Foto entzerren und mit Kontrollmaß skalieren. Wandachsen und Stärken, Symbole, Maßketten, Türen, Fenster, Treppen und Räume geschossweise rekonstruieren. | Dieselbe Wohnung aus Scan und Foto überlagern. Unabhängige Kontrollmaße, fehlende Öffnungen, unsichere Lesarten und Korrekturen am Bauteil prüfen. Stand und Tests im [Bericht](Test/ENT-04/Papierplan.md). Schräge und runde Wände, Texterkennung und Praxistest mit echten Plänen offen. |
| ENT-05 | Bestandsplan mit Fotos und Video verfeinern | Geplant | P0 | L | ENT-04, AUF-14 | Innen- und Außenbilder sowie lokal extrahierte Videobilder am Plan registrieren. Höhen, Laibungen, sichtbare Details und Änderungen als belegte Ergänzungen anbieten. | Bei widersprüchlichem Fenster und fehlender Wand Bildquelle, Planstand, Abweichung und Nachmessbedarf zeigen. Keine stille Überschreibung bestätigter Maße. |
| KI-09 | Bestand im Modell prüfen | In Prüfung | P0 | L | AUF-14, KER-06 | Kandidaten mit belegten Messungen abgleichen und zuerst die für weitere Entscheidungen kritischen Lücken nennen. | Eine falsche Wandstärke bleibt ungeklärt. Nach einer Kontrollmessung ändern sich genau die verknüpften Vorschläge. Stand und Tests im [Bericht](Test/KI-09/Bestandspruefung.md). Der Praxistest mit echten Scanbelegen ist offen. |

### 0.9.9 · Bauteile bis zum Ausführungsdetail

Das mehrgeschossige Referenzwohnhaus mit Keller, Sanierung, Anbau, Dach und Technik durch Bestand, Rückbau und Neubau führen. Auf demselben Stand Pläne von 1 zu 100 bis 1 zu 1 prüfen.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| BIM-08 | Grundstück und Baugelände | Erledigt | P0 | L | GEO-01, KER-08 | Grenzen, Geländedreiecke und Höhenlinien zusammen mit den Bauzuständen ablegen. | Abtrag und Auftrag mit einem bekannten Geländekeil prüfen. Keine doppelte Volumenanrechnung an der Grenze. |
| LAND-01 | Vermessung und Höhenbezug | In Prüfung | P0 | L | KER-08, BIM-08 | Festpunkte, Tachymeter- und GNSS-Punkte, XYZ, CSV, LandXML, Punktwolken und Höhenraster mit Lagebezug, Höhensystem, Einheit und Messqualität einlesen. Quelle und Bearbeitung getrennt halten. | Zwei Aufnahmen an unabhängigen Punkten vergleichen. Ein Höhenversatz und vertauschte Achsen müssen vor der Übernahme auffallen. Umgesetzt, Stand im [Bericht](Test/LAND-01/Hanghaus.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| LAND-02 | Digitales Geländemodell bearbeiten | In Prüfung | P0 | L | LAND-01 | Dreiecksnetz aus Punkten, Höhenlinien und Bruchkanten erzeugen. Punkte verschieben, Kanten erzwingen, Löcher und Bearbeitungsgrenzen setzen. Höhen, Neigung und Profile in 2D und 3D abfragen. | Bei einer Böschung mit Hof und ausgesparter Baugrube die Kante versetzen. Kein Dreieck überspannt die Aussparung. Kontrollschnitte und Rücknahme prüfen. Handrechnung, Tests und Grenzen im [Bericht](Test/LAND-02/Gelaendemodell.md). Netze über 128 Punkte, Import aus DXF und LandXML, echte Vermessungsdaten und Fachabnahme offen. |
| LAND-03 | Flurstücke und Umgebung | In Prüfung | P0 | L | ENT-02, LAND-01 | Flurstücke gemeinsam bearbeiten, Grenzpunkte und Flächen prüfen. Teilungen als Entwurf kennzeichnen. Straßen, Nachbarn, Bäume, Gewässer, Luftbilder und Vermessung als getrennte, datierte Ebenen darstellen. | Zwei Parzellen mit Innenring verbinden und wieder trennen. Grenzverlauf, Fläche, Quelle und Nachbarhöhen bleiben beim Austausch erhalten. Stand und Tests im [Bericht](Test/LAND-03/Flurstuecke.md). Echte Katasterdaten, amtliche Toleranzen und Fachabnahme offen. |
| BIM-09 | Gründung | Erledigt | P0 | L | CAD-09, BIM-08 | Bodenplatte, Streifen-, Einzelfundament und Abstufungen in den Höhenbezug einbinden. | Kelleraußenwand und Anbau auf unterschiedlichen Höhen gründen. Mengen und gemeinsamer Schnitt stimmen überein. |
| BIM-10 | Veränderliche Wände | In Prüfung | P0 | L | CAD-09, KER-05 | Gerade und gekrümmte Achsen, Neigung, variable Dicke, unterschiedliche Oberkanten und Materialwechsel verarbeiten. Versionierte Aufbauten und gemeinsame Baustoffe für Außen- und Innenwände verwenden. | Geneigte Wand unter Dach mit schräger Laibung prüfen. Nettoflächen beider Seiten ausgeben. Bei Typänderungen lokale Ausnahmen und neu belegte Stellplätze prüfen. Achsmaß und Modellmenge an einer Innenwand mit Tür, Sturz und Putz abgleichen. |
| BIM-11 | Luftraum und Split-Level | In Prüfung | P0 | L | KER-04, BIM-05 | Rücksprünge, offene Bereiche und Teilgeschosse mit eigenen Flächen und Höhen verbinden. | Zwischenpodest in zwei Schnitten kontrollieren. Die offene Galerie zählt nur an tatsächlich vorhandenen Böden. |
| BIM-12 | Mehrschichtige Platten | In Prüfung | P0 | L | CAD-09, KER-05 | Gefälle, freie Öffnungen und schichtweise Randanschlüsse der Decken definieren. | Trapezförmiger Deckenausschnitt mit geneigtem Estrich. Schacht bleibt in allen betroffenen Schichten frei. |
| BIM-13 | Dach und Gaube | In Prüfung | P0 | L | BIM-10, BIM-12 | Flach-, Pult-, Sattel-, Walm- und kombinierte Dächer mit Grat, Kehle, Gaube und Abläufen bilden. | Rücksprung des Anbaus in der Dachaufsicht und zwei Schnitten prüfen. Ablauf und zugehörige Dachteilfläche stimmen. Außen- und Innenwände laufen bis zur Dachunterseite, auch über First, Grat und Kehle. Fenster im Giebel mit Prüfung von Öffnung und Sturz. Traufe auf Auflager, Rinne, Fallrohr und Attika mit Abdeckung im [Bericht](Test/BIM-13/Dach.md). Fußpfette, Traufbrett und Praxistest offen. |
| BIM-14 | Öffnung und Verschattung | In Prüfung | P0 | L | CAD-11, BIM-10 | Fenster, Türen und Schiebeanlagen mit Anschlag, Teilung, Rahmen, Verschattung und Wandbezug führen. | Nach einer Breitenänderung passen Ansicht, Rohbauöffnung, Beschattung und Bestellliste zusammen. |
| BIM-15 | Fassade und Bekleidung | In Prüfung | P1 | L | BIM-10 | Pfosten und Riegel, Bekleidungsraster und Unterkonstruktion an Öffnungen und Geschosse anbinden. | Versetzte Öffnung unterbricht das Raster korrekt. Maß und Anzahl der verbleibenden Bekleidungen prüfen. Stand und Tests im [Bericht](Test/BIM-15/Fassade.md). Gebogene und geneigte Wände und der Praxistest offen. |
| BIM-16 | Vertikale Erschließung | In Prüfung | P0 | L | BIM-11, BIM-12 | Treppenläufe, Podeste, Rampen, Geländer, Schächte, Aufzüge und Durchbrüche koppeln. | Vom Keller zum Dach jede Ebene erschließen. Öffnung und Kopfhöhe nach Änderung der Decke erneut prüfen. Stand und Tests in den Berichten zu [Treppen](Test/BIM-16/Treppe.md) sowie zu [Rampen, Schächten und Aufzügen](Test/BIM-16/Erschliessung.md). Ausschnitt der Bodenplatte für die Schachtgrube, Treppenläufe hinter der Schnittebene und Fachabnahme offen. |
| BIM-17 | Innenausbau und Bibliotheken | In Prüfung | P0 | L | BIM-12, BIM-14 | Belag, Estrich, Deckenbekleidung, Vorwände, Einbauten und Möbel raumbezogen modellieren. Herstellerdaten für Bauteile, Platten, Beschläge und Geräte mit Projektvarianten und Bürotypen verbinden. | Nach Umbau einer Trennwand Belagsgrenze, freie Höhe, Mengen, Möbelkonflikte und Laufwege prüfen. Eine Maßküche samt Ausschnitten, Beschlägen und Bearbeitungen mit einer Tischlerei bis zum realen Muster fertigen und abgleichen. Erster Teil im [Bericht](Test/BIM-17/Innenausbau.md): Fußbodenaufbau, Wand- und Deckenbekleidung je Raum oder frei gezeichnetem Bereich in Grundriss, Schnitt, 3D und Mengen, mit Fensterlaibungen, Ecken ohne Kerbe und ohne doppelten Putz. Offen: Möbelkonflikte, Laufwege, Herstellerdaten, Maßküche mit Tischlerei, Praxistest. |
| BIM-18 | Bestand und Schäden | In Prüfung | P0 | L | AUF-12, BIM-10 | Reale Schiefstellung und Nischen erhalten. Schäden mit Ort, Kategorie, Quelle, Datum und Bearbeitungsstand verknüpfen. | Bestandsschnitt gegen Messwerte halten. Eine begradigte Neubauvariante verändert den Befund nicht. Beide Abnahmefälle und sechs weitere Tests im [Bericht](Test/BIM-18/Bestand.md). Praxistest, Gebäudeschnitt, 3D-Nischen und Anbindung an AUF-12-Belege offen. |
| BIM-19 | Bauzustände und Sanierung | In Prüfung | P0 | L | BIM-18, BIM-07 | Bestand, temporäre Maßnahmen, Abbruch, Neubau und Alternativen über zeitliche Abhängigkeiten abbilden. | H1 R8 bis R11 zeigt Tür 11 an Tag 1 bis 5 geschlossen und ab Tag 6 wieder offen. Fenster 16 bleibt ab Tag 3 geändert. Randtage, Rücknahme, Speicherung und Druck prüfen. |
| BIM-20 | Referenzwohnhaus | In Prüfung | P0 | L | BIM-09, BIM-13, BIM-14, BIM-16, BIM-17, BIM-19 | Eine feste Modellserie mit Keller, Wohngeschossen, Dach, Anbau und gemischten Baustoffen ausliefern. | Von der leeren Datei bis zu Umbauplänen durchspielen. Alle Pflichtmaße mit dem unabhängigen Prüfblatt vergleichen. Stand und Tests im [Bericht](Test/BIM-20/Referenzwohnhaus.md). Rinnen, Fallrohre und Fachabnahme offen. |
| BIM-21 | Wand und Decke im Schnitt | In Prüfung | P0 | M | BIM-04, BIM-12 | Wand, Wandfuß, Deckenrand und Decke im Gebäudeschnitt aus denselben Modellschichten zeichnen. Schnittkante kräftig, Schichtgrenzen dünn, gleiche Baustoffe ohne Fuge. Dämmung und Schraffur laufen über die Geschosse durch. Keine Bedienzeichen im Druck. | Außenwand mit WDVS über zwei Geschosse mit Stahlbetondecke, Holzrahmenwand und Innenwand unter Decke: Schichten überlappen nicht, Dämmung durchgehend, Estrich bis Wandinnenseite. Vorher-Nachher-Bilder im [Bericht](Test/BIM-21/Schnitt.md). Praxistest und Randbeton unter dem Wandfuß offen. |
| BIM-22 | Solaranlage auf dem Dach | In Prüfung | P1 | M | BIM-13 | Modulfelder für Photovoltaik und Solarthermie auf Dachflächen belegen, dachparallel, aufgeständert oder Ost-West. Ränder, Gauben, Abläufe, Dacheinbauten und Wartungswege bleiben frei. Schatten, Stränge, IFC und Lastübergabe gehören dazu. Leistung und Eigenlast nur mit belegten Moduldaten. | Satteldach mit Gaube und Flachdach mit Attika von Hand nachrechnen. Geänderte Neigung oder verschobene Gaube macht betroffene Module ungültig. Stand und Tests im [Bericht](Test/BIM-22/Solaranlage.md). Den Ertrag rechnet KIONOV.buildingphysics. Elektroplanung, Unterkonstruktion, gemeinsame Last mit dem Gründach und Fachabnahme offen. |
| BIM-23 | Gründach planen | In Prüfung | P1 | M | BIM-13, REG-01, REG-02 | Extensive und intensive Begrünung und Retentionsdach auf flachen und geneigten Dächern, freie Streifen um Rand, Abläufe, Durchdringungen und Gauben, Kies, Schubschwellen, Randprofil, Schichtmengen, Eigenlast, Übergabe an Regenwasser, Probelauf im Tragwerk, IFC und Planblatt, Abstimmung mit der Solaranlage | Flächen, Mengen, Last, Hangabtrieb und Abfluss von Hand nachgerechnet, Tests und Prüfbilder im [Bericht](Test/BIM-23/Gruendach.md). Fachliche Durchsicht offen. |
| BIM-24 | Dachfenster und Lichtkuppeln | In Prüfung | P1 | M | BIM-13 | Dachfenster, Lichtkuppeln, Dachausstiege, Lüfter und Kamine als Bauteile in die Dachflächen setzen. Die Öffnung gilt für 3D, Schnitt, Mengen und IFC. Hersteller, Kennwerte und Mindestabstand nur mit Quelle. | Öffnung, Abstände und Netto-Dachfläche am Satteldach und am Flachdach von Hand nachrechnen. Eine neue Gaube oder geänderte Neigung macht betroffene Einbauten sofort ungültig. Stand und Tests im [Bericht](Test/BIM-24/Dacheinbau.md). Öffnung in der Dachplatte, Eindeckrahmen und Praxistest offen. |
| BIM-25 | Flachdachgefälle und Notentwässerung | In Prüfung | P1 | M | BIM-13, REG-01 | Gefälledämmung auf ebener Dachplatte zu den Abläufen mit Hoch- und Kehllinien, Dicken und Volumen. Anschlusshöhe gegen die Attika, Notabläufe und Notüberläufe, Anstau und Wassermenge bis zum Überlaufen. | Rechteck mit einem und zwei Abläufen und L-Form von Hand nachrechnen. Eine Teilfläche ohne Notweg wird gemeldet. Stand und Tests im [Bericht](Test/BIM-25/Flachdach.md). Übernahme durch Gründach, Solaranlage, Dachentwässerung und Tragwerk, IFC-Ausgabe und Fachabnahme offen. |
| BIM-26 | Absturzsicherung und Schneefang | In Prüfung | P1 | M | BIM-13 | Anschlagpunkte, Seilsysteme, Geländer, Wartungswege und Schneefänge auf Dachflächen planen. Randabstand, Reichweite, offene Dachränder und unterbrochene Wege aus der Geometrie prüfen. Grenzwerte sind Eingaben mit Quelle. | Satteldach mit Gaube und Flachdach mit Attika von Hand nachrechnen. Vorgeschlagene Punkte decken den Dachrand. Geändertes Dach führt die Bauteile nach. Stand und Tests im [Bericht](Test/BIM-26/Dachsicherheit.md). Kein Nachweis der Absturzsicherung und keine Bemessung. Blitzschutz und Fachabnahme offen. |
| BIM-27 | Grundlagen für große Referenzgebäude | In Prüfung | P0 | M | BIM-16, BIM-20 | Mehrere Treppenhäuser je Geschosspaar, Raumnamen als Fachoperation, viele Öffnungen in einem Verlaufsschritt und eine eigene Auswahl der Referenzgebäude am Einstieg. | Zwei Treppen im selben Geschoss mit eigener Öffnung in Plan, Schnitt, 3D und IFC. Ein Gebäude mit mehr als 100 Öffnungen lässt sich bis zum leeren Blatt zurücknehmen. Vorhandene Projekte bleiben unverändert. Stand und Tests im [Bericht](Test/BIM-27/Referenzgrundlagen.md). Fachabnahme offen. |
| BIM-28 | Referenzhotel mit Gastronomie | In Prüfung | P0 | L | BIM-27 | Erfundenes Hotel mit Zimmergeschossen, Restaurant, Küche, Lager, Technik, zwei Treppenhäusern und Aufzug vom leeren Blatt bis zu den Plänen aufbauen. | Prüfblatt vor dem ersten Lauf festlegen und alle Pflichtmaße vergleichen. Speichern, Rücknahme und Einstieg prüfen. Stand und Tests im [Bericht](Test/BIM-28/Referenzhotel.md). Bemessung, Küchentechnik, Lüftung, Badschächte, Rettungswege und Fachabnahme offen. |
| BIM-29 | Referenzbürogebäude | In Prüfung | P0 | L | BIM-27 | Erfundenes Bürogebäude mit Stützenraster, Kern, Zellen- und Großraumbüro, Besprechung, Fassade und Flachdach mit Technik aufbauen. | Prüfblatt vor dem ersten Lauf festlegen und alle Pflichtmaße vergleichen. Speichern, Rücknahme und Einstieg prüfen. Stand und Tests im [Bericht](Test/BIM-29/Referenzbuero.md). Bemessung, Entwässerung, Dachgeräte, Rettungswege und Fachabnahme offen. |
| BIM-30 | Referenzmehrfamilienhaus | In Prüfung | P0 | L | BIM-27 | Erfundenes Mehrfamilienhaus mit gleichen und abweichenden Wohnungen, Keller, Treppenhaus, Aufzug und Balkonen aufbauen. | Prüfblatt vor dem ersten Lauf festlegen und alle Pflichtmaße je Wohnung vergleichen. Speichern, Rücknahme und Einstieg prüfen. Stand und Tests im [Bericht](Test/BIM-30/Referenzmehrfamilienhaus.md). Brandschutz, Schallschutz, Balkonbemessung und Fachabnahme offen. |
| BIM-31 | Referenzumbau | In Prüfung | P0 | L | BIM-19, BIM-20 | Erfundenes Bestandsgebäude mit Umnutzung, Rückbau, neuen Öffnungen, Anbau und Dachausbau durch alle Bauzustände führen. | Bestand, Abbruch und Neubau getrennt gegen das Prüfblatt vergleichen. Kein Bauteil zählt doppelt. Umbaupläne je Zustand prüfen. Stand und Tests im [Bericht](Test/BIM-31/Referenzumbau.md). Bauzustand von Platten, Dächern und Treppen sowie Fachabnahme offen. |
| BIM-32 | Balkone und Loggien | In Prüfung | P0 | M | BIM-12, BIM-16 | Platte mit Umriss und Gefälle, Abdichtung, Belag, Geländer, Entwässerung und Anschluss an Wand und Decke als eigenes Bauteil führen. | Platte, Belag und Geländer am Referenzmehrfamilienhaus von Hand nachrechnen. Lage und Lastangaben erreichen das Tragwerk ohne eigene Bemessung. Stand und Tests im [Bericht](Test/BIM-32/Balkone.md). Holzbalkendecke, Rinnen, Kopieren mit dem Geschoss, Verschattung und Fachabnahme offen. |
| BIM-33 | Gebäudeachsen und Raster | In Prüfung | P0 | M | BIM-12 | Achsen mit Bezeichnung, freien Abständen und gedrehten Teilrastern anlegen. Wände, Stützen, Träger und Fundamente daran fangen und binden. | Raster mit 5 × 4 Achsen und 20 Stützen, eine Achse um 0,60 m verschieben. Gebundene Bauteile folgen in allen Geschossen in einem Schritt. Stand und Tests im [Bericht](Test/BIM-33/Achsraster.md). Austausch mit fremden IFC-Dateien und Fachabnahme offen. |
| BIM-34 | Wohnungen, Nutzungseinheiten und Flächen | In Prüfung | P0 | L | BIM-11 | Räume zu Einheiten zusammenfassen. Brutto-, Netto- und Wohnflächen nach austauschbarem Regelprofil mit Quelle laufend berechnen. | Drei Wohnungen, eine über zwei Ebenen mit Dachschräge und Balkon, von Hand nachrechnen. Eine Trennwand versetzen und die Differenz je Wohnung zeigen. Stand und Tests im [Bericht](Test/BIM-34/Einheiten.md). Fachabnahme der Flächenprofile offen. |
| BIM-35 | Raumtypen und Geschossvorlagen | In Prüfung | P0 | L | BIM-27 | Wiederkehrende Räume und Geschosse als Typ führen, auch gespiegelt und gedreht. Änderungen am Typ wirken nach Vorschau, Abweichungen bleiben erhalten. | Zwölf Hotelzimmer, vier gespiegelt, eines mit breiterer Tür. Nach einem Fensterwechsel am Typ behält dieses Zimmer seine Tür. Stand und Tests im [Bericht](Test/BIM-35/Raum-und-Geschosstypen.md). Treppen, Stützen und Leitungen im Typ, Zuordnung in IFC und Fachabnahme offen. |
| BIM-36 | Weitere Dachformen | In Prüfung | P1 | L | BIM-13 | Zelt-, Krüppelwalm-, Mansard-, Shed- und Tonnendach mit Sparren, Rändern, Entwässerung und Aufbauten ergänzen. | Jede Form über 10 × 8 m mit Fläche, Firsthöhe, Gratlänge und Rauminhalt von Hand nachrechnen. Stand und Tests im [Bericht](Test/BIM-36/Dachformen.md). Querschnitte der Sparren und Fachabnahme offen. |
| BIM-37 | Kellerabdichtung, Lichtschächte und Schornstein | In Prüfung | P1 | L | BIM-16, BIM-24 | Abdichtung an Bodenplatte und erdberührten Wänden, Drainage und Lichtschächte führen. Den Schornstein von der Feuerstätte bis über Dach durch alle Decken aussparen. | Keller am Hang mit zwei Lichtschächten und einem Zug durch zwei Decken und das Dach. Flächen, Zuglänge und Aussparungen von Hand nachrechnen. Stand und Tests im [Bericht](Test/BIM-37/Keller-und-Schornstein.md). Mehrzügige Schornsteine, Formstücke, Spiegeln und Fachabnahme offen. |
| BIM-38 | Vordach, Wintergarten und Glasdach | In Prüfung | P1 | M | BIM-15 | Vordächer, Glasdächer, Lichtbänder und Wintergärten mit Anschlusshöhen und Verglasung führen. Beheizt oder unbeheizt ist eine Angabe am Raum. | Vordach, Wintergarten und Lichtband von Hand nachrechnen. Den Wintergarten verbreitern und zurücknehmen. Stand und Tests im [Bericht](Test/BIM-38/Vorbauten.md). Regenwasserberechnung, Glasstatik, Wärmebrücken und Fachabnahme offen. |
| BIM-39 | Türen, Tore und Beschläge | In Prüfung | P1 | L | BIM-14 | Garagentore, weitere Türarten und Glastrennwände führen. Beschlag, Schließung und Schutzanforderungen als Angaben mit Quelle in die Türliste übernehmen. | Ein zu niedriger Sturz über dem Sektionaltor wird verständlich gemeldet. Die Türliste folgt einer verbreiterten Tür. Stand und Tests im [Bericht](Test/BIM-39/Bericht.md). Nachweise zu Feuer-, Rauch- und Schallschutz, Herstellermaße und Fachabnahme offen. |
| BIM-40 | Doppel- und Reihenhaus, mehrere Gebäude | In Prüfung | P1 | L | BIM-09 | Mehrere Gebäude mit eigener Lage, Höhe und eigenen Geschossen führen. Haustrennwand und Gebäudefuge laufen vom Fundament bis zum Dach. | Drei Reihenhäuser, das mittlere gespiegelt und 0,40 m höher. Mengen je Haus und in Summe ohne doppelte Trennwand prüfen. Stand und Tests im [Bericht](Test/BIM-40/Hausgruppe.md). Summen über alle Häuser bei Kosten, Statik und Energie, gemeinsame Planblätter und Fachabnahme offen. |
| BIM-41 | Böden, Decken und Bekleidungen im Ausbau | In Prüfung | P1 | M | BIM-39 | Doppel- und Hohlböden, Sockelleisten, Wandfliesen und abgehängte Decken mit Aufbauhöhe führen. Lichte Höhe und Schwellen folgen. | Büroraum 6,00 × 5,00 m mit Hohlboden und abgehängter Decke. Flächen, Längen und lichte Höhe von Hand nachrechnen. Stand und Tests im [Bericht](Test/BIM-41/Bericht.md). Zwei Bekleidungen auf einer Wand, Laibungen in IFC und Fachabnahme offen. |
| BIM-42 | Hallen, Fertigteile und Tiefgarage | In Prüfung | P2 | L | BIM-33 | Sandwichpaneele, Trapezblech, Fertigteile und Hallenrahmen führen. Tiefgaragen mit Stellplätzen, Fahrgasse und lichter Höhe prüfen. | Halle 30 × 15 m und Tiefgarage mit 20 Stellplätzen nachrechnen. Eine störende Stütze wird gemeldet. Stand und Tests im [Bericht](Test/BIM-42/Hallen-und-Tiefgaragen.md). Gefälle, Räume und Tore der Halle, Anschluss der Rampe und Fachabnahme offen. |
| BIM-43 | Shedverglasung in der Raumhülle | In Prüfung | P1 | M | BIM-36 | Glasflächen des Sheddachs mit Größe, Himmelsrichtung und Kennwerten an Heizlast und Raumhülle geben. Ohne belegten U-Wert bleibt die Fläche offen. | Glasflächen je Raum und Richtung von Hand nachrechnen. Stand und Tests im [Bericht](Test/BIM-36/Shedverglasung.md). Rahmen, Sprossen und Fachabnahme offen. |
| BIM-44 | Sparren und Auswechslungen für das Tragwerk | In Prüfung | P1 | M | BIM-36, STR-01 | Sparren an Gauben und Dachöffnungen auswechseln und jeden Stab mit Lage und Länge an die Tragangaben geben. | Sparrenlage, Wechsel und Stablängen gegen die unabhängige Rechnung prüfen. Stand und Tests im [Bericht](Test/BIM-36/Sparrenlage.md). Querschnitte, Bemessung und Fachabnahme offen. |
| BIM-45 | Tonnendach als Kreisbogen | In Prüfung | P1 | M | BIM-36 | Das Tonnendach als echten Bogen in Schnitt, Ansicht, Mengen und IFC führen. | Bogenlänge, Fläche und Rauminhalt von Hand nachrechnen. Stand und Tests im [Bericht](Test/BIM-36/Tonnendach.md). Fachabnahme offen. |
| BIM-46 | Gebogene und geneigte Wände in allen Ansichten | In Prüfung | P1 | L | BIM-10, BIM-21 | Wandformen aus BIM-10 in 3D, Schnitt, Ansicht und IFC mit ihrer wirklichen Gestalt zeigen. Neigung, Krümmung und Oberkante im Fenster und über den KI-Agenten eingeben. | Eine geneigte und eine gebogene Wand mit Fenster von Hand nachrechnen. Volumen, Schnittkante und IFC stimmen mit den Mengen überein. Stand und Tests im [Bericht](Test/BIM-46/Wandformen.md). Stöße geneigter Wände, Plattenrand und Raumfläche am Bogen, Schichtzeilen im Mengenauszug und Fachabnahme offen. |
| BIM-47 | Zusammenspiel der neuen Bauteile | In Prüfung | P1 | L | BIM-20, BIM-35, BIM-37, BIM-38, BIM-40 | Offene Punkte aus dem gemeinsamen Block schließen: Dachöffnungen in Brandschutz und Kollisionsprüfung, Dach über Wintergarten, Außenanlagen bei mehreren Häusern, gleichnamige Wandtypen. | Je Punkt ein kleiner Fall mit Handrechnung oder erwarteter Meldung. Rücknahme und Speichern prüfen. Stand und Tests im [Bericht](Test/BIM-47/Zusammenspiel.md). Eigene Körper für Schornstein, Aufzug und Rampe in der Kollisionsprüfung sowie Fachabnahme offen. |
| BIM-48 | Wandformen in Mengen, Räumen und Stößen | In Prüfung | P1 | L | BIM-46 | Schichtmengen, Raumflächen und Plattenrand folgen der gebogenen oder geneigten Wand. Stöße mit den Nachbarwänden verschneiden, Fensterbank, Griffe und Auswahl an die Form anpassen. | Raum mit einer gebogenen und einer geneigten Wand von Hand nachrechnen. Fläche, Inhalt und jede Schichtmenge stimmen in Raumbuch, Kosten und IFC überein. Gerade Wände behalten ihre Werte. Stand und Tests im [Bericht](Test/BIM-48/Raum-und-Schichten.md). Fluchtende Stöße, Innenausbau am Bogen und Fachabnahme offen. |
| DET-01 | Detailauftrag nach Änderung | In Prüfung | P0 | L | KER-06, BIM-14 | Nur geänderte Anschlüsse für die Hintergrundbearbeitung vormerken. Ergebnisse an die Ausgangsrevision binden. | Zwei rasche Änderungen und eine Rücknahme liefern höchstens einen aktuellen Vorschlag. Der Agent sieht die vorgemerkten Anschlüsse, sein Vorschlag ist an den Ausgangsstand gebunden und wird nicht automatisch übernommen. „Beim Zeichnen mitarbeiten“ folgt dem Register. 18 Tests und Bilder im [Bericht](Test/DET-01/Detailauftrag.md). Praxistest und externer Agentenkanal offen. |
| DET-02 | Laibung, Sturz und Sohlbank | In Prüfung | P0 | L | DET-01 | Anschlusskanten und Referenzhöhen aus Fenstertyp, Wandaufbau und Einbaulage ableiten. | Drei Fenstergrößen in Mauerwerk und Holz mit eingegebenen Freiräumen prüfen. Stand und Tests im [Bericht](Test/DET-02/Anschluss.md). Zeichnung und 3D zeigen noch eine einheitliche Fuge. Praxistest offen. |
| DET-03 | Dämmung und Abdichtung | In Prüfung | P0 | L | DET-02 | Schichtverläufe am Anschluss und ungeklärte Anforderungen als eigene Sachverhalte vorlegen. | Unterbrechung einer Schicht sichtbar machen. Unbekannte Abdichtung kann nicht stillschweigend bestätigt werden. |
| DET-04 | Befestigung und Sonnenschutz | In Prüfung | P1 | L | DET-02 | Einbau- und Wartungsraum sowie Befestigungsgrund als prüfbare Bauteilvoraussetzungen führen. | Untergrundwechsel macht die betroffene Freigabe ungültig. Eine Kollision mit der Verschattung wird verortet. |
| DET-05 | Detailstufen aus einer Quelle | In Prüfung | P0 | L | DET-02 | Maßstabsabhängige Schnitte und Beschriftung für 1 zu 100, 50, 20, 10, 5 und 1 erzeugen. | Ein geändertes Rohbaumaß ist auf allen sechs Blättern identisch. Nur die Zeichnungstiefe variiert. Stand und Tests im [Bericht](Test/DET-05/Detailstufen.md). Die Prüfung am Ausdruck und der Praxistest sind offen. |
| DET-06 | Teilfreigabe von Detailserien | In Prüfung | P0 | L | DET-03, DET-04, DET-05 | Vorschläge im Bauteil korrigieren, mit Quellen prüfen und in abhängige Teilgruppen zerlegen. | Dämmanschluss zurückweisen, Lage übernehmen und alles mit einem Schritt zurücksetzen. Stand und Tests im [Bericht](Test/DET-06/Teilfreigabe.md). Prüfung am Ausdruck und Praxistest offen. |
| KI-10 | Konstruktionsagent | Geplant | P0 | L | DET-01, KER-07, KI-16 | Der Agent bereitet aus dem aktuellen Modell Schichten und Detailvarianten vor. Das Modell prüft Maße und Konflikte. | Ein Fenster parallel von Hand ändern. Die alte Variante erscheint weder als aktuell noch als freigabefähig. Stand und Tests im [Bericht](Test/KI-10/Fachauftraege.md). Teilstand mit sieben Fachaufträgen und Verweis auf die Fachmodule. Schichten und Detailvarianten offen. |

### 0.10 · Koordination und offener Austausch

Gemeinsame Probe. Zwei Planungsbüros tauschen ein Gebäude in zwei Ständen aus. Eine verschobene Wand, ein neues Fenster, eine gelöschte Tür und eine unveränderte Kennung mit anderer Klasse sind einzeln nachvollziehbar. Fremddaten bleiben bis zur Freigabe getrennt.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| IFC-03 | Referenzen verorten und überlagern | Erledigt | P0 | L | IFC-02, KER-01 | Einheit, Projektnullpunkt, Nordrichtung und Höhenbezug je Referenz speichern. Bei unklarer Lage zwei homologe Punkte und einen Kontrollpunkt anbieten. Lokalen Pfad und Dateifingerabdruck halten. | Zwei Modelle mit unterschiedlichen Ursprüngen überlagern. Am dritten Kontrollpunkt die Restabweichung ausweisen. Fehlende Quellen blockieren das eigene Modell nicht. |
| IFC-04 | Änderungen an Form und Eigenschaften | Erledigt | P0 | L | IFC-03 | Je GlobalId Lage, Geometrie, Typ und vereinbarte Eigenschaften getrennt vergleichen. Hinzugefügte, geänderte und entfernte Objekte in Plan und 3D isolieren. | Bei gleicher ID eine um 80 mm verschobene Wand finden. Reine Dateireihenfolge, Rundung innerhalb der gesetzten Toleranz und Sprachwechsel melden keine Geometrieänderung. |
| IFC-05 | Selektive Übernahme mit Öffnungen | Erledigt | P1 | L | IFC-04, BIM-02 | Gerade Wände samt Öffnungsbezug und Geschoss als bearbeitbare Gruppe rekonstruieren. Nicht eindeutig abbildbare Körper bleiben Referenz. Ursprungskennung, Zuordnung und lokale Ausnahme speichern. | Referenz zweimal laden. Keine Duplikate. Bei geänderter lokaler Breite werden beide Varianten gezeigt. Übernahme und Rücknahme umfassen Wand und Öffnungen. |
| IFC-06 | Prüfpunkte als BCF austauschen | In Prüfung | P1 | M | IFC-04 | Blickpunkt, Objektbezug, Beschreibung, Zustand und lokales Vorschaubild als BCF-Datei ausgeben. Eingehende Rückmeldung derselben Aufgabe zuordnen. | Drei Prüfpunkte in einer unabhängigen Anwendung öffnen und zurücklesen. Eine fehlende Kennung bleibt sichtbar und geht nicht verloren. |
| IFC-07 | Datenanforderungen und Fremdprüfung | In Prüfung | P0 | M | IFC-05, BIM-03 | Vereinbarte Klassen, Eigenschaften und Einheiten je Austauschzweck prüfen. Einen begrenzten Satz IDS-Anforderungen verwenden. Versionen und Abweichungen für Revit und Allplan je Test getrennt erfassen. | Fünf fehlende Eigenschaften gezielt erkennen. Zwei dokumentierte Fremdimporte mit Vergleich der zehn Referenzmaße. Ohne zugängliche Gegenanwendung bleibt die jeweilige Abnahme offen. |
| GEO-01 | Gelände und frühe Varianten | Erledigt | P1 | L | IFC-03, BIM-05 | Geländepunkte und Bruchlinien in lokaler Lage einlesen. Grundstück, Höhen, Baukörper, Geschosszahl und Flächen als Varianten führen. Annahmen offenlegen. | Drei Varianten auf demselben Gelände vergleichen. Nur die gewählte Variante erzeugt Geschosse. Kontrollpunkte und Flächen bleiben reproduzierbar. |
| GEO-02 | Freie Geometrie und Blender | Erledigt | P2 | M | IFC-03 | Austausch einer Freiform als Referenz über ein dokumentiertes Format erproben. Transformationsmatrix, Quelle, Einheit und Version erhalten. Geschlossene Körper gesondert kennzeichnen. | Ein asymmetrisches Dach in Blender bearbeiten und wieder laden. Drei Eckpunkte, Orientierung und Höhen stimmen. Ein offenes Netz erzeugt keine erfundene Volumenmenge. |
| LAND-04 | Baufenster und Grundstücksauflagen | In Prüfung | P0 | L | LAND-03, EUR-08 | Baulinien, Grenzabstände, Abstandsflächen, Höhenbegrenzungen, Wegerechte, Schutzstreifen und Ausnutzung aus belegten Projektvorgaben prüfen. Unsichere Auflagen offen lassen. | Zwei Hauslagen gegen ein synthetisches Regelprofil prüfen. Einen Grenzkonflikt im Schnitt zeigen und eine unbelegte Ausnahme von der Freigabe ausschließen. Stand und Tests im [Bericht](Test/LAND-04/Baufenster.md). Echte örtliche Vorgaben und Fachabnahme offen. |
| LAND-05 | Gebäude und Freiflächen am Hang | In Prüfung | P0 | L | LAND-02, BIM-09 | Bestands- und Planungshöhen für Hauseingang, Keller, Lichtschächte, Terrasse, Hof und Straße koppeln. Höhenpunkte, Gefälle und Übergänge manuell oder per Agent in Varianten verändern. | Bei 30 cm höherem Eingang zwei Varianten vergleichen. Differenzflächen und geänderte Anschlüsse zeigen. Bestand und gesperrte Punkte bleiben erhalten. Stand und Tests im [Bericht](Test/LAND-05/Hangvarianten.md). Entwässerung, Standsicherheit und Fachabnahme offen. |
| LAND-06 | Baugrund und Grundwasser | In Prüfung | P0 | L | LAND-02 | Bohrprofile, Schichten, Fels, Grundwasserstände und Belastungsflächen mit Gutachten, Messdatum und Unsicherheiten räumlich zuordnen. Abgeleitete Bereiche getrennt darstellen. | Zwei Bohrungen mit abweichenden Schichten im Schnitt prüfen. Außerhalb des untersuchten Bereichs keine gesicherten Bodenwerte ausgeben. Stand und Tests im [Bericht](Test/LAND-06/Baugrund.md). Bohrdaten einlesen, Grundwasserfläche und Vergleich mit einem echten Gutachten offen. |
| LAND-07 | Baugrube und Erdmassen | In Prüfung | P0 | L | LAND-05, LAND-06 | Aushub, Arbeitsräume, Böschungen, Verbau, Stützwände und Hinterfüllung in Bauphasen modellieren. Oberboden, Fels, Wiedereinbau, Abfuhr und Zufuhr getrennt bilanzieren. | Baugruben von Keller und Anbau überschneiden sich. Volumen je Phase und Material unabhängig nachrechnen. Fehlende Bodenwerte und ungeprüfte Standsicherheit sichtbar lassen. Stand und Tests im [Bericht](Test/LAND-07/Baugrube.md). Bemessung des Verbaus, unterschiedliche Böschungen, Rampen und Fachabnahme offen. |
| LAND-08 | Erschließung und Verkehrsflächen | In Prüfung | P0 | L | LAND-05 | Zufahrt, Stellplätze, Wege, Rampen, Treppen und Bordsteine mit Längs- und Quergefälle entwerfen. Schleppkurven, Bewegungsflächen und stufenlose Wege prüfen. | Vom Straßenrand zur Garage und zum Hauseingang durchgängig Höhen und Engstellen prüfen. Eine geänderte Schwelle aktualisiert das Längsprofil. Stand und Tests im [Bericht](Test/LAND-08/Erschliessung.md). Rangieren, Bodenfreiheit, Sichtdreiecke und Fachabnahme offen. |
| LAND-09 | Garten und Außenanlagen | In Prüfung | P1 | L | LAND-05 | Belagsaufbauten, Mauern, Zäune, Tore, Terrassen, Pflanzflächen, Bäume, Wurzelbereiche, Beleuchtung und Ausstattung mit Bestand und Planung führen. Versiegelung und Pflegeflächen auswerten. | Terrasse verschieben. Konflikt mit Baum zeigen und Flächen, Schichtmengen sowie Pflanzliste ohne Doppelzählung fortschreiben. Stand und Tests im [Bericht](Test/LAND-09/Freianlagen.md). Aushub unter Belägen, Anschluss der Leuchten und Fachabnahme offen. |
| LAND-13 | Umgebung im Lageplan und in 3D | In Prüfung | P1 | L | LAND-03 | Luftbilder lagerichtig im Lageplan anzeigen. Einzelne Bäume aus OSM-Auszügen einlesen. Nachbargebäude, Bäume, Straßen und Gewässer im 3D-Modell zeigen, mit Quelle und Stand der jeweiligen Ebene. Fehlende Höhen bleiben als Annahme erkennbar. | Ein Luftbild an zwei unabhängigen Punkten prüfen. Ein Nachbargebäude mit belegter Höhe und ein Baum ohne Höhenangabe erscheinen im Lageplan und in 3D an derselben Stelle. Ausgeblendete Ebenen fehlen in beiden Ansichten. Stand und Tests im [Bericht](Test/LAND-13/Umgebung.md). Echte Luftbilder, fehlende Baumhöhen und Fachabnahme offen. |
| LAND-14 | Abstandsflächen mit Dach und Untergeschossen | In Prüfung | P0 | L | LAND-04 | Dachanteil, Giebel und Eckbögen der Abstandsflächen aus dem Gebäudemodell ableiten. Untergeschosse gegen Grenzen, Schutzstreifen und Ausnutzung prüfen. Alle Ansätze stammen aus dem gewählten Regelprofil, ohne Beleg bleibt die Auflage offen. | Haus mit Satteldach und Keller gegen ein synthetisches Regelprofil prüfen. Traufseite, Giebelseite und eine Gebäudeecke unabhängig nachrechnen. Ein Keller über der Grenze fällt auf, obwohl das Erdgeschoss den Abstand einhält. Stand und Tests im [Bericht](Test/LAND-14/Abstandsflaechen.md). Tonnen-, Shed- und Pultdach, Krüppelwalm, Balkone, Vorbauten und mehrere Häuser sowie Fachabnahme offen. |
| LAND-15 | Flurstücke als DXF und GML austauschen | In Prüfung | P1 | M | LAND-03 | Flurstücke, Entwürfe und Umgebungsebenen als DXF und GML ausgeben. Bezugssystem, Einheit, Kennung, Quelle und Stand mitführen. Den Umfang je Format dokumentieren und nicht übertragbare Angaben vor dem Schreiben nennen. Lageplan und Absteckung bleiben bei LAND-12. | Zwei Flurstücke mit Innenring und einem Teilungsentwurf je Format schreiben und zurücklesen. Grenzpunkte und Flächen unabhängig prüfen. Ein Entwurf wird beim Einlesen nicht zum amtlichen Bestand. Stand und Tests im [Bericht](Test/LAND-15/Austauschformate.md). Gegenprobe in CAD- und GIS-Programmen offen. |
| IFC-08 | IFC2x3 als Referenz | In Prüfung | P0 | L | IFC-02 | Einheiten, Platzierungen, Hierarchien, gebundene Öffnungen und nicht unterstützte Formen beim Lesen getrennt auflisten. | Ein Gebäude mit Fuß als Längeneinheit und verschachtelten Lagen mit unabhängiger Geometriemessung vergleichen. |
| IFC-09 | IFC4 und IFC4.3 | In Prüfung | P0 | L | IFC-08, KER-08 | Eigene Lese- und Schreibabdeckung je Schema dokumentieren. Georeferenz, Typbezüge und GlobalIds erhalten. | Modelle mit Außenwand, Fenster, Geschoss, Fundament und Technik jeweils exportieren. Drittes Prüfwerkzeug bestätigt Zuordnung und Maße. Stand und Tests im [Bericht](Test/IFC-09/Schemata.md). Die Bestätigung durch ein drittes Prüfwerkzeug ist offen. |
| IFC-10 | Bearbeitbare Fachbauteile | In Prüfung | P0 | L | IFC-09, KER-05 | Schichten, Tragwerksprofile und Anlagen in native Bauteile überführen. Nicht unterstützte Attribute als extern markieren. | Rohr, Stütze und geschichtete Wand ändern, erneut austauschen und Informationsverlust je Eigenschaft ausweisen. Stand und Tests im [Bericht](Test/IFC-10/Fachbauteile.md). Offene Bauteile in Grundriss und 3D sowie Gegenprobe in einem fremden Programm offen. |
| IFC-11 | BCF 2.1 und 3.0 | In Prüfung | P1 | L | IFC-06 | Aufgabe, Modellbezug, Blickpunkt und Kommentar mit getrennten Schemaversionen speichern. | Zwei BCF-Pakete extern öffnen, Status ändern und ohne verlorene Elementbezüge wieder einlesen. Stand und Tests im [Bericht](Test/IFC-11/BCF.md). Das Öffnen in einem fremden Programm ist offen. |
| IFC-12 | IDS-Prüfung | In Prüfung | P0 | L | IFC-07 | Anforderungen auf relevante Klassen, Mengen, Einheiten und Eigenschaften begrenzen. Nicht prüfbare Regeln ausweisen. | Sollwert, fehlende Eigenschaft und nicht unterstützte Bedingung eindeutig unterscheiden. Stand und Tests im [Bericht](Test/IFC-12/IDS.md). Der Praxistest ist offen. |
| IFC-13 | Fachformate und DWG-Grenze | In Prüfung | P1 | L | IFC-09 | PDF, SVG, DXF, CSV, XLSX, OBJ und glTF auf den Ausgabeumfang abbilden. DWG nur mit geklärter lizenzierter Schnittstelle anbieten. | Maße, Achsen, Schrift und Struktur in unabhängigen Lesern prüfen. DWG bleibt bei fehlender Lizenz ausdrücklich gesperrt. Stand und Tests im [Bericht](Test/IFC-13/Fachformate.md). Gegenprobe in fremden Programmen offen. DWG bleibt gesperrt. |
| IFC-14 | Unabhängige Fremdprüfung | Geplant | P0 | L | IFC-10, IFC-11, IFC-12 | Revit, Allplan und mindestens eine weitere Anwendung mit Version, Importprofil und Abweichungsprotokoll erfassen. | Jedes Büro prüft Erststand und Änderung. Für jedes fehlende oder doppelte Objekt gibt es eine nachvollziehbare Entscheidung. |
| KOD-02 | Getrennte Fachmodelle | In Prüfung | P0 | L | KER-07 | Architektur, Tragwerk, Elektro und Gebäudetechnik mit je eigenem Revisionskopf und eigenem Schreibrecht führen. | Zweiter Schreibzugriff wird abgewiesen. Andere Gewerke sehen bis zur Veröffentlichung den letzten freigegebenen Stand. Stand und Tests im [Bericht](Test/KOD-02/Fachmodelle.md). Ältere Programmstände lesen Projekte mit eingerichteten Fachmodellen nicht. Praxistest offen. |
| KOD-03 | Referenzstände und Ausrichtung | In Prüfung | P0 | L | KOD-02, KER-08 | Freigegebene Revision, Lagebezug und lokalen Quellfingerabdruck je eigenem Fachmodell festhalten. Fremde Modelle richtet COORDINATE aus. | Zwei unterschiedliche Nullpunkte und ein verschobener Kontrollpunkt werden sichtbar blockiert, bis ein Mensch den neuen Bezug bestätigt. Stand und Tests im [Bericht](Test/KOD-03/Referenzstaende.md). Der Praxistest ist offen. |
| KOD-04 | Änderungen in mehreren Modellen | In Prüfung | P0 | L | KOD-03 | Geometrie-, Typ- und Eigenschaftsänderungen unabhängig vom Anzeigezustand sichtbar machen. | Verschiebung, Löschung und gleichnamiger Ersatz ergeben unterschiedliche Befunde. Stand und Tests im [Bericht](Test/KOD-04/Modellvergleich.md). Praxistest mit Fachmodellen offen. |
| KOD-05 | Kollisionen und Wartungsräume | In Prüfung | P0 | L | KOD-04, KOD-01 | Harte Überschneidung, Wartungsbereich und Mindestabstand getrennt prüfen. | Ein Kanal durch eine Wand ist ein anderer Befund als fehlender Zugang zum Filter. Geprüfte Ausnahme trägt einen Beleg. Stand und Tests im [Bericht](Test/KOD-05/Kollisionen.md). Rechenzeit an großen Leitungsnetzen und Praxistest offen. |
| KOD-06 | Durchbrüche und Änderungsanfrage | In Prüfung | P0 | L | KOD-05 | Durchbruch als Eigentümeraufgabe mit konkreter Lage, Größe und fachlicher Zustimmung führen. | Technik fordert an, Tragwerk korrigiert, Architektur übernimmt. Ein inzwischen geänderter Träger löst neue Prüfung aus. Stand und Tests im [Bericht](Test/KOD-06/Durchbrueche.md). Runde Kernbohrungen, Öffnungen im IFC und Praxistest offen. |
| KOD-07 | Freigegebene Referenzpakete | In Prüfung | P0 | L | KOD-06 | Ein ReleaseSet verknüpft unveränderliche Standkennungen, Prüfer, Hashes und Blattstände. | Gemischte Revisionen und eine fehlende Datei verhindern die Ausgabe. Ein gültiger Stand öffnet sich auf einem zweiten Gerät. Umgesetzt, Stand im [Bericht](Test/KOD-07/Bericht.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| KI-13 | Koordination und Änderungsfolgen | Geplant | P1 | L | KOD-05, KER-07, KI-16 | Lösungsvorschläge zu Konflikten samt betroffenen Elementen, Bezug und Folgekosten für den zuständigen Bearbeiter erzeugen. | Alternative Trasse prüfen, einzelne Schritte ablehnen und auf veralteter Ausgangslage keine Freigabe erteilen. |

### 0.11 · Elektro, Lüftung und Gebäudetechnik

Gemeinsame Probe. Ein Geschoss wird umgebaut. Räume und abgehängte Decken ändern sich. Fachplaner erkennen betroffene Trassen, prüfen einen alternativen Verlauf und erstellen abgestimmte Mengen und Durchbrüche.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TGA-01 | Gemeinsame 3D-Netzstruktur | Erledigt | P0 | L | KER-01, ELT-01, LUE-01 | Anschlüsse, Knoten, Abzweige, Formteile, Steigzonen, Querschnitte und Höhenbezüge als eigene Objekte mit Fachzuordnung führen. Die heutigen 2D-Punkte erhalten eine explizite Migration. | Eine Leitung über zwei Geschosse mit zwei Abzweigen und einem offenen Ende zeichnen. Länge enthält alle Steigstrecken. Offene Enden und doppelte Verbindungen werden markiert. |
| ELT-02 | Elektroverteilung und Verbraucher | Erledigt | P0 | M | TGA-01, BIM-03 | Verteiler, Schalter, Steckdosen, Leuchten und Verbraucher mit Montagehöhe, Raum und Zuordnung führen. Anschlussleistung und projektierte Gleichzeitigkeit getrennt ausweisen. | Eine Leuchte wechselt Kreis und Raum. Listen, Lastsummen und Trasse aktualisieren sich. Fehlende Last ist sichtbar und zählt nicht als gemessene Null. |
| ELT-03 | Stromlaufplan und Verzeichnis | Erledigt | P1 | L | ELT-02 | Einlinienschema und Stromkreisverzeichnis aus dem Netz ableiten. Änderungen an Bezeichnungen in beiden Ansichten abgleichen. Auswahl und Dimensionierung durch die Fachplanung getrennt halten. | Jeder Verbraucher lässt sich aus dem Schema zurück im Grundriss auswählen. Verwaiste Verbindungen verhindern eine ungekennzeichnete Ausgabe. |
| LUE-02 | Zu- und Abluftnetze | Erledigt | P0 | L | TGA-01, BIM-03 | Luftarten, Geräte, Kanäle und Raumzuordnungen führen. Volumenstrom je Teilstrang und Raum bilanzieren. Projektvorgaben und modellierte Werte nebeneinanderstellen. | Ein Raum mit zwei Auslässen und einem Überströmweg dient als Handvergleich. Geänderte Volumenströme erscheinen in allen betroffenen Strängen. Fehlende Anschlüsse bleiben offen. |
| HLS-01 | Heizung, Kühlung und Sanitär | Erledigt | P1 | L | TGA-01 | Vor- und Rücklauf, Entnahmestellen und Abwasser getrennt modellieren. Höhen, Gefälle und Strangzugehörigkeit parametrisch speichern. Mit einem Bad und einem Heizkreis beginnen. | Eine versetzte Entnahmestelle ändert nur den betroffenen Strang. Falsche Flussrichtung, fehlender Rücklauf und Gegensteigung werden sichtbar. |
| KOD-01 | Kollisionen und Durchbruchsplanung | Erledigt | P0 | L | TGA-01, IFC-03, BIM-05 | Trassen und Bauteile mit getrennten Platzreserven vergleichen. Agent bereitet alternative Wege oder eine Durchbruchsanfrage vor. Das Tragwerk bleibt bis zur fachlichen Entscheidung unverändert. | Drei echte Konflikte und zwei reine Nähefälle unterscheiden. Jeder Vorschlag zeigt betroffene Bauteile, Lage, Abmessungen und Mehrlänge. Ablehnen lässt das Modell unverändert. |
| TGA-02 | Fachmodell und Leistungsverzeichnis | Erledigt | P1 | M | ELT-02, LUE-02, IFC-05 | Systemzugehörigkeit, Anschlüsse und Teilstrecken in die gewerkeweise Ausgabe übernehmen. Geräte, Kabelwege, Kanäle und Formteile mit prüfbarer Mengenherkunft ausgeben. | Zwei unabhängige Mengenabzüge stimmen nach definierter Rundung überein. Jede Zeile führt zurück zum Objekt. Plan und IFC enthalten denselben freigegebenen Stand. |
| KI-04 | Trassenvorschläge im Modell | Erledigt | P1 | M | KOD-01, KI-02 | Agent erhält Start, Ziel, freigegebene Zonen, Hindernisse und Priorität. Er berechnet zwei zulässige Wege mit Länge, Bögen und Restkonflikten. Dieselben Punkte lassen sich ziehen. | Einen Weg manuell ändern, den anderen verwerfen. Ein bereits verschobenes Hindernis löst eine Neuberechnung aus. Bei fehlendem Weg bleibt die Verbindung offen. |
| RECH-01 | Einheitlicher Rechenstand | In Prüfung | P0 | L | KER-06 | AnalysisModel aus Fachmodell, Quelle, Einheiten, Material, Methode, Randbedingungen und Regelversion bilden. Zwischenwerte, Warnungen und Freigabe mitführen. | Ein Eingabewert ändert sich. Nur die abhängigen Ergebnisse werden sofort ungültig. Historische Ergebnisse sind weiter reproduzierbar. |
| KI-11 | Tragwerksagent | Geplant | P1 | L | STR-01, KER-07, KI-16 | Tragende Elemente und Lücken im Lastabtrag als Vorschlag in ein Rechenmodell übertragen. Annahmen vor Berechnung zeigen. | Wand zwischen Küche und Wohnen zum Rückbau vorschlagen. Unbekannte Auflager und ungeprüfte Lasten stoppen die Fachfreigabe. |
| KI-12 | Technikagent | Geplant | P1 | L | KOD-05, RECH-01, KI-16 | Verbraucher, Verteiler, Geräte und Trassen unter Berücksichtigung der Wartungsflächen als überprüfbare Variante vorschlagen. | Bei einem Wandumbau den betroffenen Stromkreis anpassen, Rohrweg manuell korrigieren und die Folgen mit dem Rechenkern prüfen. |
| STR-01 | Tragangaben für STRUCT | In Prüfung | P0 | L | RECH-01, KER-06 | Je Wand, Decke, Stütze, Träger und Dach belegen, ob das Bauteil trägt. Quelle und Stand gehören dazu. Tragwerk, Lastpfade und Bemessung erkennt und rechnet STRUCT. | Unter Baustelle, Fachmodule sind alle ungeklärten Bauteile mit Sprung zum Bauteil genannt. Eine Angabe ohne Quelle wird abgelehnt. Stand und Tests im [Bericht](Test/STR-01/Tragangaben.md). STRUCT liest die Angaben noch nicht. |
| STR-10 | Tragwerkskern aus STRUCT | In Prüfung | P0 | L | STR-01 | Den Rechenkern aus KIONOV.struct als eigene Bibliothek aufrufen. Annahmen vor der Rechnung bestätigen, Werte am Bauteil zeigen, nach jeder Änderung als veraltet kennzeichnen. | Am Referenzhaus stimmen Netz, Verschiebungen, Auflagerkräfte und Schnittgrößen mit dem unveränderten STRUCT überein. Stand, Tests und Grenzen im [Bericht](Test/STR-10/Tragwerkskern.md). Die fachliche Gegenprobe ist offen. |
| STR-11 | Modell an das Tragwerk übergeben | In Prüfung | P0 | L | STR-10 | Stützen, Träger, Dächer, mehrschichtige Decken, Baukörper und Zwischenebenen aus dem offenen PLAN-Modell in das Tragwerk übernehmen. Was fehlt, wird genannt. | Jede Bauteilart hat einen Test mit Lage, Maß und Kennung. Kein tragendes Bauteil entfällt ohne Hinweis. Stand, Tests und Grenzen im [Bericht](Test/STR-11/Modelluebergabe.md). |
| STR-12 | Arbeitsbereich Tragwerk | In Prüfung | P0 | L | STR-10 | Die Oberfläche aus STRUCT als Arbeitsbereich in PLAN öffnen. Eine Kopfzeile, eine Auswahl, ein Projekt. | Vom Bauteil im Grundriss zum Nachweis und zurück ohne zweites Programm. Bedientest und Fensterprobe in vier Breiten. Stand, Tests und Grenzen im [Bericht](Test/STR-12/Arbeitsbereich.md). |
| STR-13 | Tragwerksstand im Projekt | In Prüfung | P0 | L | STR-10 | Eingaben und Nachweise im PLAN-Projekt speichern. Eigener Stand, eigene Freigabe, vorhandene Entwürfe aus STRUCT einlesen. | Nach einer Änderung am Modell gelten betroffene Nachweise als veraltet. Speichern, Öffnen und Rücknahme sind geprüft. Stand und Tests im [Bericht](Test/STR-13/Tragwerksstand.md). |
| STR-14 | Ein Rechenkern und Vergleich mit STRUCT | In Prüfung | P0 | L | STR-10 | Den Probelauf auf die vollständige Bibliothek umstellen und den Auszug entfernen. Alle Fächer mit dem unveränderten STRUCT vergleichen. | Gleiche Eingabe, gleiches Ergebnis für Referenzhaus, Testbau P27 und ein zweites Gebäude in DE und AT. Stand, Tests und Grenzen im [Bericht](Test/STR-14/Vergleich.md). |
| STR-15 | Bewehrung aus REBAR | In Prüfung | P0 | L | STR-10 | Bewehrung vollständig übernehmen und mit dem öffentlichen Stand von REBAR abgleichen. Modell und Kennungen kommen aus PLAN. | Fehlende Funktionen sind übernommen oder benannt. Die vorhandenen Prüffälle bestehen. Stand, Tests und Grenzen im [Bericht](Test/STR-15/Bewehrung.md). |
| STR-16 | Holzwerk aus TIMBER | In Prüfung | P0 | L | STR-10 | Holzbau und Werkplanung vollständig übernehmen und mit dem öffentlichen Stand von TIMBER abgleichen. | Fehlende Funktionen sind übernommen oder benannt. Die vorhandenen Prüffälle bestehen. Stand, Tests und Grenzen im [Bericht](Test/STR-16/Holzwerk.md). |
| STR-17 | Agent bereitet Tragwerksangaben vor | In Prüfung | P0 | L | STR-10, KI-10 | Der KI-Agent schlägt Eingaben für das Tragwerk vor. Gerechnet wird nur mit festen Verfahren, freigegeben nur durch eine Person. | Vorschlag mit Vorschau, Annahme und Rücknahme. Kein Rechenwert stammt aus dem Sprachmodell. Stand, Tests und Grenzen im [Bericht](Test/STR-17/Agent.md). |
| STR-18 | Bemessungslauf über alle Bauteile | In Prüfung | P0 | L | STR-11, STR-13, STR-14 | Aus Modell und Lasten für jedes tragende Bauteil Abmessung, Bewehrung oder Profil suchen und mit den vorhandenen Nachweisen prüfen. Fehlende Angaben bleiben offen. | Ein Haus vom Modell bis zur Bemessungsübersicht durchrechnen. Jeder Vorschlag nennt Nachweis, Ausnutzung und Quelle. Erst nach der Annahme ändert sich das Modell. Stand und Tests im [Bericht](Test/STR-18/Bemessungslauf.md). |
| STR-02 | Stabmodell und Lager | In Prüfung | P0 | L | STR-10 | Tragwerk im Rust-Kern. Stabmodell und Lager mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Einfeldträger mit bekanntem Verlauf sowie kinematische Kette vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Umgesetzt, Stand im [Bericht](Test/STR-02/Stabmodell.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| STR-03 | Flächenmodell und Vernetzung | Geplant | P0 | L | STR-02 | Tragwerk im Rust-Kern. Flächenmodell und Vernetzung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Plattenfeld mit verfeinertem Netz gegen eine Referenz prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| STR-04 | Lastfälle und Kombinationen | In Prüfung | P0 | L | STR-03 | Tragwerk im Rust-Kern. Lastfälle und Kombinationen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Ausschließende Lastfälle und nationale Parameter in zwei Varianten nachvollziehen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand, Tests und Grenzen im [Bericht](Test/STR-04/Lasten.md). Die unabhängige fachliche Gegenprobe ist offen. |
| STR-05 | Verformung und Reaktionen | In Prüfung | P0 | L | STR-04 | Tragwerk im Rust-Kern. Verformung und Reaktionen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Verschiebung und Reaktionssummen des Rahmenmodells kontrollieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Umgesetzt, Stand im [Bericht](Test/STR-05/Verformung.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| STR-06 | Stabilität | Geplant | P0 | L | STR-05 | Tragwerk im Rust-Kern. Stabilität mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Imperfektion variieren und kritischen Lastfaktor mit einem Referenzfall vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| STR-07 | Materialbemessung | In Prüfung | P0 | L | STR-06 | Tragwerk im Rust-Kern. Materialbemessung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Getrennte Prüffälle für Mauerwerk, Stahl, Stahlbeton, Holz und Mischbau nachrechnen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests für [Beton](Test/STR-07/Beton.md), [Holz](Test/STR-07/Holz.md) sowie [Stahl und Mauerwerk](Test/STR-07/Stahl-und-Mauerwerk.md). Mischbau nur als Verbundträger. |
| STR-08 | Anschluss und Gründung | In Prüfung | P0 | L | STR-07 | Tragwerk im Rust-Kern. Anschluss und Gründung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nachgiebige Lagerung und Kraftübergabe auf unabhängige Detailrechnung zurückführen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/STR-08/Gruendung.md). |
| STR-09 | Umbauzustände | In Prüfung | P0 | L | STR-08 | Tragwerk im Rust-Kern. Umbauzustände mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Lastpfad vor, während und nach Rückbau einzeln prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/STR-09/Umbauzustaende.md). Reihenfolge mehrerer Abbrüche, Stürze über neuen Öffnungen und fachliche Gegenprobe offen. |
| ELT-04 | Verbraucher und Verteilung | In Prüfung | P0 | L | RECH-01, ELT-03 | Elektro im Rust-Kern. Verbraucher und Verteilung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Gleichzeitigkeitsannahmen und phasenbezogene Summen am Wohnhaus prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/ELT-04/Verteilung.md). Die unabhängige fachliche Gegenprobe ist offen. |
| ELT-05 | Leitung und Verlegeweg | In Prüfung | P0 | L | ELT-04 | Elektro im Rust-Kern. Leitung und Verlegeweg mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Länge einschließlich Steigstrecke aus dem Modell gegen eine Handliste halten. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/ELT-05/Verlegeweg.md). Die unabhängige fachliche Gegenprobe ist offen. |
| ELT-06 | Querschnitt und Spannungsfall | In Prüfung | P0 | L | ELT-05 | Elektro im Rust-Kern. Querschnitt und Spannungsfall mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Lange Stichleitung und Laständerung mit unabhängiger Rechnung vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| ELT-07 | Kurzschluss | In Prüfung | P0 | L | ELT-06 | Elektro im Rust-Kern. Kurzschluss mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Fehler am Anfang und Ende desselben Stromkreises gesondert untersuchen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| ELT-08 | Schutzkonzept | In Prüfung | P0 | L | ELT-07 | Elektro im Rust-Kern. Schutzkonzept mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Fehlende Gerätedaten und nicht belegte Abschaltung verhindern die Fachfreigabe. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| ELT-09 | Stromlaufplan | In Prüfung | P0 | L | ELT-08 | Elektro im Rust-Kern. Stromlaufplan mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nach Verteilerwechsel stimmen Schema, Kennzeichen und Klemmenliste. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/ELT-09/Stromlaufplan.md). Die unabhängige fachliche Gegenprobe ist offen. |
| HEI-01 | Raumweise Heizlast | In Prüfung | P0 | L | RECH-01, HLS-01 | Heizung im Rust-Kern. Raumweise Heizlast mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Wärmeströme durch Hülle und Luftwechsel eines Prüfraums getrennt bilanzieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| HEI-02 | Heizflächen | In Prüfung | P0 | L | HEI-01 | Heizung im Rust-Kern. Heizflächen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Zwei Temperaturniveaus am selben Raum auf Leistungsdeckung prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/HEI-02/Heizflaechen.md). Lage im Plan und fachliche Gegenprobe offen. |
| HEI-03 | Fußbodenheizung | In Prüfung | P0 | L | HEI-02 | Heizung im Rust-Kern. Fußbodenheizung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Belegte Bereiche und Kreisaufteilung mit Abzug fester Einbauten kontrollieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/HEI-03/Fussbodenheizung.md). Biegeradius, IFC, Kosten und fachliche Gegenprobe offen. |
| HEI-04 | Wärmeerzeugung | Geplant | P0 | L | HEI-03 | Heizung im Rust-Kern. Wärmeerzeugung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Überlagerte Bedarfskurven und begrenzte Leistung im Zeitverlauf prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| HEI-05 | Rohrnetz | Geplant | P0 | L | HEI-04 | Heizung im Rust-Kern. Rohrnetz mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Gemeinsame Teilstrecken und Druckverlust des ungünstigsten Wegs vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| HEI-06 | Hydraulischer Abgleich | Geplant | P0 | L | HEI-05 | Heizung im Rust-Kern. Hydraulischer Abgleich mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Parallele Zweige mit unterschiedlichen Widerständen und Mengenbilanz prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| KUE-01 | Thermische Zonen | In Prüfung | P0 | L | RECH-01, HLS-01 | Kühlung im Rust-Kern. Thermische Zonen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Zwei Räume mit gemeinsamem Übergang ohne doppelte interne Last bilanzieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/KUE-01/Zonen-fuer-die-Kuehlung.md). Kühllast im gemeinsamen Energiekern und fachliche Gegenprobe offen. |
| KUE-02 | Kühllast | Geplant | P0 | L | KUE-01 | Kühlung im Rust-Kern. Kühllast mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Zeitversetzte solare Gewinne und Belegung mit unabhängiger Tageskurve vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| KUE-03 | Kälteerzeugung | Geplant | P0 | L | KUE-02 | Kühlung im Rust-Kern. Kälteerzeugung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Spitzenlast und zeitgleiche Teillast zweier Zonen auseinanderhalten. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| KUE-04 | Übergabe und Netz | Geplant | P0 | L | KUE-03 | Kühlung im Rust-Kern. Übergabe und Netz mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Erzeugerleistung, Verluste und Übergabeleistung im selben Zeitschritt schließen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LUE-03 | Luftmengen | In Prüfung | P0 | L | RECH-01, LUE-02 | Lüftung im Rust-Kern. Luftmengen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Raumwerte nach Zu-, Ab- und Überströmung am Geschoss bilanzieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/LUE-03/Luftmengen.md). Die unabhängige fachliche Gegenprobe ist offen. |
| LUE-04 | Kanäle und Formteile | In Prüfung | P0 | L | LUE-03 | Lüftung im Rust-Kern. Kanäle und Formteile mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Freien Querschnitt und Einzelwiderstände für einen Strang erfassen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/LUE-04/Kanaele.md). Die unabhängige fachliche Gegenprobe ist offen. |
| LUE-05 | Druckverluste | In Prüfung | P0 | L | LUE-04 | Lüftung im Rust-Kern. Druckverluste mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Zwei parallele Pfade mit Handrechnung und Mengenbilanz kontrollieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LUE-06 | Geräteauswahl | In Prüfung | P0 | L | LUE-05 | Lüftung im Rust-Kern. Geräteauswahl mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Betriebs- und Grenzpunkt mit dokumentierter Kennlinie vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LUE-07 | Auslässe und Abgleich | In Prüfung | P0 | L | LUE-06 | Lüftung im Rust-Kern. Auslässe und Abgleich mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Änderung eines Auslasses wirkt auf angeschlossene Zweige. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LUE-08 | Schall im Luftnetz | In Prüfung | P0 | L | LUE-07 | Lüftung im Rust-Kern. Schall im Luftnetz mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Getrennte Schallwege mit Oktavbandreferenz in zwei Räumen prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/LUE-08/Schall.md). Abstrahlung der Kanalwand und fachliche Gegenprobe offen. |
| SAN-01 | Trinkwassernetz | In Prüfung | P0 | L | RECH-01, HLS-01 | Sanitär im Rust-Kern. Trinkwassernetz mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Verzweigte Versorgung und ungünstigste Entnahmestelle vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/SAN-01/Trinkwasser.md). Die unabhängige fachliche Gegenprobe ist offen. |
| SAN-02 | Warmwasser | In Prüfung | P0 | L | SAN-01 | Sanitär im Rust-Kern. Warmwasser mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Zeitgleiche Zapfung und Volumenbilanz prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| SAN-03 | Zirkulation | In Prüfung | P0 | L | SAN-02 | Sanitär im Rust-Kern. Zirkulation mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Verlustleistung und Temperatur am Rücklauf gegen eine Referenz halten. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| SAN-04 | Entwässerung | In Prüfung | P0 | L | SAN-03 | Sanitär im Rust-Kern. Entwässerung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Abfluss und Anschlussrichtung am Sammelstrang kontrollieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| SAN-05 | Gefälle und Sohlhöhen | In Prüfung | P0 | L | SAN-04 | Sanitär im Rust-Kern. Gefälle und Sohlhöhen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Fehlendes Gefälle und Kollision mit der Decke in einem Prüfschnitt erkennen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| SAN-06 | Strangschema | In Prüfung | P0 | L | SAN-05 | Sanitär im Rust-Kern. Strangschema mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Jede Entnahmestelle im Geschoss dem richtigen Strang zuordnen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/SAN-06/Strangschema.md). Die unabhängige fachliche Gegenprobe ist offen. |
| REG-01 | Dachentwässerung | In Prüfung | P0 | L | RECH-01, BIM-13 | Regenwasser im Rust-Kern. Dachentwässerung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Teilflächen und Abflüsse bis zum jeweiligen Fallrohr aufsummieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/REG-01/Dachentwaesserung.md). Die unabhängige fachliche Gegenprobe ist offen. |
| REG-02 | Rückhaltung | In Prüfung | P0 | L | REG-01 | Regenwasser im Rust-Kern. Rückhaltung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Eine Regenreihe mit begrenztem Ablauf über Speicher und Überlauf bilanzieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| REG-03 | Versickerung | In Prüfung | P0 | L | REG-02 | Regenwasser im Rust-Kern. Versickerung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Durchlässigkeit und fehlende Bodenkennwerte als getrennte Fälle prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| REG-04 | Grundstücksentwässerung | In Prüfung | P0 | L | REG-03 | Regenwasser im Rust-Kern. Grundstücksentwässerung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Geländesenke und kontrollierten Überlauf im Lageplan nachverfolgen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/REG-04/Grundstuecksentwaesserung.md). Tiefgarage und Hof, Lage der Balkonabläufe sowie unabhängige fachliche Gegenprobe offen. |
| LAND-10 | Leitungen und Hausanschlüsse | In Prüfung | P0 | L | LAND-05, KOD-02 | Bestandsleitungen, Schächte, Hausanschlüsse, Trassen und Schutzräume mit Sohlhöhen, Überdeckung, Betreiber und Lagegenauigkeit koordinieren. | Leitungsquerung mit Baugrube und Stützwand darstellen. Bei unbekannter Tiefe gezielte Ortung anfordern. Eine bestätigte Korrektur aktualisiert den Schnitt. Stand und Tests im [Bericht](Test/LAND-10/Leitungen.md). Hydraulische Bemessung, Formate der Netzbetreiber und Fachabnahme offen. |
| LAND-11 | Oberflächenwasser und Starkregen | In Prüfung | P0 | L | LAND-05, REG-04 | Einzugsgebiete, Fließwege, Senken und Überläufe aus dem geplanten Gelände ableiten. Beläge, Mulden, Rigolen, Rückhalt und Anschlüsse an das Regenwassermodell koppeln. | Zufahrt ändern und Fließweg zum Keller vor und nach der Änderung vergleichen. Volumenbilanz prüfen und fehlende Bemessungsdaten ausweisen. Stand und Tests im [Bericht](Test/LAND-11/Oberflaechenwasser.md). Wassertiefen, Versiegelung aus LAND-09, Anlagen in Schnitt und IFC sowie fachliche Gegenprobe offen. |

### 0.12 · Ausführungsunterlagen und Büroablauf

Gemeinsame Probe. Aus einem Modell entstehen zwei koordinierte Plansätze in deutscher und italienischer Sprache mit identischen Revisionsständen. Eine Änderung am Fenster führt bis zur betroffenen Detailansicht und zum Änderungsvermerk.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PLN-01 | Planbuch mit Ansichten und Verweisen | Erledigt | P0 | L | CAD-04, BIM-04 | Grundrisse, Schnitte, Ansichten und Details als verknüpfte Ausschnitte frei auf Blättern platzieren. Schriftfeld, Planindex, Stiftstärken und Maßstäbe je Ansicht pflegen. | Eine Wandänderung aktualisiert drei Blätter. Ein Detailverweis führt an die richtige Stelle. Bei Überlauf wird vor dem Schreiben gewarnt. |
| PLN-02 | Details im Maßstab 1 zu 5 und 1 zu 10 | Erledigt | P0 | L | PLN-01, KI-03 | Details mit Schraffuren, lokalen Ergänzungen, Bauteilbeschriftung, Maßketten, Dichtungsebenen und Herkunft der Ergänzungen führen. Manuelle Linien bei Neuberechnung erhalten. | Fünf Anschlüsse auf zwei Formaten kontrollieren. Nach Dickenänderung bleiben lokale Ergänzungen sichtbar oder sind als Konflikt markiert. |
| PLN-03 | Schrift, Sprache und Druck | In Prüfung | P0 | M | PLN-01 | Unicode-Schriften mit geeigneter Lizenz einbetten, fehlende Zeichen melden. UI, Fachbegriffe, Datum und Zahlendarstellung je Sprache getrennt pflegen. Zweisprachige Beschriftung anbieten. | Vier Sprachfassungen inklusive Akzenten und Sonderzeichen prüfen. Bei 100 Prozent Druck misst ein Balken für 2 m bei 1 zu 50 genau 40 mm. Drucker und Toleranz dokumentieren. |
| PLN-04 | Revisionen und Ausgabeprotokoll | Erledigt | P1 | M | PLN-01, IFC-04 | Freigegebenen Stand einfrieren. Änderungen gegenüber vorherigem Stand mit Wolken, Index und Liste betroffener Blätter darstellen. Dateiprüfsummen ins Manifest aufnehmen. | Eine verschobene Tür erzeugt einen nachvollziehbaren Eintrag. Alte Ausgabe bleibt bitgleich erhalten. Fehlende Dateien fallen bei der Paketkontrolle auf. |
| MEN-01 | Materialmengen und Kostenansätze | Erledigt | P1 | M | BIM-04, BIM-07 | Wandstöße, Schichtvolumen, Öffnungsregeln und Rückbau getrennt berechnen. Preise mit Quelle, Währung und Datum je Position hinterlegen. Fehlende Preise als Lücke zeigen. | Ein Eckraum mit zwei Fenstern lässt sich von Hand nachrechnen. Jede Mengendifferenz hat eine Bauteilreferenz. Geometriewert und vereinbarter Abrechnungswert bleiben getrennt. |
| KOS-01 | Südtiroler Richtpreisverzeichnis | In Prüfung | P0 | L | MEN-01 | Amtliche Ausgabe vollständig, offline und zweisprachig einlesen. Quelle, Lizenz, Jahrgang, Zuschläge und fehlende Preise mitführen. | Anzahl und Preise gegen eine zweite amtliche Datei prüfen. Eine neue Ausgabe laden, ohne bestehende Zuordnungen zu verlieren. Stand und Tests im [Bericht](Test/KOS-01/Richtpreise.md). Mit den amtlichen Dateien der Ausgabe 2026 geprüft. Praxistest offen. |
| KOS-02 | Baukosten beim Zeichnen | In Prüfung | P0 | L | KOS-01, MEN-01 | Mengen aller Bauteile mit dauerhafter Kennung den Preispositionen zuordnen und den Gebäudepreis laufend bilden. Offene Preise nie als null rechnen. | Raum 5,00 × 4,00 m mit zwei Fenstern von Hand nachrechnen. Nach einer Fensteränderung die Differenz auf Fenster und Wand aufteilen. Stand und Tests im [Bericht](Test/KOS-02/Bericht.md). Preise für Erdarbeiten, Haustechnik, Keller und Schornsteine, Gliederung nach Norm und Praxistest offen. |
| KOS-03 | Keller, Außenanlagen und Erdarbeiten in den Baukosten | In Prüfung | P0 | L | KOS-02, BIM-37, LAND-07, LAND-09, LAND-10 | Mengen aus Keller, Schornstein, Baugrube, Freianlagen und Außenleitungen in die Baukosten aufnehmen. Preispositionen vorschlagen, wo Baustoff und Maß passen. | Keller mit Lichtschacht, Baugrube und Terrasse von Hand nachrechnen. Kein Bauteil zählt doppelt, fehlende Preise bleiben offen. Stand und Tests im [Bericht](Test/KOS-03/Bericht.md). Preise für Hallen, Glastrennwände und Türen mit 30 Minuten Feuerschutz, Aushub ohne gezeichnete Baugrube und Praxistest offen. |
| KOS-04 | Preise ohne Zutun | In Prüfung | P0 | M | KOS-01, KOS-02, KOS-03 | Amtliche Dateien neben dem Programm beim ersten Start einlesen, fehlende Preise aus der Vorausgabe mit amtlichem Zuschlag bilden und Vorschläge mit gekennzeichneten Annahmen ergänzen. | Ein neuer Rechner zeigt beim Zeichnen ohne Handgriff Baukosten. Jeder angenommene Wert steht am Preis und lässt sich überschreiben. Stand und Tests im [Bericht](Test/KOS-04/Bericht.md). Ausgabe 2025/1, Haustechnik, fachliche Prüfung der Annahmen und Praxistest offen. |
| KOS-05 | KI-Agent füllt Preislücken | In Prüfung | P0 | M | KOS-04 | Für Bauteile ohne amtlichen Preis eine vergleichbare Position mit Preis wählen, sonst einen Preis schätzen. Auswahl nur aus Positionen, die das Programm anbietet. Unbestätigte und geschätzte Beträge getrennt zeigen. | Eine erfundene Position kommt nicht in die Summe. Alle Ergebnisse lassen sich in einem Schritt übernehmen und zurücknehmen. Stand und Tests im [Bericht](Test/KOS-05/Bericht.md). Güte mit echten Antworten, fachliche Prüfung und Praxistest offen. |
| LIVE-01 | Rechendienst und Kennzahlenleiste | In Prüfung | P0 | L | KER-06, RECH-01 | Fachrechnungen im Hintergrund auf einer Kopie des Projekts ausführen, veraltete Läufe abbrechen und die wichtigsten Werte ständig anzeigen. | Zeichnen, Rücknahme und Projektwechsel führen immer zum richtigen Stand. Ein langsames Fach hält die Oberfläche nicht auf. Stand und Tests im [Bericht](Test/LIVE-01/Rechendienst.md). Zeiten an großen Projekten und Praxistest offen. |
| LIVE-02 | Statik beim Zeichnen | In Prüfung | P0 | L | LIVE-01, STR-18 | Lastabtrag und Spannweiten sofort erkennen, danach mit gekennzeichneten Startannahmen überschlägig rechnen. Ein Überschlag ist kein Nachweis. | Decke über 7,20 m von Hand nachrechnen, eine Mittelwand einziehen und wieder entfernen. Die Rückmeldung folgt jeweils. Stand und Tests im [Bericht](Test/LIVE-02/Tragwerk.md). Stützen, Träger, Gründung, Dach, Wind und Erdbeben sowie Fachabnahme offen. |
| LIVE-03 | Energie, Heizlast und Lüftung beim Zeichnen | In Prüfung | P0 | L | LIVE-01, HEI-01 | Wärmeverluste, Heizlast und Luftmengen berechnen, sobald Räume bestehen. Das schwächste Bauteil und die Wirkung einer Änderung benennen. | Zwei Räume von Hand nachrechnen. Größeres Fenster und stärkere Dämmung wirken getrennt mit richtigem Vorzeichen. Stand und Tests im [Bericht](Test/LIVE-03/Energie-und-Raumluft.md). Heizwärmebedarf, Überhitzung, Personenzahlen und Fachabnahme offen. |
| LIVE-04 | Entscheidungen verständlich vergleichen | In Prüfung | P0 | L | LIVE-01, BIM-17 | Wirkung jedes Schritts auf Kosten, Statik, Energie und Luft gemeinsam zeigen. Varianten vergleichen und Rat in einfacher Sprache geben. | Drei Fassadenvarianten vergleichen. Offene Preise bleiben sichtbar, die Übernahme lässt sich zurücknehmen. Stand und Tests im [Bericht](Test/LIVE-04/Entscheidungen.md). Weitere Vorschläge außer Fensterbreite und Dämmdicke und Praxistest offen. |
| LIVE-05 | Stützen, Träger, Holzdecken und Dach im Überschlag | In Prüfung | P0 | L | LIVE-02, STR-16, BIM-44 | Den Überschlag beim Zeichnen um Holzbalkendecken, Stützen, Träger, Durchstanzen und Sparren erweitern. Er nutzt die vorhandenen Kerne für Tragwerk und Holz. | Holzbalkendecke des Referenzumbaus, Stütze und Unterzug des Referenzbüros von Hand nachrechnen. Rückmeldung in weniger als 2 Sekunden. Stand und Tests im [Bericht](Test/LIVE-05/Stuetzen-Holz-Dach.md). Schwingungen, Wind, Pfetten, Biegung in Stützen und Fachabnahme offen. |
| LIVE-06 | Schnee und Wind am Standort im Überschlag | In Prüfung | P0 | L | LIVE-05, STR-04, LAND-12 | Lage, Höhe und Land des Grundstücks bestimmen die Lasten im Überschlag. Das Verfahren kommt aus dem vorhandenen Lastkern. Ohne belegte Zone bleibt der Wert als Annahme gekennzeichnet. | Dasselbe Dach an zwei Orten mit verschiedener Schneelast von Hand nachrechnen. Nach dem Versetzen des Grundstücks ändert sich die Anzeige in weniger als 2 Sekunden. Stand und Tests im [Bericht](Test/LIVE-06/Schnee-und-Wind.md). Wind auf Wände und flache Dächer, Bemessung nach italienischen Regeln und Fachabnahme offen. |
| KI-05 | Sprache als Werkzeugsteuerung | In Prüfung | P1 | M | KI-02, UX-01 | Lokales Diktat für Auswahl, Maßänderung, Detailgruppen und Planausgabe nutzen. Bezug von „dieses Fenster“ sichtbar machen. Unklare Zahl oder Einheit vor der Vorschau klären. | Je zehn deutsche und italienische Testaufträge mit Komma, Einheiten und Korrekturen prüfen. Falsche Objektzuordnung darf nie ungeprüft übernommen werden. |
| EUR-01 | Regionale Projektvorlagen | In Prüfung | P1 | M | PLN-03, MEN-01 | Zuerst Bürovorlagen für Südtirol auf Deutsch und Italienisch erarbeiten. Länderprofil, Sprache, Einheiten, Planstempel und frei gewählte Projektziele unabhängig einstellen. | Sprache wechseln ohne Veränderung von Geometrie oder Projektzielen. Ein zweites Profil ersetzt keine individuell freigegebenen Werte ohne Vorschau. |
| PLN-05 | Abgeleitete Pläne und Abwicklungen | In Prüfung | P0 | L | BIM-20 | Lage, Grundrisse, Schnitte, Fassaden und Abwicklungen aus den freigegebenen Modellständen ableiten. | Nach einer Traufänderung passen alle sichtbaren Höhen und Blattverweise. Stand und Tests im [Bericht](Test/PLN-05/Pruefbericht.md). Fachabnahme und Ausgabe im Büroalltag offen. |
| LAND-12 | Lageplan, Absteckung und Übergabe | In Prüfung | P0 | L | LAND-07, LAND-08, LAND-10, LAND-11, PLN-05 | Lage- und Außenanlagenpläne, Höhenkoten, Längs- und Querschnitte, Absteckpunkte, Mengen und Kosten aus demselben Stand ableiten. LandXML, DXF, IFC, PDF und Punktlisten mit dokumentiertem Umfang ausgeben. | Am Hanghaus Vermessungspunkte zurücklesen, Lage und Höhe unabhängig prüfen. Alte Planstände nach Geländeänderung erkennen und Differenzmengen belegen. Stand und Tests im [Bericht](Test/LAND-12/Lageplan.md). Gegenprobe in Vermessungs- und CAD-Programmen, mehrere Häuser auf einem Plan und Fachabnahme offen. |
| PLN-06 | Fachliche Ausführungspläne | In Prüfung | P0 | L | PLN-05, KOD-07 | Schalung, Bewehrung, Montage und Installation mit eigenen Darstellungsregeln und Bezugsachsen erzeugen. | Ein Durchbruch stimmt in Tragwerk, Installation und Montage in Lage und Abmessung überein. Stand und Tests im [Bericht](Test/PLN-06/Bericht.md). Bewehrung nur mit bestätigtem Tragwerksstand. Biegerollen, Holzklassen und Fachabnahme offen. |
| PLN-07 | Bemaßung und Beschriftung | In Prüfung | P0 | L | PLN-05, DET-05 | Maßketten, Höhenkoten und Beschriftung maßstabsabhängig vorbereiten und einzeln verschiebbar halten. | Modelländerung aktualisiert das Maß, während eine bewusst versetzte Beschriftung lesbar bleibt. Stand und Tests im [Bericht](Test/PLN-07/Beschriftung.md). Eigene Koten in benannten Schnitten, Detailserien und Praxistest offen. |
| PLN-08 | Listen und Raumbuch | In Prüfung | P0 | L | BIM-20 | Räume, Türen, Fenster und Bauteile pro Bauzustand nach dauerhaftem Bezug ausgeben. | Anzahl der ersetzten Türen in Bestand, Rückbau und Neubau gegen das Referenzhaus prüfen. Stand und Tests im [Bericht](Test/PLN-08/Bericht.md). Raumhöhen im festgehaltenen Bestand, Räume unter Dachschrägen und Praxistest offen. |
| PLN-09 | Leistungsverzeichnis | In Prüfung | P0 | L | PLN-08, MEN-01 | Jede Position mit Herleitung, Bezugsgeometrie, Einheit, Abzügen und Zuweisung zum Gewerk speichern. | Von der LV-Position bis zur konkreten Wand und ihren ausgesparten Flächen zurückspringen. Stand und Tests im [Bericht](Test/PLN-09/Bericht.md). Eigene Gewerke, Austauschformat für Angebote und Praxistest offen. |
| PLN-10 | Kostenfortschreibung | In Prüfung | P0 | L | PLN-09 | Menge, Preisstand, Währung und Varianten getrennt versionieren. Preis- und Mengenänderungen einzeln zeigen. | Fensterpreis und Wandfläche gleichzeitig ändern. Beide Kostenanteile ergeben zusammen die Differenz. Stand und Tests im [Bericht](Test/PLN-10/Bericht.md). Teilbudgets, Angebote einlesen und Praxistest offen. |
| PLN-11 | Revision am Blatt | In Prüfung | P0 | L | PLN-07, PLN-04 | Plankopf, Index, Freigabe und geänderte Bereiche mit Darstellung, Datum und Prüfer verknüpfen. | Zwischen zwei Ausgaben eine geänderte Laibung markieren. Ein verschobener Titel gilt nicht als Modelländerung. Stand und Tests im [Bericht](Test/PLN-11/Bericht.md). Umgang mit einem neuen Maßstab und Praxistest offen. |
| PLN-12 | Genehmigung bis Bestandsdokumentation | In Prüfung | P0 | L | PLN-11, PLN-10, PLN-06 | Für jeden Übergabezweck zusammengehörige Dokumente, Mengen und Freigabestand als ReleaseSet verpacken. | Fehlende Fachfreigabe verhindert das Ausführungspaket. Archiv anhand des Manifests auf einem zweiten Rechner prüfen. Umgesetzt, Stand im [Bericht](Test/PLN-12/Bericht.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| PLN-13 | Ausführungsgrundriss 1:50 | In Prüfung | P0 | L | PLN-05, PLN-07, PLN-08 | Rohbaumaße, Öffnungen mit Höhe und Brüstung, Schraffuren, Wandaufbauten, Höhen, Raumangaben und Treppe nach den [Regeln für Ausführungspläne](Ausfuehrungsplaene.md) zeichnen. Gemeinsame Zeichenfunktionen für alle Ausführungsblätter bereitstellen. | Das Referenzwohnhaus lässt sich allein aus den geschriebenen Maßen nachzeichnen. Jede Maßkette ergibt das Gesamtmaß, jede Öffnung hat Breite, Höhe und Brüstung. Stand und Tests im [Bericht](Test/PLN-13/Bericht.md). Bogenöffnungen, Teilung langer Gebäude und Beurteilung durch die Baustelle offen. |
| PLN-14 | Ausführungsschnitte und Ansichten 1:50 | In Prüfung | P0 | L | PLN-13 | Rohe und fertige Höhen, Aufbauten, Stürze, Treppenlauf, Gründung und Dachanschluss vollständig vermaßen. Ansichten mit Höhen, Öffnungsnummern und Material. | Rohdecke, Aufbau und lichte Höhe ergeben jede Geschosshöhe. Schnitt, Ansicht und Grundriss nennen für dieselbe Öffnung dieselben Werte. Stand und Tests im [Bericht](Test/PLN-14/Bericht.md). Schornstein und Dacheinbauten in der Ansicht und Beurteilung durch die Baustelle offen. |
| PLN-15 | Rohbaupläne mit Fundament, Schalung und Durchbrüchen | In Prüfung | P0 | L | PLN-13, KOD-06 | Fundamentplan, Deckenschalplan und Aussparungen in Wand und Decke mit Lage, Größe, Höhe und Gewerk ausgeben. | Ein Durchbruch hat in Grundriss, Schalplan und Liste dieselbe Lage und Größe. Die Betonmenge der Decke stimmt mit der Mengenliste überein. Stand und Tests im [Bericht](Test/PLN-15/Bericht.md). Schalung von Wänden und Treppen, runde Kernbohrungen und Beurteilung durch die Baustelle offen. |
| PLN-16 | Fenster, Türen, Treppen und Bäder 1:20 | In Prüfung | P0 | L | PLN-13, PLN-08 | Fenster- und Türblätter je Typ, Treppenplan und Badplan mit Wandabwicklung für Werkstatt und Einbau erzeugen. | Ein geändertes Fenster ändert Zeichnung, Stückzahl und Liste gemeinsam. Steigungen und Auftritte der Treppe ergeben Höhe und Lauflänge. Stand und Tests im [Bericht](Test/PLN-16/Bericht.md). Rahmenprofile, Fliesenteilung und Beurteilung durch die Baustelle offen. |
| PLN-17 | Boden-, Decken- und Dachplan | In Prüfung | P0 | L | PLN-13 | Bodenaufbauten, Beläge, Gefälle, abgehängte Decken sowie Dachaufsicht mit Neigung, Abläufen und Aufbauten darstellen. | Jede Fläche trägt genau einen Aufbau. Flächensummen stimmen mit Raumbuch und Mengenliste überein. Stand und Tests im [Bericht](Test/PLN-17/Bericht.md). Gefälle in Räumen mit einspringender Ecke und Beurteilung durch die Baustelle offen. |
| PLN-18 | Blattaufbau, Legenden und Prüfung vor der Ausgabe | In Prüfung | P0 | L | PLN-13, PLN-11 | Große Formate bis A0 mit Faltung, Plankopf, Legende, Übersicht, Aufbautenliste und Planliste. Fehlende Maße und Angaben vor der Ausgabe je Blatt nennen. | Ein bewusst entferntes Maß, eine fehlende Brüstung und ein unbekannter Baustoff werden vor der Ausgabe gemeldet. Stand und Tests im [Bericht](Test/PLN-18/Bericht.md). Texte der offenen Punkte in weiteren Sprachen und Beurteilung durch die Baustelle offen. |
| PLN-19 | Installationspläne 1:50 | In Prüfung | P0 | L | PLN-13, ELT-03, SAN-01, SAN-04 | Elektro, Sanitär, Heizung und Lüftung mit Symbolen, Montagehöhen, Dimensionen, Gefälle und Bezug zur Rohbaukante ausgeben. | Jede Dose, jeder Anschluss und jeder Auslass ist von einer Rohbaukante aus eingemessen. Anzahl und Stromkreis stimmen mit dem Modell überein. Stand und Tests im [Bericht](Test/PLN-19/Bericht.md). Lage der Heizkörper, Nennweiten der Heizung und Beurteilung durch die Baustelle offen. |
| KI-14 | Planvorbereitung und unabhängige Prüfung | Geplant | P0 | L | PLN-07, KER-06, KI-16 | Dokumentationsagent bereitet Maße, Ansichten und Blätter vor. Ein eigener Prüfschritt meldet Lücken und Widersprüche mit Quelle. | Ein bewusst fehlendes Maß und ein veralteter Plan fallen auf. Die Korrektur lässt sich einzeln übernehmen und rückgängig machen. |
| KI-15 | Agenten im Hintergrund und Vorschlagsmappe | In Prüfung | P0 | L | KI-02, DET-01, KER-07, KOS-05 | Ein Koordinator verteilt offene Arbeit nach den [Regeln für Agenten](Agenten.md) an Rollen, arbeitet auf Kopien des Modellstands und legt geprüfte Vorschläge gesammelt in eine Mappe. Zeichnen bleibt währenddessen möglich. | Während drei Rollen arbeiten, eine Wand von Hand ändern. Nur davon abhängige Vorschläge entfallen und werden neu erstellt. Eine Gruppe aus zwei Fachbereichen in einem Schritt übernehmen und zurücknehmen. Umgesetzt, Stand im [Bericht](Test/KI-15/Bericht.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| KI-16 | Offenliste bis zum Werkplan | In Prüfung | P0 | L | KI-15, PLN-18, DET-06 | Aus Modell und Fachprüfungen ableiten, was je Bauteil und Blatt bis zum Werkplan fehlt, mit Abhängigkeit, zuständiger Rolle und Stand in Prozent. | Ein Wohnhaus nur mit Wänden und Öffnungen und das ausgearbeitete Referenzwohnhaus vergleichen. Eine ergänzte Angabe schließt genau ihre Einträge. Die Liste widerspricht der Prüfung vor der Ausgabe nicht. Umgesetzt, Stand im [Bericht](Test/KI-16/Bericht.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| KI-17 | Ausbauagent | Geplant | P0 | L | KI-16, BIM-27, BIM-39, BIM-41 | Beläge, Türen, Vorwände, Bäder und Decken aus Raumnutzung und Projektvorlage vorschlagen und ins Raumbuch übernehmen. | Alle Räume eines Geschosses in einem Lauf vorbereiten. Ein Bad erhält andere Beläge als ein Flur. Eine abgelehnte Tür bleibt offen, der Rest lässt sich übernehmen. |

### 0.13 · Nachweise und Simulation

Gemeinsame Probe. Eine Planerin ändert ein Fenster und eine Luftmenge. Das Programm kennzeichnet betroffene Ergebnisse als veraltet und legt eine berechenbare Variante mit allen Randbedingungen vor. Die folgenden Aufgaben sind Entwicklungsziele. Für technische Nachweise braucht es eigene Referenzverfahren und Fachprüfung.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SIM-01 | Berechenbares Analysemodell | Erledigt | P0 | L | BIM-03, BIM-04, LUE-02 | Raumvolumen, Hüllflächen, Nachbarschaften, Orientierung und Öffnungen aus einer Modellrevision ableiten. Fehlende Randbedingungen als offene Eingaben führen. | Testgebäude mit zwei Zonen exportieren. Gemeinsame Innenfläche ist genau einmal pro Seite zugeordnet. Eine offene Hülle wird lokalisiert. Fehlende Daten lösen keine stillen Annahmen aus. |
| SIM-02 | Varianten für Hülle und Nutzung | Erledigt | P1 | M | SIM-01, BIM-07 | Baustoffwerte, Nutzungszeiten und Klimadatensatz mit Quelle, Einheit und Version erfassen. Zwei Varianten mit denselben Randbedingungen als Entwurfsrechnung vergleichen. | Referenzfall und eine geänderte Dämmdicke reproduzieren. Modelländerungen machen den bisherigen Ergebnisstand sichtbar veraltet. Einheitenfehler werden vor der Berechnung abgefangen. |
| SIM-03 | Luftnetz und hydraulische Varianten | In Prüfung | P1 | L | LUE-02, HLS-01, SIM-01 | Erst Teilstränge, dann verzweigte Netze mit definierten Eingangswerten und Randbedingungen rechnen. Modellierte und berechnete Größen trennen. Gegenrechnung durch Fachplaner einplanen. | Ein kleiner Referenzstrang stimmt mit einer unabhängigen Rechnung innerhalb vorher vereinbarter Toleranzen überein. Fehlende Daten und nicht konvergierte Fälle liefern keinen freigegebenen Wert. |
| SIM-04 | Belichtung und Verschattung | Erledigt | P2 | M | GEO-01, SIM-01 | Standort, Orientierung, Zeitpunkt und Umgebung in Varianten berücksichtigen. Eingabedaten und verwendetes Verfahren anzeigen. | Ein einfacher Schattenfall wird mit einer geometrischen Referenz verglichen. Änderung der Nordrichtung dreht den Schatten nachvollziehbar. |
| EUR-02 | Fachlich gepflegte Regelprofile | In Prüfung | P0 | L | EUR-01, BIM-03 | Beschränkte erste Regelgruppe mit Jurisdiktion, Quelle, Lizenz, Fassung, Gültigkeit, Ausnahmen und zuständiger Prüferrolle. Projektwunsch, Regelhinweis und formeller Nachweis strikt getrennt führen. | Pro Regel je ein positiver, negativer, grenzwertiger und unbestimmter Fall. Fehlende Angaben ergeben „nicht prüfbar“. Eine lokale Fachperson bestätigt Quellen und Fälle vor Nutzung des Profils. |
| KI-06 | Folgen von Änderungen erklären | In Prüfung | P1 | M | SIM-01, KI-03, EUR-02 | Agent erstellt eine Liste geänderter Eingaben, betroffener Nachweise und offener Prüfschritte. Verweise auf Objekt und Rechenlauf mitliefern. Freigabestatus bleibt der zuständigen Person vorbehalten. | Fenster vergrößern. Die alte Rechnung wird als veraltet markiert. Jeder genannte Unterschied lässt sich aus einem gespeicherten Wert oder einer geometrischen Änderung erklären. |
| EUR-03 | Versionierte Regeln | In Prüfung | P0 | L | KER-03 | RuleProfile mit Quelle, Lizenzstatus, Gebiet, Gültigkeit, Prüfmethode, Ausnahmen und Verantwortlichem definieren. Den Regelstand am Projekt einfrieren. | Historischer Stand bleibt bei Profilwechsel gleich. Fehlende Quelle, ungeklärte Lizenz oder Prüfung blockieren die fachliche Freigabe. Stand und Tests im [Bericht](Test/EUR-03/Regelprofile.md). Der Praxistest ist offen. |
| EUR-04 | Europäischer Bezug | Geplant | P0 | L | EUR-03 | Europäische Verfahren und nationale Festlegungen separat referenzieren. Jede Fallprüfung an einen konkreten Stand binden. | Dasselbe Eingabemodell mit zwei freigegebenen Parametervarianten rechnen und Unterschiede zur jeweiligen Quelle zurückführen. |
| EUR-05 | Deutschland | Geplant | P0 | L | EUR-04 | Bundesebene und alle 16 Länder mit Einführung, Änderungen und regionaler Prüfung je Thema abbilden. | Für jedes Land alle Pflichtfälle des Wohnbauumfangs mit fachlicher Bestätigung und Gültigkeitsdatum hinterlegen. |
| EUR-06 | Österreich | Geplant | P0 | L | EUR-04 | OIB-Bezug und landesrechtlichen Einführungsstand für alle neun Bundesländer getrennt verwalten. | Je Bundesland Einführungszeitpunkt, Änderungen und Fachabnahme der Wohnbaufälle prüfen. |
| EUR-07 | Italien | Geplant | P0 | L | EUR-04 | Nationalen Stand, 20 Regionen und die autonomen Provinzen Bozen und Trient mit eigenen Geltungsbereichen führen. | Für jedes Gebiet alle Pflichtfälle belegen. Ein lokaler Geltungsbereich darf keinen anderen überschreiben. |
| EUR-08 | Gemeinde und Grundstück | In Prüfung | P0 | L | EUR-03 | Bauordnung, Bebauungsplan, Grundstücksgrenzen, Auflagen und Bescheid als Projektreferenzen mit Ausnahmeentscheidungen führen. | Ohne belegte lokale Grundlage bleibt die Prüfung offen. Grundstücksspezifische Ausnahme wirkt nur auf dessen Kennung. Stand und Tests im [Bericht](Test/EUR-08/Gemeinde-und-Grundstueck.md). Abnahme an einem echten Bescheid offen. |
| EUR-09 | Deutsch und Italienisch | Geplant | P0 | L | UX-02 | Bedienung, Fachwortschatz, Eingaben, Fehlermeldungen, Einheiten und Dokumente in beiden Sprachen pflegen. Englisch und Französisch für die Ausgabe erhalten. | Den Weg vom Aufmaß bis zum Planversand offline in beiden Sprachen durchspielen. Dezimalangaben und technische Werte bleiben gleich. |
| EUR-10 | Abnahmematrix je Gebiet und Fachgebiet | Geplant | P0 | L | EUR-05, EUR-06, EUR-07, EUR-08, EUR-09 | Berechnungsverfahren mit Gebiet, Prüfstand, Gegenrechnung, Nutzungsrecht, Fachprüfung und offenen Ausnahmen verknüpfen. | Ein fehlender Pflichtfall verhindert die Gesamtfreigabe. Bereits freigegebene Projekte behalten ihre historische Begründung. |
| ENE-01 | Thermische Raumzonen | In Prüfung | P0 | L | RECH-01, SIM-01 | Energie im Rust-Kern. Thermische Raumzonen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Angrenzende beheizte und unbeheizte Zonen eindeutig zuordnen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/ENE-01/Thermische-Zonen.md). Einlesen im gemeinsamen Energiekern und fachliche Gegenprobe offen. |
| ENE-02 | Hüllflächen | In Prüfung | P0 | L | ENE-01 | Energie im Rust-Kern. Hüllflächen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Gemeinsame und ausgesparte Flächen mit der Modellgeometrie vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Umgesetzt, Stand im [Bericht](Test/ENE-02/Huellflaechen.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| ENE-03 | Wärmebrücken | In Prüfung | P0 | L | ENE-02 | Energie im Rust-Kern. Wärmebrücken mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Anschlusslänge samt Quelle und Systemgrenze genau einmal ansetzen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Umgesetzt, Stand im [Bericht](Test/ENE-03/Waermebruecken.md). Gemeinsamer Testlauf und Sichtprüfung nach dem Zusammenführen offen. |
| ENE-04 | Energiebedarf | Geplant | P0 | L | ENE-03 | Energie im Rust-Kern. Energiebedarf mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Bedarf und Bereitstellung im Jahres- und Monatsvergleich abstimmen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| ENE-05 | Dynamische Gebäuderechnung | Geplant | P0 | L | ENE-04 | Energie im Rust-Kern. Dynamische Gebäuderechnung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Sprungantwort mit analytischem Verlauf und halbiertem Zeitschritt prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| ENE-06 | Varianten und Simulation | Geplant | P0 | L | ENE-05 | Energie im Rust-Kern. Varianten und Simulation mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Gleiches Klima für zwei Sanierungsstände verwenden und Sensitivität ausweisen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LIC-01 | Tageslicht | Geplant | P0 | L | RECH-01, SIM-04 | Licht im Rust-Kern. Tageslicht mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Referenzöffnung und unverdeckter Himmel auf einem Messraster prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LIC-02 | Kunstlicht | Geplant | P0 | L | LIC-01 | Licht im Rust-Kern. Kunstlicht mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Einzelleuchte mit bekannter Lichtverteilung und Distanz vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LIC-03 | Verschattung | Geplant | P0 | L | LIC-02 | Licht im Rust-Kern. Verschattung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Bekannten Schattenwurf bei zwei Orientierungen und Zeitpunkten prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| LIC-04 | Beleuchtungsstärke | Geplant | P0 | L | LIC-03 | Licht im Rust-Kern. Beleuchtungsstärke mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Rasterpunkte, Mittelwert und dunkle Randzone unabhängig kontrollieren. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AKU-01 | Luftschall | Geplant | P0 | L | RECH-01, KER-05 | Akustik im Rust-Kern. Luftschall mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Flächenanteile zweier unterschiedlich gedämmter Bauteile vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AKU-02 | Trittschall | Geplant | P0 | L | AKU-01 | Akustik im Rust-Kern. Trittschall mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Deckenaufbau mit dokumentierten Eingangswerten und fehlendem Belag testen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AKU-03 | Raumakustik | Geplant | P0 | L | AKU-02 | Akustik im Rust-Kern. Raumakustik mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nachhall eines Prüfraums bei geänderter Absorption gegen Handrechnung halten. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AKU-04 | Flanken und Fugen | Geplant | P0 | L | AKU-03 | Akustik im Rust-Kern. Flanken und Fugen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nebenschallweg separat ausweisen und fehlende Kennwerte kennzeichnen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| BRA-01 | Brandabschnitte | In Prüfung | P0 | L | RECH-01, KER-05 | Brandschutz im Rust-Kern. Brandabschnitte mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Grenze über zwei Geschosse mit durchgehendem Schacht darstellen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/BRA-01/Brandabschnitte.md). Die unabhängige fachliche Gegenprobe ist offen. |
| BRA-02 | Bauteileigenschaften | In Prüfung | P0 | L | BRA-01 | Brandschutz im Rust-Kern. Bauteileigenschaften mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nicht belegte Klassifikation und fehlende Nachweisquelle als ungeklärt melden. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| BRA-03 | Fluchtwege | In Prüfung | P0 | L | BRA-02 | Brandschutz im Rust-Kern. Fluchtwege mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Gesperrten Ausgang aus dem Wegenetz entfernen und zweite Route nachprüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| BRA-04 | Abschottungen | In Prüfung | P0 | L | BRA-03 | Brandschutz im Rust-Kern. Abschottungen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Jedes betroffene Bauteil einer belegten Durchführung und Fachprüfung zuordnen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| BAA-01 | Bewegungsflächen | In Prüfung | P0 | L | RECH-01, BIM-16 | Barrierefreiheit im Rust-Kern. Bewegungsflächen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Überschneidung mit einem Türflügel bei zwei Öffnungsrichtungen prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. Stand und Tests im [Bericht](Test/BAA-01/Bewegungsflaechen.md). Bedienung und unabhängige fachliche Gegenprobe offen. |
| BAA-02 | Freie Breiten | In Prüfung | P0 | L | BAA-01 | Barrierefreiheit im Rust-Kern. Freie Breiten mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Lichte Öffnung von Rohbaumaß und Blattbreite unterscheiden. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| BAA-03 | Durchgängige Erschließung | In Prüfung | P0 | L | BAA-02 | Barrierefreiheit im Rust-Kern. Durchgängige Erschließung mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Unterbrochene Route vom Eingang bis zu einem Nutzungspunkt verorten. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AUT-01 | Sensoren und Aktoren | Geplant | P0 | L | RECH-01, TGA-01 | Gebäudeautomation im Rust-Kern. Sensoren und Aktoren mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Eindeutige Zuordnung zwischen Gerät, Raum und Messgröße prüfen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AUT-02 | Regelzonen und Funktionen | Geplant | P0 | L | AUT-01 | Gebäudeautomation im Rust-Kern. Regelzonen und Funktionen mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Geteilten Aktor und widersprüchliche Zonenbefehle sichtbar machen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |
| AUT-03 | Datenpunkte und Funktionsliste | Geplant | P0 | L | AUT-02 | Gebäudeautomation im Rust-Kern. Datenpunkte und Funktionsliste mit Quellen, Einheiten, Eingaberevision und Zwischenwerten abbilden. | Nach Gerätewechsel Kennungen, Einheiten und offene Zuordnungen vergleichen. Grenzfall und unabhängige fachliche Gegenprobe dokumentieren. |

### 0.14 · Bürotest und Übergabe

Gemeinsame Probe. Zwei Büros bearbeiten denselben freigegebenen Testfall mit verschiedenen Programmen, erstellen eine Planrevision und übergeben eine nachvollziehbare Ausgabe. Keine Echtdaten ohne Freigabe. Kritische Befunde werden vor der Pilotfreigabe nachgestellt und behoben.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| QA-01 | Leistung im Arbeitsalltag | Erledigt | P0 | M | KER-02, IFC-03, TGA-01 | Drei Größenklassen mit 1.000, 10.000 und 50.000 Objekten auf dokumentierter Hardware messen. Laden, Fang, Navigation, Änderung, IFC und Agent im Hintergrund getrennt erfassen. | Messprotokoll mit Median, 95. Perzentil, RAM und Fehlerfällen wiederholbar erstellen. Vorgeschlagenes Ziel bei 10.000 Objekten sind unter 100 ms für direkte Zeichenreaktionen. Abweichungen priorisieren. |
| QA-02 | Datenverlust und Offlinebetrieb | Erledigt | P0 | M | KER-02, KI-02 | Beschädigte Datei, schreibgeschütztes Ziel, voller Datenträger, fehlender Modellserver und unterbrochener Export simulieren. Sicherung und Wiederanlauf in einem Testverzeichnis prüfen. | Kein fehlerhafter Versuch überschreibt den letzten gültigen Stand. Zeichnen, Korrigieren und Ausgeben funktionieren bei abgeschalteter KI ohne Netz. |
| QA-03 | Zwei Büros und zwei Sprachen | In Prüfung | P0 | L | IFC-07, PLN-04, EUR-01, QA-01, QA-02 | Synthetische Umbauaufgabe vorbereiten. Architektur und Fachplanung bearbeiten die Aufgaben getrennt. Zeit, Korrekturen und Informationsverluste gegen den bisherigen Arbeitsablauf messen. | Zwei dokumentierte Fremdimporte, ein gedruckter Plansatz je Sprache und eine abgestimmte Mängelliste. Keine offenen Befunde mit Datenverlust, falscher Zuordnung oder ungekennzeichneter Abweichung. |
| BAU-01 | Übergabe an die Baustelle | In Prüfung | P1 | M | PLN-04, IFC-06 | Ein lokales Übergabepaket mit Planindex, offenen Prüfpunkten, Bauteilbezug und Rückkanal als Datei definieren. Ersten Ablauf für Bautagebuch, Protokoll und Mangel gemeinsam entwerfen. | Eine Rückmeldung verweist offline auf die richtige Revision. Eine veraltete Zeichnung wird erkennbar. Keine automatische Ablage in einem Fremdsystem. |
| QA-04 | Bedienbarkeit und Schulungsbedarf | In Prüfung | P1 | M | UX-01, KI-05, QA-03 | Erstnutzung testen, beobachtete Umwege dokumentieren und eine kompakte Tastaturhilfe integrieren. Fokusreihenfolge, Skalierung und Kontrast prüfen. | Drei Personen erledigen die Zeichenaufgabe eigenständig. Ein Test ohne Maus und ein Test bei 150 Prozent Skalierung sind dokumentiert. Fehler werden nach Häufigkeit und Auswirkung geordnet. |
| QA-05 | Großmodelle und Dauerbetrieb | Geplant | P0 | L | GPU-05, GPU-06, GPU-08 | Wohnhaus, Büropark mit 107.904, Komplex mit 500.000 Objekten und 100 Millionen Punkte bei paralleler KI und Rekonstruktion vermessen. | Am Referenzgerät 60 Bilder pro Sekunde im Median, Bildzeit p95 höchstens 20 ms, Eingabe p95 höchstens 50 ms und Ansichtenwechsel höchstens 100 ms über mehrere Stunden belegen. |
| QA-06 | Geräte und Betriebssysteme | Geplant | P0 | L | UX-02, AUF-04 | Windows, Linux und Grat offline sowie iPhone und Android mit und ohne Tiefe über echte Einstiege prüfen. | Screenshots, Bedienprotokoll, Skalierungen, Abbruch und Wiederanlauf je Zielsystem vollständig ablegen. |
| QA-07 | Gebäude und unabhängige Büros | Geplant | P0 | L | BIM-20, AUF-16, PLN-12, IFC-14 | Freigegebene Fälle vom Einzelraum über Altbau, Umbau und Tiefgarage bis zum Mischbau in unabhängigen Büros prüfen. | Je Fall vereinbarte Genauigkeit, Öffnen, Bearbeitung, fachliche Gegenprobe, Fremdaustausch und Ausgabe mit Nachweisen abschließen. |

### 1.0 · Freigabe des vereinbarten Umfangs

Die Versionsnummer ist ein Ziel. Freigabe erst, wenn der konkret unterstützte Modell- und Austauschumfang, die Regionen und die Betriebsgrenzen schriftlich feststehen. Offene optionale Funktionen bleiben gekennzeichnet.

| ID | Arbeitspaket | Stand | Priorität | Aufwand | Voraussetzung | Umsetzung | Abnahme |
| --- | --- | --- | --- | --- | --- | --- | --- |
| REL-01 | Freigabematrix und Nachweise | In Prüfung | P0 | M | QA-03, QA-04, EUR-02, TGA-02 | Unterstützte Planarten, Modellgrößen, Regionen, Eingabe- und Austauschformate benennen. Für jeden zugesagten Fall Testdatei, Prüfer, Programmversion und Ergebnis verknüpfen. | Kein versprochener Arbeitsgang ohne reproduzierbaren Nachweis. Funktionen mit noch ausstehender fachlicher Prüfung werden erkennbar aus dem freigegebenen Umfang genommen. |
| REL-02 | Windows-Paket und Rückweg | In Prüfung | P0 | M | QA-02, QA-03 | Lokalen Build, Installationspaket, Lizenzen, optionale Modelllaufzeit, Signierung und Rückkehr zur vorherigen Version vorbereiten. Verteilung nur nach gesondertem Auftrag. | Installation auf einem zweiten freigegebenen Testgerät, Erststart ohne KI, lokaler Modellstart und Wiederherstellung eines älteren Projekts gelingen. Keine Veröffentlichung aus dem Test heraus. |
| REL-03 | Betriebsübergabe und bekannte Grenzen | In Prüfung | P0 | S | REL-01, REL-02, BAU-01 | Kurzhandbuch, Beispieldateien, Fehlerdiagnose, Datenmigration und bekannte Grenzen je Sprache bereitstellen. Aufbewahrung und Zugriff auf lokale Prüfnachweise klären. | Eine neue Person kann aus dem Paket allein den Pilotablauf wiederholen, ein Problem reproduzieren und eine frühere Revision wiederherstellen. |
| REL-04 | Berufliche Freigabe des Wohnbauumfangs | Geplant | P0 | L | QA-05, QA-06, QA-07, EUR-10, REL-03, KI-07, DET-06, KOD-07, IFC-13, CAD-12, PLN-12, STR-09, ELT-09, HEI-06, KUE-04, LUE-08, SAN-06, REG-04, ENE-06, LIC-04, AKU-04, BRA-04, BAA-03, AUT-03, KI-08, KI-09, KI-10, KI-11, KI-12, KI-13, KI-14, AUF-15, BIM-15, CAD-10, GPU-04 | Leistungsgrenzen, alle Pflichtprüfungen, Fachfreigaben, unterstützte Formate und Betriebsbedingungen auf eine eindeutige Version beziehen. | Kein fehlender Pflichtbeleg, keine offene kritische Abweichung. Jede geprüfte Version und Freigabe ist aus ihrem Übergabepaket wiederherstellbar. |

## Arbeitsjournal

### 29. Dezember 2026 · BIM-46/47, LAND-12, KOS-03, LIVE-05, PLN-05/07/08, KOD-04/05, REG-04 und EUR-08

- **Wände und Anschlüsse** · [Gebogene und geneigte Wände](Test/BIM-46/Wandformen.md) stehen in 3D, Schnitt, Ansicht und IFC in ihrer wirklichen Form. Neun [Lücken zwischen den neuen Bauteilen](Test/BIM-47/Zusammenspiel.md) sind geschlossen, etwa Dachöffnungen im Brandschutz und mehrere Häuser im Außenbereich.
- **Pläne** · [Ansichten, Schnitte und Abwicklungen](Test/PLN-05/Pruefbericht.md) melden, wenn das Modell weiter ist. [Beschriftungen](Test/PLN-07/Beschriftung.md) weichen einander aus und lassen sich versetzen. Dazu kommen [Raumbuch, Türen-, Fenster- und Bauteilliste](Test/PLN-08/Bericht.md).
- **Grundstück** · [Lageplan und Absteckung](Test/LAND-12/Lageplan.md) gehen als LandXML, DXF, IFC, PDF und Punktliste hinaus. Neu sind die [Grundstücksentwässerung](Test/REG-04/Grundstuecksentwaesserung.md) und die [Vorgaben von Gemeinde und Bescheid](Test/EUR-08/Gemeinde-und-Grundstueck.md).
- **Rückmeldung beim Zeichnen** · Die Baukosten enthalten [Keller, Außenanlagen und Erdarbeiten](Test/KOS-03/Bericht.md). Der Überschlag rechnet auch [Stützen, Träger, Holzdecken und Sparren](Test/LIVE-05/Stuetzen-Holz-Dach.md).
- **Koordination** · PLAN [vergleicht zwei Modellstände](Test/KOD-04/Modellvergleich.md) und trennt [Kollision, Wartungsraum und Mindestabstand](Test/KOD-05/Kollisionen.md).
- **Offen** · Fachabnahmen, Praxistests und eine Gegenprobe der ausgegebenen Dateien in anderen Programmen.

### 29. Dezember 2026 · BIM, LAND, KOS und LIVE · Gemeinsamer Block

**Referenzgebäude** · Wohnhaus, Hotel mit Gastronomie, Büro, Mehrfamilienhaus und Umbau (BIM-20, BIM-27 bis BIM-31) entstehen aus denselben Fachoperationen wie eine Zeichnung von Hand. Jedes hat ein Prüfblatt mit vorab gerechneten Werten.

**Gebäude** · Hinzu kommen Balkone, Achsraster, Nutzungseinheiten, Raum- und Geschosstypen, weitere Dachformen, Keller und Schornstein, Vorbauten, Türen und Innenausbau, Hausgruppen sowie Hallen und Tiefgaragen (BIM-32 bis BIM-45).

**Grundstück** · Flurstücke, Baufenster, Hangvarianten, Baugrund, Baugrube, Wege, Freianlagen, Leitungen, Oberflächenwasser, Umgebung, Abstandsflächen und Austausch als DXF und GML (LAND-03 bis LAND-11, LAND-13 bis LAND-15).

**Rückmeldung beim Zeichnen** · Baukosten, Tragwerk, Energie und Raumluft stehen als Kennzahlen unter der Zeichnung (KOS-01, KOS-02, LIVE-01 bis LIVE-04). Es sind Überschläge. Preise aus dem Südtiroler Richtpreisverzeichnis liest PLAN aus den Dateien des Landes, sie liegen nicht im Repository.

**Beim Durchsehen der Prüfbilder behoben** · Wände folgen in 3D der schrägen Oberkante unter dem Dach (BIM-10). Das Tragwerk liest mehrere Treppen je Geschoss. Bei der Querkraft und bei 17,5 cm dicken Wänden war der Überschlag zu ungünstig (LIVE-02).

Offen sind die Fachabnahmen.

### 28. Dezember 2026 · BIM-13, BIM-16 und BIM-22 bis BIM-26 · Dach im Zusammenhang

- **Traufe und Attika** · [Rinne, Fallrohr und Attikaabdeckung](Test/BIM-13/Dach.md#rinne-fallrohr-und-attikaabdeckung) haben eigene Maße und stehen in 3D, Aufsicht, Schnitt und Mengen. Fehlende Maße bleiben offen.
- **Solaranlage** · Dazu kommen [Ost-West-Aufstellung, Schattenstunden, Stränge, IFC und die Übergabe der Eigenlast](Test/BIM-22/Solaranlage.md) an das Tragwerk.
- **Freie Flächen** · Module und Begrünung halten Dachfenster, Kamine, Wartungswege und Anschlagpunkte frei. Die [Dachsicherheit](Test/BIM-26/Dachsicherheit.md) meldet Einbauten, die im Weg liegen.
- **Berichtigt** · IFC nennt die tatsächliche Dachform. Raumflächen im Schnitt ziehen Lufträume, Schächte und Rampenöffnungen ab.
- **Prüfung** · Gemeinsamer Release-Lauf: 2.554 Tests bestanden, keiner gescheitert, 72 übersprungen. 68 Ansichten bei 1440 px aus demselben Stand aufgenommen und angesehen.
- **Offen** · Fachliche Gegenproben und Praxistest. Die Arbeitsbereiche am Dach gibt es nur auf Deutsch.
- **Nächste Pakete** · BIM-27 bis BIM-31 bringen Hotel mit Gastronomie, Büro, Mehrfamilienhaus und Umbau als weitere Referenzgebäude.

### 27. Dezember 2026 · BIM-25 · Flachdachgefälle und Notentwässerung

- **Gefälledämmung** · Aus Gefälle, Mindestdicke und den Abläufen entstehen [Gefälleflächen auf ebener Dachplatte](Test/BIM-25/Flachdach.md) mit Hoch- und Kehllinien, Dicken und Volumen. Grundriss, Schnitt, 3D und Mengen zeigen dieselbe Dämmung.
- **Attika** · Die verbleibende Anschlusshöhe am höchsten Randpunkt steht neben dem eingegebenen Mindestwert.
- **Notentwässerung** · Notabläufe und Notüberläufe haben Lage, Größe und Höhe. Fehlt einer Teilfläche ein Notweg, steht das bei den Befunden. Anstau und Wassermenge sind mit Rechenweg nachvollziehbar.
- **Offen** · Gründach, Solaranlage, Dachentwässerung und Tragwerk übernehmen die geneigte Oberseite noch nicht. IFC-Ausgabe, fachliche Gegenprobe und Praxistest stehen aus.
- **Prüfung** · 2.402 Tests bestanden, keiner gescheitert, 71 übersprungen. Fünf Prüfbilder bei 1440 px aufgenommen und angesehen.

### 27. Dezember 2026 · BIM-24 · Dachfenster, Lichtkuppeln und Durchdringungen

- **Einbauten im Dach** · [Dachfenster, Lichtkuppel, Dachausstieg, Lüfter und Kamin](Test/BIM-24/Dacheinbau.md) sitzen in einer Dachfläche und schneiden dort eine Öffnung. 3D, Schnitt, Mengen und IFC lesen dieselbe Öffnung.
- **Prüfung am Dach** · Der Einbau muss ganz in einer Dachfläche liegen und nennt seine Abstände zu Dachlinien, Gauben, Abläufen und Nachbarn. Nach einer Dachänderung bleibt er an seiner Stelle und wird bei Bedarf als ungültig gezeigt.
- **Innenwände** · Der Dachanschluss einer Innenwand geht jetzt auch unter einer Dachfläche mit Öffnung, solange die Öffnung nicht über der Wand liegt.
- **Prüfung** · 2.416 Tests bestanden, keiner gescheitert, 72 übersprungen. Öffnungsflächen und Oberkanten im IFC stimmen in IfcOpenShell mit der Handrechnung überein. Sechs Bilder bei 1440 px aufgenommen und angesehen.
- **Offen** · Die Dachplatte unter einem Flachdach erhält keine Öffnung. Praxistest und Fachabnahme stehen aus.

### 27. Dezember 2026 · BIM-13 · Fenster im Giebel und Innenwände unter dem First

- **Fenster im Giebel** · Ein Rechtsklick auf die [Giebelwand](Test/BIM-13/Dach.md#fenster-im-giebel) setzt ein Fenster über der Wandkrone. Öffnung und Sturz müssen ganz unter dem Dach liegen, sonst nennt die Meldung das fehlende Maß. 3D, Schnitt, Ansicht, Mengen und IFC zeigen dieselbe Öffnung.
- **Innenwände** · „Wände bis zum Dach führen“ schließt auch Innenwände unter First, Grat und Kehle an. Sie müssen dafür nicht mehr geteilt werden.
- **Berichtigt** · Der graue Streifen am Dachrand ist weg. Giebel und Attika werfen Schatten. Dachkörper und Mengen nennen bei der Satteldachgaube dieselbe Nettofläche. Ortgang und Grat stehen mit ihrer wahren Länge im Mengenbericht.
- **Prüfung** · 2.395 Tests bestanden, 71 übersprungen, keiner gescheitert. Neu sind 13 Tests mit Handwerten, Rasterkontrolle und echter Bedienung. Fünf neue Prüfbilder bei 1440 Pixeln Fensterbreite angesehen.
- **Offen** · Öffnungen, die unter der Wandkrone beginnen und in den Giebel reichen, Dachflächen in der Ansicht, Gauben im IFC-Export. Praxistest und fachliche Freigabe stehen aus.

### 26. Dezember 2026 · BIM-13, BIM-22 und BIM-23 · Vier Mängel am Dach behoben

- **Gaube** · Gauben lassen sich auch auf Höhe der Anbautraufe setzen. Eine [Dachfläche](Test/BIM-13/Dach.md) wird nur noch geteilt, wo ein Anbau sie berührt. Wandanschlüsse in vorhandenen Projekten folgen ihrer Fläche.
- **Beschriftung** · Raumschilder weichen [Modulfeldern](Test/BIM-22/Solaranlage.md) und Abläufen aus. Die Namen der Abläufe stehen in der Dachaufsicht auf hellem Grund, auch über dem [Gründach](Test/BIM-23/Gruendach.md).
- **Solaranlage** · Der Hinweis auf rote Module erscheint nur, wenn es welche gibt.
- **Prüfung** · Release-Lauf: 2.382 Tests bestanden, keiner gescheitert, 71 übersprungen. Dach, Solaranlage und Gründach bei 1440 px neu aufgenommen und angesehen. Der Praxistest steht aus.

### 26. Dezember 2026 · BIM-26 · Absturzsicherung und Schneefang

- **Bauteile** · Anschlagpunkte, Seilsysteme, Geländer, Wartungswege und Schneefänge liegen auf den Dachflächen und stehen in Aufsicht, 3D, Schnitt und Mengen. Ändert sich das Dach, folgen sie ihrer Lage, neue Mängel nennt die Meldung.
- **Kontrolle** · Randabstand, erreichbare Bereiche, offene Dachränder und unterbrochene Wege kommen aus der Dachgeometrie ([Bericht](Test/BIM-26/Dachsicherheit.md)). Alle Grenzwerte brauchen eine Quelle. Das Ergebnis ist kein Nachweis der Absturzsicherung.
- **Vorschläge** · Anschlagpunkte im geforderten Randabstand und ein Schneefang parallel zur Traufe entstehen je Dachfläche und erscheinen vor der Übernahme als Vorschau.
- **Prüfung** · Release-Lauf mit 2.414 bestandenen Tests, keiner gescheitert, 71 übersprungen. Sollwerte von Hand gerechnet, sechs Ansichten im echten Fenster angesehen.
- **Offen** · Blitzschutz, fachliche Gegenprobe und Praxistest stehen aus.

### 27. Dezember 2026 · BIM-16 · Rampen, Schächte und Aufzüge

- **Bauteile** · [Rampen, Installationsschächte und Aufzüge](Test/BIM-16/Erschliessung.md) sind gezeichnete Bauteile mit eigener Deckenöffnung in allen Geschossen. Steigung, Podeste und Lauflänge folgen aus Lauflinie und Geschosshöhe.
- **Prüfung nach Änderungen** · Ändern sich Decke oder Geschosshöhe, nennt PLAN Kopfhöhe, Öffnung und Steigung, die nicht mehr passen. „Nachführen“ behebt sie in einem Schritt. Die Übersicht zeigt vom Keller bis zum Dach, welche Ebene erreichbar ist.
- **Barrierefreiheit** · Gezeichnete Rampen und Aufzüge zählen ohne weitere Eingabe als stufenlose Verbindung. Eingetippte Anlagen bleiben gültig und zählen nicht doppelt.
- **Offen** · Der Ausschnitt der Bodenplatte für die Schachtgrube, Aufzüge mit zwei Türseiten, Treppenläufe hinter der Schnittebene und die fachliche Abnahme.
- **Prüfung** · 2.404 Tests bestanden, davon 27 neu für dieses Paket. 71 übersprungen.

### 26. Dezember 2026 · BIM-22, BIM-23, ELT-09, SAN-06 und LAND-02 · Dachnutzung, Schemata und Gelände

- **Solaranlage** · [Modulfelder](Test/BIM-22/Solaranlage.md) liegen dachparallel oder aufgeständert auf den Dachflächen und halten Ränder, Gauben und Abläufe frei. Ändert sich das Dach, zeigt das Feld sofort, welche Module nicht mehr passen.
- **Gründach** · [Begrünte Flächen und Kiesstreifen](Test/BIM-23/Gruendach.md) entstehen aus der Dachgeometrie. Schichtmengen, Aufbauhöhe gegen die Attika, Eigenlast und Regenwasser folgen jeder Änderung.
- **Stromlaufplan** · Schema, Kennzeichen und Klemmenliste entstehen aus Verteilern, Stromkreisen, Leitungen und Schutzgeräten und folgen einem [Verteilerwechsel](Test/ELT-09/Stromlaufplan.md) in einem Schritt. Fehlende Angaben bleiben offen, jede spätere Änderung kennzeichnet den festgehaltenen Plan als veraltet.
- **Strangschema** · Das [Schema](Test/SAN-06/Strangschema.md) für Trinkwasser und Schmutzwasser entsteht aus dem Leitungsnetz. Offene Nennweiten und nicht angeschlossene Entnahmestellen stehen in der Liste.
- **Gelände** · Im [Dreiecksnetz](Test/LAND-02/Gelaendemodell.md) lassen sich Punkte und Kanten versetzen, Kanten erzwingen sowie Aussparungen und eine Bearbeitungsgrenze setzen. Höhe, Neigung und Profile sind im Lageplan und in 3D abfragbar.
- **Fensteranschlüsse** · Meldungen zum Wartungsraum sind jetzt in allen vier Sprachen vollständig übersetzt ([DET-03](Test/DET-03/Abdichtung.md)).
- **Prüfung** · Gemeinsamer Release-Lauf aller Pakete am 26. Dezember 2026: 2.377 Tests bestanden, keiner gescheitert, 71 übersprungen. Die neuen Ansichten wurden bei 1440 px aus demselben Stand aufgenommen und angesehen.
- **Offen** · Die fachlichen Gegenproben und der Praxistest stehen bei allen fünf Paketen aus. Die neuen Bereiche gibt es nur auf Deutsch.

### 26. Dezember 2026 · BIM-13 · Außenwände, Auflager und Attika am Dach

- **Wandanschluss** · Das [Dach](Test/BIM-13/Dach.md#wandanschluss-auflager-und-attika) führt die Außenwände mit allen Schichten bis an seine Unterseite. Giebel über den First und Wände unter Grat und Kehle müssen dafür nicht mehr geteilt werden. 3D, [Schnitt](Test/BIM-21/Schnitt.md), Mengen, Kosten und IFC lesen dieselben Körper.
- **Auflager** · Neue Dächer liegen auf der Dachplatte oder der Wandkrone auf und bleiben es bei geänderter Neigung, Form oder Dachtyp.
- **Attika** · Flachdächer erhalten auf Wunsch eine Attika aus den Wandschichten. Der neue Dachtyp „Warmdach auf Dachplatte“ vermeidet doppelten Beton.
- **Prüfung** · Release-Lauf: kionov-plan 2269 bestanden, 70 übersprungen, 2 Fehler. Beide liegen in den Fensteranschlüssen (`anschlussdetail`), die dieses Paket nicht ändert. Die übrigen Pakete sind nicht gelaufen. Sechs Ansichten im Programmfenster mit 1440 Pixeln Breite am Bild geprüft.
- **Offen** · Fußpfette, Dämmanschluss an der Traufe, Traufbrett und Rinne, Abdeckung der Attika, Innenwände unter First und Grat, Verschattung durch Giebel und Attika. Praxistest und fachliche Freigabe stehen aus.

### 26. Dezember 2026 · Fensteranschlüsse vervollständigt, Stapelüberlauf behoben

- **Fensteranschlüsse** · Fenster und Planblatt gibt es auf Deutsch, Italienisch, Englisch und Französisch. Der Agent kann Angaben zu [Abdichtung](Test/DET-03/Abdichtung.md) und [Befestigung](Test/DET-04/Befestigung.md) vorschlagen, freigeben kann er nicht. Auf dem Planblatt bleibt die Schrift in jedem Maßstab 2,2 mm hoch, Nummern weichen auf freie Plätze aus.
- **Stapelüberlauf** · Ein [Aufmaßtest](Test/ELT-08/Schutzkonzept.md#stapelüberlauf-im-aufmaßtest) brach mit dem üblichen Stapel von 2 MB ab, weil die Hauptstruktur des Programms 249 KB groß war. Ihre größten Teile liegen jetzt außerhalb des Stapels.
- **Prüfung** · Programm und Tests lassen sich kompilieren. Testlauf und Bildschirmprüfung dieses Stands stehen aus.
- **Offen** · Durchsicht der Fachbegriffe in den drei Fremdsprachen, Praxistest, unabhängige Gegenprobe und fachliche Freigabe.

### 25. Dezember 2026 · Haustechnik, Brandschutz, Wege und Fensteranschlüsse

- **Elektro** · [Spannungsfall](Test/ELT-06/Spannungsfall.md), [Kurzschluss](Test/ELT-07/Kurzschluss.md) und [Schutzkonzept](Test/ELT-08/Schutzkonzept.md) je Stromkreis.
- **Lüftung und Heizung** · [Druckverlust](Test/LUE-05/Druckverluste.md), [Gerät](Test/LUE-06/Geraeteauswahl.md) und [Abgleich](Test/LUE-07/Abgleich.md) der Kanäle, dazu die [raumweise Heizlast](Test/HEI-01/Heizlast.md).
- **Wasser** · [Warmwasser](Test/SAN-02/Warmwasser.md), [Zirkulation](Test/SAN-03/Zirkulation.md), [Schmutzwasser](Test/SAN-04/Schmutzwasser.md), [Höhen](Test/SAN-05/Sohlhoehen.md), [Rückhaltung](Test/REG-02/Rueckhaltung.md) und [Versickerung](Test/REG-03/Versickerung.md).
- **Brandschutz und Wege** · [Bauteileigenschaften](Test/BRA-02/Bauteileigenschaften.md), [Fluchtwege](Test/BRA-03/Fluchtwege.md), [Abschottungen](Test/BRA-04/Abschottungen.md), [freie Breiten](Test/BAA-02/Freie-Breiten.md) und [stufenloser Weg](Test/BAA-03/Stufenloser-Weg.md).
- **Fensteranschlüsse** · [Abdichtung](Test/DET-03/Abdichtung.md) und [Befestigung](Test/DET-04/Befestigung.md) in einem Fenster.
- **Behobene Fehler** · Der Hinweis nach einer Übernahme fing Klicks auf Schaltflächen in offenen Fenstern ab. Zwei Kennungen konnten gleich ausfallen, wenn sie im selben Takt der Uhr entstanden. In 32 Eingabemasken des Tragwerks konnten Felder rechts aus dem Bild ragen. Heizlast, Bewegungsflächen und Luftmengen verdeckten die Fußzeile.
- **Prüfung** · Release-Lauf: kionov-plan 2238 bestanden, 70 übersprungen, die übrigen Pakete ohne Fehler. 17 Ansichten in vier Fensterbreiten am Bild geprüft, meist mit offenen Angaben. Der [Vergleich mit STRUCT](Test/STR-14/Vergleich.md) ergab auf dem Stand `8ac9b7b` keine abweichende Zahl. An den Rechenverfahren änderte sich danach nichts.
- **Offen** · Alle Zahlen sind synthetisch. Praxistest und unabhängige fachliche Gegenprobe stehen aus. Keine fachliche Freigabe.

### 25. Dezember 2026 · Tragwerk in PLAN · Vorschläge im Modell und Horizontalkraft

- **Änderungsauftrag** · Angenommene Vorschläge aus dem [Bemessungslauf](Test/STR-18/Bemessungslauf.md) lassen sich in PLAN ausführen. Schichtaufbauten, Holzbalkendecken, runde Querschnitte und Profile außer HEA und HEB ändert weiter eine Person im Modell.
- **Horizontalkraft** · Fundamente werden mit [Horizontalkraft](Test/STR-08/Horizontalkraft.md) nachgewiesen, sobald die Angaben zum Anschluss vorliegen. Torsion bleibt offen.
- **Stahlprofile** · Stützen rechnen mit ihrer [Drehung](Test/STR-11/Modelluebergabe.md). Sie bleibt bei der Annahme eines neuen Profils erhalten.
- **Schnitt** · Die Leiste passt jetzt auch in schmale Fenster.
- **Prüfung** · Release-Lauf: kionov-plan 1940 bestanden, 70 übersprungen, dazu Tragwerk 430, Bewehrung 147 und die übrigen Pakete ohne Fehler. Ein fehlerhafter Test ist berichtigt und besteht im nicht optimierten Bau. Schnitt und Tragwerk im Fenster geprüft.
- **Offen** · Praxistest und unabhängige fachliche Gegenprobe stehen aus. Keine fachliche Freigabe.

### 25. Dezember 2026 · Tragwerk in PLAN · Lasten, Bemessung und Gründung

PLAN enthält jetzt den Bereich „Tragwerk“ mit Modellübergabe, Lastansatz, Bemessung und Gründung. Der Bemessungslauf schlägt für tragende Bauteile Abmessung, Bewehrung oder Profil vor. Im Modell ändert sich erst nach der Annahme etwas.

- **Bemessung** · [Beton](Test/STR-07/Beton.md), [Holz](Test/STR-07/Holz.md), [Stahl und Mauerwerk](Test/STR-07/Stahl-und-Mauerwerk.md), [Gründung](Test/STR-08/Gruendung.md) und der [Lauf über alle Bauteile](Test/STR-18/Bemessungslauf.md). Querdruck am Holzauflager ist ein Hinweis und keine Sperre.
- **Lasten** · Nutzlasten verschiedener Kategorien [führen gemeinsam](Test/STR-04/Lasten.md). Entwürfe ohne diese Kennzeichnung rechnen unverändert und können bei mehreren Nutzungen zu niedrige Lasten haben.
- **Stand und Freigabe** · Der [Tragwerksstand](Test/STR-13/Tragwerksstand.md) liegt im Projekt. Eine Änderung am Modell macht betroffene Nachweise veraltet.
- **Oberfläche** · Die Geschosswahl steht in Grundriss, 3D und Schnitt an derselben Stelle. Der 3D-Schnitt zeigt geschnittene Bauteile mit Schraffur.
- **Prüfung** · Release-Lauf: kionov-plan 1935 bestanden, kein Fehler, 70 übersprungen, dazu Tragwerk 412, Bewehrung 130, Aufmaßkern 56, Geometriekern 50, Bildkern 18, Holzwerk 18, Agent 11, Referenzhaus 5 und Gleichungen 3. Fensterprobe mit je 241 Bildern in vier Breiten.
- **Vergleich mit STRUCT** · [1 931 360 Zahlen](Test/STR-14/Vergleich.md) aus 56 Fällen ohne Abweichung. Die neue Lastregel, die Überlagerung ab 513 Lastfällen und die Bewehrung deckt der Vergleich nicht ab.
- **Offen** · Kreuzende Streifenfundamente, Torsion am Stützenfuß und mehrere [Plattenfälle](Test/STR-07/Beton.md) bleiben offen. Praxistest und unabhängige fachliche Gegenprobe stehen aus. Keine fachliche Freigabe.

### 24. Dezember 2026 · Umzug von STRUCT, REBAR und TIMBER in einem Zug

Statt Fach für Fach zieht der vollständige Quellstand um. Er liegt als Bibliothek [Tragwerk](Tragwerk/Herkunft.md) im Arbeitsbereich und übersetzt gemeinsam mit PLAN. Die Pakete STR-11 bis STR-17 schließen ihn parallel an und werden danach zusammen getestet. KIONOV.struct bleibt bis zur Abnahme unverändert nutzbar.

### 24. Dezember 2026 · Ein integrales System · Probelauf mit dem Tragwerkskern

KIONOV wird ein Programm mit einem Gebäudemodell. Rechenkerne und Freigaben bleiben darin getrennt. Der KI-Agent bereitet Eingaben vor, gerechnet wird mit festen, geprüften Verfahren. Jedes Fach behält seinen eigenen Stand und seine eigene Freigabe. Ändert sich das Modell, gelten betroffene Ergebnisse sofort als veraltet.

- **Reihenfolge** · Zuerst zieht STRUCT mit REBAR und TIMBER nach PLAN um. ENERGY und BUILDINGPHYSICS werden zu einem Energiekern zusammengeführt und folgen. Danach COORDINATE und COST. Über SURVEY, SCHEDULE und VIEW wird später entschieden. CORE, CDE und SITE bleiben eigenständig.
- **Umzug statt Nachbau** · Die Pakete STR-02 bis STR-09 übernehmen vorhandene Rechenkerne aus STRUCT. Kein zweiter Kern für dieselbe Aufgabe. Bis zum Umzug bleibt STRUCT unverändert nutzbar.
- **Probelauf** · Der [Tragwerkskern](Test/STR-10/Tragwerkskern.md) rechnet das Referenzhaus in PLAN mit denselben Ergebnissen wie STRUCT. Release-Lauf: kionov-plan 1883 bestanden, kein Fehler, 70 übersprungen, dazu tragwerkskern 13 und struct-gleichungen 3. Stützen, Träger und Dächer fehlen noch. Praxistest und fachliche Gegenprobe stehen aus. Keine Bemessung und keine Freigabe.
- **Heizlast** · Die raumweise Heizlast (HEI-01) gehört zu PLAN und später in den Energiekern. Sie ist noch nicht übernommen.

### 24. Dezember 2026 · Zweiter Parallellauf · Elf Pakete

Elf Zweige auf Basis des öffentlichen `main`, zusammengeführt auf `feature/parallellauf-2-2026-12-24`. Gemeinsamer Release-Lauf: kionov-plan 1874 bestanden, kein Fehler, 70 übersprungen, dazu aufmasskern 56, bildkern 18 und geometriekern 50. Die Fensterprobe zeigt 43 Ansichten in 1440, 1280, 1024 und 720 Pixel Breite. Sechs dabei gefundene Darstellungsfehler sind behoben. Nicht enthalten sind der Dialog der Referenzstände, die IDS-Prüfung, die Karten der Fachaufträge und die übrigen Maßstäbe der Detailstufen. Die Praxisprüfung durch den Nutzer und die fachlichen Gegenproben stehen aus.

- **Haustechnik** · [Kanäle und Formteile](Test/LUE-04/Kanaele.md), [Fenster für das Trinkwassernetz](Test/SAN-01/Trinkwasser.md), [Arbeitsbereich Dachentwässerung](Test/REG-01/Dachentwaesserung.md) und [Verlegewege mit Leitungslängen](Test/ELT-05/Verlegeweg.md).
- **Zeichnung** · [Detailstufen 1:100 bis 1:1](Test/DET-05/Detailstufen.md) aus einer Quelle. Die Fuge je Kante steht jetzt in Zeichnung und 3D.
- **Bestand und Austausch** · [Bestandslücken mit Scankandidaten](Test/KI-09/Bestandspruefung.md), [IDS mit Klassifikation, Material und Beziehungen](Test/IFC-12/IDS.md) und [Referenzstände eigener Fachmodelle](Test/KOD-03/Referenzstaende.md).
- **Agent** · [Sieben Fachaufträge](Test/KI-10/Fachauftraege.md) mit Vorschau und Rücknahme. Der erste Start zeigt hinter „KI und Konto“ den Einstieg.
- **Grenze zu den Fachmodulen** · PLAN belegt [Tragangaben](Test/STR-01/Tragangaben.md) für STRUCT und rechnet selbst kein Tragwerk. Die raumweise Heizlast (HEI-01) ruht, bis das zuständige Modul feststeht. Die Erkennung weiterer Bauteile aus Scans (AUF-15) gehört zu SURVEY und ist dort noch offen.

### 23. Dezember 2026 · Parallellauf · Sechzehn Pakete, GPU-Speicher und 3D-Fenster

Die Pakete entstanden in getrennten Zweigen auf Basis des öffentlichen `main` und wurden auf `feature/parallellauf-2026-12-23` zusammengeführt. Gemeinsamer Release-Lauf: kionov-plan 1714 bestanden, kein Fehler, 70 übersprungen, dazu aufmasskern 56, bildkern 18, geometriekern 50 und die 25 Tests von `ansicht3d`. Die Fensterprobe zeigte je 35 Ansichten in 1440, 1280, 1024 und 720 Pixel Breite, alle Bilder wurden gesichtet. Die Praxisprüfung durch den Nutzer und die fachlichen Gegenproben stehen aus.

- **Austausch** · [IFC4 und IFC4.3](Test/IFC-09/Schemata.md), [BCF](Test/IFC-11/BCF.md), [IDS](Test/IFC-12/IDS.md) und die [Rückgabe aus Blender](Test/CAD-12/Blender-Rueckgabe.md).
- **Bestand** · [Bauteilkandidaten aus dem Scan](Test/AUF-15/Kandidaten.md) und [Prüfung im Modell](Test/KI-09/Bestandspruefung.md). Die Prüfung verwendet die neuen Kandidaten noch nicht. [BIM-18](Test/BIM-18/Bestand.md) erhielt die Zahlen der Gesamtläufe und neue Bilder.
- **Bauteile** · [Fassade](Test/BIM-15/Fassade.md) und [Fensteranschluss](Test/DET-02/Anschluss.md).
- **Fachrechnungen** · [Elektro](Test/ELT-04/Verteilung.md), [Luftmengen](Test/LUE-03/Luftmengen.md), [Trinkwasser](Test/SAN-01/Trinkwasser.md), [Dachentwässerung](Test/REG-01/Dachentwaesserung.md), [Brandabschnitte](Test/BRA-01/Brandabschnitte.md) und [Bewegungsflächen](Test/BAA-01/Bewegungsflaechen.md).
- **Grundlagen** · [Regelprofile](Test/EUR-03/Regelprofile.md) und [Fachmodelle](Test/KOD-02/Fachmodelle.md).
- **3D-Ansicht** · Das eigene 3D-Fenster übernimmt jetzt auch Öffnungsausstattung, Innenausbau, Tragwerk, Teilgeschosse und Fassaden. Der [Speicherbedarf](Test/GPU-03/Pruefbericht.md) des Komplexmodells mit 500.000 Objekten sank von 443,6 auf 286,8 MiB und liegt unter der Grenze von 320 MiB.

Der gemeinsame Lauf fand zwei Programmfehler. Im schräg stehenden Raum hielt die Scan-Suche Balken und Rohre für Raumflächen. An der Kante von Lufträumen fehlten in 3D die Seiten des Bodenaufbaus. Beide sind behoben und durch Tests abgedeckt.

Die Fensterprobe zeigte zwei Mängel der KI-Auswahl: Beim ersten Start blieb das Fenster hinter „KI und Konto“ schwarz, und ohne gespeicherte Einstellung verdeckte der Dialog alle Probebilder. Dieser Lauf verwendete dafür einen eigenen Einstellungsordner. Beides ist im folgenden Eintrag zu KI-07 behoben.

### 23. Dezember 2026 · KI-07 · Erster Start und Fensterprobe

Auf dem Zweig `dietnar/charming-morse-432896`, zusammengeführt mit `1647dc5`. Betroffen sind `src/bedienung.rs`, `src/fensterprobe.rs`, `src/main.rs` und `src/konto`. Hinter dem Dialog des ersten Starts steht jetzt der Einstieg, Eingaben erreichen nur den Dialog. Die Fensterprobe läuft ohne KI und ohne Zugriff auf Einstellungen oder Konten des Rechners. Sie enthält die neue Ansicht „Erststart“ und meldet einen Fehler, wenn der Kontodialog ein anderes Bild verdeckt. Tests, Programmstart und Fensterprobe in vier Breiten stehen im [Prüfstand](Test/KI-05/Astra.md#erster-start-und-fensterprobe-am-23-dezember-2026). KI-07 bleibt in Prüfung, weil die persönliche Anmeldung und ein echter Modellserver offen sind.

### 21. Dezember 2026 · GPU-01 und GPU-03 · Gemeinsame 3D-Ansicht

Die Produktkoordination betreut `feature/gpu-01-ansicht3d` auf Basis `e37726a`. Kamera, CPU-Rasterung und die gemeinsamen WGPU-Bausteine in `src/raum.rs` und `src/raum/` verwenden `kionov-ansicht3d`. Der CAD-Arbeitsplatz behält seine eigenen Zeichenschritte. Der [Vergleich mit den Fachprogrammen](Test/GPU-01/Ansicht3D.md) verwendet das Abbild aus `src/modellkern/fachansicht.rs`, das synthetische Referenzhaus und die Auswahl im zweiten Geschoss. Die bestehenden Paketstände bleiben erhalten.

### 20. Dezember 2026 · Sechster Lauf · Holzbalkendecke, Dachrand, IFC2x3, Bestand und Großmodelle

Neun Sitzungen arbeiteten parallel auf `main`. Ein Zwischenstand mit BIM-04, BIM-14, BIM-21, IFC-08 und BIM-18 wurde auf einer sauberen Kopie geprüft und als `b80710d` gesichert (kionov-plan 1397 bestanden). Der Endstand `ff9d520` lief im Release-Profil mit kionov-plan 1413 bestanden, kein Fehler, 68 übersprungen, dazu aufmasskern 46, bildkern 18 und geometriekern 50. Release-Build und Fensterprobe ab Schritt 197 mit 1440, 1280, 1024 und 720 Pixeln Breite liefen fehlerfrei. Die Praxisprüfung durch den Nutzer steht bei allen Paketen aus.

- **BIM-04** · [Holzbalkendecke](Test/BIM-04/Holzbalkendecke.md) · Holzbalkendecke als Geschossplatte mit Balkenlage, Randbohle und Auflagern, Schnitt quer und längs, 3D, Mengen und Inspektor. Wechsel an Treppenloch, Luftraum und Rücksprung. Offen: Wechsel an schrägen und L-förmigen Kanten, doppelte Wechselträger, Auflager über Innenwänden im Schichtmodell, Decke im Einzelwanddetail, Kontur des Hohlraums.
- **BIM-21** · [Schnitt](Test/BIM-21/Schnitt.md) · Dachrand im Schichtenmodell bis OK Dachplatte, Dach im Schnitt in den Schichten des Dachtyps statt als Block, Bruchlinie am Ende der Schnittlinie, Detailverweise als nummerierte Kreise. Offen: Traufe und Attika ohne eigene Regel, lotrecht gemessene Dachdicke.
- **BIM-14** · [Öffnung](Test/BIM-14/Oeffnung.md) · Strg+D übernimmt bei der Gruppenkopie die Ausstattung. Bogenwand und Anlauf für Öffnungen liegen noch ungeprüft im Arbeitsbaum.
- **BIM-17** · [Innenausbau](Test/BIM-17/Innenausbau.md) · Zweiter Durchgang mit freien Bereichen, Ecken ohne Kerbe, Fensterlaibungen und ohne doppelten Putz, siehe Eintrag darunter.
- **DET-01** · [Detailauftrag](Test/DET-01/Detailauftrag.md) · Agentenkanal und Hintergrundbearbeitung nach dem Register. Fensteranschlüsse kennen Wand und Versatz zur Wandachse. Verschieben entlang der Wand erzeugt weiter keinen Auftrag.
- **UX-06** · [Oberfläche](Test/UX-06/Oberflaeche.md) · Die Vorschlagskarte zeigt nur geänderte Werte, auch Wort für Wort, und bietet „Auftrag ändern …“. Offen: eigene Markierung in 3D, Eingabefeld der Sprachbegleitung.
- **IFC-08** · [IFC2x3](Test/IFC-08/Liesmich.md) · Fuß, Zoll, Yard und US-Fuß als umgerechnete Einheiten mit Faktorprüfung, getrennter Lesebericht für Einheiten, Platzierungen, Hierarchie, gebundene Öffnungen und Nicht-Unterstütztes. Ein synthetisches Gebäude in Fuß mit sechs Platzierungsebenen stimmt mit einer unabhängigen Rechnung auf 0,05 mm überein. Offen: Fremdexport aus Revit oder Allplan, Ladezeit beim Büropark.
- **BIM-18** · [Bestand](Test/BIM-18/Bestand.md) · Wandbefund mit Schiefstellung und Nischen, Schäden mit Ort, Kategorie, Quelle, Datum und Stand. Eine begradigte Neubauvariante ändert den Befund nicht.
- **QA-05** · [Prüfbericht](Test/QA-05/Pruefbericht.md) · Messmodus `--qa05` über Wohnhaus, Büropark, Komplex und 100 Millionen Punkte bei paralleler KI und Rekonstruktion, 70 Minuten bei voller CPU-Last durch Parallelsitzungen. Erfüllt: 60,2 Bilder/s im Median, Eingabe p95 39,9 ms. Verfehlt: Bildzeit p95 25,4 ms, Ansichtenwechsel bis 1,6 s, Rückkehr in 3D beim Büropark bis 15 s. Der Komplex braucht 443,6 MiB GPU-Szene bei einer Grenze von 320 MiB und fällt auf die CPU zurück, in GPU-03 lief er noch auf der GPU. Abnahme nicht belegt, der Status bleibt Geplant, weil höchstens drei Pakete aktiv sein dürfen.

### 20. Dezember 2026 · BIM-04, DET-01 und BIM-17 · Randbeton, Detailauftrag und Innenausbau

Drei Sitzungen arbeiteten parallel auf `main`. Gemeinsamer Release-Lauf: kionov-plan 1373 bestanden, kein Fehler, 68 übersprungen, dazu aufmasskern 46, bildkern 18 und geometriekern 50. Die Fensterprobe ab Schritt 197 lief mit 1440, 1280, 1024 und 720 Pixeln Breite. Die Praxisprüfung durch den Nutzer steht bei allen drei Paketen aus.

- **BIM-04** · [Deckenrand](Test/BIM-04/Deckenrand.md) · Der Randbeton endet jetzt an der Oberkante Rohdecke, der Wandkern steht vor der Plattenkante auf der Rohdecke. Der schmale Betonsteg aus dem BIM-21-Schnitt ist weg (`Test/BIM-04/Vergleich-Steg.png`). Schnitt, 3D und Mengen folgen demselben Modell.
- **DET-01** · [Detailauftrag](Test/DET-01/Detailauftrag.md) · Geänderte Anschlüsse werden vorgemerkt, Vorschläge sind an ihre Ausgangsrevision gebunden. Zwei rasche Änderungen und eine Rücknahme liefern höchstens einen aktuellen Vorschlag. Zweiter Durchgang: Der Agent sieht die vorgemerkten Anschlüsse und liefert über dieselbe Fachoperation, gebunden an den Ausgangsstand. Die Hintergrundbearbeitung folgt dem Register. Die Fensterprobe räumt den Agentenzustand selbst auf. Offen: Praxistest und externer Agentenkanal.
- **BIM-17** · [Innenausbau](Test/BIM-17/Innenausbau.md) · Fußbodenaufbauten sowie Wand- und Deckenbekleidungen je Raum oder festgehaltenem Bereich, Einstieg über Rechtsklick in den Raum. Die Aufbauten erscheinen in Grundriss, Schnitt, 3D und Mengen. Hand und Agent nutzen dieselbe Fachoperation. Zweiter Durchgang: freie Bereiche als Zeichenwerkzeug, Bekleidung ohne Kerbe an vorspringenden Ecken, Fensterlaibungen mit Abschluss an Seiten, Sturz und Brüstung, Übernahme des Innenputzes aus dem Wandtyp statt doppeltem Putz, Schnitt auch im eingeschossigen Haus. Offen: Möbelkonflikte, Laufwege, Herstellerdaten und Praxistest.

### 19. Dezember 2026 · BIM-21 und zweiter Durchgang · Schnitt durch Wand und Decke

Anlass war ein Schnitt durch Außenwand und Geschossdecke, den der Nutzer als darstellerisch und modelltechnisch unbrauchbar bewertet hat. Sechs Sitzungen arbeiteten parallel auf `main`. Gemeinsamer Release-Lauf: 1469 Tests bestanden, kein Fehler, 68 übersprungen. Die Fensterprobe lief mit 1440, 1280, 1024 und 720 Pixeln Breite. Die Praxisprüfung durch den Nutzer steht bei allen Paketen aus.

- **BIM-21** · [Schnitt](Test/BIM-21/Schnitt.md) · `src/schnittbild/wanddecke.rs`. Das Schichtmodell aus BIM-04 war weitgehend richtig, der Schnitt zeichnete aber jedes Teil einzeln mit eigenem Rahmen und eigener Schraffur. Jetzt laufen Wand und Dämmung über die Geschosse durch, nur die Kante gegen Luft ist kräftig, Schichtgrenzen sind dünn, der Estrich endet an der Wandinnenseite, Stahlbeton ist kreuzschraffiert. Offen: Randbeton bis OK Fertigfußboden erzeugt einen schmalen Steg unter dem Wandkern (Modellfehler aus BIM-04), Holzbalkendecke als Geschossplatte fehlt, Dachrand ohne Abschluss, Abbruchkante als Bruchlinie, Stahlbetonsignatur mit Bürovorlage abgleichen.
- **BIM-14** · Rahmenprofile im Schnitt nicht mehr doppelt, Profil und Fensterbank mit mittlerer Linie. Kopien übernehmen die Ausstattung, „Tür hier einsetzen“ beachtet den Anschlag, Fuge und Stulp in 3D, Wandformen aus BIM-10, Abgleich mit DIN 1356-1.
- **BIM-16** · Mindestauftritt nach DIN 18065 mit Anzeige, verzogene Stufen, waagrechte Podestwange, Treppe endet auf einem Teilgeschoss im Geschoss darüber. Offen: Teilgeschoss im selben Geschoss, Läufe hinter der Schnittebene, Rampen, Schächte und Aufzüge.
- **BIM-11** · Geschossplatte unter Luftraum offen, Taste Q, Auswahl und Griffe, Konturen folgen Wänden. Zwei beim Teil-Commit verrutschte Stellen korrigiert und mit Tests gesichert: Höhenkote im Schnitt je Stütze vervielfacht, Luftraum öffnete nur die oberste Geschossplatte.
- **UX-05** · Wandtypen im Startzustand, Umschalt+Bild auf für ein neues Geschoss, Bild auf und ab zum Wechseln, N und C schalten Werkzeugmodi, Tab öffnet die Höhe vor dem ersten Punkt, T,T und F,F öffnen die Typliste.
- **UX-06** · „KI parallel“ heißt jetzt „Details beim Zeichnen ausarbeiten“ und liegt im Agentenmenü. Gespräch und Agentenvermerk werden im Projekt gespeichert, Vorschläge erscheinen im Schnitt, die Karte klappt alle Bauteile auf, die Infoleiste zeigt einen Pfeil, wenn sie weiterläuft.

Lehre aus dem Lauf: Teil-Commits mit `--unidiff-zero` verschieben Zeilen, wenn fremde Änderungen davor liegen. Eigene Hunks nur mit Kontextzeilen übernehmen.

### 18. Dezember 2026 · UX-05, UX-06, BIM-11, BIM-14 und BIM-16 · Oberfläche, Agent und Bauteile

Fünf Sitzungen arbeiteten parallel direkt auf `main`. Gemeinsamer Release-Lauf: 1443 Tests bestanden, kein Fehler, 68 übersprungen. Die Fensterprobe lief mit 1440, 1280, 1024 und 720 Pixeln Breite. Während des Laufs war das Laufwerk voll. Ein Schreibversuch leerte dabei `src/rahmen/palette.rs`, die Datei wurde aus dem eingecheckten Stand wiederhergestellt. Gebaut wird seitdem nur im Release-Profil. Die Bedienung im Alltag und die fachliche Abnahme stehen bei allen Paketen aus.

- **UX-06** · [Oberfläche](Test/UX-06/Oberflaeche.md) · `src/rahmen/agent.rs`, `src/inspektor.rs`. Der Agent ist ein Panel rechts mit Gesprächsverlauf, Bezug zur Auswahl, Schnellbefehlen und Vorschlagskarte mit Vorher und Nachher. Annehmen ist ein Rücknahmeschritt mit Vermerk „Agent“. Eigenschaften als Tabelle ohne „Anwenden“, seltene Befehle im Menü „…“. Bei 720 px öffnet der Werkzeugname die Palette. Behoben: Hinweise verdeckten Dialogknöpfe. Offen: keine Vorschau im Schnitt, Gespräch und Vermerk werden nicht gespeichert, „KI parallel“ ist unerklärt, die Infoleiste scrollt bei 720 px ohne Hinweis.
- **UX-05** · [Bedienrunde](Test/UX-05/Bedienrunde.md) · `src/interaktion/handhaus.rs`. Bedientest zeichnet ein Haus nur über Kurzbefehle. Höhe am Zeiger, Grundtypen im neuen Blatt, Stützentypen über die Leertaste, gemeinsames Beenden der Werkzeuge. Offen: kein Kurzbefehl für Geschosswechsel, Werkzeugmodi nur in der Infoleiste, der Startzustand des Beispiels zeigt Wände ohne Typ.
- **BIM-14** · [Öffnung](Test/BIM-14/Oeffnung.md) · `src/oeffnung/`. Bauart, Anschlag, Teilung, Rahmen und Verschattung. Nach einer Breitenänderung stimmen Wandaussparung, Maße, Verschattung und Bestellliste überein. Die Leertaste spiegelt bei Tür und Fenster den Anschlag. Offen: Symbol gegen DIN 1356 prüfen, IFC, Wandformen aus BIM-10, Duplizieren übernimmt die Ausstattung nicht.
- **BIM-11** · [Split-Level](Test/BIM-11/Splitlevel.md) · `src/teilgeschoss/`. Teilgeschoss mit Höhenversatz, Luftraum und Rücksprung. Mehrschichtdecken werden ausgeschnitten, Flächen zählen nur über einem Boden. Offen: Die Geschossplatte wird nicht ausgeschnitten, Treppen enden noch nicht auf einem Teilgeschoss, kein Paletteneintrag.
- **BIM-16** · [Treppe](Test/BIM-16/Treppe.md). L-, U- und gewendelte Treppen stimmen in 3D und Schnitt und stehen in der Tabelle „Treppen“. Bleibt aktiv: Gewendelte Stufen laufen innen auf 0 cm Auftritt zusammen und erfüllen DIN 18065 nicht, dafür braucht es verzogene Stufen. Rampen, Schächte und Aufzüge fehlen.

### 18. Dezember 2026 · BIM-12, BIM-13, BIM-16, CAD-13 und CAD-14 · Werkzeuge der Palette

Fünf Werkzeuge wurden parallel direkt auf `main` umgesetzt. Damit ist kein Eintrag der Palette mehr gesperrt. Jedes Werkzeug hat einen Kurzbefehl, Eingabe am Zeiger, Typwahl in der Infoleiste und ein Rechtsklickmenü. Alle Änderungen laufen über eine Fachoperation mit Rücknahme, die auch ein Agent als JSON nutzen kann. Gemeinsamer Release-Lauf: 1402 Tests bestanden, kein Fehler, 68 übersprungen. Die Fensterprobe lief mit 1440, 1024 und 720 Pixeln Breite. Die Navigation startet im Grundriss eingeklappt (UX-03). Die Bedienung im Alltag und die fachliche Abnahme stehen bei allen noch aus.

- **BIM-12** · [Decken](Test/BIM-12/Decken.md) · Taste N. Kontur als Rechteck, Polygon oder Raum per Klick, Öffnungen durch alle oder einzelne Schichten, Randstreifen, Anzeige in Grundriss, 3D, Schnitt und Mengen. Die Geschossplatte bleibt erhalten, „Aus Geschossplatte“ übernimmt ihren Umriss. Offen: Griffe an Ecken, freie Gefällerichtung, Nachführen bei verschobener Wand, Wahl in 3D.
- **BIM-13** · [Dach](Test/BIM-13/Dach.md) · Taste U. Flach-, Pult-, Sattel-, Walm- und kombinierte Dächer aus Dachteilen mit Kantenrollen, daraus Grat, Kehle und First. Gauben, Abläufe mit Teilflächen, Wandanschluss über BIM-10. Offen: Giebelwände über den First, Gauben nur an achsparallelen Traufen, schräge Grundrisse nur als Flach- oder Pultdach.
- **BIM-16** · [Treppe](Test/BIM-16/Treppe.md) · Taste G. Gerade, L- und U-Treppen mit Podest sowie gewendelte Läufe, Deckenöffnung über BIM-12, Kopfhöhenprüfung nach Deckenänderung, Geländer an freien Seiten. Bleibt aktiv: 3D und Schnitt zeichnen Formtreppen noch als gerade Läufe, die Mengen fehlen in der Tabelle, der Mindestauftritt der Wendelstufen wird nicht geprüft.
- **CAD-13** · [Stützen und Träger](Test/CAD-13/Stuetze.md) · Taste C. Einzelstütze mit Fang, Raster n × m, Träger von Stütze zu Stütze unter der Decke. Typen für Stahlbeton, Stahl und Holz, Anzeige in Grundriss, 3D, Schnitt, eigener Mengentabelle und IFC. Offen: Ziehen mit der Maus, Verschneidung mit Wand und Decke, Baustahl in der Bauteilbibliothek, Abnahme durch die Tragwerksplanung.
- **CAD-14** · [Text](Test/CAD-14/Text.md) · Taste X. Text direkt im Plan, Größe in Papier-mm, Rahmen, Hinweislinie und verknüpfte Beschriftung für Wand, Öffnung und Raum. Ausgabe im Planblatt und PDF. Offen: Umnummerieren beim Einfügen von Geschossen, Druck auf Papier, leichte Breitenunterschiede zwischen Bildschirm- und PDF-Schrift.

### 18. Dezember 2026 · UX-03, UX-04, BIM-10, BIM-12, ENT-02 und RECH-01 · Paralleler Lauf auf main

Sechs Pakete wurden parallel direkt auf `main` umgesetzt und gemeinsam geprüft. Die Fachlogik ist jeweils mit Unit-Tests abgesichert. Die Bedienung im Alltag steht bei allen noch aus. Gemeinsamer Release-Lauf auf `main`: 1344 Tests bestanden, kein Fehler, 68 übersprungen. Die Fensterprobe lief mit 1440, 1024 und 720 Pixeln Breite. Dabei behoben: Der neue Rahmen verschob Raumbeschriftungen im Möbeleditor, und bei 720 Pixeln brach die Typwahl in der Infoleiste um und verkleinerte die Zeichenfläche. Ein älterer Treppentest erwartete noch die Ablehnung deckungsgleicher Läufe, die seit H1 zulässig sind.

- **UX-03** · [Arbeitsoberfläche](Test/UX-03/Arbeitsoberflaeche.md) · `src/rahmen/`. Werkzeugpalette, Projektbrowser, Infoleiste und Reiter ersetzen die Fachmenüs. Stütze und Text sind gesperrt, bis es Fachoperationen gibt. Decke und Dach öffnen noch denselben Editor. Unter 860 px entfällt die Palette.
- **UX-04** · [Typwahl](Test/UX-04/Typwahl.md) · `src/typwahl/`. Typ beim Zeichnen wählen und am Bauteil wechseln, mit Leertaste, Infoleiste und Rechtsklick. Offen sind Decke und Dach, die Unterkante mit Versatz, die Höhe am Zeiger und die versetzte Vorschau.
- **BIM-10** · [Abnahme](Test/BIM-10/Abnahme.md) · `src/baukoerper/wandform/`. Bogen, Anlauf, variable Dicke und Höhe, Dachanschluss, Materialwechsel und schräge Laibung über eine gemeinsame Fachoperation mit Rücknahme. Mengen beider Seiten getrennt. Vorbehalte: 3D-Bild, Schnittbild und IFC nutzen die Wandform noch nicht. Es gibt noch keinen Bedienweg und keinen Test über den Typdialog.
- **BIM-12** · [Decken](Test/BIM-12/Decken.md) · `src/platte/decke/`. Schichtaufbau, Gefälle, freie Öffnungen und Randanschlüsse je Schicht. Bleibt aktiv, bis Eingabe, Ansicht, Schnitt, Mengen und die bisherige Geschossplatte angeschlossen sind.
- **ENT-02** · [Grundstück](Test/ENT-02/Grundstueck.md) · `src/grundstueck/`. Import von GeoJSON, DXF, GML und lokalen OSM-Dateien ohne Netzabruf, Bezugssysteme mit Prüfung, Kontrollstrecke und Grenzübertritt. Offen sind Kartenbild, DXF-Bögen, Gauß-Boaga ohne amtliche Gitter und die Anbindung an die Grundstückswahl in ENT-01.
- **RECH-01** · [Rechenstand](Test/RECH-01/Rechenstand.md) · `src/rechnung/`. Rechenmodell mit Herkunft, Einheiten, Methode und Regelversion, gezielter Invalidierung und reproduzierbaren Läufen. Hülle und Anschlüsse rechnen bitgleich weiter. Offen sind die Speicherung im Planformat, die Anzeige in der Oberfläche und weitere Verbraucher. Die ENE-03-Vorarbeit ist im Bericht eingeordnet.

### 17. Dezember 2026 · ENT-01 und BIM-10 · H1 über drei Geschosse

Der eigene [Hausfall H1](Test/ENT-01/Moebel.md) verbindet Raumprogramm, deckungsgleiche gerade Treppenläufe, Plattenöffnungen, Einrichtung, Küchenumbau und benannten Treppenschnitt. Die allgemeinen Möbelwerkzeuge können fehlende Möbel über alle Geschosse in einem Schritt ergänzen. `src/moebel/planung/wohnhaus.rs` verwendet dieselben Stellflächen wie das Einzelgeschoss, berücksichtigt die Erreichbarkeit und behält die aktive Ebene bei. `src/raumdaten.rs` setzt ausschließlich im synthetischen H1 das ergänzende Raumprogramm. `src/treppe.rs` und `src/moebel/planung/wege.rs` prüfen Laufüberlagerung und Zugänge.

Die Treppen sind geometrische Entwürfe. Tragwerk, Unterkonstruktion, Geländer, Öffnungssicherung, Fensteranschlüsse, Tageslicht und die fachliche Prüfung der Erschließung bleiben offen.

### 17. Dezember 2026 · BIM-10 und ENT-01 · Belagswechsel an der Küchentür

Die 120-mm-Innenwand bekommt einen eigenen lokalen Detailauftrag. `src/platte/boden/schwelle.rs` liest die beiden Raumbeläge am Durchgang und bindet den Auftrag an das konkrete Türblatt, die Wand und den Projektstand. Die KI wählt aus drei Profilen und einem Prüfpunkt oder lässt die Entscheidung offen. Der Rust-Kern schneidet die Deckfläche im Bodenmodell zu. Die Teilflächen speisen 3D und Mengenermittlung. Handwahl, automatische Ausarbeitung und Rücknahme verwenden dieselben Projektobjekte.

Der Modus wird pro Tür ausdrücklich aktiviert. Der Agent arbeitet im Hintergrund, ohne Daten an einen externen Dienst zu senden. [Bedienung und Grenzen](Test/ENT-01/Moebel.md). Offen sind Höhenversätze, mehrere Türen je Wand, Befestigung, Profilquerschnitte unterhalb der Deckfläche und die werkstoffbezogene Freigabe.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Kühlschrank nach dem Türumbau versorgen

Der Küchenentwurf verbindet den umgestellten Kühlschrank mit dem vorhandenen Verteiler im selben Raum. Die Steckdose gehört zur Möbelkennung und zu ihrer Rückwand. Eigene Steigleitung, obere Strecke und Abgang bleiben als einzelne Netzobjekte bearbeitbar. Die Küche hat weiter eine separate Steckdose für die Gerätenische. Menü, lokaler Auftrag und Türplanung nutzen `src/netze/wand/kuehlschrank.rs`. Die Einrichtung in `src/moebel/planung/nachfuehren.rs` aktualisiert gebundene Abgänge bei automatischer Umstellung. [Direktstart und Prüffall](Test/ENT-01/Moebel.md).

Offen sind der konkrete Anschlusswert, die fachliche Dimensionierung, Installationszonen, Zugänglichkeit hinter dem Gerät und die Koordination der Trasse mit der übrigen Haustechnik. Ein Entwurf mit mehreren möglichen Verteilern benötigt eine manuelle Zuordnung.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Küchentür mit Umplanung im eingerichteten EG

Der Türfall nutzt jetzt auch die eingerichtete Küchenwand. Die gemeinsame Operation in `src/moebel/planung/kuechentuer.rs` ermittelt den Platzbedarf am Spülenende. Sie verbindet die Änderung des Auszugsmoduls in `src/moebel/werkstatt.rs` mit der Anschlussverschiebung in `src/netze/wand/spuele.rs`. Menü und lokale Befehle verwenden dieselbe Operation. [Referenzfall und Grenzen](Test/ENT-01/Moebel.md). Offen bleiben freie Türpositionen, die Versorgung des umgestellten Kühlschranks und die fachliche Freigabe.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Innenfenster an der eingerichteten Küchenwand

Wand 9 im EG erhält auf Wunsch ein Innenfenster mit Rahmen, Brüstung und eigenem Sturz. Über das Anschlussmenü oder einen lokalen Auftrag lassen sich die Maße ändern und der Schnitt auf das Fenster legen. Beim Wandversatz bleiben Öffnung und Sturz Teil der Wand. Die Schichtmengen weisen den Sturzbereich separat aus. Ein verlorenes Auflager verhindert die Änderung. Die 90-cm-Tür bleibt ein eigener Grundrissfall. Für sie müsste die Zeile mit Kühlschrank anders angeordnet werden.

Umsetzung in `src/flaeche/teilung/innenfenster.rs`, `src/schichten.rs`, `src/schichten/kopf.rs`, `src/moebel/werkstatt/kueche.rs` und der Leitungskoordination. [Hanghaus und Bedienfolge](Test/ENT-01/Moebel.md). Offen bleiben freie Positionierung relativ zu einzelnen Schränken, Beschläge, Öffnungsflügel und fachliche Sturzbemessung.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Anschlusskonflikte bei fixierter Küchenzeile

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Modulprüfung](src/netze/wand/modul.rs) · [Gemeinsamer Modellstand](src/app.rs) · [Prüffall](Test/ENT-01/Moebel.md#fixierte-küche-und-versetzte-anschlüsse)

Der raumbezogene Wandauftrag prüft den gemeinsamen Endstand von Möbeln und Leitungen vor der Übernahme. Beim manuellen Versatz bleiben Abweichungen zwischen Gerätesteckdose, Spülenanschlüssen und dem zugehörigen Möbel im Schnitt, im Anschlussmenü und im Netz sichtbar. Die Warnungen ergeben sich auch nach Wiederöffnen aus der Geometrie. Offen sind die physische Hülle des Gerätesteckers, Anschlussschläuche und eine fachliche Bewertung von Toleranzen.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Anschlusswahl im geteilten Plan

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Bedienung](src/flaeche/teilung/anschluss.rs) · [Schnittmarken](src/schnittplan.rs) · [Prüffall](Test/ENT-01/Moebel.md#anschlusswahl-im-geteilten-plan)

In der geteilten Ansicht wechselt das Menü über dem Grundriss zwischen den Anschlüssen der ausgewählten Wand. Ohne Auswahl gilt die mit A–A verknüpfte Wand des aktiven Geschosses. Dieselbe Auswahl ist per lokalem Textauftrag möglich. Die Darstellung der Schnittmarken passt sich dem sichtbaren Planfeld an. Die Schnittgeometrie bleibt unverändert. Offen sind weitere Sprachen und die praktische Erprobung bei hohen Skalierungsfaktoren.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Rohrkörper und anschlussgebundene Schnitte

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Rohrkörper](src/netze/rohr.rs) · [Schnittbezug](src/querschnitt/bezug.rs) · [Prüffall](Test/ENT-01/Moebel.md#rohrkörper-und-schnittwahl)

Die Sanitärstrecken verwenden in der 3D-Szene und im Schnitt dieselbe geschlossene Außenkontur. Beim Versetzen der Wand werden Öffnungen auch gegen die Breite wandgebundener Sanitärstrecken geprüft. An einer Wand mit Anschlüssen lässt sich der Querschnitt direkt auf die Steckdose oder die Entnahmestelle legen. Die Verknüpfung gilt auch für gespeicherte Schnitte. Formstücke, Dämmung, Rohrwand, Gewerkeabstände, Deckendurchführungen und die Bemessung der Leitungen bleiben offen.

### 17. Dezember 2026 · ENT-01 · Spüle und Leitungen beim Wandversatz

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Netz und Modulbezug](src/netze/wand/spuele.rs) · [Schnitt](src/netze/schnitt.rs) · [Hanghaus](Test/ENT-01/Moebel.md#spüle-und-leitungsachsen)

Der lokale Auftrag „Spüle anschließen“ und die gleichnamige Wandaktion erzeugen einen gemeinsamen Entwurf aus dem Spülenschrank und zwei freien Übergabepunkten. Die Anschlüsse bleiben bei Wandversatz an der Wand. Die Stellplatzsuche berücksichtigt die Lage der Auslässe im Modul. Im Bericht erscheinen geänderte Leitungslängen und das Gefälle der Ablaufstrecke. Der Schnitt unterscheidet Elektro, Trinkwasser und Abwasser. Warmwasser, Rohrhüllen, Siphon, Schlitze, freie Trassenwahl, Bemessung und Ausführungsprüfung sind offen.

### 17. Dezember 2026 · ENT-01 · Küchenzeile an der Installationswand

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Positionierung](src/moebel/planung/kuechenwand.rs) · [Wandversatz](src/moebel/planung/nachfuehren.rs) · [Prüffall](Test/ENT-01/Moebel.md#küchenzeile-an-der-steckdose)

Im Hanghaus stehen die parametrische Zeile und der Kühlschrank jetzt gemeinsam an der Küchenwand. Bei 400 mm Wandversatz wandern beide mit. Die Suche prüft die tatsächliche Gerätenische, die Rückfuge, die Stellflächen und die Zugänge. Wandaktion und lokaler Textauftrag verwenden dieselbe Ausrichtung. Offen bleiben die explizite Wahl zwischen mehreren Anschlüssen, die räumliche Hülle des Gerätesteckers sowie Wasser und Abwasser.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Schichtanschlüsse an der Küchenwand

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Schichtprüfung](src/platte/boden/auflage/innen.rs) · [Gemeinsame Änderung](src/app.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Die 120 mm dicke Küchenwand verwendet im Beispiel eine gespeicherte Innenwand mit zwei Putzlagen und einem Mauerwerkskern aus der lokalen Beispielbibliothek. Die Einzelverschiebung prüft die Deckung der Schichten am Wandkopf und am Fuß. Der lokale Agent prüft Einrichtung und Anschlüsse parallel, bevor die Änderung gemeinsam in den Verlauf kommt. Offen sind die freie Ausbildung der Kopffuge, die konstruktive Befestigung, die Behandlung von Gruppenverschiebungen und eine fachliche Freigabe.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Gemeinsamer Küchenquerschnitt

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Leitungsachsen](src/netze/schnitt.rs) · [Möbel](src/schnittbild/einrichtung.rs) · [Schnittausgabe](src/schnittbild/leitungen.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Der Hanghaus-Einstieg zeigt Grundriss und Schnitt durch die Küchenwand nebeneinander. Arbeitsschnitt und Planausgabe nutzen die Schnittkanten der 3D-Möbel und das elektrische Netz. Ein Klick auf einen elektrischen Knoten im geteilten Schnitt öffnet den Netzeditor. Offen bleiben die konstruktive Durchführung durch einzelne Schichten, physische Leitungsquerschnitte, automatische Umwege und die gemeinsame Bearbeitung weiterer Gewerke.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Leitung über zwei Bögen

Der [Netzeditor](src/netze/dialog.rs) zeigt für deckungsgleiche Punkte getrennte Höhen. Die Auswahl wechselt per Klick auf die gemeinsame Position oder direkt über die Höhe.

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Wandbindung](src/netze/wand.rs) · [Prüfung](src/netze/wand/tests.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Elektrische Bögen können an einer Wandseite sitzen. Im Hanghaus folgen zwei Bögen und die Steckdose der Trennwand. Beim Versatz ändern sich Zulauf und Gesamtlänge im manuellen und im lokalen Agentenablauf. Die Prüfung umfasst die Leitungsachse zwischen gebundenen Punkten derselben Wand, Öffnungen und das Überholen des festen Gegenpunkts beim rechtwinkligen Zulauf. Offen bleiben der Platzbedarf der realen Leitung, Schichten, automatische Umwege und der gemeinsame Schnitt.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Raumbezogene Beläge

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Flächen und Materialien](src/platte/boden/belag.rs) · [3D](src/raum/boden.rs) · [Mengen](src/mengen.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Die detaillierte 3D-Ansicht und die Materialliste teilen die Belagsfläche gemäß Raumbuch auf. Beim Wandversatz zeigen die manuelle Rückmeldung und der lokale Auftrag die Mengenänderung je Belag. Offen bleiben individuell versetzbare Schwellen, unterschiedliche Belagdicken je Raum, Produkttexturen und die Kontrolle auf der Ziel-GPU.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Boden und Wandkopf beim Wandversatz

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Flächenvergleich](src/platte/boden/versatz.rs) · [Prüffall](Test/ENT-01/Moebel.md)

Der Einzelversatz zeigt die hinzukommenden und entfallenden Flächen für Belag und Unterbau sowie den Höhenbezug am Wandkopf. Das Hanghaus prüft beide Schnittkanten, die Türöffnung und zwei Wandfußvarianten. Offen bleiben der Vergleich großer Geschosse im Hintergrund, die Zuordnung unterschiedlicher Raumoberflächen und der konstruktive Schichtanschluss am Wandkopf.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Anschlüsse an der Küchenwand

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Wandbindung](src/netze/wand.rs) · [Prüfung](src/netze/wand/tests.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Steckdosen und Schalter lassen sich im Netzeditor an eine Wandseite binden. Bei einer Wandänderung aktualisiert das Netz die Anschlussposition und die Längen der daran angeschlossenen Strecken. Der lokale Auftrag meldet die Änderung der Leitungslänge. Der nächste Prüfschritt betrifft die Wegeführung mit mehreren Bögen, Schichtgrenzen und die gemeinsame Darstellung im Schnitt.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Trennwand über zwei Räume verschieben

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Lokaler Auftrag](src/begleitung/gespraech/raumbezug/versatz.rs) · [Vergleich mit Handbearbeitung](src/begleitung/gespraech/raumbezug/tests.rs) · [Prüfbericht](Test/ENT-01/Moebel.md)

Die Trennwand zwischen Küche und Wohnen lässt sich über Raumnamen, Maß und Zielraum verschieben. Die Rückmeldung zeigt beide Raumflächen vor und nach der Änderung. Ein automatisch platzierter Kühlschrank kann entlang der bewegten Wand ausweichen. Als Nächstes folgen die Fachanschlüsse und die Prüfung der Schichtgrenzen am versetzten Wandfuß und Wandkopf.

### 17. Dezember 2026 · ENT-01 und BIM-10 · Küchenwand um 40 cm versetzen

Codex · `feature/ent-01-hanghaus-kuechenwand` · [Möbel nachführen](src/moebel/planung/nachfuehren.rs) · [Hanghaus-Test](src/moebel/tests.rs)

Ziel ist ein durchgängiger Umbau im Wohnhaus am Hang. Zuerst wird die Wand bei automatisch eingerichteter Küche in beide Richtungen verschoben. Die Zeile soll ihren Abstand zur Wand behalten. Fixierte Möbel bleiben stehen. Bei fehlendem Platz wird der Konflikt am betroffenen Möbel ausgewiesen.

Anschließend sind im selben Modell die Schichtanschlüsse an Wänden, Decken und Boden, die Lage von Leitungen und Steckdosen sowie Mengen, Grundrisse, Schnitte und 3D gegenzuprüfen. Die manuelle Bearbeitung und der Agentenauftrag müssen zum gleichen Ergebnis führen. Geschosswechsel, Speichern und Rücknahme gehören zur Abnahme.

### 17. Dezember 2026 · UX-02 · Wandzüge und mittige Öffnungen

CAD NG · Codex · `feature/ux-02-zeichnen-im-plan` baut auf dem damals geprüften [Arbeitsbereich](Test/UX-02/Zeichnen-und-Bereiche.md) auf. UX-02 bleibt in Prüfung.

Der [Inspektor](src/inspektor/zeichnen.rs) zeigt den nächsten Zeichenschritt und aktuelle Maße. Ein Wand- oder Linienzug lässt sich direkt schließen. Im [Kontextmenü](src/kontext.rs) lassen sich Türen und Fenster mittig einsetzen oder nachträglich ausrichten. Referenzfall ist eine 90 cm breite Tür in einer vier Meter langen Innenwand im Wohnhaus am Hang. [Bedienproben](src/interaktion/feldeingabe.rs) und [Prüfstand](Test/UX-02/Zeichnen-und-Bereiche.md).

### 16. Dezember 2026 · UX-02 · Am Zeiger zeichnen und in festen Bereichen arbeiten

Auf `feature/ux-02-arbeitsflaeche` stehen Länge und Winkel beim Zeichnen direkt am Zeiger. [Maßzahlen](src/masszahl.rs) lassen sich im Plan anklicken und ändern, [Rechtsklickmenüs](src/kontext.rs) gibt es im Grundriss und in 3D. Aufmaß, Grundstück, Umbau, Koordination, Analyse, Kosten und Baustelle öffnen als [Arbeitsbereich](src/bereich.rs) neben der Navigation. Offene Eingaben halten den Wechsel an.

Farben, Statuszeile und Menüs folgen dem KIONOV-App-Standard. [Prüfung und offene Punkte](Test/UX-02/Zeichnen-und-Bereiche.md). Einige Fachwerkzeuge öffnen noch als Dialog. UX-02 bleibt in Prüfung.

### 16. Dezember 2026 · ENT-01 · Einzelne Schubladen und Böden einfügen

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Reihen im Modell](src/moebel/assets/reihen.rs) · [Auftrag](src/moebel/assets/auftrag/einzel.rs) · [Prüfung](Test/ENT-01/Moebel.md)

Am H1-Dreitürer kopiert CAD die gezeigte Schublade einschließlich Griff und Auszugsweg direkt darüber. Ein zusätzlicher Regalboden unter Boden 3 verschiebt dessen Nummer auf 4. Sein Rücksprung bleibt erhalten. Der Inspektor, die Bibliothek und der Dialog verwenden dieselbe Änderung. Die beiden Schritte lassen sich beim Weiterzeichnen im OG getrennt zurücknehmen.

### 16. Dezember 2026 · ENT-01 · Rückwände im Schrankmodell

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Teilung](src/moebel/assets/rueckwand.rs) · [Dialog](src/moebel/assets/auftrag/plattenauftrag.rs) · [Prüfung](Test/ENT-01/Moebel.md)

Am H1-Dreitürer ersetzt ein Stoß auf der ersten Trennwand das zu breite Einzelteil durch zwei Platten. Beide übernehmen dieselbe Stoßposition in Modell und Werkstatt. Die Wahl der Stöße und die Belegung mit einem Träger bleiben getrennt. Eine neue Spaltenbreite verschiebt den Stoß. Bei geänderten Maßen das Format erneut prüfen.

### 16. Dezember 2026 · ENT-01 · Offene Träger im Zuschnitt

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Zuordnung](src/moebel/werkstatt/bibliothek.rs) · [Plattenformat](src/moebel/werkstatt/zuschnitt.rs) · [Prüfung](Test/ENT-01/Moebel.md)

Im Zuschnitt können Handwerkzeug und Dialog eine Produktreferenz für passende offene Teile einsetzen. Beim H1-Dreitürer bleiben 35 Teile zugeordnet und die zu breite Rückwand offen. Die fehlende Produktwahl und eine Überschreitung des tatsächlich angesetzten Formats werden getrennt angezeigt. Die Rückwand wird nicht automatisch geteilt.

### 16. Dezember 2026 · ENT-01 · Zuschnitt während der Arbeit im Obergeschoss

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Berechnung und Status](src/moebel/dialog/vorbereitung.rs) · [Aufträge](src/moebel/assets/auftrag/plattenauftrag.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Im H1-Projekt berechnet CAD auf Wunsch lokal die Werkstattkopie mit Plattenaufteilung und offenen Trägern, ohne eine Ansicht zu wechseln. Die Kopie bleibt an den übernommenen Stand des Dreitürers gebunden. Ein geänderter Schrank sperrt das Öffnen, eine neue Wand im OG bleibt unabhängig. Die separate Fertigungsprüfung bleibt offen.

### 16. Dezember 2026 · ENT-01 · Schrankaufteilung spiegeln

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Spalten](src/moebel/assets/spalten.rs) · [Geometrieprüfung](src/moebel/assets/auftrag/spaltentests.rs) · [H1 und Astra](src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) · [Bedienung](Test/ENT-01/Moebel.md)

Spiegelung und gespiegelte Kopien drehen Anschläge um und spiegeln die Griffe je Front. Bei der Spiegelung des ganzen Schranks folgt die Auswahl der bisherigen Spalte. Die 35 Vorlagen werden geschlossen und beim Öffnen geprüft. H1 verbindet eine feste Kopierbreite mit einer italienischen Folgeanweisung während der Arbeit im OG. Herstellerbeschläge und Fertigungsprüfung bleiben offen.

### 16. Dezember 2026 · ENT-01 · Vom Schrank zur Werkstattkopie

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Übernahme](src/moebel/werkstatt/bibliothek.rs) · [Werkstatt](src/moebel/werkstatt/editor.rs) · [Auftrag](src/moebel/assets/auftrag/plattenauftrag.rs) · [Hanghaus](Test/ENT-01/Moebel.md)

Die 3D-Bibliothek und der Schrank im Gebäude verwenden dieselbe Plattenliste für eine unabhängige Werkstattkopie. Der Entwurf behält seine Quelle je Teil. Die Werkstatt prüft Dicken und Kollisionen. Träger können nach Gruppe und Stärke gewählt werden. Sichtkanten ändern die Rohmaße. Die Mappe stellt die Maße des aktuellen Werkstattstands den ursprünglichen 3D-Maßen gegenüber. Sockelaufbau, Beschläge, Maschinenprüfung und Rückführung späterer Änderungen bleiben offen.

### 16. Dezember 2026 · ENT-01 · Plattenliste aus dem Schrankmodell

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Modell](src/moebel/assets/koerper.rs) · [Platten](src/moebel/assets/platten.rs) · [Dialog](src/moebel/assets/auftrag/plattenauftrag.rs) · [Prüffall H1](Test/ENT-01/Moebel.md)

An Bibliotheksschränken und Regalen lassen sich die Stärken am ganzen Möbel festlegen. Automatische Fachbreiten folgen der Korpusstärke. Feste Breiten und individuelle Rücksprünge bleiben erhalten. Die Teileliste verwendet die geschlossenen 3D-Körper. Für den nächsten Schritt in die Werkstatt sind Plattenprodukte, Rundung, Kanten, Sockelaufbau und Verbindungen je Position zu klären. Der Export enthält Modellmaße.

### 16. Dezember 2026 · ENT-01 · Einzelne Schubladen und Regalböden

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Teile](src/moebel/assets/koerper.rs) · [Parameter](src/moebel/assets/einzelteile.rs) · [Dialog](src/moebel/assets/auftrag/einzel.rs) · [Prüffall H1](Test/ENT-01/Moebel.md)

Schubladen übernehmen Griffform, Griffhöhe, seitliche Position und Auszugsweg einzeln von der Spalte. Jedes dieser Felder lässt sich für eine Schublade ändern. Jeder Boden hat zusätzlich einen eigenen Rücksprung in mm. Nummern zählen innerhalb der jeweiligen Gruppe von unten. Der 3D-Treffer ordnet eine sichtbare Front, einen Griff oder einen Boden dem konkreten Teil zu. Der Grundriss zeigt den längsten Auszug. Die Freiraumprüfung berücksichtigt die einzelnen Höhen und Wege.

Im synthetischen Hanghaus änderte Astra zuerst Schublade 2 und anschließend Regalboden 3. Die angefangene Wand im OG blieb erhalten. Änderungen, Rücknahmen und die gespeicherte Aufteilung wurden am Modell geprüft. Herstellerbeschläge, Bohrbilder und Fertigungsfreigabe bleiben offen.

### 16. Dezember 2026 · ENT-01 · Möbel im Raum ausrichten und Griffe platzieren

CAD NG auf `feature/ent-01-bim-10-land-01-hangentwurf` · [Stellplatz](src/moebel/assets/auftrag/stellplatz.rs) · [Griffe und bewegliche Fronten](src/moebel/assets/koerper.rs) · [Prüffall H1](Test/ENT-01/Moebel.md)

Die Auswahl im Grundriss und auf sichtbaren 3D-Flächen umfasst jetzt die 122 eigenen Bibliotheksvorlagen. Die kleine Draufsicht zeigt den bisherigen Umriss und die neue Ausrichtung. Handwerkzeug, lokaler Dialog und Astra prüfen den Zielplatz im Ausgangsraum. Je Schrankspalte sind Griffform, Höhe und seitliche Position einstellbar. Die 3D-Griffe folgen der Tür und jedem Auszug.

Im synthetischen Hanghaus verschob Astra den Sessel in R 05 um 200 mm nach links. Der italienische Folgeauftrag drehte ihn um 90° im Uhrzeigersinn. Planung und Kontrolle liefen je Auftrag parallel. Das EG entsprach nach jedem Schritt der lokalen Bearbeitung, die begonnene OG-Wand blieb erhalten. Beide Änderungen ließen sich einzeln zurücknehmen. Offen bleiben Transportweg, Herstellerbeschläge und die Prüfung am real gefertigten Möbel.

### 16. Dezember 2026 · ENT-01 und BIM-10 · Regal am neuen Stellplatz weiterbearbeiten

KIONOV.plan · Zweig `feature/ent-01-bim-10-land-01-hangentwurf` · [Schrankdialog](KIONOV-Schrankdialog.cmd) · [Prüfablauf](Test/ENT-01/Moebel.md)

Die [Zuordnung der Möbel](src/moebel/assets/auftrag/mitfuehren.rs) trägt den Spaltenbezug, die manuelle Vorschau und die gezielte Rücknahme bei einem nachgewiesenen Versatz mit. Im [Prüffall H1](src/begleitung/gespraech/kuechenprobe/wandregal.rs) ändert Astra Wand 9 mit Ziegelkern und mittiger Tür. Ein italienischer Folgeauftrag ändert die Böden im versetzten Regal. Währenddessen läuft die Zeichnung im OG weiter. Die Tragabsicht und der geometrische Anschluss bleiben von der fachlichen Bemessung getrennt.

### 16. Dezember 2026 · ENT-01 · Lichte Fachbreite festhalten

KIONOV.plan · Zweig `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Einstieg H1](KIONOV-Schrank-3D.cmd) · [Prüfablauf](Test/ENT-01/Moebel.md)

[Breitenberechnung](src/moebel/assets/breiten.rs) für den Möbelkatalog, die Eigenschaften im Modell, den Zeigebezug und die Bewegungsprüfung. Ein festes Fach behält sein Innenmaß beim Verbreitern des Schranks und beim Einfügen einer Spalte. Die übrigen Fächer erhalten ihre Anteile am Rest. Die [Dialogprobe](src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) prüft 480 mm lichte Breite an der neuen Kopie in R 03, auch nach einem Folgeauftrag auf Italienisch.

### 16. Dezember 2026 · ENT-01 · Schrankaufteilung im laufenden Entwurf ändern

KIONOV.plan · Zweig `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Einstieg H1](KIONOV-Schrank-3D.cmd) · [Prüfablauf](Test/ENT-01/Moebel.md)

[Spaltenwerkzeug](src/moebel/assets/spalten.rs) für das manuelle Einrichten und den deutsch-italienischen Dialog. Beim Kopieren bleiben die Aufteilung, die Bezugskanten und die Bewegung der Fronten erhalten. Ein Folgeauftrag ändert die Kopie. Die Außenmaße bleiben gleich. Die [Dialogprobe](src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) prüft in R 03 zwei aufeinanderfolgende Aufträge mit paralleler Planung und Kontrolle, eine gleichzeitig gezeichnete Wand im OG und beide Rücknahmen. Der Live-Lauf mit Astra erreichte denselben Modellstand wie die lokale Bearbeitung.

### 16. Dezember 2026 · ENT-01 · Bewegungsraum der Möbelfronten

KIONOV.plan · Zweig `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Einstieg H1](KIONOV-Schrank-3D.cmd) · [Prüfablauf](Test/ENT-01/Moebel.md)

Die [3D-Konstruktion](src/moebel/assets/koerper.rs) liefert Bänder, Fronten, Griffe und Auszugswege an die [Raumprüfung](src/moebel/planung/freiraum.rs). Beim Einrichten auch vorhandene Fronten freihalten. In der zweiten Spalte des Dreitürers den Öffnungswinkel einstellen und prüfen, wie weit sich der Auszug vor einem niedrigen Hindernis bewegen kann. [Eigenschaften](src/moebel/assets/auftrag/eigenschaften.rs) und Dialog verwenden denselben Suchlauf. Die Beschlagauswahl für die Fertigung bleibt offen.

### 16. Dezember 2026 · ENT-01 · Schrankspalten im 3D-Modell bearbeiten

KIONOV.plan · Zweig `feature/ent-01-bim-10-land-01-hangentwurf` · [3D-Einstieg H1](KIONOV-Schrank-3D.cmd) · [Prüfablauf](Test/ENT-01/Moebel.md)

In Schlafen 1 die mittlere Spalte des Dreitürers wählen und vier Böden mit drei Schubladen unten einsetzen. Nach der Änderung lassen sich Blockhöhe, Anschlag und einzelne Bodenachsen im selben Dialog weiterbearbeiten. Die [3D-Auswahl](src/raum/treffer.rs) ordnet sichtbare Dreiecke dem einzelnen Möbel zu. [Klick und Sprachzeiger](src/raum/fenster/auswahl.rs) verwenden dieselbe Kamera und Schnittbox. Der [Gerätetest](src/raum/messfenster/sichtprobe/schrank.rs) prüft beide Treffer am selben Bildpunkt, den Bildwechsel nach der Änderung und die gezielte Rücknahme.

### 16. Dezember 2026 · ENT-01 · Möbel im Grundriss zeigen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet der [Schrankdialog](KIONOV-Schrankdialog.cmd) die [Wortzeit](src/sprache.rs) mit der [Schrankspalte](src/moebel/assets/auftrag/zeigen.rs) im Grundriss. Der lokale CAD-Dialog markiert die gewählte Spalte und übernimmt auch Folgeaufträge nach einem Geschosswechsel. In der [Hanghausprobe](Test/ENT-01/Moebel.md) stehen zwei gleichartige Schränke im selben Zimmer. Beide Sprachen, die Mausauswahl, konkurrierende Ziele und die Rücknahme werden geprüft. Die 3D-Perspektive und reale Mikrofonproben bleiben offen.

### 16. Dezember 2026 · ENT-01 · Feste Höhen im 3D-Möbel

Auf `feature/ent-01-bim-10-land-01-hangentwurf` kann jede Bodenachse und Schubladenfuge in der [Bibliothek](KIONOV-Moebel-3D.cmd) mitwachsen oder ihren Abstand zur oberen oder unteren Kante behalten. [Editor](src/moebel/assets/parameter.rs), [3D-Modell](src/moebel/assets/koerper.rs) und [Schrankdialog](src/moebel/assets/auftrag.rs) verwenden dieselben Bezüge. Die [Live-Probe am Hanghaus](Test/ENT-01/Moebel.md) vergleicht die Ergebnisse zweier Astra-Rollen in Deutsch und Italienisch mit dem lokalen Modell. Im OG bleibt die Zeichnung auch bei zwei Rücknahmen im EG erhalten. Die oberen Abstände wurden lokal geprüft. Eine Werkstattfreigabe steht aus.

### 16. Dezember 2026 · ENT-01 · Kurze Sprachaufträge an Schränken

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verwendet der [lokale Dialog](src/sprache.rs) in eingerichteten Modellen für kurze Schrankaufträge eine zusätzliche Lesung mit Whisper Small. Der [Rust-Parser](src/moebel/assets/auftrag/sprache.rs) vergleicht den vollständigen Auftrag und die Angaben zum Ziel. Die [synthetische Vergleichsprobe](Test/ENT-01/Moebel.md) umfasst Deutsch und Italienisch sowie das gezielte Zurücknehmen während der Arbeit im Obergeschoss. Für längere Wand-, Leitungs- und Küchenaufträge bleibt das gewählte Hauptmodell zuständig. Reale Mikrofonproben stehen aus.

### 16. Dezember 2026 · ENT-01 · Schrankaufteilung im laufenden Gespräch

Auf `feature/ent-01-bim-10-land-01-hangentwurf` öffnet der [Schrankdialog](KIONOV-Schrankdialog.cmd) das eingerichtete Hanghaus mit zwei gleichartigen Schränken. Die [Auftragsverarbeitung](src/moebel/assets/auftrag.rs) unterscheidet Raum, Geschoss, Möbel und Spalte. Die [Sprachbeispiele](Test/ENT-01/Moebel.md) ändern Fachböden, Schubladen, Höhen und Anschlag. Die [Prüfung](src/begleitung/gespraech/kuechenprobe.rs) umfasst lokale Dialoge, konkurrierende Modelländerungen und simulierte Antworten der Astra-Rollen. Die Einordnung als Planungsmodell bleibt bestehen.

### 16. Dezember 2026 · ENT-01 · 3D-Möbel und variable Innenaufteilung

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` öffnet der [Direkteinstieg](KIONOV-Moebel-3D.cmd) den [Katalog](src/moebel/assets/katalog.rs) mit 122 eigenen Vorlagen in neun Gruppen. Die [Geometrie](src/moebel/assets/koerper.rs) entsteht aus 24 Bauformen. Jede Spalte kann eigene Böden, einen Schubladenblock oben oder unten und einen eigenen Türanschlag erhalten. [Bedienung und Prüfgrenzen](Test/ENT-01/Moebel.md) sowie [Tests](src/moebel/assets/tests.rs) dokumentieren den Modellstand. Herstellerabgleich, Bewegungsprüfung der neuen Fronten, Beschläge und Fertigungsfreigabe bleiben offen.

### 16. Dezember 2026 · ENT-01 und BIM-10 · Gemeinsamer Auftrag am Hanghaus

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` verbindet der [neue Einstieg](KIONOV-Hanghaus-Werkstatt.cmd) die [Raumzuordnung](src/begleitung/gespraech/raumbezug.rs), [Leitungsplanung](src/begleitung/gespraech/folge.rs) und [Küchenwerkstatt](src/moebel/werkstatt/kueche.rs). Der [Prüffall](Test/ENT-01/Tischlerei.md) umfasst die 25-cm-Innenwand, eine mittige 90-cm-Tür, den Anschluss an die Decke, eine Leitung neben dem Sturz und die Küchenschubkästen. Währenddessen bleibt das OG bearbeitbar. Fachliche Bemessung, Beschlagfreigabe und freie Planung beliebiger Gewerke bleiben offen.

### 16. Dezember 2026 · ENT-01 · Herstellerplatten und gesprochene Küchenaufträge

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` erhält M03 im Hanghaus zwei [Herstellerplatten](src/moebel/werkstatt/lieferanten.rs) mit eigenen Nenndicken und [Zuschnittformaten](src/moebel/werkstatt/zuschnitt.rs). Der [Dialogtest](src/begleitung/gespraech/kuechenprobe.rs) prüft synthetische deutsche und italienische Sprachaufträge bei aktiver Zeichnung im OG. [Einstieg und Grenzen](Test/ENT-01/Tischlerei.md) bleiben Teil der Werkstattprüfung in ENT-01.

### 16. Dezember 2026 · ENT-01 · Holzschubkästen im möblierten Hanghaus

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` erzeugt ENT-01 [fünf Einzelteile pro Kasten](src/moebel/werkstatt/schubkasten.rs). [Werkstatt](src/moebel/werkstatt/editor.rs) und [Zeichendialog](src/moebel/werkstatt/kueche.rs) verwenden dieselbe Konstruktion. [Raumprüfung](src/moebel/planung.rs) und [Fachfolge](src/begleitung/gespraech/folge/tests.rs) prüfen die Einbausituation im EG während der Arbeit im OG. [Einstieg](KIONOV-Holzschubkaesten.cmd) und [Prüffall](Test/ENT-01/Tischlerei.md) zeigen auch die Grenzen der aktuellen Fertigungsunterlagen. Die reale Abnahme der Führung und der Verbindungen in BIM-17 steht aus.

### 16. Dezember 2026 · ENT-01 · Vom Küchenauftrag zum Zuschnitt

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet ENT-01 den [Küchendialog](src/moebel/werkstatt/kueche.rs) über [Begleitung](src/begleitung/gespraech.rs) und [Astra](src/konto/astra.rs) mit der [Werkstatt](src/moebel/werkstatt/editor.rs). Im EG des Hanghauses ändern sich nur die gewünschten Fronten von Modul drei. Die Zeichnung im OG bleibt auch beim gezielten Zurücknehmen erhalten. Die [Aufteilung](src/moebel/werkstatt/zuschnitt.rs) trennt Träger, Dekor und Dicke. Die [Prüfanleitung](Test/ENT-01/Tischlerei.md) beschreibt die Grenzen der Übergabe an die Tischlerei.

### 16. Dezember 2026 · ENT-01 · Küchen und Tischlerei

Auf `feature/ent-01-bim-10-land-01-hangentwurf` setzt die automatische Möblierung die 2,70 m lange Küche im Hanghaus aus vier Modulen zusammen. Der [Werkstatteditor](src/moebel/werkstatt/editor.rs) bearbeitet die Konstruktion und einzelne rechteckige Platten. [Herstellerreferenzen](src/moebel/werkstatt/lieferanten.rs) unterscheiden Dekore, Beschlagfamilien und zugekaufte Korpusse. Der [Prüffall](Test/ENT-01/Tischlerei.md) führt vom Grundriss über die [Teileliste](src/moebel/werkstatt/ausgabe.rs) bis zum gedruckten Einzelblatt. Die Maschinenabnahme gehört zum offenen Ausbau in BIM-17.

### 16. Dezember 2026 · BIM-10 · Innenwände und Schichtmengen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` erhält die [Innenwand](src/typen/stoffe/innen.rs) im möblierten Hanghaus H1 getrennte Angaben für Ziegel und Putz. Der [Mengenauszug](src/typen/stoffe/mengen.rs) verwendet die Körper der 3D-Ansicht. Beim [Prüffall mit Tür](Test/BIM-10/Baustoffe.md) bleibt der Sturzbereich vom Ziegel getrennt. Die deutsche und italienische Auskunft bezieht sich auf die Wand im EG, während die Zeichnung im OG aktiv bleibt. Bauteile ohne Materialdaten und die Tragfähigkeit bleiben fachlich offen.

### 15. Dezember 2026 · BIM-10 · Gemeinsame Baustoffe

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet [die Baustoffliste](src/typen/stoffe.rs) die Katalogschichten der Wandtypen mit ihren Mengen und dem [lokalen Büroordner](src/typen/stoffe/datei.rs). Im [Hanghaus H1](Test/BIM-10/Baustoffe.md) teilen sich zwei Außenwandtypen eine Mineralwolle mit zwei verschiedenen Schichtdicken. Die [Dialogauskunft](src/typen/stoffe/auskunft.rs) ermittelt die Mengen auf Deutsch und Italienisch während der Arbeit im OG. Unverknüpfte Wanddetails und Bauteile anderer Gewerke sind nicht erfasst.

### 15. Dezember 2026 · ENT-01 und BIM-10 · Einrichtung bei Wandänderungen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzen Zeichenwerkzeuge, Typvorschau und Wanddialog die [gemeinsame Stellplatzsuche](src/moebel/planung/nachfuehren.rs). Im [Hanghaus](Test/ENT-01/Moebel.md) zeigt der Grundriss den Versatz mit Maß und markiert offene Stellen. Positionen lassen sich einzeln fixieren. Die Oberfläche eines Möbels lässt sich auf weitere Exemplare derselben Familie im Raum oder Geschoss übertragen. Der [Wandtyp](Test/BIM-10/Buerotypen.md) und die mitgeführten Möbel teilen sich einen Rücknahmeschritt.

### 15. Dezember 2026 · BIM-10 und ENT-01 · Bürotypen und Stellplätze

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` erhält das möblierte Hanghaus den Projektaufbau **Ziegel 25**. Der [Wandtyp](src/typen/aufbau.rs) trennt einen ungedämmten Innenwandaufbau von gedämmten Schichten. [Eigene Baustoffe](src/typen/baustoff.rs) und [Versionen](src/typen/buero.rs) bleiben im Projekt nachvollziehbar. Der [lokale Auftrag](src/begleitung/gespraech/aufbau.rs) kopiert den Aufbau auf eine Einzelwand und prüft die betroffene Einrichtung. [Bedienung und Prüfstand](Test/BIM-10/Buerotypen.md) erläutern die Abgrenzung zur Typbindung. Die automatische Platzkorrektur bei verschobenen Wänden bleibt offen.

### 15. Dezember 2026 · ENT-01 · Laufwege bei der Einrichtung

Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` vergleicht **Möbel und Materialien → Varianten** die Anordnung für einen Raum oder das Geschoss. Die [Wegeprüfung](src/moebel/planung/wege.rs) wertet Türzugänge und Bedienseiten aus. Die [Suche](src/moebel/planung/varianten.rs) erhält manuell gesetzte Möbel. Die [Vorschau](src/moebel/dialog/vergleich.rs) zeigt jede Maßänderung. Der lokale Auftrag kann während der Arbeit im Obergeschoss weiterlaufen und gezielt zurückgenommen werden.

Im [Hanghaus H1](Test/ENT-01/Moebel.md) bleiben bei 60 cm Wegbreite zunächst drei Ziele offen. Die kompakte Variante erreicht alle getesteten Ziele mit fünf Maßänderungen. Die Prüfung deckt einzelne Räume ab. Der Weg von der Haustür bis zum Möbel und die tatsächlich benötigten Bewegungsflächen bleiben offen.

### 15. Dezember 2026 · ENT-01 · Möblierung am Hanghaus

Auf `feature/ent-01-bim-10-land-01-hangentwurf` ergänzt KIONOV.plan den [Raumentwurf](KIONOV-Moebel.cmd) um eine [Möbelbibliothek](src/moebel/katalog.rs) und die [Stellplatzprüfung](src/moebel/planung.rs). Die Bauteilsuche berücksichtigt die Baustoffe einzelner Schichten. Grundriss, 3D, IFC und Vektorausgabe greifen auf dieselben Möbel zu. [Bedienung, Prüffälle und offene Grenzen](Test/ENT-01/Moebel.md).

### 15. Dezember 2026 · ENT-01, BIM-10 und LAND-01 · Vom Raumentwurf zur koordinierten Querung

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet [H1-Koordination](KIONOV-H1-Koordination.cmd) den generierten Hanghausentwurf mit [Raumbezug](src/begleitung/gespraech/raumbezug.rs), [Auftragsfolge](src/begleitung/gespraech/folge.rs) und [Leitungsführung neben dem Türsturz](src/netze/koordination/umleitung/sturz.rs). Die [Anfrageansicht](src/begleitung/gespraech/durchbruch/ansicht.rs) markiert den seitlichen Abstand einschließlich Reserve. [Arbeitsablauf und Grenzen](Test/ENT-01/Entwurf.md#vom-raumentwurf-zur-koordinierten-querung) umfassen die Sprachprobe mit GPT-Live und Astra, paralleles Zeichnen im OG und die getrennte Rücknahme im EG.

### 15. Dezember 2026 · BIM-10 · Dialogsprache nach dem Wechsel behalten

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verwenden [Sprachleiste](src/begleitung.rs) und [Dialog](src/begleitung/gespraech.rs) nach „Stopp“ die bisherige Sprache. Die nächste Sitzung beginnt ohne übernommene Audio- und Befundfreigaben. Der [Klicktest am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#gemeinsamer-sprachauftrag-auf-italienisch) prüft auch den Wechsel mit einem eigenen Text im Eingabefeld.

### 15. Dezember 2026 · BIM-10 · Gemeinsamer Sprachauftrag auf Italienisch

Auf `feature/ent-01-bim-10-land-01-hangentwurf` startet die [italienische Probe](KIONOV-Parete-e-impianti.cmd) am selben Wohnhaus am Hang wie die [deutsche Probe](KIONOV-Wand-und-Elektro.cmd). Die [Sprachsteuerung](src/begleitung/gespraech/zeigen.rs) meldet erkannte Wände und unklare Aufträge an [GPT-Live](src/konto/gpt_live.rs) zurück, wenn die Befundübermittlung eingeschaltet ist. Die [Auftragsfolge](src/begleitung/gespraech/folge.rs) unterscheidet die erfasste Durchbruchsanfrage von der Freigabe des Ausschnitts. [Prüfung und Grenzen](Test/UX-02/Modellarbeitsplatz.md#gemeinsamer-sprachauftrag-auf-italienisch)

### 15. Dezember 2026 · BIM-10 · Wand und Elektro im selben Sprachauftrag

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet die [Auftragsfolge](src/begleitung/gespraech/folge.rs) den Wandaufbau mit der [lokalen Leitungsplanung](src/begleitung/gespraech/trasse.rs). Die [Wand- und Elektroprobe](KIONOV-Wand-und-Elektro.cmd) beginnt vor der ersten Änderung. Referenz ist das [Wohnhaus am Hang](Test/LAND-01/Hanghaus.md). [Einstieg und Prüfungen](Test/UX-02/Modellarbeitsplatz.md#wand-und-elektro-im-selben-sprachauftrag) umfassen die laufende Zeichnung im OG, die gemeinsame Antwort und die getrennte Rücknahme der vier Änderungen.

### 15. Dezember 2026 · BIM-10 · Nettoflächen im Gespräch und geneigte Wand als Variante

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verwenden die [deutsche und italienische Flächenfrage](src/begleitung/gespraech/auskunft.rs) und die [drehbare Formstudie](src/begleitung/gespraech/wandform.rs) dieselben [Wandkörper](src/schichten/wandform.rs). Referenz ist die Trennwand im EG der [H1-Sturzprobe](KIONOV-Sturzprobe.cmd). Die Studie prüft Neigung, steigende Oberkante und schräge Laibungen. Die Übernahme in die Gebäudegeometrie, Dachbezug, Kurven und Ausgabe bleiben offen. [Bedienung und Prüfung](Test/BIM-10/Entwurf.md#wandform-am-hanghaus)

### 15. Dezember 2026 · BIM-10 und ENT-01 · Leitung neben dem Türsturz koordinieren

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet die [Sturzprobe](KIONOV-Sturzprobe.cmd) den generierten H1-Grundriss mit einem elektrischen Netz. Die [Trassensuche](src/netze/koordination/umleitung/sturz.rs) kann eine vorhandene Querung seitlich verlegen und eine offene Durchbruchsanfrage eintragen. Der [Wandbericht](src/begleitung/gespraech/fach.rs) zeigt, ob die Anfrage noch zum aktuellen Sturz passt. Tür und Umleitung sind getrennt rücknehmbar. [Beispiel und Prüfungen](Test/ENT-01/Entwurf.md#leitung-neben-dem-türsturz)

### 15. Dezember 2026 · BIM-10 und ENT-01 · Türbreite im Gespräch korrigieren

Auf `feature/ent-01-bim-10-land-01-hangentwurf` ermittelt die [Maßrückfrage](src/begleitung/gespraech/breite.rs) die vorhandene Öffnungsbreite aus der Wandgruppe. „Mach die Tür breiter“ wartet auf das Maß, während im OG weitergezeichnet werden kann. Die [Öffnungsbearbeitung](src/begleitung/gespraech/oeffnung.rs) hält die Türmitte fest. CAD prüft den Sturzbereich erneut und stellt die bisherige Tür bei gezielter Rücknahme wieder her. [Dialog und Prüfungen am Hanghaus](Test/ENT-01/Entwurf.md#türbreite-im-gespräch-korrigieren)

### 15. Dezember 2026 · ENT-01, BIM-10 und LAND-01 · Trennwand über Räume ansprechen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` öffnet der [Raumentwurf](KIONOV-Raumentwurf.cmd) EG und OG des aus dem Raumprogramm erzeugten Hanghauses nebeneinander. Die [lokale Raumsuche](src/begleitung/gespraech/raumbezug.rs) bestimmt die gemeinsame Wand aus zwei Raumstempeln. Sie überprüft die Zuordnung vor der Übernahme eines Astra-Ergebnisses erneut. Der [H1-Test](Test/ENT-01/Entwurf.md#trennwand-zwischen-zwei-räumen) umfasst Sprachauftrag, parallele Kontrolle, Deckenanschluss, Weiterzeichnen im OG, Speichern und gezielte Rücknahme.

### 15. Dezember 2026 · BIM-10 und LAND-01 · CAD-Ergebnisse im laufenden Gespräch

Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet [KIONOV.plan](src/begleitung/gespraech/rueckmeldung.rs) jede freigegebene Sprachantwort mit dem zugehörigen Auftrag. Die [Sprachleiste](src/begleitung/gespraech.rs) bietet vor der Verbindung eine eigene Auswahl für CAD-Befunde. [Wandprüfung](src/begleitung/gespraech/fach.rs), [Geländeabstand](src/begleitung/gespraech/fensterhoehe.rs) und [Leitungsumlegung](src/begleitung/gespraech/trasse.rs) liefern kurze Ergebnisse aus dem Modell. Bei einer erneuten Angabe „Innenwand“ behält die Wand ihre bereits festgelegten Schichtmaße. [Prüfung am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#cad-befunde-im-live-gespräch)

### 15. Dezember 2026 · BIM-10 · Von GPT-Live über Astra zum Wandaufbau

Auf `feature/ent-01-bim-10-land-01-hangentwurf` berücksichtigt [GPT-Live](src/begleitung/liveaudio.rs) beim Übergeben des Sprachauftrags die lokal gemessene Sprechpause. Die [Zeigeprüfung](src/begleitung/gespraech/zeigen.rs) stoppt bei einem verwechselten Bauteil. [Zahlwörter](src/buero/befehl.rs) und [Wandaufträge](src/begleitung/gespraech/direkt.rs) werden auf Deutsch und Italienisch geprüft. Der [Hanghaus-Test](Test/UX-02/Modellarbeitsplatz.md#wandauftrag-mit-gpt-live-und-astra) verfolgt den EG-Auftrag bis zur Rücknahme bei laufender Arbeit im OG.

### 15. Dezember 2026 · BIM-10 · Gespräch mit GPT-Live

Auf `feature/ent-01-bim-10-land-01-hangentwurf` erhält die [Sprachleiste](src/begleitung/gespraech.rs) eine zweite API-Option für Windows. [GPT-Live 1.1](src/konto/gpt_live.rs) verarbeitet den laufenden Audiostrom. Der [lokale Dialog](src/begleitung/liveaudio.rs) trennt gesprochene Nutzeraufträge von Modellantworten und übergibt delegierte Aufträge an die bestehende CAD-Prüfung. Das Hanghaus bleibt die Referenz. [Bedienung und Grenzen](Test/UX-02/Modellarbeitsplatz.md#gpt-live-11-unter-windows)

### 15. Dezember 2026 · BIM-10, ENT-01 und LAND-01 · Fenster am Hang

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzen der [Sprachdialog](src/begleitung/gespraech/fensterhoehe.rs) und der [Variantenvergleich](src/entwurf/dialog/zugang.rs) dieselbe [Berechnung am Bestandsgelände](src/gelaende/erdarbeit/entwurfsort.rs). Am Hanghaus H1 kann der Planer ein einzelnes EG-Fenster zeigen und im OG weiterzeichnen. Beim [Entwurf](Test/ENT-01/Entwurf.md#fester-mindestabstand) gilt das Maß für alle Außenfenster. Eine feste Brüstung kann die Lösung verhindern. Die geplante Geländeoberfläche und Lichtschächte bleiben offen.

### 15. Dezember 2026 · BIM-10 · Während der Agentenarbeit weiterreden

Auf `feature/ent-01-bim-10-land-01-hangentwurf` ordnet der [CAD-Dialog](src/begleitung/gespraech/zeigen.rs) wartende Änderungen nach ihrer Sprechzeit. Lokale Maßfragen bleiben während der Bearbeitung möglich. Die [Sprachausgabe](src/begleitung/gespraech/voice.rs) meldet die Antwort, sobald der Aufnahmekanal frei ist. Ein gescheiterter Zielwechsel sperrt Folgebefehle für die bisherige Wand. Die [Spracherkennung](src/sprache.rs) berücksichtigt eine ausdrücklich gewählte Wand auch bei Einzelaufträgen. Der [Hanghaus-Test](Test/UX-02/Modellarbeitsplatz.md#zwischenfragen-und-gezielte-rücknahme) prüft den Wechsel zwischen EG und OG sowie das gezielte Zurücknehmen per Zeigegeste.

### 15. Dezember 2026 · BIM-10 · Zeigegesten und Laufzeit der Spracherkennung

Auf `feature/ent-01-bim-10-land-01-hangentwurf` zeigt der CAD-Dialog die [Bearbeitungszeit pro Schritt](src/begleitung/diktatzeit.rs). Bei OpenAI-Diktat verarbeitet die [lokale Gegenprobe](src/sprache.rs) kürzere Zeitfenster für kurze Aufnahmen. Wenn beim Wort „Wand“ zwei verschiedene Treffer zeitlich konkurrieren, bleibt die Verbindung offen. Die [Auswahl](src/begleitung/gespraech/zeigen.rs) lässt sich unabhängig davon ausdrücklich ansprechen. Referenzfall ist die Wand mit mittiger Tür im EG bei laufender Arbeit im OG. [Prüfung am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#laufzeit-und-wechsel-des-mausziels)

### 15. Dezember 2026 · BIM-10 · Wände per Auswahl und Zeigegeste verbinden

Auf `feature/ent-01-bim-10-land-01-hangentwurf` stellt der CAD-Dialog den Bezug zwischen [Aufnahmezeit](src/mikro.rs), [gesprochenem Auftrag](src/sprache/verbindung.rs) und [Mausposition oder Auswahl](src/begleitung/gespraech/zeigen.rs) her. Am Hanghaus treffen EG-Wand 208 und Wand 9 aufeinander. Auf ausdrücklichen Wunsch verschiebt ein zweiter Arbeitsschritt die vorhandene Tür in die neue Wandmitte und berechnet die Anschlussprüfung neu. Der Zeichenbefehl im OG bleibt bestehen. [Prüfbericht zu Zeitversatz, Sprache und Rücknahme](Test/UX-02/Modellarbeitsplatz.md#wandverbindung-und-türmitte)

### 15. Dezember 2026 · BIM-10 · Durchbruchsanfragen am Modell prüfen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` zeigt der [Agentendialog](src/begleitung/gespraech/durchbruch.rs) am Wohnhaus am Hang die offene Anfrage für Wand 9 im EG, während der Zeichenbefehl im OG aktiv bleibt. Das [Netzmodell](src/netze/koordination/durchbruch.rs) prüft den Wandbezug. [Grundriss und Schnitt](src/begleitung/gespraech/durchbruch/ansicht.rs) liefern den Zeigerbezug für deutsch- und italienischsprachige Rückfragen. Die Prüfung verändert weder das Bauteil noch den gespeicherten Gebäudeschnitt. Fachfreigabe und Ausschnitt bleiben offen. [Bedienung und Prüfgrenzen](Test/UX-02/Modellarbeitsplatz.md#durchbruchsanfrage-im-hanghaus)

### 15. Dezember 2026 · BIM-10 · Lichtpunkt und Leitungen am Türsturz koordinieren

Auf `feature/ent-01-bim-10-land-01-hangentwurf` legt „Leitungen umlegen und Leuchte versetzen“ zuerst die betroffenen Elektroleitungen um. Anschließend sucht CAD im selben Raum einen neuen Platz für die am Sturz blockierte Leuchte. Die [Koordination](src/begleitung/gespraech/trasse.rs) verwendet für Sprache und manuelle Eingabe dieselben [Netzoperationen](src/netze/koordination/umleitung/leuchte.rs). Der Planer kann jeden Schritt einzeln zurücknehmen. Eine vorhandene Querung einer anderen Wand bleibt als Durchbruchsanfrage offen. [Hanghaus und Prüfgrenzen](Test/UX-02/Modellarbeitsplatz.md#leuchte-und-leitungen-am-türsturz) dokumentieren die Modellprüfung bei gleichzeitiger Arbeit im Obergeschoss.

### 15. Dezember 2026 · BIM-10, ENT-01 und LAND-01 · Zeigen im Modell

Auf `feature/ent-01-bim-10-land-01-hangentwurf` bleibt ein Gespräch beim Wechsel zwischen Grundriss, Schnitt und 3D erhalten. In `begleitung/gespraech/zeigen`, `bedienung`, `ebenen`, `flaeche`, `schnitt_ui` und `schnittbild` hat die Ansicht unter dem Mauszeiger Vorrang. `raum/fenster` und `raum/messfenster` prüfen den sichtbaren Treffer mit dem Grafikgerät. Im Wohnhaus am Hang lässt sich eine EG-Tür im Schnitt abfragen, während im OG eine Linie entsteht.

Nach Übernahme eines generierten Entwurfs beantwortet `begleitung/gespraech/auskunft` Höhenfragen zu Haustüren und Fenstern auf Deutsch und Italienisch. Die Berechnung in `gelaende/erdarbeit/entwurfsort` verwendet dieselben Geländedreiecke und Kantenextrema wie der Variantenvergleich in `entwurf/dialog/planer`. Die Außenkante ergibt sich aus der aktuellen Wandkontur. [Prüfung und Grenzen](Test/UX-02/Modellarbeitsplatz.md#zeigen-in-schnitt-und-3d) betreffen auch verdeckte Bauteile und nicht zuordenbare Höhen. Offen bleiben der Praxistest mit natürlicher Stimme und die umfassende Abnahme der drei aktiven Pakete.

### 15. Dezember 2026 · BIM-10 · OpenAI-Spracherkennung und Wandanschlüsse

Auf `feature/ent-01-bim-10-land-01-hangentwurf` kann der Planer im laufenden CAD-Dialog die Spracherkennung über die OpenAI API wählen. `konto/transkription.rs`, `sprache.rs` und `begleitung` trennen den Audioversand von der Astra-Kontowahl. Die Zuordnung zu den angezeigten Bauteilen läuft lokal. Der bewusste Start gilt bis zum Stopp. Das separate Diktat bleibt lokal.

Im Wohnhaus am Hang beziehen sich die Auskünfte über die Wand im EG auch bei aktiver OG-Zeichnung auf das richtige Geschoss. `schichten`, `platte/boden/auflage.rs` und `begleitung/gespraech/fach` berücksichtigen Wandkern, Sturz, Tür und Treppenöffnung. Die geometrische Prüfung ersetzt keinen Tragfähigkeitsnachweis. [Bedienung und Sprachproben](Test/UX-02/Modellarbeitsplatz.md#openai-spracherkennung-im-hanghaus) dokumentieren auch die Grenzen der Zuordnung. Natürliches Sprechen im Büro und echte Zeigegesten bleiben zu prüfen. Der Paketstatus bleibt unverändert.

### 15. Dezember 2026 · BIM-10 · Zwei Wände im Gespräch verbinden

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzen die Zeigebefehle in `sprache.rs` bei Bedarf das bereits installierte Whisper Small zur Gegenprüfung. `begleitung.rs` und `begleitung/gespraech/zeigen.rs` unterbrechen eine zweiteilige Zuordnung nach einer ausgelassenen Aufnahme. Der nächste vollständige Auftrag bleibt möglich. Die lokale [Sprachprobe](Test/UX-02/Modellarbeitsplatz.md#zwei-wände-mit-sprechpause) umfasst getrennte Sätze, italienische Zeigezeiten, Rücknahme, Verneinung und synthetisches Rauschen.

Die lange Reaktionszeit unter Last und die Prüfung mit natürlicher Stimme und echter Mausbewegung bleiben offen. Die drei aktiven Pakete behalten ihren bisherigen Status.

### 15. Dezember 2026 · BIM-10 · Maßfragen während eines Astra-Auftrags

Im [Hanghausversuch](Test/UX-02/Modellarbeitsplatz.md#maßfragen-während-der-planung) bleibt Astra an der beauftragten EG-Wand. Eine gesprochene Frage zur OG-Wand erhält eine lokale Antwort mit Geschoss, Bauteilnummer und Maß. Der kombinierte Versuch umfasst Spracherkennung, zwei parallele Astra-Antworten, eine lokale Leitungsumlegung und die getrennte Rücknahme.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` liegen die Änderungen in `sprache.rs` und `begleitung/gespraech`. Die Versuche verwenden synthetische Sprache und Zeigerzeiten. Die Praxisprüfung am Arbeitsplatz bleibt offen.

Eine zusätzliche [Sprachprobe zur Leitungsauswahl](Test/UX-02/Modellarbeitsplatz.md#kurze-auswahl-einer-leitung) zeigte eine übereinstimmende Fehlhörung in vier lokalen Lesungen. Der Dialog hält solche kurzen, mehrdeutigen Auswahlen vor der Weitergabe an. Die Erkennungszeit bei langsam gesprochenen Zeigebefehlen bleibt ein offener Punkt.

### 15. Dezember 2026 · BIM-10 · Ersten Sprachauftrag vorbereiten

Beim Öffnen der Agentenleiste bereitet CAD die lokale Erkennung ohne Mikrofon vor. Bei widersprüchlichen Verben prüft das Hauptmodell den Zeigebefehl. Im [Sprachversuch](Test/UX-02/Modellarbeitsplatz.md#erster-sprachauftrag) gehören „nicht verbinden“ und „verhindern“ zu den Gegenproben. Der Einstieg und die Aufnahmepuffer liegen in `begleitung`, der lokale Modellstart in `sprache.rs`. Die Wirkung unter Baustellenlärm und bei natürlicher Sprache ist noch offen.

### 15. Dezember 2026 · BIM-10 · Beim Geschosswechsel weiterreden

Der [Hanghausversuch mit Zeigegeste](Test/UX-02/Modellarbeitsplatz.md#wandauftrag-beim-geschosswechsel) verbindet einen deutschen oder italienischen Wandauftrag mit der gesprochenen Zeigezeit. Im OG kann schon die nächste Wand entstehen. Im EG bleiben Tür, Tragabsicht und Anschluss am gezeigten Bauteil. Bei einer erfolglosen Trassensuche nennt CAD Kollisionen an festen Anschlüssen.

Der Zweig `feature/ent-01-bim-10-land-01-hangentwurf` umfasst dafür `begleitung`, `sprache.rs` und `netze/koordination/umleitung.rs`. Offen bleiben die Mikrofonprobe im Planungsalltag, die fachliche Entscheidung über den blockierten Elektroanschluss und die Tragwerksprüfung.

### 15. Dezember 2026 · BIM-10 · Mit der Maus zeigen und sprechen

Im [Zeigeversuch](Test/UX-02/Modellarbeitsplatz.md#zeigen-und-sprechen) ordnet CAD die beiden gesprochenen Wandbezüge den Mauspositionen im Grundriss zu. Die Verbindung verlängert die Wandachsen und lässt sich gezielt zurücknehmen. Das lokale Modell liefert Wortzeiten. Bei einer unklaren Erkennung läuft die Aufnahme weiter.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` liegen Aufnahme und Erkennung in `mikro.rs`, `sprache.rs` und `Sprachmodell.ps1`. Grundriss, Dialog und `gespraech/zeigen.rs` verarbeiten die zeitlichen Bezüge. Offen bleiben reale Mikrofonproben, verlässliche Erkennung unter Baustellenlärm, Zeigen in Schnitt und 3D sowie der Vergleich geeigneter lokaler Beschleuniger.

### 15. Dezember 2026 · BIM-10 · Decke über der gebundenen Wand

Im [Hanghausversuch](Test/UX-02/Modellarbeitsplatz.md#decke-über-der-gebundenen-wand) kann die Rohplatte über der fixierten Wand während der Arbeit in einem anderen Geschoss geändert werden. Die Oberkante des fertigen Bodens bleibt dabei fest. Die Prüfung meldet den verbleibenden Abstand über vorhandenen Türstürzen und verhindert neue Höheneingriffe.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzen Geschossvorschau und Modellübernahme die gemeinsame Prüfung aus `src/schichten/kopf.rs`. Der Dialog führt den lokalen Folgeauftrag über `src/begleitung/gespraech/platte.rs` aus. Freie Formulierungen für diesen Wechsel, schräge Wandköpfe und statische Nachweise bleiben offen.

### 15. Dezember 2026 · BIM-10 · Stürze einzeln bearbeiten

Im [Mehrtürversuch](Test/UX-02/Modellarbeitsplatz.md#mehrere-türen-und-astra) bleibt jede Abweichung an der jeweiligen Tür gespeichert. Der zweite Versuch mit Astra und paralleler Gegenprüfung am Hanghaus änderte den Bereich über der fixierten Tür während der Arbeit im OG. Öffnung und Sturzbereich weisen Kollisionen getrennt aus.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` betreffen die Änderungen Wandaufbau, Schnittbild, Türmenü, Gespräch, Astra-Auftragsformat und Leitungsprüfung. Offen bleiben die eigene IFC-Identität, eine Lösung für gemeinsame Stürze über eng benachbarten Öffnungen und die statische Bemessung.

### 15. Dezember 2026 · BIM-10 · Sturzbereich im Wandkern

Am [Wohnhaus am Hang](Test/UX-02/Modellarbeitsplatz.md#sturzbereich-im-wandkern) folgt der reservierte Sturzbereich der Tür. Modell, Schnitt und Mengen nutzen dieselbe Geometrie. Türöffnung und Sturzbereich melden Leitungskollisionen getrennt. Manuelle Eingabe und deutsch-italienische Kurzbefehle ändern dieselben Maße.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` liegen die Parameter in `detail.rs`, die Körper in `schichten.rs`, die Darstellung in `raum.rs`, `planbild.rs` und den Schnittmodulen. Türmenü, Gespräch und Netzprüfung verwenden diesen Stand. Offen bleiben mehrere Öffnungen je Wand, eine eigene Bauteilkennung, IFC-Übergabe und Tragwerksbemessung. BIM-10 bleibt aktiv.

### 15. Dezember 2026 · BIM-10 · Lokaler Sprachdialog für Leitungsänderungen

Im [Sprachversuch am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#leitungsdialog-mit-whisper-small) wird eine unklare Leitungsnummer bei einem einzelnen Sprachauftrag zurückgefragt. Korrekturen laufen über dieselbe Warteschlange und Netzprüfung wie Texteingaben. Mehrere abhängige Aufträge behalten ihre bisherige Pause zur Prüfung.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` betreffen die Änderungen `src/sprache.rs`, `src/begleitung*` und die optionale Modellinstallation `Sprachmodell.ps1`. Das lokale Modell bleibt außerhalb des Repositorys. Erkennung natürlicher Sprache im Büro und auf der Baustelle sowie zuverlässige Nummernerkennung bleiben offen.

### 15. Dezember 2026 · BIM-10 · Mehrere Leitungen an derselben Tür

Im [Hanghaus mit zwei Kollisionen](Test/UX-02/Modellarbeitsplatz.md#mehrere-leitungen-an-einer-öffnung) nennt die Rückmeldung bis zu vier Leitungsnummern. Über das Menü oder einen deutschen oder italienischen Auftrag lässt sich eine bestimmte Trasse prüfen, umlegen und unabhängig von späteren Umleitungen zurücknehmen. Vor jedem Umbau wird die Nummer im aktuellen Wandbericht geprüft.

Auf `feature/ent-01-bim-10-land-01-hangentwurf` betreffen die Änderungen den Einstieg in `src/main.rs` und den Dialog in `src/begleitung/gespraech*`. Die lokale Steuerung setzt Nummern in Ziffern voraus. Erkennung frei gesprochener Zahlwörter und fachliche Freigabe bleiben offen.

### 15. Dezember 2026 · BIM-10 · Leitung im Hintergrund umlegen

„Leitung umlegen“ startet bei einer eindeutigen Öffnungskollision die lokale Wegsuche. Der kürzeste gefundene freie Vorschlag wird am aktuellen Modell geprüft und direkt übernommen. Die Netzänderung ist getrennt von Wand und Tür rücknehmbar. „Umleitung suchen“ öffnet weiterhin die Vorschau.

[Agentenfolge und Prüfgrenzen](Test/UX-02/Modellarbeitsplatz.md#leitung-direkt-umlegen) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind die Gesprächssteuerung und der Agentenmonitor in `src/begleitung/gespraech*` sowie die Netzkoordination in `src/netze*`. Im synthetischen Hanghaus folgte auf die parallele Astra-Planung und Kontrolle der lokale Umbau der Elektrotrasse. Die fachliche Dimensionierung und die Montagefreigabe bleiben offen.

### 15. Dezember 2026 · BIM-10 · Leitungen an Türen und Fenstern

Beim Prüfen einer Wand sowie bei Änderungen durch direkte Wandbefehle prüft eine lokale Aufgabe die Öffnungen parallel zur Deckenprüfung und Mengenermittlung. Die Wandansicht markiert betroffene Stellen. Die zugehörige Netzstrecke lässt sich direkt in der Trassensuche untersuchen.

[Leitungsprobe am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#leitungsprobe-am-hanghaus) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind `main.rs`, `begleitung/gespraech.rs`, `ausbau.rs`, `fach.rs` und die Netzkoordination in `netze.rs`, `koordination.rs` und `koordination/oeffnungen.rs`. Abstände für Montage und Wartung sowie gewerkeübergreifende Freigaben bleiben gesondert zu prüfen.

### 15. Dezember 2026 · BIM-10 · Gesprochene Türbefehle auf Deutsch und Italienisch

Pro Mikrofonstart bleibt das lokale Whisper-Modell geladen. Zwei Erkennungen prüfen Maße und Verneinungen, eine weitere nutzt Bauvokabular. Die Rückmeldung zur neu eingesetzten Tür nennt die tatsächliche Öffnungsbreite aus dem Modell.

[Sprachprobe am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#gesprochene-türbefehle) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind `sprache.rs`, `begleitung.rs`, `gespraech.rs` und `gespraech/voice.rs`. Zwei synthetische Sprachaufträge über Astra mit realer CAD-Änderung, erzeugter Audioantwort und Rücknahme bestanden. Der Praxistest mit menschlicher Stimme und echter Raumakustik bleibt offen.

### 15. Dezember 2026 · BIM-10 · Zieländerungen im laufenden Gespräch

Nach einer Modellrevision vergleicht der Monitor die gebundene Wandgruppe oder Platte mit dem Ausgangsstand. Bei einem Konflikt pausiert die Folge bereits während der Anfrage. Der Monitor benennt betroffene Eigenschaften und stellt abweichende Maßangaben der beiden Agenten in der Reihenfolge Planung / Kontrolle gegenüber.

[Konflikttests](Test/UX-02/Modellarbeitsplatz.md#konflikte-im-agentenmonitor) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind `gespraech.rs`, `gespraech/konflikt.rs` und `gespraech/platte.rs`. Die Tests mit simulierten Antworten prüfen die zeitliche Reihenfolge unabhängig vom ChatGPT-Kontingent. Der [separate Live-Test am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#astra-am-hanghaus) mit paralleler Planung und Kontrolle über den ChatGPT-Plan hat die Wandänderung und die gezielte Rücknahme bestanden. Der durchgängige Sprachtest bleibt offen.

### 15. Dezember 2026 · BIM-10 · Wandbefehle ohne Kontingent

„Lokal direkt“ verarbeitet feste deutsche und italienische Wandbefehle. Nach einem unterbrochenen Astra-Auftrag kann man die Warteschlange lokal fortsetzen. Eine unklare Zeile bleibt als Ganzes zur Korrektur stehen. Im Wohnhaus am Hang bleibt die Arbeit im OG beim Ändern und Zurücknehmen der EG-Wand erhalten.

[Prüfablauf und Grenzen](Test/UX-02/Modellarbeitsplatz.md#lokale-wandbefehle) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind `begleitung.rs`, `gespraech.rs`, `gespraech/direkt.rs` und `gespraech/ausbau.rs`. Die Live-Abnahme des freien Astra-Dialogs bleibt offen.

### 15. Dezember 2026 · ENT-01 und LAND-01 · Öffnungen am Hang

Der Variantenvergleich berücksichtigt die gesamte Außenkante jeder Tür und jedes Fensters im vermessenen Gelände. Beim Ziel „Fenster über Gelände“ sucht der lokale Entwurf nach dem größten Mindestabstand der Öffnungsunterkanten zum Bestand. Die gewünschte Eingangsseite behält Vorrang. Die Messdaten bleiben lokal.

[Versuch am Hanggrundstück](Test/ENT-01/Entwurf.md#fenster-über-gelände) auf `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind das Messnetz in `entwurfsort.rs`, die Entwurfsvarianten, die Zielauswertung und der Vergleich.

### 15. Dezember 2026 · BIM-10 · Anschlussflächen am Wandkopf und Wandfuß

„Anschluss prüfen“ berechnet die Überdeckung der Wand mit den Platten oberhalb und unterhalb. Im Gespräch und ohne Konto ist dieselbe Prüfung verfügbar. Die Wandansicht zeigt die Projektion von A nach B, einschließlich Öffnungen und Treppenausschnitt. Die Höhenlage wird separat geprüft.

[Prüfablauf und Grenzen](Test/UX-02/Modellarbeitsplatz.md#anschlussflächen-am-hanghaus) im Zweig `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind die lokale Wandbegleitung, der Gesprächsbericht mit Sprachausgabe und die Plattengeometrie in `src/platte/boden.rs`.

### 15. Dezember 2026 · BIM-10 · Mehrere Wände im selben Astra-Gespräch

„Nächste Wand“ erhält die Sitzung und die letzten 32 KI-Schritte. Über „Andere Wände“ lässt sich der jüngste Schritt an einer bestimmten Wand zurücknehmen, auch wenn inzwischen an einem anderen Geschoss gearbeitet wurde. Die Prüfung umfasst Wand, Öffnungen und Anschlussvermerk.

[Referenzfall am Hanghaus](Test/UX-02/Modellarbeitsplatz.md#mehrere-wände-im-selben-gespräch) im Zweig `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind Gesprächsleiste, lokale Befehle und die Rücknahme in `src/begleitung/gespraech`.

### 15. Dezember 2026 · BIM-10 · Konto für den Astra-Direktmodus

Bei mehreren Konten öffnet der erste Start ohne Zuordnung „KI und Konto“. „Konto 1 für Astra merken“ speichert die Auswahl auf diesem Gerät. Die Nummer steht anschließend im Gespräch. Bei geänderter Anmeldung oder entzogener Plannutzung muss die Zuordnung geprüft werden. Der Direktmodus weicht nicht auf ein anderes Profil aus.

[Prüfablauf](Test/KI-07/Pruefung.md#kontowahl-im-direktmodus) für den Zweig `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind die lokale Kontoverwaltung, der Astra-Zugang und die Gesprächsleiste. Die Kontowahl ist kein Modell- oder Kontingenttest.

### 15. Dezember 2026 · BIM-10 · Antworten beim Zeichnen hören

Im Astra-Gespräch nach „Zuhören“ optional „Antworten hören“ aktivieren. Wenn mehrere Aufträge nacheinander eintreffen, liest die Anwendung nach Abschluss der Folge die letzte Antwort vor. Die Aufnahme wartet während der Ausgabe. Bei Fokusverlust oder Abbruch bleibt das Mikrofon aus. Bei widersprüchlichen Maßangaben aus zwei lokalen Whisper-Durchläufen wird der Satz verworfen und die Auftragsfolge angehalten.

[Prüfablauf und Grenzen](Test/UX-02/Modellarbeitsplatz.md#antworten-beim-zeichnen-hören) für `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind die Wandbegleitung, der Gesprächsmonitor, die lokale Aufnahme und die Spracherkennung. Der Gerätetest mit realer Stimme und Astra bleibt offen.

### 15. Dezember 2026 · BIM-10 · Wandfuß, Tragabsicht und lokale Sprachausgabe

Die Tragabsicht der gebundenen Wand kann während der Arbeit auf einem anderen Geschoss ausdrücklich aufgehoben werden. Die Tür bleibt erhalten. Der Wandbericht schneidet die Nennfläche am Wandfuß mit der Geschossplatte und zieht Durchgänge und das Treppenloch geometrisch ab. Für Anschlussaufträge liest „Vorlesen“ den übernommenen Stand auf Deutsch oder Italienisch. Die IFC-Ausgabe trennt die gewählte Aufstandsfläche von der ungeprüften Tragabsicht.

[Prüfung am Hanghaus](Test/BIM-10/Entwurf.md#tragabsicht-im-obergeschoss-korrigieren) und [lokale Stimmen](Test/BIM-10/Entwurf.md#lokale-stimmen). Der Zweig `feature/ent-01-bim-10-land-01-hangentwurf` umfasst Wandgespräch, Plattengeometrie, IFC-Eigenschaften und ein optionales Windows-Skript. Sprachaufnahme, Astra-Livebetrieb und Fremdsoftwareprüfung bleiben offen.

### 15. Dezember 2026 · BIM-10 · Türen und Fenster an Laibungen ausrichten

Eine neue Tür kann ihren Abstand zum Wandanfang oder Wandende direkt über die nahe Laibung erhalten. Bei bestehenden Türen und Fenstern lassen sich eine Kante während der Breitenänderung festhalten, die Öffnung mittig setzen oder die Achse relativ verschieben. Der Rust-Kern verwendet die gezeichnete Wandrichtung und die ungerundeten Modellmaße. Die Bindung gilt für den einzelnen Bearbeitungsschritt.

[Prüfablauf und Grenzen](Test/BIM-10/Entwurf.md#laibungen-im-direktgespräch) für den Zweig `feature/ent-01-bim-10-land-01-hangentwurf`. Betroffen sind das Auftragsformat in `konto/astra.rs` und die Wandgruppe in `begleitung/gespraech`. Die Erkennung per Sprache bleibt in Prüfung.

### 15. Dezember 2026 · BIM-10 · Agentenaufträge beim Zeichnen anhalten und korrigieren

Im direkten Gespräch sind Planung und parallele Kontrolle einzeln sichtbar. Die nächste Anweisung steht in einer Zeile, die gesamte Reihenfolge ist beim Darüberfahren sichtbar. „Anhalten“ bricht den laufenden Aufruf lokal ab und legt seinen Text vor die Folgeaufträge. Die Liste lässt sich bearbeiten, umsortieren und kürzen. „Fortsetzen“ startet die bearbeitete Folge. Bereits gesendete Aufrufe können Kontingent verbraucht haben.

Bei Kontingentfehlern, widersprüchlichen Antworten oder abgelehnter Geometrie bleiben die Anweisungen lokal pausiert. Nach einer manuellen Änderung kann „Modellstand übernehmen“ die Werte derselben Wandgruppe aktualisieren. Bei einer anderen Bauteilidentität bleibt das blockiert. Die Liste gilt innerhalb der laufenden Sitzung. „Stopp“ beendet das Gespräch und verwirft offene Aufträge.

Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) verwendet kontrollierte Antworten für Fehler, Abbruch, Konflikte und Wiederaufnahme. Die Live-Prüfung mit Astra und Mikrofon bleibt separat offen.

### 15. Dezember 2026 · BIM-10 · Fensteranschluss am Modell bearbeiten

Die Aktion `fensterdetail` setzt gezielt Rahmentiefe, Einrückung, Montagefuge, Überdämmung, Glasdicke, Überstand und Neigung der Fensterbank. Sie gilt für ein eindeutig bestimmtes Fenster oder gemeinsam für eine im selben Auftrag angelegte Reihe. Nicht angegebene Anschlusswerte bleiben erhalten. Bei einer mehrdeutigen Auswahl, unpassenden Rahmenmaßen oder zwischenzeitlichen Korrekturen bleibt die Bearbeitung gesperrt.

Der Bericht verwendet die wirksame Fuge des 3D-Rahmens. Bei ungeklärtem Wandaufbau bleibt der Rahmen als offen gekennzeichnet. Die IFC4-Ausgabe ergänzt Glasdicke, Fensterbanküberstand und Neigung als KIONOV-Eigenschaften. Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) umfasst Geschosswechsel, Modellgeometrie, Speicherung, IFC-Text und gemeinsame Rücknahme. Die Live-Sprachprüfung, ein unabhängiger IFC-Import und die fachliche Anschlussfreigabe sind offen.

### 15. Dezember 2026 · BIM-10 · Fenster und Fensterreihen aus einem Auftrag

Die Aktion `fenster_neu` setzt ein einzelnes Fenster mittig oder an einer vorgegebenen Achse. Für eine Reihe identischer Fenster berechnet Rust wahlweise gleich breite Wandstücke einschließlich beider Enden oder verwendet erste Achse und Achsabstand. Breite, Höhe und Brüstung sind Pflichtangaben. Nach einer Einzelanlage bleibt das Fenster für Korrekturen gebunden, nach einer Reihe die Wand. Eine Kollision verwirft den gesamten Entwurf. Die Rücknahme entfernt alle Fenster dieses Schritts zusammen.

Der Bericht verwendet die endgültigen geschossübergreifenden Kennungen. Er nennt Rahmenaußenmaß, Montagefuge, Rahmentiefe und Einrückung aus dem Modell. Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) umfasst die Weiterarbeit im OG und die Wiederherstellung des EG. Die konstruktive Eignung der Pfeiler, Anschlüsse und Stürze sowie die Live-Interpretation per Sprache sind offen.

### 15. Dezember 2026 · BIM-10 · Gemeinsame Wandansicht für Türen und Fenster

Fenster lassen sich im Grundriss binden und über die Agentenaktion `fenster_aendern` in Breite, Höhe, Achslage und Brüstung ändern. Die geometrische Prüfung umfasst Überschneidungen, Wandhöhe und die vorhandenen Rahmenparameter. Bei Änderungen an hinterlegten Fensterdetails verliert ein offener Auftrag seinen Bezug. Die Maßkette, die Wandansicht und die Nettoflächen berücksichtigen Türen und Fenster gemeinsam. Bauteilkennungen, Brüstung und Resthöhe über jeder Öffnung stehen im Bericht.

Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) beschreibt die gemischte Wand. Noch offen sind die Neuanlage von Fenstern per Gespräch, typgebundene Änderungen und die fachliche Bemessung der Stürze. Die Ausführung mit gesprochenem Auftrag muss separat geprüft werden.

### 15. Dezember 2026 · BIM-10 · Tür direkt im Grundriss binden

Im direkten Gespräch kann der Planer eine Tür in einer Wand mit mehreren Türen auswählen und binden. Die Anzeige nennt Tür und Wand. Ein anderer Mausklick ändert die Bindung nicht. Bei einem bewussten Zielwechsel wird der übermittelte Gesprächsverlauf geleert. Die Änderungshistorie bleibt für die Rücknahme verfügbar. Bei einer mehrdeutigen Wand ohne Türwahl führt der Kern keine Türkorrektur aus. Das gilt auch bei widersprüchlichen Antworten oder Überschneidungen der Öffnungen.

Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) umfasst die direkte Auswahl und Folgeaufträge bei zwei Türen. Gemischte Gruppen mit Fenstern und typgebundene Türen bleiben für die Türkorrektur ausgeschlossen.

### 15. Dezember 2026 · BIM-10 · Vorhandene Tür im Gespräch korrigieren

Auf dem Zweig `feature/ent-01-bim-10-land-01-hangentwurf` kann der Agent eine einzelne, nicht typgebundene Tür der gebundenen Wand ändern. Breite und Mitte verwenden dieselbe Geometrie wie der Eigenschaftenbereich. Türhöhe, Band und Öffnungsseite sind getrennt steuerbar. Die Maßkette wird neu ermittelt. Eine Rücknahme stellt die vorherige Geometrie der Wandgruppe wieder her und erhält unabhängige Arbeit im anderen Geschoss.

Der [Prüfablauf](Test/UX-02/Modellarbeitsplatz.md) verwendet synthetische Agentenantworten. Die freie Spracherkennung und die Interpretation durch Astra bleiben für diese Folge live zu prüfen. Bei mehreren Türen fehlt noch die gezielte Auswahl im Gespräch.

### 15. Dezember 2026 · BIM-10 · Deckenanschluss im Wandgespräch

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzen die Eigenschaften und der Gesprächsauftrag dieselbe Ermittlung der Unterkante in `src/schichten.rs`. `src/konto/astra.rs` beschreibt die neue Aktion `bis_uk_decke`. `src/begleitung/gespraech/ausbau.rs` ändert die Höhe der gebundenen Wand auch bei aktivem OG und prüft die vorgeschlagene Wanddicke vor dem Einbau. [Bedienung und Prüfgrenzen](Test/UX-02/Modellarbeitsplatz.md) dokumentieren den Unterschied zwischen Prüfen und Anpassen. Der Live-Nachweis für die neue Aktion steht aus.

### 15. Dezember 2026 · BIM-10 und UX-02 · Wandfüße entlang der Schnittachse auswerten

Auf `feature/ent-01-bim-10-land-01-hangentwurf` nutzt die Arbeitsansicht in `src/platte/boden/achse.rs` die Wandpolygone aus dem Bodenmodell. Die Schnittlinie bestimmt, welche Schichten miteinander konkurrieren. Die Plattenkontur und das Treppenloch begrenzen die Ausgabe. `src/schnitt.rs` und `src/schnittbild/geschosse.rs` ordnen Wänden ihre Öffnungen einmal pro Geometriestand zu. Der Vergleich mit dem vollständigen Flächenverschnitt bleibt im [Prüfbericht](Test/UX-02/Modellarbeitsplatz.md) nachvollziehbar. Die Zeiten für die Bildschirmdarstellung sind separat zu prüfen.

### 14. Dezember 2026 · BIM-10 und UX-02 · Geschossgeometrie für mehrere Schnittachsen

Auf `feature/ent-01-bim-10-land-01-hangentwurf` hält `src/schnittbild/geschosse.rs` Räume, Wandfüße und Plattenränder pro Geschoss für die integrierte Arbeitsansicht vor. `src/querschnitt.rs`, `src/schnitt_ui.rs` und `src/schnittbild.rs` nutzen die Daten beim Versetzen der Achse, im Schnittvergleich und für die Vorschau. Die [Probe am Hanghaus](Test/UX-02/Modellarbeitsplatz.md) vergleicht Zeichenbefehle und auswählbare Bauteile mit der Neuberechnung. Der erste Aufbau und der Bildaufbau bei großen Modellen bleiben gesonderte Leistungsaufgaben.

### 14. Dezember 2026 · BIM-10 · Wandaufbau bis zur Aufstandsfläche

Auf dem Zweig `feature/ent-01-bim-10-land-01-hangentwurf` unterteilt `src/platte/boden.rs` den Wandfuß nach den Schichten aus `src/schichten.rs`. `src/raum/boden.rs`, `src/schnittbild.rs` und `src/mengen.rs` verwenden dieselben Teilflächen. Die [Probe am Hanghaus](Test/BIM-10/Entwurf.md) erfasst drei Geschosse, eine Tür und Kreuzungen mit Materialkonflikt. Die Fortführung der Lagen ist eine Entwurfsannahme. Abweichende Anschlusshöhen einzelner Schichten und der konstruktive Nachweis stehen aus.

### 14. Dezember 2026 · BIM-10 und UX-02 · Schnitte am Bauteil mitführen

Im [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) folgen die über die Eigenschaften erzeugten Querschnitte der Wand, Tür, dem Fenster oder dem geraden Treppenlauf. `src/querschnitt/bezug.rs` prüft die Objektkennung und führt aktive und benannte Achsen beim Einbau eines Modellstands nach. Die Rücknahme erfasst die Bindung im selben Schritt wie die Geometrie. `src/querschnitt/linien.rs` zeigt fehlende Bezüge und erlaubt das Lösen der Arbeitsachse. Frei gezeichnete Achsen behalten ihre Lage. Das erneute Zuordnen einer verwaisten Linie zu einem Ersatzbauteil und geknickte Schnittverläufe bleiben offen.

### 14. Dezember 2026 · UX-02 und BIM-10 · Benannte Modellachsen und parallele Gebäudeschnitte

Im [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) lassen sich eigene Schnittlinien im Projekt merken und neben dem Arbeitsschnitt betrachten. `src/querschnitt/linien.rs` hält den Bildausschnitt und den Zeichnungsspeicher für B–B getrennt. Das Änderungsjournal erfasst die Linien. Die Dateiprobe prüft zwei Achsen in einer lokalen .kplan-Datei, die Bedienprobe prüft das Entfernen der Treppe bei laufendem Vergleich. Automatisches Nachführen einer Schnittachse beim Verschieben des zugehörigen Objekts und gemeinsame Ausgabe beider Schnitte auf einem Blatt bleiben offen.

### 14. Dezember 2026 · UX-02 und BIM-10 · Bis zu vier Modellansichten

Über **Teilen** lassen sich im [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) zwei Grundrisse, Schnitt A–A und 3D gemeinsam nutzen. `src/flaeche/teilung/raster.rs` ordnet die Flächen mit verschiebbaren Trennlinien an. `src/flaeche.rs` unterscheidet beim Größenwechsel eingepasste und manuell gewählte Ausschnitte. Bedienproben in `src/flaeche/teilung/probe.rs` prüfen Geschosswechsel, Modellrotation und Größenänderungen. Individuell gespeicherte Anordnungen und mehrere unabhängige Schnitte bleiben offen.

### 14. Dezember 2026 · BIM-10 und UX-02 · Treppe als Modellobjekt

Im [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) öffnet die Auswahl eines geraden Laufs im Grundriss oder Schnitt die Eigenschaften rechts. `src/flaeche/teilung/lauf.rs` verwendet dieselbe Treppe für Lauflänge, Richtung, Kopfhöhe und Deckenaussparung. Die Bedienprobe in `src/flaeche/teilung/probe.rs` dreht den Lauf im Gebäudeschnitt um und prüft die Lage des Treppenlochs und die Rücknahme. Mehrläufige Varianten bleiben im bisherigen Variantenwerkzeug.

### 14. Dezember 2026 · BIM-10 · Decken im Bestand bei festen Fußbodenhöhen ändern

Im [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) lässt sich die Oberkante des Fertigfußbodens beim Ändern der Geschossdecke halten. `src/ebenen.rs` passt die lichte Höhe darunter an. `src/typen.rs` führt die Höhe als lokale Abweichung. Inspektor und gebundener Agentenauftrag verwenden dieselbe Operation. Tests in `src/flaeche/teilung/decke.rs` und `src/begleitung/gespraech/platte.rs` prüfen Folgegeschosse, Wandhöhen, Treppen und Rücknahme. Die Wahl gilt für eine Bearbeitung. Ein dauerhaftes System frei gesetzter Höhenbindungen bleibt offen.

### 14. Dezember 2026 · BIM-10 · Deckenauftrag während der Zeichenarbeit

Die [Deckenbearbeitung](Test/UX-02/Modellarbeitsplatz.md) bindet eine ausgewählte Platte an das Astra-Gespräch. `src/begleitung/gespraech/platte.rs` prüft Kennung, Plattengeometrie, Höhen und Treppen gegen das laufende Modell. `src/ebenen.rs` berechnet die Folgen der Schichtänderung. Der Test am Hanghaus kombiniert eine Änderung der OG-Platte mit einer neuen Linie im EG. Gezielte Rücknahme und ein Konflikt nach manueller Änderung sind Teil der Probe. Mehrere gleichzeitig gebundene Platten bleiben offen.

### 14. Dezember 2026 · BIM-10 und UX-02 · Geschossdecken im Schnitt bearbeiten

Am [Hanghaus](Test/UX-02/Modellarbeitsplatz.md) verknüpft `src/schnittbild.rs` die tatsächlich getroffenen Plattenstücke mit dem Bauteil. In `src/flaeche/teilung/decke.rs` ändern Planer den Aufbau der Bodenplatte, der Geschossdecken und die Dicke der Dachplatte. `src/ebenen.rs` berechnet die Auswirkungen auf Folgegeschosse, Dach und Treppen. Der Testfall ändert die Rohplatte um 20 mm und den Estrich um 5 mm. Unterschiedliche Bodenaufbauten innerhalb einer Geschossfläche, Gefälle und freie Durchbrüche bleiben offen.

### 14. Dezember 2026 · BIM-10 und UX-02 · Bauteile im Schnitt auswählen

Im geteilten [Modellarbeitsplatz](Test/UX-02/Modellarbeitsplatz.md) zeigt der Schnitt die Geometrie des Hanghauses ohne den Seitenaufbau der Druckzeichnung. `src/schnittbild/arbeitsansicht.rs` verknüpft Schnittflächen von Wänden und Öffnungen sowie die Auftritte gerader Treppen mit dem Geschossmodell. `src/schnitt_ui.rs` nutzt diese Zuordnung bei der Auswahl. Die Planausgabe bleibt bemaßt. Weitere Schnittachsen und die Bearbeitung komplexer Treppen im gemeinsamen Modell bleiben offen.

### 14. Dezember 2026 · UX-02 · Geschosse im selben Maßstab vergleichen

Im [Modellarbeitsplatz](Test/UX-02/Modellarbeitsplatz.md) koppelt `src/flaeche/teilung.rs` bei Bedarf beide Grundrisse. Die Bedienprobe in `src/flaeche/teilung/probe.rs` verwendet das Haus am Hof. Zwei Ansichten lassen sich wieder unabhängig bewegen. Freies Andocken zusätzlicher Modellfenster bleibt offen.

### 14. Dezember 2026 · BIM-10 · Aufstand je Wand

Im [Modellarbeitsplatz](Test/UX-02/Modellarbeitsplatz.md) lässt sich eine Wand auf die Rohdecke oder den Estrich setzen. Die [Geometrieprüfung](Test/BIM-10/Entwurf.md) in `src/platte/boden.rs` liefert die Flächen für 3D, Schnitt und Schichtenliste. Am Hanghaus prüfen wir zusätzlich, ob eine manuelle Änderung den überholten Auftrag in `src/begleitung/gespraech/ausbau.rs` stoppt. Die Tragabsicht bleibt am Bauteil gespeichert. Lastabtrag, Material des Wandfußes und getrennte Beläge an Schwellen bleiben offen.

### 14. Dezember 2026 · BIM-10 · Bodenaufbau und Wandfuß

Die Flächen in `src/platte/boden.rs` bestimmen den Boden in 3D, im Geschossschnitt und in der Schichtenliste. Am [Hanghaus](Test/BIM-10/Entwurf.md) prüfen wir Belag, Estrich und Trittschalldämmung gegen die Nettoplatte. Der Testfall mit 25 cm Innenwand und 90 cm Durchgang prüft zusätzlich die Unterbrechung an der Wand und die durchlaufende Fläche in der Tür. Im [Arbeitsfenster](Test/UX-02/Modellarbeitsplatz.md) behalten Detailmarken beim Zoomen ihre Bildschirmgröße.

Dieser erste Stand nimmt eine Rohdecke an. Die Auswahl je Wand folgt im Eintrag darüber. Getrennte Beläge an Schwellen und Bauteile mit veränderlicher Neigung bleiben offen.


### 14. Dezember 2026 · BIM-10 · Deckenrand aus dem Wandmodell

Der Geschossschnitt übernimmt die Körper für Plattenrand, Dämmung und Putz aus derselben Geometrie wie 3D und Mengenermittlung. Zusätzliche Konturpunkte auf geraden Kanten lassen die Gehrungen intakt. Im [Modellarbeitsplatz](Test/UX-02/Modellarbeitsplatz.md) lässt sich eine passende Außenwand bis zur Unterkante der Decke führen. Die [Abgrenzung](Test/BIM-10/Entwurf.md) beschreibt Rücksprünge, Typbindungen und offene Schichtanschlüsse. Referenzen sind das Wohnhaus am Hang und das Haus am Hof.


### 14. Dezember 2026 · Modellarbeit vor weiteren Agentenfunktionen

BIM-10 erhält Vorrang. Zuerst müssen sich Bauteile im gemeinsamen 3D-Modell zuverlässig konstruieren, ändern und in mehreren Ansichten prüfen lassen. CAD-10 und UX-02 liefern dafür die Werkzeuge. ENT-01 und LAND-01 bleiben als Referenz für das Hanghaus erhalten. Änderungen an Agenten sollen dieselben Modelloperationen verwenden.

- Erster [Modellarbeitsplatz](Test/UX-02/Modellarbeitsplatz.md) in `src/flaeche/teilung`, `src/arbeitsplatz.rs`, `src/querschnitt.rs` und `src/schnitt_ui.rs`. Zwei Flächen, Schnitte aus dem Modell, gerade Treppe mit Deckenöffnung und geometrischer Wandkopf.
- Nächste Abnahme am Hanghaus. Schichten an Deckenrand, Auflager und Öffnungen in 3D durchgängig verbinden. Geänderte Konturen, unterschiedliche Geschosshöhen und Rücknahme in Grundriss, Schnitt und 3D vergleichen. Keine unabhängigen Ersatzzeichnungen als Abnahme.
- Danach mehrere frei platzierte Treppen, Podeste und Öffnungen im selben Modell, mehrere benannte Schnitte und frei kombinierbare Ansichten. Die Oberfläche weiter an den ursprünglichen Plan- und Schnittentwurf angleichen. Bildzeiten und Eingabeverzögerungen auch an großen Modellen messen.


### 14. Dezember 2026 · Astra plant Varianten für das Hanghaus

**ENT-01 mit LAND-01** · Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` übersetzt der [Variantenplaner](src/entwurf/dialog/planer.rs) deutsche und italienische Raumwünsche in ein bearbeitbares Raumprogramm. Der [Dialog](src/entwurf/dialog.rs) nutzt dieselben lokalen Grundrisse für manuelle und agentengestützte Vergleiche. [Bedienung](Test/ENT-01/Entwurf.md) und [Versuch H1](Test/ENT-01/Pruefbericht.md) dokumentieren Eingang, Flur und Flächen. Freie Außenkonturen und die Planung mehrerer Geschosse in einem Auftrag bleiben offen.

### 14. Dezember 2026 · Eingänge am Hang vergleichen

**ENT-01 und LAND-01** · Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` vergleicht der [Entwurfsdialog](src/entwurf/dialog.rs) beim Hanghaus H1 die [Außentüren](src/entwurf/varianten.rs) am vorhandenen Gelände. Die [Höhenauswertung](src/entwurf/dialog/zugang.rs) berücksichtigt beide Pfosten und die Mitte und schlägt eine EG-Höhe vor. Die [Anleitung](Test/ENT-01/Entwurf.md) beschreibt den Vergleich. Zuwegung, Podest und Entwässerung bleiben offen.

### 14. Dezember 2026 · Wandansicht, Anschluss und Rücknahme per Diktat

**BIM-10 mit KI-05** · Auf dem Zweig `feature/ent-01-bim-10-land-01-hangentwurf` ergänzt die [Fachauswertung](src/begleitung/gespraech/fach.rs) für das Hanghaus Wandkanten, Treppenaussparung, Nettomengen und eine Wandansicht mit Maßkette. Das [Gespräch](src/begleitung/gespraech.rs) reiht die gezielte Rücknahme auf Deutsch und Italienisch hinter laufenden Aufträgen ein. [Bedienung und Grenzen](Test/KI-05/Astra.md) erläutern die Zuständigkeit der lokalen Berechnungen. Freie Durchbrüche, Bemessung und Mikrofonabnahme bleiben offen.

### 14. Dezember 2026 · Wandgruppe im Hanghaus geschossübergreifend bearbeiten

**KI-05 und KI-07 mit BIM-10** · Im [Hanghaus-Test](Test/KI-05/Astra.md) arbeitet Astra im Erdgeschoss weiter, während oben gezeichnet wird. Die [Wandgruppe](src/begleitung/gespraech/ausbau.rs) umfasst eine untypisierte Wand, eine mittige Tür und einen geometrischen Anschlussvermerk. [Gezielte Rücknahme](src/begleitung/gespraech.rs) schützt spätere unabhängige Änderungen. Die [lokale Sprachausgabe](src/begleitung/gespraech/voice.rs) nutzt installierte Stimmen. Typbindungen, Aussparungen, Fachbemessung und die Sprachabnahme bleiben offen.

### 14. Dezember 2026 · Astra im laufenden Grundriss

**KI-05 und KI-07 in Prüfung** · Auf `feature/ent-01-bim-10-land-01-hangentwurf` ergänzt [Astra direkt](Test/KI-05/Astra.md) die bisherige Einzelvorschau. Der [Gesprächsmodus](src/begleitung/gespraech.rs) verarbeitet Sätze seriell und kann Planung und Gegenprüfung parallel ausführen. [Kontozugriff](src/konto/astra.rs) und Dialog bleiben getrennt. Testmodell ist eine synthetische Wand mit einem weiteren, manuell gesetzten Abschnitt. Offen bleiben die Sprachabnahme, weitere Bauteilklassen und die Bedienung über Geschosswechsel hinweg.

### 14. Dezember 2026 · Wandaufträge beim Zeichnen verfolgen

**KI-05 in Prüfung** · Im Grundriss zeigt die [Agentenleiste](src/begleitung.rs) laufende Plan- und Detailarbeit. [Wandbegleitung testen](Test/KI-05/Wandbegleitung.md) führt durch drei aufeinander bezogene Korrekturen am synthetischen Beispiel. Die [Aufnahme](src/mikro.rs) ist freiwillig. Lokale Regeln, parallele Geometrie- und Aufbauprüfung und externe Modellaufträge bleiben unterscheidbar. Offene Punkte sind der deutsch-italienische Mikrofontest, freie Rückfragen an ein Sprachmodell, frei versetzte Bezugskanten und typgebundene Wände mit Öffnungen.

### 14. Dezember 2026 · ChatGPT-Plannutzung mit Astra im CAD bestätigt

**KI-07 bleibt in Prüfung** · Der [Kontotest](Test/KI-07/Pruefung.md) zeigt beim bestätigten Fensterauftrag das gemeldete Modell sowie verfügbare Eingabe- und Ausgabetokens. Er unterscheidet ein gemeldetes Limit von einer vorübergehend nicht verfügbaren Kontingentprüfung. Der [Live-Test](Test/KI-07/Pruefung.md) bestätigte den Modellabruf und zwei Astra-Aufträge über den ChatGPT-Plan. Fenster 21 wurde im Beispielhaus um 150 mm nach links versetzt und der gespeicherte Stand geprüft. Abbruch, Limit, Kontowechsel und Abmeldung bleiben als persönliche Prüfungen offen. Keine Kontodaten oder Projektdateien ins Repository übernehmen.

### 14. Dezember 2026 · Fenster aus dem Raumprogramm im Entwurf prüfen

**ENT-01 mit Vorarbeit für BIM-14, KI-08 und UX-02** · Auf `feature/ent-01-bim-10-land-01-hangentwurf` verbindet [die lokale Entwurfssuche](src/entwurf/varianten.rs) Fensterziele mit der Raumaufteilung. In der [Vorschau](src/entwurf/dialog/fenster.rs) lassen sich Öffnungen vor der Übernahme im Grundriss und in 3D bearbeiten. Beide Ansichten lesen dieselben [Bauteile](src/entwurf.rs). Der [Prüffall](Test/ENT-01/Fenster.md) verwendet ein synthetisches Wohnhaus mit drei Varianten. Fensteranteil bezeichnet die Rohbauöffnung bezogen auf die Bodenfläche. Rahmen, Verschattung und Tageslicht sind separat zu prüfen.

**Nächste Abnahme** · Fenster parametrisch mit der Wand und dem Schichtanschluss verbinden. Nach einer Breitenänderung Rohbauöffnung, Laibung, Beschattung und Bestellliste gemeinsam prüfen. Die vollständigen Pakete BIM-14 und KI-08 bleiben offen.

### 14. Dezember 2026 · H1 mit Maßketten, Anbaugründung und Bauablauf

**BIM-09, BIM-19 und Planausgabe** · [Bauablauf](src/phasen/bauzeit.rs) ergänzt den Ostanbau um drei an Wände und Plattenunterseite gebundene Streifen. Die [Maßketten](src/phasen/massketten.rs) zeigen Gesamt-, Achs- und Öffnungsmaße. Teilmaße werden für jede Wand getrennt geprüft. Der Referenzfall verfolgt Tür 11 und Fenster 16 über R8 bis R11. [Ablauf und Grenzen](Test/ENT-01/Umbau.md) beschreiben den synthetischen Test. BIM-19 bleibt bis zur fachlichen Prüfung in Prüfung.

**Weitere Abnahme** · Das Baugrundmodell und die vorhandene Kellergründung mit einem freigegebenen Projekt abgleichen. Schnittstellen zu Aushub, Baugrubensicherung und Statik nachweisen. Parallele Bauabschnitte mit unterschiedlichen Provisorien, veränderten Zugängen und alternativen Terminfolgen ergänzen. Maßketten an schiefwinkligen und gekrümmten Fassaden prüfen.

### 14. Dezember 2026 · H1 mit fünf Modellständen und Ostanbau

**BIM-19 in Prüfung** · Die [Umbauakte](src/phasen/studio.rs) führt Genehmigungsplan, Aufmaß, Zwischenstand und Varianten mit Quelle. Zwei Stände lassen sich vergleichen. Entscheidungen bleiben im Protokoll. [Eingriffe](src/phasen/eingriff.rs) aus manueller Eingabe und [lokalen Aufträgen](src/phasen/auftrag.rs) durchlaufen dieselbe Vorschau. Die [räumliche Kontrolle](src/raum/umbau.rs) ergänzt den Grundriss um vier Fassaden und zwei Gebäudeschnitte. Die [A3-Mappe](src/phasen/ausdruck.rs) enthält die sichtbaren Modellunterschiede sowie Listen aus dem gewählten Modellpaar. [Ablauf, Tests und Grenzen](Test/ENT-01/Umbau.md).

**Nächste Abnahme** · Zeitlich befristete Türschließung und Fensterersatz über mehrere Bauzustände prüfen. Deckungsgleiche Ersatzbauteile im räumlichen Vergleich kenntlich machen. Vollständige Maßketten, Höhenkoten, Dachdetails und die örtlichen Einreichunterlagen mit einem freigegebenen Referenzakt gegenprüfen. Die synthetische Akte liefert keine Genehmigung oder statische Freigabe.

### 14. Dezember 2026 · H1 als Umbau mit Bestand, Gelb-Rot und Endstand

**BIM-07 und BIM-19** · [Bestand und Umbau](src/phasen/ansicht.rs) zeigt je Geschoss den festgehaltenen Ausgangsstand, den Projektvergleich, den Endstand und zwei getrennte Arbeitslisten. Die [Zeichenwerkzeuge](src/phasen/werkzeug.rs) bearbeiten das Zielmodell. Der Bestandsplan bleibt bei der Bearbeitung erhalten. [Wandschnitte](src/phasen/schnitte.rs) vergleichen die geschnittenen Wandflächen einschließlich der Öffnungen. Die [H1-Prüfung](Test/ENT-01/Umbau.md) umfasst die Verlegung einer Trennwand und einer Tür im EG mit Rücknahme, Speicherung und wieder eingelesenen Plänen.

**Nächste Abnahme für BIM-19** · Vermessenen und genehmigten Bestand getrennt mit Dokumenten und Abweichungen halten. Teilabbruch einer durchgehenden Wand ohne vollständige Ersatzmenge modellieren. Die Phasen auf Dach, Platten, Treppen, Tragwerk, Ausbau und Technik erweitern. Schnittachsen frei paarweise bearbeiten. Bemaßung, Raumflächen, Ansichten, Eingriffslegende, lokale Verfahrensregeln und Ausnahmen an einem freigegebenen Referenzakt prüfen. Temporäre Bauzustände und Varianten bleiben offen.

### 14. Dezember 2026 · H1 ausbauen und als Variante prüfen

**BIM-16 und LAND-07** · Zwei gegenläufige Läufe mit gemeinsamem EG-Podest und berechneten Plattenöffnungen. Die Kellerplatte bestimmt die Grubensohle, die Vermessung den oberen Anschluss der Böschung. [Treppen und Podest](src/baukoerper/ausbau.rs) und [Erdarbeiten](src/gelaende/erdarbeit/keller.rs).

**BIM-12, BIM-13 und DET-01** · Im zweiten Schritt folgen [Schichten](src/baukoerper/ausbau/schichten.rs) mit [Deckenrand und Traufe](src/baukoerper/ausbau/anschluss.rs), [Dachformen und Aufbauten](src/baukoerper/ausbau/dach.rs) und die [gemeinsame Vorschau](src/baukoerper/ausbau/dialog.rs). Am Windows-Einstieg unter **Architektur → 3D → Haus ausbauen** lassen sich die vier Bereiche zusammen oder einzeln prüfen. Das lokale Modell schlägt auf Wunsch Schichtdicken vor. Die numerische Änderung läuft durch denselben Prüfschritt wie eine Handeingabe. [Versuch und Grenzen](Test/ENT-01/Pruefbericht.md).

**Nächste Abnahme** · Austritte, Türschwenken, Geländer und nutzbare Raumflächen im Grundriss koordinieren. Die Grube bei Änderungen am Keller mitführen und Bruchlinien an der Böschung exakt verschneiden. Anschließend den Materialverlauf von der Deckenstirn bis zur Traufe als einzelne Körper einschließlich Laibung und Abdichtung im Schnitt prüfen. Die fünf Gesamtpakete bleiben bis zur jeweiligen Praxisprüfung offen.

### 14. Dezember 2026 · Vom H1-Grundriss zum mehrgeschossigen Haus

**ENT-01, BIM-10 und LAND-01 · aktiv** · Der [Aufbau](src/ebenen/aufbau.rs) wandelt die Entwurfsplatte in die Kellerbodenplatte um, ordnet das Erdgeschoss neu zu und ergänzt das Obergeschoss. Fenster und Innentüren erhalten eigene Geschossbezüge. Der Giebel schließt die Dachplatte bis zur geneigten Dachunterseite. Änderungen der lichten Höhe und der Dachplattendicke führen den Dachabschluss mit. Die vorhandenen Geländepunkte bleiben erhalten. [Bedienung und Grenzen](Test/ENT-01/Mehrgeschossig.md) sowie [Prüfbericht](Test/ENT-01/Pruefbericht.md).

Dieser frühere Stand ist die Grundlage für den oben beschriebenen H1-Ausbau. Lichtschächte, Gründung und Ortgang bleiben offen. Die geometrische Prüfung ersetzt keine bautechnische Freigabe. Die umfassenderen Pakete BIM-11 bis BIM-16 bleiben separat zu prüfen.

### 14. Dezember 2026 · Fassadenvarianten und lokales Diktat

**ENT-01, BIM-10 und LAND-01 · aktiv** · Der [Entwurf am Hang](Test/ENT-01/Entwurf.md) kann eine Außenwand als [Folge gerader Kreissehnen](src/entwurf/fassade.rs) führen. Der Nutzer vergleicht den geänderten Grundriss mit den früheren Varianten. Innenachsen treffen auf die neue Außenkontur. Die Lage der übrigen Hausecken und das Gelände bleiben erhalten. Die lokale Sprachaufnahme liefert vor der Übernahme einen editierbaren Text. Der [lokale Agent](src/entwurf/raumauftrag.rs) extrahiert daraus Räume, Flächen und Nachbarschaften. Die Variante wird erst nach Prüfung des Raumprogramms berechnet. Die [Lagekontrolle](src/gelaende/erdarbeit/entwurfsort.rs) vergleicht benannte Festpunkte mit Sollpositionen und zeigt die größte Abweichung getrennt von der Höhenkontrolle. Bei fehlenden Lagepunkten erscheint eine Warnung. Der [Windows-Test am Hanghaus](Test/ENT-01/Pruefbericht.md) ergab drei Varianten aus synthetischer Skizze und Freitext mit lokalem Sprachmodell. Beide gespeicherten Beispielstände enthalten dasselbe Gelände mit 25 Punkten und dem Bezugsniveau 640 m. Offene Abnahmen betreffen durchgehende gekrümmte Bauteile, geneigte Wandflächen, Schichtanschlüsse, reale Aufnahme- und Lageprüfungen sowie den autorisierten Astra-Auftrag.

### 14. Dezember 2026 · Vom vermessenen Hanggrundstück zum Gebäudeentwurf

**ENT-01, LAND-01 und BIM-10 · aktiv** · Im Zweig `feature/ent-01-bim-10-land-01-hangentwurf` verknüpft der [Entwurfsdialog](src/entwurf/dialog.rs) das [Vermessungsmodul](src/gelaende/erdarbeit/entwurfsort.rs) mit dem [Geschossmodell](src/entwurf.rs). Der [Durchlauf am Hanghaus](Test/ENT-01/Entwurf.md) umfasst die Kontrolle der Geländehöhen, Raumvorschläge, Wandstärken und die gemeinsame Übernahme. Der Entwurf soll im nächsten Schritt auch komplexe Wandachsen und Anschlüsse unter einem geneigten Dach unterstützen. Für die Abnahme fehlen reale Vermessungen, vollständige Lage- und Höhenreferenzen, Live-Prüfung mit freigegebenem Bild und Diktat sowie die konstruktive Wandbearbeitung.

### 14. Dezember 2026 · Zwei Bauphasen am Hanghaus

**LAND-01 mit Teilfunktionen aus LAND-06 und LAND-07** · Unter **Wohnhaus am Hang → Gelände in 3D bearbeiten → Bauphasen am Hang** lassen sich eine frei gezeichnete Sohle und der spätere Aushub für einen Anbau im selben Modell untersuchen. Fünf Bohrungen liefern den [Schichtkörper und Profilschnitt](src/gelaende/erdarbeit/hanghaus/formen/boden.rs). Der [Grubenschnitt](src/gelaende/erdarbeit/hanghaus/formen/grube.rs) ermittelt pro Phase nur den zusätzlichen Aushub. Die [Mengenbilanz](src/gelaende/erdarbeit/hanghaus/formen/phasen.rs) führt unbekanntes Material gesondert. Ein lokales Prüfblatt enthält die Quellen und die [Vorprüfung gerader Böschungsflanken](src/gelaende/erdarbeit/hanghaus/formen/nachweis.rs).

[Bedienung, Rechenproben und Grenzen](Test/LAND-07/Bauphasen.md) · [Geländemodul](src/gelaende/). Die Paketabnahme bleibt offen. Weiterzuführen sind insbesondere die fachliche Zuordnung wechselnder Schichten, Grundwassermodell, Verbau, räumliche Hinterfüllung, Gesamtstabilität und unabhängige Prüfung. Die ältere Liste offener Arbeiten unten beschreibt jeweils den Stand des damaligen Versuchs.

### 14. Dezember 2026 · Eigene Grundstücke und mehrere Geländeformen

**LAND-01 mit Teilfunktionen aus LAND-02, LAND-06 und LAND-07** · Im [Geländemodul](src/gelaende/) erweitert der lokale CAD-Arbeitsbereich den [Geländekern](src/gelaende/erdarbeit/hanghaus/formen.rs), den [Standortimport](src/gelaende/dialog.rs) und die [3D-Bearbeitung](src/gelaende/erdarbeit/hanghaus/formen/ansicht.rs). Messung, Zielnetz und neue Planungspunkte bleiben getrennt. Anwender können Bruchkanten erzwingen, mehrere Böschungen, Mauern und Baugruben bearbeiten und Bohrprofile mit Quelle und Grundwasserstand hinterlegen.

Die Referenzfälle sind das **Wohnhaus am Hang → Gelände in 3D bearbeiten → Hof mit zwei Gruben** und ein [L-förmiges Grundstück](Test/LAND-02/L-Hof.csv). Die Mengen für überschneidende Gruben dürfen sich nicht doppelt zählen. [Bedienung, Vergleichsrechnungen und Prüfgrenzen](Test/LAND-02/Freies-Gelaende.md). Der Prototyp bleibt beim laufenden Referenzfall LAND-01. Innere Aussparungen, Bauphasen, Bodenmodelle und die unabhängige Standsicherheitsprüfung bleiben offen.

### 14. Dezember 2026 · Gelände am Hanghaus direkt bearbeiten

**LAND-01 mit Teilfunktionen aus LAND-02 und LAND-07** · Im [Geländemodul](src/gelaende/) bearbeiten wir das synthetische Hanghaus H1 weiter. Die vier Werkzeuge für Höhenpunkte, Böschung, Stützmauer und Baugrube teilen sich eine 3D-Vorschau. Der Prüfstand vergleicht Abtrag und Auftrag mit dem bisherigen Projektstand und weist den Aushub separat aus. Die Freigabe lässt sich als ein Schritt zurücknehmen. [Bedienung, Gegenrechnung und Prüfgrenzen](Test/LAND-02/Pruefbericht.md).

Der lokale CAD-Zweig erweitert den Einstieg, die Projektprüfung und [das Geländemodell](src/gelaende/erdarbeit/hanghaus/formen.rs) mit [Editor](src/gelaende/erdarbeit/hanghaus/formen/dialog.rs), [3D-Ansicht](src/gelaende/erdarbeit/hanghaus/formen/ansicht.rs) und [Grubenschnitt](src/gelaende/erdarbeit/hanghaus/formen/grube.rs). Die Arbeit bleibt beim Referenzfall LAND-01. Für LAND-02 fehlen insbesondere freie Bruchkanten und allgemeine Bearbeitungsgrenzen. Für LAND-07 sind unter anderem Bodenarten, Verbau, Hinterfüllung, mehrere Bauphasen und unabhängige Abnahmen offen.

### 14. Dezember 2026 · Wohnhaus am Hang

**LAND-01** · Im [Geländemodul](src/gelaende/) entsteht der erste lokale Prüffall für Messbezug und Kontrollpunkte. Das [Hanghaus](Test/LAND-01/Hanghaus.md) arbeitet mit 25 synthetischen Messpunkten, vier getrennten Kontrollpunkten und einer geplanten Oberfläche. Der Anwender prüft den Höhenversatz von 30 cm gegen einen lokalen Vorschlag zum Erdmassenausgleich. Änderungen betreffen den Projekteinstieg, `src/gelaende/erdarbeit/hanghaus.rs`, die 3D-Seitenleiste und die Höhenkontrolle in den Erdarbeiten. [Prüfbericht](Test/LAND-01/Pruefbericht.md).

Offen bleiben insbesondere amtliche Höhenbezüge, Achsen- und Einheitenprüfung beim Fremdimport, LandXML, GNSS und die Verknüpfung mit großen Aufnahmen. Das Beispiel nimmt einzelne Funktionen von LAND-05 und LAND-08 vorweg. Es verwendet eine vereinfachte Parzelle mit festen Anschlusspunkten. Die Abnahmen für das vollständige Hanggrundstück bleiben offen.

### 14. Dezember 2026 · Grundstück und Varianten

**LAND-01 bis LAND-12** · Die Pakete für die allgemeine Grundstücksplanung sind geplant. Die Reihenfolge für den Einstieg ist Messbezug, bearbeitbares Geländemodell und Höhenplanung am Hanghaus. Parallel dazu kann ENT-02 die Flurstücke bereitstellen. BIM-08 behält seine [bisherige Abgrenzung](Test/BIM-08/Pruefbericht.md). Die Offline-Ansicht wurde bei fünf Fensterbreiten mit Fachfiltern und Direktlink in Edge geprüft.

**ENT-01** · Im [Entwurfsmodul](src/entwurf/) erproben wir den [Flächenvergleich](Test/ENT-01/Entwurf.md) am 12 × 9 m großen Haus. Die lokale Suche in `src/entwurf/varianten.rs`, der Dialog und `src/raumdaten.rs` führen Wünsche und CAD-Raumbuch zusammen. [Prüfstand und offene Punkte](Test/ENT-01/Pruefbericht.md). Eine echte Tageslichtberechnung, mehrgeschossige Entwürfe und die Prüfung am angemeldeten Astra-Konto bleiben offen.

### 13. Dezember 2026 · Entwerfen ab der ersten Skizze

**ENT-01** · [Entwurfsmodul](src/entwurf/) für den gemeinsamen Entwurf unter `src/entwurf`. Referenzfall ist ein eingeschossiges Wohnhaus. KI-08 und ENT-02 bis ENT-05 bleiben eigenständige Abnahmen. Die vorgezogenen Einstiege werden in ENT-01 erprobt.

### 13. Dezember 2026 · Gemeinsamer Entwicklungsstand

- **Prüfstand** · Die lokale Windows-Regression auf dem Quellstand von `main` umfasst 848 bestandene Rust-Tests. Davon entfallen 734 auf die Anwendung, 46 auf das Aufmaß, 50 auf die Geometrie und 18 auf den Bildkern. Die Anwendungsoptimierung war für diesen Funktionstest deaktiviert. Leistungsziele und externe Abnahmen bleiben separat zu prüfen.
- **ENE-03** · Im [Modul für Bauteilanschlüsse](src/analyse/ENE-03.md) wird die Geometrie für die Analyse vorbereitet. Änderungen an `Bibliothek/` und `src/analyse/` vorher abstimmen. ENE-01 und ENE-02 bleiben als Voraussetzungen für die fachliche Umsetzung offen.
- **BIM-09** · Gründung im Wohnhaus und Anbau mit Schnitt, Mengen und IFC geprüft. [Ergebnisse und fachliche Grenzen](Test/BIM-09/Pruefbericht.md)
- **REN-04** · Das Fassadenfeld ist im Renderstudio verfügbar. Die letzte Sichtprüfung der verfeinerten Kontur steht aus. [Vergleich und Bildkontrolle](Test/REN-04/Pruefbericht.md)
- **BIM-10** · [Wandformen](src/baukoerper/wandform/) für die Wandgeometrie unter src/baukoerper/wandform. Prüffall ist eine ansteigende, geneigte Wand mit Öffnung. Bedienung und Einbindung in das Gebäudemodell bleiben offen.
- **Parallele Arbeit** · BIM-11 und BIM-12 sind Kandidaten für die nächste Abstimmung. Vor der Übernahme die Abhängigkeiten prüfen und gemeinsame Änderungen am Höhenbezug und an Bauteildaten absprechen. [Ablauf](../CONTRIBUTING.md)

**0.9.9 · Fensterfamilien** · Die [Prüfung am Wohnhaus](Test/CAD-11/Pruefbericht.md) vergleicht zwei Modellstände, eine abweichend breite Öffnung und den Vorschlag der lokalen KI. Getrennte Freigabe und Rücknahme, unabhängige IFC-, SVG-, DXF- und Mengenkontrolle. 830 Rust-Tests und 1.204 Windows-Aufnahmen. Übungsdatei starten (`KIONOV-Fenster.cmd`, lokal) · [Anleitung](Test/CAD-11/Fensterfamilien.md).

**0.9.9 · Licht, Oberfläche und KI-Bildbearbeitung.** Direkt ins Renderfenster (`KIONOV-Rendern.cmd`, lokal) oder in 3D **Rendern** wählen. Der [Bildvergleich](Test/REN-02/Vergleich.html) stellt sechs Paare mit demselben Blick gegenüber. Im [Wohnhaus](Test/REN-02/Pruefbericht.md) konnten 37.686 Eckpunkte nach der Übergabe an Blender geprüft werden. Der [lokale KI-Auftrag](Test/REN-03/Pruefbericht.md) änderte Fassade, Rahmen, Himmel und Fensterlicht. Nach der Korrektur waren alle 576.000 Bildpunkte mit dem von Hand erzeugten Bild identisch. Bei der neuronalen Entrauschung sank die Streuung an gleichmäßigen Flächen um rund 86 %. Der Bildmodus ist auf 65.536 Zeichnungsobjekte begrenzt. Das persönliche Konto und freie generative Fotomontagen wurden damit nicht geprüft. [Bedienung](Test/REN-02/Rendern.md)

**0.9.9 · Licht und Material** · Die Windows-Vorschau (`KIONOV-plan-0.9.9-Atelier.exe`, lokal) öffnet eine eigene Kopie des Wohnhauses (`Lokal/Uebungen/0.9.9-Atelier.kplan`, lokal). In 3D steht **Rendern** bereit. 30 Fensteransichten (`Test/REN-02/Atelier-3/Fensterkontrolle.json`, lokal), gespeicherte Szene mit belegter Geometrie (`Test/REN-02/Innenlicht-01/Blenderkontrolle.json`, lokal) und drei freie Aufträge aus der isolierten lokalen Sprachprobe (`Test/REN-03/Sprachprobe-01/Pruefung.json`, lokal). Die [Anleitung](Test/REN-02/Rendern.md) beschreibt auch den laufenden Ausbau für [Innenansichten](Test/REN-02/Standpunkt-Entwurf.md). Die Prüfung des integrierten Standorts und die gemeinsame Regression laufen. Die Arbeit an [Fensterfamilien](Test/CAD-11/Entwurf.md) wird wieder aufgenommen.

**0.9.9 · Dachrand und Giebel** · [Prüfbericht](Test/REN-01/Pruefbericht.md) mit 21 Bildpaaren und zwei unabhängig nachgerechneten IFC-Wänden. Keine durchgehende Teilungsfuge im geprüften Putz. Ein modellierter Wandabschluss folgt der Dachneigung und dem First über der L-förmigen Platte. 796 Rust-Tests und 42 zusätzliche Fensteransichten. **Strg+K → Giebel schließen** öffnet die Korrektur für vorhandene Häuser.

**0.9.9 · Bauteilgriffe und Außenputz** · [Am Bauteil ändern](Test/CAD-10/Bauteilgriffe.md) verbindet Griff, direkte Zahleneingabe, Sprachauftrag und korrigierbare Vorschau für Fenster und Türen in vier Ansichten. Im [Prüfbericht](Test/CAD-10/Pruefbericht.md) stehen der lokale KI-Versuch, sieben Dateistände und die unabhängigen IFC-Maße. 791 Rust-Tests und 987 Fensteraufnahmen. Die Bildkontrolle (`Test/REN-01/Aussen-2/Pixel.json`, lokal) vergleicht durchgehende und geteilte Putzflächen. Am Wohnhaus wird außerdem ein offener Dachabschluss bearbeitet.

**13. Dezember 2026 · Außenansichten und Rendering.** [Verschneidung](Test/CAD-09/Pruefbericht.md) mit schrägem Schacht und geprüftem Wiedereinstieg ins Haus. Bei der Außenansicht sind interne Wandsegmente sichtbar. [Fassade, Renderausgabe und KI](Test/REN-01/Entwurf.md) erhalten Vorrang. Der Entwurf für Fensterfamilien bleibt gesichert. Er wird nach dieser Korrektur wieder aufgenommen.

### 0.9.9 · CAD-07 · Wände und Öffnungen gemeinsam umformen

**13. Dezember 2026** · Arbeitsbuild Umformen (`KIONOV-plan-0.9.9-Umformen.exe`, lokal) mit [Übungsdatei und Ablauf](Test/CAD-07/Umformen.md) über Strg+K → Umformen. Vier Wände und vier Öffnungen als Gruppe spiegeln und drehen, Wand teilen und verlängern, Stirnseite strecken. An der Terrassenkontur eine Ecke tangential runden und eine kubische Kante exakt nach Weglänge teilen. Die lokale KI ordnete beim zweiten Lauf 87°, 18 m und 4,25 m identisch zur direkten Eingabe zu. Nach der Korrektur auf 83,5° wurden die fünf Austauschstände, 43 Türschwenkbögen und die Revisionen unabhängig geprüft. [Prüfbericht](Test/CAD-07/Pruefbericht.md) mit Grenzen und Messdaten.

**GPU-07** · Mit der [Schnittbox](Test/GPU-07/Schnittbox.md) lässt sich Tür #127 hinter der Außenwand auswählen und im Grundriss weiterbearbeiten. In der [Gegenprobe](Test/GPU-07/Pruefbericht.md) stimmten 85 von 85 Treffern. Der optimierte Stand (`KIONOV-plan-0.9.9-Schnittbox.exe`, lokal) bestand 744 Rust-Tests. Bei 500.000 Objekten bleiben Bildzeiten über 20 ms und einzelne Modelländerungen über 50 ms offen. **CAD-07**, **CAD-09** und **CAD-10** führen die Bearbeitung in Plan, Schnitt und 3D weiter.

**CAD-06** · Beim [Zeichnen mit Fang und Bezugsachsen](Test/CAD-06/Fangpunkte.md) stimmen die schrägen Seiten und die Höhe des Anbaus in beiden Eingabewegen überein. Die [Gegenprobe](Test/CAD-06/Pruefbericht.md) enthält 2.048 Treffer in den beiden Büroparks. **CAD-08** · [Profilkörper](Test/CAD-08/Profilkoerper.md) unterstützen Extrusion, Rotation und Profilführung. Sechs unabhängige [Volumen- und Schnittvergleiche](Test/CAD-08/Pruefbericht.md), der freie lokale KI-Auftrag und die Korrektur von 320 auf 360 mm sind dokumentiert. 0.9.9 Profilkörper (`KIONOV-plan-0.9.9-Profilkoerper.exe`, lokal) hat 728 Rust-Tests bestanden. **GPU-07** bleibt aktiv. **CAD-07** und **CAD-09** erweitern die nachträgliche Bearbeitung und das Verschneiden von Körpern.

**BIM-08** · [Abtrag und Auftrag](Test/BIM-08/Gelaende.md) vergleicht den Bestand mit einer geneigten Ebene oder einem zweiten Gelände. Im [Prüfbericht](Test/BIM-08/Pruefbericht.md) sind die drei Bauzustände des Keils, eine begrenzte Teilfläche, die Hofwiese, die Freigabe und die getrennte Nachrechnung belegt. **GPU-04** · [Maßstabsabhängige Darstellung](Test/GPU-04/Detailstufen.md) wählt die Stufen aus den projizierten Abmessungen. Die [Zoomprobe](Test/GPU-04/Pruefbericht.md) auf dem PC trifft an beiden Großmodellen das Fenster in allen 256 Zuständen. Die optimierte Version **0.9.9 Baugrund** hat alle 695 Rust-Tests bestanden. **CAD-08** bleibt aktiv. **CAD-06** und **GPU-07** folgen für die präzise Eingabe und das Arbeiten an verdeckten Bauteilen.

### 13. Dezember 2026 · Kurven im Grundriss

**CAD-05** · [Profile zeichnen](Test/CAD-05/Profile.md) verbindet Linien, Bögen, kubische Splines und Aussparungen mit dem Geschoss und dem gemeinsamen Änderungsverlauf. Im [Prüfbericht](Test/CAD-05/Pruefbericht.md) sind die Nische mit 30,64347 m², die unabhängige DXF- und SVG-Prüfung sowie die Korrektur des lokalen Modellauftrags belegt. Der optimierte Stand **0.9.9 Profile** hat 677 Rust-Tests bestanden. **CAD-08** entwickelt daraus bearbeitbare Körper. **BIM-08** und **GPU-04** laufen parallel.

**13. Dezember 2026 · Teilaktualisierung in 3D.** Unter Windows waren 653 Rust-Tests erfolgreich. Die [vier GPU-Messreihen](Test/GPU-05/Pruefbericht.md) belegen für einzelne Fensterverschiebungen bis zu 500.000 Objekte bei 132 von 132 Aufrufen unter 50 ms. Maximum bis zum GPU-Zeichenaufruf 35,27 ms. Die Probe erfasst keine physische Monitorlatenz. Das nächste GPU-Paket behandelt die maßstabsabhängige Darstellung der Fenster.

**13. Dezember 2026 · Gemeinsame Änderungen.** 0.9.9-Fenster (`KIONOV-plan-0.9.9-Fenster.exe`, lokal) hat die [Prüfung über zwei Geschosse](Test/KER-07/Pruefbericht.md) bestanden. Die Variante mit 107.904 Objekten hält bei 100 gespeicherten Fensterverschiebungen 200 Geometriewerte im Sitzungsjournal. Übersicht und Vorschau sind über die Suche erreichbar. Die nächsten konstruktiven Arbeiten betreffen freie Profile und Baugelände.

**13. Dezember 2026 · Bild und Öffnung.** Im Versuch mit dem [Bestandsagenten](Test/AUF-13/Pruefbericht.md) wurden die Bildgrenzen pixelweise verglichen. Die lokale KI ordnete Merkmale und Maße dem Fenster zu. Der kontrollierte Fehlerfall ließ sich zum selben Bauteil korrigieren. Für den Kontoweg fehlt die persönliche Anmeldung mit einem freigegebenen Bildmodell. Parallel zu Änderungsverlauf und GPU-Teilaktualisierung beginnt die Konstruktion geschlossener Profile mit Aussparungen.

**13. Dezember 2026 · 0.9.8 für Windows.** Lokaler Einstieg (`KIONOV-plan-0.9.8.exe`, lokal) mit 629 bestandenen Rust-Tests. [Zwei Räume](Test/AUF-14/Pruefbericht.md) aus einem synthetischen Scan nachmodellieren, [Änderungsfolgen](Test/KER-06/Pruefbericht.md) an Fenstern neu berechnen und [unabhängige Maßkontrollen](Test/AUF-16/Pruefbericht.md) auswerten. Der Test belegt die Auswertelogik für die Maßprüfung. Die Genauigkeit realer Aufnahmen und der fotografischen Rekonstruktion bleibt offen. Als Nächstes folgen das kompakte Objektjournal, Änderungen im GPU-Modell und die Prüfung von Bildausschnitten durch den Bestandsagenten.

**13. Dezember 2026 · Bestandswohnung.** [Wände, Öffnungen und Platten](Test/AUF-14/Pruefbericht.md) lassen sich aus dem synthetischen Testscan bearbeiten und gegen die Quellpunkte prüfen. [Änderungsfolgen](Test/KER-06/Pruefbericht.md) sind für die zugehörigen Wandberechnungen belegt. Bei AUF-16 funktionieren die [getrennten Prüfmengen und Freigabegrenzen](Test/AUF-16/Pruefbericht.md). Die geforderte Genauigkeit im vermessenen Bestand bleibt eine offene Praxisprüfung. AUF-13 erhält zuerst einen lokal prüfbaren Weg. KI-07 wartet weiter auf die persönliche Autorisierung.

**13. Dezember 2026 · GPU-02.** Der [Vergleich am Komplexmodell](Test/GPU-02/Pruefbericht.md) erfasst 142.400 einzeln auswählbare Öffnungen in drei gemeinsamen Geometrien. Die GPU-Geometriedaten der Öffnungskörper sinken um 93,4 Prozent. Vier optimierte Fahrten erreichen 59,89 bis 60,08 Bilder/s im Median und 17,82 bis 18,47 ms im 95. Perzentil. Für Möbel gibt es synthetische Netzproben. Der Platzierungsablauf gehört weiter zur Familienplanung. Die Arbeit an der Rückmodellierung von Bestandsräumen beginnt in AUF-14.

**13. Dezember 2026 · AUF-12.** [Bauteilquellen](Test/AUF-12/Bauteilquellen.md) mit einzeln prüfbaren Messungen, Ableitungen, Annahmen und korrigierten Vorschlägen sind im lokalen Zwischenstand (`KIONOV-plan-0.9.8-Bauteilquellen.exe`, lokal) enthalten. 606 Rust-Tests bestanden. [Sechs gespeicherte Stände](Test/AUF-12/Pruefbericht.md) wurden unabhängig nachgerechnet. Eine zur Änderung verwendete Laserdistanz verliert ihre Rolle in der unabhängigen Kontrolle. Die Materialprüfung am echten Bauteil bleibt Aufgabe des Fachbüros. Die Arbeit an der getrennten Maßkontrolle folgt in AUF-16.

**13. Dezember 2026 · 0.9.7 für Windows.** Lokaler Einstieg (`KIONOV-plan-0.9.7.exe`, lokal) mit 594 bestandenen Rust-Tests und [dokumentierten Grenzen](Pruefung.md). Im Wohnhaus mit **Aufmaß → Übergänge → Rundgang laden** beginnen. Für die geometrische Rekonstruktion der Fotos ist die geforderte Genauigkeit offen.

**13. Dezember 2026 · AUF-10 · Tiefenkarten und Rundgang.** Die [unabhängige Auswertung](Test/AUF-10/Pruefbericht.md) prüft die Tiefen aus Fotos und den beiden Videocontainern. Mit dem strengeren Filter bleiben im Foto 484 von 27.000 Stellen. [Übergänge](Test/AUF-10/Uebergaenge.md) bringen Fassade, Treppenhaus und Keller in einen gemeinsamen Raum. Die sechs zurückgehaltenen Kontrollvergleiche liegen im konstruierten Rundgang innerhalb 20 mm. Die [Streckenprüfung der tatsächlichen Bildrekonstruktion](Test/AUF-08/Pruefbericht.md) bleibt unter dem Ziel. Als Nächstes laufen die Eigenschaften am Bauteil, ihre Änderungsfolgen und die Instanzierung der 3D-Geometrie.

**13. Dezember 2026 · Gemeinsame Wandtypen.** Sechs Wohnhauswände übernehmen einen gemeinsamen [Aufbau](Test/KER-05/Wandtypen.md). Ausnahmen an Wand und Fenster bleiben im Modell, in den Mengen, im Detail und in IFC4 erhalten. Die [Gegenprüfung](Test/KER-05/Pruefbericht.md) belegt sieben IFC-Dateien, die Änderung mit und ohne lokale KI sowie 578 bestandene Rust-Tests. Der nächste Kernschritt grenzt die Auswirkungen einer Änderung auf betroffene Planstände und Berechnungen ein.

**13. Dezember 2026 · Bildspuren und reale Längen.** Der [Kameravergleich](Test/AUF-08/Pruefbericht.md) zeigt für Fotos und beide Videoformate die Abweichungen vor und nach jedem Schritt. Die unabhängige Rechnung bestätigt den numerischen Ausgleich. In der [Maßkontrolle](Test/AUF-08/Ausgleich.md) treffen die besten Stände 34 bzw. 46 von 60 Strecken innerhalb 20 mm. Das Ziel von 57 bleibt offen. Der nächste Schritt untersucht dichte Oberflächen und die Übergänge zwischen Innen- und Außenaufnahmen.

**13. Dezember 2026 · Schiefe Messflächen.** Die [automatische und manuelle Flächenerkennung](Test/AUF-11/Pruefbericht.md) erhält die 103°-Ecke im synthetischen Raum. Der [Flächenbefund](Test/AUF-11/Flaechen.md) trennt den beobachteten Bereich vom rechnerischen Übergang zum Boden. Der nächste Schritt verknüpft diesen Beleg mit einzelnen Eigenschaften im Modell.

**13. Dezember 2026 · Kameraorte aus Bildern.** [Fotoreihe, MP4 und MOV](Test/AUF-07/Pruefbericht.md) ergeben jeweils sechs unabhängig geprüfte Kamerastandorte. Im [Arbeitsbereich Raumtiefe](Test/AUF-07/Raumtiefe.md) ist der Rückweg vom Raumpunkt zum Originalbild und zur konkreten Zuordnung möglich. Lokale Korrekturen entwerten die bisherige Lösung. Das nächste Paket verbessert Kameraorte und Punkte gemeinsam. Eine metrische Abnahme bleibt offen.

**13. Dezember 2026 · Punktwolke im Aufmaß.** Der [Windows-Prüflauf](Test/GPU-06/Pruefbericht.md) erfasst 100 Millionen synthetische Messpunkte. Nach der einmaligen Aufbereitung lässt sich die Wolke nach 147 ms bewegen. Die Navigation erreicht im Median 59,97 Bilder/s, die Bildzeit am 95. Perzentil beträgt 16,92 ms. Ein [Punktpaar](Test/GPU-06/Punktwolke.md) liefert 500,0 mm im ursprünglichen Koordinatenbezug. Alle 554 Rust-Tests des geprüften Stands bestehen. Echte Scans und andere Grafikadapter sind offen. Parallel zu Kamerabahn und Flächen beginnt die Arbeit an Bauteiltypen mit lokalen Abweichungen.

**0.9.7 · Bildfolgen vergleichen.** Die [lokale Bildprüfung](Test/AUF-06/Bildfolge.md) erkennt in den drei separaten Eingängen PNG, MP4 und MOV dieselben sechs Blickrichtungen. [Projekt und Gegenprobe](Test/AUF-06/Pruefbericht.md) enthalten den manuellen Ausschluss eines Punktpaares und die Restfehler an Verdeckungen. Als nächster Schritt werden die [Kamerastandorte](Test/AUF-07/Entwurf.md) aus den Beobachtungen rekonstruiert.

**0.9.7 · Große Dateien öffnen.** Der [direkte Einstieg](Test/GPU-08/Einstieg.md) zeigt eine drehbare Ansicht vor der vollständigen Projektprüfung. Bei 107.904 und 500.000 Objekten lagen die ersten Drehungen ohne Vorbereitung bei 972 und 1.315 ms. Die drei Wiederholungen pro Projekt blieben unter 400 ms. Die [Gegenprobe](Test/GPU-08/Pruefbericht.md) weist den späteren Beginn der Bearbeitung gesondert aus. Für das Aufmaß folgt die [Flächenprüfung](Test/AUF-11/Entwurf.md).

### 13. Dezember 2026 · Zwei Scanpositionen zusammenführen

[Einzelimport, Einpassung und Kontrolle](Test/AUF-09/Pruefbericht.md) wurden mit fünf Formaten und einem zweiten Leser geprüft. Die [Bedienung](Test/AUF-09/Laserscans.md) führt vom Wohnhaus über die beiden Scanpositionen bis zur wieder aufrufbaren Zuordnung. Der synthetische Versuch erfüllt AUF-09. Als Nächstes beginnen die [räumliche Aufteilung und GPU-Prüfung](Test/GPU-06/Entwurf.md). GPU-08 und AUF-06 bleiben parallel aktiv.

### 13. Dezember 2026 · Kamera und Landeskoordinaten

Der [Vermessungsbezug](Test/KER-08/Vermessung.md) und die [Kamerakalibrierung](Test/AUF-05/Kamera.md) sind über das Wohnhaus erreichbar. [425 Koordinatenfälle](Test/KER-08/Pruefbericht.md) und [zehn Bilddateien mit 480 Marken](Test/AUF-05/Pruefbericht.md) erfüllen die jeweiligen synthetischen Kontrollen. Die Windows-Fenster (`Test/Fenster/0.9.7/1440-100/Vermessung.png`, lokal) und Bildauswahl (`Test/Fenster/0.9.7/720/Kamera.png`, lokal) wurden überprüft. Echte Kameras, Gebäude und Partnerprogramme bleiben offene Abnahmen. Die nächsten Schritte sind Video- und Fotoabgleich, Punktwolken einschließlich Registrierung und der [schnelle Projekteinstieg](Test/GPU-08/Entwurf.md).

### 13. Dezember 2026 · Geschosse und Zoom bis ins Zimmer

Das [Einfügen und Verschieben von Geschossen](Test/KER-04/Pruefbericht.md) und die [Fahrt bis zur Leuchte](Test/GPU-03/Pruefbericht.md) erfüllen die lokalen Prüffälle KER-04 und GPU-03. KER-08 befasst sich jetzt mit dem Vermessungsbezug. GPU-08 soll beim Öffnen gespeicherter Großprojekte eine bedienbare Ansicht vorziehen. Das [Kameramodell](Test/AUF-05/Entwurf.md) wird mit drei Bildformaten und getrennten Kontrollpunkten geprüft.

**13. Dezember 2026 · 0.9.6 · KER-09 und AUF-02.** Windows-Fassung (`KIONOV-plan-0.9.6.exe`, lokal) und [lokale mobile Erfassung](Mobil/Aufmass.html) lesen dieselben verschlüsselten Muster. [Kontrollmaß am Fenster](Test/KER-09/Aufnahmen.md), [Belegprüfung](Test/KER-09/Pruefbericht.md), [Browserläufe](Test/AUF-02/Pruefbericht.md) und Paket (`Paket/Protokoll-0.9.6.md`, lokal) sind wiederholbar. Geräteprüfungen, persönliche Kontoanmeldung und Rekonstruktion bleiben offen.

### 13. Dezember 2026 · KER-09, GPU-03 und AUF-05

Die [Speicherprobe](Test/KER-09/Pruefbericht.md) und die Gegenprobe mit 4.860.000 Punkten (`Test/KER-09/0.9.6-02-Gegenprobe.json`, lokal) erfüllen die Abnahme von KER-09. Als Nächstes beginnen die Bildprüfung und die Kamerakalibrierung in AUF-05. Für GPU-03 sind die [Vergleichsfahrten und die zweistündige Lastprobe](Test/GPU-03/Pruefbericht.md) abgeschlossen. Die Fahrt bis zum Zielraum und die Geschossbearbeitung in KER-04 bleiben aktiv.

### 0.9.6 · Aufnahmen auf dem PC und Geschosse im Planbuch

Die [mobile Erfassung](Mobil/Lesen.md) hat die beiden Offline-Läufe sowie das Wiederöffnen der Beispielstände (`Test/AUF-02/Lokale-Vorprobe/Probe.json`, lokal) bestanden. Neue Geräte behalten beim Import die ursprüngliche Revision bei. Die Geräteabnahme bleibt offen. Der [Rundgang im Aufmaß](Test/KER-09/Aufnahmen.md) beschreibt die sichtbare Zuordnung der Referenzstrecke zu Fenster #124.

**KER-04** wird wieder aufgenommen. Bei der Kontrolle sind noch eine Acht-Geschosse-Grenze im Planbuch und eine entsprechende Grenze in den Geländevarianten aufgefallen. Höhen, Geschossbezüge und die Folgen einer Umordnung sollen durchgängig geprüft werden. **KER-09** und **GPU-03** bleiben bis zum Abschluss der Speicher- und Belastungsproben aktiv.

### 13. Dezember 2026 · Lokal startbare Version 0.9.5

Die Windows-Version (`KIONOV-plan-0.9.5.exe`, lokal) hat 469 Rust-Tests und die [Bedienprüfung](Test/UX-02/Pruefbericht.md) bestanden. Das [Referenzhaus](Test/Wohnhaus/Lesen.md) lässt sich über den Einstieg öffnen. Die 40 Fensteraufnahmen (`Test/Fenster/0.9.5`, lokal) und der erneute Projektvergleich (`Test/Wohnhaus/0.9.5-02-Gegenprobe.json`, lokal) dokumentieren diesen Stand. Die Windows-Oberfläche von UX-02 ist eingebaut. Die Abnahme bleibt bis zur Bedienprobe von UX-01 mit drei Personen offen. Weitere Plattformen sind separat zu prüfen.

Die [mobile Erfassung](Mobil/Lesen.md) läuft in einem eigenen lokalen Einstieg. Die [Offline-Prüfung](Test/AUF-02/Pruefbericht.md) deckt zwei Desktopbrowser mit simulierten Kameras ab. Android und iPhone bleiben offen. Die drei aktiven Pakete sind GPU-03, KER-09 und AUF-02.

### 12. Dezember 2026 · Höhen, Arbeitsbereiche und Feldbuch

- **AUF-01** ist am synthetischen Raum und am [Wohnhaus](Test/Wohnhaus/Lesen.md) geprüft. [Feldbuch](Test/AUF-01/Feldbuch.md), [Rechentests](src/aufmass/tests.rs) und [Korrekturen](src/aufmass/dialog.rs) decken getrennte Skalierung und Kontrolle, doppelte Strecken, fehlende Bezüge, unveränderte Kennung beim Korrigieren, Rücknahme, erneutes Öffnen und veraltete Vor-Ort-Vermerke ab. Die Prüfung per Klick umfasst vier Fenstergrößen. Eine Messung am realen Objekt steht aus.
- **KER-04** durchläuft die Endprüfung. [Zwölf Geschosse](src/gebaeude/hoehentest.rs) einschließlich Keller und Zwischengeschoss lassen sich sichern und zurücknehmen. [Gliederung und Zuordnung](src/gliederung.rs) halten Grundstück, Gebäude, Gebäudeteil und Zone getrennt. Das Löschen ist auf die oberste Ebene begrenzt. Die Fachprüfung frei kombinierter Gebäudeteile und unterschiedlicher Höhenstapel ist offen.
- **GPU-03** läuft mit 107.904 Objekten und unabhängiger Raumberechnung. Der Vorversuch mit 500.000 Objekten wird nach der Speicheroptimierung wiederholt. Prüfskripte für [Bilder](Test/GPU-03/Pruefen.cjs) und [Dauerbetrieb](Test/GPU-03/Last.cjs) trennen Aufrufrate, Latenz und Rechnerauslastung.
- **KER-09 und AUF-02** beginnen mit dem lokalen Mediendepot und einer mobilen Aufnahme, die ohne Netz weiterarbeitet. Ein Dateiimport darf keine Aufnahme nach außen senden. Gerätetests auf Android und iPhone bleiben separat offen.

**0.9.5 · Arbeitsfläche, Geschosse und Referenzhaus**

Die Navigation und die Suche sind für die Fenster- und Bedienprüfung vorbereitet. Das [Wohnhaus mit Anbau](Test/Wohnhaus/Lesen.md) dient als synthetisches Modell für die Prüfung von Geschossbezügen, Anschlüssen und Ausgaben. Die [Dateikontrolle](Test/Wohnhaus/Pruefen.cjs) vergleicht Planformat, IFC, Höhen und Leitungsdaten unabhängig vom Rust-Leseweg. Die Tests im Projekt ersetzen keine externe Fachabnahme.

Für AUF-01 werden Messwerte, Rollen, Unsicherheiten und Belege im Projekt erfasst. Eine Beobachtung zur Maßstabsbestimmung bleibt von der unabhängigen Kontrolle getrennt.

**0.9.4 · Vom GPU-Vergleich zur Bedienprobe**

Die lokale Windows-Fassung (`KIONOV-plan-0.9.4.exe`, lokal) öffnet Projekte aus der bisherigen Version und speichert im Format KPLAN. Im [Prüflauf auf der Radeon 780M](Test/GPU-01/Pruefbericht.md) erreicht die Übersicht mit 107.904 Objekten rund 60 Bilder pro Sekunde. Die teure Schnittsuche erfolgt erst beim Öffnen eines Anschlusses. Das ist eine kurze Messung im Fenster. Die Langzeitprüfung und das größere Modell folgen. Die [Kontoprüfung](Test/KI-07/Pruefung.md) wartet auf die persönliche Autorisierung und einen erfolgreichen Modelltest. Es wurden keine vorhandenen Sitzungen übernommen.

Die nächsten drei Aufgaben sind GPU-03 mit dem 500.000-Objekte-Test, KER-04 für Keller und weitere Bezugsebenen sowie UX-02 für eine [gemeinsame Bedienoberfläche](Test/UX-02/Entwurf.md).

**0.9.4 · GPU-01, KER-03 und KI-07**

Die erste native GPU-Messung lief unter Vulkan auf der Radeon 780M. Die Geometriepuffer blieben während aller vier Kamerafahrten geladen. Im Wohnhaus lagen die Bildabstände im Ziel, beim Büropark noch deutlich darüber. Deshalb wird GPU-03 direkt vorgezogen. Messwerte und Bildnachweise der Ausgangsfassung (`Test/GPU-01/Grundlage/Messung.json`, lokal)

[Die vier Migrationsproben](Test/KER-03/Messwerte.md) prüfen alle Geschosse, unveränderte Originale, Revisionen, Konflikte, speicherbare Rücknahme und den parametrischen Fensterversatz. Die SQLite-Ablage schreibt dabei eine geänderte Objektzeile. Die Gesamtkontrolle beim Öffnen und Speichern bleibt für große Modelle teuer. KER-03 ist der erste parametrische Ausschnitt aus Wänden, Öffnungen und Platten. KER-04 bis KER-09 und CAD-05 bis CAD-12 bleiben eigenständige Abnahmen.

Die Bestätigung der ChatGPT-Plannutzung auf einem realen Konto bleibt eine persönliche Abnahme. Ein Offline-Test einer synthetisch signierten Identität ersetzt sie nicht.

**12. Dezember 2026 · Ausgangspunkt 0.7**  
Die laufende Entwicklung bleibt unter `Bau-Fachapps/Plan-Rust`. Die Vorgängerversion 0.6 ist archiviert. Das Fensterbeispiel (`Test/Werkstatt-1-Serie.png`, lokal), das Technikbeispiel (`Test/Werkstatt-3-Elektro.png`, lokal), die IFC-Ansicht (`Test/Werkstatt-5-IFC.png`, lokal) und der lokale KI-Lauf (`Test/Werkstatt.txt`, lokal) bilden die erste Vergleichsbasis. Der aktuelle Stand deckt Entwurfsaufgaben ab. Keine externe Büroabnahme erfolgt.

**12. Dezember 2026 · Erste Runde 0.8**

Der [Prüflauf](Pruefung.md) und die vorherige Version (`Archiv/0.7/KIONOV-plan-0.7.exe`, lokal) bleiben als Vergleich erhalten. Drei von sieben Paketen dieser Stufe sind lokal geprüft. Die gemeinsame Probe mit Wiederherstellung und die Bürotests stehen aus.

- **KER-01** · In src/identitaet.rs, detail.rs und ifc.rs steuert ein gemeinsames Verzeichnis Projektformat 1 und IFC-Kennungen. Die drei Projekte im Archiv 0.7 durchliefen den Speichertest. Beim Löschen und Ersetzen des obersten Geschosses behalten Bestand und Dach ihre Kennungen. Geschosswechsel und Rücknahme sind geprüft. Objektliste (`Test/Entwurf-4-Kennungen.png`, lokal) · Löschvorschau (`Test/Entwurf-3-Geschoss.png`, lokal). Freie Ebenenreihenfolge bleibt in BIM-05.
- **CAD-02** · src/gruppe.rs und flaeche.rs nutzen den bestehenden Transaktionskern. src/gruppenauftrag.rs beschränkt die Planungs-KI auf diese Auswahl und einen einzelnen Versatz. Bestehende Handkorrekturen behalten Vorrang. Die Wände 1, 2 und 4 wurden mit den Fenstern 20 und 24 versetzt kopiert. Öffnungen, Abbruch, Übernahme und Rücknahme sind geprüft. Vorschau (`Test/Entwurf-1-Vorschau.png`, lokal) · Projekt mit Kopie (`Test/Entwurf-Stand.json`, lokal). Unmarkierte Anschlusswände bleiben stehen. CAD-03 ergänzt das Verbinden.
- **IFC-02** · src/ifc_check.rs und ifc_modell.rs prüfen Einheiten, Geometrie und Kennungen anhand von [14 unabhängigen Referenzen](Test/IFC-02/Liesmich.md). Teilmodell (`Test/Entwurf-6-Teilmodell.png`, lokal) und Maßstabswarnung (`Test/Entwurf-7-Massstab.png`, lokal) bleiben in der Ansicht erkennbar. Plausible Fehler benötigen in IFC-03 einen zusätzlichen Kontrollpunkt. Der Vergleich in einem anderen CAD-System ist offen.

**Plan der zweiten Runde 0.8**

- **KER-02** · Zuerst eine gültige Datei und eine unterbrochene Speicherung gegeneinander prüfen. Der Benutzer muss vor jedem Wechsel erkennen, welcher Stand gesichert ist. KER-02 stellt UX-01 die Liste der zuletzt geöffneten Dateien bereit.
- **CAD-03** · Mit L-, T- und Kreuzanschlüssen einschließlich schräger Wände beginnen. Einen manuellen Schnitt und denselben strukturierten Agentenauftrag vergleichen. Prüfe insbesondere eine Laibung nahe dem Schnitt.
- **UX-01** · Leeres Blatt, Beispiel und letzte Datei über denselben Einstieg erreichbar machen. Die Einheiten zuerst an der Fensterbreite prüfen. Die drei Bedienproben mit Personen bleiben eine eigene Abnahme.

- **Weitere Plattformen, gemeinsame Bearbeitung und Cloud** bleiben spätere Entscheidungen. Ein Pilot benötigt weder Cloudkonto noch eine Integration in Core oder GRAT. Bestehende Produkte und der Hygrothermik-Solver liegen außerhalb dieses Auftrags.

**12. Dezember 2026 · 0.8.1**

- **KER-02** · src/dateien.rs, app.rs und bedienung.rs. Der Schreibtest im eigenen Kindprozess endet nach der Prüfung der Zwischendatei. Projektdatei und lokale Wiederherstellung liefern die erwarteten getrennten Stände. Projektwechsel (`Test/Alltag-4-Wechsel.png`, lokal)
- **CAD-03** · src/verbinden.rs. Zwölf gerade und schräge Fälle mit L-, T- und Kreuzanschluss. Für denselben strukturierten Befehl erzeugen Hand- und Agentenweg dieselbe Geometrie. Anschluss im Haus am Hof (`Test/Alltag-3-Anschluss.png`, lokal)
- **KI-02** · src/auftraege.rs und studio.rs. Das laufende Modell wurde bei F-20 gestoppt. F-21 behielt seine Handkorrektur und F-24 blieb im nächsten Prozess pausiert. Protokoll (`Test/Alltag.txt`, lokal) · Detailaufträge (`Test/Alltag-1-Auftraege.png`, lokal)
- **UX-01** · src/einstieg.rs und flaeche.rs. Einstieg (`Test/Alltag-0-Einstieg.png`, lokal), Befehlssuche (`Test/Alltag-2-Suche.png`, lokal), Einheiten und Fanggrund sind umgesetzt. Die erste Zeichenaufgabe mit drei unabhängigen Personen ist offen. Bis zu deren Rückmeldung bleibt dieses Paket in Prüfung.
- **QA-02** · Die Fehlerversuche aus der späteren Teststufe wurden vorgezogen, weil sie dieselbe Speicherung und Auftragswiederherstellung prüfen. Die Tests unter src/dateien/tests.rs decken die fünf Störungen ab. Das unvollständige Ausgabepaket bleibt unter einem eigenen temporären Namen. Die zuvor veröffentlichte lokale Ausgabe bleibt unverändert.

**12. Dezember 2026 · Architektur und Umbau in 0.9**

- **BIM-02** · Zwölf Fenster auf zwei Geschossen, zwei lokale Ausnahmen. Breite und Höhe lassen sich einzeln festhalten. Wechsel, Neuöffnung und Rücknahme in `src/typen/tests.rs`. Dialog mit eigenem Beispiel (`Test/Architektur-3-Typen.png`, lokal)
- **BIM-03** · Im Raumbuch (`Test/Architektur-1-Raumbuch.png`, lokal) des Beispielhauses stehen neun Räume. Wände verschieben, teilen, zusammenführen, manuell zuordnen und neu laden in `src/raumdaten/tests.rs`. Identische Flächen nach dem Öffnen mit exakter JSON-Zahlenkonvertierung. Raumliste (`Test/Architektur/Plan-A-101-A-DE-Rooms.csv`, lokal)
- **CAD-04** · Die Flurvorschau (`Test/Architektur-2-Massbindung.png`, lokal) bindet W-08 an W-07. Getestet mit Folgebauteilen, widersprüchlichen Maßen und Undo. Kanten, Achsen und Laibungen in `src/bindungen.rs`.
- **BIM-07** · Türversatz und entfernte Wand in `src/phasen/tests.rs`. Durchbruch und Schließung werden gegen die ursprünglichen Öffnungen verrechnet. Die Ausgabe trennt Stückzahl und Materialvolumen. Durchbrüche in geänderten Wänden werden über den Wandersatz bilanziert.
- **BIM-04, BIM-05 und IFC-03** · Parallele Weiterarbeit an Schichten, Platten, Dächern und Modellvergleich. Vor dem Freigeben auch die neue Anzeige und den Export am gemeinsamen Beispiel prüfen.

**12. Dezember 2026 · Fachprüfungen im gemeinsamen Modell**

- **BIM-04 bis BIM-06** · Wandanschlüsse in drei Schichtaufbauten, Sockel und Deckenrand, freie Platten mit Aussparungen, geneigtes Dach (`Test/Architektur-5-Dach.png`, lokal), Podesttreppe (`Test/Architektur-7-Treppe.png`, lokal). Die erste Anzeige der Dacheingaben war am rechten Rand abgeschnitten. Nach der Korrektur werden beide Dialoggrößen auf sichtbare und getrennte Bedienelemente geprüft.
- **KI-03** · Im Vergleich der zwölf Fenster (`Test/Architektur-8-Anschluesse.png`, lokal) bleiben die Abweichungen zur Vorlage sichtbar. Separater Test mit lokalem Sprachmodell (`Test/Architektur-KI.txt`, lokal) an F-21 mit Handkorrektur, erneuter Öffnung und Rücknahme. 
- **IFC-03 bis IFC-07** · Referenzen (`Test/Architektur-6-Referenzen.png`, lokal) mit 80 mm Versatz, 5 mm Restfehler und bearbeitbarer Wandgruppe geprüft. BCF und IDS (`Test/Koordination/Strukturtest.txt`, lokal) sind lokal gelesen. Ausstehend sind der Austausch mit einem unabhängigen BCF-Programm sowie dokumentierte Importe in Revit und Allplan.
- **GEO-01 und GEO-02** · Drei Varianten (`Test/Architektur-12-Gelaende.png`, lokal) auf gemeinsamer Geländefläche. Freiform (`Test/Architektur-13-Freiform.png`, lokal) mit offener Hülle ohne Volumenaussage. OBJ-Test mit einem veränderten Netz und drei Kontrollpunkten. [Blender 5.1.1](Test/Blender/README.md) hat Punkt 6 um 125 mm angehoben. Der Rückimport in den CAD-Editor (`Test/Blender/CAD-Rueckgabe.txt`, lokal) bestätigt die unveränderten Kontrollpunkte, Flächenrichtungen und die Projektmatrix. [Format](src/gelaende/Austausch.md)
- **TGA-01, ELT-02/03, LUE-02, HLS-01, TGA-02** · Leitungsnetz (`Test/Architektur-9-Netz.png`, lokal) mit Steigzone, zwei Abzweigen und offenem Ende. Die Mengen je Teilstrecke sind mit der Summe des Netzgraphen verglichen. Getrennte Punktkennungen, Stromkreise, Anschlusswerte, Luftmengen, Gefälle und fehlende Rückläufe sind in `src/netze/tests.rs` geprüft. 
- **KOD-01 und KI-04** · Trassenvergleich (`Test/Architektur-14-Trassen.png`, lokal) mit drei Konflikten und zwei Nähefällen. Der geometrische Suchlauf erstellt zwei Alternativen. Eine Person entscheidet, ob ein Weg in den Entwurf oder eine Durchbruchsanfrage ins Projekt übernommen wird. Unübernommene Fremdmodelle bleiben ausgenommen.
- **PLN-01 bis PLN-04 und MEN-01** · Planbuch (`Test/Architektur-10-Planbuch.png`, lokal) mit vier Blättern, D01 bis D05, Revision und Ausgabeprüfung. Detailblatt (`Test/Druckprobe.png`, lokal) aus dem PDF gerendert. Vier Sprachfassungen enthalten Inter und Inter SemiBold. Druck auf Papier bei 100 % bleibt offen. Kostenansätze (`Test/Architektur-11-Kosten.png`, lokal) mit synthetischen Preisen, Nachrechnung für zwei Fenster mit Laibung und getrennter Abrechnungsregel.
- **EUR-01 und EUR-02** · Vorlagen (`Test/Architektur-15-Buero.png`, lokal) für Südtirol und Alto Adige sind vorbereitet. Die Abnahme hängt von der Druckprobe sowie der fachlichen Bestätigung einzelner Regelquellen ab.

**12. Dezember 2026 · Simulation, Betrieb und lokale Prüfungen**

- **SIM-01, SIM-02, SIM-04** · Zonen (`Test/Architektur-16-Zonen.png`, lokal), Wärmevergleich (`Test/Architektur-17-Waerme.png`, lokal) und Verschattung (`Test/Architektur-18-Sonne.png`, lokal). Die Zweizonenprobe ordnet die gemeinsame Wand jeder Seite genau einmal zu. Fehlende Eingaben verhindern die Ergebnisanzeige. Ein 3-m-Stab wirft bei 45° einen 3-m-Schatten. Die Nordrichtung ist Teil des Tests.
- **SIM-03 und KI-06** · Druckverluste (`Test/Architektur-19-Stroemung.png`, lokal) und Rechenstand nach Fensteränderung. Die Gegenrechnung mit selbst gewählter Toleranz ist lokal möglich. Fachplanerische Bestätigung, vereinbarte Toleranz und gültige Regelprofile sind offen. [Annahmen und Grenzen](src/analyse/Pruefmodell.md) Der lokale Modelllauf in 0.9.1 (`Test/KI-Prueffolge.txt`, lokal) prüft den Vorschlag zu F-21 und die sechs Vorgaben zur Podesttreppe.
- **KI-05 und UX-01** · Deutsche und italienische Textbefehle mit Zahlen, Einheiten und Korrekturen sowie unvollständige Angaben geprüft. Vorschau (`Test/Architektur-20-Sprache.png`, lokal). Die lokale Teststimme ist eine gesonderte Audioprobe. Erstnutzung und reale Sprachbedienung im Büro stehen aus.
- **QA-01** · [Leistung auf diesem Rechner](Test/Leistung/Messung.md). Der 10.000er-Fall benötigte mit parallel gestarteter lokaler KI im 95. Perzentil 1,133 ms für Fang und Treffertest, 8,907 ms für den CPU-Aufbau der Ansicht, 12,786 ms für Verschieben und Rücknahme. Bei 50.000 Objekten lagen fünf Geschosse mit je 10.000 Objekten vor. Das synthetische Modell besteht überwiegend aus Linien.
- **QA-03, QA-04 und BAU-01** · [Pilotmappe Deutsch und Italiano](Test/Pilot/Start.md) mit unbefüllten Antwortbögen. Baustellenformular (`Test/Baustelle/Ausgabe-02/Start.html`, lokal) über die lokale Datei für drei Rückmeldungen geprüft. Zwei unabhängige Büros, drei Erstnutzer und ein externer BCF-Rückweg stehen aus.
- **REL-01 bis REL-03** · [Freigabematrix](Freigabematrix.md) und [Paketbeschreibung](Paket/Start.md). Aussagen zum zweiten Gerät und zur Wiederholung durch eine neue Person bleiben bis zur tatsächlichen Prüfung offen.

**12. Dezember 2026 · Große Gebäudemodelle und KI-Aufträge in 0.9.2**

- **QA-01, BIM-03** · [Vier Modellgrößen](Test/Campus/Pruefbericht.md) bis 107.904 Objekte, 15.456 geschlossene Räume über acht Geschosse. Raumbuch (`Test/Campus/Raumbuch.png`, lokal) mit virtueller Liste und 20.000 speicherbaren Stempeln. Die Übersicht vereinfacht kleine Symbole bei geringem Zoom.
- **KI-02, KI-05** · Lokale Modellaufträge auf Deutsch und Italienisch, getrennte Rücknahme nach paralleler Eingabe, Ablehnung bei geänderter Wandgruppe. Eindeutige Verschiebungen funktionieren über eine eigene direkte Vorschau ohne Modell. Diese Eingaben ersetzen keine reale Mikrofonprobe.
- **IFC-03 bis IFC-07** · Größere IFC4-Datei (`Test/Campus/Bueropark-mittel.ifc`, lokal) mit 338.271 STEP-Einträgen, getrennt geprüfter Geometrie und 2.880 Öffnungen. Die unabhängigen Büroimporte bleiben offen.

**12. Dezember 2026 · 3D-Navigation und lokale KI in 0.9.3**

- **QA-01, BIM-03** · Beim Drehen, Zoomen und Verschieben verwendet CAD NG eine vorbereitete Szene. Die Oberfläche bleibt während der Detailberechnung bedienbar. Ältere Bilder entfallen beim Wechsel von Dokument, Geschoss oder Vorschlag. Messung und Fensterprobe (`Test/Campus/Drehen/Pruefbericht.md`, lokal)
- **KI-02, KI-05** · Kurzer Modellauftrag für die ausgewählte Öffnung. Abgleich mit dem Originaltext und der aktuellen Geometrie vor der Vorschau. Die manuelle Direktvorschau bleibt unabhängig verfügbar.
- **Nächster Test** · Einen unregelmäßigen Baukörper mit gestaffelten Geschossen, offenen Treppenläufen und einer gemischten Fassade prüfen. Die wiederholten Achsen im Büropark decken diese Geometrien nur begrenzt ab. Die offenen Büroprüfungen behalten ihren Status.

**Vorlage für die nächste Arbeitsnotiz**

Datum · Paket-ID · verantwortliche Rolle · geänderte Dateien · getesteter Einstieg · Ergebnis und Beleg · offener Punkt mit nächstem Schritt. Bei Änderungen der Reihenfolge hier den Anlass dokumentieren.
