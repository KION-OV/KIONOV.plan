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

## Bauteile gemeinsam bearbeiten

Wähle im Grundriss mit Umschalt oder im Projektbaum und in der Tabelle mit Strg oder Umschalt und Klick weitere Bauteile desselben Geschosses. **Folgt Wand** bedeutet, dass eine Öffnung mit ihrer Wand bewegt wird. Für eine Maßänderung musst du die Öffnung selbst auswählen.

1. Wähle im Inspektor **Fenster**, **Türen** oder **Wände** und dann die gewünschte Eigenschaft. Unterschiedliche Ausgangswerte stehen neben den Kennungen.
2. Nimm einzelne Bauteile mit dem Haken aus. Örtliche Abweichungen vom Typ sind für das jeweilige Maß zunächst geschützt. Ein Typwechsel kann mehrere Maße ändern.
3. Gib z. B. `81,5 cm` ein. Ohne Einheit gilt Meter. **Enter** oder **Vorschau** zeigt den geprüften Entwurf. Für die Dauer der Vorschau stehen Änderungen in der Tabelle oben. Die Kennung im Inspektor zentriert den Grundriss. Bei einem Konflikt bleibt die ganze Gruppe unverändert.
4. **Gruppe übernehmen** legt einen gemeinsamen Schritt an. Strg+Z nimmt ihn zurück, Strg+Y wiederholt ihn. Der Vergleich merkt sich den ersten geänderten Zielgegenstand. Über **Folgen**, **Preisbasis** und **Varianten** erreichst du am einzelnen Bauteil die bestehenden Auswertungen.

Der Betragsvergleich verwendet nur beidseitig bewertete, bestätigte Positionen mit passender Phase und gleicher Preisbasis. Prüfe bei abweichender Abdeckung die Quellen und Zuordnungen einzeln. Die gemerkte Preisbasis gilt für diese Sitzung. Nach dem Neustart kannst du die gespeicherten Maße weiter vergleichen.

## Thermische Zonen

Bei ausreichend Platz steht die Zonenansicht neben dem Grundriss. Ziehe am Rand, um die Breite zu ändern. Mit **Lösen** und **Andocken** wechselst du zwischen Seitenfläche und verschiebbarem Fenster.

Unter **Lasten und Luft** findest du Räume nach Nummer, Geschoss, Nutzung, Zone oder Quelle. Ein Klick auf die Raumzeile zeigt Fläche, Volumen, Sollwert, Last und verfügbare Luftmengen. Der Stern markiert eine Annahme. **Im Plan zeigen** und **Zurück zum Ausgangsort** erhalten den Filter. Bei den Grenzflächen zuerst eine Zone wählen. Unter **Offene Punkte** kannst du Befunde und Hinweise getrennt durchsuchen.

Über die Haken oder **Treffer wählen** bildest du eine Gruppe. Weitere Treffer ergänzen die Auswahl. **Nur Auswahl** hilft, einzelne Räume wieder auszunehmen. Prüfe die Zahl außerhalb des Filters. Wähle innere Last in W oder Heizsollwert in °C, trage Quelle und Stand ein und drücke Enter. Belegte Werte bleiben geschützt, bis du das Ersetzen ausdrücklich einschaltest. Unbeheizte Räume erhalten keinen Heizsollwert. **Raumprofil übernehmen** schreibt alle zulässigen Einträge als einen Schritt. Die innere Last wird je Raum einmal geführt.

## Prüfung der Gruppenbearbeitung

Zwölf gezielte Prüfungen bestanden im gemeinsamen Lauf. Nach der Korrektur der automatischen Einpassung wurden die vier betroffenen Bedienprüfungen erfolgreich wiederholt. Die Protokolle stehen lokal unter `target/profil2-test.log`, `target/profil3-test.log` und `target/profil3.log`.

- Im Wohnhaus blieben Eingabefehler ohne Übernahme. F9 und F12 erhielten in der Vorschau dieselbe Brüstung bei unterschiedlichen Breiten. F10 blieb ausgenommen, F13 und F14 folgten nur W3. Die Preisabdeckung änderte sich. Die Ansicht zeigt die offene Grundlage und keine Gesamtdifferenz.
- Im Hotel führte der Weg vom Restaurant E.19 zum Modellort und zurück. 13 ausgewählte Räume erhielten in einem Schritt einen belegten Lastwert. Das Restaurant blieb ausgenommen. Strg+Z und Strg+Y stellten beide Zustände wieder her. Beim Wechsel von 1280 × 800 auf 2560 × 1440 wuchs der eingepasste Plan mit. Ein manuell gewählter Ausschnitt blieb bei der nächsten Größenänderung erhalten.
- 210 gezeichnete Räume prüften das Ende der scrollenden Liste. Die Zeilen 201 und 210 erhielten je 125,5 W. Zeile 206 blieb ausgenommen. Die Gebäudesumme war 251 W.
- Für die native Sichtkontrolle jeweils mit `--cae-probe --fensterprobe=2560-100` und `--cae-nur=Wohnhaus-Gruppe` oder `--cae-nur=Hotel-Profil` starten. Die zwei Aufnahmen liegen in `target/CAE/0.9.9/2560-100`. Tür- und Wandtypwechsel sowie mehr als 200 Befunde oder Grenzflächen wurden in dieser Runde nicht separat durchgeklickt.

## Frühere Prüfungen

Vier gezielte Tests bestanden am Stand `466d6ccb`. Die unveränderte Prüfung `analysis_tabs_fit_two_desktops` kontrolliert Analyse und Fußleiste bei 1024 × 620 und 1440 × 900. Der Bedienablauf prüft Auswahl, Vergleich, Esc, fehlerhafte Breite, Übernahme von 0,80 m, Rücknahme, Wiederholung, Fachwechsel und Rückkehr. Ein neuer egui-Kontext und ein neu geladenes Arbeitsplatzprofil prüfen die gespeicherten Ansichten. Layoutfälle decken einen fehlenden linken Bildschirm und 125 sowie 200 Prozent Skalierung ab.

Der native WQHD-Lauf mit `--cae-probe --cae-fenster --fensterprobe=2560-100` prüft die Auswahl im ausgelagerten Fenster, Andocken, Rückholen und Kamerarückkehr nach Maximierung. Die Aufnahmen liegen unter `target/CAE/0.9.9/2560-100`. F13 grenzt im Referenzwohnhaus an R 04, W3 an R 04 und R 05. Die Hüllprobe verwendet ein eigenes Modell. Die Spalte Stand bleibt neben dem Vergleich sichtbar. Alle drei F13-Messungen ergaben getrennte Maßtexte.

Nach der Achsen- und Bildlaufkorrektur wurde gezielt `--cae-probe --cae-nur=Buero-Traeger --fensterprobe=2560-100` ausgeführt. T-01 zeigt beide Seiten des Lastsprungs bei 3,00 m, einschließlich erneuter Zuordnung aus JSON. Der Überschlag ersetzt keinen Nachweis.

Ein physischer Monitorwechsel und das Abziehen im Betrieb bleiben ungeprüft. Die neun früheren Größenläufe gehören zu `319e0692`. Eine vollständige Regression und die unabhängige Fachabnahme stehen aus.
