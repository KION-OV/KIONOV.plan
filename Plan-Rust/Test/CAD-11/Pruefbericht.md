# CAD-11 · Zweiflügelige Fenster im Wohnhaus

**Ergebnis für 0.9.9**  Der Test mit zwei getrennten Projekten, einem lokalen Vorlagenordner und zwei Versionen derselben Fensterfamilie ist bestanden. Beide Häuser enthalten die verwendeten Parameter vollständig. Die Freigabe bezieht sich auf den Entwurfsablauf. Vom Hersteller bestätigte Flügelgrößen, Beschläge und Anschlussdetails stehen aus.

Übungsprojekt öffnen (`../../KIONOV-Fenster.cmd`, lokal) · [So arbeitest du am Fenster](Fensterfamilien.md) · Änderungen prüfen (`Familien-4/1440-100-Familienpruefung.png`, lokal)

## Was sich am Haus geändert hat

Die lokale KI erhielt eine frei formulierte Anweisung mit drei Angaben in unterschiedlichen Einheiten. Sie ordnete die Stulpbreite von 10 cm, die Rahmenbreite von 7,5 cm und den linken Glasanteil von 55 % dem Fenster zu. Die Geometrie wurde lokal berechnet. Die Eingabe von Hand ergab denselben Vorschlag. Vor der Übernahme änderte der automatisierte Ablauf den Stulp auf 106 mm. Der zweite Stand verwendet 72 mm Rahmen, 118 mm Stulp und 57,5 % links. Fenster 124 folgt dem jeweiligen Typmaß. Am Fenster 125 bleiben abweichende Maße und eine Montagefuge von 19 mm erhalten.

| Stand | Fenster | Rohbaubreite | Glasfläche |
| --- | ---: | ---: | ---: |
| Haus A mit Version 1 (`0.9.9-Lokal-02/Haus-A.png`, lokal) | 124 | 1.750 mm | 2,066820 m² |
| Haus A | 125 | 2.800 mm | 3,488352 m² |
| Haus B mit Version 2 (`0.9.9-Lokal-02/Haus-B2.png`, lokal) | 124 | 1.680 mm | 1,968328 m² |
| Haus B | 125 | 2.800 mm | 3,495000 m² |

Das Laden und Speichern der Bürovorlage lässt das Projekt unverändert. Die Änderung in B ließ sich zurücknehmen und wiederholen. A behielt auch bei fehlender und bei beschädigter Vorlage seine eigene Version. Die Ausgangsdaten der zweiten KI-Probe (`0.9.9-Lokal-02/Schritte.json`, lokal) enthalten den Auftrag, die Zuordnung, den manuellen Vergleich und die abgefangenen Konflikte. Der Modellaufruf auf dem lokalen Rechner dauerte 68,01 s. Die frühere Probe brauchte 97,33 s. Diese beiden Einzelwerte sagen wenig über die Dauer bei anderer Auslastung aus.

## Unabhängige Kontrolle

- Ein [separates Prüfskript](Pruefen.py) liest die SQLite-Dateien mit zwei und fünf Revisionen, die Vorlagen, Fensterlisten, SVG, DXF und IFC4. Es vergleicht die Glasflächen mit der Rechnung aus Rahmenbreite, Fuge, Öffnungsmaß und Stulp. Der IFC-Test umfasst die EXPRESS-Prüfung. Manueller Fall (`0.9.9-Familie-02/Kontrolle.json`, lokal) und lokales Modell (`0.9.9-Lokal-02/Kontrolle.json`, lokal) bestanden.
- Die Freigabe zeigt die von Hand korrigierten Werte. Eine zunächst falsch als abgelöst bezeichnete Vorauswahl wurde vor dem optimierten Lauf berichtigt. Bisher (`Familien-4/1440-100-Familienvergleich.png`, lokal) sperrt die Übernahme. Bei einer Obergrenze von 2.620 mm meldet die Fehleransicht (`Familien-4/1280-Fensterfehler.png`, lokal) die betroffene Öffnung mit 2.800 mm. Diese beiden Zustände haben jeweils eine eigene Bildprüfung.
- Im optimierten Windows-Lauf bestanden 722 Anwendungstests, 46 Aufmaßtests, 50 Geometrietests und 12 Bildtests. Die Fenstertests verwenden die reale Anwendung bei 720 × 640, 1.024 × 620, 1.280 × 720 und 1.440 × 900 in sieben Größen- und Skalierungskombinationen. Alle 172 Ansichten haben eindeutige Namen. 1.204 Aufnahmen (`Familien-4/AlleFenster.json`, lokal) wurden auf Größe, Aktualität und Dateistruktur geprüft. 84 zusätzliche Inhaltsprüfungen (`Familien-4/Fensterkontrolle.json`, lokal) betreffen das Familienfenster. Der erste Lauf bei 1.440 × 900 mit 125 % endete nach der letzten Aufnahme mit dem Windows-Code 0xC0000409. Die Wiederholung mit Fehlerprotokoll endete regulär. Die Ursache des ersten Abbruchs ist offen.

## Lokaler Einstieg

Die Startdatei (`../../KIONOV-Fenster.cmd`, lokal) öffnete im Test die eigene Übungskopie von Haus A. Windows meldete ein reagierendes Fenster, die Anwendung bestätigte den Projektpfad. Die Startdatei verwendet KIONOV-plan-0.9.9-Fensterfamilien.exe mit SHA-256 `AB66D3A0566A1B68E4001BB9216CA6622844739CF4C028B085345E0822732D2F`. Die Kopie hatte beim ersten Öffnen die Prüfsumme `D8504BFDFC9543C7C95BF1099ACD3EBFD7A8827C6E756E8409CE78BF409E9697`. Das Renderfenster ist auch aus dieser Fassung über die Suche erreichbar. Ein echter ChatGPT-Auftrag, Diktat mit Mikrofon sowie Linux und Grat wurden für diesen Stand nicht geprüft.
