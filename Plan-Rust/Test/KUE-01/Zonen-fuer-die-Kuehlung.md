# KUE-01 · Zonen für die Kühlung

**Stand 29. Dezember 2026: Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Prüfbilder der Fenster sind noch nicht aufgenommen.**

Die Kühlung verwendet dieselben Zonen wie Heizung und Energie. Modell, Grenzflächen, Handrechnung und Übergabe beschreibt der gemeinsame Bericht [Thermische Zonen](../ENE-01/Thermische-Zonen.md). Hier steht, was die Kühlung zusätzlich braucht.

## Angaben

- **Konditionierung:** „Beheizt und gekühlt“ kennzeichnet gekühlte Zonen.
- **Kühlsollwert:** eine Raumtemperatur in °C je gekühlter Zone, mit Quelle und Stand. Fehlt er, steht das unter „Offene Punkte“. PLAN schlägt keinen Wert vor.
- **Innere Lasten:** ein Wert in W je Raum für Personen, Geräte und Licht zusammen, mit Quelle und Stand. Er gehört zum Raum. Wechselt der Raum die Zone, zieht der Wert mit und zählt weiter genau einmal.
- **Luftmengen:** je Raum aus den Luftmengen und dem Luftwechsel der Heizlast. Überströmung zählt nur über die Zonengrenze.

Wird eine Zone nicht mehr gekühlt, entfällt ihr Kühlsollwert im selben Schritt. Strg+Z stellt ihn wieder her.

## Abnahme

Zwei Räume mit gemeinsamer Wand und Tür, innere Lasten 120 W und 80 W, Zuluft 60 m³/h im ersten und Abluft 60 m³/h im zweiten Raum. Die Sollwerte L1 bis L5 stehen im [Prüfblatt](../ENE-01/Pruefblatt.csv).

| Größe | Zwei Zonen | Eine Zone |
|---|---|---|
| Innere Last | 120 W und 80 W | 200 W |
| Innere Last im Gebäude | 200 W | 200 W |
| Überströmung | 60 m³/h aus der ersten in die zweite | keine über die Zonengrenze |
| Außenluft bei 0,5 je Stunde im ersten Raum | 22,03 m³/h | 22,03 m³/h |

## Grenzen

- Keine Kühllast und keine Raumtemperatur im Sommer. Beides bleibt dem gemeinsamen Energiekern vorbehalten.
- Eine nur gekühlte Zone ohne Heizung lässt sich nicht wählen.
- Innere Lasten sind ein fester Wert ohne Tagesverlauf und ohne Trennung nach Personen, Geräten und Licht.
- Sonneneinstrahlung und Verschattung gehören nicht zum Zonenmodell.
- Prüfstand wie im gemeinsamen Bericht.
