# KOD-03 · Referenzstände und Ausrichtung

Stand 23. Dezember 2026

## Prüfstand

Der Code und 17 neue Tests sind geschrieben, aber noch nicht übersetzt und noch nicht ausgeführt. Die Tabellen unten nennen deshalb die vorgesehene Prüfung, kein Ergebnis. Die bestandenen Prüfungen aus KOD-02 stehen in [Fachmodelle.md](../KOD-02/Fachmodelle.md) und gelten für den Stand vor dieser Änderung.

## Umfang

Ein Referenzstand verknüpft die letzte Freigabe eines Fachmodells mit ihrer Quelle, deren Fingerabdruck und deren Lage im Projekt. Er steht im Dialog Datei → Fachmodelle unter dem jeweiligen Fachmodell.

| Teil | Verhalten |
| --- | --- |
| Freigegebene Revision | Nummer und unveränderliche Kennung der Freigabe. Unveröffentlichte Änderungen lassen sich nicht verknüpfen |
| Quelle | Das Fachmodell in diesem Projekt oder eine externe Datei |
| Fingerabdruck | SHA-256 der Datei. Bei einer `.kplan`-Quelle der Prüfwert der freigegebenen Dateirevision, weil ein vergebenes Schreibrecht nur die Bytes ändert |
| Transformation | Quelle → Landeskoordinaten → Projekt, mit den Vermessungsbezügen aus KER-08 auf beiden Seiten |
| Bezug der Quelle | Aus der `.kplan`-Quelle selbst, sonst aus `Vermessung.json` (Grundstück → Vermessung → Bericht sichern). Der Bericht wird mit eigenem Fingerabdruck verknüpft |
| Zulässige Abweichung | Eingabe für Lage und Höhe in Millimetern mit Herkunftsangabe. Es gibt keine Vorgabewerte |

Vor dem Verknüpfen zeigt der Dialog Nullpunkt, Drehung, Maßstab, Zahl der Kontrollpunkte und größte Abweichung. Passt die Ausrichtung nicht, nennt er die Gründe und bietet kein Verknüpfen an.

| Anzeige | Bedeutung |
| --- | --- |
| Aktuell | Freigabe, Projektbezug und Fingerabdruck stimmen, die Kontrollpunkte passen |
| Nicht geprüft | Die Quelle fehlt, ist nicht lesbar oder wurde noch nicht verglichen |
| Veraltet | Fingerabdruck, Freigabe oder Vermessungsbezug des Projekts haben sich geändert |
| Blockiert | Die Ausrichtung ist nicht belegt oder ein Punkt liegt außerhalb der zulässigen Abweichung |

Blockiert wird bei verschiedenem Koordinatensystem oder Höhenbezug, ungültigem Vermessungsbezug, fehlendem gemeinsamem Kontrollpunkt, verschobenem Punkt und einem Maßstab, der das Modell messbar verzerrt. Gemeinsame Punkte werden über ihre Bezeichnung gefunden. Verglichen werden ihre Landeskoordinaten und ihre Lage im Projekt.

### Hinweis zum Projektformat

Der Hinweis auf ältere Programmversionen war in KOD-02 schon vorhanden, aber als Nebensatz ohne Formatnummer. Er steht jetzt mit eigener Überschrift direkt über der Schaltfläche „Fachmodelle einrichten“. Er nennt Projektformat 3, den fehlenden Rückweg in derselben Datei und die Kopie im Format 2.

### Ablage

Die Einträge stehen in der Tabelle `fachreferenzen` als fortlaufende Kette mit Prüfwerten. Sie entsteht erst mit dem ersten Referenzstand. Dateien im Format 3 ohne diese Tabelle bleiben lesbar. Modellinhalt und Dateirevision ändern sich beim Verknüpfen nicht.

## Prüffälle

Alle Daten sind synthetisch. Noch nicht ausgeführt.

