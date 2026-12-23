# BRA-01 · Brandabschnitte

Stand 23. Dezember 2026 · Paket BRA-01 · nur synthetische Daten

**Prüfstand: geschrieben, noch nicht ausgeführt.** Weder der Programmcode noch die Tests wurden bisher übersetzt oder gestartet. Alle Zahlen unten sind Sollwerte aus der Handrechnung, keine Messergebnisse.

## Umfang

Ein Brandabschnitt ist eine Gruppe von Räumen, auch über mehrere Geschosse. Ein Raum gehört zu höchstens einem Abschnitt. Die Grenze wird nicht gezeichnet, sondern aus dem Modell abgeleitet. Die Daten stehen im neuen Projektteil `book.brandschutz`, das Modul liegt in [`src/brandschutz/`](../../src/brandschutz.rs).

| Teil | Inhalt |
| --- | --- |
| [grenze.rs](../../src/brandschutz/grenze.rs), [teile.rs](../../src/brandschutz/teile.rs) | Wandstücke und Deckenfelder zwischen zwei Seiten, Türen und Fenster darin |
| [luecken.rs](../../src/brandschutz/luecken.rs) | Offene Stellen und Leitungsdurchgänge mit Geschoss, Punkt und Höhe, dazu Hinweise |
| [rechenstand.rs](../../src/brandschutz/rechenstand.rs) | Rechenmodell und Verfahren auf dem Rechenstand aus RECH-01 |
| [auftrag.rs](../../src/brandschutz/auftrag.rs) | Fachoperationen für Fenster und Agent, Vorschau, Rücknahme |
| [ansicht.rs](../../src/brandschutz/ansicht.rs), [dialog.rs](../../src/brandschutz/dialog.rs) | Grundriss, Schnitt und Fenster „Brandabschnitte“ |

Das Modul trifft keine Aussage zur Zulässigkeit und enthält keine Tabellenwerte.

## Ableitung der Grenze

Jede Seite eines Bauteils ist ein Abschnitt, ein Raum ohne Abschnitt, ein Bereich ohne erkannten Raum oder außen. Eine Grenze entsteht, wenn mindestens eine Seite ein Abschnitt ist und die Seiten verschieden sind.

- **Wände**: Gemeinsame Achskanten der Raumerkennung. Brutto ist Achslänge × Wandhöhe, höchstens bis zur Decke. Türen und Fenster in diesem Stück werden abgezogen.
- **Decken**: Verschnitt der Achsflächen übereinanderliegender Räume. Boden und Dach grenzen an außen.
- **Offene Stellen**: Treppenöffnungen, Lufträume, Rücksprünge und Öffnungen durch alle Schichten einer mehrschichtigen Decke, fehlende Decken und der offene Streifen über einer zu niedrigen Wand. Liegt eine Öffnung innerhalb eines Abschnitts, ist sie keine Lücke. Ein durchgehender Schacht mit eigenem Abschnitt hat deshalb nur Schachtwände.
- **Durchdringungen**: Leitungsstrecken aus dem Leitungsnetz, die eine Wand- oder Deckenfläche der Grenze kreuzen. Eine Leitung durch eine Tür- oder Fensteröffnung erscheint als Hinweis.

Die Raumflächen der Abschnitte sind lichte Flächen ohne Treppenloch, Luftraum und Schachtöffnung. Grenzflächen sind Achsmaße.

## Belege

Zu jedem Bauteil der Grenze lassen sich Anforderung und vorhandener Feuerwiderstand erfassen: Minuten, Klasse als Freitext, Quelle und Stand. Quelle und Stand sind Pflicht. Fehlt eine der beiden Angaben, bleibt das Bauteil **ungeklärt**. Sind beide belegt, zeigt das Ergebnis die Differenz als reinen Zahlenvergleich. Belege zu Bauteilen, die nicht mehr in einer Grenze liegen, und Zuordnungen zu fehlenden Räumen bleiben gespeichert und werden als Hinweis genannt.

