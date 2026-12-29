# PLN-05 · Abgeleitete Pläne und Abwicklungen

Stand 29. Dezember 2026

## Ergebnis

Lageplan, Grundrisse, Schnitte, vier Ansichten und Wandabwicklungen entstehen als Planblätter aus einem festgehaltenen Modellstand. Ändert sich das Modell, meldet jedes betroffene Blatt, dass es veraltet ist. „Alle nachführen“ hebt die Blätter in einem Schritt auf den heutigen Stand.

Programm und Tests sind geschrieben. **Die Tests sind noch nicht gelaufen und die Prüfbilder nicht aufgenommen.** Das folgt im gemeinsamen Block.

## Umfang

| Teil | Verhalten |
|---|---|
| Plansatz anlegen | Lageplan `L-01`, je Geschoss ein Grundriss, Schnitt A–A, ein Blatt mit vier Ansichten, je benannter Schnittlinie ein Blatt `S-01`. Vorhandene abgeleitete Blätter bleiben, nur fehlende kommen dazu. |
| Wände abwickeln | Blatt `W-01` für einen gewählten Raum. Wände a, b, c … von innen gesehen im Uhrzeigersinn, mit Öffnungen, Maßketten, Höhen und einem kleinen Übersichtsplan. |
| Format | Der übliche Maßstab gilt zuerst, dann das kleinste Format von A3 bis A1. Reicht A1 nicht, folgt der nächstkleinere Maßstab. |
| Modellstand | Nummer und Datum stehen im Schriftfeld. Der Stand liegt gepackt im Projekt, gleiche Stände werden geteilt, nicht mehr gebrauchte entfernt. |
| Veraltet | Die Blattliste zeigt den Hinweis in Rot, das Blatt trägt „VERALTET“. PDF bleibt möglich, ein Ausgabestand erst nach dem Nachführen. |
| Nachführen | Alle Blätter oder ein einzelnes. Ein laufendes Blatt lässt sich ebenfalls auf einem Stand festhalten. |
| Höhen | Schnitt und Lageplan zeigen Traufe und First. Die Ansichten zeigen Fußböden, Dachplatte, Traufe und First. Eng liegende Koten rücken auseinander, ihre Linie führt auf die wahre Höhe. |
| Dach | Die Ansichten zeichnen jetzt die Dachflächen. Bisher fehlten sie. |
| Verweise | Grundriss und Lageplan zeigen auf Schnitte und Ansichten, Grundriss und Abwicklung aufeinander. Die Nummer im Zeichen folgt jeder Umnummerierung. |

Hand und KI-Agent nutzen dieselbe Operation (`planbuch::Auftrag` mit `ableiten`, `abwicklung`, `nachfuehren`). Jeder Auftrag ist ein Schritt im Verlauf.

### Wann ein Blatt veraltet ist

Verglichen wird die fertige Zeichnung aus dem Stand mit der Zeichnung aus dem heutigen Modell. Eine Änderung, die auf dem Blatt nicht zu sehen ist, macht es nicht alt. Blattnummern in Verweiszeichen zählen nicht mit, ebenso wenig das gerade aktive Geschoss.

### Ältere Projekte

Bestehende Blätter haben keinen Stand und folgen wie bisher laufend dem Modell. Sie bekommen keine neuen Höhenkoten und keine neuen Verweiszeichen in Grundriss und Ansicht, damit ihr Platzbedarf bleibt. Zwei Dinge ändern sich auch dort: Die Ansichten zeigen das Dach, der Schnitt zeigt die Traufhöhe. Nach einer früheren Ausgabe können diese Ansichten deshalb einmalig Wolken tragen. Eine Ansicht mit hohem Dach kann mehr Platz brauchen, die vorhandene Prüfung meldet einen Überlauf vor dem Schreiben.

Eine Datei mit abgeleiteten Blättern lässt sich in einer früheren Programmversion nicht öffnen.

## Handrechnung

Vor dem ersten Lauf festgelegt, maschinenlesbar in [Pruefblatt.csv](Pruefblatt.csv). Grundlage ist das Referenzwohnhaus nach dem Neubau, lichte Höhen 2,73 / 2,73 / 2,50 m, Deckenpaket 0,33 m, Dachplatte 0,20 m.

| Größe | vorher | nachher | Rechnung |
|---|---|---|---|
| Traufe Haupthaus | +6,267 | +6,467 | 3,06 + 2,50 + 0,20 + 0,415 / cos 35° (0,507), auf Millimeter gerundet |
| First Haupthaus | +9,544 | +9,744 | 6,267 + 4,68 · tan 35° (3,277) |
| Traufe Anbau | +3,125 | +3,125 | 2,73 + 0,389 / cos 10° (0,395) |
| First Anbau | +3,825 | +3,825 | 3,125 + 3,97 · tan 10° (0,700) |
| Fußboden UG / EG / OG | −3,060 / ±0,000 / +3,060 | unverändert | 2,73 + 0,33 |
| Oberkante Dachplatte | +5,760 | unverändert | 3,06 + 2,50 + 0,20 |
| Blätter | 7 | 7 | 1 Lageplan, 3 Grundrisse, 1 Schnitt, 1 Ansichten, 1 Abwicklung |
| davon veraltet | 0 | 3 | Lageplan, Schnitt, Ansichten |

Dazu zwei Maße auf dem Papier:

- Schnittlinie von y = −1 bis 10 m im Grundriss 1:100: 11 m / 100 = 110 mm.
- Abwicklung des Raums Südwest im Erdgeschoss 1:50. Licht 3,76 × 2,86 m, also 2 · 6,62 m = 13,24 m. Das sind 264,8 mm Breite und bei 2,73 m Höhe 54,6 mm.

