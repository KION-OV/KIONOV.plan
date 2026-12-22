# Bis zu vier Ansichten eines Gebäudes

Im Ordner Plan-Rust öffnet `cargo run --locked -p kionov-plan -- --hanghaus --geteilt` das synthetische Hanghaus mit Grundriss und Schnitt. Ohne `--geteilt` beginnt der Rundgang wie bisher in 3D.

## Grundrisse mit Schnitt und 3D vergleichen

Unter **Teilen** eine Anordnung wählen.

- **Grundriss + Schnitt + 3D** zeigt links Plan und Schnitt, rechts das räumliche Modell.
- **Zwei Geschosse + Schnitt** zeigt links zwei Grundrisse, rechts den Gebäudeschnitt.
- **Zwei Geschosse + Schnitt + 3D** ergänzt unter dem Schnitt das drehbare Modell.

Die senkrechte Trennlinie bestimmt die Spaltenbreite. Die waagerechten Trennlinien lassen sich je Spalte unabhängig verschieben. Doppelklick auf eine Trennlinie zentriert sie. Die türkis markierte Fläche ist der aktive Grundriss. Zum Weiterzeichnen ins andere Geschoss klicken. Das Menü am Vergleichsgrundriss wechselt dessen Geschoss. **Koppeln** übernimmt Mittelpunkt und Maßstab des aktiven Grundrisses. **Grundriss** führt zur Einzelansicht zurück.

Bei der Windows-Probe mit 1536 × 912 Pixeln blieben nach Auswahl der Treppe im Schnitt Haus und Garage vollständig sichtbar. Der eingepasste Grundriss wechselte von 26 auf 19 Pixel pro Meter. Anschließend waren EG, 1. OG, Schnitt und GPU-Ansicht zusammen mit den Treppeneigenschaften sichtbar. Die automatisierte Probe prüft Geschosswechsel und Drehung bei 1440 × 900 und 1280 × 720.

## Zeichnen und prüfen

1. Im Grundriss **Teilen** wählen. Nebeneinander oder übereinander anordnen. In der zweiten Kopfzeile ein anderes Geschoss, Schnitt A–A oder 3D wählen. Den Steg verschieben oder per Doppelklick zentrieren.
2. Auf das andere Geschoss klicken, um dort weiterzuzeichnen. Beide Grundrisse behalten ihre eigenen Ausschnitte. Einen laufenden Zeichenvorgang zuerst abschließen oder mit Esc abbrechen. **Grundriss** führt zur Einzelansicht zurück.
3. **S** öffnet den Schnitt. Mit **Schnittlinie** zwei Punkte setzen. Alternativ eine Wand, Tür oder ein Fenster auswählen und in den Eigenschaften **Querschnitt** wählen. Das ersetzt die Arbeitsachse A–A durch einen Schnitt senkrecht zur Bauteilachse. Strg+Z nimmt die Änderung zurück.
4. Eine gerade Wand ohne Typbindung unter einer Platte wählen. **Bis UK Decke** zeigt die Höhendifferenz und ändert die Wand im Modell. Bei einer Außenwand an der Plattenkante prüft das Werkzeug zusätzlich den [Randaufbau der oberen Wand](../BIM-10/Entwurf.md). Bei fehlender Abdeckung oder einem Konflikt mit der Treppenöffnung bleibt die Geometrie unverändert. Bündige Geometrie allein belegt weder einen durchgehenden Schichtanschluss noch ein tragfähiges Auflager.
5. In einem unteren Geschoss ohne vorhandenen Lauf **G** drücken. Antritt und Austritt achsparallel setzen. Im oberen Geschoss die Deckenöffnung prüfen. Den Lauf anklicken, rechts die Maße bearbeiten und **Schnitt durch Lauf** wählen. Bei überlagerten Elementen den Lauf doppelt anklicken. Die Stufenzahl ist ein Entwurfswert.
6. Über **Teilen → Grundriss + 3D** die räumliche Wirkung prüfen. In der Modellansicht ziehen, um das Haus zu drehen.

## Im Schnitt arbeiten

Im geteilten Hanghaus auf den geschnittenen Querschnitt einer Wand im OG klicken. Der Grundriss wechselt zum zugehörigen Geschoss und markiert die Wand. Eine Öffnung innerhalb der Wand hat eine eigene Auswahlfläche. An den Griffen eines aktiven Fensters bleibt das Ziehen von Brüstung und Fensterhöhe vorrangig. Mit einem Klick auf den geschnittenen Auftritt einer geraden Treppe die Eigenschaften des Laufs aufrufen. Ein laufender Zeichenvorgang bleibt geschützt. Vor einem Geschosswechsel abschließen oder mit Esc abbrechen.

Der geteilte Schnitt nutzt die Fläche für das Gebäude. **Vollbild** zeigt die beschriftete Fassung mit Maßketten. Im Grundriss zeigt **Eigenschaften** für eine ausgewählte Wand direkt Aufstand und Wandkopf. **Mehr** enthält Versatz, Verbinden und Detailserie. Bei Öffnungen findet man dort die Bauteilserie. Ohne Auswahl ist die Modellvorschau wieder sichtbar, sofern genug Platz vorhanden ist.

### Sichtprüfung im Windows-Fenster

Am Hanghaus im 1442 × 930 Pixel großen Fenster wechselte die Auswahl der Wand 39 vom EG ins OG. Der Auftritt aktivierte den Lauf EG–OG mit 18 Steigungen. Der Griffbereich umfasst den Belag der Stufe, nicht die gesamte Wange. Beim Fenster 59 war das Objekt im OG-Grundriss und im Schnitt markiert. Im Vollbild erschienen die Maßketten, Höhen und Raumstempel erneut. Die Rückkehr über Grundriss stellte beide Flächen wieder her. Beim Öffnen der Eigenschaften blieb der bisherige Zoom erhalten. Mit Einpassen waren alle Außenwände wieder sichtbar.

## Decken im Schnitt

1. Im Hanghaus zwischen EG und OG in die Decke neben dem Treppenloch klicken. Die Geschossdecke gehört zum darüberliegenden Fußboden. Die Auswahl wechselt ins OG und markiert die zusammengehörigen Plattenstücke im Schnitt. Die seitlichen Felder zeigen die Höhen des aktuellen Stands.
2. Belag, Estrich, Trittschalldämmung oder Rohplatte in Millimetern ändern. Die Balkenanteile, Gesamtdicke und das Rohplattenvolumen zeigen den Entwurf. Die Nettofläche zieht das Treppenloch ab. Die Dachplatte hat hier nur eine Rohschicht.
3. Die Folgen für Höhenbezüge und Treppen prüfen. Der EG-Bezug und die lichten Geschosshöhen bleiben fest. **Aufbau anwenden** ändert das Modell. **Verwerfen** setzt die Eingabe zurück. Strg+Z nimmt die Übernahme als Ganzes zurück.

Die Werte beschreiben die Geometrie im Modell. Die Tragfähigkeit und die bauphysikalische Eignung des Aufbaus bleiben fachlich zu prüfen. Der Aufbau gilt für die gesamte Platte. Die Vorschau entfällt bei einem Auswahlwechsel.

### Mit dem KI-Agenten bearbeiten

Im geteilten Schnitt die Platte auswählen. Offene manuelle Schichtänderungen zuerst anwenden oder verwerfen. **Mit dem KI-Agenten bearbeiten** bindet die gewählte Platte an ein eigenes Gespräch. Übermittelt werden mit dem Absenden die vier Schichtmaße, das Merkmal Dachplatte, die Sprache, der Auftrag und höchstens fünf Dialogpaare. Kennungen, Umrisse und Treppengeometrie bleiben lokal. **Parallel prüfen** verlangt übereinstimmende Schichtwerte aus Planung und Gegenprüfung.

Zum Beispiel „Stelle die Rohplatte auf 24 cm und den Estrich auf 65 mm. Alles andere bleibt gleich.“ Währenddessen darf der Grundriss gewechselt werden. Der Agent protokolliert die Änderung und ihre Höhenfolgen. **KI-Aufbau zurück** oder „Annulla l’ultima modifica IA“ nimmt innerhalb dieser Sitzung den letzten Plattenauftrag zurück. Zwischenzeitliche Linien bleiben erhalten. Bei einem Konflikt die betroffene Platte neu auswählen und das Gespräch neu starten. Der Kontotest `live_platte_hang` verwendet ausschließlich synthetische Maße und Texte. Die italienische Rücknahme wird lokal als Text ausgewertet.

## Aktueller Umfang

Zwei Flächen, eine Schnittachse und eine gerade Treppe je Geschosspaar. Die inaktive Geschossansicht ist vereinfacht. Die vollständigen Werkzeuge stehen im aktiven Grundriss zur Verfügung. L- und U-Treppen sowie erweiterte Detailwerkzeuge verwenden noch eigene Dialoge. Freies Andocken, mehrere Schnittachsen und komplexe Schichtverschneidungen sind offen.

## Technische Prüfung

Die Bedienproben in `src/flaeche/teilung/probe.rs` verwenden die Anwendung mit synthetischen Mausereignissen. Sie prüfen den Geschosswechsel, getrenntes Zeichnen, Schnittlinie, Rücknahme und Drehen bei 1440 × 900, 1280 × 720 und 720 × 640. Die Hanghausprobe verschiebt den Trenner. Modelltests in `teilung.rs` und `teilung/wand.rs` prüfen Treppe, Öffnung, Wandhöhe, Rücknahme und die Wiederverwendung des Schnitts.

Das Profil wird pro Bearbeitungsstand, Geschoss und Achse geteilt. Der geteilte Gebäudeschnitt markiert die Auswahl über der gespeicherten Zeichnung. Erst der Wechsel des Geschosses, der Achse oder des Modellstands erfordert eine neue Zeichnung. Die beschriftete Fassung berücksichtigt zusätzlich die Auswahl. Änderungen und Rücknahme erneuern den Stand. Die Zeitmessung des Tests umfasst die Vektorzeichnung und den Abruf aus dem Zwischenspeicher am kleinen Beispielhaus. Sie misst keine Bildrate und keine vollständige Eingabezeit.

## Bedienprobe unter Windows am 14. Dezember 2026

Das Hanghaus öffnete mit EG und Schnitt A–A. Im rechten Auswahlfeld ließ sich das 1. OG öffnen. Ein Klick in die rechte Fläche aktivierte das OG und wählte eine Tür. Beim Zurückwechseln ins EG blieben die Bildausschnitte mit 24 und 47 Pixeln pro Meter erhalten. Für den direkten Geschossvergleich verbindet **Koppeln** in der zweiten Kopfzeile jetzt Maßstab und Mittelpunkt. Verschieben oder Zoomen in einer der beiden Flächen führt die andere mit. Erneutes Klicken trennt die Ansichten.

Der Navigationstest prüft den Zugang zu **Teilen** bei vier Fenstergrößen. Der Treppentest verschiebt die Öffnung, prüft die Rücknahme und kontrolliert danach, dass **G** den vorhandenen Lauf im Grundriss mit den unveränderten Maßen auswählt.

## Schnitt vergrößern

Das Mausrad vergrößert den Schnitt am Zeiger. Ungewählte Detailverweise erscheinen in der geteilten Ansicht als Punkte. Beim Überfahren oder Auswählen wird die Kennung sichtbar. Die Kreise behalten ihren Bildschirmradius von zwölf Punkten. Im großen Schnitt bleiben die Kennungen eingeblendet. Die gedruckte Zeichnung behält die Verweise auf dem Blatt.

## Zwei Schnitte aus dem Modell vergleichen

1. Im Gebäudeschnitt eine Stufe wählen und **Schnitt durch Lauf** aufrufen. Oben im Grundriss **Schnitte** öffnen, „Treppenhaus“ eingeben und **Merken** wählen.
2. Im Grundriss eine Wand wählen und **Querschnitt** öffnen oder eine neue **Schnittlinie** mit zwei Punkten setzen. Diesen Schnitt ebenfalls unter eigenem Namen merken.
3. Unter **Schnitte** neben „Treppenhaus“ auf **Als B–B** klicken. Links bleiben Grundriss und Arbeitsschnitt A–A sichtbar. Rechts erscheint B–B. Die Markierungen im Plan beziehen sich auf die beiden Ansichten. Mausrad und Ziehen wirken jeweils im gewählten Schnitt.
4. Über den Namen einer gespeicherten Linie deren Lage in A–A übernehmen. Das × neben einem Namen entfernt die gespeicherte Linie. Strg+Z nimmt die Änderung zurück. Das × am Kopf von B–B schließt nur die Vergleichsansicht.

Die Projektdatei enthält für jede benannte Linie zwei Modellpunkte. Die Geometrie wird beim Anzeigen mit dem aktuellen Modell geschnitten. Frei gezeichnete Linien behalten ihre Koordinaten auch dann, wenn eine Wand verschoben wird. Der Ansichtsvergleich und die Zoomstufen gelten für die Sitzung. Der bestehende Einzelexport verwendet weiterhin A–A.

Im Windows-Test am 14. Dezember wurde der vorgegebene Lauf unter „Treppenhaus“ gemerkt. Nach dem Zeichnen einer weiteren Linie durch den Hauptbau zeigte die Anwendung beide Achsen im Grundriss und die zugehörigen Schnitte in getrennten Flächen. Der separate Dateitest `schnittarchiv_kplan` prüft Wiederöffnen, Rücknahme und Wiederherstellung. Die Probe `schnittarchiv_vergleich_am_hang` entfernt den Treppenlauf und prüft, dass B–B das Bauteil danach nicht mehr enthält.

## Schnitt an ein Bauteil binden

**Querschnitt** in den Eigenschaften einer geraden Wand, Tür oder eines Fensters legt A–A senkrecht durch die Bauteilmitte. Die Linie folgt beim Verschieben und Drehen mit ihrer ursprünglichen Länge. **Schnitt durch Lauf** übernimmt die Richtung des geraden Treppenlaufs und reicht an beiden Enden zwei Meter weiter. Beim Umkehren des Laufs dreht sich die Blickrichtung mit.

Unter **Schnitte** zeigt A–A den aktuellen Bezug. **Merken** speichert die Linie mit ihrer Bindung. **Lösen** fixiert ausschließlich die aktuelle Arbeitsachse. Bereits gemerkte Linien bleiben mit dem Bauteil verknüpft. Einen solchen Eintrag als B–B öffnen und das Bauteil verschieben, um beide Lagen zu vergleichen.

Entfällt das Bauteil, bleibt die letzte Lage mit **Bezug fehlt** erhalten. Rückgängig stellt die ursprüngliche Bindung wieder her. Eine wiederverwendete Objektnummer allein reicht dafür nicht aus. Das Verschieben und Neusetzen von Schnittlinien wirkt sich auf die Arbeitsachse aus. Benannte Linien werden über das × im Menü entfernt.

Die Probe `schnittbezug_fenster_tuer_und_wand` verschiebt Fenster 21, Tür 13 und Wand 11 im synthetischen Wohnhaus, prüft Rücknahme und Wiederholung und setzt nach dem Löschen ein Bauteil mit derselben Nummer ein. Die Hanghausprobe kehrt die Treppe um und prüft die Schnittachse. `schnittarchiv_kplan` prüft den Treppenbezug nach dem Wiederöffnen und die Ablehnung einer falsch zugeordneten Schnittlage.

## Treppe und Deckenöffnung

In der geteilten Ansicht eine Stufe im Schnitt anklicken. Die Eigenschaften erscheinen am rechten Rand. Die Länge ändert sich vom Antritt aus. **Rand je Seite** vergrößert oder verkleinert die Öffnung quer zum Lauf. **Überdeckt** zählt die Auftritte unter der Decke. Das Ziel unter **Deckenöffnung** bezeichnet die gewünschte Kopfhöhe. **Einpassen** passt dafür die Anzahl überdeckter Auftritte an. Der Zielwert gilt für diesen Vorgang. Er ist keine Aussage zur bauordnungsrechtlichen Zulässigkeit.

**Laufrichtung umkehren** tauscht Antritt und Austritt und versetzt die Aussparung im oberen Geschoss. Bei Kollisionen mit einer Wand bleibt das bisherige Modell erhalten. **Schnitt durch Lauf** legt den gemeinsamen Gebäudeschnitt durch die Laufachse. **Mehr** enthält das Entfernen und den Zugriff auf das bisherige Variantenwerkzeug.

Die automatisierte Bedienprobe bei 1440 × 900 wählt am Hanghaus zuerst die OG-Decke, betätigt die Höhenoption und wechselt danach über eine Wand zur Treppe. Sie prüft die neue Schnittachse, die vertauschten Endpunkte, die verschobene Öffnung, ihre Fläche und das Rückgängigmachen.

Beim lokalen Windows-Einstieg öffnete ein Klick auf eine Stufe im Schnitt rechts die Eigenschaften des Laufs EG → 1. OG mit 18 Steigungen, 2,075 m Kopfhöhe und 3,01 m² Deckenöffnung. Ein Klick auf die Decke wechselte auf den OG-Grundriss und zeigte **OK Fertigfußboden halten**. Ein erneuter Klick auf die Stufe zeigte wieder den EG-Grundriss. Im geteilten Arbeitsbereich passt sich ein eingepasster Grundriss der verfügbaren Fläche an. Nach manuellem Zoomen oder Verschieben bleiben Mittelpunkt und Maßstab beim Öffnen und Schließen der Eigenschaften erhalten.

## Geschossdecke bei festem Fertigfußboden ändern

Im Schnitt die Decke am Treppenaustritt im 1. OG wählen. **OK Fertigfußboden halten** einschalten. Die Rohplatte von 220 auf 240 mm und den Estrich von 60 auf 65 mm erhöhen. Vor dem Anwenden die lichte Höhe im EG und die Kopfhöhe am Treppenloch prüfen. Beide sinken um 25 mm. Die Fertigfußböden bleiben auf ihren bisherigen Höhen. Die Steigungen der Treppe bleiben gleich. Ohne Haken bleibt wie bisher die lichte Höhe im darunterliegenden Geschoss erhalten.

Die Änderung betrifft die gesamte Geschossdecke. Raumhohe Wände im Geschoss darunter folgen der neuen Unterkante, auch wenn sie zu einem Wandtyp gehören. Ihre Höhe wird dann lokal geführt. Niedrigere Wände bleiben unverändert. Würde die Decke eine niedrigere Wand erreichen, muss deren Höhe zuerst geklärt werden. Die Vorschau ersetzt keine Prüfung von Lastabtrag oder Kopfhöhe durch den Planer.

Für die Sprachbedienung die Höhenwahl vor **Mit dem KI-Agenten bearbeiten** treffen. **OK FFB fest** kennzeichnet den gebundenen Auftrag. Änderungen an Wänden darunter stoppen einen veralteten Auftrag. **KI-Aufbau zurück** nimmt die Anpassung einschließlich der Höhenbindung zurück. Eine neue Linie im EG bleibt erhalten.

## Wandfuß ändern

Im Grundriss eine Wand wählen und **Eigenschaften → Wandfuß** öffnen. **Rohdecke · Auto** übernimmt die bisherige Annahme. **Rohdecke** legt den Aufstand ausdrücklich fest. **Estrich** lässt den Unterbau durchlaufen. **Rohdecke · tragend geplant** hält die Planungsabsicht am Bauteil fest. Vor dem Wechsel auf Estrich die Tragabsicht durch Wahl von **Rohdecke** aufheben.

Mit **Querschnitt** die Wandmitte prüfen. Bei einer mittigen Tür die Schnittlinie neben die Öffnung verschieben, um den Wandfuß zu sehen. Strg+Z nimmt jeweils den letzten Schritt zurück. Für eine gebundene Innenwand kann auch der KI-Agent „Stell diese Wand auf den Estrich“ ausführen. Eine zwischenzeitliche Änderung am Aufstand stoppt die veraltete Antwort.

## Prüfstand am 14. Dezember 2026

Die Bedienprobe startet im Auswahlwerkzeug ohne markiertes Bauteil. Bei 1440 × 900 übernimmt die zweite Ansicht nach dem Koppeln den Mittelpunkt (4 m, 7 m) und 55 Pixel pro Meter. Nach dem Lösen bleibt sie dort, während die erste Ansicht auf 36 Pixel pro Meter wechselt. Die Probe prüft das Anwendungsfenster mit simulierten Zeigerereignissen. Im maximierten Windows-Fenster mit 1536 × 912 Pixeln waren an der 12 cm starken EG-Wand Nr. 7 alle vier Einträge für den Wandfuß sichtbar. Das Öffnen der Eigenschaften verkleinert die Zeichenfläche. Einpassen brachte den ganzen Grundriss wieder ins Bild. In der folgenden Überarbeitung wanderten die Serienbefehle in das Menü am Bauteil und die äußeren Maßketten blieben der beschrifteten Ansicht vorbehalten.

Im synthetischen Hanghaus änderte der Astra-Test die EG-Wand auf 15/250/15 mm und setzte eine Tür mit 900 mm Öffnungsbreite. Die Maßkette war 1550 / 900 / 1550 mm. Die geometrische Prüfung ergab 0 mm Abstand zur Decke. Die gezielte Rücknahme erhielt die zusätzliche Linie im OG. Lastabtrag, Sturz und Auflager sind fachlich offen.

Im Windows-Fenster öffnete die Auswahl der Decke neben der Treppenöffnung den Grundriss des 1. OG. Der Aufbau zeigte 15 mm Belag, 60 mm Estrich, 35 mm Trittschalldämmung und 220 mm Rohplatte. Nach expliziter Kontowahl zeigte die Gesprächsleiste „Platte · 1. OG fixiert“. Die leere Warteschlange entfällt im nachfolgenden Build.

Die Offline-Probe verwirft zwei unterschiedliche Antworten (240 und 245 mm) und übernimmt übereinstimmende Werte. Die italienische Rücknahme lässt die zusätzliche EG-Linie stehen. Der separate Liveversuch erreichte das Nutzungslimit. Eine echte Änderung der Platte durch Astra und die Spracheingabe sind damit noch offen.

Im Test `stair_model_and_section_cache` am kleinen Musterhaus dauerte die erste Zeichnung aus dem schon berechneten Schnittprofil im Debug-Build 8,847 ms. 1.000 erneute Zugriffe auf dieselbe Zeichnung dauerten insgesamt 62,6 µs. Die Probe prüft auch das Verwerfen des alten Schnitts beim Entfernen des Treppenlaufs. Profilberechnung, Bildausgabe und Navigation großer Modelle sind in diesen Zeiten nicht enthalten.

Im maximierten Windows-Fenster (1536 × 912) ließ sich der Lauf vom EG zum 1. OG direkt im Schnitt auswählen. Nach **Schnitt durch Lauf** zeigte **Schnitte** den Bezug zum Treppenlauf. **Lösen** ließ die Achse stehen. Nach Rücknahme war der Treppenlauf im Menü wieder als Bezug sichtbar. Das Beispiel blieb ungespeichert.

### Versetzen einer Schnittachse

A–A und B–B teilen die vorbereitete Geschossgeometrie. Die Raumermittlung vergleicht die Wandobjekte. Bei den Wandfüßen und Plattenrändern zählen auch Öffnungen, die Wand- und Fensterspezifikationen, die Wahl des Aufstands, die Platte und die Treppenöffnung. Dadurch kann auch eine vorläufige Änderung ohne neue Revision einen Neuaufbau auslösen. Die Darstellung der Schnittlinie und die Treffer für den Mauszeiger werden aus der aktuellen Achse berechnet. Die Druckausgabe arbeitet unabhängig.

Die Probe `hanghaus_achsen_und_geschosswechsel` vergleicht SVG und Treffer mit der Neuberechnung nach Versetzen, Geschosswechsel und Änderungen an Wandfuß, Brüstung und Treppen. Bei zwei offenen Schnitten baut `schnittarchiv_vergleich_am_hang` nach dem Entfernen des oberen Laufs nur die Geometrie auf der Ebene der betroffenen Öffnung neu auf. Im Windows-Fenster bei 1536 × 912 Pixeln wechselte die Auswahl der Platte neben der Öffnung im Schnitt vom EG zum Grundriss des 1. OG. Der angezeigte Aufbau betrug 330 mm.

Mit `cargo test --locked --offline -p kionov-plan -- hanghaus_schnittfolge --nocapture --test-threads=1` durchläuft die Probe 24 um jeweils 5 cm versetzte Achsen. Im zweiten Windows-Debug-Lauf brauchte die Neuberechnung 328,7 ms und die vorbereitete Variante 76,7 ms. Im ersten Lauf waren es 254,9 und 56,1 ms. Beide Wege berechnen das aktive Profil neu und erzeugen den SVG-Inhalt. Die Zeiten schließen die Ausgabe am Bildschirm aus.

Der separate Lasttest `cargo test --locked --offline -p kionov-plan -- bueropark_schnittfolge_xxl --ignored --nocapture --test-threads=1` prüft acht Ebenen mit 107.904 Objekten. Der erste Schnitt dauerte im Windows-Debug-Build 27,72 s. Drei versetzte Achsen brauchten anschließend 494, 542 und 521 ms. Diese Zeiten umfassen Profil und Zeichenbefehle ohne Bildschirm- oder SVG-Ausgabe. Für die letzte Achse stimmten SVG und Treffer mit der vollständigen Neuberechnung überein. Für flüssiges Verschieben ist die Rechenzeit weiterhin zu hoch.

### Wandfüße im integrierten Schnitt am 15. Dezember 2026

Die Arbeitsansicht schneidet die Lagen der Wandfüße direkt entlang der Achse. Die Bauteilpolygone stammen aus derselben Funktion wie beim dreidimensionalen Bodenaufbau. An Kreuzungen hat der tiefere Aufstand Vorrang, danach Kern, Dämmung und Putz. Ein Materialwechsel unterbricht einen zusammenhängenden Streifen. Die Ausgabe schneidet die Streifen am Plattenumriss und an der Treppenöffnung ab. Die vollständige Zerlegung des Geschosses in Dreiecke bleibt für Mengen, 3D und den Vergleich erhalten. Die Zuordnung der Öffnungen zu ihren Wänden wird je Geschoss wiederverwendet.

