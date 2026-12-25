# ELT-07 · Kurzschlussströme der Leitung

Bericht vom 24. Dezember 2026. **Typprüfung und Tests am 25. Dezember 2026 bestanden.** Alle 11 Tests dieses Pakets laufen durch, Einzelheiten stehen unter [Prüflauf](../ELT-08/Schutzkonzept.md#prüflauf). Das Paket baut auf [ELT-06](../ELT-06/Spannungsfall.md) auf.

## Umfang

Für jeden Stromkreis entstehen der größte und der kleinste Kurzschlussstrom, jeweils am Anfang und am Ende der Leitung. Dazu kommt die thermische Beanspruchung mit Mindestquerschnitt und zulässiger Dauer am Leitungsende. Die Ansicht „Bemessung“ zeigt den größten Strom am Anfang und den kleinsten am Ende in der Tabelle, alle übrigen Werte in den Zwischenwerten.

- **Netzimpedanz als Eingabe.** Gebraucht werden zwei Angaben am Verteiler, je mit Wirk- und Blindanteil: die kleinste Netzimpedanz für den größten Strom und die größte Schleifenimpedanz für den kleinsten Strom.
- **Keine stille Übernahme.** Die Impedanz eines vorgelagerten Verteilers gilt nicht für den nachgeordneten, weil die Zuleitung dazwischen fehlt. Das Feld bleibt dort offen. Spannung und Spannungsfaktoren gelten im ganzen Netz.
- **Keine eingebauten Zahlenwerte.** Spannungsfaktoren, Temperatur im Fehlerfall, Schutzleiter, Materialbeiwert k, Dauer und Durchlassenergie sind Eingaben mit Quelle und Stand.
- **Ausgabe.** Das Stromkreisverzeichnis enthält die neuen Werte und Prüfungen.

## Rechenweg

| Größe | Formel |
|---|---|
| Größter Strom | I = c_max · U / √3 / \|Z_Netz + f · Z_Leiter(20 °C)\| |
| Kleinster Strom | I = c_min · U / √3 / \|Z_Schleife + Z_Außenleiter(ϑ) + Z_PE(ϑ)\| |
| Leiter | R = ρ₂₀ · (1 + α · (ϑ − 20 °C)) · L / S, X = x · L |
| Erwärmung | I² · t oder Durchlassenergie ≤ k² · S² |
| Mindestquerschnitt | S = √(I² · t) / k |
| Zulässige Dauer am Ende | t = k² · S² / I² |

f ist 1 im Drehstromkreis (dreipoliger Fehler) und 2 im Wechselstromkreis (Außenleiter gegen Neutralleiter). Am Leitungsanfang entfällt die Leitung. L ist der längste Weg aus ELT-05.

Die Erwärmung wird ohne Wärmeabgabe gerechnet und ist deshalb auf 5 s begrenzt. Unter 0,1 s verlangt das Programm die Durchlassenergie des Schutzorgans, weil I² · t dann zu klein ausfallen kann. Beide Schranken folgen HD 60364-4-43, Abschnitt 434.5.2. Die Fundstelle ist aus dem Fachwissen des Agenten angegeben und am Normtext zu prüfen. Liegt eine Durchlassenergie vor, geht sie der Dauer vor.

**Prüfungen.** „Kurzschlussströme“ ist erfüllt, wenn alle Angaben vorliegen und der kleinste Strom an keiner Stelle größer ist als der größte. „Thermische Beanspruchung“ vergleicht die Stromwärme am Leitungsanfang mit k² · S².

## Handrechnung

Frei gewählte Kennwerte: U = 400 V, c_max = 1,05, c_min = 0,95, Netz 30 + j40 mΩ, Schleife 60 + j80 mΩ, ρ₂₀ = 0,02 Ω·mm²/m, α = 0,004 1/K, ϑ = 160 °C, x = 0,08 mΩ/m, k = 100 A·√s/mm². Leitung 50 m, Außen- und Schutzleiter 2,5 mm². Daraus R(20 °C) = 400 mΩ und X = 4 mΩ je Leiter, Außen- und Schutzleiter warm zusammen 1248 mΩ.

| Fall | Impedanz | Strom |
|---|---:|---:|
| Größter Strom am Anfang | 30 + j40 mΩ | 4849,74 A |
| Größter Strom am Ende, Wechselstrom | 830 + j48 mΩ | 291,67 A |
| Größter Strom am Ende, Drehstrom | 430 + j44 mΩ | 560,99 A |
| Kleinster Strom am Anfang | 60 + j80 mΩ | 2193,93 A |
| Kleinster Strom am Ende | 1308 + j88 mΩ | 167,35 A |

Zulässig sind (100 · 2,5)² = 62500 A²s, am Ende also 2,232 s. Mit einer angenommenen Dauer von 0,2 s ergeben sich am Anfang 4704000 A²s. Das verletzt die Grenze, nötig wären 21,69 mm². Erst eine belegte Durchlassenergie bis 62500 A²s erfüllt die Prüfung.

**Unabhängige Gegenrechnung.** Die Werte stammen aus einer getrennten Rechnung mit komplexen Zahlen in Python ohne Code des Programms. Eine Gegenprobe durch eine Fachperson steht aus.

## Prüffälle

11 Tests in [`src/elektro/kurzschlusstests.rs`](../../src/elektro/kurzschlusstests.rs).

| Fall | Erwartung |
|---|---|
| Fehler am Anfang und am Ende desselben Stromkreises | Werte der Tabelle |
| Drehstrom | eine Leiterlänge, kleinster Strom unverändert |
| Dauer 0,2 s, 0,1 s und 0,099 s | verletzt, verletzt, offen ohne Durchlassenergie |
| Durchlassenergie 62500 und 62501 A²s | eingehalten, nicht eingehalten |
| Jeder Kennwert einzeln entfernt | Prüfung offen, Kennwert genannt |
| Schleife kleiner als Netz, Impedanz null | Widerspruch gemeldet, kein unendlicher Strom |
| Impedanz nur am vorgelagerten Verteiler | bleibt offen, Spannungsfaktor gilt weiter |
| Kennwert, Netzimpedanz oder Länge geändert | nur betroffene Stromkreise neu, alter Lauf wiederholbar |
| Unzulässige Werte, falscher Ort | abgelehnt |
| Speichern, Laden, Verzeichnis | gleiche Werte in der Datei |
| Klickweg | Netzimpedanz am Verteiler eintragen, Prüfung am Stromkreis sehen |

## Grenzen

- Vorbemessung ohne fachliche Freigabe. Sie ersetzt keine Kurzschlussberechnung des Netzes.
- Die Zuleitung zwischen Verteilern hat noch kein eigenes Objekt. Ihre Impedanz muss in den Angaben am Verteiler enthalten sein.
- Der größte Strom im Wechselstromkreis nutzt am Anfang dieselbe Netzimpedanz wie der dreipolige Fehler. Eine größere Impedanz des Neutralleiters im Netz bleibt unberücksichtigt und das Ergebnis damit auf der sicheren Seite.
- Der Neutralleiter hat den Querschnitt des Außenleiters. Beiträge von Motoren und Einspeisern fehlen.
- Der kleinste Strom gilt für den Fehler gegen den Schutzleiter. Die Netzform ist nicht modelliert. In einem TT-Netz muss die Schleifenimpedanz den Erdungsweg enthalten.
- Der Schutzleiter selbst wird thermisch nicht geprüft.
- Die Reaktanz des Schutzleiters entspricht dem Belag des Außenleiters.

## Änderungen an gemeinsamen Dateien

- `src/rechnung/mod.rs`: Einheiten `mΩ`, `A·√s/mm²`, `A²s` und `s`.

Außerdem ist im Bericht zu ELT-06 die Zahl der Tests auf 17 berichtigt.

## Offene Punkte

1. Sichtprüfung mit vollständig belegten Kennwerten. Am Bild geprüft ist die Ansicht „Bemessung“ mit offenen Angaben.
2. Fachliche Gegenprobe durch eine Elektrofachkraft, einschließlich der Fundstelle zu 0,1 s und 5 s.
3. Zuleitungen zwischen Verteilern, damit sich Impedanzen durch das Netz fortschreiben lassen.
