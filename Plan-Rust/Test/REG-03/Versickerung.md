# REG-03 · Versickerung

Stand vom 25. Dezember 2026. **Übersetzt und getestet.** 11 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Auch die Tests zur Anbindung an den KI-Agenten bestanden, ohne echtes Sprachmodell. Die Ansicht hat am Bildschirm noch niemand geprüft.

## Umfang

Der Bereich „Dachentwässerung“ hat eine dritte Seite „Versickerung“. Zuordnung der Fallrohre, Regenreihe, Vorschau und Rücknahme funktionieren wie bei der [Rückhaltung](../REG-02/Rueckhaltung.md).

- **Bauart.** Mulde oder Fläche und Rigole.
- **Boden.** Durchlässigkeitsbeiwert kf, Bemessungsfaktor, zulässiger kf-Bereich, höchster Grundwasserstand und Mindestabstand, jeweils mit Quelle.
- **Ergebnis der Mulde.** Volumen, Einstauhöhe und Entleerungszeit.
- **Ergebnis der Rigole.** Länge, Speichervolumen und Entleerungszeit.

Das Ergebnis steht auch in `Regenwasser.txt`.

## Verfahren

Es gelten Blockregen und eine gleichbleibende Versickerungsrate. Q ist der Zulauf der angeschlossenen Flächen in m³/s, r die Regenspende in m/s, D die Dauer in s und f der Zuschlagsfaktor.

| Größe | Rechnung |
|---|---|
| Versickerungsrate k in m/s | kf · Bemessungsfaktor |
| Muldenvolumen V | max(0; Q + Muldenfläche · r − Muldenfläche · k) · D · f |
| Einstauhöhe | V / Muldenfläche |
| Versickernde Fläche der Rigole je Meter u | Breite + 2 · angerechneter Wandanteil · Höhe |
| Speicher der Rigole je Meter s | Breite · Höhe · Speicherkoeffizient |
| Rigolenlänge L | Q · D · f / (s + u · k · D · f) |
| Entleerung der Mulde | Einstauhöhe / k |
| Entleerung der Rigole | s / (u · k) |
| Abstand zum Grundwasser | Sohle der Anlage − höchster Grundwasserstand |

Der größte Wert der Regenreihe ist maßgebend. Die Beziehungen folgen aus der Mengenbilanz. Bemessungsfaktor, Wandanteil, Zuschlag, zulässiger kf-Bereich und Mindestabstand unterscheiden sich je nach Regelwerk und Ausgabe. Das Programm gibt dafür keine Werte vor.

## Gegenprobe

L-Haus mit 98,1 m² und der Regenreihe aus REG-02. kf 5·10⁻⁵ m/s, Bemessungsfaktor 0,5, Zuschlag 1,2. Alle Werte sind frei gewählt.

- Mulde: 10 m²
- Rigole: 0,8 m breit, 1,0 m hoch, Speicherkoeffizient 0,35, Wandanteil 0,25

| Dauer min | Spende l/(s·ha) | Mulde m³ | Rigole m |
|---:|---:|---:|---:|
| 5 | 300 | 1,0775 | 3,6321 |
| 10 | 210 | 1,4545 | 4,8888 |
| 15 | 165 | 1,6563 | 5,5479 |
| 30 | 105 | 1,9117 | 6,3532 |
| **60** | 65 | **1,9554** | **6,5524** |
| 120 | 38 | 1,3891 | 5,7433 |

Daraus folgen 0,196 m Einstau und 2,17 h Entleerung bei der Mulde, 1,83 m³ Speichervolumen und 2,39 h bei der Rigole.

Die Werte stammen aus einem getrennten Python-Skript. Eine zweite Rechnung in Schritten von einer Sekunde bestätigt das Muldenvolumen. Bei der Rigole zeigt sie ohne Zuschlag, dass die errechnete Länge am Regenende genau voll ist. Eine Prüfung durch eine Fachperson steht aus.

**Von Hand:** 1 ha und 1000 m² Mulde bei 100 l/(s·ha) ergeben 110 l/s. Mit k = 5·10⁻⁵ m/s versickern 50 l/s. In 10 Minuten bleiben 36 m³, also 3,6 cm Einstau. Die Entleerung dauert 0,2 h.

## Durchlässigkeit und fehlende Bodenkennwerte

| Fall | Verhalten |
|---|---|
| kf außerhalb des eingetragenen Bereichs | Es wird gerechnet. Der Befund „Prüfen“ nennt Wert und Grenze. |
| kf genau auf der Grenze | Kein Befund. |
| Zulässiger Bereich fehlt | Es wird gerechnet, mit Befund „Prüfen“. |
| kf oder Bemessungsfaktor fehlt | Alle Ergebnisse, die davon abhängen, bleiben offen. Eine Meldung nennt alle fehlenden Werte. |
| Grundwasserstand fehlt | Nur der Abstand bleibt offen. |

## KI-Agent

Der Fachauftrag „Rückhaltung und Versickerung“ aus REG-02 bietet auch `versickerung`. Bodenkennwerte und Bemessungsfaktor müssen mit Quelle im Auftrag stehen. Der Agent setzt keine üblichen Werte ein. Wie er vorschlägt und was er nicht darf, steht im [Bericht zu REG-02](../REG-02/Rueckhaltung.md#ki-agent).

Die Tests liegen in [`tests/agent.rs`](../../src/regenwasser/tests/agent.rs). `jede_operation_zur_versickerung` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

11 Tests in [`tests/versickerung.rs`](../../src/regenwasser/tests/versickerung.rs) und ein Bedientest in [`tests/bedienung.rs`](../../src/regenwasser/tests/bedienung.rs) bestanden. Dazu kommt ein kleiner Test für Umlaute im Rechenweg.

## Entscheidungen

- Die Regenreihe der Versickerung ist wählbar: eine eigene oder „Wie bei der Rückhaltung“. Ohne Wahl gilt die eigene, weil sich die Häufigkeit unterscheiden kann.
- Die geteilte Reihe ist ein Verweis, keine Kopie. Ort, Häufigkeit und Quellen kommen mit. Eine Änderung bei der Rückhaltung macht auch die Versickerung veraltet. Eigene Zeilen bleiben erhalten, ein Hinweis nennt sie als ungenutzt.
- Ein Fallrohr darf bei beiden Anlagen stehen. Dann erscheint ein Hinweis, dass beide mit der vollen Fläche rechnen.
- Ohne gewählte Bauart gibt es keine Bemessung. Boden und Grundwasser werden trotzdem geprüft.
- Der gemeinsame Rechenweg zeigt Ergebnisnamen jetzt mit Umlauten. Das gilt auch für Trinkwasser und Schmutzwasser.

## Grenzen und offene Punkte

- Schachtversickerung, Mulden-Rigolen-Elemente, Drosselablauf aus der Rigole und Vorbehandlung sind nicht abgebildet.
- Der Regen auf eine Rigole selbst zählt nur, wenn ihre Fläche als weitere Fläche eingetragen ist.
- Abstände zu Gebäuden und Grenzen, Altlasten und Wasserschutz prüft das Programm nicht.
- Die Lage der Anlage im Grundstück gehört zu REG-04.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

Keine Änderung über REG-02 hinaus.

Für den KI-Agenten: [`src/agent/fachauftraege.rs`](../../src/agent/fachauftraege.rs) mit einer Zeile je neuem Fachauftrag, die Anzahl im Verzeichnistest und die Prüfhilfe `operation` in [`probe.rs`](../../src/agent/fachauftraege/probe.rs).
