# Freie Geschosse und dauerhafte Bezüge

**Prüfstand 0.9.7 · Windows · synthetische Projekte**

Im [Wohnhaus](../Wohnhaus/Lesen.md) über **3D → + Geschoss → Geschosse anordnen …** ein Geschoss unter dem 1. UG einfügen. Als Plattenvorlage EG wählen, „Tiefkeller“ und 2,450 m lichte Höhe eintragen. Erste Ansicht (`../Fenster/0.9.7/720/Geschosse.png`, lokal) und Änderungen vor der Übernahme (`../Fenster/0.9.7/720/Hoehenfolge.png`, lokal) zeigen denselben Fall. Die Eingabe legt eine neue Ebene mit eigener Platte und leerer Zeichnung an. Eine Kopie des Grundrisses ist eine getrennte Fachentscheidung.

## Was erhalten bleibt

- Der neue Fertigfußboden liegt bei −5,660 m. Das bisherige 1. UG bleibt bei −2,880 m, EG bei ±0,000 m, 1. OG bei +3,330 m. Gründung, Bodenplatte und Abdichtung sind fachlich neu zu prüfen.
- 16 Raumstempel und 72 Technikpunkte wechseln die interne Position in der Geschossliste. Beide Treppen bleiben am jeweiligen Geschosspaar. Keller und Erdgeschoss behalten Bauteile, Schichten, IFC-Kennungen und Bezugsebenen. Die Reihenfolge hat sich geändert, die physische Lage dieser Bestandsobjekte ist gleich geblieben.
- Auf **Änderungen prüfen** folgen Zurück, Verwerfen oder eine benannte Übernahme. Erst nach der Übernahme ist der neue Stand aktiv. Strg+Z nimmt die Operation einschließlich der Bezüge zurück.
- Beim Umordnen einer weiteren Datei mit zwölf Geschossen folgt die Zeichnung von Position 9 nach 2 und nach dem Löschen des davorliegenden Geschosses nach 1. Projektdatei und lokale Datenbank lassen sich mit denselben Kennungen öffnen. Anschließend stellen zwei Rücknahmen beide Vorstufen wieder her.
- 28 gemischte Einfügungen, Löschungen und Verschiebungen werden jeweils gegen eine separat geführte Liste von Kennungen und Zeichnungen geprüft. Alte Kennungen werden beim Einfügen nicht erneut vergeben. Das Planbuch folgt seinem Geschoss auch oberhalb der früheren Grenze von acht Geschossen.

[Modelltests](../../src/stapel/tests.rs), [Identitäten](../../src/identitaet.rs), [Planbuch](../../src/planbuch.rs) und [Bedienproben mit Zeigerereignissen](../../src/ausgabetest.rs) enthalten die reproduzierbaren Fälle. Die Bedienproben laufen mit 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 Punkten. Zu den zusätzlichen Windows-Prüfungen zählen 100 % (`../Fenster/0.9.7/1440-100/Hoehenfolge.png`, lokal) und 150 % (`../Fenster/0.9.7/720-150/Hoehenfolge.png`, lokal) im egui-Fenster. Die Skalierung des Betriebssystems blieb unverändert.

## Grenzen

Ein Geschossstapel kann bis zu 512 Ebenen tragen. Die Bauwerksstruktur unter **Projekt** ordnet Gebäuden, Gebäudeteilen und Zonen eigene Schlüssel und Zuordnungen zu. Räumlich unabhängige Geschossstapel je Teilgebäude und vollständig frei geneigte Geschosse bleiben spätere Erweiterungen. Das Löschen des Bezugsgeschosses, ein Bruch von Treppenbezügen, gesperrte Anker und eine überholte Vorschau scheitern vor einer Veränderung. Die Prüfung umfasst die Modellzuordnung. Eine fachliche Neuberechnung der gesamten Gebäudetechnik steht aus.
