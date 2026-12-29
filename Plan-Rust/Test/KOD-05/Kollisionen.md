# KOD-05 · Kollisionen und Wartungsräume

Stand 29. Dezember 2026

## Prüfstand

Die Sollwerte unten sind von Hand gerechnet und standen vor dem ersten Lauf fest. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen.

## Umfang

„Koordination → Kollisionen & Wartungsräume“ prüft alle Strecken des Leitungsnetzes in allen Geschossen.

| Befundart | Bedeutung |
| --- | --- |
| Überschneidung | Eine Leitung und ein Bauteil oder zwei Leitungen belegen denselben Raum |
| Wartungsbereich | Ein Bauteil, ein Möbel oder eine Leitung steht im freizuhaltenden Raum |
| Mindestabstand | Der gemessene lichte Abstand ist kleiner als die eingetragene Vorgabe |

Geprüft wird gegen Wände, Geschoss- und Dachplatten, Treppen, Baukörper, Stützen, Träger, Möbel und andere Leitungen. Wände, Platten, Treppen und Körper rechnet unverändert die Prüfung aus KOD-01.

Mindestabstände und Maße der Wartungsbereiche trägt ein Mensch mit Quelle ein. Das Programm schlägt keine Werte vor. Fehlt eine Vorgabe, steht sie unter „Nicht vollständig geprüft“, und es gilt nur die Prüfung auf Überschneidung.

### Ausnahmen

Eine geprüfte Ausnahme braucht Begründung, Beleg mit Stand, Name der prüfenden Person und Datum. Sie hält den Stand beider Beteiligten fest, beim Mindestabstand auch die Vorgabe. Ändert sich davon etwas, verfällt sie. Die Liste nennt das geänderte Bauteil, und der Befund ist wieder offen. Die Rücknahme der Änderung stellt den geprüften Stand und damit die Ausnahme wieder her.

Eine Durchbruchsanfrage aus KOD-01 erscheint als „Durchbruch angefragt“. Sie ersetzt keine Ausnahme.

### Bedienung und Ablage

Mindestabstand, Wartungsbereich und Ausnahme sind Fachoperationen mit je einem Rücknahmeschritt. Oberfläche und KI-Agent nutzen dieselben. Die Anleitung des Agenten verlangt für eine Ausnahme Begründung, Beleg, Person und Datum aus dem Auftrag. Die Übernahme bestätigt ein Mensch. Namen prüfender Personen stehen nicht in den Daten für den Agenten.

Die Prüfung rechnet auf einer Kopie im Hintergrund, nachdem das Modell kurz unverändert blieb. Eine weitere Änderung bricht sie ab.

Die Angaben stehen im Projekt unter `kollisionen`. Ohne Angaben fehlt das Feld in der Datei, ältere Projekte öffnen sich wie bisher. Befunde werden nicht gespeichert.

## Handrechnung

Zwei Wände mit 0,24 m Dicke auf Y 0,00 und Y 4,00, je 6,00 m lang.

**Überschneidung.** Ein Zuluftkanal 250 × 150 mm läuft bei X 2,00 von Y −2,00 bis Y 2,00 in 2,40 m Höhe. Er kreuzt die erste Wand bei X 2,00 und Y 0,00. Soll ist eine Überschneidung.

**Wartungsbereich.** Der Filterzugang ist 0,80 m breit, 0,90 m tief und 2,00 m hoch. Er beginnt 0,40 m rechts vom Anschluss bei X 2,00 und Y 2,00.

- Bereich: X 2,00 + 0,40 = 2,40 bis 2,40 + 0,90 = 3,30, Y 2,00 ± 0,40 = 1,60 bis 2,40
- Stütze 0,30 × 0,30 m auf X 3,00 und Y 2,20: X 2,85 bis 3,15, Y 2,05 bis 2,35

Die Stütze steht vollständig im Bereich. Soll ist ein Befund „Zugang verstellt“, keine Überschneidung.

**Mindestabstand zum Bauteil.** Ein Kabelweg 60 × 40 mm läuft bei Y 3,80 neben der zweiten Wand. Abstand: 4,00 − 0,12 − 3,80 − 0,03 = 0,05 m, also 50 mm. Gefordert sind im Prüffall 100 mm. Soll ist ein Befund mit 50 zu 100 mm.

**Mindestabstand zwischen Leitungen.** Ein zweiter Kabelweg läuft bei X 2,40. Abstand zum Kanal: 2,40 − 2,00 − 0,125 − 0,03 = 0,245 m, also 245 mm. Mit 200 mm Vorgabe für Zuluft bleibt er ohne Befund. Mit zusätzlich 300 mm für Elektro gilt der größere Wert, Soll ist ein Befund.

Die Vorgaben von 100, 200 und 300 mm und die Maße des Filterzugangs sind erfundene Prüfwerte und keine Empfehlung.

