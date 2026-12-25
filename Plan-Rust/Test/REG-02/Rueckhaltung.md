# REG-02 · Rückhaltung

Stand vom 25. Dezember 2026. **Rechnung und Bedienung typgeprüft, Agentenanbindung noch nicht. Testlauf offen.** `cargo check --tests` meldete am 25. Dezember für den Stand `28f6dd9` keinen Fehler. Die Anbindung an den KI-Agenten kam danach dazu, ihre Typprüfung läuft in der Koordination. Die Tests sind geschrieben, aber noch nicht gelaufen.

## Umfang

Der Bereich „Dachentwässerung“ aus [REG-01](../REG-01/Dachentwaesserung.md) hat jetzt die Seiten „Dachflächen“ und „Rückhaltung“.

- **Zuordnung.** Fallrohre werden angehakt, ihre Dachflächen sind im Grundriss hervorgehoben. Weitere abflusswirksame Flächen, etwa ein Hof, kommen als eigener Wert mit Quelle dazu. Das geht auch ohne Dachmodell.
- **Regenreihe.** Je Zeile Regendauer, Regenspende und Quelle, dazu Ort und Häufigkeit.
- **Kennwerte mit Quelle.** Drosselabfluss, Zuschlagsfaktor, vorhandener Speicher und zulässige Entleerungszeit.
- **Ergebnis.** Erforderliches Volumen mit maßgebender Regendauer, Entleerungszeit und eine Zeile je Regendauer. Mit einem vorhandenen Speicher zeigt die Tabelle zusätzlich Zulauf, Ablauf, Speicher und Überlauf.
- **Vorschau und Rücknahme.** Änderungen werden vorgemerkt, gerechnet und als ein Schritt übernommen. Strg+Z nimmt ihn zurück.

Im Ausgabepaket steht das Ergebnis in `Regenwasser.txt`, auch wenn das Projekt kein Leitungsnetz enthält.

## Verfahren

Jede Zeile der Regenreihe gilt als Blockregen mit gleichbleibender Regenspende. Auch der Drosselabfluss bleibt gleich.

| Größe | Rechnung |
|---|---|
| Zulauf Q in l/s | abflusswirksame Fläche in m² · Regenspende in l/(s·ha) / 10 000 |
| Erforderliches Volumen in m³ | max(0; Q − Drosselabfluss) · Dauer in s / 1000 · Zuschlagsfaktor |
| Ablauf in m³ | min(Q; Drosselabfluss) · Dauer in s / 1000 |
| Speicher in m³ | kleinerer Wert aus Überschuss und vorhandenem Speicher |
| Überlauf in m³ | Überschuss − Speicher |
| Entleerungszeit in h | erforderliches Volumen · 1000 / Drosselabfluss / 3600 |

Das größte Volumen der Reihe ist maßgebend. In der Bilanz ist Zulauf = Ablauf + Speicher + Überlauf. Der Zuschlagsfaktor gehört nicht zur Bilanz.

Die Beziehungen folgen aus der Mengenbilanz und enthalten keine Tabellenwerte. Regenreihe, Drosselabfluss und Zuschlag gibt es nur als Eingabe mit Quelle. Welches Regelwerk und welcher Zuschlag am Ort gelten, entscheidet die Fachplanung.

## Gegenprobe

L-Haus aus REG-01, 109 m² Dachfläche mit Beiwert 0,9, also 98,1 m². Drosselabfluss 1 l/s, Zuschlag 1,2, vorhandener Speicher 0,5 m³. Die Regenreihe ist frei gewählt und gehört zu keinem Ort.

| Dauer min | Spende l/(s·ha) | Erforderlich m³ | Zulauf m³ | Ablauf m³ | Speicher m³ | Überlauf m³ |
|---:|---:|---:|---:|---:|---:|---:|
| 5 | 300 | 0,6995 | 0,8829 | 0,3000 | 0,5000 | 0,0829 |
| **10** | 210 | **0,7633** | 1,2361 | 0,6000 | 0,5000 | 0,1361 |
| 15 | 165 | 0,6681 | 1,4568 | 0,9000 | 0,5000 | 0,0568 |
| 30 | 105 | 0,0649 | 1,8541 | 1,8000 | 0,0541 | 0 |
| 60 | 65 | 0 | 2,2955 | 2,2955 | 0 | 0 |
| 120 | 38 | 0 | 2,6840 | 2,6840 | 0 | 0 |

Die Werte stammen aus einem getrennten Python-Skript. Eine zweite Rechnung füllt den Speicher in Schritten von einer Sekunde und kommt bei Speicher und Überlauf auf dieselben Zahlen. Eine Prüfung durch eine Fachperson steht aus.

