# RECH-01 · Rechenstand im PLAN-Projekt

31. Dezember 2026 · Lokale Prüfung auf Basis von PLAN 0.10.0 · 33 gezielte Tests bestanden

Unter **Analyse → Rechenstand** zeigen die gespeicherten Läufe Eingaben, Quellen, Einheiten, Methode, Regelstand, Ergebnisse und Ursachen. Nach „Berechnen“ und „Übernehmen“ kann eine Person einen gültigen Lauf mit Datum und Begründung freigeben. Die aktive Auswahl folgt der Rücknahme. Das Archiv bleibt im Projekt erhalten.

## Fenster 21 im Referenzhaus

- Energie A mit „Ada Prüfbeispiel (fiktiv)“ am 31.12.2026 freigegeben. Begründung „Nur Softwareprobe am synthetischen Fenster, kein Fachnachweis“. Speichern, Schließen und Öffnen erhielten den Beleg. Ein neuer Planindex allein änderte die Ergebnisse nicht.
- Rohbaubreite von 2,00 auf 2,20 m geändert. Die Handrechnung ergibt bei 1,58 m Höhe 0,20 × 1,58 = 0,316 m² mehr Fenster und ebenso viel weniger Wand. Sturz und Fensterbank ergeben 2 × 0,20 = 0,40 m zusätzliche Anschlusslänge. Alle drei Differenzen stimmten mit der Neuberechnung überein.
- Sieben Schritte wurden veraltet. Betroffen waren Transmission, beide Varianten und Energiewerte, Öffnungsanschlüsse und Anschlusssumme. Gradstunden und die beiden übrigen Anschlussgruppen blieben gültig. Der Link zum Fenster war in egui bei 720 × 720, 1280 × 720 und 1440 × 900 sichtbar. Der Klick bei 1440 × 900 wählte Fenster 21 aus.
- Rücknahme, Wiederholung und erneutes Öffnen erhielten die Zuordnung auch beim veralteten Stand. Der neue Lauf hatte keine Freigabe. Der ursprüngliche Lauf ließ sich aus dem Archiv bitgenau wiederholen.

## Datei und Fachübergabe

Die native Altdatei mit acht Wänden, drei Türen und zwei Fenstern wurde unter neuem Namen gespeichert und erneut geöffnet. Modell und Zuordnungen blieben gleich, das Archiv leer und die Quelle bytegleich. Geprüft wurden auch die alte JSON-Studie, der Erhalt einer unbekannten Fassung bei gesperrter Berechnung sowie die Rückkehr zum letzten gültigen Stand nach einem Schreibfehler.

Ein synthetischer Fachlauf mit Quelle und allen sechs Krafteinheiten überstand den Dateirundlauf. Ein anderer Index behielt den Originalbeleg. Fremdprojekt, veränderter Wert bei gleicher Kennung, fehlende Quelle und die Schreibweise kN/m2 wurden abgewiesen. Der KI-Agent darf die Prüfung priorisieren und keine Freigabe eintragen.

Die Prüfung nutzte die PLAN-Dateioperationen und egui im Testprozess. Sie umfasst weder eine Fachfreigabe noch einen nativen Desktop-Durchlauf, den parallelen Tragwerkszweig oder den Gesamttest.