Außenbauteile zählen nur dann zu den Belegen, wenn für sie eine Angabe vorliegt.

## Rechenstand

| Schritt | Eingaben | Ergebnisse |
| --- | --- | --- |
| `abschnitt_<Nr>` | lichte Fläche und Abzug je Raum | Grundfläche, Räume, Geschosse. Zwischenwert je Geschoss |
| `grenze_<Seite>_<Seite>` | Länge, Höhe und lichte Höhe je Wandstück, Öffnungsmaße, Flächen je Deckenfeld | Länge, Brutto, Öffnungen, Netto und offene Fläche, getrennt nach Wand und Decke. Zwischenwert je Bauteil |
| `belege_<Seite>_<Seite>` | Fläche, Anforderung, vorhandener Wert je Bauteil | Anzahl, belegt, ungeklärt, vorhandener Wert kleiner als Anforderung, ungeklärte Fläche |
| `gesamt` | Ergebnisse der anderen Schritte, Zahl der Lücken und Durchdringungen | Summen innen und außen, offene Fläche, offene Punkte |

Jede Eingabe trägt Einheit, Bauteilschlüssel und Stand, Belege ihre Quelle. Die Eingaberevision ist eine Prüfsumme über alle Eingaben. Ein geänderter Beleg rechnet nur die Belege seines Paars und die Summe neu. Die Auswertung entsteht bei Bedarf aus dem Projekt und wird nicht gespeichert. Eine Freigabe ist nicht angeschlossen.

## Bedienung

Einstieg im Projektbrowser unter „Geschosse“ mit „Brandabschnitte …“ oder über die Befehlssuche. Das Fenster legt Abschnitte an, ordnet Räume aller Geschosse zu, listet Grenzen, offene Stellen, Bauteile und Hinweise und nimmt Belege auf. Zuordnung, Entfernen und Belege zeigen zuerst Vorher und Nachher und ändern das Projekt erst mit „Übernehmen“. Jeder Auftrag ist ein Schritt und mit Strg+Z rücknehmbar. Der Agent übergibt dieselben Aufträge als JSON mit `"auftrag"` (`Plan::brandschutz_json`).

- **Grundriss**: getönte Räume mit Nummer und Name, Grenze als kräftige Linie, Türen und Fenster darin gestrichelt, Deckenöffnungen als gestrichelter Umriss, Marken L und D mit Nummer. „oben“ und „unten“ nennen die betroffene Decke.
- **Schnitt**: Wand- und Deckenlinien der Grenze, offene Stellen gestrichelt, Nummern der geschnittenen Abschnitte.

## Prüffälle

```sh
cargo test --locked --offline --release -p kionov-plan brandschutz::
```

Prüfhaus 10 × 6 m auf den Achsen, zwei gleiche Geschosse, lichte Höhe 3,00 m, Wände 0,20 m. Raum A von x 0 bis 4, Schacht S von x 4 bis 6 und y 0 bis 2, Raum B im Übrigen. Tür 11 (1,00 × 2,00 m) zwischen A und B, Tür 12 (0,80 × 2,00 m) zwischen B und S. BA 1 umfasst A in beiden Geschossen und B oben, BA 2 B unten, BA 3 den Schacht in beiden Geschossen.

| Größe | Handrechnung | Sollwert |
| --- | --- | ---: |
| Grundfläche BA 1 | 2 × 3,8 × 5,8 + (5,8 × 5,8 − 2,0 × 2,0) | 73,72 m² |
| Grundfläche BA 2 | 5,8 × 5,8 − 2,0 × 2,0 | 29,64 m² |
| Grundfläche BA 3 | 1,8 × 1,8, oben kein Boden | 3,24 m² |
| Wand BA 1 \| BA 2 netto | 4,0 × 3,0 − 1,0 × 2,0 | 10,00 m² |
| Decke BA 1 \| BA 2 netto | 6,0 × 6,0 − 2,0 × 2,0 | 32,00 m² |
| Wand BA 1 \| BA 3 netto | (2,0 + 6,0) × 3,0 − 0,8 × 2,0 | 22,40 m² |
| Wand BA 2 \| BA 3 netto | 4,0 × 3,0 − 0,8 × 2,0 | 10,40 m² |

