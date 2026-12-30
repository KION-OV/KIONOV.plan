# KI-15 · Agenten im Hintergrund und Vorschlagsmappe

Stand 30. Dezember 2026 · Paket KI-15 · Teil der [Agenten im Hintergrund](../../Agenten.md)

Während du zeichnest, bereiten Agenten fehlende Preise und offene Details vor. Ihre Vorschläge sammelt PLAN in einer Mappe. Ins Projekt kommt nur, was du übernimmst.

## Ablauf

1. Kurz nach dem letzten Schritt nimmt PLAN eine Kopie des Projekts und sucht, was offen ist. Was ein Planblatt sperrt, kommt zuerst. Eine Aufgabe beginnt erst, wenn die Punkte erledigt sind, von denen sie abhängt.
2. Die zuständige Rolle versucht es zuerst nach Regeln. Reicht das nicht, bereitet sie eine Anfrage an das Sprachmodell vor. Regeln laufen nebeneinander, Anfragen nacheinander.
3. Ein eigener Prüfschritt wendet den Vorschlag auf die Kopie an und nimmt ihn wieder zurück. Er weist ab, was nichts bewirkt, fremde Bereiche ändert oder sich nicht vollständig zurücknehmen lässt.
4. Die Mappe zeigt je Rolle und Gruppe die Werte vorher und nachher, Grund, Quelle oder Annahme und offene Fragen. „Übernehmen“ schreibt eine Gruppe als einen Schritt in den Verlauf, auch über mehrere Fachbereiche. „Ändern“ öffnet den Vorschlag im passenden Editor.

Die Statuszeile nennt den Stand, etwa „2 Agenten arbeiten · 18 Vorschläge“. Ein Klick öffnet die Mappe.

## Was geschieht, wenn du weiterzeichnest

- Jeder Vorschlag kennt die Werte, die er gelesen hat. Ändert sich einer davon, entfällt er und die Aufgabe beginnt neu. Die Mappe nennt den Wert. Alle anderen Vorschläge bleiben.
- Dieselbe Aufgabe läuft höchstens zweimal. Dann steht sie mit dem Grund als offene Frage in der Mappe, bis du „Erneut vorbereiten“ wählst. Auch ein Lauf mit unbrauchbarer Antwort zählt.
- Solange du ziehst oder einen anderen Vorschlag prüfst, warten die Läufe. „Agenten anhalten“ beendet sie. Vorhandene Vorschläge bleiben.
- Strg+Z nimmt eine übernommene Gruppe zurück. Ihre Vorschläge liegen danach wieder offen in der Mappe.

## Rollen

| Rolle | Arbeit | Grundlage |
|---|---|---|
| Kosten | Bauteile ohne Preis | Regeln und Prüfung aus [KOS-05](../KOS-05/Bericht.md) |
| Konstruktion | offene Anschlüsse an Fenstern und Wänden | Register aus DET-01, Vorlage nach DET-06, Prüfung der Detailansicht |

Ein bereits übernommenes Fensterdetail mit gleichem Wandaufbau dient als Vorlage. Dafür ist keine Anfrage nötig. Woran die Detailansicht schon arbeitet, lässt der Koordinator aus.

## Daten

Es gilt die Wahl unter „KI und Konto“. Das eingebaute Sprachmodell arbeitet auf diesem Rechner. Bei ChatGPT liegen alle Anfragen vollständig in der Mappe zur Freigabe. Vorher geht nichts hinaus, und solange die Mappe geschlossen ist, wird nichts vorgelegt. Ist die KI ausgeschaltet, arbeiten nur die Regeln.

Die Einstellung „Agenten anhalten“ gilt je Person und Gerät. Voreingestellt arbeiten die Agenten mit.

## Anschluss der Offenliste

`Arbeitsquelle` in `src/agentenlauf.rs` liefert die Aufgaben. Schlüssel, Rolle, Ziel, Text, Abhängigkeiten und Blattsperre entsprechen dem Eintrag aus KI-16. Die Quelle wird in `arbeitsquellen()` ergänzt. Punkte, die nur eine Person entscheiden darf oder die sich nicht prüfen lassen, gehören nicht hinein. Nennen zwei Quellen denselben Schlüssel, entsteht eine Aufgabe.

