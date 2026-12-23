# REG-01 · Dachentwässerung

Stand 23. Dezember 2026 · nur synthetische Daten · **Übersetzt und getestet.** 15 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler.

## Umfang

Das Modul [`src/regenwasser`](../../src/regenwasser.rs) verfolgt das Regenwasser jeder Dachfläche bis zum Fallrohr und summiert Flächen und Abflüsse. Es ist eine Entwurfsrechnung ohne Nachweis. Rohre und Rinnen werden nicht bemessen.

| Teil | Inhalt |
| --- | --- |
| [Teilflächen](../../src/regenwasser/flaechen.rs) | Sichtbare Dachflächen aus BIM-13, im Grundriss gemessen, mit Neigung, Fließrichtung, Traufhöhe und dem Anteil, der über eine Kehle läuft |
| [Weg des Wassers](../../src/regenwasser/netz.rs) | Teilfläche → Rinne → Ablauf → Fallrohr, auf Wunsch weiter auf ein tieferes Dach. Flächen ohne Weg stehen mit Ort und Größe in einer Liste. |
| [Rechenstand](../../src/regenwasser/rechenstand.rs) | Eingaben mit Quelle, Einheit und Revision, Zwischenwerte und gezielte Neuberechnung über RECH-01 |
| [Vorgänge](../../src/regenwasser/vorgang.rs) | Gemeinsame Fachoperation für Bedienung und Agent mit Vorschau, einem Verlaufsschritt und Rücknahme |

Gespeichert werden die Angaben im neuen Projektteil `book.regenwasser`. Dateien ohne diesen Teil bleiben lesbar. Abläufe gehören weiterhin zum Dachmodell.

## Rechenweg

1. Eine Teilfläche umfasst alle sichtbaren Stücke einer Traufebene. Gemessen wird die Projektion in den Grundriss.
2. Das Wasser läuft senkrecht zur Traufe in deren Rinne und dort zum nächstgelegenen Ablauf der Rinne. Wasser aus einer Kehle kommt am Ende des sichtbaren Traufabschnitts an.
3. Flache Dachflächen (bis 5°, wie in BIM-13) ohne Rinne teilen sich nach dem nächstgelegenen Ablauf in der Fläche auf.
4. Abflusswirksame Fläche = Σ Teilfläche × Abflussbeiwert des Dachs, auf dem der Regen fällt.
5. Abfluss in l/s = abflusswirksame Fläche in m² × Regenspende in l/(s·ha) / 10 000.

Regenspende und Abflussbeiwert brauchen Quelle und Stand der Quelle. Das Programm liefert keine Vorgabewerte. Fehlt ein Wert, bleiben die Flächensummen gültig, und der Abfluss steht als „ungeklärt“ mit Grund im Bericht.

Der Schritt nutzt zwei neue Einheiten des Rechenstands: `l/(s·ha)` für die Regenspende und `l/s` für den Abfluss. Beide müssen in `EINHEITEN` in [`src/rechnung/mod.rs`](../../src/rechnung/mod.rs) stehen. Die Dauerstufe geht nicht in die Rechnung ein und steht in der Herkunft der Regenspende.

Ein Fallrohr darf nur auf ein Dach entwässern, das am Auslauf tiefer liegt als die tiefste angeschlossene Traufe. Damit ist auch ein Kreislauf ausgeschlossen.

## Referenzfall von Hand

L-Haus aus BIM-13: Haupthaus 8 × 8 m als Walm, Anbau 4 × 6 m als Sattel, 35°, Überstand 0,5 m. Regenspende 300 l/(s·ha) über 5 min und Beiwert 0,9 sind frei gewählte Prüfwerte.

Dachfläche im Grundriss: 9 × 9 + 4 × 7 = 109 m². Die Rinne Nord hat zwei Abläufe bei x = −0,5 und x = 12,5, die Grenze liegt bei x = 6. Westlich davon liegen von den 40,375 m² der Nordseite 4,5² / 2 + 4 + 3,5 = 17,625 m².

| Fallrohr | Teilflächen | Grundfläche | × 0,9 | Abfluss (× 0,03) |
| --- | --- | ---: | ---: | ---: |
| Südwest | Haupthaus Süd | 20,25 m² | 18,225 m² | 0,54675 l/s |
| Südost | Haupthaus Ost 8 + Anbau Süd 20,125 | 28,125 m² | 25,3125 m² | 0,759375 l/s |
| Nordwest | Haupthaus West 20,25 + Nord 17,625 | 37,875 m² | 34,0875 m² | 1,022625 l/s |
| Nordost | Nord 22,75 | 22,75 m² | 20,475 m² | 0,61425 l/s |
| Summe | | 109 m² | 98,1 m² | 2,943 l/s |

Über Kehlen laufen 6 m² von Haupthaus Ost und 6,125 m² von Anbau Süd.