### Blattverweise

| Blatt | Verweise |
|---|---|
| `L-01`, `A-01`, `A-03` | Schnitt A zweimal auf `A-04`, vier Ansichten auf `A-05` |
| `A-02` Erdgeschoss | dieselben, dazu W auf `W-01` |
| `W-01` | G auf `A-02` |

## Tests

In `src/planbuch/ableitungstest.rs`, geschrieben und noch nicht ausgeführt:

1. Höhen im Modell und oberste Dachkante der Ansicht gegen das Prüfblatt, vor und nach der Änderung.
2. Abnahme: Traufe um 0,20 m heben. Drei Blätter sind veraltet und zeigen bis zum Nachführen die alten Höhen. Danach stehen alle neuen Höhen und keine alten auf Schnitt, Ansichten und Lageplan, alle Verweise nennen ihr Zielblatt. Rücknahme und Wiederholung.
3. Umnummerierung: Die Zeichen folgen, das Blatt gilt nicht als veraltet.
4. Papiermaße von Schnittlinie und Abwicklung.
5. Speichern und Öffnen, Wechsel des aktiven Geschosses.
6. Blätter ohne Stand bleiben in der Datei unverändert.
7. Einzelnes Blatt nachführen, laufendes Blatt festhalten, unbekannte Nummer.
8. Fehlende Schnittlinie: klare Meldung, das Planbuch bleibt unverändert.
9. Benannte Schnittlinie durch Haupthaus und Anbau.
10. Fehlender oder beschädigter Stand.
11. Agent und Hand liefern dasselbe Planbuch.
12. Auseinanderrücken enger Koten.

Prüfbilder sind in `src/fensterprobe/planbild.rs` vorbereitet: Lageplan, Grundriss, Schnitt, Ansichten, Abwicklung, veraltet und nachgeführt.

## Schnittstelle für weitere Blattarten

Beschrieben in `src/planbuch/blattarten.rs`. Ein Fachmodul legt eine `static BLATTART: Blattart` an und trägt sie mit einer Zeile in `BLATTARTEN` ein.

| Feld | Bedeutung |
|---|---|
| `name` | Dauerhafter Name in der Projektdatei, nach der Veröffentlichung nicht mehr ändern |
| `kuerzel` | Anfang der Blattnummer, `L` für `L-01` |
| `massstaebe` | Wählbare Maßstäbe |
| `titel` | Name der Zeichnung in der Sprache des Blatts |
| `angebot` | Was sich aus dem Modell zeichnen lässt, mit Kennung, Startmaßstab und `im_satz` für den Plansatz |
| `zeichnen` | Liefert Bild in Papiermillimetern, Verweise und offene Angaben |

Platzieren, Schriftfeld, PDF, Modellstand, Veraltet-Meldung, Nachführen, Blattnummern und Wolken übernimmt das Planbuch. `zeichnen` liest nur aus `Vorlage`, denn Modell und Projektdaten können ein früherer Stand sein. Gleicher Stand muss dieselbe Zeichnung ergeben, sonst gilt das Blatt sofort als veraltet.

Seit der ersten Fassung dürfen Objektkennungen 4096 statt 140 Zeichen lang sein, weil der Schlüssel eines Raums alle seine Wände nennt. Bestehende Blattarten müssen nichts ändern.

`planbuch::hoehen` liefert Traufe und First, `geschnitten` die Dächer unter einer Schnittlinie, `kotenreihe` zeichnet Koten neben eine Zeichnung.

## Grenzen

- Die Abwicklung zeigt lichte Rohmaße der Kontur mit Türen und Fenstern. Einbauten, Beläge, Elektrodosen und Leitungen fehlen.
- Räume unter der Dachschräge zeigen die lichte Geschosshöhe und melden, dass keine Geschossdecke darüber liegt. Die Schräge wird nicht abgewickelt.
- Dachflächen in den Ansichten sind nach Tiefe sortiert. Durchdringen sich Dachkörper, kann eine Kante falsch verdeckt sein. Dacheinbauten, Gauben, Rinnen und Solarmodule sind in den Ansichten nicht gezeichnet.
- Ein Dachkörper gilt als verdeckt, sobald eine nähere Wand ihn in Breite und Höhe berührt. Dann entfallen auch seine Koten in dieser Ansicht.
- Findet eine Traufkote im Schnitt keinen freien Platz, entfällt sie wie andere Koten dort. Am Referenzwohnhaus ist Platz vorgesehen.
- Wird ein Raum durch andere Wände begrenzt, bekommt er einen neuen Schlüssel. Seine Abwicklung meldet dann, dass es den Raum nicht mehr gibt, und muss neu abgeleitet werden.
- Fehlt der Gegenstand einer Ansicht, führt „Alle nachführen“ kein Blatt nach und nennt das Blatt. Die Ansicht muss zuerst vom Blatt.
- Jeder Stand vergrößert die Projektdatei. Die Grenze liegt bei 32 MiB gepackt für alle Stände.
- Alle Blätter sind Entwürfe ohne Ausführungsfreigabe.

## Offener Prüfstand

- Tests im gemeinsamen Block ausführen.
- Prüfbilder aufnehmen und auf Lesbarkeit prüfen, besonders enge Koten in den Ansichten und Verweiszeichen neben Maßketten.
- PDF des Plansatzes in vier Sprachen ansehen und 1:100 auf Papier nachmessen.
- Bedienung mit einem großen Modell prüfen. Ein abgeleitetes Blatt wird für den Vergleich zweimal gezeichnet.
