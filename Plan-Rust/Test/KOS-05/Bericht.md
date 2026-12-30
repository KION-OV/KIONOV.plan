# KOS-05 · Der KI-Agent füllt Preislücken

Stand 29. Dezember 2026 · Paket KOS-05 · Teil der [Agenten im Hintergrund](../../Agenten.md)

Das Richtpreisverzeichnis 2026 nennt für rund ein Viertel seiner Positionen keinen Preis. Diese Bauteile fehlten bisher in der Summe. Im Bereich „Baukosten“ schließt „KI-Agent: Lücken füllen“ solche Lücken in einem Lauf.

## Ablauf

1. PLAN sammelt alle Bauteiltypen, denen nur der Preis fehlt. Gleiche Leistungen an mehreren Typen werden eine Frage. Offene Mengen und eigene Preise bleiben unberührt.
2. PLAN sucht zu jeder Lücke bis zu sechs amtliche Positionen mit Preis, passender Einheit und ähnlicher Leistung. Reine Materialpreise, Aufpreise und Abzüge sind ausgeschlossen.
3. Der KI-Agent wählt eine dieser Positionen und begründet die Abweichung. Passt keine, schätzt er einen Preis. Ist er unsicher, bleibt die Lücke offen.
4. Die Ergebnisse stehen im Entwurf der Baukosten und zählen sofort in der Summe. „Übernehmen“ schreibt sie in einem Schritt ins Projekt, „Verwerfen“ ändert nichts.

## Kennzeichnung

- Jeder gefüllte Preis trägt „KI-Agent“ und seine Begründung, bis du ihn mit „Preis bestätigen“ zur eigenen Wahl machst.
- Schätzungen nennen als Quelle „Schätzung des KI-Agenten, ohne amtliche Position“. Übersicht und Leiste weisen ihren Betrag getrennt aus.
- Solange ein unbestätigter Preis des KI-Agenten enthalten ist, gilt die Summe als Überschlag.

## Schutz vor falschen Preisen

Ein Kodex zählt nur, wenn PLAN ihn für genau diese Lücke angeboten hat. Den Preis liest PLAN selbst aus dem Verzeichnis. Negative Beträge, fremde Nummern und Antworten ohne Begründung entfallen. Menge und Umrechnung kommen weiter aus dem Modell. Der Sammelvorgang lässt sich durch eine Antwort des Sprachmodells nicht auslösen.

## Daten

Das eingebaute Sprachmodell arbeitet auf diesem Rechner. Ist ChatGPT gewählt, lässt sich ein einzelner Lauf mit „Auf diesem Gerät“ trotzdem lokal ausführen. Sonst zeigt PLAN vor dem Senden jede Anfrage vollständig. Eine Freigabe gilt für alle gezeigten Anfragen und endet bei einem Wechsel von Konto oder Modell. Enthalten sind Bauteilart, Baustoff, Dicke, gesuchte Leistung und amtliche Positionen. Mengen, Orte, Projektname und eigene Preise sind nicht enthalten.

## Handrechnung

[Prüfraum aus KOS-02](../KOS-02/Pruefblatt.md) mit erfundenen Preisen. Der Innenputz mit 25,00 EUR/m² hat hier keinen Preis.

| Fall | Rechnung | Betrag |
|---|---|---|
| Innenputz bisher | 2 × 303,41 + 2 × 261,30 EUR | 1.129,42 EUR |
| Summe mit Lücke | 12.585,26 − 1.129,42 EUR | 11.455,84 EUR |
| Kalkputz zu 20,00 EUR/m² | 2 × 242,73 + 2 × 209,04 EUR | 903,54 EUR |
| Schätzung 30,00 EUR/m² | 2 × 364,09 + 2 × 313,56 EUR | 1.355,30 EUR |

Die Flächen sind 12,13628 m² und 10,452 m² je Wand.

## Prüfstand

29. Dezember 2026, Linux, Testprofil: 157 Tests aus Mitrechnung, Richtpreisen, Leistungsverzeichnis, Kostenfortschreibung, Freigabe und Fachaufträgen bestanden, keiner fehlgeschlagen, 2 Messläufe ausgelassen. Die Handrechnung oben ist enthalten. Der gesamte Testlauf folgt mit der Zusammenführung.

Nicht geprüft sind Bedienung und Darstellung im Programmfenster sowie echte Antworten eines Sprachmodells.

## Offen

- Trefferquote und Schätzgüte mit den amtlichen Dateien und echten Antworten des eingebauten Modells und von ChatGPT
- Start ohne Klick über den Koordinator aus KI-15
- Positionen, die mehrere fehlende Leistungen gemeinsam enthalten
- Prüfung durch eine Fachperson und Praxistest
