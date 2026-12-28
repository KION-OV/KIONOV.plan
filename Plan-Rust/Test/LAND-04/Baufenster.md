# LAND-04 · Baufenster und Grundstücksauflagen

28. Dezember 2026 · nur erfundene Daten · [Handrechnung und Prüfblatt](Handrechnung.md) · [Auflagen](../../src/grundstueck/auflagen/mod.rs) · [Prüfung](../../src/grundstueck/auflagen/pruefung.rs) · [Schnitt](../../src/grundstueck/auflagen/schnitt.rs) · [Freigabe](../../src/grundstueck/auflagen/freigabe.rs) · [Tests](../../src/grundstueck/auflagen/tests.rs)

**Das Regelprofil „muster-ortsregel“ ist frei erfunden.** PLAN liefert keine Rechtswerte. Örtliche Vorgaben folgen mit EUR-08.

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. Anwendung und Testprogramm sind übersetzt. **Die Tests sind noch nicht gelaufen**, sie folgen im gemeinsamen Lauf der LAND-Pakete. Bis dahin ist keine Zahl aus dem Programm mit der Handrechnung verglichen.

## Bedienung

1. Unter **Standort → Kataster und OSM** die Flurstücke wählen und den Reiter **Baufenster** öffnen. Das Baugrundstück folgt der Auswahl oder wird festgehalten.
2. Auflagen eintragen. Ein Wert braucht Fundstelle, Ausgabe und ein gewähltes Regelprofil, ein gezeichneter Verlauf ein Dokument mit Stand.
3. Hauslage wählen. Zur Wahl stehen das gezeichnete Gebäude und die Varianten der Standortstudie. Die Liste nennt Ist, Soll und Urteil.
4. **Schnitt an der Grenze** zeigt die engste Stelle mit Gelände, Haus, gefordertem Abstand, Abstandsfläche und Nachbargebäude.
5. Sind alle Gründe gegen die Freigabe erledigt, gibt eine Person die Lage mit Name und Rolle frei.

Der KI-Agent trägt über **Baufenster und Auflagen** Auflagen ein und gibt Auskunft. Eine Ausnahme kann er nur vormerken. Belegen und freigeben kann er nicht.

## So wird geprüft

| Auflage | Ergebnis |
| --- | --- |
| Baulinie | Abstand der nächsten Außenwand, die parallel zur Linie steht |
| Baugrenze | Grundfläche außerhalb in m² |
| Grenzabstand | kleinster Abstand zu allen Grenzen des Baugrundstücks, auch zu einer Enklave |
| Abstandsfläche | Tiefe je Wand aus Faktor, Wandhöhe und Mindesttiefe, Ergebnis ist die Fläche auf fremdem Grund |
| Höhe | höchster Punkt über dem gewählten Geländebezug |
| Wegerecht | Abstand zur Achse, nötig ist die halbe Breite |
| Schutzstreifen | Abstand zum Verlauf, Breite je Seite |
| Grundflächenzahl, Geschossflächenzahl | Flächen geteilt durch die Fläche des Baugrundstücks |

- Fehlt ein Wert, ein Verlauf, ein Dokument oder der Höhenbezug, bleibt die Auflage **offen**. Dasselbe gilt, wenn das Regelprofil nicht mehr gewählt oder geändert ist.
- Eine Ausnahme wirkt nur mit zugelassenem Wert, Begründung und Beleg. Ohne Beleg ändert sie nichts am Ergebnis und sperrt die Freigabe, auch wenn sie unnötig wäre.
- Die Freigabe verlangt außerdem ein vollständiges Regelprofil ohne Beispielkennzeichen und einen freigegebenen Regelstand. Ein Teilungsentwurf ist kein zulässiges Baugrundstück.
- Ändern sich Haus, Gelände, Grenze, Auflage oder Profil, gilt die Freigabe nicht mehr.

## Was die Tests vergleichen

| Fall | Sollwerte |
| --- | --- |
| Lage A | alles eingehalten, Abstand 6,00 m, nur die ungeklärte Überfahrt offen |
| Lage B | Abweichung bei Baugrenze (30,00 m²), Grenzabstand (2,00 m, es fehlen 1,25 m) und Abstandsfläche (15,20 m²) |
| Schnitt Lage B | Haus −12,00 bis −2,00 m, gefordert −3,25 m, Abstandsfläche bis +1,52 m, Nachbarhaus +4,00 bis +12,00 m |
| Unbelegte Ausnahmen | keine Freigabe, die Meldung nennt jede einzeln |
| Belegte Ausnahmen | Freigabe durch eine Person, erlischt nach Verschieben des Hauses oder Ändern einer Auflage |

## Grenzen

- Längen gelten im Gitter der Flurstücke. Gegenüber der Örtlichkeit sind das höchstens rund 0,4 mm je Meter.
- Die Abstandsfläche ist ein Rechteck vor jeder geraden Wand, ohne Bögen an den Ecken. Dachanteile, Vorbauten, Erleichterungen an Straßen und schmale Seiten sind nicht berücksichtigt. Hat das Haus ein Dach, bleibt die Abstandsfläche deshalb offen, solange keine Abweichung feststeht.
- Untergeschosse sind nicht geprüft. Bei freien Platten bleiben Wandhöhe und Geschossflächenzahl offen.
- Der Höhenvergleich mit dem Nachbarn setzt voraus, dass Gelände und Nachbarebene dasselbe Höhensystem verwenden. Der Schnitt nennt das System des Nachbarn.
- Das Ergebnis ist eine Vorprüfung und ersetzt keinen Nachweis im Verfahren.

## Offen

Testlauf, die Prüfbilder `Auflagen-Lageplan` und `Auflagen-Schnitt`, echte örtliche Vorgaben mit EUR-08 und die Fachabnahme.
