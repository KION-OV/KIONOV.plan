# REG-01 · Dachentwässerung

Stand 23. Dezember 2026 · nur synthetische Daten

| Teil | Stand |
| --- | --- |
| Rechenkern | **Übersetzt und getestet.** 15 Tests bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. |
| Bedienoberfläche mit 9 weiteren Tests | **Übersetzt und getestet.** Alle 24 Tests bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. In vier Fensterbreiten am Bild geprüft. |
| Anbindung an den KI-Agenten, 25. Dezember 2026 | **Übersetzt und getestet.** 9 Tests bestanden im Release-Lauf am 25. Dezember 2026, ohne echtes Sprachmodell. |

## Umfang

Das Modul [`src/regenwasser`](../../src/regenwasser.rs) verfolgt das Regenwasser jeder Dachfläche bis zum Fallrohr und summiert Flächen und Abflüsse. Es ist eine Entwurfsrechnung ohne Nachweis. Rohre und Rinnen werden nicht bemessen.

| Teil | Inhalt |
| --- | --- |
| [Teilflächen](../../src/regenwasser/flaechen.rs) | Sichtbare Dachflächen aus BIM-13, im Grundriss gemessen, mit Neigung, Fließrichtung, Traufhöhe und dem Anteil, der über eine Kehle läuft |
| [Weg des Wassers](../../src/regenwasser/netz.rs) | Teilfläche → Rinne → Ablauf → Fallrohr, auf Wunsch weiter auf ein tieferes Dach. Flächen ohne Weg stehen mit Ort und Größe in einer Liste. |
| [Rechenstand](../../src/regenwasser/rechenstand.rs) | Eingaben mit Quelle, Einheit und Revision, Zwischenwerte und gezielte Neuberechnung über RECH-01 |
| [Vorgänge](../../src/regenwasser/vorgang.rs) | Gemeinsame Fachoperation für Bedienung und Agent mit Vorschau, einem Verlaufsschritt und Rücknahme |

Gespeichert werden die Angaben im neuen Projektteil `book.regenwasser`. Dateien ohne diesen Teil bleiben lesbar. Abläufe gehören weiterhin zum Dachmodell.

