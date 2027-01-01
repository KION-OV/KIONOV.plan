# KI-15 und KI-16 · Vom Gespräch zum Werkplan

Arbeitsstand auf 0.10.0. Die Offenliste liefert der Mappe auch bei geschlossener Ansicht Aufgaben. PLAN bündelt gleiche Bezüge und wartet auf Voraussetzungen. Entscheidungen, Freigaben und nicht prüfbare Angaben bleiben bei den Verantwortlichen.

## Geprüft am synthetischen Modell

- Im Referenzwohnhaus fehlen 473 Angaben, darunter 110 Entscheidungen und 5 nicht prüfbare Punkte. Vor der Vorbereitung ist laut PLN-18 keines von 31 vorgesehenen Blättern frei von offenen Punkten. Nach Übernahme des vorgeschlagenen Satzes sind 34 Blätter angelegt und 445 Punkte offen. Die Gruppe lässt sich in einem Schritt zurücknehmen. Das Haus bleibt im Entwurf.
- Das Beispiel nennt weder Garten noch Bad eindeutig. Im Gespräch wurde die Seite von F-30 als Garten und F-32 als Bad angegeben. Nur F-30 und F-31 im 1. OG wachsen von 1510 auf 1710 mm. Gegenrechnung für die Rohöffnungen ergibt 2 × 0,200 m × 1,385 m = 0,554 m² zusätzlich. Alle übrigen Fenster bleiben gleich. Laibung, Fensterbank und Sturz sind erneut zu prüfen. Unbestätigte Preise auf einer der beiden Seiten verhindern einen Kostenvergleich.
- 28 gezielte Prüfungen bestanden, darunter Einzel- und Gruppenübernahme, Korrektur während der Rechnung, Fehler, Rücknahme, Pause, Abbruch, Verneinung und fehlende Freigabe. Geprüft wurden auch die Bodenübernahme aus einem gleich genutzten Raum, die interne Ortungsliste und eine Umleitung mit weniger Kollisionen.
- Der Programmeinstieg mit `--fensterprobe=3840-100 --werkplanprobe` sowie 1440-100 und 2560-100 zeigt Auswahl, Modellbaum, Mappe und drei Fensteransichten. Die Probe übernimmt die Gruppe und prüft Rücknahme und Abbruch ohne KI.

## Modell und Grenzen

Die eingebaute KI erkannte im gesonderten Test `eingebaute_fachwahl` die reine Frage zur Planreife und eine freie Geschossangabe zum Fensterauftrag. Start 12,15 s, erste Zuordnung 31,95 s, Folgefrage 17,83 s auf derselben Instanz mit 245 wiederverwendeten Token. Gesamt 63,53 s. Für einen direkten Dialog bleibt das langsam. Keine externe Anfrage. ChatGPT wurde nur bis zur Freigabe geprüft.

81 Fachaufträge sind registriert. Die Prüfung deckt ausgewählte Abläufe ab. Beliebige fachübergreifende Aufträge und grafische Vergleiche für alle Fachkarten sind offen. Keine Prüfung mit realen Projekten, Konten oder Kosten.
