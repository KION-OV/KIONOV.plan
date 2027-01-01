# RECH-01 · Gemeinsamer Rechenstand im PLAN-Projekt

31. Dezember 2026 · PLAN 0.10.0 · 15 gezielte Tests und eine native Windows-Fensterprobe bestanden

**Analyse → Rechenstand** zeigt Ergebnisse, Eingaben, Quellen, Einheiten, Methode, Regelstand und Änderungsursachen. Die aktive Auswahl folgt der Rücknahme. Das Archiv mit den persönlichen Freigaben bleibt im Projekt erhalten.

## Referenzhaus

- Fenster 21 von 2,00 auf 2,20 m verbreitert. Handrechnung bei 1,58 m Höhe ergibt 0,20 × 1,58 = 0,316 m² mehr Fenster und ebenso viel weniger Wand. Sturz und Fensterbank ergeben 2 × 0,20 = 0,40 m zusätzliche Anschlusslänge. Alle Differenzen stimmten.
- Veraltet waren Transmission, zwei Varianten, zwei Energiewerte, Öffnungsanschlüsse, Anschlusssumme und Besonnung. Gradstunden, übrige Anschlüsse, Sonnenstand, Stabschatten und alle Netzzustände blieben gleich. Der Sprung zu Fenster 21 wurde in egui geprüft.
- „Ada Prüfbeispiel (fiktiv)“ bestätigte Energie A am 31.12.2026 mit der Begründung „Nur Softwareprobe am synthetischen Fenster, kein Fachnachweis“. Rücknahme, Wiederholung, Neuberechnung und Wiederöffnen erhielten die Freigabe ausschließlich am ursprünglichen Lauf. Bei Übergangsströmung blieben der betreffende Weg und seine Folgewerte ohne Freigabe.

## Sonne und Netze

Der Wechsel vom 21. September zum 21. Juni änderte nur Sonnenstand, Stabschatten und Besonnung. Die Verschattung nutzt 3 × 3 Strahlen je Fensterfeld und archiviert die damaligen Dreiecke in Metern. Bei 45° Sonnenhöhe wirft ein 3-m-Stab rechnerisch 3 / tan(45°) = 3 m Schatten.

Ein Zuluftabgang von 250 × 150 auf 200 × 150 mm entwertete nur dessen Varianten A und B. Bei getrennter Leitung blieben Trinkwasser, Sonne und Hülle berechenbar. Archivierte Läufe ließen sich nach dem Laden bitgenau wiederholen.

## Native Probe und Datei

Die Windows-Fensterprobe bei 1440 × 900 speicherte das synthetische Haus, wechselte zum leeren Blatt, öffnete die Kopie und klickte auf „Rechenstand“. SQLite war intakt, mit 25 Läufen ohne Freigabe. Der Luftweg 5 → 6 ergab 0,14809 + 0,05734 ≈ 0,20543 Pa.

Die ältere native Datei behielt acht Wände, drei Türen, zwei Fenster und ihre Zuordnungen. Quelle bytegleich, Archiv leer. Weitere Prüfungen umfassten alte JSON-Daten, unbekannte Fassungen, Schreibfehler, strenge Einheiten und den Fachlauf bei reinem Indexwechsel.

Die Entwurfsrechnung enthält keinen Beleuchtungsnachweis und keinen hydraulischen Netzabgleich.

## Tragwerk im selben Projekt

Am 1. Januar 2027 liefen beim Zusammenschluss von RECH-01 und STR-14 acht gezielte Prüfungen erfolgreich durch. Sie umfassten die Altdatei, die Änderung am Fenster, Sonne und Luftweg, die Einheiten der Kräfte, das gemischte Gebäude, die Bedienung am Bauteil, Unterzug und Stützen sowie das Wohnhaus mit Streifenfundamenten.

**Tragwerk → Probelauf → Ergebnis → Lauf im Projekt speichern** sichert den aktiven Lauf und den zugehörigen Beleg gemeinsam. Unter **Laufarchiv** bleiben frühere Eingaben und Ergebnisse nach der Änderung eines Bauteils lesbar. Ein Blick in den Beleg reaktiviert den Lauf nicht. Im Projekt gespeicherte Freigaben bleiben beim ursprünglichen Ergebnis.

