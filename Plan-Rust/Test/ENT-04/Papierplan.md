# ENT-04 · Papiergrundriss als bearbeitbares Bestandsmodell

Stand 29. Dezember 2026

## Prüfstand

Programm und Tests übersetzen fehlerfrei. Die 21 neuen Tests sind noch nicht gelaufen, die Prüfbilder sind vorbereitet und noch nicht aufgenommen.

| Prüfung | Stand |
| --- | --- |
| Sollwerte und zulässige Abweichungen | Vor dem ersten Lauf von Hand festgelegt, siehe [Handrechnung](Handrechnung.md) |
| Erkennungsverfahren | Vorab in einem Python-Versuch an den drei Fassungen gemessen, siehe unten |
| 20 Tests in `src/papierplan/tests.rs`, ein Test der Prüfbilder | Geschrieben, nicht ausgeführt |
| Neun Prüfbilder „Papierplan-…“ | Vorbereitet, nicht aufgenommen |
| Lesen von Ziffern und Namen durch den KI-Agenten | Nur mit vorgegebenen Antworten im Test, nicht mit einem echten Dienst geprüft |
| Echte Scans und Fotos | Nicht geprüft. Alle Vorlagen sind aus dem Referenzwohnhaus erzeugt |

Die Abnahme aus der Roadmap ist damit vorbereitet und noch nicht erbracht.

## Ablauf

Einstieg: „Bestand aus Scan, PDF oder Foto eines Papierplans“ auf der Startseite, der Befehl „Papierplan als Bestand“ oder „Papierplan …“ im Projektbrowser.

1. **Blatt gerade stellen.** Datei wählen, bei PDF die Seite. Vier Griffe liegen auf den Blattecken. Hebt sich das Papier vom Hintergrund ab, sind die Ecken vorgeschlagen.
2. **Maßstab und Geschoss.** Anfang und Ende eines bekannten Maßes anklicken, Länge und Geschoss eingeben. Die lichte Höhe steht nicht im Grundriss und kann später folgen.
3. **Teile.** Der Vorschlag liegt farbig über dem Papierplan. Unsichere Stellen sind gekennzeichnet und nennen den Grund. Jedes Teil lässt sich annehmen, korrigieren, verwerfen oder ergänzen. „Eindeutige annehmen“ lässt unsichere Teile aus.
4. **Maße.** Unabhängige Kontrollmaße, gelesene Maßzahlen und Kettensummen stehen neben der Messung. Zwei Blätter lassen sich überlagern.
5. **Lage.** Weitere Geschosse über gemeinsame Punkte ausrichten. Die Restabweichung je Punkt ist sichtbar.
6. **Ins Modell übernehmen.** Aus angenommenen Teilen entstehen normale Wände, Öffnungen, Treppen und Raumnamen im Bestand, in einem Rücknahmeschritt.

## Regeln

- Erkanntes bleibt unbestätigt, bis eine Person es mit Namen und Datum bestätigt. Die Übernahme ins Modell ist keine Bestätigung. Eine Korrektur hebt die Bestätigung auf und bewahrt die erste Lesart.
- Eine Lücke ohne Symbol bleibt „Art offen“. Eine überdeckte Wand erscheint als offene Stelle. Die Übernahme verlangt eine Entscheidung zu jeder Öffnung einer angenommenen Wand.
- Die Laufrichtung einer Treppe setzt immer eine Person.
- Ein unstimmiges Kontrollmaß, eine fehlende Höhe und Wände auf vorhandenen Wänden halten die Übernahme auf.
- Eine Maßzahl ändert keine Geometrie. Die Messung wählt nur die Einheit, eine falsch gelesene Zahl bleibt als Abweichung sichtbar.
- Türhöhen, Brüstungen und Deckenaufbau stehen nicht im Grundriss. PLAN verwendet dafür seine Vorgaben und nennt sie bei der Übernahme.

## Datenschutz

Entzerren und Erkennen laufen auf dem Gerät. Ziffern und Raumnamen trägt eine Person ein oder lässt sie vom KI-Agenten lesen. Dafür zeigt PLAN das zu sendende Bild und den Text. Gesendet wird nur nach der Freigabe und auf dem vorhandenen Weg des KI-Agenten. Die Antwort darf nur gefragte Teile benennen und bleibt ein unsicherer Vorschlag.

