# KI-16 · Offenliste bis zum Werkplan

**Stand 30. Dezember 2026:** Umgesetzt, gezielte Tests bestanden. Sollwerte: [Handrechnung](Handrechnung.md).

## Umgesetzt

- PLAN leitet aus dem Modell ab, was je Bauteil und Blatt bis zum Werkplan fehlt, ohne Sprachmodell und mit den vorhandenen Prüfungen.
- Jeder Eintrag hat einen stabilen Schlüssel, eine Rolle, eine Stelle, Abhängigkeiten ohne Ringe und die gesperrten Blätter. Gleiche Meldungen werden ein Eintrag.
- Standsicherheit, Brandschutz, Abdichtung und Planfreigabe sind als Entscheidung eines Menschen gekennzeichnet.
- Anteil in Prozent, gesamt sowie je Rolle und Blatt. Nicht Prüfbares zählt nie als erledigt.
- Berechnung im Hintergrund. Ansicht über Projektbrowser und Befehlssuche, „Zeigen“ springt zur Stelle.

**Angebundene Quellen:** Wandaufbauten, Öffnungsmaße, Fenster- und Türanschlüsse, Detailaufträge, Treppen, Teilgeschosse, Balkone, Rampen und Schächte, Hallen, Dacheinbauten, Absturzsicherung, Tragfunktion, Durchbrüche, Kollisionen, Brandschutz, Raumbuch, Aufbauten je Raum, Schiebetüren und Tore, Außenleitungen, Kosten, Prüfung vor der Ausgabe (PLN-18). Eine weitere Quelle meldet sich in [`quellen.rs`](../../src/offenliste/quellen.rs) an.

## Geprüft

- Letzter Stand unter Linux: `offenliste` und `ausfuehrung::`, 98 bestanden, 0 fehlgeschlagen, 1 Messlauf ausgelassen.
- Planbuch, Anschlussdetails, Einstieg und Bedienung bestanden im Lauf davor. Danach änderte sich dort nur die Erkennung des Geschosses in der Offenliste.
- Rohhaus: 15 von 85 Angaben (17 %). Referenzwohnhaus ohne Plansatz: 203 von 676 (30 %).
- Abweichung von der Handrechnung: Der erste Wandaufbau öffnet zusätzlich „Anlegen“ und „Freigeben“ für das Blatt „Aufbauten“. Vorher gibt es dort nichts zu zeichnen.

Zeiten mit Plansatz in der ausgelieferten Bauart, gemessen vor den letzten Korrekturen an den Schlüsseln:

| Fall | Wohnhaus | Hotel |
|---|---:|---:|
| Von vorn | 75 ms | 433 ms |
| Ein Wandaufbau geändert | 46 ms | 206 ms |
| Ohne Änderung | 6 ms | 20 ms |

## Offen

1. Am Modell rechnet nur Betroffenes neu. Die Blätter prüft die Liste nach jeder Änderung am Modell alle.
2. Die Ansicht ist nur über ihre Texte getestet, noch nicht am laufenden Programm. Kein Gesamtlauf, kein Bau unter Windows.
3. Nach neuen Fenstermaßen legt „Ausführungssatz“ ein weiteres Fensterblatt an. Die Offenliste verlangt nur, das vorhandene nachzuführen.
4. Das Nachführen aus PLN-18 lehnt ab, wenn sich nur Nordrichtung oder ±0,00 geändert haben. Der Punkt bleibt auf dem Blatt stehen.
5. 100 % sind nicht erreichbar: „Keine Brandabschnitte nötig“ lässt sich nicht festhalten, und für manche Angaben hat das Modell kein Feld.
6. Noch nicht angebunden: `barrierefrei`, `brandschutz/fluchtwege`, `grundstueck/auflagen`, `elektro/wege`, `trinkwasser`, `regenwasser`, `lueftung`, `zonen`, `anschlusskante`, `hanghaus/verkehr`, `werkbereich`, `referenzen/staende`.
7. Der Anschluss an KI-15 fehlt. Er muss Einträge mit `entscheidung` und solche mit `pruefbar == false` vom Agenten fernhalten. Detailaufträge heißen hier `detail/<bauteil>/<anschluss>`, in KI-15 `detail/<bauteil>`.