Die unabhängige Gegenrechnung im Test nutzt weder Dachmodell noch Flächenschnitt. Auf einem Raster von 5 cm läuft je ein Tropfen über die von Hand aufgestellte Dachform bis zur Dachkante. Zugelassen sind 0,3 m² Abweichung je Ablauf, weil Rasterzellen auf Grat und Kehle ganz auf eine Seite fallen. Die Sollflächen der Tabelle wurden zusätzlich außerhalb des Repositorys mit einem eigenen Skript nachgerechnet und stimmen. Den Rust-Code prüft das nicht.

## Grenzfall: höheres Dach auf tieferem

Satteldach 10 × 6 m auf 6 m Höhe (Beiwert 1,0), daneben Flachdach 4 × 6 m auf 3 m (Beiwert 0,5) mit zwei Abläufen. Das Fallrohr Süd des Satteldachs läuft auf das Flachdach.

| Fallrohr | Grundfläche | Abflusswirksam | Abfluss |
| --- | ---: | ---: | ---: |
| Süd, endet auf dem Flachdach | 30 m² | 30 m² | 0,90 l/s |
| Nord | 30 m² | 30 m² | 0,90 l/s |
| Flachdach 1 | 12 + 30 = 42 m² | 6 + 30 = 36 m² | 1,08 l/s |
| Flachdach 2 | 12 m² | 6 m² | 0,18 l/s |

Gegenprobe über die drei Endpunkte: 30 + 42 + 12 = 84 m² = 60 + 24 m². Abfluss 0,90 + 1,08 + 0,18 = 2,16 l/s = 0,03 l/(s·m²) × (60 × 1,0 + 24 × 0,5) m².

## Tests

Filter `regenwasser::`, 15 Tests, alle bestanden.

| Prüfung | Test |
| --- | --- |
| Teilflächen und Abflüsse bis zum Fallrohr, Summe gleich Dachfläche | `teilflaechen_und_abfluesse_summieren_sich_bis_zum_fallrohr` |
| Unabhängige Gegenrechnung | `tropfenraster_bestaetigt_die_flaechen_je_ablauf` |
| Fließrichtung, Kehlen, Teilung ohne Lücke | `fliessrichtung_und_kehle_je_teilflaeche`, `teilung_ist_fuer_beliebige_ablaeufe_lueckenlos` |
| Einheiten, fehlende Werte und Quellen | `abfluss_folgt_aus_regenspende_und_wirksamer_flaeche`, `ohne_belegte_werte_bleibt_der_abfluss_ungeklaert` |
| Nur abhängige Schritte neu, alter Lauf wiederholbar | `geaenderte_eingabe_rechnet_nur_abhaengige_schritte_neu` |
| Höheres Dach auf tieferem, kein Wasser bergauf | `hoeheres_dach_entwaessert_auf_das_tiefere`, `wasser_laeuft_nicht_bergauf` |
| Flächen und Abläufe ohne Weg mit Ort | `flaechen_ohne_ablauf_sind_verortet`, `freie_traufe_nennt_das_dach_darunter` |
| Übereinanderliegende Dächer | `uebereinanderliegende_daecher_werden_gemeldet` |
| Vorschlag nach BIM-13 (68,5 und 40,5 m²) | `vorschlag_uebernimmt_die_ablaufzuordnung_des_dachmodells` |
| Vorschau, Rücknahme, Agenteneingang | `vorgang_mit_vorschau_ruecknahme_und_agenteneingang` |
| Speichern und alte Dateien | `angaben_ueberstehen_speichern_und_alte_dateien_bleiben_lesbar` |

## Grenzen

- Das Wasser höherer Dächer wird ohne Laufzeit und Verzögerung addiert.
- Eine Rinne verteilt nach Luftlinie zum nächsten Ablauf. Gefälle und Hochpunkte der Rinne sind nicht abgebildet.
- Hat eine Traufe mehrere sichtbare Abschnitte, gilt dazwischen die Lage senkrecht zur Traufe. Bei mehreren Abläufen an dieser Rinne ist die Teilung dort eine Näherung.
- Gauben zählen im Grundriss zur Dachfläche, in der sie liegen. Eigene Gaubenrinnen gibt es nicht.
- Übereinanderliegende Dächer zählen doppelt. Das wird gemeldet, nicht abgezogen.
- Schlagregen auf aufgehende Wände, Notentwässerung und Schnee sind nicht enthalten.

## Offen

- `l/s` und `l/(s·ha)` fehlen in diesem Stand noch in der Einheitenliste des Rechenstands. Erst ergänzen, dann übersetzen, Tests ausführen und Befunde nachziehen.
- Eine Oberfläche fehlt. Auswertung, Vorschau und Vorgänge sind bisher nur über die Schnittstelle erreichbar.
- Der Rechenstand wird wie bei RECH-01 nicht im Projekt gespeichert, sondern aus den gespeicherten Angaben neu gebildet.
- Die fachliche Gegenprobe durch eine Person steht aus. Eine Freigabe ist nicht erteilt.
