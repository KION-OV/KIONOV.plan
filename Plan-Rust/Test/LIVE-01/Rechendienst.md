# LIVE-01 · Rechendienst und Kennzahlenleiste

**Stand: Entwurf. Die Tests sind geschrieben, aber noch nicht gelaufen. Zeiten sind noch nicht gemessen.**

- **Rechendienst** (`src/mitrechnung/dienst.rs`): vergleicht je Bild den Modellstand, wartet 120 ms Ruhe, kopiert das Projekt einmal und rechnet jedes Fach in einem eigenen Thread. Ein neuer Stand bricht alte Läufe ab. Je Fach läuft höchstens eine Rechnung. Ein Absturz bleibt auf sein Fach begrenzt.
- **Leiste** (`leiste.rs`, `anzeige.rs`, `einzelheiten.rs`): Baukosten, Tragwerk, Energie, Raumluft und Hinweise über der Statuszeile. Ein überholter Wert trägt den Zusatz „alter Stand“. Fehlen Preise, steht „bisher“ vor dem Betrag. Ein Klick öffnet die Einzelheiten, „Bauteil zeigen“ führt zum Bauteil.
- **Ausgeblendet** ruht der Dienst. Die Wahl gilt je Gerät und nicht je Projekt.

Die [Sollwerte](Pruefblatt.csv) sind von Hand mit künstlichen Preisen gerechnet: 100 € je Meter Wand und 500 € je Quadratmeter Fenster.

`--mitrechnung-test` misst am Referenzwohnhaus und schreibt `Messung.json`. Ziele: Kopie bis 16 ms, Kosten bis 300 ms, übrige Fächer bis 2 s. Ein Fach mit der Güte „Offen“ hat sein Ziel nicht belegt.

Grenze: Änderungen am Projektbuch ohne Schritt im Verlauf lösen keine neue Rechnung aus.
