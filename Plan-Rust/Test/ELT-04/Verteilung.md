# ELT-04 · Elektrische Verbraucher und Verteilung

Bericht vom 23. Dezember 2026. Übersetzt. 15 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Die Zahlen unten sind Sollwerte aus der Handrechnung.

**Einheiten.** Das Paket benutzt `"W"` und die Einheit `"1"` für Faktoren und Anzahlen. Beide stehen in `EINHEITEN` in [`src/rechnung/mod.rs`](../../src/rechnung/mod.rs).

Leitungslängen und Angaben zur Leitung kamen später dazu, siehe [ELT-05](../ELT-05/Verlegeweg.md). Das Testergebnis oben gilt für den Stand vor dieser Erweiterung.

## Umfang

Das Modul [`src/elektro`](../../src/elektro.rs) ordnet Leuchten und Verbraucher einem Stromkreis, einer Phase und einem Verteiler zu und bildet Leistungssummen.

- **Eine Quelle für Leistungen.** Anschlusswerte bleiben in der Technikplanung und im Leitungsnetz. Hat eine Leuchte einen Netzpunkt, gilt dessen Wert. Nennt die Technikplanung etwas anderes, erscheint ein Hinweis.
- **Belege.** Leistung, Verbraucherfaktor und Gleichzeitigkeit tragen Quelle und Stand. Ändert sich der Wert im Modell, passt der Beleg nicht mehr und die Summe gilt als ungeklärt.
- **Phasen.** Ein Stromkreis liegt an L1, L2, L3 oder Drehstrom. Im Drehstromkreis hat jeder Verbraucher seine eigene Phase oder ist dreiphasig. Ein Drehstromverbraucher am einphasigen Stromkreis wird abgelehnt.
- **Verteiler.** Verteiler lassen sich hintereinander schalten. Ein Ring wird abgelehnt.
- **Vorschau und Rücknahme.** Oberfläche und Agent nutzen dieselben Vorgänge. Sie ändern zuerst eine Vorschau mit eigener Rechnung. „Übernehmen“ schreibt einen einzigen Schritt in den Plan, den Strg+Z zurücknimmt.
- **Speicherung.** Das Projekt enthält Zuordnungen und Belege, keine Ergebnisse. Dateien ohne diese Angaben werden weiter gelesen.

Die Übersicht „Verbraucher und Verteilung“ öffnet sich über die Befehlssuche („Elektroverteilung“) oder über „Verteilung“ in der Technik, wenn das Fenster breit genug ist. Sie zeigt Verteiler und Stromkreise mit Phasensummen sowie alle Verbraucher mit Ort, Stromkreis, Phase und Quelle. Von dort führt ein Sprung zur Leuchte im Grundriss oder zum Punkt im Leitungsnetz.

## Rechenweg

Die Rechnung läuft über den Rechenstand aus [RECH-01](../RECH-01/Rechenstand.md). Jeder Stromkreis und jeder Verteiler ist ein eigener Schritt mit Eingaben, Herkunft, Einheit, Eingabeprüfsumme und Zwischenwerten.

| Schritt | Formel je Phase |
|---|---|
| Stromkreis | P(L) = Σ P · f · g des Stromkreises |
| Verteiler | P(L) = Σ P(L) der Abgänge · g des Verteilers |
| Drehstromverbraucher | je ein Drittel auf L1, L2 und L3 |

P ist die Anschlussleistung in W, f der Faktor des Verbrauchers und g die Gleichzeitigkeit. f und g liegen zwischen 0 und 1. Die ausgewiesene Schieflast ist die Differenz zwischen der größten und der kleinsten Phasensumme in W.

Das Programm schlägt keine Gleichzeitigkeit vor. Ohne Beleg rechnet es mit 1, also ohne Abminderung, und kennzeichnet das Ergebnis als ungeklärt. Eine fehlende Leistung oder ein fehlendes Objekt zählt nicht mit und wird als offene Stelle gezählt. Leistung ohne Phase steht in einer eigenen Spalte und nicht in L1 bis L3.

## Referenzfall Wohnhaus

Das synthetische Wohnhaus hat 13 Leuchten. Die Gleichzeitigkeiten sind frei gewählte Testannahmen und keine Norm- oder Tabellenwerte.

| Stromkreis | Leuchten | Phase | Anschluss | g | Summe |
|---|---:|---|---:|---:|---:|
| E-01 Licht UG | 4 | L1 | 24 + 18 + 18 + 36 = 96 W | 0,5 | 48 W |
| E-02 Licht EG | 5 | L2 | 24 + 18 + 18 + 36 + 24 = 120 W | 0,8 | 96 W |
| E-03 Licht OG | 4 | L3 | 24 + 18 + 18 + 36 = 96 W | 0,5 | 48 W |

Am Verteiler gilt g = 0,75. Sollwerte: L1 = 36 W, L2 = 72 W, L3 = 36 W, Summe 144 W bei 312 W Anschlussleistung, Schieflast 36 W.