| Test | Inhalt |
| --- | --- |
| `abnahme_1_grenze_ueber_zwei_geschosse_mit_schacht` | Werte der Tabelle, Schachtwände in beiden Geschossen, keine Grenze quer im Schacht |
| `abnahme_2_unabhaengige_gegenrechnung_der_flaechen` | Wandlängen, Wand- und Deckenflächen aller sechs Seitenpaare gegen ein Raster aus 0,5-m-Zellen, das nur die Rohmaße kennt |
| `abnahme_3_darstellung_in_grundriss_und_schnitt` | Linien des Grundrisses, Schnitt durch den Schacht und durch Tür 11 |
| `grenzfall_luftraum` | Luftraum 2 × 2 m: keine Lücke im selben Abschnitt, sonst eine Lücke mit 4,00 m² bei x 2, y 2. Vorschau ohne Projektänderung |
| `schacht_mit_abschnittswechsel_und_oeffnung_nur_im_belag` | Öffnung 1,6 × 1,6 m in einer mehrschichtigen Decke, Öffnung nur im Belag als Hinweis |
| `niedrige_wand_und_gezielte_neuberechnung` | Offener Streifen über einer 2,50 m hohen Wand, nur betroffene Schritte rechnen neu |
| `belege_bleiben_nachvollziehbar_und_sonst_ungeklaert` | Eine Angabe allein genügt nicht, Quelle und Einheit im Lauf, Wiederholung bitgleich |
| `durchdringungen_sind_verortet` | Leitung durch Wand und Decke, nicht durch die Tür und nicht im Schacht |
| `offene_zuordnungen_werden_genannt` | Räume ohne Abschnitt, fehlender Raum, Beleg ohne Bauteil |
| `auftraege_json_ruecknahme_und_ungueltige_eingaben` | Hand und Agent gleich, Rücknahme und Wiederholung, sieben abgelehnte Aufträge |
| `speichern_laden_und_alter_bestand` | Speichern, Laden, Projekte ohne das neue Feld |
| `auswertung_folgt_dem_modell` | Zwischenspeicher und Neuberechnung nach einem Auftrag |

## Grenzen

- Gekrümmte Wände, abweichende Wandköpfe und an das Dach angepasste Wände werden mit gerader Achse und einer Höhe gerechnet und als Hinweis genannt.
- Decken- und Wandflächen sind Achsmaße. Anschlüsse, Fugen, Wanddicken und Bauteilaufbauten sind nicht bewertet.
- Halbebenen gehören zum Abschnitt ihres Raums. Ihr Boden ist keine eigene Grenze.
- Räume mit einem frei stehenden Raum im Inneren und offene Wandzüge liefert die Raumerkennung nicht. Solche Bereiche erscheinen als „kein Raum erkannt“.
- Grenzt eine Wand an mehrere Paare, gilt ihr Beleg für alle. Verschiedene Anforderungen je Paar sind noch nicht möglich.
- Ohne mehrschichtige Decke zeichnet das Modell die schematische Geschossplatte über einem Luftraum geschlossen. Die Grenze zählt den Bereich als offen und nennt das als Hinweis.
- Durchdringungen kommen nur aus dem Leitungsnetz. Dosen, Einbauten und Leitungsenden in der Wand fehlen.

## Offene Punkte

- Übersetzen, Tests ausführen und am laufenden Programm in Deutsch bei schmaler und breiter Ansicht prüfen.
- Bilder für Grundriss und Schnitt nach dem ersten Lauf ergänzen.
- Ausgabe in Plan-PDF, Listen und IFC ist nicht Teil dieses Pakets.
- Treppenraum als eigener Prüffall. Die Treppenöffnung ist abgeleitet, aber noch ohne Test.
