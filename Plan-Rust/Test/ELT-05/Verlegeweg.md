# ELT-05 · Leitung und Verlegeweg

Bericht vom 23. Dezember 2026. Code und Tests sind geschrieben, noch nicht übersetzt und noch nicht ausgeführt. Die Zahlen unten sind Sollwerte aus der Handrechnung und keine Testergebnisse. Das Paket baut auf [ELT-04](../ELT-04/Verteilung.md) auf. Dessen 15 Tests sind vor dieser Erweiterung gelaufen und müssen erneut laufen.

## Umfang

Für jeden Stromkreis entsteht aus dem vorhandenen Leitungsnetz ein Verlegeweg mit Länge. Steigstrecken zwischen Geschossen sind enthalten und getrennt ausgewiesen.

- **Weg.** Er folgt den gezeichneten Strecken vom Verbraucher zurück zur Zentrale des Verteilers. Das Programm ergänzt keine Verbindung.
- **Angaben zur Leitung.** Leitungstyp, Querschnitt in mm² und Verlegeart sind Eingaben je Stromkreis, jeweils mit Quelle und Stand. Das Programm schlägt keinen Wert vor und prüft nicht, ob er zur Last passt.
- **Offene Stellen.** Unterbrochene, mehrdeutige und nicht zugeordnete Wege stehen mit Geschoss, Raum, Koordinaten und Höhe in einer Liste. Von dort führt ein Sprung zum Punkt oder zur Strecke im Leitungsnetz.
- **Vorschau und Rücknahme.** Oberfläche und Agent nutzen dieselben Vorgänge `leitungstyp_setzen`, `querschnitt_setzen` und `verlegeart_setzen`. „Übernehmen“ schreibt einen Schritt, den Strg+Z zurücknimmt.
- **Speicherung.** Die Angaben liegen beim Stromkreis in der Elektroverteilung. Längen werden nicht gespeichert, sondern beim Öffnen neu gebildet. Dateien ohne Leitungsangaben behalten ihre bisherige Form.

Im Bereich „Verbraucher und Verteilung“ gibt es dafür die Ansicht „Leitungen“.

## Rechenweg

| Größe | Formel |
|---|---|
| Strecke | l = √(waagerecht² + Höhenunterschied²) |
| Länge des Stromkreises | Σ l aller Strecken seiner Wege, jede Strecke einmal |
| Steigstrecke | Σ l der Strecken, deren Enden in verschiedenen Geschossen liegen |
| Längster Weg | größte Summe vom Verteiler bis zu einem Verbraucher |

Ein Höhenunterschied innerhalb eines Geschosses zählt zur Länge, aber nicht zur Steigstrecke. Nutzen mehrere Stromkreise dieselbe Trasse, zählt sie bei jedem Stromkreis. Die Summe des Leitungsnetzes zählt jede Strecke einmal.

Die Längen haben einen eigenen Rechenstand nach [RECH-01](../RECH-01/Rechenstand.md). Eine geänderte Phase oder Leistung lässt sie gültig. Je Stromkreis gibt es einen Schritt `leitung_…`, dazu den Schritt `leitungsnetz`.

- **Eingaben:** Maße jeder Strecke mit Prüfsumme der Geometrie, Leitungsangaben mit Quelle und Stand, offene Verbraucher mit Grund.
- **Zwischenwerte:** Länge jeder Strecke, Weg zu jedem Verbraucher und Querschnitt.
- **Einheiten:** `m`, `1` und `mm²`. Die Einheit `mm²` ist neu in `EINHEITEN` in [`src/rechnung/mod.rs`](../../src/rechnung/mod.rs).

Ein Stromkreis gilt als vollständig, wenn alle seine Verbraucher einen Weg haben und die drei Leitungsangaben belegt sind. Sonst bleibt er ungeklärt.

## Handliste Wohnhaus

Das synthetische Wohnhaus hat die Zentrale im UG bei (6,12 | 2,50), Höhe 1,60 m. In jedem Geschoss liegt ein Steigpunkt bei (6,12 | 1,58), Höhe 2,28 m. Die Leuchten hängen auf derselben Höhe.

| Abschnitt | Rechnung | Länge |
|---|---|---:|
| Zentrale bis Steigpunkt UG | √(0,92² + 0,68²) | 1,144 m |
| Steigstrecke UG bis EG | 2,55 + 0,33 | 2,880 m |
| Steigstrecke EG bis OG | 3,00 + 0,33 | 3,330 m |
| Leuchte bei (2,80 \| 1,625) | √(3,32² + 0,045²) | 3,320 m |
| Leuchte bei (1,80 \| 6,375) | √(4,32² + 4,795²) | 6,454 m |
| Leuchte bei (5,40 \| 6,375) | √(0,72² + 4,795²) | 4,849 m |
| Leuchte bei (9,60 \| 6,375), UG und OG | √(3,48² + 4,795²) | 5,925 m |
| Leuchte bei (11,24 \| 6,375), nur EG | √(5,12² + 4,795²) | 7,015 m |
| Leuchte bei (14,00 \| 5,00), nur EG | √(7,88² + 3,42²) | 8,590 m |