## Erwartete Werte

Festgelegt am 30. Dezember 2026 vor dem ersten Lauf. Alle Preise, Antworten und Gebäude sind erfunden.

### Prüfmodell

Raum 5,00 × 4,00 m aus dem Prüfblatt [KOS-02](../KOS-02/Pruefblatt.md). Vier Außenwände W-01 bis W-04 mit 39 cm Dicke und 2,60 m Höhe, Fenster F-05 in W-01, Fenster F-06 in W-03. Im Prüfkatalog fehlt der Preis für den Innenputz. Beide Fenster erhalten von Hand 5 cm mehr Brüstung. Dadurch entsteht je Fenster ein Detailauftrag.

Drei Rollen arbeiten:

| Rolle | Aufgaben | liest |
|---|---|---|
| Kosten | 1, Innenputz ohne Preis | Bauteiltyp, Leistung, Einheit, Vergleichspositionen mit Preis |
| Konstruktion | 2, F-05 und F-06 | Merkmale der offenen Anschlüsse, Maße, Wandhöhe, Wanddicke, Aufbau |
| Prüfrolle, nur im Test | 4, W-01 bis W-04 | Höhe und Dicke der Wand |

### A · Wand ändern, während alle drei Rollen arbeiten

Alle sieben Aufgaben sind angehalten, bevor sie antworten. Dann wird W-01 von Hand von 2,60 m auf 2,80 m erhöht. Danach dürfen die Aufgaben weiterlaufen.

| Aufgabe | hängt an W-01 | Läufe | Vorschlag |
|---|---|---:|---|
| Innenputz | nein | 1 | aus dem ersten Lauf |
| F-05 | ja | 2 | neu, Grund nennt die Wandhöhe |
| F-06 | nein | 1 | aus dem ersten Lauf |
| W-01 | ja | 2 | neu, Grund nennt die Wandhöhe |
| W-02, W-03, W-04 | nein | je 1 | aus dem ersten Lauf |

Am Ende stehen sieben geprüfte Vorschläge in der Mappe, keine offene Frage. Die Zeichnung enthält die geänderte Wand. Im Verlauf steht nur der Schritt von Hand.

### B · Dieselbe Wand noch einmal ändern

W-01 von 2,80 m auf 2,90 m. Fünf Vorschläge bleiben mit derselben Nummer stehen. F-05 und W-01 sind schon zweimal gelaufen. Beide stehen danach als offene Frage in der Mappe und nennen „Wandhöhe“ mit altem und neuem Wert. „Erneut vorbereiten“ bei F-05 ergibt wieder einen Vorschlag.

### C · Eine Änderung ohne Bezug

Der Raum erhält einen Namen. Alle sieben Vorschläge behalten ihre Nummer, kein weiterer Lauf startet.

### D · Eine Gruppe aus zwei Fachbereichen

Der Preis für den Innenputz (Kosten) und das Detail F-05 (Konstruktion) werden zusammen übernommen.

| | vorher | nachher | zurückgenommen |
|---|---:|---:|---:|
| Baukosten netto | 11.455,84 € | 12.359,38 € | 11.455,84 € |
| Bauteile ohne Preis | 4 | 0 | 4 |
| Überstand der Fensterbank F-05 | 45 mm | 60 mm | 45 mm |
| Schritte im Verlauf | n | n + 1 | n |

Handrechnung für den Innenputz: (2 × 12,13628 m² + 2 × 10,452 m²) × 20,00 €/m² = 903,54 €. Nach der Rücknahme sind Zeichnung und Projektbuch gleich dem Ausgang, die beiden Vorschläge stehen wieder offen in der Mappe. Wiederholen stellt den übernommenen Stand her.

### E · Fehler in einer Gruppe

Scheitert der zweite Vorschlag einer Gruppe, bleibt auch der erste ohne Wirkung. Zeichnung, Projektbuch, Verlauf und Wiederholen sind unverändert.

### F · Weitere Regeln