Für den folgenden Vergleich wurde das synthetische Referenzwohnhaus aus dem PLAN-Menü verwendet. Das Ausgangsnetz enthielt 725 Knoten und 1 325 Elemente. Nach dem Wiederöffnen enthielt der Beleg 257 Eingaben und 171 354 Werte mit Einheiten. Bei 27 Wänden beruhte die Tragfunktion auf der Dicke. Die sieben Streifenfundamente hatten zusammen 32,266 m² Sohlfläche und 403,325 kN Eigengewicht. Der Fall G ergab insgesamt 7 967,27567 kN vertikale Auflagerkraft.

Die separate Gegenrechnung las die native Projektdatei schreibgeschützt. Für jeden der zwölf Lastfälle und Kombinationen wurden 52 Sohlpressungen mit ihren Teilflächen multipliziert und die zugehörigen Momente um den globalen Ursprung gebildet. Die Summe der Auflagerkräfte und der aufgebrachten Lasten ergab je Achse höchstens 6,05 × 10⁻⁹ kN Rest. Bei den Momenten blieben höchstens 8,58 × 10⁻⁸ kNm. Die sechs Komponenten stimmten mit dem Archiv überein. Nach einer Änderung der ersten Fundamenthöhe um 1 cm wies PLAN den aktiven Lauf als veraltet zurück und bewahrte den Beleg.

In der Windows-Fensterprobe zeigten 1 440 × 900 und 2 560 × 1 440 alle zwölf Zeilen. Bei 720 × 640 waren vier ganze Zeilen gleichzeitig lesbar. Die übrigen liegen im scrollbaren Bereich der Bilanz.

Das globale Gleichgewicht sagt noch nichts über die örtliche Netzkonvergenz aus. Für diese Gegenrechnung wurde keine Netzfolge angesetzt. Sie prüft die gespeicherten Werte und deren Zusammenhang. Ein vollständiger Workspace-Test und die unabhängige fachliche Abnahme stehen aus.

## Das gespeicherte Gesamtmodell im Tragwerk weiterbearbeiten

Im **Ergebnis** den Gebäudelauf ins Projekt speichern und **Für Bemessung vorbereiten …** wählen. Derselbe Einstieg steht unter **Tragwerksstand** als **Gesamtmodell prüfen …** bereit. Die Vorschau nennt die verwendeten Bauteile, Lastfälle und offenen Annahmen. Bei einem vorhandenen System muss das Ersetzen ausdrücklich bestätigt werden. Ein nur im Tragwerk ergänzter Stab ohne Entsprechung im neuen System sperrt den Austausch.

**Übernehmen** setzt die bearbeitbaren Eingaben des geprüften Ausgangslaufs ein. Die Person am Arbeitsplatz prüft und bestätigt das System und rechnet es vor einer Bemessung neu. Ergebnisse, Bestätigungen und Freigaben werden nicht übertragen. Ein erneuter Import desselben Laufs schützt die bereits bearbeiteten Eingaben.

Die Bedienprüfung `gebaeudelauf_ins_tragwerk` hat die sieben Streifenfundamente und vier freien Flächen des BIM-20-Hauses anhand ihrer Objektkennungen in Modell und Tragwerk je genau einmal gefunden. Rücknahme, Wiederholung, Speichern und Wiederöffnen bewahrten die Zuordnung zum archivierten Gebäudelauf. Nach einer Änderung der ersten Fundamenthöhe um 1 cm war die Grundlage veraltet. Der frühere Fachstand und das Archiv blieben unverändert. Eine offene Netzprüfung bleibt in der Vorschau sichtbar.

Auch bei unveränderter Geometrie gehört die Wahl zwischen punktweiser und integrierter Bettung zur Rechnung. Der Wechsel entwertet den Bezug des übernommenen Systems. Die Rücknahme im Grundriss stellt die frühere Bettung und den Bezug des dort gesicherten Fachstands wieder her. Bei geöffnetem Tragwerksarbeitsplatz betrifft die Rücknahme dessen eigenen Eingabeverlauf.

In der gespeicherten Prüffassung des Wohnhauses ließen sich alle 80 Systemteile der Modellgrundlage zuordnen. Das System enthielt 105 Lasten, vier Versatzarme und acht Verbundzuordnungen. Die unabhängige Abfrage der Projektdatei bestätigte die identische Laufkennung und dieselben Eingaben im Archiv und im Fachstand. Die neun gezielten Prüfungen des gemeinsamen Laufs schlossen den Wechsel der Bettung mit ein. Das offene Ziel der Netzkonvergenz bleibt von der Speicherprüfung getrennt.