Die Hanghausprobe vergleicht auch zwei entgegengesetzte schräge Schnittachsen mit dem vollständigen Flächenverschnitt. Die Ausgabe überspringt Streifen, deren Enden bei der Abbildung auf das Blatt zusammenfallen. Zusätzliche Tests prüfen eine dreieckig auslaufende Gehrung und einen Materialkonflikt zwischen unterschiedlich hohen Wandfüßen. Am Windows-Einstieg mit 1536 × 912 Pixeln führte ein Klick im Schnitt auf Fenster 59 ins 1. OG. Fenster und Grundriss zeigten dasselbe ausgewählte Element.

Im ersten Messlauf des fertigen Debug-Builds dauerten 24 Schnitte am Hanghaus einschließlich SVG 52,34 ms mit Vorbereitung und 306,12 ms bei vollständiger Neuberechnung. Der XXL-Test brauchte 2,409 s für den ersten Schnitt und 170, 199 und 243 ms für die folgenden. Die letzte XXL-Achse lieferte dieselbe SVG-Ausgabe und dieselben Treffer wie die vollständige Neuberechnung. Die Ergebnisse enthalten keine Bildschirmzeiten und sind abhängig von der Rechnerlast.

Bei der Wiederholung unter paralleler Rechnerlast lagen die XXL-Zeiten bei 4,270 s sowie 205, 176 und 184 ms. Für beide Messläufe gilt dieselbe Einschränkung zur Bildschirmzeit. Der reguläre Workspace-Lauf bestand 968 Tests auf Anhieb. Der Bildserientest überschritt die Grenze von 120 Sekunden für einen Verarbeitungsschritt und bestand im Einzellauf mit unveränderter Grenze. Von sechs regulär übersprungenen Tests lief der XXL-Test separat erfolgreich.

### Wandhöhe im Gespräch an die Decke anpassen

Manuell die Wand auswählen und in den Eigenschaften **Bis UK Decke** wählen. Im Gespräch zuerst die Zielwand binden. „Prüfe den Deckenanschluss“ fordert eine geometrische Prüfung mit Vermerk an. „Zieh die Wand bis unter die Decke“ oder „Porta la parete fino all’intradosso del solaio“ fordert eine Höhenänderung an. Der Rust-Kern bestimmt die Höhe aus dem Geschoss der Wand. Die Aktion setzt den Wandkopf einmalig bündig zur Platte über dem Geschoss oder zur Dachplatte. Eine dauerhaft parametrische Bindung bei beliebigen Folgeänderungen und ein Nachweis des Auflagers stehen aus.

Der Auftrag `bis_uk_decke` darf keine absolute Höhe enthalten. Fehlen die Platte oder die erforderliche Abdeckung, trifft die Wand die Treppenöffnung oder ändert sich der gebundene Modellstand, bleibt die gesamte Gruppe unverändert. Die Außenwand am Plattenrand erfordert einen passenden Randaufbau. Schichten und Dicke werden am vorgeschlagenen Zustand geprüft.

`deckenauftrag_beim_weiterzeichnen` spielt strukturierte Modellantworten offline ein. Eine 2,65 m hohe EG-Wand erhält zunächst nur den Prüfvermerk mit 350 mm Abstand. Der nächste Auftrag ändert die Höhe auf 3,00 m. Der resultierende EG-Grundriss stimmt mit der manuellen Bearbeitung überein. Nach Rücknahme wird die Kombination aus 250 mm Kern, Tragabsicht, 900 mm mittiger Tür und bündigem Wandkopf geprüft. Die Öffnung lässt beidseitig 1550 mm stehen. Die Probe prüft das erneute Einlesen des Modells und die Rücknahme bei erhaltener OG-Zeichnung. `deckenauftrag_ohne_platte_aendert_nichts` prüft den Abbruch ohne Geschossbezug. Sprachaufnahme, Übersetzung des gesprochenen Auftrags durch Astra und Kontingent wurden in dieser Probe nicht getestet.

### 15. Dezember 2026 · Tür im gebundenen Erdgeschoss ändern

1. Eine 4 m lange Wand im EG binden, im OG weiterarbeiten. Im EG den 250 mm starken Ziegelkern, die Tragabsicht, den Anschluss bis UK Decke und eine mittige 900 mm breite Tür anlegen. Die Maßkette zeigt 1550 / 900 / 1550 mm.
2. „Mach sie doch einen Meter breit.“ Die Tür behält ihre Kennung. Die Maßkette wechselt auf 1500 / 1000 / 1500 mm.
3. „Sposta il centro a 170 cm dall’inizio della parete, porta l’altezza a 215 cm e cambia il lato delle cerniere.“ Die Mitte liegt 1700 mm ab Wandstart, die Höhe beträgt 2150 mm. Das Band wechselt bei gleicher Öffnungsseite.
4. Zweimal den letzten Agentenschritt zurücknehmen. Zuerst muss die mittige Meter-Tür erscheinen, danach die ursprüngliche 900-mm-Tür. Die Zeichnung im OG bleibt erhalten.
5. Als separaten Grenzfall Wand und Tür gemeinsam erhöhen und gemeinsam zurücknehmen. Ein Auftrag außerhalb der Wand, eine leere Änderung und eine gleichzeitige Neuanlage dürfen keinen Teilstand schreiben.

Die Rust-Tests mit den Filtern `deckenauftrag` und `tuerkorrektur` speisen strukturierte Antworten ein. Für den Live-Test sind Mikrofon, Kontingent und beide Sprachvarianten separat zu prüfen. Die Türänderung ist auf eine eindeutige, nicht typgebundene Tür begrenzt. Eine Achsumkehr der Wand braucht einen eigenen Schritt.

### 15. Dezember 2026 · Mehrere Türen in einer Wand

Im Grundriss eine Tür wählen und im Agentenbereich über „Auswahl binden“ fixieren. In „KI-Agent direkt“ lässt sich die Bindung über „Tür #… binden“ wechseln. Bei laufendem Auftrag, Warteschlange, offener Texteingabe oder aktivem Mikrofon ist der Wechsel gesperrt.

Der Rust-Test `tuerkorrektur_auswahl_bei_zwei_tueren` legt zwei 900-mm-Türen mit Achsen bei 1 und 3 m in einer 4-m-Wand an. Ohne eindeutige Bindung wird die Änderung abgelehnt. Nach dem Wechsel zur zweiten Tür darf eine alte Antwort für die erste Tür keine Änderung bewirken. Ein einfacher Auswahlklick auf Tür eins lässt den Auftrag für Tür zwei bestehen. Diese wird auf 1000 und dann 1100 mm verbreitert. Eine überlappende Position bei 1200 mm wird verworfen. Nach erneuter Bindung der ersten Tür stellt zweimaliges Rückgängigmachen jeweils den vollständigen vorherigen Plan wieder her. Die erste Tür bleibt gebunden. Der geschossübergreifende Test bindet die EG-Tür aus dem OG über ihre Kennung. Beide Tests verwenden synthetische Antworten.

Im lokalen Windows-Einstieg `--hanghaus --geteilt` bei 1536 × 912 geprüft. In Wand 7 blieb Tür 14 gebunden, als Tür 15 ausgewählt wurde. Nach dem Öffnen von „KI und Konto“ bei mehreren Konten ließ sich „Astra direkt“ öffnen. „Tür #15 binden“ änderte Anzeige und Gesprächsprotokoll auf Tür 15 in Wand 7. Kein Modellaufruf und keine Mikrofonaufnahme bei dieser Bedienprüfung.

### 15. Dezember 2026 · Fenster und Türen in einer Wand

Im Agentenbereich ein vorhandenes Fenster über „Auswahl binden“ fixieren. In „KI-Agent direkt“ lässt sich ein anderes Fenster oder eine Tür gezielt übernehmen. Der Hinweis zur Datenübertragung umfasst Wand- und Öffnungsmaße.

Der Test `fensterauftrag_gemischte_wand` setzt ein Fenster zuerst und danach eine Tür links davon. Für den Auftrag „Ändere das Fenster auf 120 × 125 cm und setze die Brüstung auf 85 cm“ erhält der Kern synthetische Millimeterwerte. Die 4 m lange Wand muss ab A die Maßkette 550 / 900 / 950 / 1200 / 400 ergeben. Die beiden Öffnungen belegen zusammen 3,390 m². Die Auswertung nennt die Tür vor dem Fenster und behält die jeweiligen Kennungen. Für das Fenster liegt die Oberkante bei 2100 mm über Wandfuß. Nach Speicherung und erneutem Einlesen muss die Geometrie übereinstimmen. Die gezielte Rücknahme stellt die Ausgangsgeometrie wieder her.

Ein Konflikt mit einer zwischenzeitlich geänderten Rahmenfuge, eine Brüstung von 2400 mm, eine zu kleine Rahmenöffnung, eine Überschneidung und ein falsch gebundener Auftrag dürfen die Zeichnung nicht verändern. Bei Änderung der Tür bleibt das Fenster unverändert. Geprüft wird die geometrische Ausführung einer strukturierten Antwort. Die Interpretation einer freien Äußerung durch Astra steht separat aus.

Im Windows-Einstieg `--hanghaus --geteilt` wurde Fenster 21 in Wand 5 über die Agentenleiste gebunden. Nach Auswahl von Fenster 124 im Anbau zeigte die Leiste weiterhin Fenster 21 in Wand 5. Kein Modellaufruf oder Mikrofonzugriff bei dieser Prüfung.

### 15. Dezember 2026 · Einzelnes Fenster und Fensterreihen

Im Hanghaus eine 4 m lange EG-Wand binden. Während der Arbeit im OG die Fensterneuanlage für die EG-Wand ausführen. Beispiel „Setze mittig ein Fenster 120 mal 125 cm mit 85 cm Brüstung.“ Im Test `deckenauftrag_beim_weiterzeichnen` muss der Bericht die projektweit gültige Fensterkennung und bei umlaufend 12 mm Montagefuge ein Rahmenaußenmaß von 1176 × 1226 mm anzeigen. „Brüstung auf 95 cm“ muss dasselbe Fenster ändern. Die erste Rücknahme stellt die ursprüngliche Brüstung wieder her, die zweite entfernt das neue Fenster. Das OG bleibt unverändert.

Der Test `fensterauftrag_reihe_und_kollision` legt drei Fenster mit jeweils 800 × 1100 mm und 800 mm Brüstung in einer 4-m-Wand an. Bei gleichen Wandstücken ergibt sich die Maßkette 400 / 800 / 400 / 800 / 400 / 800 / 400 mm. Bei der ersten Achse auf 600 mm und 1200 mm Raster verbleiben 200 und 600 mm an den Enden. Bei 1500 mm Raster endet die dritte Öffnung genau am Wandende. Bei 1501 mm Raster ragt sie um 2 mm darüber hinaus. Die Reihe muss dann vollständig ausbleiben, ebenso bei einer vorhandenen Tür in der Mitte. Geometrische Zulässigkeit ist keine Freigabe für die Ausführung.

Die Tests verwenden synthetische Agentenantworten. Das Eingabeformat unterstützt 1 bis 64 identische Öffnungen je Auftrag. Die gleichmäßige Verteilung bezieht sich auf die gesamte Wand. Bestehende Öffnungen werden bei der Kollisionsprüfung berücksichtigt und nie automatisch verschoben.

Manuelle Gegenprobe im Windows-Einstieg `--hanghaus --geteilt` bei 1536 × 912. Über das Fensterwerkzeug wurde in der 8 m langen Außenwand des EG eine Öffnung eingesetzt und über den Rückgängig-Pfeil wieder entfernt. Sichtbare Objektzahl 52 → 53 → 52. Das Änderungszeichen am Projektnamen verschwand wieder.

### 15. Dezember 2026 · Anschlussparameter aus dem Gespräch

Im EG des Hanghauses ein 1200 × 1250 mm großes Fenster binden. Im OG weiterzeichnen. Beispiel „Setze die Montagefuge auf 15 mm, die Rahmentiefe auf 86 mm, das Glas auf 48 mm und die Fensterbank auf 63 mm Überstand bei 6,5 Grad Neigung.“ Der Test `deckenauftrag_beim_weiterzeichnen` spielt die strukturierte Antwort ein. Rahmen und Bericht müssen 1170 × 1220 mm Außenmaß ergeben. Der Rahmen im Modell hat 43 mm halbe Tiefe. Die unveränderte Rohbauöffnung, das OG und die erneut eingelesenen Anschlussparameter werden getrennt verglichen. Eine anschließende reine Fugenänderung auf 17 mm muss die Fensterbank erhalten. Beide Eingriffe müssen sich einzeln zurücknehmen lassen.

Die IFC-Prüfung sucht im exportierten Text nach `ModeledInstallationGap`, `FrameOuterWidth`, `GlazingThickness` und `SillProjection` in Metern sowie `SillSlopeDegrees` in Grad. Sie belegt keine Übernahme durch Fremdsoftware. Die Bankparameter sind Eigenschaften, eine separate Fensterbankgeometrie im IFC wird damit nicht nachgewiesen.

Der Test `fensterauftrag_anschlussserie` prüft drei neue Fenster mit gemeinsamer Fuge von 16 mm. Eine unzulässige Fuge oder Einrückung muss den gesamten Auftrag verwerfen. Nach der Anlage darf nur eine explizit gebundene Öffnung korrigiert werden. Ein zwischenzeitlich manuell geänderter Überstand blockiert die Rücknahme. Die gemeinsame Rücknahme entfernt die neuen Fenster samt Detailwerten. Bei erneut verwendeten Kennungen muss wieder die Fuge der Wandvorlage gelten.

Windows-Prüfung bei 1536 × 912 über `--hanghaus --geteilt`. Fenster 21 im EG über Eigenschaften → Aufbau geöffnet. D01 Fensterbank, D02 Laibung und D03 Sturz zeigen am unveränderten Beispiel jeweils 12 mm Montagefuge und 82 mm Rahmentiefe. Kein Live-Auftrag und keine Mikrofonaufnahme bei dieser Bedienprüfung.

### 15. Dezember 2026 · Agentenmonitor und Warteschlange

Unter „Agenten“ den Direktmodus öffnen. „Anhalten“ beendet die lokale Verarbeitung des laufenden Auftrags und stoppt die Aufnahme. Der abgebrochene Auftrag steht wieder vor den Folgesätzen. Im Pausenmodus lassen sich Sätze korrigieren, mit den Pfeilen verschieben, entfernen oder ergänzen. Auch ein Befehl für die gezielte Rücknahme wartet auf „Fortsetzen“. Der erneute Versand kann erneut Kontingent verbrauchen. „Stopp“ beendet die Sitzung und verwirft die Liste.

Die Rust-Tests mit dem Filter `monitor_` prüfen den egui-Ereignispfad bei 1440 × 900, 1024 × 620 und 720 × 640. Eine vorab eingetroffene Kontrollantwort darf keine Geometrie verändern. Nach Abbruch ist der Rückkanal geschlossen. Die geänderte Reihenfolge, leere Zeilen, das Entfernen und der erneute Start werden über Schaltflächen geprüft. Synthetische Kontingentfehler, widersprüchliche Antworten und eine ungültige Türbreite müssen auch den nachfolgenden Rücknahmebefehl anhalten.

Für den manuellen Konflikt während der Berechnung die Wandhöhe auf 2800 mm ändern. „Modellstand übernehmen“ liest die neue Höhe und bleibt pausiert. Eine ersetzte Kennung verhindert die Übernahme. Der Test für Geschossplatten nimmt nach einem Widerspruch den ursprünglichen Auftrag erneut aus der Warteschlange.

Am 15. Dezember 2026 unter Windows mit `--hanghaus --geteilt` geprüft. Im Wohnhaus blieben EG und Schnitt A–A sichtbar. „Anhalten“ und „Fortsetzen“ funktionierten mit leerer Liste. Nach der Layoutkorrektur standen „Zuhören“ und „Senden“ bei 1536 × 912 in einer Zeile. Kein Mikrofontest und kein Versand an Astra bei dieser Sichtprüfung.

## Antworten beim Zeichnen hören

Unter Agenten den Direktmodus öffnen, Sprache wählen und „Zuhören“ starten. „Antworten hören“ bzw. „Risposta vocale“ ist anfangs ausgeschaltet. Erst durch Einschalten liest das Programm die letzte Antwort einer abgearbeiteten Folge automatisch vor. Bei paralleler Kontrolle wartet es auf beide Ergebnisse. Direkt eingegebener Text bleibt während der Ausgabe möglich. Im Wechselbetrieb wird während der Wiedergabe keine gesprochene Unterbrechung erfasst. Zum Unterbrechen „Vorlesen stoppen“ verwenden.

Vor dem Sprechen fordert das Programm eine Aufnahmepause an. Der Aufnahmethread beendet den laufenden Satz und meldet das geschlossene Gerät zurück. Nach dem beobachteten Ende der Ausgabe wartet die Anwendung 450 ms und gibt die Aufnahme wieder frei. Fokusverlust, Anhalten, Mikrofon aus oder ein Fehler stoppen die automatische Folge. „Fortsetzen“ schaltet das Mikrofon nicht wieder ein.

Der Filter `gespraech_` prüft mit synthetischen Ereignissen die Abfolge von Aufnahme, Transkription, parallelen Antworten und Folgeauftrag, die Sperre während des Vorlesens und die Freigabe nach Ablauf der Wartezeit. Ein verworfener Satz darf weder ins Modell noch in die Warteschlange gelangen. Vorherige offene Aufträge bleiben pausiert.

Für den lokalen Test `cargo test --locked --offline dialog_massprobe_de_it -- --ignored --nocapture` werden eSpeak NG und Whisper Tiny im Debug-Build benötigt. Synthetische WAV-Daten bleiben im Arbeitsspeicher. Whisper wertet einen Satz in der Wandbegleitung mit zwei Suchbreiten aus. Bei unterschiedlichen erkannten Zahlen oder Längeneinheiten erscheinen beide Lesarten lokal. Der abgelehnte Satz muss neu gesprochen oder getippt werden. Das einzelne Diktat mit manueller Prüfung bleibt unverändert.

Der Vergleich kennt Ziffern, einige häufige Zahlwörter sowie mm, cm und m auf Deutsch und Italienisch. Beide Durchläufe können denselben Fehler machen. Andere Wortfehler, unerkannte Zahlen und Verneinungen sind damit nicht zuverlässig abgedeckt. Die lokale Sprachprobe ersetzt keinen Test mit echten Raumgeräuschen, Lautsprechern, Mikrofon und autorisiertem Astra-Konto.

Windows-Prüfung am 15. Dezember 2026 mit `--hanghaus --geteilt`. Beim Kaltstart mit mehreren Konten erforderte der Direktmodus zunächst das Öffnen des Kontofensters. Nach dessen Schließen ließ sich „Astra direkt“ bei gleichzeitig sichtbarem EG und Schnitt A–A öffnen. Mikrofon aus, kein Live-Auftrag. Im synthetischen Test erkannte Whisper die deutsche Türbreite einmal als „9, 60 m“ und einmal als „90 cm“. Die lokale Prüfung hielt den Auftrag an. Die italienische Türbreite von 90 cm wurde übereinstimmend erkannt, andere Wörter waren fehlerhaft.

## Mehrere Wände im selben Gespräch

Im Direktmodus eine Wand im EG zeichnen und bearbeiten lassen. „Nächste Wand“ löst die Bindung. Der bisherige Dialogkontext wird für die neue Wand geleert. Konto, sichtbares Protokoll und bis zu 32 KI-Schritte bleiben bis zum Gesprächsende erhalten. Entweder eine neue Wand zeichnen oder eine vorhandene auswählen und „Wand #… binden“ anklicken. Ein reiner Geschosswechsel behält das bisherige Ziel.

Nach einer zweiten Bearbeitung im OG zeigt „Andere Wände“ die übrigen Wände mit KI-Änderungen. Die Nummer bezeichnet die Wand. Jede Auswahl nimmt genau deren jüngsten gespeicherten Schritt zurück. Eine zwischenzeitlich geänderte Wandgruppe blockiert die Rücknahme. Strg+Z bleibt die allgemeine Planrücknahme und beendet die Sitzung.

Folgende vollständige Eingaben verarbeitet die Gesprächsleiste lokal, sobald frühere Aufträge abgeschlossen sind. Bei Sprache zählt die tatsächlich erkannte Transkription. Die Nummer 23 ist ein Beispiel.

| Aktion | Deutsch | Italienisch |
|---|---|---|
| Auf die nächste gezeichnete Wand warten | Nächste Wand | Passa alla prossima parete |
| Letzten Schritt an einer bestimmten Wand zurücknehmen | Mach den letzten KI-Schritt an Wand 23 rückgängig | Annulla l’ultima modifica IA alla parete 23 |

Der Test `wall_undo_across_floors` setzt im EG eine Ziegel-Innenwand mit 250 mm Kern, Tragabsicht, 900 mm breiter Tür und Anschlussprüfung um. Er wechselt ins OG, bearbeitet eine weitere Wand und bindet sie über die Oberfläche erneut. Nach der gezielten Rücknahme im EG müssen die OG-Zeichnung, ihr Zeichenanker und das gebundene Ziel unverändert bleiben. Der Test verwendet synthetische Modellantworten und Texteingaben. Mikrofonerkennung und Kontingent sind getrennt zu prüfen.

Windows-Prüfung am 15. Dezember 2026 mit `--hanghaus --geteilt`. In der maximierten Ansicht mit EG und Schnitt A–A ließ sich Wand #9 auswählen und im Direktmodus binden. „Nächste Wand“ wechselte von „Wand #9 fixiert“ zu „Warte auf nächste Wand“. Die Sitzung blieb offen, die Auswahl im Grundriss blieb erhalten. Kein Auftrag versendet, Mikrofon aus.

## Anschlussflächen am Hanghaus

1. Im EG eine Wand anklicken. Unter „Agenten“ mit „Auswahl binden“ übernehmen und „Anschluss prüfen“ wählen. Dafür ist kein Konto erforderlich.
2. Im Direktmodus kann dieselbe Prüfung nach dem Binden mit „Prüfe den Wandanschluss“ oder „Verifica i raccordi della parete“ gestartet werden. Diese vollständigen Sätze verarbeitet die App lokal. Der Bericht steht separat vom an Astra übergebenen Dialog. „Vorlesen“ gibt eine kurze Zusammenfassung in der gewählten Sprache aus.
3. Beide Streifen lesen sich von Wandanfang A nach Wandende B. Die Wanddicke ist zur besseren Erkennbarkeit überhöht. Türkis zeigt die Projektion auf die jeweilige Platte, Rot die fehlende Überdeckung und Weiß eine Öffnung in der Wand. Die Flächen rechts geben Überdeckung und Nennfläche in Quadratmetern an.
4. Eine geänderte Wand oder Platte macht die lokale Prüfung ungültig. Die Wand erneut binden und prüfen. Ein als letzter KI-Schritt bezeichneter Bericht dokumentiert den damaligen Stand.

Berechnet wird der rechteckige Wandquerschnitt in der Draufsicht mit den Öffnungen am jeweiligen Ende der Wandhöhe. Die Projektion ist unabhängig von einem Höhenabstand. Der Bericht weist diesen gesondert aus. Materialübergänge und Überlappungen an Wandkreuzungen werden nicht aufgeteilt. Die Flächen liefern keinen Tragfähigkeitsnachweis. Ein Sturz ist weiterhin konstruktiv zu planen und zu bemessen.

Der geometrische Referenzfall hat 4 m Länge, 28 cm Dicke, eine 90 cm breite Tür und einen 50 cm breiten raumhohen Durchbruch. Der Wandkopf hat 0,9800 m² Nennfläche und der Wandfuß 0,7280 m². Ein außermittiger Deckenausschnitt von 50 × 10 cm lässt am Kopf 0,9300 m² überdeckt. Die Tests `anschluss_flaechen_quer_zur_achse_mit_tuer_und_durchbruch` und `anschluss_lokal_ohne_konto_und_ohne_modellaenderung` prüfen Geometrie, Texteingaben, unveränderte Revision und Ausblenden nach einer Höhenänderung.

Windows-Prüfung am 15. Dezember 2026 mit `--hanghaus --geteilt`. Die lokale Prüfung der EG-Wand #7 ergab bei zwei Türen von 900 und 950 mm auf 8 m Wandlänge 0,9600 m² am Kopf und 0,7380 m² am Fuß. Beide Unterbrechungen waren im unteren Streifen sichtbar. Grundriss und Schnitt blieben bei geöffneter Prüfung sichtbar. Keine externe Anfrage und kein Mikrofontest.

## Lokale Wandbefehle

1. Das synthetische Wohnhaus mit `--hanghaus --geteilt` starten. Im EG das Wandwerkzeug wählen. Unter **Agenten → Lokal direkt → Befehle** die Innenwand, die mittige Tür und die Anschlussprüfung in einer Zeile zusammenstellen.
2. Die Zeile senden und von (1 m, 1,5 m) nach (5 m, 1,5 m) zeichnen. Der Auftrag wartet auf die Wand. Im OG eine eigene Linie zeichnen.
3. Im EG den 250 mm starken Ziegelkern, zusammen mit Putz 280 mm, und die Öffnung mit 1550 / 900 / 1550 mm prüfen. „Tragend“ hält die Planungsabsicht fest. Die Anschlussprüfung liefert Geometrie und offene Prüfpunkte. Tragfähigkeit und Ausführungsdetails brauchen eine Fachprüfung.
4. Über **Lokal #… zurück** die Wandänderung zurücknehmen. Die Linie im OG bleibt bestehen. Strg+Z wirkt auf den allgemeinen Planverlauf.