- Ein Vorschlag, der ein Feld außerhalb seiner Rolle ändert oder nichts bewirkt, kommt nicht in die Mappe.
- Eine unlesbare Antwort führt zu einem zweiten Lauf, danach zu einer offenen Frage.
- Eine abgelehnte Aufgabe kommt erst wieder, wenn sich ihre Werte ändern.
- Eine Aufgabe startet erst, wenn die Einträge, von denen sie abhängt, nicht mehr offen sind. Ein Kreis wird zur offenen Frage.
- Anhalten beendet laufende Arbeit, zählt nicht als Lauf und lässt vorhandene Vorschläge stehen.
- Ist die KI ausgeschaltet, arbeiten nur die Regeln. Es geht keine Anfrage hinaus.
- Ein übernommenes Fensterdetail dient als Vorlage für ein Fenster mit gleichem Wandaufbau. Dafür ist keine Anfrage nötig.

## Prüfstand

30. Dezember 2026, Linux-Baurechner, Entwicklungsbau. Die erwarteten Werte oben standen vor dem ersten Lauf fest und sind unverändert.

| Prüfung | Ergebnis |
|---|---|
| A bis F, `agentenlauf::tests` | 14 Tests bestanden, 15 Wiederholungen ohne Ausfall |
| Benachbarte Bereiche: Detailaufträge, Baukosten, Verlauf, Fachaufträge, Richtpreise, Fensterserie, Detailansicht, Mitrechnung | 270 Tests bestanden, 3 von vornherein ausgelassen |
| Mappe bei 1440 × 900, 1280 × 720 und 720 px Breite | alle Texte und Schaltflächen vorhanden, nichts ragt über den Rand, drei gerechnete Bilder angesehen |

A bis E trafen beim ersten Lauf zu. Dabei fiel ein Fehler auf und ist behoben: Die Mappe galt auch dann als abgeglichen, wenn sich nur der Preisstand oder die Arbeit in der Detailansicht geändert hatte.

Zusätzlich geprüft: Wandanschluss auf einem nicht geöffneten Geschoss, „Ändern“ in Baukosten und Detailansicht, Freigabe vor jeder Anfrage an ChatGPT.

Danach kam noch eine kleine Änderung hinzu: Die Rolle Konstruktion überspringt Schlüssel, die sie nicht kennt, statt den Abgleich abzubrechen. Diese Änderung und der zugehörige Test `weitere_quelle_ergaenzt_ohne_zu_stoeren` sind beim Festschreiben noch nicht übersetzt und nicht gelaufen.

## Offen

- Nicht unter Windows in der App bedient. Auch die Statuszeile ist noch nicht im ganzen Fenster geprüft.
- Kein Lauf mit echten Antworten des eingebauten Modells oder von ChatGPT. Die Antworten im Test sind erfunden.
- Rechenzeit und Ruckelfreiheit an einem großen Projekt sind nicht gemessen. Während einer Eingabe warten die Läufe, eine begonnene Kostenrechnung läuft aber zu Ende.
- Der Anschluss an die Offenliste und der Prozentwert in der Statuszeile folgen nach dem Zusammenführen mit KI-16. Dort hat jeder Anschluss einen eigenen Schlüssel mit der Kennung des Bauteils. Die Hülle muss sie je Bauteil zu `detail/<Nummer>` zusammenfassen, auch in den Abhängigkeiten.
- Aufgaben, die von einem noch nicht übernommenen Vorschlag abhängen, warten bis zur Übernahme. Sie werden nicht vorab auf diesem Vorschlag ausgearbeitet.
- Ohne eingerichtetes Sprachmodell entstehen für Kosten keine Vorschläge und für Details nur solche nach Vorlage.
- Die Mappe gilt für die Sitzung. Nach einem Neustart entstehen die Vorschläge neu, Ablehnungen sind dann vergessen.
- Eine Aufgabe läuft höchstens zweimal, gleich ob sich Werte ändern oder die Antwort unbrauchbar ist. Beides zählt zusammen.
- Das Sprachmodell bricht beim Anhalten ab. Eine Pause innerhalb einer Anfrage gibt es nicht.
