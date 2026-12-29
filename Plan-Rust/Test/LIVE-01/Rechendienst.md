# LIVE-01 · Rechendienst und Kennzahlenleiste

**Stand 29. Dezember 2026: Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Der erste Lauf hatte gezeigt, dass Kennzahlen und Wirkungszeile den Seitenspalten und Fenstern Höhe wegnehmen. Das ist geändert. Zeiten am Referenzwohnhaus stehen hier noch nicht.**

- **Rechendienst** (`src/mitrechnung/dienst.rs`): vergleicht je Bild den Modellstand, wartet 120 ms Ruhe, kopiert das Projekt einmal und rechnet jedes Fach in einem eigenen Thread. Ein neuer Stand bricht alte Läufe ab. Je Fach läuft höchstens eine Rechnung. Ein Absturz bleibt auf sein Fach begrenzt.
- **Erste Rückmeldung**: Ein Fach kann vor der vollen Rechnung Hinweise zum heutigen Stand liefern. Sie erscheinen sofort, ersetzen aber kein Ergebnis und sind kein Bezug für die Änderung.
- **Leiste** (`leiste.rs`, `anzeige.rs`, `einzelheiten.rs`): Baukosten, Tragwerk, Energie, Raumluft und Hinweise über der Statuszeile. Ein überholter Wert trägt den Zusatz „alter Stand“. Fehlen Preise, steht „bisher“ vor dem Betrag. Ein Klick öffnet die Einzelheiten, „Bauteil zeigen“ führt zum Bauteil.
- **Platz**: Kennzahlen und Wirkung des letzten Schritts liegen nur unter der Zeichnung. Palette, Eigenschaften, Agent und schwebende Fenster behalten ihre volle Höhe. Ein Fenster darf die Leiste überdecken, solange es offen ist. Unter 860 Pixel Fensterhöhe oder 1000 Pixel Breite ist die Leiste 34 statt 44 Pixel hoch. Reicht die Breite nicht für fünf lesbare Felder, stehen die übrigen in einem Menü, zum Beispiel „+2“.
- **Sprachbegleitung**: Unter 1000 Pixel Fensterhöhe weicht die Leiste, solange die Begleitung offen ist. Der Knopf „Kennzahlen“ in der Statuszeile holt sie zurück.
- **Ausgeblendet** ruht der Dienst. Die Wahl gilt je Gerät und nicht je Projekt.

Die [Sollwerte](Pruefblatt.csv) sind von Hand mit künstlichen Preisen gerechnet: 100 € je Meter Wand und 500 € je Quadratmeter Fenster.

`--mitrechnung-test` misst am Referenzwohnhaus und schreibt `Messung.json`. Ziele: Kopie bis 16 ms, Kosten bis 300 ms, übrige Fächer bis 2 s. Ein Fach mit der Güte „Offen“ hat sein Ziel nicht belegt.

Grenze: Änderungen am Projektbuch ohne Schritt im Verlauf lösen keine neue Rechnung aus.

## Prüffälle

| Fall | Test in `src/mitrechnung/tests.rs` |
| --- | --- |
| Abnahmefall K1 bis K6 mit Rücknahme und anderem Projekt | `leiste_folgt_jedem_schritt_auch_zurueck_und_beim_projektwechsel` |
| Künstlich langsames Fach, freie Oberfläche, Abbruch | `langsames_fach_laesst_die_oberflaeche_frei_und_bricht_ab` |
| Kein Ergebnis aus dem vorigen Projekt | `ergebnis_des_vorigen_projekts_taucht_nicht_mehr_auf` |
| Mehrere schnelle Schritte, ein Lauf | `schnelle_schritte_ergeben_einen_lauf` |
| Absturz, Fehler, ungültige Zahl | `ein_gescheitertes_fach_betrifft_nur_sich_selbst` |
| Vier Fenstergrößen bis 720 × 640, Sprung zum Bauteil, Esc | `leiste_passt_in_alle_fenster_und_fuehrt_zum_bauteil` |
| Seitenspalte und Fenster behalten ihre Höhe, alle Kennzahlen erreichbar | `seitenspalte_und_fenster_behalten_ihre_hoehe` |
| Leiste weicht der Sprachbegleitung und kommt zurück | `leiste_weicht_der_sprachbegleitung_im_niedrigen_fenster` |
| Zeitziele am Referenzwohnhaus, nur im optimierten Bau | `referenzwohnhaus_rechnet_in_der_vorgegebenen_zeit` |

Die Leiste speichert nichts im Projekt und ändert kein Bauteil. Schritte des KI-Agenten laufen über denselben Verlauf wie Schritte von Hand und lösen deshalb dieselbe Rechnung aus. Einen eigenen Test dafür gibt es noch nicht.

Vier Prüfbilder sind in der Fensterprobe vorbereitet: Leiste, Baukosten, Hinweise und alter Stand.