Der Rust-Test `local_hanghaus` verzögert die Verarbeitung gezielt bis nach der OG-Zeichnung. Er prüft beide Sprachen, die Zuordnung im Verlauf und die Rücknahme. `local_recovery` simuliert einen Kontingentfehler. Erst **Lokal weiterarbeiten → Fortsetzen** verarbeitet die zwei wartenden Sätze der Reihe nach. Bei „Tür mittig 90 cm; nicht spiegeln“ bleibt auch die Tür aus. Die Zeile lässt sich im Monitor berichtigen.

Der lokale Modus erkennt feste Formulierungen und ganzzahlige Maße mit Einheit. Er verwendet kein Sprachmodell zur Interpretation. Die Tests setzen am Text an. Mikrofon, Transkription, Lautsprecher und ein echter ChatGPT-Auftrag sind getrennt zu prüfen.

## Konflikte im Agentenmonitor

- `monitor_interrupts_only_on_affected_revision` hält die zweite Antwort zurück. Eine neue Linie darf die laufende Planung nicht stören. Die Änderung der Zielwand auf 2830 mm stoppt die Übernahme vor der zweiten Antwort. Der Monitor zeigt die bisherige und die neue Höhe auf Deutsch oder Italienisch. Die manuelle Änderung und beide Auftragszeilen bleiben erhalten.
- `monitor_refreshes_same_wall_without_sending` prüft das erneute Einlesen der Wand. Die Auftragsfolge wartet weiterhin auf **Fortsetzen**. Eine ersetzte Identität verhindert die Übernahme des Bezugs.
- `conflicting_door_sizes_show_both_values` liefert die Kontrolle vor der Planung. Bei 900 mm / 850 mm bleibt die Wand unverändert. `platte_weiterzeichnen_und_gezielt_zurueck` prüft dieselbe Reihenfolge für die Rohplatte mit 245 mm / 240 mm. Die Werte stammen aus den strukturierten Aktionen.
- Der Monitor prüft beim ersten Verarbeitungsschritt, beim Wechsel der Bearbeitungsrevision und vor der Auswertung einer vollständigen Antwort. Das lokale Abbrechen trennt den Antwortkanal. Bereits übertragene Anfragen können weiterhin Kontingent verbrauchen.

## KI-Agent am Hanghaus

Am 15. Dezember 2026 lief `begleitung::gespraech::tests::live_hill` mit einem synthetischen EG-Wandauftrag über den ChatGPT-Plan. Angefordert wurde `gpt-6.3-astra`. Planung und Kontrolle lieferten übereinstimmende strukturierte Aktionen. Der erfolgreiche Testlauf dauerte einschließlich Modellprüfung und Rücknahme 8,22 s und meldete insgesamt 4094 Tokens. Daraus lässt sich das verbleibende Kontingent nicht ableiten.

Die 4 m lange Wand erhielt einen Aufbau aus 15 / 250 / 15 mm mit Ziegelkern und tragender Planungsabsicht. Die Türöffnung maß 900 × 2100 mm, mit 1550 mm zu beiden Wandenden. Der Rust-Kern ermittelte 10,110 m² Nettowandfläche und 2,5275 m³ Kernvolumen. Am Wandkopf lagen 1,1200 von 1,1200 m² unter der Platte. Der Prüfhinweis zu Sturz und Auflagern bleibt offen.

Die Modellprüfung umfasste auch Speichern und Lesen im Speicher, den aktiven Zeichenpunkt im OG und die gezielte Rücknahme der Wandgruppe nach einem weiteren Zeichenschritt. Der Test verwendete Text. Mikrofon und Lautsprecher waren nicht Teil des Versuchs. Er ist vom Offline-Lauf ausgenommen und verbraucht bei erneuter Ausführung ChatGPT-Kontingent.

## Gesprochene Türbefehle

Am 15. Dezember 2026 wurden zwei Sprachfolgen mit lokalem eSpeak NG bei 135 Wörtern pro Minute und Whisper Tiny geprüft. `spoken_sequence` verarbeitet pro Sprache eine Aussage zur Innenwand und anschließend die Aufforderung, eine 90 cm breite Tür mittig zu setzen. Die Sitzung lädt das Modell einmal. Die Audiodaten laufen über Pipes im Arbeitsspeicher. Ein Stopp beendet die Verarbeitung. Eine neue Sitzung erhält einen eigenen Prozess.

Im gesonderten Test `live_spoken_door` geht nur die erkannte zweite Äußerung je Sprache an Astra. Die erste dient als lokaler Test des Sitzungskontexts und ändert den Plan nicht. Der Test benötigt ein autorisiertes ChatGPT-Konto und verbraucht Kontingent. Er startet je Sprache am unveränderten synthetischen Hanghaus mit einer 4 m langen EG-Wand.

| Messwert im Live-Lauf | Deutsch | Italienisch |
|---|---:|---:|
| Erster Satz einschließlich Start und Synthese | 1,98 s | 1,95 s |
| Türsatz einschließlich Synthese | 1,30 s | 1,13 s |
| Gemeldete Tokens | 1964 | 1969 |
| Erzeugte Audioantwort | 382102 Bytes | 433906 Bytes |

Beide Transkripte enthielten Wortfehler, aber Tür, 90 cm und Mitte blieben erhalten. Die Öffnung maß jeweils 900 × 2100 mm mit je 1550 mm zu den Wandenden. Die Sprachantwort bezog ihre Breite aus der CAD-Geometrie. Die gezielte Rücknahme stellte die EG-Wand wieder her und ließ die neue OG-Linie stehen. Die Laufzeiten sind Einzelmessungen.

Bei schnellerer Synthese erkannte `dialog_massprobe_de_it` im deutschen Satz widersprüchliche Maße. Der Auftrag wurde vor der Übergabe gestoppt. Das Vokabular darf erkannte Zahlen, Einheiten und Verneinungen aus den beiden Grunddurchläufen nicht überstimmen. Die Erkennung erfasst nur einen Teil ausgeschriebener Zahlen und Verneinungen. Gleiche Fehler aller Durchläufe können unentdeckt bleiben.

Die Tests verwenden synthetisches Audio im Speicher. Die Mikrofonhardware, der Lautsprecher, Gesprächsunterbrechungen im Raum und die Verständlichkeit der erzeugten Antwort wurden damit nicht geprüft.

## Leitungsprobe am Hanghaus

Aus dem Ordner `Plan-Rust` unter Windows mit `.\target\debug\kionov-plan.exe --leitungsprobe --geteilt` starten. Die Probe erzeugt ein eigenes synthetisches Modell im Speicher. Konto und Mikrofon bleiben aus.

Die vier Meter lange EG-Wand erhält einen 250-mm-Ziegelkern und eine mittige 900-mm-Tür. Die Stromleitung bei 1150 mm über Fertigfußboden schneidet die Öffnung bei 2000 mm ab Wandanfang. Die zweite Leitung bei 2200 mm und die dritte auf dem darüberliegenden Geschoss schneiden die Türöffnung nicht. Eine Kollision im Wandkörper außerhalb der Öffnung ist eine eigene Prüfaufgabe.

1. Im Wandbericht den roten Punkt und die Strecke prüfen. Bei einer vorhandenen Wand öffnet **Anschluss prüfen** denselben Bericht. Alternativ „Leitungen prüfen“ oder „Verifica gli impianti“ einzeln eingeben.
2. **Trasse #… prüfen** vergleicht den Treffer erneut mit dem aktuellen Modell. Bei genau einem Treffer startet auch „Umleitung suchen“ oder „Cerca un percorso alternativo“ die lokale Suche. Bei mehreren Treffern die Strecke im Bericht wählen.
3. Der Netzeditor untersucht die gewählte Verbindung. Die Suche kann ohne freie Variante enden. Eine Vorschau verändert die gespeicherten Leitungen nicht. Bereits geöffnete Netzentwürfe bleiben erhalten.
4. Den Netzeditor schließen und nur die Wandänderung zurücknehmen. Eine zwischenzeitlich gezeichnete Linie im OG und das Leitungsnetz bleiben erhalten.

Bei der Windows-Probe am 15. Dezember 2026 waren 68 Strecken im Modell. Die direkte Elektroverbindung #140 zwischen Verteiler und Steckdose traf Tür #209 in Wand #208. Im Trassendialog erschienen zwei Wege mit jeweils 5,84 m statt 1,20 m. Der gewählte Vorschauweg A hatte zwei Bögen und keine gemeldeten Kollisionen oder Nähefälle. Die Vorschau wurde nicht in das Netz übernommen.

Im maximierten Fenster bei 1536 × 912 blieben nach der Höhenkorrektur des Berichts Grundriss und Schnitt nebeneinander sichtbar. Bei einem Startversuch mit mehreren offenen Testfenstern meldete wgpu einen Geräteverlust beim Einrichten der Zeichenfläche. Der nächste Start nach dem Schließen der vorherigen Leitungsprobe gelang. Die Ursache bleibt offen.

Die Prüfung nutzt gerade 3D-Netzstrecken mit ihren gespeicherten Rechteckquerschnitten, die absolute Geschosshöhe sowie Öffnungsbreite, Brüstung, Öffnungshöhe und Wanddicke. Sie prüft ausschließlich das gespeicherte Netz. Fehlende Höhenbezüge werden als ungeklärt gezählt. Der Bericht zählt alle Durchdringungen und zeigt höchstens 64 Einzelstellen. Die roten Punkte zeigen die Projektion innerhalb der Öffnung. Die laufende Arbeit an anderen Gewerken bleibt lokal. Montageabstände, Türschwenkbereiche und die statische Eignung der Trasse sind hier nicht nachgewiesen.

Regressionen in `services_demo_opens_route_without_account`, `services_follow_door_across_floors`, `multiple_services_require_route_selection` und `window_riser_and_clearances` prüfen Einstieg, Netzvorschau, Rücknahme, mehrere Treffer, Fenster mit umgekehrter Achse, Steigleitung und reine Randberührung.

## Leitung direkt umlegen

