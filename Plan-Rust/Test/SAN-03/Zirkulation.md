# SAN-03 · Zirkulation

Stand vom 25. Dezember 2026. **Übersetzt und getestet.** 14 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Auch die Tests zur Anbindung an den KI-Agenten bestanden, ohne echtes Sprachmodell. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Die Referenzwerte unten stammen aus einer eigenen Rechnung in Python außerhalb des Programms.

## Umfang

Das Fenster „Trinkwassernetz“ hat einen weiteren Reiter „Zirkulation“. Er baut auf den Warmwasserangaben aus [SAN-02](../SAN-02/Warmwasser.md) auf.

- **Rücklauf.** Strecken des Warmwasserstrangs bekommen per Auswahl einen Rücklauf. Er liegt neben dem Vorlauf und hat dieselbe Länge, solange keine eigene eingetragen ist. Fehlt eine Strecke auf dem Weg zum Erwärmer, nennt der Befund sie.
- **Eingaben.** Zulässiger Temperaturabfall, Mindesttemperatur, Umgebungstemperatur, Wärmedurchgang je Meter für Vor- und Rücklauf, Rohr des Rücklaufs, Druckverlust der Geräte und vorhandener Förderdruck. Jeder Wert braucht eine Quelle. Einzelne Strecken können abweichen.
- **Ergebnis.** Volumenstrom, Temperatur an jedem Leitungsende, Temperaturabfall je Strang, Rücklauftemperatur, Verlustleistung, Förderdruck der Pumpe und nötige Drosselung je Strang.
- **Grundriss.** Der Rücklauf erscheint gestrichelt neben seiner Strecke, die gewählte Strecke ist hervorgehoben.
- **Rückwirkung auf SAN-02.** Zirkulierte Strecken zählen nicht mehr zum Wasserinhalt bis zur Entnahme.

## Verfahren

Gerechnet wird der Zustand ohne Zapfung.

| Schritt | Rechnung |
|---|---|
| Verlust je Strecke für die Auslegung | (U Vorlauf · L Vorlauf + U Rücklauf · L Rücklauf) · (θ Erwärmer − θ Umgebung) |
| Volumenstrom | ΣQ / (ρ · c · Δθ zulässig) |
| Aufteilung am Abzweig | im Verhältnis der Verluste hinter jedem Zweig |
| Temperatur am Leitungsende | θ Umgebung + (θ Anfang − θ Umgebung) · exp(−U · L / (ρ · c · V̇)) |
| Mischung im Rücklauf | nach Volumenstrom gewichtetes Mittel |
| Verlustleistung | ρ · c · V̇ · (θ Erwärmer − θ Rücklauf) |
| Druck je Strecke | Reibung aus den belegten Kennlinien, Einzelwiderstände und Geräte, hin und zurück |
| Förderdruck | größter Strangverlust + Geräte im Kreis |

Grundlage sind die stationäre Wärmebilanz durchströmter Rohre und die Druckverlustrechnung aus SAN-01. Es ist kein Nachweis nach einer bestimmten Norm.

Die Auslegung setzt auch im Rücklauf die Temperatur am Erwärmer an. Der wirkliche Verlust ist kleiner. Damit kühlt kein Strang stärker ab als zugelassen. Ein Test prüft das für 15 Kombinationen aus Dämmung und Temperaturabfall.

## Prüffälle mit Referenz

Prüfnetz aus SAN-01, Strecken 7, 9, 10 und 11 mit Rücklauf. Synthetische Werte: 60 °C am Erwärmer, 20 °C Umgebung, 0,2 und 0,25 W/(m·K), 5 K Temperaturabfall, 1000 kg/m³, 4,2 kJ/(kg·K).

| Größe | Wert |
|---|---:|
| Auslegungsverlust 34 m · 18 W/m | 612 W |
| Volumenstrom | 104,9143 l/h |
| Aufteilung auf Strecke 10 und 11 im Verhältnis 90 zu 72 | 58,2857 und 46,6286 l/h |
| Vorlauf am Ende der Strecken 7, 9, 10 | 59,3517 · 58,3989 · 57,8384 °C |
| Rücklauf am Erwärmer | 55,2999 °C |
| Verlustleistung, gleich der Summe aller Leitungsverluste | 575,2952 W |
| Strang bis Punkt 5, bis Punkt 6 | 13 146,78 Pa · 12 712,95 Pa |
| Förderdruck mit 5000 Pa für Geräte | 18 146,78 Pa |
| Drosselung im Strang bis Punkt 6 | 433,83 Pa |

Eine schrittweise Abkühlung mit 20 000 Teilen je Leitung kommt ohne Exponentialfunktion auf 55,29987 °C. Der Unterschied beträgt 0,000002 K.

**Grenzfälle:** Mindesttemperatur knapp verfehlt, Umgebung so warm wie das Wasser, Durchfluss außerhalb der Kennlinie, Lücke im Kreis.

## KI-Agent

Der Fachauftrag „Warmwasser und Zirkulation“ aus SAN-02 bietet auch `zirkulation` und `zirkulationsstrecke`. Die Vorschau nennt den Volumenstrom der Zirkulation vorher und nachher. Wie der Agent vorschlägt und was er nicht darf, steht im [Bericht zu SAN-02](../SAN-02/Warmwasser.md#ki-agent).

Die Tests liegen in [`tests/agent.rs`](../../src/trinkwasser/tests/agent.rs). `jede_operation_zur_zirkulation` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

14 Tests bestanden. Sie liegen in [`tests/kreis.rs`](../../src/trinkwasser/tests/kreis.rs) und decken Handrechnung, Referenz, Gegenprobe, Wärmebilanz, Pumpe, Abweichung je Strecke, fehlende Angaben, Lücke im Kreis, Veralten nach einer Netzänderung, Speichern und Laden, Aufräumen sowie Bedienung und Grundriss ab.

## Entscheidungen

- Das Leitungsnetz kennt keine eigene Zirkulationsleitung. Der Rücklauf ist eine Angabe an der Strecke. So bleibt `src/netze.rs` unverändert.
- „Überzählige Angaben entfernen“ räumt jetzt auch Bezüge der Nutzungseinheiten und der Zirkulation auf.

## Grenzen und offene Punkte

- Geräte im Vorlauf gehen mit dem vollen belegten Druckverlust aus SAN-01 ein. Bei kleinem Umlauf ist das hoch gerechnet.
- Einzelwiderstände des Rücklaufs stehen als Summe je Strecke, nicht als Einzelliste.
- Eine Ventileinstellung und eine Pumpenkennlinie sind nicht enthalten. Genannt wird nur die nötige Drosselung.
- Zur Hygiene sagt das Ergebnis nichts aus. Die Mindesttemperatur ist eine Eingabe mit Quelle.
- Die Wärmeverluste gehen nicht automatisch an KIONOV.energy.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

Keine Änderung über SAN-02 hinaus.

Für den KI-Agenten: [`src/agent/fachauftraege.rs`](../../src/agent/fachauftraege.rs) mit einer Zeile je neuem Fachauftrag, die Anzahl im Verzeichnistest und die Prüfhilfe `operation` in [`probe.rs`](../../src/agent/fachauftraege/probe.rs).
