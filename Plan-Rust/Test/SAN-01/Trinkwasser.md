# SAN-01 · Trinkwassernetz

Stand vom 23. Dezember 2026. Code und Tests sind **geschrieben, noch nicht übersetzt und noch nicht ausgeführt**. Die Handwerte unten stammen aus einer eigenen Rechnung außerhalb des Programms. Übersetzung und Testlauf folgen gemeinsam mit den anderen Paketen.

## Was entstanden ist

Das Modul [`src/trinkwasser`](../../src/trinkwasser.rs) rechnet ein verzweigtes Trinkwassernetz mit fest vorgegebenen Durchflüssen. Es liefert den Durchfluss und den Druckverlust je Strecke, den Fließdruck je Entnahmestelle und die ungünstigste Entnahmestelle mit ihrem Weg.

- **Netz.** Punkte, Strecken, Längen und Höhen kommen aus dem vorhandenen Leitungsnetz, Gewerk Trinkwasser. Jede Strangnummer ist ein eigenes Netz mit einer Übergabe.
- **Kennwerte.** Versorgungsdruck, Dichte, Rohrkennlinie, Einzelwiderstände, Geräte und Mindestfließdruck sind Eingaben. Jede braucht eine Quelle mit Stand. Das Programm bringt keine eigenen Tabellen- oder Normwerte mit.
- **Durchfluss.** Menge und Gleichzeitigkeit stehen im Leitungsnetz. Ein Beleg hält fest, für welche Werte seine Quelle gilt. Ändert sich der Wert im Netz, passt der Beleg nicht mehr und das Ergebnis gilt als ungeklärt.
- **Eingaberevision.** Jeder übernommene Vorgang erhöht die Revision. Sie steht zusammen mit dem Planindex in jedem Rechenlauf.
- **Rechenstand.** Die Rechnung läuft über den gemeinsamen Rechenstand aus [RECH-01](../RECH-01/Rechenstand.md). Eine Änderung macht nur abhängige Schritte ungültig, frühere Läufe lassen sich wiederholen.

„Ungünstigste Entnahmestelle“ heißt hier: kleinste Reserve zwischen Fließdruck und eingegebenem Mindestfließdruck. Fehlt an einer Entnahmestelle ein Wert, gibt es keine ungünstigste.

## Rechenschritte

| Schritt | Rechnung | Zwischenwerte |
|---|---|---|
| `durchfluss_<Strecke>` | Summe aus Menge × Gleichzeitigkeit aller Entnahmen dahinter | Ergebnis auch ohne Gleichzeitigkeit |
| `strecke_<Strecke>` | R · l + Σζ · ρ · v² / 2 + Geräte | Druckgefälle, Geschwindigkeit, Staudruck, Σζ |
| `entnahme_<Punkt>` | Versorgungsdruck − ρ · g · Δh − Druckverlust des Wegs − Mindestfließdruck | Höhe über Übergabe, Höhendruck je Meter |
| `vergleich` | Entnahmestelle mit der kleinsten Reserve | Reserve je Entnahmestelle |

- Das Druckgefälle R wird zwischen den belegten Punkten der Rohrkennlinie linear interpoliert. Außerhalb der Kennlinie wird nicht gerechnet, der Schritt bleibt offen.
- Ein Gerät ist bis zu seinem belegten Durchfluss gültig und wird bis dahin mit dem vollen Druckverlust angesetzt.
- g = 9,80665 m/s² ist festgelegt und steht im Regeltext jedes Laufs.
- Einheiten im Rechenstand: Durchfluss in m³/h, Druckgefälle in Pa/m, Geschwindigkeit in m/s, Drücke in Pa. Das Leitungsnetz und die Kennlinie werden in l/h eingegeben und nur um den Faktor 1000 auf m³/h umgestellt.
- **Neu benutzte Einheiten:** `m³/h`, `Pa/m` und `m/s`. Sie werden beim Zusammenführen in `EINHEITEN` (`src/rechnung/mod.rs`) ergänzt. Ohne diese Ergänzung weist der Rechenstand das Netz ab und die Tests schlagen fehl.

