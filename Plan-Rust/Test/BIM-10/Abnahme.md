# BIM-10 · Abnahme veränderliche Wände

Stand 17. Dezember 2026. Alle Prüffälle verwenden synthetische Beispiele. Die Tests stehen in [abnahme.rs](../../src/baukoerper/wandform/abnahme.rs).

```sh
cargo test --locked --release -p kionov-plan baukoerper::wandform
```

## Was neu ist

- **Wandformen im Projekt.** `Volumes.forms` speichert je Wand Bogen, Anlauf, Enddicke, Endhöhe, Dachanschluss, Materialwechsel und schräge Laibungen. Ältere Projekte ohne Wandform bleiben unverändert, die KPLAN-Datei enthält das Feld nur bei Bedarf.
- **Eine Fachoperation** in [vorgang.rs](../../src/baukoerper/wandform/vorgang.rs): `wandform_pruefen` liefert Vorher- und Nachher-Mengen und neu belegte Stellplätze, `wandform_uebernehmen` schreibt einen einzigen Schritt in die Projektgeschichte. `wandform_setzen` verbindet beides für Bedienung und Agent. Strg+Z nimmt den Schritt zurück.
- **Modellprüfung bei jeder Änderung.** Die Fundamentbindung prüft vor jeder Übernahme auch die Wandformen. Eine Wand mit Form lässt sich erst nach dem Lösen der Form löschen. Eine verschobene Öffnung, die nicht mehr zur Laibung passt, wird abgewiesen.
- **Schnitt und Grundrissumriss** in [schnitt.rs](../../src/baukoerper/wandform/schnitt.rs) aus denselben Funktionen wie Netz und Aufmaß.
- **Mengenauszug.** Für Wände mit eigener Form führt [mengen.rs](../../src/mengen.rs) beide Seiten getrennt (rechts und links in Richtung A → B), die Laibungen und das Körpervolumen. Die bisherige Achszeile bleibt daneben stehen.

## Prüffälle

| Nr. | Abnahmepunkt | Test | Ergebnis |
|---|---|---|---|
| 1 | Geneigte Wand unter Dach mit schräger Laibung: Geometrie, 3D-Körper, Schnitt, Mengen | `abnahme_1_geneigte_wand_unter_dach_mit_schraeger_laibung` | siehe Prüfstand |
| 2 | Nettoflächen beider Seiten abzüglich Öffnungen, mit Laibungen | `abnahme_2_nettoflaechen_beider_seiten_mit_laibungen` | siehe Prüfstand |
| 3 | Lokale Ausnahmen bei Typänderung, neu belegte Stellplätze | `abnahme_3_lokale_ausnahme_und_neu_belegte_stellplaetze` | siehe Prüfstand |
| 4 | Achsmaß und Modellmenge an einer Innenwand mit Tür, Sturz und Putz | `abnahme_4_innenwand_achsmass_und_modellmenge` | siehe Prüfstand |
| 5 | Bogen, variable Dicke und Oberkante über eine Fachoperation mit Rücknahme | `abnahme_5_bogen_dicke_oberkante_ueber_fachoperation_mit_ruecknahme` | siehe Prüfstand |

### 1 · Geneigte Wand unter dem Pultdach

Wand 6,00 m, 300 mm dick, Anlauf 80 mm je Meter, Kopf 20 mm unter einer Dachfläche mit 17°. Fenster 1,20 × 1,30 m, Brüstung 0,90 m, die Laibung ist außen um 150 mm (A) und 100 mm (B) aufgeweitet.

- Die Oberkante liegt an beiden Wandseiten und in der Mitte auf der Dachunterseite abzüglich Fuge (Toleranz 1e-10 m).
- Das Netz ist geschlossen, jede Kante kommt genau zweimal in Gegenrichtung vor. Netzvolumen, Brutto minus Öffnungskörper und Aufmaß stimmen überein.
- Die Laibungsflächen verbinden die äußere Station 1,85 m mit der inneren 2,00 m und 3,30 m mit 3,20 m.
- Schnitt durch Fenstermitte, durch die Aufweitung und neben der Öffnung gegen Handrechnung. Der Anlauf verschiebt die Teilflächen, ändert ihre Fläche aber nicht.
- Das Integral der Schnittflächen entlang der Achse ergibt das Modellvolumen.

### 2 · Nettoflächen beider Seiten

Dieselbe Wand. Der Öffnungsabzug außen beträgt 1,45 × 1,30 m × √(1 + 0,08²), innen 1,20 × 1,30 m × √(1 + 0,08²). Die unabhängige Kontrolle summiert die Dreiecke des 3D-Körpers je Fläche: Außenseite, Innenseite und Laibungen (Leibungen, Brüstung, Sturz). Der Mengenauszug zeigt dieselben Werte nach Übernahme über die Fachoperation.

### 3 · Lokale Ausnahme und Stellplätze

Raumentwurf mit Einrichtung. Für jede Wand wird geprüft, ob eine zum Ende 500 mm breitere Form einen Stellplatz neu überdeckt. Mindestens eine Wand meldet „Stellplatz prüfen“, die Übernahme ohne Bestätigung wird abgewiesen und ändert nichts. Eine schlankere Form mit Holzoberfläche ab Wandmitte bleibt als lokale Ausnahme bestehen, wenn die Wanddicke über die gemeinsame Operation `Op::Set` um 20 mm wächst: Anfangsdicke folgt dem Modell, die lokale Enddicke bleibt. Rücknahme stellt beides her.