Die [Leitungsprobe](#leitungsprobe-am-hanghaus) startet im lokalen Direktmodus. Der Befehl **Leitung umlegen** oder „Devia la linea“ sucht für genau eine erkannte Kollision einer Wandöffnung eine Alternative. Die Suche läuft im Hintergrund. Bei mehreren Treffern, ungeklärten Netzbezügen, einer bestehenden Durchbruchsanfrage für diese Strecke oder einem geöffneten Netzeditor wird keine Leitung automatisch geändert.

Die Suche verwendet dieselben Kandidaten wie der manuelle Netzeditor. Priorität haben die kürzeste gefundene Strecke und bei gleicher Länge die geringere Zahl von Bögen. Vor dem Schreiben prüft der Rust-Kern die gebundene Wand, das Netz, die Endpunkte und die Hindernisse am aktuellen Modell. Bei einem Konflikt bleibt der Auftrag in der Warteschlange. Anhalten verwirft die Verbindung zum laufenden Rechenergebnis. Eine gestartete Berechnung kann im Hintergrund auslaufen.

**Umleitung #… zurück**, „Umleitung zurück“ oder „Annulla la deviazione“ stellen die ursprüngliche Verbindung wieder her. Der allgemeine Sprachbefehl zum letzten Agentenschritt berücksichtigt die Reihenfolge von Wand- und Netzänderungen. Pro Gespräch bleiben die letzten 32 Umleitungen verfügbar. Änderungen an Bögen oder Anschlussknoten, neue Abzweige an der Umleitung und neue Durchbruchsanfragen auf Ersatzstrecken verhindern die Rücknahme. Neue unabhängige Verbindungen bleiben erhalten. Die ursprüngliche Kollision wird bei weiterhin gebundener Wand erneut angezeigt.

### Live-Prüfung mit synthetischen Daten

`live_hill_with_route` verwendete am 15. Dezember 2026 zwei parallele Astra-Aufrufe über den ChatGPT-Plan für den Wandauftrag. Die lokale Folgeaufgabe „Leitung umlegen“ war bereits eingereiht. Der Netzgraph blieb lokal. Der vollständige Lauf einschließlich beider Rücknahmen dauerte 8,37 s und meldete 4103 Tokens für die Astra-Aufrufe.

- Wand #208 erhielt 15 / 250 / 15 mm, eine tragende Planungsabsicht und eine mittige Öffnung von 900 × 2100 mm.
- Die Prüfung der 66 Strecken im Live-Fall erkannte die Kollision mit Elektro #140. Der Live-Fall enthält eine zusätzliche Testleitung. Die interaktive Leitungsprobe enthält zusätzlich die zwei Kontrollleitungen über der Tür und im OG.
- Die Umleitung verlängerte die Verbindung von 1,20 auf 5,84 m. Die erneute Prüfung ergab keine Leitungsüberschneidung in der Öffnung. Danach wurden erst die Umleitung und dann die Wandänderung zurückgenommen. Die weitergezeichnete Linie im OG und das Gelände blieben erhalten.
- Der Test verwendet Texteingaben. Akustische Erkennung, Dimensionierung, elektrische Eignung und Montage vor Ort sind durch diesen geometrischen Test nicht abgedeckt.

Für Offline-Regressionen dienen `services_automatic_route_and_undo_across_floors`, `services_abort_and_change_while_routing` und `route_undo_preserves_new_branches_and_checks_touched_parts`.

### Bedienprobe am Windows-Desktop

Am 15. Dezember 2026 wurde die Leitungsprobe mit `--leitungsprobe --geteilt --cpu` maximiert geöffnet. Grundriss EG und Schnitt A–A blieben während beider Aktionen sichtbar. **Leitung umlegen** änderte die Anzeige von 68 Strecken mit einer Kollision auf 70 Strecken ohne Kollision. Der rote Punkt in der Öffnung verschwand. **Umleitung #140 zurück** stellte den Punkt und den Ausgangsbefund wieder her. In beiden Zuständen blieben null Strecken ungeklärt.

Beim vorherigen Start über wgpu mit mehreren geöffneten CAD-Fenstern ging das Grafikgerät verloren. Die Bedienprobe im alternativen Grafikmodus belegt keine Stabilität des wgpu-Starts. Bei 1536 × 912 ist die letzte Textzeile der Deckenprüfung teilweise abgeschnitten.

## Mehrere Leitungen an einer Öffnung

Die lokale Windows-Probe startet über `target\debug\kionov-plan.exe --leitungsprobe --mehrfach --geteilt --cpu`. Zwei Elektrostrecken kreuzen die Öffnung in Wand #208. Die Kontrollleitungen über der Tür und im OG bleiben außerhalb der Öffnung. In der Sprachantwort werden bis zu vier verschiedene Leitungsnummern genannt. Die Auswahl ist auf die ersten 64 gemeldeten Treffer beschränkt.

| Eingabe | Wirkung |
|---|---|
| „Trasse 143 prüfen“ oder „Verifica percorso 143“ | Varianten im Netzeditor öffnen |
| „Leitung 143 umlegen“ oder „Devia la linea numero 143“ | Die ausgewählte Strecke im aktuellen Bericht suchen und den kürzesten gefundenen freien Weg übernehmen |
| „Umleitung 143 zurück“ oder „Annulla percorso 143“ | Die gewählte Änderung zurücknehmen, sofern die betroffenen Verbindungen unverändert sind |

Am Windows-Desktop bei 1536 × 912 wurden über **Leitung umlegen** erst #143 und dann #140 ausgewählt. Beide Strecken verlängerten sich von 1,20 auf 5,44 m. Die Anzeige wechselte von 69 Strecken mit zwei Kollisionen über 71 mit einer auf 73 ohne Kollision in der Tür. Über **Umleitung zurück** wurde zuerst die ältere Änderung #143 zurückgenommen. Die Kollision #143 erschien wieder, #140 blieb umgelegt. Nach der zweiten Rücknahme waren beide Punkte wieder sichtbar. Die Deckenprüfung ist im Bericht weiterhin nur durch Scrollen vollständig lesbar.

Die Tests `services_numbered_commands` und `services_selective_route_queue_and_restore` prüfen Zifferneingaben, mehrdeutige oder unbekannte Nummern, den Sprachwechsel zwischen zwei Aufträgen und das Weiterzeichnen im OG. Die Leitungswahl bleibt lokal. Die Probe belegt weder elektrische Eignung noch Montagefreigabe.

### Erkennung gesprochener Nummern

Bei der lokalen Sprachprobe am 15. Dezember 2026 mit eSpeak NG, 135 Wörtern pro Minute und Whisper Tiny kam keine der sechs synthetischen Äußerungen mit einem verwendbaren vollständigen Nummernbefehl an. Geprüft wurden je zwei Umleitungen und eine Rücknahme auf Deutsch und Italienisch. Die Bedienung über Menü und Texteingabe mit Ziffern bleibt der verlässliche Weg.

Bei „Die erste Leitung“ erzeugte der dritte Erkennungslauf mit Fachwortliste die falsche Lesart „Bezugslinie, Außenwand“. Die Dialogsitzung in `src/sprache.rs` vergleicht jetzt zusätzlich den normalisierten Text mit beiden Durchläufen ohne Fachwortliste. Erreicht keiner der beiden Vergleiche einen Ähnlichkeitswert von 0,55, bricht der Auftrag als unklar ab. Diese Schwelle ist eine Heuristik. Gleichlautende Fehler oder falsche Zahlen in ähnlichen Sätzen können weiterhin durchkommen.

Der Windows-Test `spoken_line_must_not_become_wall` stellt diesen Fall nach. `spoken_sequence` prüft die bisherigen Innenwand- und Türsätze in Deutsch und Italienisch. Beide Tests liefen mit synthetischen Audiodaten und ohne Modellkonto. Das physische Mikrofon und die Ausgabe über Lautsprecher wurden nicht geprüft.

## Leitungsdialog mit Whisper Small

### Lokaler Einstieg

Unter Windows installiert `.\Sprachmodell.ps1 -Profil debug` optional die vier Dateien von [Faster Whisper Small](https://huggingface.co/Systran/faster-whisper-small/tree/536b0662742c02347bc0e980a01041f333bce120) unter `target/debug/Lokal/Whisper-small`. Das Skript prüft SHA-256 und überschreibt keine abweichenden Dateien. Für das Release-Verzeichnis gibt es `-Profil release`. Die Python-Laufzeit und Faster Whisper werden vorausgesetzt. Ohne explizite Modellwahl verwendet CAD NG das Modell neben der EXE, sonst das bisherige Tiny im Benutzerprofil. `KIONOV_WHISPER_MODELL` hat Vorrang. Der Ordnername `Whisper-small` aktiviert 100 ms Vorlauf, 300 ms Nachlauf und ein erweitertes Fachvokabular ohne vorgegebene Nummern.

`target\debug\kionov-plan.exe --leitungsprobe --mehrfach --geteilt --cpu` öffnet die synthetische Probe. Das Mikrofon bleibt bis **Zuhören** ausgeschaltet. Für den automatischen Versuch mit eSpeak NG gehört die Modellvariable in die aktuelle PowerShell-Sitzung, da das Testprogramm in einem anderen Ordner liegt.

```powershell
$env:KIONOV_WHISPER_MODELL = (Resolve-Path target/debug/Lokal/Whisper-small).Path
cargo test --locked --offline -p kionov-plan spoken_numbered_routes -- --ignored --nocapture
```

### Ergebnis vom 15. Dezember 2026

| Synthetische Äußerung | Beobachtung |
|---|---|
| Leitung 143 umlegen. | Nur #140 kollidiert noch. |
| Lege die Leitung Nummer 140 um. | Beide Öffnungskollisionen behoben. |
| Umleitung 143 zurück. | Nur #143 kollidiert wieder. |
| Devia la linea numero 143. | Nur #140 kollidiert noch. |
| Sposta la linea 140. | Die Erkennung lieferte „Sposta la linea. Cento più a ganta.“. Keine Änderung, lokale Rückfrage als WAV mit 222086 Bytes. |
| Devia la linea numero 140. | Korrektur in derselben Sitzung angenommen. Keine Kollision in der Tür. |
| Annulla la deviazione numero 143. | Nur #143 kollidiert wieder. |

Fünf der sechs ursprünglichen Sätze und der Ersatzsatz führten zur erwarteten Fachaktion. Die Zeichnung und der aktive Zeichenpunkt im OG blieben erhalten. Ein allein eingehender, syntaktisch unklarer Leitungssatz löst eine Bitte um Wiederholung aus. Aufträge mit weiteren offenen Schritten bleiben zur Prüfung in der Warteschlange. Die Prüfung deckt keine beliebigen Erkennungsfehler ab. Eine plausibel klingende, durchgehend falsch erkannte Nummer kann weiterhin die falsche Leitung treffen.

Bei gleichem Audio vergleicht der Adapter die akustischen Merkmale vor jeder erneuten Kodierung und verwendet nur bei Übereinstimmung das vorhandene Ergebnis. Nach dem Satz wird es freigegeben. Die drei Textdurchläufe prüfen Zahlen und Verneinungen weiterhin getrennt. Die Testfolge mit sieben synthetischen Äußerungen dauerte einmal 60,77 s ohne Wiederverwendung und 31,39 s mit Wiederverwendung. Mit zusätzlicher Sprachrückfrage und parallelem Build waren es 36,28 s. Die Werte sind Einzelmessungen. Mikrofon, Lautsprecher und natürliche Sprecher wurden nicht geprüft.

### Astra mit Whisper Small

Der gesonderte Live-Test `live_spoken_door` nutzte am 15. Dezember 2026 das gespeicherte Astra-Konto. Nur der transkribierte Türsatz und der synthetische CAD-Kontext wurden an das Modell übergeben. Die erste Äußerung diente lokal zum Start der Sitzung. Die deutsche Erkennung „Das war eine Innenwand-Line.“ war ungenau. Der eigentliche Türsatz wurde in beiden Sprachen richtig transkribiert.

| Sprache | Maßkette in mm | Breite × Höhe in mm | Tokens | Antwort als WAV |
|---|---|---|---|---|
| Deutsch | 1550 / 900 / 1550 | 900 × 2100 | 1969 | 382102 Bytes |
| Italienisch | 1550 / 900 / 1550 | 900 × 2100 | 1974 | 433906 Bytes |

Nach der gezielten Rücknahme entsprach die EG-Wand wieder dem Ausgangszustand. Die zwischenzeitlich gezeichnete OG-Linie blieb erhalten. Diese Prüfung verbrauchte ChatGPT-Kontingent und ist vom rein lokalen Leitungstest getrennt.

## Sturzbereich im Wandkern

15. Dezember 2026 · BIM-10 · synthetisches Wohnhaus am Hang

Die Leitungsprobe öffnet den Schnitt durch die neue Tür. Start mit `kionov-plan.exe --leitungsprobe --geteilt --cpu`. Mit `--mehrfach` kommt eine zweite Leitung in der Türöffnung hinzu und die nachfolgenden Leitungsnummern verschieben sich. Die früheren Protokolle zählen nur Treffer in der Öffnung.

1. Im EG die Tür auswählen und im Menü **Sturz** die Höhe und das Auflager je Seite in Millimetern ändern. **Entfernen** gibt den Bereich an den Wandkern zurück.
2. Alternativ bei gebundener EG-Wand im OG weiterzeichnen. „Sturz 250 mm Auflager 200 mm“ oder „Architrave 240 mm appoggio 180 mm“ eingeben. Diese festen Befehle verarbeitet CAD lokal. Die Dialogantwort nennt Länge und Höhe.
3. Im einfachen Beispiel schneidet Leitung 140 die Türöffnung. Leitung 30 auf 2,28 m und Leitung 143 auf 2,20 m schneiden den Sturzbereich. „Leitung 143 umlegen“ ändert nur diese Strecke. Nach gezielter Rücknahme entsprechen Netzpunkte und Verbindungen wieder dem Ausgangszustand.

### Prüfergebnisse

- Bei 900 mm Türbreite, 250 mm Kernstärke und 2100 mm Öffnungshöhe reserviert der Entwurf 1200 × 250 × 200 mm. 0,0600 m³ wechseln aus der Mauerwerksmenge in die eigene Mengenzeile. Die Summe bleibt 2,5275 m³.
- Die italienische Änderung ergibt 1260 mm Länge. Eine anschließende Türverbreiterung auf 1000 mm ergibt 1360 mm. Beide Änderungen lassen sich einzeln zurücknehmen. Die Linie im OG bleibt erhalten.
- Schnitt in der Mitte sowie 10 mm innerhalb und außerhalb der Auflagergrenze geprüft. Eine umgekehrt gezeichnete Wand hat ebenfalls genau einen Sturzkörper. Speichern und Einlesen der Parameter, zu große Maße und gleiche Mengen bei lokaler Dialogeingabe und manueller Fachoperation sind im Rust-Test abgedeckt.

Die voreingestellten 200 mm Höhe und 150 mm seitliche Überdeckung sind frei gewählte Platzhalter. Sie erlauben keine Aussage über Tragfähigkeit oder Ausführbarkeit. Der Bereich gehört zu einer Innenwand mit einer einzelnen Tür. Eine eigene IFC-Identität und eine statische Bemessung fehlen.

## Mehrere Türen und KI-Agent

15. Dezember 2026 · BIM-10 · Erweiterung des vorigen Versuchs

Die Beschränkung auf eine einzelne Tür entfällt für getrennte Sturzbereiche. Der bisherige Wert der Wand dient als Voreinstellung. Abweichungen und ein ausdrücklich entfernter Bereich werden mit der Türnummer gespeichert. Ein Sturz ist weiterhin ein Teil des Wandkerns. Die Maße dienen der räumlichen Koordination.

- **Direkt am Objekt** die gewünschte Tür wählen und im Menü **Sturz** die Höhe und das Auflager je Seite setzen oder den Bereich entfernen.
- **Lokaler Auftrag** bei gebundener Wand mit mehreren Türen beispielsweise „Sturz Tür 209 240 mm Auflager 180 mm“ oder „Architrave porta 209 240 mm appoggio 180 mm“. Bei fixierter Tür genügt die Kurzform ohne Nummer. Bei unklarem Ziel oder widersprüchlicher Nummer bleibt das Modell unverändert.
- Der **KI-Agent** erhält bei einer eindeutigen Tür deren bisherige Maße. Der bestehende Dialog prüft die Antwort der parallelen Kontrolle und wendet den Auftrag auf die gebundene Tür an. Ein anderer Modellstand verhindert die Übernahme.

Der Test `lintel_two_doors_independent_overrides_and_undo` setzt zwei unterschiedlich hohe Türen in eine 4 m lange Wand. Er prüft unabhängige Maße, unveränderte Nettomenge, überlappende Auflager, uneindeutige Aufträge, gezieltes Entfernen, Speichern und Rücknahme bei aktivem OG. Die Agentenantwort mit zwei Türen wird in diesem Test simuliert.

Der separate Kontotest `live_astra_lintel` lief mit der synthetischen Leitungsprobe und einer fixierten Tür. Der Auftrag lautete „Ändere über der fixierten Tür den Sturzbereich auf 24 cm Höhe. Links und rechts möchte ich jeweils 18 cm Auflager. Lass die Tür selbst unverändert.“ Planung und Kontrolle meldeten zusammen 4472 Tokens. Der Entwurfsbereich über Tür 209 maß anschließend 1260 × 250 × 240 mm und beanspruchte 0,0756 m³. Die Tür blieb 900 × 2100 mm groß. Die Rücknahme stellte 200 mm Höhe und 150 mm Auflager wieder her. Die OG-Linie blieb erhalten. Diese Eingabe erfolgte per Text. Der Lauf prüfte keine Mikrofonaufnahme.

### Folgeauftrag am Hanghaus

Beim separaten Test `live_hill_with_route` am 15. Dezember 2026 liefen Planung und Gegenprüfung über das ChatGPT-Konto parallel. Das Protokoll meldete 4346 Tokens. Während im OG eine Linie entstand, erhielt die EG-Wand einen Ziegelkern von 250 mm und eine mittige Tür von 900 × 2100 mm. Die Maßkette betrug 1550 / 900 / 1550 mm. Die Tragabsicht blieb als ungeprüft gekennzeichnet.

Der anschließende lokale Auftrag verlegte Leitung 140 von 1,20 auf 5,84 m. Die Türöffnung war danach frei. Der Konflikt mit Leitung 30 im Sturzbereich blieb sichtbar. Der Test prüfte die gezielte Rücknahme bei erhaltener OG-Arbeit. Der längere Leitungsweg ist ein geometrischer Vorschlag. Wirtschaftlichkeit und elektrotechnische Eignung sind offen.

Der Release-Lauf zu `40de4b0` bestand mit 1015 Tests ohne Fehler. 14 Sondertests waren im Standardlauf deaktiviert. Die beiden genannten Live-Proben wurden separat ausgeführt. Die lokale Sichtprüfung erfolgte im CPU-Modus mit EG und Schnitt A–A nebeneinander.

## Decke über der gebundenen Wand

15. Dezember 2026 · BIM-10 · Hanghaus mit fixierter EG-Wand

1. Mit `kionov-plan.exe --leitungsprobe --geteilt --cpu` starten. Das Beispiel bindet eine tragend geplante Innenwand im EG. Im OG eine eigene Linie zeichnen.
2. „Rohplatte darüber 24 cm Bodenhöhe fest“ über **Befehle** oder direkt eingeben. Auf Italienisch lautet die Eingabe „Soletta sopra 24 cm quota fissa“. Die lokale Regel sucht die Geschossdecke über der gebundenen Wand. Die aktive Ansicht bestimmt die Platte nicht. Die Oberkante des fertigen Bodens bleibt auf ihrer Höhe.
3. „Sturz 250 mm Auflager 160 mm“ separat einreihen. Die Bindung an die EG-Wand bleibt erhalten. Zweimaliges Rückgängigmachen der Dialogschritte nimmt zuerst die Sturzänderung und dann die Rohplatte zurück. Die OG-Linie bleibt erhalten. Für die letzte Plattenänderung gibt es auch „Platte darüber zurück“ oder „Annulla soletta superiore“.

Der Grenztest setzt absichtlich einen 870 mm hohen Platzhalter über eine 2100 mm hohe Öffnung bei 3000 mm lichter Höhe. Eine Änderung der Rohplatte von 220 auf 240 mm lässt noch 10 statt 30 mm über dem Sturzbereich. Bei 260 mm fehlen 10 mm. Vorschau und Übernahme lehnen diese Änderung ab. Der Modellstand und die Rücknahmehistorie bleiben erhalten. Die Testwerte dienen ausschließlich der Geometrieprüfung.

Ein weiterer Test kürzt die Wand von Hand so weit, dass 50 mm fehlen. Er verschiebt außerdem in einem separaten Versuch die Deckenkontur über den Wandkopf hinaus. Beide Eingriffe werden abgewiesen. Die Prüfung des Plattenrands und der Treppenöffnung gilt für zuvor angeschlossene, weiterhin raumhohe und tragend geplante Wände bei unveränderter Geschossanzahl. Sie prüft keine Tragfähigkeit und keine bauphysikalischen Eigenschaften.

Die Kurzbefehle arbeiten lokal mit ganzen Millimetern oder Zentimetern. Das Befehlsmenü bietet die Plattenänderung als Einzelauftrag an. Die Regressionstests verwenden Texteingaben. Mikrofonerkennung und Sprachausgabe sind in diesen Versuchen nicht enthalten.

Im lokal gestarteten Windows-Fenster mit Grundriss und Schnitt führte die Auswahl unter **Befehle** nach **Senden** zur Dickenänderung von 220 auf 240 mm. Die EG-Höhe sank von 3,000 auf 2,980 m. Das Protokoll nannte 16 angepasste Wände. **Platte zurück** stellte 220 mm und 3,000 m wieder her. Beim Einblenden der Plattenrücknahme wechselte die allgemeine Rückgängig-Schaltfläche bei dieser Fensterbreite in eine zweite Zeile. Die Zeichenflächen wurden dabei vorübergehend kleiner.

## Zeigen und sprechen

15. Dezember 2026 · BIM-10 · Windows

1. Im Grundriss zwei gerade Wände mit einer Lücke zeichnen. **Lokal direkt** oder **KI-Agent direkt** wählen und einmal **Zuhören** drücken. Das Mikrofon bleibt bis zum Stopp aktiv. Beim Vorlesen pausiert es gegen Rückkopplung.
2. „Diese Wand“ sprechen und dabei auf die erste Wand zeigen. Beim zweiten „Wand“ auf die Zielwand zeigen und „mit dieser Wand verbinden“ sagen. Das geht in einem Satz oder in zwei Teilen innerhalb von zwölf Sekunden. Beispiel auf Italienisch „Collega questa parete con questa parete.“ Bei einem freien Zeiger im aktiven Grundriss dient die aktuelle Einzelauswahl als Ersatz.
3. Die Verbindung wird lokal ausgeführt. „Verbindung zurück“ oder „Annulla collegamento“ stellt die vorherigen Wandenden wieder her. Eine zwischenzeitlich gezeichnete unabhängige Linie bleibt erhalten.

Der Zeigerverlauf bleibt während der Sitzung im Arbeitsspeicher, höchstens 90 Sekunden und 3600 Einträge. CAD ordnet die Wortmitten den zeitlich nächsten Aufzeichnungen zu. Eine spätere Mausbewegung während der Spracherkennung soll das Ziel nicht verschieben. Getrennte Wandachsen können sich zu einem T oder einer Ecke verlängern. Bei fluchtenden Wänden wird die Lücke an der zuerst gezeigten Wand geschlossen. Bereits kreuzende Achsen werden nicht gekürzt. Versetzte Parallelen, Typbindungen, weit entfernte Schnittpunkte und mehrdeutige Bezüge brauchen eine andere Bearbeitung. Ein Anschluss ist kein statischer Nachweis.

### Aufnahme und Erkennung

Der Windows-Eingang nutzt einen wiederverwendbaren Puffer mit 16 kHz, Vorlauf und einer Sprechpause von etwa 700 ms. Die Aufnahme setzt nach einem Satz selbstständig fort. Ein Abschnitt ist auf 24 Sekunden begrenzt. Ein Erkennungswiderspruch verwirft den Satz. Ein Gerätefehler oder ein Konflikt bei einem laufenden Agentenauftrag kann die Sitzung weiterhin anhalten.

Die bestehende lokale Faster-Whisper-Laufzeit verwendet CPU-INT8. `./Sprachmodell.ps1 -Modell turbo` prüft und installiert die separat bezogenen Modelldateien unter `target/debug/Lokal/Whisper-turbo`. Die Umgebungsvariable `KIONOV_WHISPER_MODELL` hat Vorrang. Ein vorhandenes Tiny-Modell kann kurze deutsche Zeigebefehle vorab erkennen. Andere Aufträge laufen über das gewählte Hauptmodell. Das [ChatGPT-Kontingent](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) unterstützt an dieser Schnittstelle keine Audiotranskription. Nur ein gestarteter KI-Dialog kann Text und den freigegebenen Bauteilkontext an das Konto senden.

Auf dem geprüften Rechner meldet Windows den NPU Compute Accelerator als betriebsbereit. Die eingebundene ONNX Runtime bietet CPU und Azure an, keinen AMD-NPU-Anbieter. Der Sprachpfad nutzt CTranslate2. Die [AMD-Kompatibilitätsübersicht](https://ryzenai.docs.amd.com/en/latest/relnotes.html) schränkt die Modelltypen für Hawk Point ein. Eine Ausführung von Whisper auf dieser NPU wurde nicht nachgewiesen.
### Beobachtete Ergebnisse

Die automatisierten egui-Proben bei 1440 × 900 und 1280 × 720 verbinden die beiden gezeigten Wände nach Verlassen des Plans. Ein weiterer Test prüft die Fortsetzung nach einem unklaren Satz. Beim separat ausgeführten Test `pointer_audio_real_decoder` wechselte der simulierte Zeiger nach 1000 ms die Wand. Die lokale Erkennung lieferte für synthetisches Deutsch zweimal die Wortmitten 510 und 1610 ms. Der erste Aufruf dauerte 8,59 s, der zweite 0,90 s. Diese Einzelmessungen enthalten weder die Sprechpause noch eine Mikrofonprobe. Der Windows-Start mit `--leitungsprobe --geteilt --cpu` ergab ein reagierendes Fenster. Die manuelle Sichtprüfung wurde abgebrochen.

## Wandauftrag beim Geschosswechsel

Im Grundriss des Wohnhauses am Hang die EG-Wand von (1, 1,5) bis (5, 1,5) zeichnen. In „Lokal direkt“ einmal „Zuhören“ einschalten. Bei „Wand“ auf die Wand zeigen und danach im OG weiterarbeiten.

> Mach aus dieser Wand eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm. Prüfe den Anschluss an die Decke und arbeite die Details aus.

> Trasforma questa parete in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm. Verifica i raccordi della parete.

Der zweite Satzbestandteil beschreibt die neue Tür. Er bindet kein anderes Bauteil. Bei dieser Form des Auftrags muss die lokale Grammatik die gesamte Anweisung verstehen. Unklare Mehrfachbezüge bleiben gesperrt. Während eine Prüfung am anderen Bauteil läuft, wartet die Zeigeanweisung samt den folgenden Sätzen in Aufnahmefolge. Die Sitzung puffert höchstens sechs erkannte Sätze vor der Übergabe an den Dialog.

### Getrennte Prüfwege am 15. Dezember 2026

- **Zeigegeste und Modell**. In `pointer_hanghaus_assembly_while_drawing_upstairs` bindet die zweite gezeichnete Wand bereits den OG-Dialog. Nach der laufenden Wandprüfung wechselt der Sprachauftrag anhand der Wortzeit wieder zum EG. Der Test prüft 280 mm Gesamtstärke, Tragabsicht, die mittige 900-mm-Öffnung, 4 m geometrische Überdeckung am Wandkopf und den Erhalt der OG-Zeichnung samt Zeichenanker. Nach der Rücknahme ist das EG wieder im Ausgangszustand.
- **Lokale Erkennung**. `pointer_audio_assembly_de_it` verwendet dieselbe Modellprobe mit eSpeak NG bei Tempo 135 und Whisper Turbo. Während der ersten 1,6 Sekunden liegt der simulierte Zeiger auf der Wand. Der Decoder erkannte das Zielwort bei 1020 ms auf Deutsch und 1370 ms auf Italienisch. Die überprüfte italienische Fehlhörung „atterrizio“ darf nur nach zwei zusätzlichen Auswertungen mit Fachwortschatz zu „laterizio“ werden. Die Gegenprobe mit „legno“ blieb Holz. Für Holz prüft dieser Test nur das Transkript. `pointer_audio_real_decoder` verband die Wände in zwei Durchläufen mit 8,58 s und 0,74 s reiner Erkennungszeit. Beide Tests liefen separat mit lokalem Modell und ohne Mikrofon.
- **KI-Agent und Folgeauftrag**. Die ursprünglich gesetzte Testnummer stimmte nicht mit der gespeicherten Zuordnung überein. Nach Wahl der aktuellen CAD-Zuordnung liefen in `live_hill_with_route` zwei parallele Aufrufe über das gespeicherte Konto mit synthetischen Wanddaten und Text. Das Protokoll meldete 4403 Tokens und 10,44 s für die gesamte Probe. Die lokale Folgeaktion verlegte Leitung 140 von 1,20 auf 5,84 m. Die Türöffnung war frei, Sturzkonflikt 30 blieb gemeldet. Beide Aktionen wurden bei erhaltener OG-Arbeit zurückgenommen.
- **Blockierter Anschluss**. Im separaten lokalen Wandversuch fordert „Sturzleitung umlegen“ oder „Devia linea architrave“ eine Lösung für Leitung 30 an. Anschluss 7 kollidiert mit W-208 im EG. Ohne Verschieben des Anschlusses wurde kein freier Weg gefunden. Der Test prüft die lokalisierte Rückmeldung, Bereitschaft zum Vorlesen, fortgesetztes Zuhören und das unveränderte Netz. Ein einzelner fehlgeschlagener Suchauftrag ohne wartende Folgeaufträge blockiert die Sitzung nicht.

Für die Audiotests im Projektverzeichnis nach Installation von Modell und Sprachausgabe in PowerShell ausführen.

```powershell
$env:KIONOV_WHISPER_MODELL = (Resolve-Path target/debug/Lokal/Whisper-turbo).Path
cargo test --locked --offline -p kionov-plan pointer_audio_ -- --ignored --test-threads=1 --nocapture
```

Der kombinierte Praxistest mit natürlicher Stimme, realem Mausverlauf, Lautsprecherausgabe und Astra in derselben Sitzung steht aus. Die geometrischen Prüfungen ersetzen weder Bemessung noch Elektroplanung.

### Prüfumfang des Hanghausversuchs

Der Release-Lauf vom 15. Dezember 2026 mit der Anschlussdiagnose umfasste 46 Tests im Aufmaßkern, 18 im Bildkern, 50 im Geometriekern und 910 im CAD-Programm. 1024 bestanden, 16 waren ausgenommen. Der Build begann vor der letzten Änderung des eingebetteten italienischen Wortschatzes und des Vergleichs von „cm“ und „centimetri“. Auf dem anschließenden Quellstand `12ab95e` bestanden die beiden oben genannten separaten Audiotests sowie 74 reguläre Tests aus Begleitung, Mikrofon, Sprache und Netzkoordination. Der lokale Start mit `--leitungsprobe --geteilt --cpu` ergab ein reagierendes Fenster. Die manuelle Sichtprüfung bleibt offen.

Auch `live_variants` lief mit dem in CAD gespeicherten Astra-Konto. Das synthetische italienische Raumprogramm umfasste Wohnen, Küche, Schlafzimmer und Bad. Der Dienst erhielt das Raumprogramm, die Messpunkte blieben lokal. Acht Varianten wurden ausgewertet. Das Testmodell ergab beim vorgegebenen Westeingang 551 mm Höhenunterschied zum Gelände, bei der nördlichen Alternative 24 mm. Der Test wechselte zwischen beiden Varianten, übernahm den Entwurf und nahm ihn zurück. Die Modellantwort meldete 386 Tokens. Die Höhenwerte allein erlauben keine Aussage zur Barrierefreiheit.

## Erster Sprachauftrag

Im Windows-Desktop startet die geöffnete Agentenleiste die lokale Spracherkennung im Hintergrund. Dabei werden nur die Laufzeit und, bei deutschem Turbo-Dialog mit vorhandenem Tiny-Modell, das kleine Modell geladen. Das Mikrofon öffnet sich erst nach „Zuhören“. Ohne Abruf endet der vorbereitete Prozess nach 90 Sekunden. Auch Schließen und Sprachwechsel geben die Vorbereitung frei. Bei späterer Aktivierung kann CAD eine neue Sitzung starten.

Der Aufnahmethread arbeitet unabhängig vom Start der Erkennung. Die erste Aufnahme kann bereits warten, während der Adapter seine Startmeldung vorbereitet. Der bestehende Puffer umfasst sechs abgeschlossene Sätze vor der Erkennung. Für ein unbestätigtes Verb gilt keine Ähnlichkeitsschwelle mehr. Nur bei übereinstimmendem Wortlaut zweier Lesungen kann das kleine Modell den Verbindungsauftrag alleine weitergeben. Bei abweichendem Verb wird das Hauptmodell geladen. Für das Zeigen auf eine einzelne Wand ohne Änderung ist eine weitere Lesung mit Fachvokabular möglich.

### Proben vom 15. Dezember 2026

Mit dem lokal installierten Whisper Turbo, deutschem Tiny-Modell und synthetischer Stimme wurden die drei gesonderten Audioproben nacheinander ausgeführt.

```powershell
$env:KIONOV_WHISPER_MODELL = (Resolve-Path target/debug/Lokal/Whisper-turbo).Path
cargo test --locked --offline -p kionov-plan -- prepared_first_sentence pointer_audio_ --ignored --test-threads=1 --nocapture
```

| Probe | Beobachtung |
|---|---|
| `prepared_first_sentence` | Bei eSpeak-Tempo 175 dauerte die Vorbereitung 4,77 s. Nach der Bereitschaftsmeldung benötigte „Diese Wand mit dieser Wand verbinden“ 2,30 s. Die Wortmitten lagen bei 410 und 1260 ms. |
| `pointer_audio_real_decoder` | Bei Tempo 135 ergaben die kleinen Lesungen im Vorversuch „verbinden“ und „verhindern“. Das Hauptmodell erkannte den Auftrag in zwei Durchläufen mit Wortmitten bei 420 und 1530 ms. Die Wände wurden verbunden. Die Gegenproben mit „nicht verbinden“ und „verhindern“ ließen das Modell unverändert. |
| `pointer_audio_assembly_de_it` | Der EG-Wandauftrag mit OG-Weiterarbeit und Rücknahme gelang auf Deutsch und Italienisch. Die italienische Holz-Gegenprobe blieb erhalten. |

Unter paralleler Rechnerlast brauchte die Gegenprüfung beim langsamen Satz 42,14 und 28,80 Sekunden. Die Messungen betreffen jeweils das übergebene Audiosignal ohne Sprechpause. Sie sind einzelne Beobachtungen mit unterschiedlicher Sprechgeschwindigkeit und erlauben keine allgemeine Aussage über Latenz oder Erkennungsquote. Die Verzögerung bei einem unklaren Befehl, die natürliche Stimme und das reale Mikrofon bleiben offene Praxisprüfungen.

Der gezielte Lauf für Begleitung, Sprache, Mikrofon und Netzkoordination ergab 75 bestandene und 14 ausgenommene Tests. Der Test `standby_transfers_once_and_releases_idle_workers` prüft Ablauf, Schließen, Abruf und fehlgeschlagene Vorbereitung ohne Modellstart.

Am Windows-Einstieg `--leitungsprobe --geteilt --cpu` startete der vorbereitete Python-Prozess um 11:28:48 Uhr und endete ohne Mikrofonaktivierung um 11:30:18 Uhr. Das CAD-Fenster reagierte anschließend weiterhin. Der vollständige Release-Lauf auf `a996c75` ergab 46 bestandene Tests im Aufmaßkern, 18 im Bildkern, 50 im Geometriekern und 911 im CAD-Programm. Insgesamt bestanden 1025 Tests, 17 waren ausgenommen. Die separat wiederholte Probe `prepared_first_sentence` dauerte nach Abschluss des CAD-Builds 9,98 s bis zur Bereitschaft und 1,17 s für die Erkennung. Die beiden Wortmitten blieben bei 410 und 1260 ms.

## Maßfragen während der Planung

Im Grundriss über **Agenten** entweder **Lokal direkt** oder **KI-Agent direkt** öffnen. **Zuhören** einmal einschalten. **Antworten hören** aktiviert die lokale Sprachausgabe. Für den KI-Versuch zusätzlich **Parallel prüfen** wählen.

Während eine Wand bearbeitet wird, auf ein anderes Bauteil zeigen und eine der folgenden Fragen stellen. Die gesprochene Frage bezieht sich auf den Zeitpunkt des Bauteilworts. Fehlt dort ein Treffer, verwendet CAD die damalige Auswahl im aktiven Grundriss. Ohne eindeutige Wortzeit oder bei einem inzwischen geänderten Objekt fordert CAD eine neue Angabe an. Im direkten Dialog beziehen sich getippte Fragen auf das fixierte Objekt. Im Modus **Nur Gespräch** sind die gesprochenen Zeigefragen ebenfalls lokal möglich.

| Deutsch | Italiano | Modellwert |
|---|---|---|
| Wie dick ist diese Wand? | Quanto è spessa questa parete? | Gesamtdicke |
| Wie lang ist diese Wand? | Quanto è lunga questa parete? | Achslänge |
| Wie hoch ist diese Wand? | Quanto è alta questa parete? | Im Plan hinterlegte Höhe |
| Ist diese Wand tragend? | Questa parete è portante? | Eingetragene Tragabsicht mit Hinweis auf ausstehende Prüfung |
| Wie breit ist diese Tür? | Quanto è larga questa porta? | Modellierte Öffnungsbreite |
| Wie hoch ist dieses Fenster? | Quanto è alta questa finestra? | Modellierte Öffnungshöhe |

Bei Türen und Fenstern sind Breite und Höhe abrufbar. Die Antwort nennt das Bauteil, sein Geschoss und das auf ganze Millimeter gerundete Modellmaß. Die Öffnungsbreite erlaubt keine Aussage zur lichten Durchgangsbreite. Die feste Liste kurzer Modellfragen bleibt lokal. Die Antwort ändert keine Auswahl, bindet kein neues Ziel und landet nicht im an den KI-Agenten übergebenen Verlauf. Bis zu vier Antworten warten auf die Sprachausgabe. Beim Ausschalten werden wartende Antworten verworfen.

### Kombinierter Versuch am Wohnhaus am Hang

Der gesonderte Windows-Test `live_spoken_hanghaus_parallel` verwendet das aktuell in CAD für den KI-Agenten gespeicherte Konto. Er verbraucht ChatGPT-Kontingent. Nur der erkannte synthetische Wandauftrag und der zugehörige CAD-Kontext werden für zwei parallele Modellaufrufe verwendet. Sprachdaten, Zeigerverlauf und Messfrage bleiben lokal. Für die Wiederholung sind das installierte Whisper-Modell und die lokale Sprachausgabe erforderlich.

```powershell
$env:KIONOV_WHISPER_MODELL = (Resolve-Path target/debug/Lokal/Whisper-turbo).Path
cargo test --locked --offline -p kionov-plan live_spoken_hanghaus_parallel -- --ignored --nocapture
```

1. Im EG entsteht Wand 208 von (1, 1,5) bis (5, 1,5). Die synthetische Stimme bittet um eine tragende Innenwand mit 25 cm Ziegel, mittiger 90-cm-Tür, Prüfung des Deckenanschlusses und Ausarbeitung der Details. Die Zeigerfolge liegt für die ersten 1,6 Sekunden auf der EG-Wand. Whisper liefert die Zeitmarken 1020 und 6260 ms für Wand und Tür.
2. Während der Erkennung entsteht im ersten Obergeschoss Wand 209 von (2, 2) bis (3, 3). Nach Start der beiden Agenten wird der nächste Wandpunkt gesetzt. Eine zweite synthetische Aufnahme fragt „Wie lang ist diese Wand?“. Der Zeiger liegt jetzt auf Wand 209. CAD liefert 1414 mm Achslänge und erzeugt dafür lokal ein Audiosignal im Speicher.
3. Der für die anschließende Verarbeitung eingereihte Textauftrag „Leitung umlegen“ bleibt bei Wand 208. Die beiden Astra-Antworten stimmen fachlich überein. Im EG entstehen ein 250-mm-Ziegelkern mit beidseitig 15 mm Putz und eine Öffnung von 900 × 2100 mm. Die Maßkette beträgt 1550 / 900 / 1550 mm. Die Achse liegt auf 4,000 von 4,000 m unter der Platte. Die Tragabsicht bleibt ungeprüft.
4. Die lokale Trassensuche verlegt Leitung 140 von 1,20 auf 5,84 m. Leitung 30 bleibt als Konflikt am Sturz sichtbar. Die Rücknahmen stellen zuerst den Öffnungskonflikt und dann das ursprüngliche EG wieder her. Das OG und der Zeichenanker bleiben erhalten.

Am 15. Dezember 2026 liefen zwei kombinierte Versuche. Der erste meldete 4343 Tokens und 32,21 s. Der zweite meldete 4346 Tokens und 23,98 s. Beim zweiten Lauf erkannten zwei lokale Lesungen die Maßfrage in 0,53 s als „Wie lang ist dieser Wand?“. Diese grammatische Abweichung wird nur für die lesende Maßfrage akzeptiert. Die Einzelmessung umfasst keine Sprechpause und keine Lautsprecherausgabe. Der Test simuliert Zeigerzeiten und den Mikrofoneingang. Echte Mausbewegungen zusammen mit natürlicher Sprache, Raumgeräuschen und Lautsprecherausgabe stehen als Praxisprüfung aus.

Der Test `pointer_question_preserves_agent_and_drawing` prüft zusätzlich deutsche und italienische Fragen, fehlende Wortzeiten, abweichende Bauteildaten, mehrere getippte Fragen, das Leeren der Sprachausgabe und den Erhalt eines laufenden Auftrags.

## Kurze Auswahl einer Leitung

Am 15. Dezember 2026 lieferte `spoken_line_must_not_become_wall` auf `f874878` bei „Die erste Leitung“ den Wortlaut „Die erste Reitung“. Sowohl die zwei Durchläufe ohne Vorgabe als auch die Proben mit Architektur- und Elektrowortschatz ergaben denselben Fehler. „Die zweite Leitung“, „Die erste Wand“ und „Die erste Zeitung“ wurden bei gleicher Sprechgeschwindigkeit wörtlich erkannt. Eine automatische Ersetzung hätte auch ein tatsächlich anders gesprochenes Wort in eine Leitung verwandeln können.

Im Sprachdialog prüft `check_spoken_selection` kurze deutsche und italienische Auswahlen mit Ordnungszahl von eins bis zehn oder „letzte“. Weicht ein gleich langes Wort an genau einer Stelle von Leitung, Linie, Trasse, linea oder tratta ab, hält CAD den Satz lokal an und verwirft die Wortzeiten. Die Sitzung kann den nächsten Satz annehmen. Der Nutzer kann die Bauteilnummer nennen. Die Prüfung verändert weder das freie Diktat noch manuelle Texteingaben. Sie ist eine Heuristik und kann bei ähnlich geschriebenen Wörtern eine unnötige Rückfrage verursachen. Auslassungen, längere Sätze und beliebige andere Fehlhörungen deckt sie nicht ab.

Bei parallel laufendem Release-Build auf `f874878` benötigte der synthetische Befehl „Diese Wand mit dieser Wand verbinden“ mit 175 Wörtern pro Minute 0,55 s nach der Vorbereitung. Bei 135 Wörtern pro Minute stieg die Erkennungszeit mit zusätzlicher Gegenprüfung auf 15,77 und 10,07 s. Beide Versuche mit festem Zeigerwechsel nach einer Sekunde verbanden die richtigen Wände. „Nicht verbinden“ und „verhindern“ lösten keine Änderung aus. Die Werte sind Einzelmessungen.

Nach der Änderung bestanden 77 gezielte Tests. 15 weitere blieben beim gezielten Standardlauf ausgenommen. Sechs gesondert gestartete Windows-Proben mit synthetischem Audio bestanden ebenfalls. Geprüft wurden deutsche und italienische WAV-Ausgabe, die missverständliche Leitungsauswahl, beide Wand- und Türdialoge, der geschossübergreifende Hanghausauftrag einschließlich der italienischen Holzvariante, die Zeigerzuordnung mit Gegenproben und der vorbereitete erste Satz. Die Erkennungszeiten für den Verbindungsbefehl betrugen diesmal 0,62 s mit 175 Wörtern pro Minute sowie 18,48 und 11,95 s mit 135 Wörtern pro Minute. Keine dieser Messungen umfasst den realen Mikrofoneingang.

Der korrigierte Windows-Debug-Build startete mit `--leitungsprobe --geteilt --cpu`. Das neue Fenster reagierte und schrieb beim Start keine Fehler. Das alte Testfenster blieb wegen der Rückfrage zum Projektstand offen. Der kombinierte Astra-Versuch auf `f874878` wurde für diese rein lokale Prüfung nicht erneut ausgeführt.

Der vollständige Release-Lauf mit `cargo test --workspace --locked --offline --release -- --test-threads=5 --quiet` auf `7b6b2ed` ergab 46 bestandene Tests im Aufmaßkern, 18 im Bildkern, 50 im Geometriekern und 913 im CAD-Programm. Insgesamt bestanden 1027 Tests, 18 waren im Standardlauf ausgenommen. Die sechs separat ausgeführten Sprachproben sind in den 1027 nicht enthalten.

## Zwei Wände mit Sprechpause

Im Grundriss über **Agenten → Lokal direkt → Zuhören** zwei noch getrennte Wände desselben Geschosses zeigen. Auf der ersten Wand „Diese Wand“ sagen, kurz pausieren und auf der zweiten „mit dieser Wand verbinden“ sagen. Zwischen den beiden gesprochenen Wandbezügen dürfen höchstens zwölf Sekunden liegen. Ein durchgehender Satz bleibt möglich. **KI Schritt zurück** nimmt die Verbindung zurück. Die synthetische Probe verwendet eine waagerechte Wand von (50, 50) bis (53, 50) und die durchgehende zweite Wand von (54, 49) bis (54, 52). Das erste Ende wandert nach (54, 50).

Die Dialogsitzung kann zusätzlich zu Whisper Turbo und dem lokal verfügbaren Tiny das parallel zu Turbo installierte Modell `Lokal/Whisper-small` verwenden. Der Dialog lädt keine Modelle aus dem Netz. Bei einem uneindeutigen kurzen deutschen Verbindungsbefehl liest Small die Aufnahme zweimal ohne vorgegebenes Verb. Beide Lesungen müssen die vollständige Anweisung liefern. Die entsprechenden Wortzeiten beider Modelle dürfen höchstens 200 ms auseinanderliegen. Für kurze italienische Zeigebefehle und Maßfragen prüft Small direkt zwei vollständige Lesungen. Unbekannte italienische Sätze können durch diese zusätzliche Prüfung länger dauern. Fehlt Small oder kann es nicht starten, bleibt der Turbo-Pfad verfügbar.

Eine fehlende Aufnahme, eine unklare Erkennung oder ein verworfener Satz unterbricht einen begonnenen zweiteiligen Zeigebefehl. Die Audiouhr bestimmt die Reihenfolge. Die nächste vollständige Anweisung kann ohne erneutes Einschalten erfolgen. `interrupted_pair_cannot_resume_with_an_old_wall` prüft die Unterbrechung, explizite Verneinungen, umgekehrte Zeitfolge, die Fortsetzung und die Rücknahme. `spoken_pair_with_pause_and_italian_join` verwendet zwei deutsche Aufnahmen mit 2,6 s Abstand zwischen den Aufnahmebeginnen sowie „Collega questa parete con questa parete“ und „Quanto è lunga questa parete?“. Die italienische Antwort beträgt 3000 mm.

### Geräuschprobe unter Windows

[Sprachprobe.py](Sprachprobe.py) führt den im Rust-Quelltext eingebetteten Decoder in einer eigenen lokalen Sitzung aus. Erforderlich sind die Python-Laufzeit des Diktats, die lokalen Modelle und die deutsche eSpeak-NG-Stimme. Aufruf im Ordner `Plan-Rust` mit dem passenden Python-Interpreter.

```powershell
python -I -B Test/UX-02/Sprachprobe.py
```

Der Test verwendet dieselben drei Sätze bei 135 und 175 Wörtern pro Minute. Zur zweiten Gruppe kommt reproduzierbares weißes Rauschen mit 20 dB Signal-Rausch-Abstand, bezogen auf den quadratischen Mittelwert der gesamten Aufnahme. Der Decoder muss für einen Verbindungsauftrag beide Wortzeiten auf verschiedenen Seiten des simulierten Zeigerwechsels bei 1000 ms liefern. Eine Gegenprobe muss entweder wortgetreu oder als unsicher erkannt werden. Die Probe wertet den Decoder aus. Die Modelländerung und Rücknahme prüfen die Rust-Tests getrennt.

Im ersten Versuch erschienen bei 175 Wörtern pro Minute mit Rauschen „Lila-Mand“ und „Lilleband“ ohne Zeigezeiten. Eine verkürzte Verarbeitung des Audiosignals führte zu Wortwiederholungen. Auch die experimentellen Rauschfilter lösten die Verwechslung nicht. Beide Ansätze wurden verworfen.

Wenn Turbo die Zeigezeiten verliert und Tiny zwei Wandbezüge meldet, müssen zwei Turbo-Lesungen das Verb „verbinden“ und die wiederholte Satzstruktur bestätigen. Zwei weitere Tiny-Lesungen müssen die Wandbezüge ohne Fachwortvorgabe bestätigen. Erst dann darf Small mit Fachwortliste den vollständigen Auftrag samt Wortzeiten prüfen. Widersprüche führen zur Rückfrage. Die Modelle arbeiten auf derselben Aufnahme. Übereinstimmung schließt gemeinsame Fehler nicht aus.

| Satz | 135 ohne Zusatz | 175 ohne Zusatz | 135 bei 20 dB | 175 bei 20 dB |
|---|---:|---:|---:|---:|
| Diese Wand mit dieser Wand verbinden | 5,64 s | 0,62 s | 10,82 s | 13,14 s |
| Diese Wand nicht mit dieser Wand verbinden | 0,65 s | 0,55 s | 0,66 s | 0,57 s |
| Diese Wand mit dieser Wand verhindern | 16,34 s | 10,29 s | 11,02 s | 10,79 s, unklar |

Beim zweiten Versuch stimmten elf Transkripte nach Normalisierung der Zeichensetzung und Großschreibung. Die letzte Gegenprobe wurde als unsicher zurückgewiesen. Beim schnellen Verbindungsauftrag mit Rauschen lagen die Wortmitten bei 290 und 1160 ms. Die zwölf Einzelfälle verwenden dieselbe synthetische Stimme. Sie erlauben keine Aussage zur Erkennungsquote in einem Büro. Die Zeitwerte umfassen die Verarbeitung ab Übergabe des vollständigen Audiosignals, einschließlich eines etwaigen Nachladens lokaler Modelle. Mikrofon, natürliche Stimme, Nachhall, echte Zeigerbewegung und hörbare Ausgabe sind separat zu prüfen.

Auf `9484b38` bestanden im vollständigen Release-Lauf 46 Tests des Aufmaßkerns, 18 des Bildkerns, 50 des Geometriekerns und 914 der CAD-Anwendung. Das ergibt 1028 bestandene und 19 ausgenommene Tests. Sieben gesonderte Windows-Sprachproben bestanden im Debug-Build. Darunter waren die deutsche Zweiteilung, der italienische Wandanschluss, eine anschließende italienische Maßfrage und der geschossübergreifende Hanghausauftrag in beiden Sprachen. Bei parallel laufenden Builds benötigte die langsamere deutsche Verbindung 9,03 und 5,39 s, die schnellere nach Vorbereitung 0,87 s. Der letzte lokale Einstieg mit `--leitungsprobe --geteilt --cpu` ergab ein reagierendes Fenster und ein leeres Fehlerprotokoll. Kein zusätzlicher Modellaufruf für diese lokale Änderung.

In einer separaten Gegenprobe mit 175 Wörtern pro Minute und 20 dB wurde keine der Formulierungen „vergleichen“, „trennen“, „verbinden ohne Verschieben“ und „nicht verbinden“ als einfacher Verbindungsauftrag erkannt. Beim Vergleich war der Bauteilname falsch, die drei anderen Fälle wurden als unklar eingestuft. Das Verfahren ist für freie Aufträge bei Hintergrundgeräuschen noch nicht abgenommen.

## OpenAI-Spracherkennung im Hanghaus

Stand 15. Dezember 2026 · BIM-10

Im gestarteten Beispiel `--leitungsprobe --geteilt --cpu` ist der lokale Dialog bereits offen. Im normalen Projekt unter **Agenten** entweder **Lokal direkt** für CAD-Befehle oder **KI-Agent direkt** für das Gespräch mit dem in CAD gewählten Konto starten. Bei Bedarf **Italiano** wählen. Dann **Audio an OpenAI · API** ankreuzen und **Zuhören · API kostenpflichtig** drücken. Die Wahl allein öffnet kein Mikrofon. Bis zum Stopp gehen abgesetzte Sprachabschnitte automatisch an den Dienst, einschließlich eventuell mitaufgenommener Hintergrundstimmen. Über die rote Schaltfläche das Zuhören beenden. Ohne Häkchen läuft die Erkennung lokal. Das einzelne Diktat bleibt lokal.

CAD liest `OPENAI_API_KEY` aus der Prozessumgebung. Fehlt der Schlüssel, ist die Option gesperrt. Kein Schlüssel gehört in das Projekt. Das Mikrofon erkennt die Sprechpausen lokal, normalerweise nach 700 ms Ruhe, und schließt einen Abschnitt spätestens nach 24 Sekunden ab. Es gibt keine laufende Übertragung einzelner Wörter. Der [Transkriptionsdienst](https://developers.openai.com/api/docs/guides/speech-to-text) erhält pro Abschnitt eine WAV-Datei, Sprachwahl, Modellname und statische Fachbegriffe. Die Zuordnung zu Mausspur und Auswahl erfolgt anschließend auf dem Gerät. Bei Zeigebefehlen bestimmt die installierte lokale Whisper-Laufzeit die Wortzeiten. Ohne eindeutige Zeiten wird der Zeigebefehl verworfen. Ein erkannter Text und der für den Auftrag vorgesehene Bauteilkontext können im KI-Modus anschließend separat an den KI-Agenten gehen.

Ein Fehler des Dienstes beendet das Zuhören. CAD wiederholt die Anfrage nicht automatisch. Ein Stopp verwirft ausstehende Resultate, kann bereits versendetes Audio aber nicht zurückholen. Die [Abrechnung der API](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform) läuft getrennt vom ChatGPT-Konto. Die [Gutschrift für berechtigte Abonnements](https://help.openai.com/en/articles/20001626-api-credits-benefit-for-eligible-chatgpt-subscriptions) muss für die richtige API-Organisation verfügbar sein. Der Listenpreis von [GPT Transcribe](https://developers.openai.com/api/docs/models/gpt-transcribe) lag beim Test bei 0,0045 USD je übermittelter Audiominute.

### Proben mit synthetischer Stimme

Die gesondert aktivierten Windows-Tests verwenden eSpeak NG und simulierte Mauspositionen. Die Zeiten beginnen mit der Übergabe des fertigen Audioblocks und umfassen API und lokale Wortzuordnung. Aufnahmezeit und Sprechpause kommen im Betrieb dazu.

- `live_api_spoken_join` verband die beiden gezeigten Wände und nahm die Verbindung zurück. Die Wortmitten lagen bei 460 und 1430 ms. Die Gegenproben mit „nicht verbinden“ und „verhindern“ ließen die Zeichnung unverändert. Die drei Anfragen dauerten 1,54, 0,88 und 0,85 Sekunden.
- `live_api_hanghaus` beantwortete „Wie liegt diese Wand auf?“ und „Reicht diese Wand bis zur Decke?“ jeweils auf Deutsch und Italienisch in 0,79 bis 3,50 Sekunden. Im EG liegen oben 1,0000 m² Kernfläche unter der Platte und unten 0,7750 m² über der Platte. Die mittige Tür nimmt unten 0,90 × 0,25 m heraus. Die OG-Zeichnung einschließlich Anfangspunkt, Projektstand und Revision blieb erhalten. Ein separater geometrischer Test erfasst 0,25 m² fehlende Überdeckung durch eine Treppenöffnung von Station 2 bis 4 m. Das ist eine Flächenprojektion, die Tragfähigkeit bleibt ungeprüft.
- `live_api_assembly_de_it` zeigte eine Grenze der Erkennung. Beim ersten Versuch wurde „Tür mittig“ zu „Tür mit“. CAD änderte nichts. Die Rückfrage nennt nun die fehlende Position. Ein eigener Regressionstest schützt diesen Fall. Mit „Mach aus dieser Wand eine tragende Innenwand mit 25 Zentimeter Ziegel und setze mittig eine 90 Zentimeter Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus.“ sowie dem italienischen Auftrag gelangen Modellierung und gezielte Rücknahme. Die Erkennung dauerte 1,88 und 1,98 Sekunden. Beide Tests verwenden lokale CAD-Befehle nach der Transkription.
- Die Oberfläche wurde mit und ohne gesetzten API-Schlüssel bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 im egui-Test geprüft. Ungültige Antworten, Verbindungsstatus, 401, 403, 429, 500 und ein vorab gesetzter Stopp werden ohne Ausgabe fremder Antwortinhalte behandelt.

Offen bleiben natürliche Stimmen, reale Mausbewegungen, Akustik im Büro, Hintergrundgespräche, Erkennungsqualität bei längerer Nutzung und die Mikrofonprüfung am Gerät. Aus den Einzelfällen lässt sich keine allgemeine Erkennungsquote ableiten.

### Sprache und KI-Agent im selben Auftrag

`live_transcribe_and_astra_parallel` lief mit der separaten Speech-API und dem aktuell in CAD für Astra gespeicherten ChatGPT-Konto. Die beiden Sprachabschnitte waren synthetisch. Der erkannte EG-Auftrag wurde vor dem Versand in der Probe auf 250 mm Ziegel, 900 mm Tür, Tragabsicht und Anschlussprüfung geprüft. Astra erhielt Text und synthetischen Modellkontext. Die beiden parallelen Modellaufrufe für Planung und Kontrolle meldeten zusammen 4332 Tokens. Das belegt den erfolgreichen Auftrag über diese Sitzung. Das verfügbare Guthaben und die tatsächliche Abrechnung wurden nicht ausgelesen.

Die Maßfrage zur OG-Wand wurde nach 1,05 s transkribiert. CAD antwortete lokal mit 1414 mm. Im EG änderte sich Wand 208 von 360 auf 280 mm mit 15 mm Putz je Seite und 250 mm Ziegel. Die Öffnung lag bei 1550 / 900 / 1550 mm. Der Anschluss an die Decke war geometrisch bündig. Ein serieller Folgeauftrag legte Trasse 140 von 1,20 auf 5,84 m um. Der Türbereich war danach frei. Die separate Kollision mit Leitung 30 am Sturz blieb offen. Gezielte Rücknahme beider Schritte stellte das EG wieder her und bewahrte OG und Zeichenanker. Der gesamte Test dauerte 11,25 s. Die 91 regulären Tests der betroffenen Module bestanden. Die Live-Proben sind vom automatischen Lauf getrennt.

### Lokaler Einstieg und Offline-Proben

[KIONOV-Sprachprobe.cmd](../../KIONOV-Sprachprobe.cmd) startete unter Windows die lokale Debug-Version 0.9.9 mit `--leitungsprobe --geteilt --cpu`. Das Fenster reagierte. Die Probe öffnet eine synthetische Zeichnung im Modus **CAD · lokal**. Für den Kontodialog zuerst **Stopp**, dann **KI-Agent direkt** wählen. Optional **Parallel prüfen** für einen zweiten Modellaufruf aktivieren. Dann **Audio an OpenAI · API** und **Zuhören · API kostenpflichtig** wählen. Die Probe aktiviert weder Mikrofon noch Versand von selbst. Der Startmodus mit `--cpu` ist kein Leistungstest des GPU-Renderers.

Vier weitere Windows-Tests mit leerer API-Schlüsselvariable im Testprozess funktionierten vollständig lokal. `pointer_audio_assembly_de_it`, `pointer_audio_real_decoder`, `prepared_first_sentence` und `spoken_pair_with_pause_and_italian_join` prüften unter anderem die getrennte Nennung beider Wände, die Verneinung und die italienische Maßfrage. Parallel zum Release-Build dauerte der vorbereitete kurze Befehl 0,49 Sekunden und eine andere lokale Verbindung 8,09 Sekunden. Die Laufzeit hängt von Modell, Aufwärmzustand und Systemlast ab.

Der vollständige Release-Lauf zum Quellstand `3c924bc` bestand mit 46 Tests für Aufmaß, 18 für Bildverarbeitung, 50 für Geometrie und 921 für CAD. Insgesamt bestanden 1035 reguläre Tests ohne Fehler. 23 Tests waren im regulären Lauf ausgenommen. Vier API-Proben einschließlich des Astra-Auftrags und vier lokale Sprachproben wurden während der Entwicklung gesondert im Windows-Debug-Build ausgeführt.

## Zeigen in Schnitt und 3D

15. Dezember 2026 · BIM-10, ENT-01 und LAND-01

Im [Hanghaus](../../KIONOV-Sprachprobe.cmd) bleibt das Mikrofon aus, bis man es im Agentendialog startet. Nach dem Start lässt sich in der Schnittfläche ohne Klick auf die EG-Tür zeigen und „Wie breit ist diese Tür?“ fragen. Eine andere Möglichkeit ist, am Wandkopf „Diese Wand“ zu sagen und nach einer Pause „Putz 20 mm“ anzuschließen. Bei einem Ansichtswechsel bleibt das Gespräch aktiv. Bei Fokusverlust beendet CAD das Zuhören. Der Modellbezug und der Verlauf der Maus bleiben auf dem Rechner. Für die optional zugeschaltete API gelten die Versandregeln des Sprachdialogs.

### Abgleich der Ansichten

- Im egui-Test `spoken_section_door_during_upper_floor_work` wird die Öffnung aus dem gezeichneten Schnitt getroffen. Die Antwort beträgt 900 mm. Der Zeiger liegt beim Eintreffen des Textes bereits auf einer Geschossdecke. Die Decke darf keine alte Wand auswählen. Geprüft wurden 1440 × 900, 1280 × 720 und 1024 × 620 sowie die Vollansicht bei 1440 × 900. Bei weniger als 700 Punkten Fensterhöhe beginnt der Prüfbericht eingeklappt.
- `spoken_section_wall_changes_downstairs_and_undo_preserves_line` ändert am gezeigten EG-Bauteil die Putzdicke auf 20 mm und erhält den 250-mm-Ziegelkern. Die OG-Linie wurde nach der Zeigegeste fertig gezeichnet. Die gezielte Rücknahme stellt den vorherigen Aufbau und den EG-Grundriss wieder her. Obergeschoss, Auswahl und Zeichenanker bleiben unverändert.
- `spoken_model_uses_visible_object_without_click` führt die Sprachzuordnung durch die reale egui-Zeichenfläche und den CPU-Renderer. Bei einem leeren Bildpunkt gilt die alte Auswahl nicht als Treffer. Die Tests speisen Text und Wortzeiten ohne Mikrofon ein.
- Der Geräteversuch `--gpu-treffer --sprachzeiger` prüft den separaten Sprachbezug vor der manuellen Auswahl. Der erste Lauf auf der Radeon 780M über Vulkan ergab 33 von 33 Übereinstimmungen zwischen Sollwert, CPU-Treffer, GPU-Sprachbezug und Klick. Sichtbar waren unter anderem die Außenwand 122, die Tür 127 nach Ausblendung, Glas 125 und ein leerer Ausschnitt. Die Revision blieb gleich, die Geometrie wurde einmal hochgeladen. Die Messdaten entstehen unter `target/Sprachzeiger`. Bei einem Klick, Kamerabewegung, noch nicht fertigem Bild oder ausstehender GPU-Antwort gilt kein früherer Pixel als aktuelles Ziel. Bei schnellen Bewegungen kann ein Zeigebefehl deshalb eine Wiederholung erfordern.

### Gelände am übernommenen Entwurf

„Wie hoch liegt dieses Fenster über dem Gelände?“ und „Quanto è alta questa porta rispetto al terreno?“ verwenden die aktuelle Außenkante auf Höhe der Fensterunterkante oder Türschwelle. Die Antwort ist ein Bereich über die gesamte Breite. Maßgeblich ist die im Projekt abgelegte Bestandsoberfläche. Änderungen der Planungshöhe, Schwellendetails, Zugang und Barrierefreiheit erfordern eine eigene Prüfung.

Der Test `italian_intent_and_manual_model` vergleicht nach Übernahme der automatisch erzeugten Variante jede Eingangs- und Fensterkante mit der zuvor im Variantenvergleich ausgewerteten Höhenspanne. `spoken_ground_uses_outer_edge_and_preserves_floor` prüft unabhängig das Haus am Hof auf dem synthetischen H1-Gelände. Bei X von 8,65 bis 9,75 m und Y von 1,82 m liegt die Schwelle 23 bis 34 mm unter der geneigten Oberfläche. Geprüft sind auch ein Höhenversatz von 3,20 m, umgekehrte Wandrichtung, Innentür und eine reine Grundstückskontur. Ohne eindeutig geschlossene Außenkontur, vollständige Überdeckung oder unterscheidbare Höhendaten bleibt das Maß offen. Auch ein tatsächlich durchgehend bei Z = 0 vermessenes Gelände lässt sich im bisherigen Projektformat nicht sicher von einer flachen Katasterkontur unterscheiden.

Die Proben bilden kurze, eindeutige Zeigegesten nach. Natürliche Sprache und Mausbewegungen im Büro sowie schnelle Wechsel zwischen mehreren verdeckten Bauteilen sind noch praktisch zu prüfen.

### Start mit GPU und Prüfung auf dem Windows-Rechner

[KIONOV-Sprachprobe.cmd](../../KIONOV-Sprachprobe.cmd) öffnet das geteilte Hanghaus jetzt mit dem normalen Grafikpfad. Unter Windows startete das CAD-Fenster mit `--leitungsprobe --geteilt` und reagierte auf Systemanfragen. `KIONOV-Sprachprobe.cmd --cpu` erzwingt weiterhin den CPU-Pfad. Für die spätere Speicheränderung wurde das Programm erneut gebaut und im selbstschließenden Grafiktest geprüft. Das offen gebliebene CAD-Fenster behält bis zum Neustart seine bisherige Speicheraufteilung.

| Synthetisches Testmodell | Objekte | Übereinstimmungen | Vorbereitung der Auswahl |
| --- | ---: | ---: | ---: |
| Wohnhaus mit Anbau, dritter Lauf | 116 | 33 / 33 | 1,02 s |
| Büropark, `--gpu-treffer-xxl --sprachzeiger` | 107.904 | 26 / 26 | 37,83 s |

Beide Läufe verwendeten die Radeon 780M mit Vulkan. Die Modellrevision blieb unverändert. Im Büropark wurden die Geometriedaten zweimal hochgeladen. Die Zeiten stammen aus einem Debug-Build unter paralleler Last. Sie reichen bis zur Messbereitschaft der Auswahl und erlauben keine Aussage zur Bildrate oder zum ersten bedienbaren Bild. Der Büropark wurde vor der Änderung an der Speicheraufteilung gemessen. Der Test erzeugt gezielte Zeigerpositionen im CAD-Fenster und erfasst kein Audio.

Ein Debug-Test zum Aufmaß überschritt zunächst den Windows-Stack. Der Sprachdialog liegt deshalb separat auf dem Heap und die Aufmaßprobe vermeidet eine zusätzliche Kopie des Arbeitsplatzes. `aufmass::belege::tests::eigene_korrektur_und_ki_original_getrennt` lief danach mit normaler Stackgröße durch. In der gezielten Prüfung bestanden 109 Tests, 22 wurden übersprungen.

Die vollständige Offline-Prüfung mit `cargo test --workspace --locked --offline` und dem zusätzlichen Lauf mit `--release` ergab auf demselben Quellstand jeweils 1.039 bestandene Tests und 23 übersprungene Tests. Der Debug-Lauf verwendete die normale Stackgröße. Die früheren Live-Proben der Spracherkennung und des Astra-Kontos sind getrennt dokumentiert. Die neue Zeigefunktion im Schnitt und in 3D wurde noch nicht mit einer natürlichen Stimme am Mikrofon geprüft.

## Leuchte und Leitungen am Türsturz

15. Dezember 2026 · BIM-10 · Wohnhaus am Hang

### Selbst ausprobieren

1. [Sprachprobe öffnen](../../KIONOV-Sprachprobe.cmd). Die synthetische EG-Wand ist im geteilten Hanghaus bereits gebunden. Mikrofon und Versand bleiben beim Start ausgeschaltet.
2. Unter **Befehle** den Auftrag „Leitungen umlegen und Leuchte versetzen“ wählen und absenden. Im laufenden deutschen oder italienischen Wanddialog kann man ihn auch aussprechen. Die italienische Formulierung ist „Sposta la lampada e le linee elettriche“. Bei „KI-Agent direkt“ führt CAD diese Koordination ebenfalls lokal aus. Die eingeschaltete OpenAI-Spracherkennung überträgt den gesprochenen Satz wie bisher an die kostenpflichtige API.
3. Im OG weiterzeichnen. In der Auftragsliste stehen erst die Elektroleitungen an den Öffnungen und am Sturz, zuletzt die Leitung zur Leuchte. Nach jedem Schritt aktualisiert CAD den Konfliktbericht. Das System übernimmt jeden erfolgreichen Schritt einzeln. Falls ein späterer Schritt scheitert, bleiben frühere Schritte im Modell und können gezielt zurückgenommen werden.
4. Über „Umleitung 30 zurück“ oder „Annulla deviazione 30“ lassen sich Leuchte, zugehörige Trasse und Durchbruchsanfrage zusammen zurücknehmen. Mit „Letzten KI Schritt zurück“ lässt sich jeweils der zuletzt ausgeführte Agentenschritt zurücknehmen.

**Einzeln von Hand** zuerst „Leitung umlegen“ wählen, danach „Leitung 143 umlegen“ eingeben und schließlich **Leuchte #31 versetzen** wählen. „Sturzleitung umlegen“ ändert keine Leuchtenposition. Wer nur den Lichtpunkt mit seiner Zuleitung bearbeiten will, kann auch „Leuchte am Sturz versetzen“ sagen. Bei mehreren betroffenen Leuchten ist die Leitungsnummer erforderlich, etwa „Leitung 30 mit Leuchte versetzen“.

### Zwei verschiedene Modelle

| Prüffall | Ausführung | Ergebnis |
| --- | --- | --- |
| Lokale Sprachprobe mit zusätzlicher Strecke 143 auf 2,20 m | Erst 140, dann 143, dann 30 mit Leuchte 31 | Leuchte um 500 mm versetzt. Strecke 30 von 3,32 auf 3,27 m. Tür und Sturz frei. |
| Lokale Gegenprobe mit unveränderter Strecke 143 | Nur 140 und 30 mit Leuchte 31 | Leuchte von (2,800 / 1,625) auf (3,300 / 1,925) m versetzt. Verschiebung 583 mm. Strecke 143 bleibt als Sturzkonflikt offen. |
| Live-Probe mit GPT‑Transcribe und Astra ohne die zusätzliche Strecke 143 | Erst 140, dann 30 mit Leuchte 31 | Leuchte um 300 mm versetzt. Strecke 140 von 1,20 auf 5,84 m, Strecke 30 von 3,32 auf 3,67 m. Tür und Sturz frei. |

In allen drei Fällen bleibt an der vorhandenen Querung von Wand 9 eine **offene Durchbruchsanfrage** im Netz. Sie ist im Trassenvergleich prüfbar. Die Wand bleibt unverändert. „Frei“ bezieht sich ausschließlich auf die geprüften Öffnungen und Sturzbereiche der gebundenen Wand.

### Spracherkennung und Agenten

`offline_service_chain` verwendete lokal Whisper Turbo mit synthetischen Stimmen auf Deutsch und Italienisch. Die Testdatei findet die Modelle jetzt im selben Verzeichnis wie die Desktopanwendung. Der vorherige Rückfall auf Tiny im Cargo-Test missverstand den deutschen Satz. Mit Turbo wurde „Devia le linee e sposta la lampada“ in der ersten italienischen Probe falsch erkannt. CAD wies den Auftrag zurück. „Sposta la lampada e le linee elettriche“ funktionierte. Beide negierten Kontrollaufnahmen lösten keine Koordination aus. Die italienische Verneinung wurde nur teilweise korrekt transkribiert.

`live_transcribe_and_astra_parallel` nutzte die separate Speech-API und das aktuell in CAD eingestellte ChatGPT-Konto. Die Sprachaufnahmen, Mausbewegungen und das Gebäude waren synthetisch. Die erste Formulierung ergab bei der Transkription „teiltragende Innenwand“. Der Test brach vor dem Astra-Aufruf ab. Für diese Unsicherheit stellt CAD jetzt eine Rückfrage zur Tragabsicht. Ein neuer Versuch mit den getrennten Sätzen „Mach aus dieser Wand eine Innenwand mit 25 cm Ziegel. Sie soll tragend sein. Setze mittig eine 90 cm Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus.“ gelang. Die Zeitmarken der Begriffe Wand und Tür lagen bei 980 und 8.890 ms. Die OG-Frage „Wie lang ist diese Wand?“ wurde nach 1,09 s erkannt und mit 1.414 mm beantwortet.

Die parallelen Aufträge für Planung und Kontrolle ergaben für EG-Wand 208 einen Aufbau von 15 / 250 / 15 mm, die Planungsabsicht „tragend“, Tür 211 mit 900 × 2.100 mm und die Maßkette 1.550 / 900 / 1.550 mm. Die geometrische Überdeckung am Wandkopf betrug 4,00 von 4,00 m. Auf den gesprochenen Folgeauftrag „Leitungen umlegen und Leuchte versetzen“ führte der lokale Geometriekern die beiden Leitungsänderungen aus. Der Test nahm anschließend beide Änderungen und die Wandgruppe zurück. Die OG-Zeichnung und ihr Zeichenanker blieben erhalten. Der gesamte erfolgreiche Test dauerte 14,24 s. Der Kontostand wurde nicht ausgelesen.

### Grenzen und Nachweis

- Die Leuchte muss ein eindeutig verknüpftes, frei verschiebbares Plansymbol mit einer Zuleitung sein. Die Suche prüft Kandidaten im Raster von 100 mm bis einen Meter auf derselben Wandseite und im selben erkannten Raum. Kleinere Verschiebungen haben Vorrang. Bei gleichem Abstand bevorzugt die Suche freie Wege gegenüber einer Anfrage, dann kürzere Wege. Für andere Gewerke gibt es hier keine automatische Endpunktverschiebung.
- Die Suche kann eine rechtwinklige Querung einer bereits durchquerten anderen Wand als Anfrage festhalten. Der Prüfpunkt muss nahe der alten Leitungsachse liegen. Das Modell erhält keinen Ausschnitt. Bei geänderten Leitungen, Symbolen oder Anfragen kann CAD die Übernahme oder Rücknahme verweigern.
- `light_and_inquiry_round_trip` prüft den gespeicherten Stand nach Dekodierung einschließlich Verknüpfung der Anfrage mit der neuen Teilstrecke. `services_light_in_series_while_drawing` prüft den deutschen Mausklick im Agentendialog bei 1.280 × 720 sowie den italienischen Auftrag. `spoken_service_chain` nutzt den Eingang der Sprachereignisse und prüft die komplette Folge und die Rücknahme.
- Die Prüfung deckt die geometrische Koordination im Entwurf ab. Lichtverteilung, Montage, Leitungsbemessung, Tragfähigkeit, Sturzbemessung und die Freigabe der Wandquerung sind offen. Ein Test mit natürlicher Stimme im Büro steht noch aus.

### Regression und Einstieg

Für den Quellstand `f29511d` bestanden unter Windows in Debug und Release jeweils 1.044 Tests. 24 blieben in jedem Standardlauf ausgenommen. Die acht gezielten Regressionen zu Sprachauftrag, Tragabsicht, Türposition, manueller Ausführung, geänderten Anschlüssen und Rücknahme bestanden ebenfalls. Die oben beschriebenen Prüfungen mit lokaler und externer Spracherkennung liefen gesondert. Die Roadmap-Prüfung bestätigte alle 246 Pakete und ihre Abhängigkeiten.

Die Startdatei öffnete KIONOV.plan CAD NG 0.9.9 mit `--leitungsprobe --geteilt`. Nach dem ersten erfolgreichen Start war das Fenster später geschlossen. Die Ursache ist unbekannt. Beim erneuten Start nach Ende der Testläufe war das Fenster bei der Kontrolle nach 20 Sekunden geöffnet und reagierte auf Windows-Anfragen. Den eigentlichen Klick auf „Leuchte #31 versetzen“ prüfte der automatisierte egui-Test mit dem CAD-Dialog.

## Durchbruchsanfrage im Hanghaus

1. [Sprachprobe öffnen](../../KIONOV-Sprachprobe.cmd) und „Leitungen umlegen und Leuchte versetzen“ ausführen. Nach der dritten Umleitung bleibt eine offene Anfrage für Wand 9 im EG. Die Leuchte und die Zuleitung sind verschoben. Die Wand ist noch intakt.
2. Im Agentendialog **Durchbrüche · 1** wählen oder „Zeig mir den Durchbruch“ eingeben. Im laufenden Sprachdialog kann man die Frage direkt stellen. Die Ansicht lässt sich verschieben und vergrößern. Die türkisfarbene Linie ist die Leitung. Die gestrichelte Kontur markiert die Anfrage einschließlich Reserve. Der Schnitt steht senkrecht zur Wand. Die gespeicherte Schnittlinie bleibt an ihrem Platz.
3. Im OG weiterzeichnen. Für eine Frage zu einer bestimmten Wand in einem der beiden Ausschnitte während „diese Wand“ auf sie zeigen. CAD ordnet die Frage der Mausposition zur Sprechzeit zu. Beim Tippen bezieht sich „diese Wand“ auf die im Agentendialog gebundene Wand.
4. Zum Schließen das Kreuz oder „Durchbruch ausblenden“ verwenden. „Umleitung 30 zurück“ nimmt die Verschiebung der Leuchte, ihre Zuleitung und die zugehörige Anfrage zurück. Die Ansicht schließt, wenn die angezeigte Anfrage aus dem Modell verschwindet.

| Deutsch | Italiano | Ergebnis der synthetischen Leitungsprobe |
| --- | --- | --- |
| Zeig mir den Durchbruch. | Mostrami il foro. | Grundriss und Schnitt an W-09 im EG |
| Wo liegt der Durchbruch? | Dove si trova il foro? | Mitte 1.580 mm ab Wandanfang, 2.280 mm über Fertigfußboden |
| Wie groß ist der Durchbruch? | Quanto è grande il foro? | 260 × 240 mm einschließlich Reserve, Unterkante +2.160 mm, Oberkante +2.400 mm |
| Ist der Durchbruch freigegeben? | Il foro è approvato? | Anfrage offen, keine Freigabe und kein Ausschnitt |
| Welche Durchbrüche hat diese Wand? | Quali fori sono previsti in questa parete? | Anzahl der Anfragen zur gezeigten Wand, bei einer prüfbaren Anfrage auch ihre Größe |

Die Abfrage der Modelldaten erfolgt lokal. Bei eingeschalteter API-Spracherkennung geht der Audioblock wie bisher an OpenAI. Die Antwort beruht auf dem gespeicherten Leitungsabschnitt und der Wandkennung. Bei mehreren Anfragen kann man mit „Nächster Durchbruch“ oder „Vorheriger Durchbruch“ blättern. „Prossimo foro“ und „Foro precedente“ erfüllen dieselbe Funktion. Die Ansicht ist für waagrechte, rechtwinklige Wandquerungen ausgelegt. Bei nicht prüfbaren Bezügen, einer überlagernden Öffnung oder zu wenig Platz für die Reserve zeigt CAD einen Prüfhinweis. Die Ansicht dient der Koordination. Sie trifft keine Aussage zu Tragfähigkeit, zulässigen Abständen oder Abschottung.


### Prüfungen der Modellansicht

`spoken_service_chain` führt den Koordinationsauftrag in beiden Sprachen aus und stellt anschließend die Fragen aus der Tabelle über simulierte Sprachereignisse. Bei 1.440 × 900, 1.280 × 720 und 1.024 × 620 trifft der Mauszeiger sowohl im Grundriss als auch im Schnitt die EG-Wand 9. Vor der Auswertung der Frage bewegt sich die Maus aus der Ansicht. Die Antwort bezieht sich weiterhin auf die gezeigte Wand, während die Auftragsbindung an Wand 208 bestehen bleibt. Der Test vergleicht den Modellstand, die Schnittachse, die Auswahl, die Revision und den Zeichenanker im OG vor und nach den Abfragen. Nach drei Rücknahmen prüft er das Schließen der Ansicht.

`durchbruch_bleibt_anfrage_mit_objektbezug` prüft zusätzlich eine gespeicherte Anfrage nach erneutem Einlesen, das Einsetzen eines Fensters am selben Ort, eine verkürzte Wand mit zu wenig Platz für die Reserve und das Entfernen der Anfrage. Die ursprüngliche Anfrage liefert in allen drei Änderungsfällen keine gültige Darstellung mehr.


### Gesprochene Varianten unter Windows

`offline_service_chain` verwendete für die beiden Koordinationsaufträge und deren Verneinungen eSpeak NG und Whisper Turbo. Beide positiven Aufträge wurden im Test ausgeführt. Keine der Verneinungen löste eine Umleitung aus. Bei der italienischen Verneinung war der zweite Satzteil falsch transkribiert. Die nachfolgenden Fragen im Rust-Test verwenden simulierte Ereignisse.

Zusätzlich wurden zehn synthetische Sätze bei 155 Wörtern pro Minute direkt über den lokalen Whisper-Adapter aus `src/sprache.rs` geprüft. Es gab je einen Versuch mit derselben synthetischen Stimme pro Sprache.

- „Zeig mir den Durchbruch“, „Wo ist der Durchbruch?“, „Wo sitzt der Durchbruch?“ und „Gibt es für diese Wand eine Durchbruchsanfrage?“ wurden richtig erkannt. Die letzte Frage erhielt eine Zeitmarke bei 1.300 ms.
- „Mostrami il foro“, „Dove si trova il foro?“, „Quali fori sono previsti in questa parete?“ und „Ci sono fori in questa parete?“ wurden richtig erkannt. Die beiden Zeigefragen erhielten jeweils eine Zeitmarke.
- „Wo liegt der Durchbruch?“ und „Welche Durchbrüche hat diese Wand?“ wurden falsch transkribiert. Beim Tippen sind beide Formulierungen verwendbar. Für das lokale Diktat eignen sich in dieser Probe die oben genannten Alternativen.
- Bei parallelen Builds und Regressionstests dauerten die zehn einzelnen Transkriptionen zwischen 16,1 und 47,7 Sekunden. Das ist für ein flüssiges Gespräch zu langsam. Gemessen wurde die Zeit nach Übergabe des Audioblocks, einschließlich des ersten Modellladens bei jeder Sitzung. Die Probe beinhaltet weder Bürogeräusche noch eine natürliche Stimme oder eine neue kostenpflichtige API-Abfrage.


### Regression und Start

Mit Quellstand `9925eff` bestanden unter Windows in Debug und Release je 1.044 Tests. Je 24 Tests waren im Standardlauf ausgenommen, darunter der separat ausgeführte lokale Sprachtest. Die Roadmap-Prüfung bestätigte 246 Pakete und ihre Abhängigkeiten. Die Startdatei öffnete das Fenster KIONOV.plan CAD NG 0.9.9 mit `--leitungsprobe --geteilt`. Windows meldete das Fenster als ansprechbar. Die Prüfung der neuen Ausschnitte und der Zeigerzuordnung erfolgte automatisiert über die CAD-Oberfläche mit egui. Eine Sichtprüfung am physischen Bildschirm und ein Gespräch über das Büromikrofon stehen aus.

## Wandverbindung und Türmitte

### Am Wohnhaus am Hang ausprobieren

1. [Sprachprobe öffnen](../../KIONOV-Sprachprobe.cmd). Die synthetische EG-Wand 208 mit einer mittigen Tür liegt zwischen (1 / 1,5) und (5 / 1,5) m. Ihre Achse endet 60 cm vor der Querwand 9 bei X = 5,60 m.
2. Im Grundriss die Innenwand 208 auswählen. Beim Sprechen auf die Querwand 9 zeigen. Für den OpenAI-Sprachweg im Agentendialog **Audio an OpenAI · API** und **Zuhören · API kostenpflichtig** wählen. Das Modell und die Mausspur bleiben für die Zuordnung in CAD.
3. „Verbinde die ausgewählte Wand mit dieser Wand und setze die Tür wieder mittig.“ Auf Italienisch „Collega la parete selezionata a questa parete e centra la porta.“ Die zweite Aktion bezieht sich auf die erste Wand. Sie muss genau eine frei bearbeitbare Tür haben. Es gibt keine automatische Bestätigungsschleife.
4. Zum getrennten Ausführen zuerst „Diese Wand mit der hier verbinden“ sagen und nacheinander auf beide Wände zeigen. Die Tür behält zunächst ihre Lage. Dann „Setze die Tür wieder mittig“ sagen oder eingeben. Der zweite Befehl bearbeitet die vorhandene Öffnung an der gebundenen Wand und führt die geometrische Anschlussprüfung aus.
5. Mit „Letzten KI Schritt zurück“ zuerst die Türverschiebung und dann die Wandverlängerung zurücknehmen. Jeder Schritt kann einzeln scheitern, etwa bei einer Kollisionsprüfung der neuen Türlage. Eine bereits gelungene Wandverbindung bleibt in diesem Fall bestehen.

| Zustand | Achslänge EG | Mitte der Tür ab Wandanfang | Öffnungsbreite |
| --- | ---: | ---: | ---: |
| Vor dem Auftrag | 4.000 mm | 2.000 mm | 900 mm |
| Nach dem Verbinden | 4.600 mm | 2.000 mm | 900 mm |
| Nach dem Zentrieren | 4.600 mm | 2.300 mm | 900 mm |

### Bezug zur Sprechzeit

Windows liefert Audioblöcke von 100 ms. Der Dialog berechnet die Zeit ab Gerätestart anhand der erfassten Samples einschließlich des Vorlaufs. Er gleicht eine langsame Abweichung zur Systemuhr aus. Bei einem unvollständigen Block oder möglichem Überlauf des Puffers verwirft CAD den angeschnittenen Satz, verwirft den Zusammenhang zu einer früher gezeigten Wand und öffnet die Aufnahme während des aktiven Dialogs erneut. Vor der Sprachausgabe gibt CAD das Mikrofon frei.

`speech_clock_uses_capture_time_across_backlog_and_pause` prüft einen simulierten Rückstau von 400 ms mit zwei Sätzen. `speech_clock_rejects_missing_or_incomplete_blocks` prüft den Abbruch bei fehlenden Daten. `spoken_join_uses_selected_and_hovered_wall_at_their_own_word_times` prüft die Auswahl in beiden Satzrichtungen. `spoken_join_cannot_fall_back_to_the_wrong_wall` verlangt bei einer ausdrücklich benannten Auswahl die gespeicherte Auswahl und beim Gegenstück einen Maustreffer. Fehlende, gleichzeitige oder vertauschte Zeitmarken führen zu keiner Änderung.

`spoken_join_centers_existing_door_while_drawing_upstairs` spielt beide Sprachen über den Eingang für Sprachereignisse ein. Der Test wechselt nach dem Zeigen ins OG und zeichnet dort eine Linie. Er prüft die EG-Wand, die Kennung und Breite der vorhandenen Tür, den 250-mm-Kern, die Neuberechnung des Berichts und beide Rücknahmen. Der OG-Grundriss, die Auswahl und der Zeichenanker werden mit dem Stand vor der Ausführung verglichen.


### OpenAI-Sprachtest und Gegenprobe

Die drei ausdrücklich aktivierten API-Tests liefen mit synthetischer Stimme und simulierten Mauspositionen. Die Audiodaten gingen an GPT-Transcribe. Die [Hinweise für die Transkription](https://developers.openai.com/api/docs/guides/speech-to-text#add-transcription-context) enthalten fest hinterlegte CAD-Begriffe. Es werden keine Wandnummern oder Pläne aus dem Modell hinzugefügt. Die Bearbeitung selbst lief lokal über dieselben CAD-Operationen wie im Dialog. Diese Tests verbrauchten API-Kontingent. Sie enthalten keinen weiteren Modellaufruf.

In den Vorversuchen hörte GPT-Transcribe anstelle von „Verbinde“ unter anderem „Erinnere“, „Erneuere“ und „Ergänze“. Diese Texte lösten keine Verbindung aus. Mit einem einseitigen Hinweis auf „Verbinde“ erkannte der Dienst auch das Gegenbeispiel „verhindern“ fälschlich als „verbinden“. Der Test zeigte eine falsche Verbindung im synthetischen Testmodell. Das Vokabular nennt jetzt beide Verben. Zusätzlich prüft CAD jeden erkannten deutschen Verbindungsauftrag im API-Modus mit einem unabhängigen lokalen Sprachdurchlauf. Das lokale Modell bekommt das Verb aus dem API-Ergebnis nicht vorgegeben. Stimmen die Verbindungswörter nach Normalisierung nicht überein, bleibt das Modell unverändert. Beim Folgesatz „setze die Tür …“ toleriert der Vergleich einen abweichenden ersten Buchstaben, wenn der übrige Wortlaut identisch ist. Das Programm ersetzt keine Wörter im Transkript.

| Test im letzten Lauf | Beobachtung |
| --- | --- |
| `live_api_spoken_join` | „Diese Wand mit dieser Wand verbinden“ nach 4,80 s mit Wortzeiten 460 und 1.430 ms. „Nicht verbinden“ blieb ohne Änderung. Bei „verhindern“ griff die akustische Gegenprobe. |
| `live_api_spoken_selection_and_pointer` | Auswahl und Zeiger auf Deutsch und Italienisch sowie die verkürzte Referenz „der hier“ und „questa qui“ funktionierten. Die vier Durchläufe dauerten 4,88 / 3,24 / 1,52 / 0,78 s. |
| `live_api_hanghaus_join_and_center` | Kombinierter Auftrag mit den drei Wortzeiten 1.670 / 2.580 / 3.830 ms auf Deutsch und 950 / 2.600 / 3.740 ms auf Italienisch. Nach 5,08 bzw. 1,42 s lagen Text und Zeitmarken vor. Beide Modellprüfungen einschließlich der Rücknahmen bestanden. |
| `local_veto_on_false_join` | Offline mit absichtlich falsch vorgegebenem Text. „Verhindern“, „nicht verbinden“ und „Erneuere“ lieferten keine Zeitmarken für eine Verbindung. Der positive Satz lieferte zwei. |

Die Zeiten beginnen bei der Übergabe des fertigen Audioblocks. Die Sprechpause und die Bearbeitung im Modell kommen dazu. Für deutsche Verbindungen ist die lokale Gegenprobe mit Whisper Small auf diesem Rechner spürbar. Bei fehlendem Small-Modell wird das konfigurierte lokale Modell verwendet. Italienische Aufträge haben diese zusätzliche akustische Gegenprobe bisher nicht. Die Tests belegen keine allgemeine Erkennungsquote und keine fehlerfreie Bedienung mit einer natürlichen Stimme. Es wurde kein Mikrofon geöffnet.


### Regression und Desktopstart

Quellstand `8663095` bestand unter Windows in Debug und Release jeweils 1.051 Tests. In jedem Standardlauf blieben 27 Prüfungen ausgenommen. Die vier Sprachtests aus der Tabelle liefen zusätzlich und bestanden im letzten Durchgang. Die Roadmap-Prüfung bestätigte alle 246 Pakete und die Abhängigkeiten. Die Startdatei öffnete KIONOV.plan CAD NG 0.9.9 mit `--leitungsprobe --geteilt`. Das neue Fenster reagierte auf Windows-Anfragen. Eine zuvor laufende Instanz blieb unberührt. Die Eingaben wurden in automatisierten Tests geprüft, die Live-Transkription mit synthetischen Aufnahmen. Das Büromikrofon und ein Gespräch bei Hintergrundgeräuschen sind weiterhin offen.

## Laufzeit und Wechsel des Mausziels

**Einstieg** über [KIONOV-Sprachprobe.cmd](../../KIONOV-Sprachprobe.cmd) im geteilten Hanghaus. Im Dialog „Audio an OpenAI · API“ wählen und „Zuhören · API kostenpflichtig“ einmal einschalten. Das Mikrofon bleibt bis zum Stopp aktiv und pausiert beim Vorlesen. Nach jedem abgeschlossenen Satz erscheinen im selben Bereich der aktuelle Schritt und anschließend die gesamte Erkennungszeit. Mit dem Mauszeiger über der Zeit erscheinen die Einzelwerte. Die Uhr läuft ab Beginn der Erkennung im Hintergrund. Aufnahme, Sprechpause, Warteschlange und anschließende Modelloperationen sind darin nicht enthalten.

[GPT Transcribe](https://developers.openai.com/api/docs/guides/speech-to-text) erhält pro Satz die Aufnahme und ein festes Vokabular. Mausspur und Auswahl werden in CAD zugeordnet. Der API-Modus erfordert einen eigenen Schlüssel und ein [verfügbares API-Guthaben oder eine aktive API-Abrechnung](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform). Der KI-Dialog und die lokale Erkennung sind separat wählbar.

Die lokale Zeitzuordnung arbeitet jetzt mit mindestens acht Sekunden, die unabhängige deutsche Gegenprobe mit mindestens zwölf Sekunden. Längere Aufnahmen behalten die gesamte Sprachspur. Die Verarbeitung reserviert eine zusätzliche Sekunde und rundet auf volle zwei Sekunden auf. Eine Engine, die das gekürzte Fenster beim Kodieren ablehnt, erhält lokal das volle Fenster. Das löst keinen erneuten Versand aus. Beim deutschen API-Diktat kann das lokal vorhandene Small-Modell während der ersten Aufnahme laden.

### Prüfung der Zuordnung

Im Vorversuch mit 14 synthetischen deutschen und italienischen Sätzen änderte das kürzere Fenster einzelne Wortzeiten um bis zu 30 ms. Das ist eine Beobachtung in diesem Satzbestand und keine allgemeine Genauigkeitsgrenze. Bei Verbindungen prüft CAD auch Treffer, deren zeitlicher Abstand zum Wort höchstens 60 ms größer ist als der des nächsten Treffers. Ein zweites mögliches Bauteil oder Geschoss stoppt die Verbindung. Bei „ausgewählte Wand“ konkurrieren nur die Auswahlzustände. Beim zweiten Verweis auf „diese Wand“ zählt bei diesem Auftrag nur der Zeiger.

- `pointer_join_rejects_competing_targets_but_respects_explicit_selection` prüft vier Wechsel vor und nach den beiden Wortzeiten, unveränderte Geometrie, die ausdrückliche Auswahl und die Rücknahme.
- `speech_phase_follows_decoder_even_if_another_recording_is_lost` prüft die Zeitmessung über mehrere Schritte, einen Aufnahmefehler während der Verarbeitung, den nächsten Satz und Stopp.
- Im separaten Offline-Versuch mit eSpeak NG und der lokalen Gegenprobe wurden fünf deutsche Verbindungsaufträge bei 135 und 155 Wörtern pro Minute jeweils akzeptiert. Bei 180 Wörtern pro Minute wurden nur zwei von fünf akzeptiert. Die vier abweichenden Sätze mit „verhindern“, „nicht“ oder „Erneuere“ wurden bei allen drei Geschwindigkeiten abgelehnt. Die Probe bekam dabei absichtlich den falschen positiven Wortlaut vorgegeben. Ein Test mit natürlicher Stimme und Raumgeräuschen steht aus.

### Messungen am synthetischen Hanghaus

Vor dem Vorladen, bereits mit kürzeren Fenstern, liefen die drei API-Prüfungen und der Offline-Test aus der vorigen Tabelle erfolgreich. Der erste deutsche Auftrag für zwei Wände benötigte 3,99 s. Der verkürzte Folgeauftrag „Diese Wand mit der hier verbinden“ benötigte bei geladenem Modell 1,94 s. Die beiden Gegenbeispiele blieben ohne Modelländerung. Beim kombinierten Auftrag mit Tür ergaben sich 4,43 s auf Deutsch und 1,41 s auf Italienisch. Die deutsche Messung bestand aus 827 ms für OpenAI, 3.484 ms für die lokale Gegenprobe einschließlich des Ladens und 117 ms für die Zeitzuordnung. Die Tests verwenden generierte Aufnahmen, die Mausbewegungen und die Weiterarbeit im OG werden im CAD-Test simuliert.

Für den folgenden Durchlauf wartet `live_api_hanghaus_join_and_center` vor der Übergabe des Audioblocks exakt die aus dem WAV-Kopf berechnete Abspieldauer ab. So kann das Laden wie bei einer Mikrofonaufnahme parallel zum Sprechen stattfinden. Der Test lässt das Audio stumm. Die Zeiten sind Einzelwerte unter paralleler Rechnerlast.

| Sprache | Simulierte Aufnahme | OpenAI | Gegenprobe | Zeitzuordnung | Summe ab Übergabe |
| --- | ---: | ---: | ---: | ---: | ---: |
| Deutsch | 4,99 s | 902 ms | 2.006 ms | 137 ms | 3.045 ms |
| Italienisch | 4,29 s | 1.427 ms | entfällt | 671 ms | 2.098 ms |

In beiden Fällen erreichte die EG-Wand 4,60 m Länge. Die vorhandene 90-cm-Tür wanderte mit derselben Kennung auf 2,30 m. Wandkern und laufende Zeichnung im OG blieben erhalten. Zwei getrennte Rücknahmen stellten den Ausgangszustand wieder her. Die Wortzeiten blieben gegenüber dem Versuch direkt vor dem Vorladen gleich. `local_veto_on_false_join` prüft zusätzlich, dass nur bei übereinstimmendem Auftrag ein Wechsel zur Zeitzuordnung gemeldet wird.

### Regression und Einstieg für die Zeitmessung

Unter Windows bestanden auf Quellstand `58a5824` jeweils 1.053 Tests im Debug- und Release-Lauf. 27 Tests blieben pro Standardlauf ausgenommen. Der kombinierte Live-Test in beiden Sprachen und die unabhängige lokale Gegenprobe liefen nach dem Einbau des Vorladens zusätzlich und bestanden. Die übrigen beiden Live-Tests zur Wandverbindung liefen vor dem Vorladen. Die Roadmap-Prüfung bestätigte 246 Pakete. Über `KIONOV-Sprachprobe.cmd` startete CAD NG 0.9.9 mit `--leitungsprobe --geteilt`. Windows meldete das neue Fenster als ansprechbar. Die Prüfung der Anzeige bei echtem Mikrofoneingang und die sprachliche Abnahme im Büro sind offen.

## Zwischenfragen und gezielte Rücknahme

Im [Hanghaus](../../KIONOV-Sprachprobe.cmd) lässt sich eine Wand mit „Diese Wand“ oder „Die ausgewählte Wand“ ansprechen. Beim zweiten Satz zählt die Auswahl zur Zeit des Wortes „Wand“, auch wenn der Zeiger auf einem anderen Bauteil liegt. Bei einer ausdrücklichen Auswahl ohne ausgewählte Wand fragt CAD nach. Auf Italienisch funktionieren „Questa parete“ und „La parete selezionata“.

Während ein Agent arbeitet, zeigt „Wartet #208 · 2“ den ersten auflösbaren Zielbezug und die Zahl wartender Sprachabschnitte. Der Wortlaut erscheint beim Überfahren. Die Sätze bleiben in Eingangsreihenfolge. Eine von CAD lokal beantwortbare Maßfrage wie „Wie breit ist diese Tür?“ darf vorgezogen werden. Die Antwort bezieht sich auf den aktuell überprüfbaren Modellstand, noch ausstehende Änderungen sind darin nicht enthalten. Die Sprachausgabe wartet auf das Ende der laufenden Erkennung und die Freigabe durch den Aufnahmeprozess.

Geht eine Zeigezeit in der API-Zuordnung verloren oder hat sich das gezeigte Bauteil geändert, zeigt CAD „Erneut zeigen“. Ein anschließendes „Putz 20 mm“ darf die alte Wand nicht ändern. Nach erneutem Zeigen und „Diese Wand“ kann der Auftrag wiederholt werden. Der abgelehnte Satz wird nicht automatisch nachgeholt.

Mit „Mach den letzten KI-Schritt an dieser Wand rückgängig“ oder „Annulla l’ultima modifica IA a questa parete“ nimmt CAD die jüngste gespeicherte Wandbearbeitung an der gezeigten Wand zurück. Die Funktion verwendet dieselbe Rücknahme wie die Auswahl unter „Andere Wände“. Die Arbeit an einer anderen Wand bleibt aktiv. Bei konkurrierenden Treffern, geänderter Wandgruppe oder fehlender Wortzeit bleibt das Modell unverändert. Separate Leitungs-, Decken- und Verbindungsaktionen haben weiterhin ihre eigenen Rücknahmen.

### Prüfung der Reihenfolge

- `speech_queue_answers_during_parallel_work_then_changes_only_the_pointed_wall` steuert zwei Modellantworten in vertauschter Reihenfolge. Während der Wartezeit erkennt der Test die sichtbare Zielnummer bei 1280 × 720 auf Deutsch und 1440 × 900 auf Italienisch. Die 900-mm-Türbreite liegt vor der zweiten Antwort in der Sprachausgabe. Erst danach erreicht der Putzauftrag die EG-Wand. Rücknahme, OG-Zeichnung und Zeichenanker werden geprüft.
- `speech_queue_lost_target_never_redirects_followups` prüft einen veralteten Zeigetreffer und einen Audiofehler, je zwei abgelehnte Folgesätze und das Wiederaufnehmen mit einer neuen Zeigegeste.
- `speech_queue_selected_wall_and_pointed_undo_across_floors` prüft Auswahl gegen abweichenden Maustreffer, verneinte und unvollständige Rücknahme, gezielte Rücknahme im EG und Fortbestand des OG-Dialogs. `speech_queue_selection_needs_a_timestamp_without_a_join` prüft die Anforderung der Wortzeiten. Diese Tests verwenden synthetische Eingabeereignisse.

### Live-Test am 15. Dezember 2026

`live_transcribe_and_astra_parallel` lief mit drei synthetischen Aufnahmen über GPT Transcribe und dem in CAD gespeicherten Astra-Konto. Die zwei parallelen Antworten für Planung und Kontrolle stimmten bei der Aktion überein. Das Protokoll meldete insgesamt 4.360 Tokens. Die drei Erkennungszeiten ab Audioübergabe betrugen 1.990 ms, 747 ms und 832 ms. Die Laufzeit dieses einzelnen Tests betrug 11,45 s.

Die OG-Frage zu Wand 209 ergab 1.414 mm Achslänge, während der EG-Auftrag an Wand 208 lief. Wand 208 erhielt 250 mm Ziegelkern und beidseitig 15 mm Putz, Tragabsicht auf Rohdecke und eine 900 × 2.100 mm große Tür mit je 1.550 mm bis zum Wandende. Die 4 m lange Wand schloss geometrisch bündig an die 220-mm-Decke an. Das Protokoll nennt den Sturzbereich mit 1.200 × 250 × 200 mm und je 150 mm Auflager als unbemessenen Entwurf. Eine statische Prüfung ist offen.

Die nachfolgenden Fachaktionen legten die Leitungen 140 und 30 um und verschoben Leuchte 31 um 300 mm. Im geprüften Öffnungs- und Sturzbereich blieben keine Leitungskollisionen. Für W-09 blieb eine Durchbruchsanfrage ohne Ausschnitt offen. Die drei Rücknahmen stellten den ursprünglichen EG-Stand wieder her und ließen die OG-Zeichnung samt Zeichenanker bestehen. Zeigespur und Zeicheneingabe waren simuliert. Die Sprachantwort wurde als Audio erzeugt. Das Büromikrofon und die Wiedergabe über die Lautsprecher wurden nicht geprüft.

### Auswahl und Rücknahme mit GPT Transcribe

`live_api_selected_wall_and_pointed_undo` verwendet vier synthetische Sätze und das lokale Hanghaus. Während der Auswahl von Wand 208 liegt der Zeiger auf Wand 9. CAD bindet in beiden Sprachen Wand 208. Ein lokaler Testschritt setzt den Putz von 15 auf 20 mm. Für die Rücknahme zeigt der Zeiger auf die bearbeitete Wand. Im ersten Durchlauf ließ die italienische Transkription „IA“ weg, die engere Befehlsform wurde daraufhin abgelehnt. Nach Ergänzung der ausgeschriebenen Rücknahmeformen stellte CAD in beiden Sprachen 15 mm wieder her.

| Transkription im erfolgreichen Lauf | Zeitpunkt des Wandworts | Erkennungszeit |
| --- | ---: | ---: |
| Die ausgewählte Wand. | 1.130 ms | 1.104 ms |
| Mach den letzten KI-Schritt an dieser Wand rückgängig. | 2.260 ms | 679 ms |
| La parete selezionata. | 400 ms | 1.399 ms |
| Annulla l'ultima modifica a questa parete. | 2.560 ms | 618 ms |

Auch „Mach die letzte Änderung an dieser Wand rückgängig“ bezeichnet in der Sprachbegleitung den letzten gespeicherten Wandauftrag. Eine zwischenzeitlich geänderte Wandgruppe sperrt die Rücknahme. Bei aufeinanderfolgenden Aufnahmefehlern hält CAD die Zeiglücken je Abschnitt auseinander. Der Test `speech_queue_keeps_separate_audio_gaps_in_one_frame` übergibt drei Putzmaße in einem Durchgang. Nur der Satz mit 18 mm nach erfolgreicher Neuzuordnung und vor der nächsten Lücke wird ausgeführt. `speech_queue_keeps_answer_on_target_change_until_stop` prüft mit einem stummen Kindprozess, dass der Zielwechsel eine laufende automatische Antwort bestehen lässt und Stopp die Ausgabe beendet.

### Regression und Windows-Start der Sprachwarteschlange

Auf Quellstand `f39e5af` bestanden unter Windows in Debug und Release jeweils 1.059 Tests. Pro Lauf blieben 28 Prüfungen ausgenommen. Darunter wird der neue kostenpflichtige API-Test nur auf ausdrücklichen Aufruf ausgeführt. Er bestand separat mit synthetischen Aufnahmen. Der kombinierte Astra-Test lief beim ersten Teil dieser Änderung auf dem Stand von `9dc0c44`. Die Roadmap-Prüfung bestätigte 246 Pakete. Die aktuelle Debug-Anwendung startete über `KIONOV-Sprachprobe.cmd` mit `--leitungsprobe --geteilt`. Windows meldete das neue Fenster auch nach mehreren Minuten als ansprechbar. Die Anzeige der Warteschlange wurde im automatisierten Oberflächentest geprüft. Das freie Gespräch mit natürlicher Stimme und die Wiedergabe im Büro stehen noch aus.

### Fenster im Hanghaus anheben

`KIONOV-Sprachprobe.cmd` öffnet das Hanghaus mit Garage, Grundriss und Schnitt. Im EG auf das obere Fenster der linken Hauswand zeigen. „Hebe dieses Fenster auf mindestens 90 Zentimeter über dem Gelände an.“ Italienisch mit aktivierter Sprachwahl „Alza questa finestra ad almeno novanta centimetri sopra il terreno.“ Bei fixiertem Fenster genügt auch die Texteingabe „Geländeabstand 90 cm“. Für das API-Diktat in der Sprachleiste „Audio an OpenAI · API“ wählen und „Zuhören · API kostenpflichtig“ drücken. „Höre zu · Stopp“ beendet die Aufnahme. Im Modus „CAD · lokal“ wertet CAD die Änderungen selbst aus. Die Transkription per API ist getrennt davon wählbar.

Der Test `terrain_window_spoken_during_upper_floor_work` zeigt während des Sprachbefehls auf Fenster 18 und zeichnet vor der Auswertung eine Linie im OG. Bei 900 mm Mindestabstand zum Bestandsgelände erhöht CAD die Brüstung von 900 auf 949 mm. Über die gesamte Außenkante bleiben 900,3 bis 1.093,8 mm frei. Die Fensterhöhe bleibt 1.500 mm. Ein zweiter identischer Befehl erzeugt keine Revision. 2.500 mm sind bei dieser Wandhöhe unmöglich. Die Rücknahme stellt das EG wieder her und lässt die OG-Arbeit stehen. Die Zeigerpositionen im Test sind simuliert.

Bei getrennten Gebäuden prüft CAD die Hülle der gezeigten Öffnung. Ein geschlossener Innenkern liefert keine Fassade. Eine Bodenplatte erfordert weiterhin eine eindeutige Hülle. Typgebundene Fenster werden bei einer nötigen Maßänderung an die Typbearbeitung verwiesen. Die Messung betrifft das Bestandsgelände der Modellversion zum Zeitpunkt der Aktion. Sie wird bei späteren Erdarbeiten nicht automatisch nachgeführt.

### GPT-Live 1.1 unter Windows

`KIONOV-Sprachprobe.cmd` öffnet das Hanghaus mit der lokal gebundenen Wand 208. Ohne ausdrückliche Auswahl bleibt das Mikrofon aus. Bei vorhandenem `OPENAI_API_KEY` lässt sich „Audio an OpenAI · API“ einschalten. Deutsch ist voreingestellt. Für Italienisch vor dem Start „Italiano“ wählen.

| Start | Was an OpenAI geht | Antwort |
| --- | --- | --- |
| „Zuhören“ bei ausgeschalteter API | Keine Audiodaten | Lokale Erkennung und optionale lokale Stimme |
| „Zuhören · API kostenpflichtig“ | GPT Transcribe erhält die abgeschlossenen Sätze einzeln | Text und optionale lokale Stimme |
| „GPT-Live 1.1 · kostenpflichtig“ | Durchgehender Mikrofonton einschließlich Pausen über eine WebSocket-Sitzung | Direkte Sprachausgabe und getrennte Untertitel während der Aufnahme |

GPT-Live und die Auswahl „CAD · lokal“ oder „KI-Agent · direkt“ sind unabhängig. Der [Sprachdienst](https://developers.openai.com/api/docs/models/gpt-live-1.1) wird über das API-Projekt [nach Zeit abgerechnet](https://developers.openai.com/api/docs/pricing#live-session-duration). Auch während der Pausen bleibt diese Verbindung aktiv. Ein Headset reduziert die Rückkopplung der Modellausgabe ins Mikrofon. Der rote Stoppknopf beendet Aufnahme und Wiedergabe. Bei Verbindungsfehlern gibt es keinen automatischen Neustart.

Die Verbindung nutzt [Client-Delegation](https://developers.openai.com/api/docs/guides/live-delegation), PCM16 mit 16 kHz und die Stimme Marin. Die Anwendung fordert keine Speicherung der Sitzung an. Der Client übergibt nur den Text der Nutzerspur bei einem Delegationsereignis. Eine reine Gesprächsantwort führt keinen CAD-Befehl aus. Für Zeigewörter und Wandverbindungen gelten dieselben lokalen Zeit- und Plausibilitätsprüfungen wie bei GPT Transcribe. Eine fehlende Zuordnung kann deshalb auch bei klar verständlichem Ton eine Wiederholung erfordern.

Standardmäßig erhält GPT-Live nur eine knappe Rückmeldung zur Übergabe. Für gesprochene Ergebnisse vor dem Start „CAD-Befunde an GPT-Live“ wählen. CAD zeigt Prüfung und Rücknahme weiterhin im Fenster. Die Live-Verbindung überträgt weder die Modelldatei noch die Zeigerspur oder den vollständigen Prüfbericht. Bei getrennt aktiviertem KI-Dialog gelten dessen eigene Übertragungsregeln.

### Live-Prüfung mit synthetischer Stimme am Hanghaus

Am 15. Dezember 2026 bestätigte die API `gpt-live-1.1`, die Client-Delegation und das PCM-Format mit 16 kHz. Der erste Verbindungstest lieferte eine Sprachantwort und eine Delegation. Beim ersten Durchlauf bis zur Wandprüfung konnte CAD die Delegation dem Audiopuffer nicht eindeutig zuordnen und führte nichts aus. Für den nächsten Durchlauf wurde die zeitliche Zuordnung protokolliert. Der Puffer erlaubt jetzt bis zu zehn Sekunden Verzögerung nach dem letzten Fragment. Konkurrierende Aufträge und fehlende Audiodaten werden verworfen. Ein selbstständiger erneuter Versand findet nicht statt.

Im erfolgreichen Lauf von `gpt_live_spoken_hanghaus` übergab das Sprachmodell „Bitte prüfe den Wandanschluss.“ genau einmal an CAD. Die letzten Sprachfragmente endeten bei 2.600 ms. Der Audiopuffer reichte bei der Zuordnung bis 4.300 ms. Der Test erhielt 224.000 Byte PCM einschließlich Sprachsignal und den Antworttext „Alles klar, ich schau nach.“. Das Abschlussereignis meldete sechs Sekunden. CAD prüfte Wand 208, meldete einen bündigen Deckenanschluss, zwei Konflikte im Sturzbereich mit Leitungen 30 und 143 und einen Öffnungskonflikt mit Leitung 140. Zeichnung und Revision blieben unverändert. Die Tragfähigkeit wurde nicht berechnet.

Der Test speist eine synthetische Stimme statt eines Gerätemikrofons ein und prüft die Antwort im Speicher. Die Geräteein- und -ausgabe, Echoverhalten, das Unterbrechen einer laufenden Antwort, die Zeigezuordnung bei realer Sprache und die italienische Live-Konversation bleiben praktisch zu prüfen. GPT Transcribe hat im separaten Test `live_terrain_window_voice` den deutschen und italienischen Fensterauftrag mit simulierter Zeigespur an Fenster 18 ausgelöst. Die Zahlwortform „novanta“ wurde dabei korrekt verarbeitet.

### Wandauftrag mit GPT-Live und Astra

Die Tests `gpt_live_astra_hanghaus` und `gpt_live_astra_hanghaus_it` verwenden ausschließlich das synthetische Hanghaus und erzeugte Sprachaufnahmen. Sie kosten API-Laufzeit und nutzen für Planung und Kontrolle das in CAD gespeicherte Astra-Konto. Standardtests starten diese Dienste nicht.

Im Test entsteht im EG eine vier Meter lange Wand. Der Zeiger bleibt anfangs für drei Sekunden an der Wand. Die Zeichnung wechselt noch während der Aufnahme ins OG. Beim Eintreffen des Textes muss die erste Zeigegeste weiterhin zur EG-Wand führen. CAD vergleicht den vollständig erkannten Auftrag mit der Vorgabe, bevor der Test ihn zur parallelen Planung und Kontrolle an Astra übergibt. Währenddessen setzt der Test die OG-Wand fort.

Im ersten deutschen Durchlauf wurde „Wand“ als „Mantel“ erkannt. Der Auftrag erreichte Astra nicht. Ein solcher unklarer Objektbezug sperrt jetzt auch Folgeänderungen am alten Ziel bis zur erneuten Zuordnung. Die Tests prüfen außerdem eine kurze Sprechpause, zwei konkurrierende Delegationen und die Trennung von Modellantwort und Nutzerauftrag. Die Sprachverbindung ordnet der Rückmeldung eine Kennung zu. Der Live-Test wartet auf die Bestätigung der Rückmeldung. Beim manuellen Stopp beendet CAD das Senden von Mikrofonton sofort.

Im erfolgreichen deutschen Durchlauf lieferte GPT-Live eine Delegation und meldete 13 Sekunden Sitzungsdauer. Die lokale Zeitausrichtung fand „Wand“ bei 1.270 ms und „Tür“ bei 5.890 ms. Planung und Kontrolle verbrauchten zusammen 4.349 Tokens. Wand 208 erhielt einen 250-mm-Kern aus Ziegelmauerwerk und innen wie außen je 15 mm Putz. Die Türöffnung war 900 × 2.100 mm groß. Auf beiden Seiten blieben 1.550 mm bis zum Wandende. Die Oberkante lag über die gesamte Wandlänge bündig unter der 220-mm-Decke. Die Prüfung meldete Leitung 140 an der Öffnung und Leitung 30 im Sturzbereich. Die Rücknahme stellte das EG wieder her und ließ Zeichnung, Auswahl und Zeichenanker im OG unverändert.

Der berechnete Sturzbereich von 1.200 × 250 × 200 mm mit je 150 mm Auflager ist ein Entwurf. Die Tragabsicht ersetzt keine Bemessung. Die Leitungen wurden in dieser Probe nur geprüft. Das gesprochene Live-Ergebnis bestätigt die Übergabe an CAD. Die fachlichen Ergebnisse stehen im CAD-Protokoll. Die Tests erfassen keine reale Mikrofonumgebung und messen kein Lautsprecherecho.

Im ersten italienischen Versuch sagte GPT-Live im Transkript „verifica il raccordo della parete“. CAD kannte nur die Mehrzahl. Jetzt versteht CAD beide Formen und lehnt den verneinten Prüfauftrag „non verificare“ ab. Im zweiten Versuch meldete GPT-Live eine Delegation und 23 Sekunden Sitzungsdauer. Planung und Kontrolle benötigten zusammen 4.323 Tokens. Wandaufbau, Türmaße, Anschluss, beide Leitungskonflikte und die gezielte Rücknahme entsprachen dem deutschen Ergebnis. Im deutschen Lauf endete die Audioauswertung schon nach der Bestätigung der Übergabe. Im italienischen Lauf erhielt der Test auch die vollständige gesprochene Rückmeldung zur Übergabe. Ein freies Gespräch mit echtem Mikrofon und Lautsprechern steht noch aus.

Am 15. Dezember 2026 bestanden auf Windows mit dem Quellstand `dabe5a3` sowohl im Debug- als auch im Release-Profil jeweils 1.070 Tests im Rust-Arbeitsbereich (956 CAD, 46 Aufmaß, 18 Bildverarbeitung, 50 Geometrie). Je 33 Tests waren im Standardlauf ausgenommen. Die beiden oben beschriebenen API-Proben wurden während der Entwicklung separat ausgeführt. Der lokale Einstieg über `KIONOV-Sprachprobe.cmd` startete KIONOV.plan 0.9.9 mit `--leitungsprobe --geteilt`. Windows meldete ein reagierendes Fenster. Mikrofon und kostenpflichtige Live-Sitzung wurden beim Start nicht eingeschaltet.

### CAD-Befunde im Live-Gespräch

Öffne `KIONOV-Sprachprobe.cmd`. Wähle „Audio an OpenAI · API“, dann bei Bedarf „CAD-Befunde an GPT-Live“ und zuletzt „GPT-Live 1.1 · kostenpflichtig“. Bei aktiver Freigabe zeigt die Sprachleiste „Audio + CAD-Befunde → OpenAI“. Ein Stopp beendet die Verbindung. Beim nächsten Start ist die Freigabe wieder aus. Beim normalen Diktat mit GPT Transcribe hat die Option keine Wirkung.

Die Freigabe gilt für die laufende Sprachsitzung. Sie umfasst ausgewählte Maße, Angaben zum Wandaufbau, den erreichten Bearbeitungsstand, offene Prüfungen und die Anzahl von Kollisionen. Diese Angaben können Projektinformationen enthalten. Die Rückmeldung enthält keine Datei, Projekt- oder Geschossnamen, Bauteilkennungen, Zeigerkoordinaten, freien Modellantworten oder vollständigen Prüfprotokolle. Wie bisher geht während der Live-Verbindung das gesprochene Audio einschließlich der Pausen an OpenAI. Die Angaben, die man selbst ausspricht, sind darin enthalten.

Die [Rückmeldung](../../src/begleitung/gespraech/rueckmeldung.rs) gehört zum ursprünglichen Sprachauftrag und zur ursprünglichen Sitzung. CAD übermittelt zunächst einen stillen Zwischenstand und den Befund erst nach der Modellprüfung. Die Zuordnung folgt der [Client-Delegation von GPT-Live](https://developers.openai.com/api/docs/guides/live-delegation?delegation-mode=client). Das Modell formuliert frei. Für Maße und offene Prüfungen ist der lokale Bericht maßgeblich. Bei Konflikten zwischen Planung und Kontrolle bestätigt CAD keine Änderung. Bei einem Abbruch oder einer nicht unterstützten Aufgabe kann eine gesprochene Antwort ausbleiben. Es gibt keine automatische Nachsendung in die nächste Sitzung.

**Lokale Prüfungen am Hanghaus**

- `gpt_live_results_follow_their_own_jobs` lässt die Kontrolle vor der Planung antworten. Eine zwischenzeitliche Frage zur Tür erhält das Maß 900 mm. Der Wandauftrag wird erst nach der zweiten übereinstimmenden Antwort bestätigt. Bei widersprüchlichen Antworten bleibt die Wand unverändert. Die Modellantworten für diese Prüfung sind simuliert. Beide Sprachen wurden geprüft.
- Dieser Test deckte einen Fehler auf. Beim erneuten Nennen von „Innenwand“ setzte CAD einen bereits festgelegten Kern auf 115 mm zurück. Nach der Korrektur ergeben 20 mm Putz je Seite mit dem ursprünglichen 250-mm-Kern eine Wandstärke von 290 mm. Die Öffnung passt ihre Tiefe an. Türposition, Breite, Höhe, Bindung und Sturzmaße bleiben erhalten.
- `spoken_service_chain` legt bei laufender Arbeit im Obergeschoss drei Leitungen nacheinander um. Die letzte Umleitung liefert einen gemeinsamen Befund ohne Leitungskollision in den geprüften Bereichen. Die Durchbruchsanfrage bleibt offen. `terrain_window_spoken_during_upper_floor_work` prüft die angehobene Brüstung bei 949 mm und den kleinsten Geländeabstand von 900,3 mm.
- `gpt_live_reply_stays_in_its_original_session` trennt zwei Verbindungen auch bei gleicher Auftragskennung. `speech_api_is_opt_in_before_opening_microphone` prüft die Auswahl im egui-Testfenster bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 Pixeln. Dabei wird kein Mikrofon geöffnet.

**Echte Live-Antworten am 15. Dezember 2026**

Die gesonderten API-Tests `gpt_live_speaks_inspection` und `gpt_live_speaks_inspection_it` verwenden den Prüffall aus `KIONOV-Sprachprobe.cmd`. Er enthält eine zusätzliche Leitung in der Höhe des Sturzes. Damit ergeben sich im Unterschied zur obigen Neubauprobe drei statt zwei Konflikte. Aus einer synthetischen Sprachaufnahme entstand jeweils ein einziger Auftrag zur Prüfung der bereits gebundenen Wand 208. Der Test übergab das Transkript ohne Zeigegeste an CAD und ordnete den freigegebenen Befund derselben Live-Anfrage zu. Dokument und Revision blieben unverändert.

| Sprache | Dauer laut API | PCM-Antwort ab Befund | Inhalt laut Antworttranskript |
| --- | ---: | ---: | --- |
| Deutsch | 16 s | 406.400 Byte | Wandkern bündig unter der Decke, eine Leitungskollision an Öffnungen, zwei im Sturzbereich, Tragfähigkeit ungeprüft |
| Italienisch | 17 s | 432.000 Byte | Nucleo a filo sotto il solaio, una interferenza nelle aperture, due in zona architrave, portata non verificata |

In einem Vorlauf endete die Auswertung vor dem letzten Wort der Warnung. Der Test wartet jetzt auf den Hinweis zur Tragfähigkeit und prüft zusätzlich die Konfliktmeldung im Antworttext. Beide abschließenden Transkripte enthielten die korrekten Anzahlen. Die Prüfung kontrolliert das Audiosignal im Speicher und die Untertitel. Sie umfasst weder ein echtes Mikrofon noch eine Hörprobe am Lautsprecher, die Akustik im Büro oder ein längeres Gespräch mit Unterbrechungen. Die Antwort bezieht sich auf den geprüften Stand. Ein Standsicherheitsnachweis ist weiterhin offen.

Der Quellstand `65df6b9` bestand unter Windows in Debug und Release jeweils 1.072 reguläre Tests. Die nachfolgenden Änderungen betreffen ausschließlich die beiden gesonderten Sprachtests und ihre Dokumentation. Der Desktop-Einstieg über `KIONOV-Sprachprobe.cmd` startete mit `--leitungsprobe --geteilt`. Windows meldete ein reagierendes Fenster. Der Mikrofonzugriff blieb für diesen Start aus.

## Wand und Elektro im selben Sprachauftrag

[KIONOV-Wand-und-Elektro.cmd](../../KIONOV-Wand-und-Elektro.cmd) öffnet das Hanghaus mit fixierter EG-Wand, Grundriss und Schnitt. Der vorbereitete Auftrag steht im Eingabefeld. **Senden** führt ihn lokal aus. Beim Start sind Mikrofon und kostenpflichtige Dienste aus. Die bisherige [Sprachprobe](../../KIONOV-Sprachprobe.cmd) bleibt der Einstieg für das Beispiel mit bereits angelegter Tür.

Für eine Sprachprobe das Eingabefeld leeren. Bei Bedarf vor der Aufnahme die [Live-Verbindung mit Befundrückgabe](#cad-befunde-im-live-gespräch) wählen. Im Gespräch mit dem KI-Agenten bei Bedarf die parallele Kontrolle aktivieren. Wer während des ersten Satzteils auf die EG-Wand zeigt, kann bei der weiteren Bearbeitung schon ins OG wechseln.

> Mach aus dieser Wand eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und prüfe den Anschluss an die Decke und dann lege die Leitungen um und versetze die Leuchte.

> Trasforma questa parete in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm e verifica il raccordo della parete, poi devia le linee e sposta la lampada.

### Erweiterung am 16. Dezember 2026 · Wand, Elektro und Küche

Der [Einstieg mit möbliertem Hanghaus](../../KIONOV-Hanghaus-Werkstatt.cmd) zeigt die [komplette Aufgabenfolge](../ENT-01/Tischlerei.md). Im geöffneten Gespräch **Senden** wählen und ins OG wechseln. Der Monitor zeigt bei aktiver KI-Planung die beiden Rollen, das anschließende Leitungsziel und das Küchenmodul. Beim Wechsel in die Leitungsplanung bleibt M03 als Folgeschritt sichtbar. Die Küche hat eine eigene Rücknahme. Bei der allgemeinen Rücknahme entscheidet die Reihenfolge der Modelländerungen.

Die [Tests](../../src/begleitung/gespraech/folge/tests.rs) bedienen die lokale Fassung auf Deutsch und Italienisch über **Senden** bei 1440 × 900, 1280 × 720 und 1024 × 620. Sie vergleichen nach dem Speichern und Wiederöffnen Möbel, Türlage, Kern, Tragabsicht, Sturz und Leitungsnetz. Die Rücknahme im laufenden Modell prüft zusätzlich die Zeichnung, Auswahl und den Zeichenpunkt im OG. Bei einer manuellen Änderung des Küchenmoduls vor der Leitungssuche blieb die eigene Küchenfassung erhalten.

Für den gesonderten Sprachversuch wurden zwei synthetische WAV-Aufnahmen im Speicher erzeugt. Die Aufträge lauteten

> Mach aus der Wand zwischen Küche und Wohnen im Erdgeschoss eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke. Dann verlege die Leitung neben den Sturz. Danach Küche im Erdgeschoss Modul drei mit vier Holzschubladen.

> Trasforma la parete tra cucina e soggiorno al piano terra in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri e verifica il raccordo della parete. Poi sposta la linea accanto all'architrave. Poi cucina al piano terra modulo tre con quattro cassetti in legno.

| Versuch | Ergebnis |
|---|---|
| Lokale Spracherkennung und lokale Ausführung | Beide Aufträge führten zu vier Holzkästen und 46 Platten. Whisper benötigte rund 14,6 und 17,7 Sekunden. |
| Whisper mit paralleler Astra-Planung und Kontrolle im gewählten CAD-Konto | Beide Aufträge bestanden mit 4.341 bzw. 4.314 gemeldeten Tokens. Die lokale Transkription benötigte 15,1 bzw. 18,3 Sekunden. Gesamter Prüflauf 46,8 Sekunden. Die Leitung wechselte von 1,400 auf 1,860 m. |
| Separater deutscher Textauftrag mit Astra | Mit 450 mm Kastentiefe, U702, WISA und Garnica dauerte der Lauf einschließlich Rücknahme etwa 8,5 Sekunden. Die Nachfrage nach dem Innenvolumen ergab 194,0 Liter. |

Die Sprachausgabe wurde aus den CAD-Befunden als WAV erzeugt. Die Aufnahmen und die Herstellerdaten blieben lokal. An Astra gingen der synthetische Wandauftrag und die zugehörigen Wandparameter. Die beiden Sprachaufträge enthielten keine Herstellerangaben. Lieferantenwahl, Dekor und Kastentiefe gehörten zum Texttest. Der lokale Test heißt `fachfolge_werkstatt_sprache`, die beiden Kontotests heißen `fachfolge_werkstatt_whisper_astra` und `fachfolge_werkstatt_astra`. Alle drei sind gesondert auszuführen. Ohne Angabe von `KIONOV_ENT01_AUDIO_DIR` werden keine WAV-Dateien abgelegt.

Die Tests erfassen keinen Raumton und prüfen keine Mikrofonsegmentierung, Lautsprecher oder Unterbrechungen durch die eigene Stimme. Sie ersetzen keinen frei formulierten Praxistest. Die Spracherkennung ist für eine flüssige Unterhaltung zu langsam. Die Durchbruchsanfrage, die Tragwerksbemessung und die Auswahl der realen Führung bleiben offen.

### Reihenfolge und Rücknahme

1. CAD bindet den Wandteil an die gezeigte Wand. Bei paralleler Planung müssen beide KI-Antworten fachlich übereinstimmen. CAD gleicht die strukturierte Änderung zusätzlich mit dem ausgesprochenen Wandauftrag ab. Das Leitungsnetz bleibt lokal.
2. Aus der übernommenen Wand entstehen Türöffnung und Sturzbereich. Die Tragabsicht wird am Wandfuß vermerkt. Der geometrische Deckenanschluss und die Konflikte an Öffnung und Sturz werden am Modell geprüft.
3. Der Monitor zeigt die laufende Umleitung und den Fortschritt. Die Suchaufträge verwenden die betroffenen elektrischen Strecken aus der Wandprüfung. CAD verlegt zunächst die Leitungen und versetzt die Leuchte mit ihrer Zuleitung zuletzt. Nach jedem Schritt aktualisiert es den Befund.
4. Eine Pause hält den ausstehenden Elektroschritt fest. Bei geänderter Wandbindung oder einem zwischenzeitlich geänderten Leitungsnetz stoppt die Folge. Bereits ausgeführte Schritte bleiben einzeln rücknehmbar. Die Meldung nennt die Zahl der erledigten Elektroschritte.
5. Die Schlussmeldung nennt auch eine offene Durchbruchsanfrage an einem anderen Bauteil. Eine Anfrage bewirkt keine Freigabe und keinen Ausschnitt. Die drei Umleitungen und die Wand lassen sich in umgekehrter Reihenfolge zurücknehmen. Die OG-Zeichnung bleibt erhalten.

Die [Auftragsfolge](../../src/begleitung/gespraech/folge.rs) setzt eine eindeutige Innenwand mit Ziegelkern, mittiger neuer Tür, Anschlussprüfung und ausdrücklichem Auftrag für Leitungen und Leuchte voraus. Ohne eindeutige Leuchtenleitung am Sturz bleibt der geprüfte Wandschritt bestehen. Der Elektroauftrag wird dann nicht ausgeführt. Die Formulierungen sind begrenzt. Ein allgemeiner Planer für beliebige Gewerke und eine fachliche Bemessung des Sturzes sind offen.

### Prüffall mit GPT-Live und paralleler KI-Kontrolle

Die [Tests](../../src/begleitung/gespraech/folge/tests.rs) verwenden ausschließlich das synthetische Hanghaus. Der Einstiegstest klickt in der Anwendung bei 1440 × 900, 1280 × 720 und 1024 × 620 auf „Senden“. Deutsch und Italienisch werden mit lokalen Testantworten geprüft. Die Kontrolle darf zuerst eintreffen. Der erste Wandauftrag muss vor Beginn der Trassensuche abgeschlossen sein. Ein verändertes Leitungsnetz nach dem ersten Schritt bricht die verbleibende Folge ab. Die Prüfung umfasst auch zwei fachlich abweichende Antworten, zwei übereinstimmende, aber falsche Türbreiten und eine abweichende Laibungsposition.

Die vier Schritte bleiben im Modell unterscheidbar. Im Erdgeschoss wird aus der 360 mm dicken Ausgangswand eine 280 mm dicke Innenwand mit 250 mm Ziegelkern und je 15 mm Putz. Der 900 × 2100 mm großen Türöffnung bleiben links und rechts je 1550 mm bis zum Wandende. Die 220 mm starke Decke liegt bündig am Kern. CAD hält den 1200 × 250 × 200 mm großen Sturzbereich für die weitere Planung frei. Die Tragfähigkeit wurde nicht berechnet.

Die erste Umleitung betrifft Leitung 140 an der Tür. Danach folgt 143 am Sturz. Zuletzt verschiebt CAD die Leuchte 31 um 500 mm und passt die Strecke 30 an. Im Bereich der Türöffnung und des Sturzes bleiben keine erkannten Leitungskollisionen. Für W-09 bleibt eine Durchbruchsanfrage offen. Die [Kurzantwort](../../src/begleitung/gespraech/folge.rs) meldet die offene Anfrage auch dann, wenn die betroffene Wand eine andere ist. Die Bauteilkennungen bleiben im lokalen Bericht. Nach Speichern und Wiederöffnen der KPLAN-Datei prüft der Test Wand, Sturz, Tür, Tragabsicht, Netz und Anfrage. Nach den einzelnen Rücknahmen in der laufenden Sitzung stimmen die ursprünglichen Knoten, Leitungen und Anfragen wieder überein. Der Kennungszähler bleibt erhöht, damit CAD keine vergebenen Nummern erneut verwendet.

**Live-Versuch auf Deutsch** Der Test `fachfolge_astra_live` nutzt eine synthetische Stimme, GPT-Live 1.1 über die kostenpflichtige API und die in CAD gewählte ChatGPT-Anmeldung für Astra. Im ersten Versuch stoppte der Abgleich der Wandaktion. Ein späterer Versuch erkannte „rege“ statt „lege“ und wurde verworfen. Ein weiterer erreichte die CAD-Ausführung. Bei der Rückgabe beendete der Dienst die Verbindung wegen zu schneller Audioübertragung. Der Test sendet die Audiodaten jetzt wie die Anwendung parallel zur Facharbeit. Die direkte Vorgabe der Türmitte und die identische Standardposition werden beim Abgleich gleich behandelt.

Im erfolgreichen Lauf delegierte der Dienst genau einen Auftrag. „Wand“ lag bei 1270 ms und „Tür“ bei 5880 ms im extrahierten Segment. Während der Aufnahme wechselte die Zeichnung ins OG. Dort kam während der Astra-Bearbeitung ein weiterer Wandabschnitt hinzu. Planung und Kontrolle benötigten zusammen 4315 Tokens. Die Sprachsitzung meldete 58 Sekunden. Diese Werte betreffen den erfolgreichen Lauf. Für die Versuchsreihe liegt keine Gesamtabrechnung vor.

In der Live-Antwort standen Wandaufbau, Tür, Deckenanschluss, alle drei Umleitungen, Leuchte, offene Durchbruchsanfrage und die ausstehende Bemessung. Der Test erfasste den Ausgabetext und zurückgelieferte Audiodaten. Die vier Rücknahmen stellten die Ausgangszeichnung im EG wieder her und ließen Zeichnung, Auswahl und Zeichenanker im OG unverändert. Reales Mikrofon, Lautsprecher und die italienische Live-Verbindung für diesen kombinierten Auftrag sind noch nicht geprüft.

### Regression und Einstieg der kombinierten Probe

Am 15. Dezember 2026 bestanden für `23139ef` unter Windows sowohl in Debug als auch in Release jeweils 1095 reguläre Tests im Workspace. Davon entfielen 981 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. 41 gesonderte Prüfungen waren jeweils ausgenommen. Der oben beschriebene deutsche Live-Test lief getrennt vor der letzten Änderung an der Pausenlogik. Der ergänzte lokale Test `fachfolge_reordered_job_blocks_routes` prüft, dass ein während einer Pause vorgezogener Astra-Auftrag vor der nächsten Umleitung abgeschlossen wird.

Der Start über `KIONOV-Wand-und-Elektro.cmd` öffnete KIONOV.plan 0.9.9 mit `--leitungsprobe --geteilt --abfolge`. Windows meldete ein reagierendes Fenster. Die Klickprüfung erfolgte in egui. Eine visuelle Prüfung des nativen Fensters und die reale Mikrofonumgebung stehen aus.

## Gemeinsamer Sprachauftrag auf Italienisch

Am 15. Dezember 2026 startete die [italienische Probe](../../KIONOV-Parete-e-impianti.cmd) mit der gleichen synthetischen EG-Wand wie [Wand und Elektro](../../KIONOV-Wand-und-Elektro.cmd). Bei beiden bleibt der erste Auftrag zur Bearbeitung im Eingabefeld. „Invia“ oder „Senden“ führt ihn lokal aus. Das Umschalten der Sprache ersetzt nur den unveränderten Beispieltext. „Stopp“ beendet das Gespräch. Die Sprache bleibt für das nächste Gespräch im selben Arbeitsbereich erhalten. Die übrige CAD-Oberfläche ist nur teilweise übersetzt.

**Gespräch mit GPT-Live 1.1** Für den KI-Agenten die lokale Probe mit „Stopp“ beenden, „KI-Agent direkt“ und bei Bedarf „Parallel prüfen“ wählen. Unter Windows im Gespräch „Audio an OpenAI · API“ einschalten. Für gesprochene Ergebnisse zusätzlich „CAD-Befunde an GPT-Live“ auswählen. Anschließend „GPT-Live 1.1 · kostenpflichtig“ starten. Auf Italienisch heißen die Optionen „Audio a OpenAI · API“, „Risultati CAD a GPT-Live“ und „GPT-Live 1.1 · a pagamento“. Die Audiositzung wird über die OpenAI-API abgerechnet und läuft bis zum Stopp. Der KI-Auftrag nutzt das ausgewählte ChatGPT-Konto. Die beiden Startdateien aktivieren weder Mikrofon noch externe Dienste.

Der Klicktest `fachfolge_language_persists_but_session_is_closed` prüft die Beispieltexte und eine eigene Eingabe beim Sprachwechsel, dann „Stopp“ und „Lokal direkt“. Er kontrolliert die gewählte Sprache, den leeren bisherigen Verlauf und die zurückgesetzten Audio- und Befundoptionen. Die Anmeldung bei ChatGPT läuft nicht als Teil dieses lokalen Tests.

**Reproduzierbare lokale Prüfung** Die sieben regulären Tests unter `fachfolge_` liefen erfolgreich. Die Prüfung in egui bediente „Invia“ und „Senden“ in 1440 × 900, 1280 × 720 und 1024 × 620. Für „Diese Wand“, unklare Tragabsicht und einen unverständlichen Leitungsauftrag prüft der Test jeweils eine Rückmeldung ohne Modelländerung. Der absichtlich eingestreute private Testbegriff blieb lokal. Der Test für die italienische Antwort verwirft auch ein falsches Türmaß und eine unzutreffende Freigabe.

**Italienisch über die API** Die erste Antwort beschrieb eine bereits offene Durchbruchsanfrage so, als sei sie noch zu stellen. Der Test schlug nach der CAD-Ausführung fehl. Die Befunde nennen deshalb jetzt in beiden Sprachen den erfassten Stand und die fehlende Schnittfreigabe getrennt. GPT-Live soll den Befund vollständig vorlesen. Ein zweiter Versuch erkannte die Anweisung für den Anschluss falsch und stoppte vor dem Modellieren. Beim dritten Versuch bestätigte die Antwort die bereits erfasste offene Anfrage, den fehlenden Tragfähigkeitsnachweis, den ausstehenden Sturznachweis und die fehlende Freigabe für einen Ausschnitt. Die Sprachsitzungen meldeten 61, 15 und 59 Sekunden. Für die beiden Astra-Ausführungen wurden 4340 und 4323 Tokens gemeldet. Die Werte sind keine Rechnung.

**Deutsch über die API** Der erneute Versuch nach der Anpassung dauerte laut Dienst 54 Sekunden. Die parallele Ausführung über das in CAD gewählte Konto meldete 4330 Tokens. Die Antwort nannte den erfassten Stand, den noch zu bemessenden Sturz und die ungeprüfte Tragfähigkeit.

Die erfolgreichen Live-Prüfungen `fachfolge_astra_live` und `fachfolge_astra_live_it` nutzten ausschließlich synthetische Sprache und Geometrie. Beide delegierten genau einen Auftrag. Der erste Wandverweis lag nach 1270 bzw. 1620 ms im extrahierten Sprachsegment. Während der Aufnahme wechselte die Zeichnung ins OG. Während der parallel laufenden Planung und Kontrolle wurde dort weitergezeichnet. Die Prüfung kontrollierte im wieder geöffneten Modell die 250 mm Kernstärke, den 280 mm Gesamtaufbau, die Tragabsicht, die mittige Türöffnung mit 900 mm, den Sturz, die drei Leitungsänderungen einschließlich Leuchte und die offene Anfrage. Nach den vier Rücknahmen blieben Zeichnung, Auswahl und Zeichenanker im OG unverändert.

Der Windows-Einstieg über `KIONOV-Parete-e-impianti.cmd` öffnete ein reagierendes Fenster von KIONOV.plan 0.9.9 mit `--leitungsprobe --geteilt --abfolge --italiano`. Die Tests prüfen den Antworttext und empfangene Audiodaten. Die inhaltliche Prüfung ist eine Stichprobe anhand von Formulierungen im Test. Eine Sprachsitzung kann weiterhin anders formulieren. Maßgeblich bleibt der Modellstand in CAD. Der reale Raumton, die Wiedergabe über Lautsprecher und die visuelle Prüfung des nativen Fensters sind noch offen.

### Regression des deutsch-italienischen Dialogs

Unter Windows bestanden am 15. Dezember 2026 für `b4751ee` jeweils 1097 reguläre Tests in Debug und Release. Mit dem zusätzlichen Klicktest für den Sprachwechsel bestanden für `fef8719` in beiden Konfigurationen jeweils 1098 Tests. Davon entfielen 984 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. 42 Sonderprüfungen waren in beiden Standardläufen ausgenommen. Die beiden kostenpflichtigen Sprachtests liefen separat auf dem Stand vor der letzten Änderung am Sitzungswechsel. Die vier Live-Versuche meldeten zusammen 189 Sekunden.

Der aktualisierte deutsche Einstieg über `KIONOV-Wand-und-Elektro.cmd` startete mit `--leitungsprobe --geteilt --abfolge`. Windows meldete ein reagierendes Fenster. Bereits geöffnete Fenster wurden nicht geschlossen. Der native italienische Einstieg wurde mit `b4751ee` geprüft. Auf dem letzten Stand liefen beide Sprachen im egui-Test.