Das Projekt speichert Dateiname, Prüfsumme, Ecken und Teile, aber nicht das Bild. Nach dem Öffnen eines Projekts muss dieselbe Datei erneut gewählt werden. Eine andere Datei wird abgelehnt.

## Ablage und Agent

Die Angaben stehen unter `papierplaene`. Ohne Papierplan fehlt das Feld, ältere Projekte öffnen sich wie bisher. Der Fachauftrag „papierplan“ nutzt dieselben Operationen wie die Oberfläche. Einlesen und Bestätigen lehnt er ab. Dateinamen und Namen prüfender Personen stehen nicht in den Daten für den Agenten.

## Messung vorab

Das Verfahren wurde vor der Umsetzung in Python an der sauberen, der verrauschten und der verzerrten Fassung erprobt. Die Vorlagen entstanden dabei ebenfalls im Versuch. Das ist kein Lauf von PLAN.

| Fassung | Wände | Öffnungen | Treppenlinien | Abweichungen |
| --- | --- | --- | --- | --- |
| Sauber | 8 von 8 | 13 von 13 | 17 von 17 | In den Grenzen |
| Scan, Schieflage mit 1,20 Grad erkannt | 8 von 8 | 13 von 13 | 17 von 17 | In den Grenzen |
| Foto, Ecken genau gesetzt | 8 von 8 | 13 von 13 | 17 von 17 | In den Grenzen |

Sind die Ecken im Foto um 3 bis 4 Bildpunkte falsch gesetzt, verschieben sich Wände um bis zu etwa 40 mm. Das liegt über den 30 mm für das Foto. Die Ecken sollten deshalb in der Vergrößerung gesetzt und mit einem Kontrollmaß quer zum Maßstab geprüft werden. Bei halber Auflösung gingen feine Linien verloren.

## Abnahme und zugehörige Tests

| Anforderung | Test |
| --- | --- |
| Alle Sollwerte je Fassung | `sauberes_blatt_haelt_die_grenzen`, `verrauschter_scan_haelt_die_grenzen`, `schraeges_foto_haelt_die_grenzen` |
| Wohnung aus Scan und Foto überlagern, höchstens 50 mm | `scan_und_foto_liegen_uebereinander` |
| Unabhängige Kontrollmaße | `falscher_massstab_faellt_am_kontrollmass_auf` |
| Gelesene gegen gemessene Maße | `lesefehler_faellt_in_maszahl_und_summe_auf` |
| Fehlende Öffnungen und unsichere Lesarten | `verdeckte_und_fehlende_teile_bleiben_offen`, `offenes_haelt_die_uebernahme_auf` |
| Korrektur am Bauteil | `korrigieren_verwerfen_und_bestaetigen` |
| Ein Rücknahmeschritt, Bestand, Raumflächen | `bestand_entsteht_in_einem_schritt` |
| Mehrere Geschosse | `ausrichten_ueber_gemeinsame_punkte`, `zweites_geschoss_liegt_auf_dem_ersten` |
| Alte Projektdateien | `speichern_oeffnen_und_alte_datei` |
| Keine Übertragung ohne Freigabe | `nichts_verlaesst_das_geraet_ohne_freigabe` |
| Agent wie Hand | `agent_und_hand_gehen_denselben_weg` |

## Grenzen

- Erkannt werden gerade Wände in zwei rechtwinkligen Richtungen. Schräge und runde Wände, Stützen, Kamine und Möbel ergänzt eine Person im Modell.
- Auf dem Gerät gibt es keine Erkennung von Ziffern und Raumnamen.
- Text in PDF-Dateien wird nicht gelesen, PLAN weist darauf hin. Geschützte Dateien und Bilder in den Formaten Fax, JBIG2, JPEG 2000 und LZW lehnt PLAN mit Meldung ab. Ausschnitte im PDF gelten als Rechteck.
- Eine zweiflügelige Tür wird als eine Tür übernommen.
- Ist ein Bildpunkt größer als 15 mm, fehlen dünne Wände und Linien leicht. PLAN weist darauf hin.
- Das Entzerren setzt ein ebenes Blatt voraus. Wellen, Falten und Linsenverzeichnung gleicht es nicht aus.
- Wände und Öffnungen in Raumscans und Gebäudefotos bleiben Aufgabe von KIONOV.survey.
