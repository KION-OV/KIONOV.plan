# KOD-03 · Referenzstände der eigenen Fachmodelle

Stand 23. Dezember 2026

## Prüfstand

Der Code und 15 neue Tests sind geschrieben, aber noch nicht übersetzt und noch nicht ausgeführt. Die Tabellen unten nennen deshalb die vorgesehene Prüfung, kein Ergebnis. Die bestandenen Prüfungen aus KOD-02 stehen in [Fachmodelle.md](../KOD-02/Fachmodelle.md) und gelten für den Stand vor dieser Änderung.

## Abgrenzung

PLAN führt Referenzstände nur für seine vier eigenen Fachmodelle Architektur, Tragwerk, Elektro und Gebäudetechnik. Fremde Modelle einpassen, ihre Revisionen vergleichen und Kollisionen prüfen leistet KIONOV.coordinate. PLAN rechnet hier keine Lage um und verschiebt kein Modell.

## Umfang

Ein Referenzstand hält zur letzten Freigabe eines Fachmodells fest, welchen Inhalt sie hatte und welcher Lagebezug dabei galt. Er steht im Dialog Datei → Fachmodelle unter dem jeweiligen Fachmodell.

| Teil | Verhalten |
| --- | --- |
| Freigegebene Revision | Nummer und unveränderliche Kennung der Freigabe. Unveröffentlichte Änderungen lassen sich nicht festhalten |
| Fingerabdruck | Prüfwert des freigegebenen Fachinhalts aus der Freigabekette |
| Lagebezug | Vollständiger Vermessungsbezug des Projekts aus KER-08 mit Transformation, Pass- und Kontrollpunkten. Mindestens ein Kontrollpunkt ist nötig |

| Anzeige | Bedeutung |
| --- | --- |
| Aktuell | Freigabe, Fingerabdruck und Lagebezug stimmen überein |
| Veraltet | Der Fingerabdruck weicht ab, es gibt eine neue Freigabe oder Angaben zur Vermessung wurden ohne Lageänderung bearbeitet |
| Blockiert | Koordinatensystem, Höhenbezug, Nullpunkt, Drehung oder Maßstab weichen ab, ein Punkt wurde verschoben oder ein Kontrollpunkt fehlt |

Bei „blockiert“ nennt der Dialog jede Abweichung mit Betrag. Ein neuer Referenzstand ist dann gesperrt, bis der Inhaber des Schreibrechts genau den angezeigten Bezug bestätigt. Die Bestätigung gilt nur für dieses eine Fachmodell und verschiebt nichts.

Es gibt keine zulässige Abweichung. Jede Änderung über einem Tausendstel Millimeter wird gemeldet. Kleinere Unterschiede sind Rechenrauschen bei großen Landeskoordinaten.

### Hinweis zum Projektformat

Der Hinweis auf ältere Programmversionen war in KOD-02 schon vorhanden, aber als Nebensatz ohne Formatnummer. Er steht jetzt mit eigener Überschrift direkt über der Schaltfläche „Fachmodelle einrichten“. Er nennt Projektformat 3, den fehlenden Rückweg in derselben Datei und die Kopie im Format 2.

### Ablage

Die Einträge stehen in der Tabelle `fachreferenzen` als fortlaufende Kette mit Prüfwerten. Sie entsteht erst mit dem ersten Referenzstand. Dateien im Format 3 ohne diese Tabelle bleiben lesbar. Modellinhalt und Dateirevision ändern sich beim Festhalten nicht.

## Prüffälle

Alle Daten sind synthetisch. Noch nicht ausgeführt.

| Abnahme | Test |
| --- | --- |
| Zwei Nullpunkte, von Hand gerechnet | `abweichender_nullpunkt_von_hand_gerechnet` |
| Zwei Nullpunkte, Gegenrechnung ohne die KER-08-Funktionen | `abweichender_nullpunkt_gegen_drehmatrix` |
| Abweichender Nullpunkt sperrt bis zur Bestätigung | `anderer_nullpunkt_blockiert_bis_zur_bestaetigung` |
| Verschobener Kontrollpunkt, auch bei zwei Fachmodellen | `verschobener_oder_fehlender_kontrollpunkt`, `verschobener_kontrollpunkt_blockiert_jedes_betroffene_fachmodell` |
| Abweichender Fingerabdruck gilt als veraltet | `abweichender_fingerabdruck_gilt_als_veraltet` |
| Formathinweis vor dem Einrichten bei 1440, 1280, 1024 und 720 px | `formatwechsel_wird_vor_dem_einrichten_angekuendigt` |

Handrechnung: Festgehalten ist ein Nullpunkt bei E 1000, N 2000, H 100 ohne Drehung. Heute liegt er bei E 1010, N 2000, H 102 mit 90° Drehung. Gemeldet werden Ost 10 m, Nord 0, Höhe 2 m und 90°.

| Weitere Prüfung | Test |
| --- | --- |
| Gleiche Lage bei anderem Ankerpunkt ergibt keinen Befund | `unveraenderter_bezug_ist_ohne_befund` |
| Knapp unter und über dem Rechenrauschen | `grenze_zwischen_rauschen_und_messbarer_verschiebung` |
| Anderes Koordinatensystem oder anderer Höhenbezug | `anderes_system_wird_nicht_in_zahlen_verglichen` |
| Bezug ohne Kontrollpunkt, fehlender Bezug, geänderter Beleg | `bezug_ohne_kontrollpunkt_ist_nicht_verwendbar`, `fehlender_bezug_und_reine_angaben` |
| Festhalten ändert weder Modell noch Dateirevision | `freigabe_fingerabdruck_und_bezug_werden_festgehalten` |
| Veränderte Einträge und fremde Tabellen | `veraenderte_eintraege_werden_erkannt` |
| Dialog aktuell, blockiert und bestätigt in vier Breiten | `dialog_zeigt_aktuellen_und_blockierten_referenzstand` |

```sh
cargo test --locked --offline --release -p kionov-plan fachstand::
cargo test --locked --offline --release -p kionov-plan dateien::fachmodelle::
```

## Grenzen

- Die Prüfung ersetzt keine Freigabe der Vermessung. Ob ein geänderter Bezug richtig ist, entscheidet der Mensch bei der Bestätigung.
- „Blockiert“ sperrt den neuen Referenzstand. Speichern und Veröffentlichen des Fachmodells bleiben möglich.
- Ohne Vermessungsbezug mit Kontrollpunkt gibt es keinen Referenzstand.
- „Speichern unter“ erzeugt eine Kopie im Format 2 ohne Fachmodelle und ohne Referenzstände.
- Programmstände, die nur KOD-02 enthalten, weisen eine Datei mit `fachreferenzen` ab.

## Offene Punkte

- Übersetzen, Tests ausführen und den Dialog am laufenden Programm ansehen, auch bei 720 px.
- Festhalten ist nur im Dialog möglich. Der KI-Agent hat dafür noch keine Aktion.
- Festhalten und Bestätigen laufen nicht über Rückgängig. Frühere Einträge bleiben in der Kette, lassen sich im Dialog aber nicht ansehen.