**Grenze.** Der Test ändert die Wanddicke über `Op::Set`, wie es die Typübernahme am Modell tut. Den Typdialog selbst (`typen::Edit`) kann ein Test außerhalb von `src/typen` nicht ansteuern, weil `Edit`, `Row` und `Preview` modulprivat sind. Lokale Typausnahmen und Stellplätze prüfen dort bereits `twelve_windows_two_independent_exceptions_and_quantities_survive_reload`, `ordinary_edits_pin_only_the_affected_dimension_and_project_undo_is_atomic` und `buero_hanghaus_moebelkollision`. Ein gemeinsamer Fall „Wandtyp ändern bei vorhandener Wandform“ braucht einen Test in `src/typen` (Bereich `typwahl-zeichnen`).

### 4 · Innenwand mit Tür, Sturz und Putz

Freistehende Wand 4,00 × 2,80 m, Ziegel 250 mm, beidseitig 15 mm Putz, Tür 0,90 × 2,10 m, Sturzbereich 1,20 × 0,20 m.

| Rechenweg | Fläche je Seite | Volumen |
|---|---:|---:|
| Achse im Mengenauszug | 11,20 − 1,89 = 9,31 m² | 2,6068 m³ |
| Schichtgeometrie (`schichten::wandform`) | 9,31 m² | – |
| Wandformkörper | 9,31 m² | 2,6068 m³ |
| Schichten: Ziegel ohne Sturz + Sturz + Putz | – | 2,2675 + 0,06 + 0,2793 = 2,6068 m³ |

Laibungen am Wandformkörper: 2 × 2,10 × 0,28 + 0,90 × 0,28 m². Der Putz entspricht 15 mm auf beiden Nettoseiten. Laibungsputz ist im Schichtaufbau nicht enthalten.

### 5 · Fachoperation mit Rücknahme

Wand 6,00 m mit Fenster. Erster Schritt: Stich 0,60 m, Dicke 360 → 240 mm, Oberkante 3,00 → 3,60 m. Zweiter Schritt: zusätzlich Anlauf und schräge Laibung. Abgewiesen ohne Änderung: zu großer Stich, unveränderte Form, fehlende Wand, Löschen einer Wand mit Form. Zwei Rücknahmen führen zum Ausgangsstand, zwei Wiederholungen zurück. KPLAN speichert und lädt die Form. Das Lösen der Form läuft über dieselbe Operation und lässt sich zurücknehmen.

## Prüfstand am 17. Dezember 2026

Windows, Debug, GNU-Toolchain, gemeinsamer Arbeitsstand auf `main` mit den laufenden Änderungen der parallelen Sitzungen. Gezielte Läufe, kein Gesamtlauf:

| Filter | Ergebnis |
|---|---|
| `baukoerper::wandform` | 10 bestanden (5 Abnahmetests, 5 bestehende Geometrietests) |
| `baukoerper` | 36 bestanden |
| `mengen` | 12 bestanden |
| `schichten` | 19 bestanden |
| `typen::` | 26 bestanden |

Der Gesamtlauf, die Release-Prüfung und eine Fensterprobe stehen aus und laufen bei der Koordination.

## Offen

- **Darstellung in 3D.** Seit dem 29. Dezember 2026 zeigt das 3D-Bild gerade Wände bis an ihre schräge Oberkante. Gebogene und geneigte Wände erscheinen dort weiter gerade.
- **Darstellung.** Stand der Abnahme vom Dezember: GPU-Bild, Gebäudeschnitt (`schnittbild`) und IFC verwenden für Wände noch die bisherige Schichtgeometrie. Netz und Schnitt der Wandform stehen bereit, die Anbindung liegt außerhalb des BIM-10-Dateibereichs.
- **Bedienung.** Es gibt noch keinen Dialog und keinen Agentenbefehl, der `wandform_setzen` aufruft. Die Studie im Gespräch (`begleitung/gespraech/wandform.rs`) ändert das Modell weiterhin nicht.
- **Anschlüsse.** Wandformen berücksichtigen keine Stöße mit Nachbarwänden, keine Schichtfolge und keinen Laibungsputz. Die Seitenflächen gelten für den einschaligen Körper.
- **Stellplätze.** Die Prüfung vergleicht den Grundrissumriss der Wand bis zur Möbelhöhe mit dem Möbelumriss. Öffnungen werden dabei nicht ausgespart. Eine Verschiebung der Möbel bietet die Wandform nicht an.
- **Typdialog.** Ein gemeinsamer Test mit `typen::Edit` und vorhandener Wandform, siehe Punkt 3.

## Einschätzung

Die Punkte 1, 2, 4 und 5 sind am Modell und im Mengenauszug nachgewiesen. Punkt 3 ist für Wandformen nachgewiesen. Den Typdialog selbst hat dieser Test nicht angesteuert. BIM-10 kann nach dem gemeinsamen Gesamttest auf **In Prüfung** gehen, mit drei benannten Vorbehalten: ein Test im Typdialog bei vorhandener Wandform, die Anbindung von Bild, Schnittbild und IFC an die Wandform und ein Bedienweg in Dialog und Agent. Die Abnahme selbst setzt die Sichtprüfung im Fenster voraus.