## Befunde im Netz

| Befund | Folge |
|---|---|
| Ring, mit seinen Strecken und Punkten | Rechnung gesperrt |
| Übergabe fehlt oder mehrere Übergaben im Strang | Rechnung gesperrt |
| Netzteil ohne Verbindung zur Übergabe | Rechnung gesperrt |
| Strecke ohne Länge, fehlender Anschluss, ungültiger Bezug eines Punkts | Rechnung gesperrt |
| Offenes Ende | gemeldet und Ergebnis ungeklärt, die übrigen Wege werden gerechnet |
| Strecke gegen die Fließrichtung gezeichnet | nur Hinweis, gleiche Zahlen |

## Sanitärobjekte

`src/technik.rs` enthält nur Licht und Luft, keine Sanitärobjekte. Angebunden sind deshalb die Entnahmestellen des Leitungsnetzes und die Möblierung: Waschtisch, WC, Dusche, Waschmaschine und Küchenzeile mit Spülenschrank.

- Ein Objekt lässt sich einer vorhandenen Entnahmestelle zuordnen oder neu anschließen. Die neue Entnahmestelle liegt an der Rückseite des Objekts.
- Eine einzelne freie Entnahmestelle im Umkreis von 1 m wird als Möglichkeit genannt und nie selbst zugeordnet. Der Meter ist eine Plausibilitätsgrenze der Zuordnung, kein Fachwert.
- Objekte ohne Entnahmestelle, verschobene und entfernte Objekte werden gemeldet.

## Bedienung

Person und Agent nutzen dieselben Vorgänge (`Vorgang`), auch als JSON. Mehrere Vorgänge werden zuerst auf einer Kopie geprüft und als ein Schritt übernommen. Ein Fehler verwirft alle. Die Vorschau nennt die ungünstigste Entnahmestelle vorher und nachher. Strg+Z nimmt den Schritt zurück.

```json
{"vorgang":"mindestdruck","strang":1,"entnahme":6,"druck":{"wert":100000,"quelle":{"titel":"Datenblatt Armatur","stand":"2026-05"}}}
```

Weitere Vorgänge: `versorgung`, `rohr`, `rohr_entfernen`, `strecke`, `durchfluss_belegen`, `objekt_zuordnen`, `objekt_anschliessen`, `aufraeumen`.

Sobald Kennwerte eingetragen sind, enthält das Ausgabepaket des Leitungsnetzes zusätzlich `Trinkwasser.txt` mit Weg, Vergleich und offenen Angaben sowie `Trinkwasser.csv` mit allen Eingaben, Zwischenwerten, Quellen und Läufen. Projekte ohne Trinkwasserangaben speichern kein neues Feld, alte Dateien bleiben lesbar.

## Prüffälle mit Handrechnung

Alle Werte sind frei gewählt und synthetisch. Übergabe 1, Abzweige 2 und 3, Entnahmestellen 4 (nah), 5 (fern) und 6 (oben).

- Strecken: 7 (1–2, 10 m, ζ = 4), 8 (2–4, 2 m), 9 (2–3, 15 m), 10 (3–5, 5 m), 11 (3–6, 4 m)
- Entnahme: 360 l/h an 4 und 6, 720 l/h an 5
- Versorgungsdruck 400 kPa, Mindestfließdruck 100 kPa, Dichte 1000 kg/m³, Innendurchmesser 16 mm
- Kennlinie: 0, 360, 720, 1080, 1440 l/h ergeben 0, 200, 700, 1500, 2500 Pa/m

Strecke 7 führt 1440 l/h. Reibung 25 000 Pa, v = 1,98944 m/s, Staudruck 1978,93 Pa, Einzelwiderstände 7915,72 Pa.

