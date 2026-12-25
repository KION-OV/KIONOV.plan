# ELT-06 · Querschnitt und Spannungsfall

Bericht vom 24. Dezember 2026. **Typprüfung und Tests am 25. Dezember 2026 bestanden.** Alle 17 Tests dieses Pakets laufen durch, Einzelheiten stehen unter [Prüflauf](../ELT-08/Schutzkonzept.md#prüflauf). Das Paket baut auf [ELT-04](../ELT-04/Verteilung.md) und [ELT-05](../ELT-05/Verlegeweg.md) auf.

## Umfang

Für jeden Stromkreis entstehen Betriebsstrom, Belastbarkeit, Spannungsfall und ein Vorschlag für den kleinsten ausreichenden Querschnitt. Die neue Ansicht „Bemessung“ im Bereich „Verbraucher und Verteilung“ zeigt je Stromkreis die Prüfungen mit Grund. Zwischenwerte und Quellen lassen sich aufklappen. Von dort führt ein Sprung zum Ende des längsten Wegs und zum Verteiler.

- **Keine eingebauten Zahlenwerte.** Spannung, Leistungsfaktor, Leiterwerkstoff, Temperatur, Reaktanz, Grenze und Belastbarkeit sind Eingaben mit Quelle und Stand. Fehlt eine, bleibt die Prüfung offen und nennt sie.
- **Vorgaben am Verteiler.** Ein Wert am Verteiler gilt für seine Stromkreise und für nachgeordnete Verteiler. Ein eigener Wert am Stromkreis geht vor.
- **Belastbarkeit je Querschnitt.** Der zulässige Strom gilt für die konkrete Verlegung, mit allen Minderungen. Wechselt Leitungstyp oder Verlegeart, nimmt das Programm diese Werte zurück und sagt das.
- **Vorgänge.** Oberfläche und Agent nutzen `kreis_kennwert`, `verteiler_kennwert` und `belastbarkeit_setzen`. Vorschau, Übernahme und Rücknahme laufen wie bisher.
- **Ausgabe.** Das Projektpaket enthält `Stromkreisverzeichnis.csv` mit allen Werten, Prüfungen und offenen Punkten, sobald es Stromkreise gibt.

## Rechenweg

| Größe | Formel |
|---|---|
| Spannung gegen Neutralleiter | U₀ = U / √3 |
| Betriebsstrom je Außenleiter | I = P / (U₀ · cos φ), maßgebend ist der größte |
| Leiter bei Betriebstemperatur | r = ρ₂₀ · (1 + α · (ϑ − 20 °C)) / S |
| Spannungsfall | ΔU = L · Re[(I + I_N) · e^(−jφ) · (r + jx)] |
| Prüfungen | I ≤ I_z und 100 · ΔU / U₀ ≤ Grenze |

I_N ist die Zeigersumme der drei Außenleiterströme. Einphasig ergibt das die übliche Formel mit dem Faktor 2, bei gleich belasteten Außenleitern den Faktor 1. Es sind das ohmsche Gesetz, die lineare Temperaturabhängigkeit des Widerstands und die komplexe Wechselstromrechnung. Eine Norm wird nicht zitiert.

L ist der längste Weg aus ELT-05, P die Leistung mit Gleichzeitigkeit aus ELT-04. Die gesamte Last sitzt rechnerisch am Ende dieses Wegs. Bei einphasigen oder gleich belasteten Stromkreisen mit einheitlichem Leistungsfaktor liegt das Ergebnis damit auf der sicheren Seite.

**Vorschlag.** Das Programm geht die eingetragenen Stufen aufsteigend durch und nennt die erste, die Belastbarkeit und Spannungsfall einhält. Maßgebend ist die Bedingung, an der die nächstkleinere Stufe scheitert. Überlast und Kurzschluss prüfen ELT-07 und ELT-08.

## Handrechnung Stichleitung

Frei gewählte Kennwerte: U = 400 V, cos φ = 1, ρ₂₀ = 0,02 Ω·mm²/m, α = 0,004 1/K, ϑ = 70 °C, x = 0, Grenze 3 %. Daraus ρ = 0,024 Ω·mm²/m. L = √(30² + 40²) = 50 m, einphasig. Es gilt 100 · 2 · P · L · r / U₀² mit U₀² = 160000 / 3 V².

| Last | Querschnitt | Betriebsstrom | Spannungsfall |
|---:|---:|---:|---:|
| 2300 W | 2,5 mm² | 9,959 A | 4,1400 % |
| 2300 W | 4 mm² | 9,959 A | 2,5875 % |
| 3450 W | 4 mm² | 14,939 A | 3,8813 % |
| 3450 W | 6 mm² | 14,939 A | 2,5875 % |

Der Vorschlag wechselt mit der Last von 4 mm² auf 6 mm². Maßgebend ist beide Male der Spannungsfall.

**Unabhängige Gegenrechnung.** Die Werte wurden mit einer getrennten Zeigerrechnung in Python bestätigt. Sie bildet die drei Ströme und den Neutralleiterstrom als komplexe Zahlen und benutzt keinen Code des Programms. Für 2000 / 1000 / 500 W, cos φ = 0,8, x = 0,08 mΩ/m, 4 mm² und 50 m ergibt sie 1,66698 %. Der Test vergleicht damit. Eine Gegenprobe durch eine Fachperson steht aus.

## Prüffälle

17 Tests in [`src/elektro/bemessungstests.rs`](../../src/elektro/bemessungstests.rs).

| Fall | Erwartung |
|---|---|
| Lange Stichleitung und Laständerung | Werte der Tabelle, Vorschlag 4 und 6 mm² |
| Drehstrom gleich, einseitig, zwei Außenleiter, ungleich | Vergleich mit geschlossener Formel und Zeigerrechnung |
| Grenzfall 4,14 % bei Grenze 4,14 % und 4,139 % | eingehalten, nicht eingehalten |
| Jeder Kennwert einzeln entfernt | Prüfung offen, Kennwert genannt, kein Ersatzwert |
| Phase offen, Belastbarkeit für den Querschnitt fehlt | kein Strom, Prüfung offen |
| Keine Stufe reicht, erste Stufe reicht | kein Vorschlag, „kleinste eingetragene Stufe“ |
| Leistung im Modell geändert | Beleg ungültig, Prüfungen offen, Verstoß bleibt sichtbar, alter Lauf wiederholbar |
| Kennwert, Gleichzeitigkeit oder Vorgabe geändert | nur betroffene Stromkreise neu gerechnet |
| Andere Verlegeart | Belastbarkeit zurückgenommen |
| Werte außerhalb des Bereichs, ohne Quelle, am falschen Ort | abgelehnt |
| Speichern, Laden, Verteilung ohne Kennwerte | gleiche Werte, alte Form unverändert |
| Verzeichnis | Werte, Prüfungen und Status in der Datei |
| Agent, Klickweg, Sprung, vier Fenstergrößen | Vorschau, Übernahme, Rücknahme, Bedienung |

## Grenzen

- Vorbemessung ohne fachliche Freigabe. Quellen werden gespeichert, aber nicht inhaltlich geprüft.
- Der Spannungsfall beginnt am Verteiler des Stromkreises. Die Zuleitung zum Verteiler hat noch kein eigenes Objekt und ist nicht enthalten. Die Grenze muss dazu passen.
- Bei ungleich belasteten Außenleitern ist die Last am Leitungsende nur eine Näherung. Das Programm weist darauf hin.
- Neutral- und Außenleiter haben denselben Querschnitt. Oberschwingungen, Anlaufströme und unterschiedliche Leistungsfaktoren im Stromkreis fehlen.
- Gerechnet wird der Spannungsfall in Längsrichtung. Der kleine Queranteil bleibt außen vor.
- Je Stromkreis gilt ein Querschnitt.

## Änderungen an gemeinsamen Dateien

- `src/rechnung/mod.rs`: Einheiten `Ω·mm²/m`, `mΩ/m` und `1/K`.
- `src/ausgabe.rs`: eine Zeile für das Stromkreisverzeichnis im Projektpaket.

## Offene Punkte

1. Sichtprüfung mit vollständig belegten Kennwerten. Am Bild geprüft ist die Ansicht „Bemessung“ mit offenen Angaben.
2. Fachliche Gegenprobe durch eine Elektrofachkraft.
3. Zuleitungen zwischen Verteilern als eigene Leitung mit Spannungsfall.
