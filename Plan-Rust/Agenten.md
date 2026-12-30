# Agenten im Hintergrund bis zum Werkplan

Stand 29. Dezember 2026. Gemeinsame Regeln für KI-10 bis KI-17 und KOS-05.

## Ziel

Du entwirfst, die Agenten arbeiten nach. Sobald ein Entwurf steht, suchen sie im Hintergrund, was bis zum Werkplan fehlt, und bereiten es vor: Aufbauten, Anschlüsse, Türen, Beläge, Durchbrüche, Leitungen, Maße und Blätter. Du siehst fertige Vorschläge in einer Mappe, übernimmst sie gesammelt oder einzeln und zeichnest währenddessen weiter.

Kein Agent verwendet eine Zahl, deren Herkunft er nicht nennen kann. Was angenommen ist, bleibt als Annahme sichtbar.

## Ablauf

1. **Offenliste (KI-16).** PLAN leitet aus dem Modell ab, was für jedes Bauteil und jedes Blatt fehlt. Die vorhandenen Prüfungen der Fachmodule liefern die Einträge. Dafür braucht es kein Sprachmodell.
2. **Koordinator (KI-15).** Er ordnet die Einträge nach Abhängigkeit und Wirkung auf die Pläne und gibt sie an die passende Rolle. Die Arbeit läuft auf einer Kopie des Modellstands.
3. **Rolle.** Zuerst gelten Regeln und Projektvorlagen. Bleiben mehrere zulässige Lösungen, wählt der KI-Agent aus genau diesen aus. Frei erfinden darf er nichts. Fehlt eine Entscheidung, stellt er eine kurze Frage.
4. **Prüfung (KI-14).** Ein eigener Schritt wendet den Vorschlag auf die Kopie an und startet die Prüfungen und Berechnungen neu. Neue Widersprüche gehen einmal zurück an die Rolle, danach an dich.
5. **Mappe (KI-15).** Zusammengehörige Vorschläge stehen in einer Gruppe mit Bild, Grund, Kosten und offenen Punkten. Übernehmen ist ein Schritt im Verlauf und lässt sich mit Strg+Z zurücknehmen.

## Rollen

| Rolle | Paket | Bereitet vor |
|---|---|---|
| Konstruktion | KI-10 | Wand-, Boden- und Dachaufbauten, Anschlüsse, Fensterbänke, Laibungen, Sockel |
| Ausbau | KI-17 | Beläge, Türen, Vorwände, Bäder, abgehängte Decken, Raumbuch |
| Tragwerk | KI-11 | Tragfunktion, Lasten und Lager als Eingabe für die Berechnung |
| Technik | KI-12 | Anschlüsse, Verteiler, Trassen, Durchbrüche |
| Koordination | KI-13 | Lösungen für Konflikte zwischen den Gewerken |
| Pläne | KI-14 | Maße, Schnitte, Blätter, Listen und die unabhängige Prüfung |
| Kosten | KOS-05 | Fehlende Preise aus vergleichbaren Positionen, sonst als Schätzung |

Eine Rolle ist ein Eintrag im Programm und kein eigener Dienst. Sie nennt ihre Einträge aus der Offenliste, ihre Regeln, die zulässigen [Fachaufträge](Test/KI-10/Fachauftraege.md) und die Form ihrer Antwort. Agenten ändern das Modell ausschließlich über diese Fachaufträge, also über dieselben Fachoperationen wie von Hand.

## Feste Regeln

1. **Zeichnen geht vor.** Änderungen von Hand haben Vorrang. Ein Vorschlag gilt nur für die Bauteile und Werte, aus denen er entstanden ist. Ändern sie sich, entfällt er und die Aufgabe beginnt neu. Änderungen an anderer Stelle stören ihn nicht.
2. **Vorschlagen statt eintragen.** Voreingestellt landet alles in der Mappe. Für einzelne Rollen lässt sich „Annahmen selbst eintragen“ einschalten. Auch dann bleibt jeder Wert als Annahme gekennzeichnet und zurücknehmbar.
3. **Keine Freigaben.** Standsicherheit, Brandschutz, Abdichtung und Planfreigabe entscheidet immer die zuständige Person. Ein Agent bereitet nur die Angaben vor.
4. **Daten bleiben hier.** Das eingebaute Sprachmodell arbeitet ohne Rückfrage. ChatGPT erhält nur, was vor dem Senden vollständig angezeigt und freigegeben wurde. Eine Freigabe gilt für die gezeigten Anfragen, nicht für spätere.
5. **Die Zeichnung bleibt flüssig.** Alle Läufe geben Rechenzeit ab und lassen sich anhalten. Regeln und Prüfungen laufen nebeneinander, Anfragen an das eingebaute Modell nacheinander.
6. **Nachvollziehbar.** Jeder übernommene Wert nennt Rolle, Grund, Quelle oder Annahme und Zeitpunkt.
7. **Ende mit Ansage.** Dieselbe Aufgabe läuft höchstens zweimal. Danach steht sie mit dem Grund als offene Frage in der Mappe.

## Bedienung

Eine Zeile in der Leiste zeigt den Stand: „Werkplan 64 % · 3 Agenten arbeiten · 18 Vorschläge“. Ein Klick öffnet die Mappe. Links stehen die Rollen mit ihren Gruppen, rechts Vorschau, Grund und Schaltflächen zum Übernehmen, Ändern und Ablehnen. Ein Klick auf einen Vorschlag springt an die Stelle im Plan.

Der Prozentwert zählt erledigte Einträge der Offenliste. Er sagt nichts über die fachliche Richtigkeit.

## Reihenfolge

1. KI-15 und KI-16 gemeinsam, mit der Rolle Kosten als erster Anbindung.
2. KI-10, KI-17 und KI-14, weil sie den Werkplan am schnellsten voranbringen.
3. KI-12 und KI-13, danach KI-11 mit dem Rechenmodell aus STR-02.

## Abnahme am Referenzwohnhaus

Ausgang ist ein Entwurf mit Wänden, Öffnungen, Decken, Dach und Raumnamen, sonst ohne Angaben. Die Agenten laufen ohne weitere Eingabe. Gemessen wird, wie viele Einträge der Offenliste sich aus der Mappe schließen lassen, wie viele Fragen offen bleiben und wie viele übernommene Werte eine Fachperson korrigiert. Die Prüfung vor der Ausgabe aus PLN-18 entscheidet, ob ein Blatt fertig ist.