0,33 m ist der Deckenaufbau aus 0,22 m Rohdecke und 0,11 m Bodenaufbau.

| Stromkreis | im Geschoss | Steigstrecke | Länge | Längster Weg |
|---|---:|---:|---:|---:|
| E-01 Licht UG | 21,692 m | 0,000 m | 21,692 m | 7,598 m |
| E-02 Licht EG | 31,372 m | 2,880 m | 34,252 m | 12,614 m |
| E-03 Licht OG | 21,692 m | 6,210 m | 27,902 m | 13,808 m |

Das Leitungsnetz hat 16 Strecken mit zusammen 78,678 m. Die Stromkreise ergeben 83,846 m. Der Unterschied von 5,168 m entsteht, weil die Zuleitung in drei und die Steigstrecke bis EG in zwei Stromkreisen liegt: 2 · 1,144 + 2,880.

**Unabhängige Gegenrechnung.** Der Test liest die Leuchten aus der Zeichnung und die Höhen aus dem Geschossaufbau. Er rechnet mit ganzzahligen Koordinaten in mm und benutzt weder das Leitungsnetz noch die Rechenschritte des Moduls. Nur die Lage von Zentrale und Steigpunkt steht als Zahl im Test.

## Prüffälle

Die 13 neuen Tests stehen in [`src/elektro/wegtests.rs`](../../src/elektro/wegtests.rs). Alle sind geschrieben, noch nicht ausgeführt.

| Fall | Sollwert oder Erwartung |
|---|---|
| Handliste mit drei Stromkreisen | Werte der Tabellen oben, Abweichung nur durch Rundung auf 1 mm |
| Gegenrechnung aus Zeichnung und Geschossaufbau | gleiche Länge auf 10⁻⁹ m |
| Grenzfall: senkrecht vom UG ins OG | 6,210 m, vollständig Steigstrecke |
| Strecke im Geschoss mit 6 m und 8 m | 10,000 m, keine Steigstrecke |
| Schräge Steigstrecke, 3,84 m waagerecht und 2,88 m hoch | 4,800 m |
| Steigstrecke UG bis EG entfernt | UG vollständig, EG und OG offen, Abbruch am Steigpunkt im EG mit Koordinaten |
| Zwei Zuleitungen, Ring, fremde Zentrale, falsche Richtung, loser Punkt | je ein Befund mit Ort, Länge 0 m und ungeklärt |
| Offenes Ende, Verteiler ohne Zentrale, Punkt ohne Geschoss | benannt, ohne gültiges Geschoss keine Länge |
| Verbraucher ohne Netzpunkt oder ohne Objekt | benannt, Sprung zum Bauteil, soweit vorhanden |
| Leitungsangaben ohne Quelle, Querschnitt 0, negativ oder keine Zahl | abgelehnt |
| Phase geändert | keine Länge neu gerechnet |
| Leitungstyp geändert, Steigstrecke entfernt | nur betroffene Schritte neu, früherer Lauf wiederholbar |
| Speichern, Laden, Verteilung ohne Leitungsangaben | gleiche Angaben und Längen, alte Form lesbar |
| Vorschlag des Agenten, Übernahme, Rücknahme, Wiederherstellung | ein Schritt im Verlauf |
| Sprung zur Strecke und von der offenen Stelle zum Netzpunkt | richtige Auswahl im Leitungsnetz |
| Oberfläche bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 | Ansichten, Stromkreis und Länge sichtbar |

## Grenzen

- Keine Bemessung. Strombelastbarkeit, Spannungsfall, Häufung, Schutzorgane und Verlegebedingungen werden nicht geprüft.
- Die Länge folgt den geraden Strecken des Leitungsnetzes. Zuschläge für Anschluss, Reserve, Biegung und Verschnitt fehlen.
- Je Stromkreis gilt eine verzweigte Leitung. Wer jeden Verbraucher einzeln ab Verteiler anfährt, braucht die Summe der Einzelwege. Die Einzelwege stehen im Rechenlauf.
- Je Stromkreis gibt es einen Leitungstyp, einen Querschnitt und eine Verlegeart. Ein Wechsel innerhalb des Wegs lässt sich noch nicht abbilden.
- Quellen werden gespeichert, aber nicht inhaltlich geprüft. Das Ergebnis ist ein Entwurfswert und keine fachliche Freigabe.
- Der Laufverlauf besteht nur während der Sitzung.

## Offene Punkte

1. Übersetzen, alle Tests aus ELT-04 und ELT-05 ausführen und die Ansicht „Leitungen“ im Fenster ansehen.
2. Zuleitungen zwischen zwei Verteilern haben noch keinen eigenen Eintrag. Ihre Strecken erscheinen als nicht zugeordnet.
3. Leitungsliste als Ausgabe.
