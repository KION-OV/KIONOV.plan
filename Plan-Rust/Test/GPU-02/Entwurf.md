# Wiederkehrende Bauteile im 3D-Fenster

Bei einer Fassade mit zehntausend Fenstern möchte ich genau ein Fenster finden, ändern und dabei im gleichen Maßstab weiterarbeiten. Ich will weder den Instanzmodus einschalten noch vor dem Drehen ein neues Modell erzeugen müssen.

## Was man sieht

Die bisherige 3D-Ansicht und die Auswahl bleiben bestehen. Der Typ erhält kein neues Bedienpanel. Ein Klick in eine Öffnung oder auf ein technisches Symbol muss die betreffende Instanz im richtigen Geschoss treffen, auch wenn benachbarte Elemente genau gleich aussehen. Die Auswahl ist in Petrol markiert. Verdeckungen und feinere Bauteildetails werden mit dem vorhandenen Kameramodell ermittelt. Der Nutzer bearbeitet weiterhin die exakte CAD-Geometrie.

Im Programm liegt für einen häufig wiederkehrenden Aufbau ein gemeinsames Netz vor. Der einzelne Einbau hat eine eindeutige Kennung, Orientierung und Lage. Unübliche Geometrie, lokale Änderungen, geneigte Anschlüsse und seltene Varianten dürfen ohne Informationsverlust ihren eigenen Zeichnungsweg behalten. Beim Wechsel in die bisherige Darstellung oder beim Öffnen eines früher gespeicherten Projekts müssen Öffnungen, Türflügel und technische Symbole an denselben Stellen bleiben.

## Prüfung

1. An einem identischen Projekt zweimal aus derselben Kamera rendern, einmal mit einzelnen Bauteilkörpern und einmal mit typisierten Netzen. Relevante Unterschiede in den Pixeln auswerten. Auch geneigte Wände, wechselnde Geschossbezüge und sehr kleine Einzelteile prüfen.
2. Mindestens 100.000 wiederkehrende Bauteile anlegen. Neue Puffer einschließlich der Transformationen und Indizes den bisherigen Puffern gegenüberstellen. Uploads beim Drehen, Bildzeit und Rechenspeicher getrennt protokollieren.
3. Aus verschiedenen Ansichten eine einzelne Instanz treffen und lokal verändern. Die übrigen Instanzen und die exakten Daten dürfen sich nicht ändern. Im Wohnhaus einen abweichenden Wandanschluss beibehalten. Die Schaltflächen für Fokus und Geschosswechsel bleiben bei der kleinsten vorgesehenen Fenstergröße erreichbar.
4. Zum Schluss das gespeicherte Vorschaubild prüfen, inklusive beschädigter Einträge und Wiederherstellung aus dem eigentlichen Modell. Eine für die Darstellung vereinfachte Form darf nie Quelle für Maße oder Mengen werden.

Die aktuelle Bibliothek der Fachbauteile umfasst Öffnungen und technische Symbole. Möbel sind als eigenes, wiederverwendbares Testnetz zu erproben. Ihre CAD-Bibliothek mit Platzierwerkzeug und Typverwaltung gehört zur Familienplanung.
