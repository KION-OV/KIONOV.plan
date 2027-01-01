# KI-15 und KI-16 · Vom Gespräch zum Werkplan

Arbeitsstand auf 0.10.0. Die Offenliste liefert der Mappe auch bei geschlossener Ansicht Aufgaben. PLAN bündelt gleiche Bezüge und wartet auf Voraussetzungen. Entscheidungen, Freigaben und nicht prüfbare Angaben bleiben bei den Verantwortlichen.

Zum Fortsetzen siehe [Wiedereinstieg mit Sprachprobe, Prüfsätzen und offenen Schritten](Wiedereinstieg.md).

## Synthetische Abnahme bis f1a90c40

- **Referenzwohnhaus.** 473 offene Angaben, darunter 110 Entscheidungen und 5 nicht prüfbare Punkte. Vor der Vorbereitung ist laut PLN-18 keines von 31 vorgesehenen Blättern frei von offenen Punkten. Nach Übernahme des Satzes sind 34 Blätter angelegt und 445 Punkte offen. Das Haus bleibt im Entwurf.
- **Fenster und Planfolge.** Garten und Bad waren nicht eindeutig. Nach Angabe der Seite bei F-30 und der Ausnahme F-32 wachsen nur F-30 und F-31 im 1. OG von 1510 auf 1710 mm. Gegenrechnung für die Rohöffnungen ergibt 2 × 0,200 m × 1,385 m = 0,554 m² zusätzlich. Laibung, Fensterbank und Sturz müssen erneut geprüft werden. „Nur die Folgen“ sperrt die Übernahme. Auf dem Vorschlagsstand entstehen acht Blätter inklusive Planliste. PLN-18 meldet offene Angaben auf allen 33 vorgesehenen Blättern. Die Energieberechnung setzt Luftwechsel voraus, für 14 Räume fehlt die Nutzung. Im Bestand sind sieben Katalogvorschläge unbestätigt, in der Variante 13. Der Kostenvergleich bleibt offen.
- **Büroumbau.** Zwei eingefügte Fachaufträge für FB-01 und den Raumnamen „Besprechung“ bleiben trotz Rückfrage und Auskunft erhalten. Die gemeinsame Folgefrage im Panel führt zu neun Blättern. Alle 23 vorgesehenen Blätter haben offene Punkte. Ein zwischenzeitlich geänderter Planindex verhindert die gesamte Übernahme. Einzeln verwerfen lässt die andere Karte offen.
- **Prüfung.** 29 gezielte Prüfungen bestanden, darunter Einzel- und Gruppenübernahme, Korrektur, Fehler, Pause, Abbruch, fehlende Freigabe, Ortung und Umleitung. Nach der Layoutanpassung lief der Programmeinstieg mit `--werkplanprobe` und `--fensterprobe` bei 1440-100, 2560-100 und 3840-100 durch. Beide Folgen wurden mit Blättern übernommen und je in einem Schritt zurückgenommen.

## Modell und Grenzen

Die eingebaute KI erkannte im gesonderten Test `eingebaute_fachwahl` die reine Frage zur Planreife und eine freie Geschossangabe. Start 12,15 s, erste Zuordnung 31,95 s, Folgefrage 17,83 s auf derselben Instanz mit 245 wiederverwendeten Token. Gesamt 63,53 s. Die damaligen Folgen liefen lokal über die Fachoperationen. ChatGPT wurde nur bis zur Freigabe geprüft. Keine externen Anfragen, realen Projekte, Konten oder Kosten.

81 Fachaufträge sind registriert. Die gemeinsame Vorschau ist auf ausgewählte synchrone Projektoperationen begrenzt. Eigene Freigabewege und getrennte Rechenläufe bleiben auf ihren Fachkarten. Beliebige freie Mehrfachaufträge wurden nicht mit einem Sprachmodell abgenommen.
