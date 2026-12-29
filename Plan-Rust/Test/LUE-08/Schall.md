# LUE-08 · Schall im Luftnetz

Stand 29. Dezember 2026 · Paket LUE-08 · nur synthetische Daten

> **Prüfstand:** Programm und Tests übersetzen ohne Fehler, auch ohne Warnung im neuen Code. Die Tests sind noch nicht ausgeführt, das Prüfbild ist nicht aufgenommen. Die unabhängige fachliche Gegenprobe steht aus.

## Umfang

Zwei getrennte Schallwege, je Oktavband von 63 bis 8000 Hz:

- vom Gerät über Kanal, Formstück und Schalldämpfer bis in den Raum
- von einem Raum über das Kanalnetz in einen anderen Raum

Schallleistung, Dämpfung und Strömungsgeräusch kommen vom Hersteller. Absorptionsfläche, zulässiger Pegel und geforderte Pegeldifferenz kommen aus dem Projekt. Das Programm enthält keine Tabellenwerte. Die Angaben stehen in `book.lueftung.kanaele.schall`. Das Feld fehlt in der Datei, solange es leer ist.

## Verfahren

| Schritt | Rechnung |
| --- | --- |
| Kanal und Bauteil | L = L_davor − Teilung − D' · l − D, danach Strömungsgeräusch energetisch addieren |
| Aufteilung am Knoten | 10 · lg(Σ A / A_j) über alle Strecken außer der ankommenden |
| Pegel am Hörort | L_p = L_W + 10 · lg(Q / (4πr²) + 4 / A) |
| Eintritt aus dem Raum | L_W = L_p + 10 · lg S − 6 |
| Raum | Energetische Summe aller Auslässe aus allen Strängen, danach A-Bewertung |
| Pegeldifferenz | −10 · lg Σ 10^(−D/10) über alle Wege |

Quellen: Aufteilung nach McGill AirFlow, Duct System Design Guide 2003, Gl. 8.1 und 8.2. Raumpegel nach J. Behrens, IKZ-Fachplaner 7/2006, Formel 1. Eintritt aus dem Raum nach Klimapedia AE008, Gl. 8.7 bis 8.10. A-Bewertung nach der Formel aus IEC 61672-1 bei den genauen Bandmitten.

Offen bleibt ein Band, wenn der Hersteller dafür nichts angibt. Der A-bewertete Pegel braucht alle acht Bänder. Schallleistung und Strömungsgeräusch gelten nur für die angegebene Luftmenge. Ohne Quelle bleibt das Ergebnis offen. Fehlen einem Strang im Raum die Schallangaben, bleibt der ganze Raum offen.

## Handrechnung

Abzweig mit zwei Auslässen, 180 m³/h, Querschnitte 0,025, 0,01 und 0,015 m². Die Werte entstanden vor dem Programm in Python und wurden nicht angepasst. Alle Eingaben stehen in `kanaele/tests/schall.rs`.

| Hz | Pegel Arbeiten dB | Pegel Gäste dB | Differenz Arbeiten → Gäste dB | Gäste → Arbeiten dB |
| ---: | ---: | ---: | ---: | ---: |
| 63 | 38,975 | 41,500 | 66,960 | 63,369 |
| 125 | 40,773 | 43,867 | 57,471 | 54,339 |
| 250 | 36,748 | 39,390 | 47,479 | 44,680 |
| 500 | 30,953 | 32,379 | 40,671 | 38,330 |
| 1000 | 26,624 | 26,701 | 36,468 | 34,291 |
| 2000 | 24,285 | 24,575 | 34,790 | 32,749 |
| 4000 | 24,387 | 24,794 | 34,790 | 32,749 |
| 8000 | 22,705 | 23,249 | 35,090 | 33,163 |

A-bewertet: Arbeiten 34,553 dB(A), Gäste 36,054 dB(A). Teilung am Abzweig: 3,979 und 2,218 dB vom Gerät, 4,260 und 5,441 dB zwischen den Zweigen.

## Bedienung

Im Fenster „Kanäle und Formteile“ die Ansicht „Schall“ wählen. Je Spektrum acht Werte mit Strichpunkt eingeben, ein Strich lässt ein Band offen. Fenster und KI-Agent nutzen denselben Auftrag `schall` mit `angabe.art`. Vorschau, Übernahme und Rücknahme laufen wie bei den Kanälen.

## Tests

12 Tests in `lueftung::kanaele::tests::schall`: beide Abnahmen, Gegenrechnung mit Schallleistungen in Watt, fehlende Herstellerwerte, Quelle und Luftmenge, Grenzwert, zwei Stränge im Raum, Umlenkung, unpassende Aufträge, Lesen der Spektren, Auftrag des Agenten mit Speichern und Rücknahme, Eingabe mit Maus und Tastatur.

Prüfbild: `Schall-Luftnetz` am Ende der Technikbilder.

## Grenzen

- Vorbemessung, kein Nachweis.
- Abstrahlung durch die Kanalwand fehlt.
- Die Mündungsreflexion gehört in die eingegebene Dämpfung des Auslasses. Eine Formel dafür ist nicht belegt und nicht enthalten.
- Dämpfungen gelten in beiden Richtungen gleich. Das ist eine Annahme.
- Am Abzweig rechnet nur die Aufteilung nach Querschnitt. Zusätzliche Umlenkdämpfung nur als eingegebenes Teil.
- Keine bewertete Einzahlangabe zwischen Räumen, keine Raumakustik.
- Formteile ohne Strömungsgeräusch rechnen mit Hinweis weiter, Schalldämpfer und Auslässe nicht.

## Änderungen an gemeinsamen Dateien

`src/rechnung/mod.rs`: Einheiten dB, dB/m und dB(A). `src/fensterprobe/technikbild.rs`: ein Prüfbild.