**Unabhängige Gegenrechnung.** Der Test liest die Leistungen aus der CSV-Liste der Technik und rechnet ganzzahlig in Hundertstel Watt und Tausendstel der Faktoren. Er verwendet dafür weder die Zuordnung noch die Rechenschritte des Moduls.

## Prüffälle

Alle 15 Tests stehen in [`src/elektro/tests.rs`](../../src/elektro/tests.rs).

| Fall | Sollwert oder Erwartung |
|---|---|
| Einseitige Belastung, alle Stromkreise an L1 | L1 = 144 W, L2 = L3 = 0 W, Schieflast 144 W |
| Drehstromverbraucher 9000 W, f = 0,5, g = 0,8, dazu 300 W an L2 | Anschluss 3000 / 3300 / 3000 W, nach Faktoren 1200 / 1440 / 1200 W, Summe 3840 W |
| Derselbe Fall am Verteiler mit g = 0,75 | 936 / 1152 / 936 W |
| Drehstromverbraucher am einphasigen Stromkreis | abgelehnt |
| Wechsel des Stromkreises auf Drehstrom und zurück | Verbraucher behalten ihre Phase, Widersprüche werden abgelehnt |
| Fehlende Leistung, Phase oder Gleichzeitigkeit | offene Stelle, Ergebnis ungeklärt |
| Leistung im Modell von 200 W auf 250 W geändert | Beleg ungültig, nur Stromkreis und Verteiler neu gerechnet |
| Verbraucher aus dem Modell gelöscht | Zuordnung bleibt als offene Stelle sichtbar |
| Gleichzeitigkeit eines Stromkreises geändert | andere Stromkreise bleiben gültig, früherer Lauf lässt sich wiederholen |
| Unterverteiler mit g = 0,5 | 18 / 36 / 18 W |
| Ring, Faktor über 1, keine Zahl, leere Quelle | abgelehnt |
| Übernahme aus dem Modell | ein Verteiler, 13 Verbraucher, Phase und Gleichzeitigkeit offen |
| Speichern, Laden, Datei ohne Elektroverteilung | gleiche Zuordnung und Summen, alte Datei lesbar |
| Vorschlag des Agenten, Übernahme, Rücknahme, Wiederherstellung | ein Schritt im Verlauf |
| Sprung zur Leuchte und zum Netzpunkt | richtige Ebene und Auswahl |
| Oberfläche bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 | Titel sichtbar, in den drei größeren Fenstern auch die Schaltflächen |
| Listen bei 1024 × 620 und 720 × 640 mit langen Bezeichnungen | Absicherung, Leitung und Stand sichtbar, kein Text ragt über den Rand |
| Tabelle bei 1280 × 720 und 1440 × 900 | Spalten wie bisher |

## Schmale Fenster

Stand vom 25. Dezember 2026. Die Tests dazu bestanden im Release-Lauf, die Ansicht „Bemessung“ ist in vier Fensterbreiten am Bild geprüft.

Ist die Liste schmaler als 760 Punkte, ersetzen mehrzeilige Einträge die Tabelle. Das betrifft Fenster mit 720 und 1024 Punkten Breite und alle vier Ansichten des Bereichs, also auch „Leitungen“ aus ELT-05 und „Bemessung“ aus ELT-06 bis ELT-08. Seitliches Scrollen entfällt dort.

- Oben stehen Kennung und Stand, darunter Absicherung und Leitung, danach die Werte der Ansicht. Bei Verbrauchern sind es Name und Stromkreis, dann Ort und Leistung.
- Die Absicherung nennt Nennstrom und Schutzorgan, die Leitung Querschnitt und Typ. Fehlende Angaben stehen als „offen“ da.
- Zu lange Bezeichnungen enden mit Auslassungspunkten. Den vollen Text mit Quelle zeigt der Hinweis beim Zeigen.
- Phasensummen je Stromkreis, Kurzschlussströme und Querschnittsvorschlag stehen bei schmaler Liste nur in den Eigenschaften daneben.

In breiteren Fenstern bleiben Spalten und Zeilen der Tabelle unverändert. Verteilung und Bemessung sind auch bei 1280 und 1440 Punkten breiter als ihre Liste. Der Rollbalken bleibt deshalb dort dauerhaft sichtbar.

## Grenzen

- Keine Leitungsbemessung, keine Schutzauslegung, keine Ströme, kein Spannungsfall und keine Neutralleiterbelastung.
- Alle Werte sind Wirkleistungen. Leistungsfaktor, Anlaufströme und Oberschwingungen fehlen.
- Drehstromverbraucher gelten als symmetrisch.
- Die Rechnung ist ein Entwurfswert und keine fachliche Freigabe. Quellen werden gespeichert, aber nicht inhaltlich geprüft.
- Der Laufverlauf besteht nur während der Sitzung. Aus den gespeicherten Eingaben entstehen beim Öffnen neue Läufe.

## Offene Punkte

1. Die Oberfläche im Fenster ansehen.
2. Der JSON-Eingang für Vorgänge des Agenten ist vorhanden und mit Tests versehen. Er ist noch nicht mit den Werkzeugen des Agenten in der Oberfläche verbunden.
3. Ausgabe der Verteilung als Planblatt oder Liste.