Notabläufe und Notüberläufe gehören zum [Flachdachgefälle](../BIM-25/Flachdach.md). Diese Entwurfsrechnung verteilt den Regen weiter nur auf die regulären Abläufe. Die Maße von Rinne und Fallrohr stehen im [Bericht zum Dach](../BIM-13/Dach.md#rinne-fallrohr-und-attikaabdeckung).

## Rechenweg

1. Eine Teilfläche umfasst alle sichtbaren Stücke einer Traufebene. Gemessen wird die Projektion in den Grundriss.
2. Das Wasser läuft senkrecht zur Traufe in deren Rinne und dort zum nächstgelegenen Ablauf der Rinne. Wasser aus einer Kehle kommt am Ende des sichtbaren Traufabschnitts an.
3. Flache Dachflächen (bis 5°, wie in BIM-13) ohne Rinne teilen sich nach dem nächstgelegenen Ablauf in der Fläche auf.
4. Abflusswirksame Fläche = Σ Teilfläche × Abflussbeiwert des Dachs, auf dem der Regen fällt.
5. Abfluss in l/s = abflusswirksame Fläche in m² × Regenspende in l/(s·ha) / 10 000.

Regenspende und Abflussbeiwert brauchen Quelle und Stand der Quelle. Das Programm liefert keine Vorgabewerte. Fehlt ein Wert, bleiben die Flächensummen gültig, und der Abfluss steht als „ungeklärt“ mit Grund im Bericht.

Der Schritt nutzt zwei neue Einheiten des Rechenstands: `l/(s·ha)` für die Regenspende und `l/s` für den Abfluss. Beide stehen in `EINHEITEN` in [`src/rechnung/mod.rs`](../../src/rechnung/mod.rs). Die Dauerstufe geht nicht in die Rechnung ein und steht in der Herkunft der Regenspende.

Ein Fallrohr darf nur auf ein Dach entwässern, das am Auslauf tiefer liegt als die tiefste angeschlossene Traufe. Damit ist auch ein Kreislauf ausgeschlossen.

## Bedienung

Der Arbeitsbereich „Dachentwässerung“ ist über die Befehlssuche (Strg+K), im Projektbrowser unter „Listen“ und mit Rechtsklick auf ein Dach erreichbar. Er belegt die Fläche neben der Navigation, weil ein schwebendes Fenster den Plan in schmalen Fenstern verdecken würde.

| Teil | Inhalt |
| --- | --- |
| [Kopf und Listen](../../src/regenwasser/fenster/uebersicht.rs) | Dachfläche, Fläche ohne Ablauf und Abfluss aller Fallrohre, der nächste sinnvolle Schritt, Summen je Fallrohr, Regenspende und Abflussbeiwerte mit Quelle, offene Stellen und Hinweise |
| [Zuordnung](../../src/regenwasser/fenster/uebersicht/zuordnung.rs) | Weg jeder Teilfläche bis zum Fallrohr, Rinnen und Abläufe |
| [Grundriss](../../src/regenwasser/fenster/grundriss.rs) | Teilflächen in der Farbe ihres Fallrohrs, Pfeil in Fließrichtung, Rinnen, Abläufe und Ausläufe. Flächen ohne Ablauf sind rot und beschriftet. Das aktive Geschoss liegt blass darunter. |
| [Formulare](../../src/regenwasser/fenster/formular.rs) | Eine Änderung nach der anderen. Mit offenem Formular ordnet ein Klick im Grundriss Teilflächen und Abläufe zu oder setzt einen Punkt. |

Jede Änderung ist ein vorhandener Vorgang dieses Moduls oder, beim Ablauf, eine Änderung des Dachmodells. Grundriss und Summen zeigen sie zuerst als Vorschau, der bisherige Wert steht daneben. „Übernehmen“ schreibt genau diese Vorschau als einen Schritt. „Rückgängig“ und Strg+Z nehmen den letzten Schritt aus dem Bereich zurück. Ohne Quelle, Stand oder gültige Zahl bleibt „Übernehmen“ gesperrt, und der Grund steht daneben. Unfertige Eingaben gehen beim Schließen nicht ungefragt verloren.

Beim Bau der Oberfläche fiel ein Fehler im Bericht des Rechenkerns auf: „Gefälle nach oben“ und „unten“ waren vertauscht, weil y im Planblatt nach unten zählt. Er ist behoben und hat einen eigenen Test. Flächen und Abflüsse waren nicht betroffen.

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

Filter `regenwasser::`. Diese 15 Tests des Rechenkerns sind bestanden:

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

Diese 9 Tests sind bestanden. Die Bedientests arbeiten mit Zeiger, Mausrad und Tastatur im ganzen Fenster:

| Prüfung | Test |
| --- | --- |
| Vorschlag, Regenspende und Beiwert mit Quelle, 2,943 l/s, Vorschau und Rücknahme | `vom_vorschlag_bis_zum_abfluss_mit_vorschau_und_ruecknahme` |
| Teilfläche und Ablauf im Grundriss zuordnen, Strg+Z | `zuordnung_im_grundriss_mit_strg_z` |
| Fläche ohne Ablauf sichtbar und anschließbar | `flaeche_ohne_ablauf_ist_sichtbar_und_laesst_sich_anschliessen` |
| Neuer Ablauf im Dachmodell als ein Schritt | `neuer_ablauf_entsteht_im_dachmodell_und_ist_ein_schritt` |
| Rückfrage bei unfertigen Eingaben, Zahl mit Tausenderpunkt | `ungesicherte_eingaben_halten_den_bereich_offen` |
| 1440, 1280, 1024 und 720 Pixel Breite | `bedienung_ist_in_jeder_fenstergroesse_erreichbar` |
| Projekt ohne Dach | `ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug` |
| Rechtsklick am Dach | `rechtsklick_am_dach_oeffnet_den_bereich_an_dieser_flaeche` |
| Himmelsrichtung im Bericht | `fliessrichtung_heisst_wie_im_grundriss_sichtbar` |

## KI-Agent

Der Fachauftrag „Dachentwässerung“ in [`src/regenwasser/fachauftrag.rs`](../../src/regenwasser/fachauftrag.rs) nutzt die Vorgänge dieses Moduls unverändert: Regenspende und Beiwert eintragen oder entfernen, Rinne und Fallrohr setzen oder entfernen, fehlende Rinnen und Fallrohre vorschlagen. Die Vorschau nennt Fläche und Abfluss je Fallrohr, sofern sie sich ändern.

Der Agent schlägt nur vor. Die Karte zeigt jede geänderte Angabe mit altem und neuem Wert samt Quelle, die Folgen und was danach noch offen ist. Ins Projekt kommt der Vorschlag erst, wenn eine Person ihn annimmt, als ein Schritt mit Strg+Z. Hat sich das Modell inzwischen geändert, gilt der Vorschlag als veraltet. Eine Freigabe kann der Agent nicht erteilen, dafür gibt es keinen Vorgang.

Fehlen Regenspende, Beiwert, Quelle oder Stand, nennt die Meldung alle Lücken zusammen, und es entsteht kein Vorschlag. Neue Rinnen und Fallrohre heißen im Auftrag `neu`, die Kennung vergibt das Programm. Nennt ein Auftrag das Ziel eines vorhandenen Fallrohrs nicht, bleibt es stehen. Quellen gehen nicht an das Sprachmodell.

Die Tests liegen in [`tests/agent.rs`](../../src/regenwasser/tests/agent.rs). `jede_operation_zur_dachentwaesserung` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test. `regen_entfernen` hat keine Angabe, die fehlen könnte.

## Grenzen

- Das Wasser höherer Dächer wird ohne Laufzeit und Verzögerung addiert.
- Eine Rinne verteilt nach Luftlinie zum nächsten Ablauf. Gefälle und Hochpunkte der Rinne sind nicht abgebildet.
- Hat eine Traufe mehrere sichtbare Abschnitte, gilt dazwischen die Lage senkrecht zur Traufe. Bei mehreren Abläufen an dieser Rinne ist die Teilung dort eine Näherung.
- Gauben zählen im Grundriss zur Dachfläche, in der sie liegen. Eigene Gaubenrinnen gibt es nicht.
- Übereinanderliegende Dächer zählen doppelt. Das wird gemeldet, nicht abgezogen.
- Schlagregen auf aufgehende Wände, Notentwässerung und Schnee sind nicht enthalten.

## Offen

- „Rückgängig“ reicht im Bereich genau einen Schritt zurück. Ältere Schritte nimmt Strg+Z nach dem Schließen zurück.
- Das Ziel eines Fallrohrs auf ein tieferes Dach hat noch keinen eigenen Bedientest.
- Die Anbindung an den KI-Agenten ist nur ohne echtes Sprachmodell getestet.
- Der Rechenstand wird wie bei RECH-01 nicht im Projekt gespeichert, sondern aus den gespeicherten Angaben neu gebildet.
- Die fachliche Gegenprobe durch eine Person steht aus. Eine Freigabe ist nicht erteilt.
