# UX-03 · Modell und Auswertung in PLAN

31. Dezember 2026 · Windows x64 · 0.9.9 · lokale Entwicklung ab `f2905c4b`

## Bedienung

**Bereiche → Anordnung und Tastatur** steuert die Seiten der angedockten Flächen und die Reihenfolge der geteilten Ansichten. Trennleisten ändern die Größe. **Anordnung merken** sichert den eigenen Ausgangspunkt. **Standardanordnung** lässt diesen erhalten. Beim regulären Beenden speichert PLAN die letzte Anordnung getrennt im lokalen Profil. Modellort, Objekt und Vergleich gelten für das zugehörige Projekt, Haus und die Revision. Beim Stabvergleich muss auch der Prüfwert der Rechnung passen.

| Tasten | Wirkung |
| --- | --- |
| Strg+Alt+1 bis 4 | Tragwerk, Werkplanung, Bauphysik oder Energie |
| Strg+Alt+T / Strg+Alt+D | Tabelle / Detail umschalten |
| Strg+Alt+Enter | Tabelle, Raumliste oder Diagramme auslagern oder andocken |
| Strg+Alt+Umschalt+Enter | Detail auslagern oder andocken |
| Strg+Enter / Strg+Alt+Pos1 | Aktives Zweitfenster andocken / alle zurückholen |
| ↑ und ↓ im Tabellenfenster / Alt+Links im Plan | Objekt wählen / zur vorigen Auswahl zurück |

## Prüfung

Vier gezielte Tests bestanden am Stand `466d6ccb`. Die unveränderte Prüfung `analysis_tabs_fit_two_desktops` kontrolliert Analyse und Fußleiste bei 1024 × 620 und 1440 × 900. Der Bedienablauf prüft Auswahl, Vergleich, Esc, fehlerhafte Breite, Übernahme von 0,80 m, Rücknahme, Wiederholung, Fachwechsel und Rückkehr. Ein neuer egui-Kontext und ein neu geladenes Arbeitsplatzprofil prüfen die gespeicherten Ansichten. Layoutfälle decken einen fehlenden linken Bildschirm und 125 sowie 200 Prozent Skalierung ab.

Der native WQHD-Lauf mit `--cae-probe --cae-fenster --fensterprobe=2560-100` prüft die Auswahl im ausgelagerten Fenster, Andocken, Rückholen und Kamerarückkehr nach Maximierung. Die Aufnahmen liegen unter `target/CAE/0.9.9/2560-100`. F13 grenzt im Referenzwohnhaus an R 04, W3 an R 04 und R 05. Die Hüllprobe verwendet ein eigenes Modell. Die Spalte Stand bleibt neben dem Vergleich sichtbar. Alle drei F13-Messungen ergaben getrennte Maßtexte.

Nach der Achsen- und Bildlaufkorrektur wurde gezielt `--cae-probe --cae-nur=Buero-Traeger --fensterprobe=2560-100` ausgeführt. T-01 zeigt beide Seiten des Lastsprungs bei 3,00 m, einschließlich erneuter Zuordnung aus JSON. Der Überschlag ersetzt keinen Nachweis.

Ein physischer Monitorwechsel und das Abziehen im Betrieb bleiben ungeprüft. Die neun früheren Größenläufe gehören zu `319e0692`. Eine vollständige Regression und die unabhängige Fachabnahme stehen aus.
