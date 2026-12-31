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

Entwurfsrechnung ohne Beleuchtungsnachweis oder hydraulischen Netzabgleich. Keine Fachfreigabe. Integration mit Tragwerk und Gesamttest stehen aus.