**Referenzhotel.** Das Hotel hat kein Leitungsnetz. Der Test ergänzt ein synthetisches.

| Ort | Eingabe | Soll |
| --- | --- | --- |
| Erdgeschoss | Kanal bei X 13,00 von Y 5,00 bis 9,00 in 2,80 m Höhe | Überschneidung mit beiden Flurwänden auf Y 6,00 und 8,00 |
| 1. Obergeschoss | Kabel bei Y 6,18, Wandfläche bei 6,00 + 0,10 = 6,10 | 6,18 − 0,03 − 6,10 = 0,05 m, Mindestabstand 50 zu 100 mm |
| 2. Obergeschoss | Wartungsbereich im Flur, Y 6,40 ± 0,40 = 6,00 bis 6,80 | Flurwand ragt bis Y 6,10 in den Bereich |

Soll sind genau diese vier Befunde, unabhängig vom gezeigten Geschoss. Eine 10 mm niedrigere Zimmertür in der Flurwand des 1. Obergeschosses hebt nur die Ausnahme zum Kabel auf.

## Prüffälle

| Abnahme | Test in `kollision` |
| --- | --- |
| Je Befundart ein handgerechneter Fall | `je_befundart_ein_handgerechneter_fall` |
| Lage des Wartungsbereichs | `raum_des_wartungsbereichs` |
| Abstand zwischen zwei Leitungen | `abstand_zwischen_zwei_leitungen` |
| Fehlende Vorgaben bleiben offen | `fehlende_vorgaben_bleiben_offen` |
| Verfall bei Änderung jedes Beteiligten, Rücknahme | `ausnahme_verfaellt_mit_jedem_beteiligten` |
| Pflichtangaben und erledigte Ausnahmen | `ausnahme_braucht_befund_begruendung_und_beleg` |
| Rücknahme und feste Nummern | `ein_ruecknahmeschritt_je_vorgang_und_feste_nummern` |
| Fehlender Anschluss | `bereich_ohne_anschluss_ist_nicht_geprueft` |
| Speichern, Öffnen und ältere Datei | `speichern_oeffnen_und_alte_datei` |
| Hintergrund und Meldung beim Verfall | `die_pruefung_laeuft_im_hintergrund` |
| KI-Agent | `agent_nutzt_dieselben_operationen` |
| Referenzhotel | `referenzhotel` |
| Tür oder Fenster hebt den Befund nicht auf | `oeffnung_in_der_wand_bleibt_ein_befund` |

Prüfbilder: `Kollisionen-Befunde`, `Kollisionen-Grundriss`, `Kollisionen-Ausnahme`, `Kollisionen-Ausnahme-verfallen`, `Kollisionen-Wartungsbereich`.

## Grenzen

- Fremde IFC-Modelle prüft KIONOV.coordinate. Dessen Regeln sind hier nicht nachgebaut. Die Bibliothek enthält Bauteile und Baustoffe, aber keine Abstands- oder Wartungsregeln.
- PLAN gibt keine Mindestabstände und Wartungsmaße vor. Ob ein eingetragener Wert fachlich richtig ist, prüft das Programm nicht.
- Der Abstand wird je Achse gemessen. An Ecken kann er deshalb zu klein ausfallen, höchstens um den Faktor √3 bei Versatz in allen drei Richtungen. Das ergibt einen Befund zu viel, aber keinen zu wenig.
- Maßgebend ist das eingetragene Außenmaß der Strecke. Dämmung, Schellen und Formstücke gehören in dieses Maß oder in die Vorgabe.
- Geräte haben im Leitungsnetz keinen Körper. Der Wartungsbereich hängt am Anschluss oder an einer freien Stelle. Den Weg dorthin und den Schwenkraum von Türen prüft das Programm nicht.
- Profile von Stützen gelten als umschließendes Rechteck.
- Ein Kanal durch eine Tür oder ein Fenster bleibt eine Überschneidung. Den hergestellten Durchbruch führt KOD-06.
- Jede Änderung an einer beteiligten Wand hebt die Ausnahme auf, auch eine Öffnung weit entfernt von der Leitung. Das ist bewusst streng.
- Öffnungen in Geschoss- und Dachplatten stammen aus BIM-47. An Schornstein, Aufzug und Rampe bleibt die Platte ein Hindernis, weil diese Bauteile hier noch keinen eigenen Körper haben.
- Die Varianten aus KOD-01 kennen Stützen, Träger und Möbel weiterhin nicht.
- Wartungsbereiche stehen im Grundriss, nicht in 3D und nicht in der IFC-Datei. Die Auslassung nennt der IFC-Export.
- Außenleitungen aus LAND-10 sind nicht einbezogen.

## Offen

Testlauf, Aufnahme und Sichtprüfung der Bilder, Rechenzeit an einem großen Leitungsnetz, Praxistest mit Fachplanung und echten Herstellerangaben.