| Fall | Reserve 4 nah | Reserve 5 fern | Reserve 6 oben | Ungünstigste, Weg |
|---|---:|---:|---:|---|
| Alle auf gleicher Höhe | 266 684,28 Pa | 241 084,28 Pa | 243 784,28 Pa | 5 über 1–2–3–5 |
| Punkt 6 auf 4 m | 266 684,28 Pa | 241 084,28 Pa | 204 557,68 Pa | 6 über 1–2–3–6 |
| **Grenzfall:** Punkt 4 auf 8 m, Strecke 8 mit 8 m, Punkt 6 auf 4 m | 187 031,08 Pa | 241 084,28 Pa | 204 557,68 Pa | 4 über 1–2–4 |

Im Grenzfall hat die nahe Entnahmestelle den kürzesten Weg und mit 34 515,72 Pa den kleinsten Druckverlust. Die Höhe von 8 m kostet 78 453,20 Pa und macht sie trotzdem zur ungünstigsten.

Ein weiterer Grenzfall prüft den Gleichstand der Entnahmestellen 5 und 6 bei 2700 / (1000 · 9,80665) ≈ 0,2753 m Höhe, dazu je 1 mm darunter und darüber.

## Tests

27 Tests, geschrieben und noch nicht ausgeführt.

| Datei | Inhalt |
|---|---|
| [`tests.rs`](../../src/trinkwasser/tests.rs) | Handrechnung, Höhe, Grenzfall, Gleichstand, Kennlinie, Gerät, Gleichzeitigkeit, Ring, offenes Ende, fehlender Zulauf, Zeichenrichtung |
| [`tests/eingaben.rs`](../../src/trinkwasser/tests/eingaben.rs) | fehlende und unbelegte Eingaben, nur abhängige Schritte werden ungültig, Wiederholung früherer Läufe, abgewiesene Kennwerte |
| [`tests/gegenrechnung.rs`](../../src/trinkwasser/tests/gegenrechnung.rs) | unabhängige Gegenrechnung für die drei Fälle oben und 200 erzeugte Verzweigungen |
| [`tests/modell.rs`](../../src/trinkwasser/tests/modell.rs) | derselbe Fall aus dem Leitungsnetz, Vorschau, Rücknahme, JSON, Speichern und Laden, Sanitärobjekte, Bericht |

Die Gegenrechnung benutzt weder die Fließordnung noch die Rechenschritte des Moduls. Sie sucht den Weg rückwärts ab der Entnahmestelle, zählt den Durchfluss über alle Wege ab und bilanziert in Metern Wassersäule statt in Pascal. Die Kennlinie ist dort eigens ausgeschrieben.

Vorgesehener Lauf im Ordner `Plan-Rust`:

```powershell
cargo test --locked --package kionov-plan trinkwasser::
```

## Grenzen

- Keine Bemessung, keine Wahl von Rohrweiten, keine Aussage zur Hygiene und keine fachliche Freigabe.
- Der Durchfluss ist die Summe aus Menge × Gleichzeitigkeit je Entnahmestelle. Ein Spitzendurchfluss je Teilstrecke nach einem Regelwerk ist nicht enthalten.
- Ringe werden erkannt und nicht gerechnet.
- Die lineare Interpolation überschätzt das Druckgefälle zwischen zwei Punkten einer nach oben gekrümmten Kennlinie leicht. Dichter belegte Punkte verkleinern die Abweichung.
- Warmwasser und Zirkulation sind nicht Teil dieses Pakets.

## Offen

- Erste Übersetzung und Testlauf.
- Fachliche Gegenprobe durch eine Person mit Sanitärplanung, möglichst an einem bereits gerechneten Netz.
- Eingabefenster und Anzeige im Plan. Bisher gibt es die Vorgänge im Kern, als JSON und das Ergebnis im Ausgabepaket. An das Agentenpanel ist der JSON-Eingang noch nicht angeschlossen.
- Der Rechenstand selbst wird wie bei RECH-01 nicht im Plan gespeichert. Gespeichert sind die Kennwerte mit Quellen und Eingaberevision, daraus entsteht er neu.
- Ergänzung von `m³/h`, `Pa/m` und `m/s` in `EINHEITEN` beim Zusammenführen.