| Abnahme | Test |
| --- | --- |
| Zwei Nullpunkte mit Versatz, Drehung und Höhe, von Hand nachrechenbar | `handrechnung_mit_versatz_drehung_und_hoehe` |
| Zwei Nullpunkte im Landessystem, Gegenrechnung ohne die KER-08-Funktionen | `zwei_nullpunkte_im_landessystem_werden_aufgeloest` |
| Verschobener Kontrollpunkt in Quelle, Projekt, Lage und Höhe | `verschobener_kontrollpunkt_blockiert_in_quelle_und_projekt` |
| Derselbe Fall nach Veröffentlichung im Projekt | `verschobener_kontrollpunkt_im_projekt_blockiert_den_referenzstand` |
| Geänderter Fingerabdruck gilt als veraltet | `abweichender_fingerabdruck_gilt_als_veraltet` |
| Formathinweis bei 1440, 1280, 1024 und 720 px vor dem Einrichten | `formatwechsel_wird_vor_dem_einrichten_angekuendigt` |

Handrechnung: Projektnullpunkt E 1000, N 2000, H 100 ohne Drehung. Quellnullpunkt E 1010, N 2000, H 102, X-Achse nach Norden. Der Punkt K1 liegt bei E 1010, N 2004, H 103. In der Quelle ist das X 4, Y 0, Z 1, im Projekt X 10, Y −4, Z 3. Y zeigt im Plan nach unten. Der Quellnullpunkt liegt damit im Projekt bei X 10, Y 0, Z 2, gedreht um 90°.

| Weitere Prüfung | Test |
| --- | --- |
| Genau an der zulässigen Abweichung und knapp darüber | `grenze_der_zulaessigen_abweichung` |
| Anderes System, fehlender Kontrollpunkt, fehlende Herkunft der Abweichung | `fehlende_grundlagen_blockieren_mit_grund` |
| Maßstab mit und ohne messbare Wirkung | `anderer_massstab_blockiert_erst_bei_messbarer_wirkung` |
| Zahlendarstellung | `zahlen_ohne_negative_null` |
| Verknüpfen ändert weder Modell noch Dateirevision | `freigabe_bezug_und_fingerabdruck_werden_verknuepft` |
| Neue Freigabe, offener Arbeitsstand, Führung im Projekt | `neue_freigabe_macht_den_referenzstand_veraltet` |
| Quelle nach der Prüfung geändert, Projekt ohne Vermessungsbezug | `ohne_passende_grundlage_entsteht_kein_eintrag` |
| `.kplan`-Quelle mit eigenem Bezug und fremdem Schreibrecht | `kplan_quelle_bringt_ihren_bezug_mit` |
| Dateien außerhalb des Projektordners | `nur_dateien_im_projektordner_werden_ohne_zutun_geoeffnet` |
| Verknüpfung lösen, veränderte Einträge und fremde Tabellen | `kette_loesen_und_veraenderte_eintraege` |
| Dialog mit aktuellem und veraltetem Stand in vier Breiten | `dialog_zeigt_aktuellen_und_veralteten_referenzstand` |

```sh
cargo test --locked --offline --release -p kionov-plan fachstand::
cargo test --locked --offline --release -p kionov-plan dateien::fachmodelle::
```

## Grenzen

- Der Referenzstand prüft Lage und Unverändertheit. Er übernimmt keine Geometrie aus der Quelle und vergleicht sie nicht mit dem Fachmodell.
- Die Prüfung ersetzt keine Freigabe der Vermessung.
- Zwischen Koordinatensystemen oder Höhenbezügen wird nicht umgerechnet.
- Einen Bezug, der nur in einer IFC-Datei steht, liest dieses Paket nicht. Dafür ist der Vermessungsbericht nötig. Ob er wirklich zum Nullpunkt der Datei gehört, kann das Programm nicht erkennen.
- Quellen außerhalb des Projektordners werden erst nach „Quelle vergleichen“ geöffnet. Bis dahin steht dort „nicht geprüft“.
- Quelldateien sind auf 2 GiB begrenzt.
- „Speichern unter“ erzeugt eine Kopie im Format 2 ohne Fachmodelle und ohne Referenzstände.
- Programmstände, die nur KOD-02 enthalten, weisen eine Datei mit `fachreferenzen` ab.

## Offene Punkte

- Übersetzen, Tests ausführen und den Dialog am laufenden Programm ansehen, auch bei 720 px mit geöffnetem Formular.
- Verknüpfen ist nur im Dialog möglich. Der KI-Agent hat dafür noch keine Aktion.
- Verknüpfen und Lösen laufen nicht über Rückgängig. Frühere Einträge bleiben in der Kette, lassen sich im Dialog aber nicht ansehen.
- Zeit für das Vergleichen großer Quelldateien messen.