**Von Hand:** Ein Hektar mit 100 l/(s·ha) ergibt 100 l/s. Bei 40 l/s Drosselabfluss bleiben in 10 Minuten 36 m³, mit Zuschlag 1,2 sind es 43,2 m³. Die Entleerung dauert 0,3 h.

**Grenzfälle:** Zulauf gleich Drosselabfluss braucht kein Volumen. Ein Speicher genau in der nötigen Größe läuft nicht über. Ohne Drosselabfluss gibt es ein Volumen, aber keine Entleerungszeit.

## Befunde

- Offen: fehlender Drosselabfluss oder Zuschlag, fehlende Regenreihe, fehlender Ort oder fehlende Häufigkeit, keine Fläche, fehlender Abflussbeiwert am Dach, doppelte Regendauer.
- Offen ohne Rechnung: Ein zugeordnetes Fallrohr fehlt inzwischen oder entwässert auf ein tieferes Dach. Sonst wäre die Fläche zu klein oder doppelt gezählt.
- Prüfen: Speicher zu klein, Entleerung zu lang, größter Wert bei der längsten Dauer, Regenspende steigt mit der Dauer.

## KI-Agent

Der Fachauftrag „Rückhaltung und Versickerung“ in [`speicher/fachauftrag.rs`](../../src/regenwasser/speicher/fachauftrag.rs) bietet zu diesem Paket `rueckhaltung`. Die Vorschau nennt erforderliches Volumen und Entleerungszeit vorher und nachher. Nutzt die Versickerung die Regenreihe der Rückhaltung, stehen auch deren Folgen da.

Der Agent schlägt nur vor. Die Karte zeigt jede geänderte Angabe mit altem und neuem Wert samt Quelle, die Folgen und was danach noch offen ist. Ins Projekt kommt der Vorschlag erst, wenn eine Person ihn annimmt, als ein Schritt mit Strg+Z. Hat sich das Modell inzwischen geändert, gilt der Vorschlag als veraltet. Eine Freigabe kann der Agent nicht erteilen, dafür gibt es keinen Vorgang.

Fehlt ein Wert oder seine Quelle, nennt die Meldung die Angabe beim Namen, und es entsteht kein Vorschlag. Quellen bleiben auf dem Rechner. Aus dem Projekt gehen nur Kennungen, Namen aus dem Modell, eingetragene Zahlen und die Liste der offenen Angaben an das Sprachmodell. Der Ort der Regenreihe gehört nicht dazu.

Die Fachoperation ersetzt einen Block immer ganz. Würde der Agent sie unmittelbar füllen, ginge alles verloren, was er nicht erwähnt. Er nennt deshalb nur die Änderungen. [`block/auftrag.rs`](../../src/trinkwasser/block/auftrag.rs) führt sie mit dem Bestand zusammen und ruft danach denselben Vorgang auf wie die Bedienung. Gerechnet wird mit denselben Verfahren.

Die Tests liegen in [`tests/agent.rs`](../../src/regenwasser/tests/agent.rs). `jede_operation_zur_rueckhaltung` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

9 Tests in [`tests/speicher.rs`](../../src/regenwasser/tests/speicher.rs) und ein Bedientest in [`tests/bedienung.rs`](../../src/regenwasser/tests/bedienung.rs) geschrieben, Lauf offen. Sie decken Handrechnung, Bilanz, Grenzfälle, fehlende Angaben, Veralten nach geändertem Beiwert, alte Projekte, den Vorgang als JSON sowie Vorschau und Rücknahme ab.

## Grenzen und offene Punkte

- Eine Drossel mit wechselndem Druck, Fließzeiten, Ganglinien und Langzeitsimulation sind nicht abgebildet.
- Ob zwischen der kürzesten Regendauer der Reihe und null ein größeres Volumen läge, prüft das Programm nicht. Die Reihe muss kurz genug beginnen.
- Eine Schnittstelle zu Regendatenbanken gibt es nicht. Die Reihe wird eingetippt.
- Der Weg des Überlaufs auf dem Grundstück gehört zu REG-04.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

`src/netze/fachmodell.rs`: zwei Zeilen für den Bericht im Ausgabepaket, mit und ohne Leitungsnetz, Marke `// REG-02`.

Für den KI-Agenten: [`src/agent/fachauftraege.rs`](../../src/agent/fachauftraege.rs) mit einer Zeile je neuem Fachauftrag, die Anzahl im Verzeichnistest und die Prüfhilfe `operation` in [`probe.rs`](../../src/agent/fachauftraege/probe.rs).
