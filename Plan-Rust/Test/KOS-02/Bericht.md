# KOS-02 · Baukosten des ganzen Gebäudes

Stand 28. Dezember 2026. Die Tests sind geschrieben, aber noch nicht gelaufen. Das geschieht gemeinsam für alle Pakete.

## Was sich ändert

Der Bereich „Mengen und Kosten“ heißt jetzt „Baukosten“ und beginnt mit einer Übersicht über das ganze Gebäude: Summe netto, Kosten je m² Bruttogrundfläche, Anteil ohne Preis und die größten Kostentreiber. Ein Klick auf „Zeigen“ springt zum Bauteil im Plan. Wandschichten, Öffnungen und Rückbau mit Einzelpreisen (MEN-01) stehen unverändert in den Reitern daneben.

## Mengenliste

[`mengenliste.rs`](../../src/mitrechnung/mengenliste.rs) führt alle Bauteile mit dauerhafter Kennung, Menge, Einheit, Dicke und Rechenweg. Ein neues Bauteil braucht eine Zeile in `QUELLEN` und eine Funktion, die vorhandene Zahlen übersetzt. Geometrie rechnet die Liste nicht. Wo ein Modul bisher nur Text lieferte, ist die Zahl herausgelöst und dient jetzt beiden: Bodenaufbau und Plattenabzug, Netze, Erdarbeiten, Dachrand, Flachdach, Begrünung, Fassade und Umbau.

Bestand, Rückbau und Neubau sind getrennt. Bestand kostet nichts. Der festgehaltene Bestand kennt nur Wände, Öffnungen, Leuchten und Luftauslässe. Bei allen anderen Bauteilen in solchen Geschossen fragt der Bereich einmal, ob sie schon stehen.

## Preise zuordnen

Es gilt der Reihe nach:

1. Preis am einzelnen Bauteil aus MEN-01
2. Wahl für den Bauteiltyp aus Bauteilart, Baustoff und Dicke
3. Vorschlag der App, als solcher gekennzeichnet

Eine Wahl gilt für alle gleichen Bauteile. Ein Bauteil kann mehrere Positionen haben, etwa Putz und Anstrich. Vorschläge gibt es nur, wenn Baustoff und Dicke zu einer Position passen. Ohne passenden Preis bleibt der Betrag offen und zählt nie als null. Das gilt auch für den Stahlgehalt im Beton, fremde Währungen und Mengen, die sich nicht bestimmen lassen.

Beträge werden je Bauteil und Position auf Cent gerundet und in ganzen Cent addiert. Nebenkosten und Mehrwertsteuer erscheinen nur nach ausdrücklicher Wahl.

Hand und KI-Agent verwenden dieselbe Fachoperation. Jede Übernahme ist ein Schritt im Änderungsverlauf. Projekte ohne Zuordnungen bleiben in der Datei unverändert.

## Geprüft wird

Grundlage ist das [Prüfblatt](Pruefblatt.md). Es entstand vor der Berechnung im Programm und verwendet nur erfundene Preise.

| Test | Inhalt |
|---|---|
| Mengen und Summe | Jede Menge und jeder Betrag des Raums 5,00 × 4,00 m, 12.585,26 EUR netto |
| Fenster verbreitern | Fenster +420,00 EUR, Wand −153,68 EUR, übrige Bauteile gleich |
| Umbau | Rückbau, Neubau, Bestand und ungeklärte Bodenplatte |
| Reihenfolge der Preise | Einzelpreis vor Wahl vor Vorschlag |
| Offene Preise | Kein Verzeichnis, fremde Währung, unbestimmte Menge |
| Vorschläge | Nur bei passender Dicke und passendem Baustoff |
| Datei und Verlauf | Sichern, Öffnen, Rückgängig, Wiederholen, ältere Projekte |
| KI-Agent | Gemeinsamer Prüfablauf für Fachaufträge |
| Speicher und Laufzeit | Nach jedem Abschnitt des Referenzwohnhauses gleich wie neu gerechnet. Ziel unter 0,3 s nach einer Änderung |

Die Laufzeit ist noch nicht gemessen.

## Grenzen

- **Preisverzeichnis.** Die Schnittstelle steht in [`katalog.rs`](../../src/mitrechnung/kosten/katalog.rs). Bis KOS-01 angeschlossen ist, gelten nur eigene Preise.
- **Positionen ohne Preis.** Im Südtiroler Verzeichnis 2026 hat rund ein Viertel der Positionen keinen Preis, darunter Putz, Holzbau, Dämmung im Erdreich, Trittschalldämmung, Parkett und Abbruch. Sie erscheinen als offen.
- **Keine Position gefunden.** Für Erdarbeiten, Sanitär, Elektro, Heizung und Lüftung schlägt die App nichts vor. Ein eigener Preis ist möglich.
- **Gliederung.** Die Bauteilgruppen folgen dem Modell. Eine Gliederung nach DIN 276 oder einer italienischen Norm fehlt, weil die Zuordnung noch nicht belegt ist.
- **Dämmsystem.** Das Verzeichnis führt die Aufpreise nur für gerade Zentimeter ab 10 cm. Andere Dicken bleiben offen. Die Position gilt laut Verzeichnis auf Mauerwerk. Auf anderem Untergrund den Vorschlag prüfen.
- **Schätzung.** Das Ergebnis ist eine Schätzung aus dem Modell und ersetzt kein Angebot. Baustelleneinrichtung und Gerüst sind nicht enthalten.
