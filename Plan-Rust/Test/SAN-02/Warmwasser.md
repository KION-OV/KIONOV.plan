# SAN-02 · Warmwasser

Stand vom 24. Dezember 2026. **Typprüfung und Testlauf in der Koordination offen.** Der Quelltext ist geschrieben, formatiert und gegengelesen. Übersetzt oder ausgeführt wurde er noch nicht. Die Handwerte unten stammen aus einer eigenen Rechnung in Python außerhalb des Programms.

## Umfang

Das Fenster „Trinkwassernetz“ hat einen neuen Reiter „Warmwasser“. Ein Strang des Leitungsnetzes führt Warmwasser, sobald dort Angaben dazu stehen. Seine Übergabe ist dann der Anschluss am Erwärmer.

- **Bedarf je Nutzungseinheit.** Eine Einheit hat Zapfungen mit Menge, Nutztemperatur, Beginn und Dauer. Jede Zeile braucht eine Quelle. Daraus folgen Wärme am Tag, Volumen bei Erwärmertemperatur und die größte gleichzeitige Leistung.
- **Speicher oder Durchfluss.** Die Wahl steht je Einheit oder einmal für alle Einheiten an einem gemeinsamen Erwärmer.
- **Wasserinhalt.** Je Entnahmestelle steht der Inhalt der Leitung ab dem Erwärmer, dazu die Zeit bis zum warmen Wasser bei vollem Durchfluss.
- **Zirkulation.** Überschreitet der Inhalt die eingetragene Grenze, nennt ein Befund die Entnahmestelle und den Grund. Ein Klick darauf zeigt den Weg im Grundriss.
- **Rechenweg.** Jeder Schritt lässt sich aufklappen und zeigt Ergebnis, Zwischenwerte und Eingaben mit Quelle. Derselbe Inhalt steht in `Trinkwasser.txt`.

## Verfahren

| Schritt | Rechnung |
|---|---|
| Wärme je Zapfung | Q = ρ · V · c · (θ Nutz − θ kalt) / 3600 |
| Volumen am Erwärmer | V · (θ Nutz − θ kalt) / (θ Erwärmer − θ kalt) |
| Größte gleichzeitige Leistung | größte Summe Q / Dauer aller Zapfungen, die zum selben Zeitpunkt laufen |
| Durchfluss | nötige Leistung = größte gleichzeitige Leistung |
| Speicher | größter Fehlbetrag der Summenlinie aus Entnahme und Nachheizung, geteilt durch Wärme je Liter und nutzbaren Anteil |
| Wasserinhalt | Σ π · d² / 4 · L ab dem Erwärmer |

Grundlage sind die Wärmebilanz des Wassers und das allgemeine Summenlinienverfahren. Es ist kein Nachweis nach einer bestimmten Norm. Bedarfswerte, Temperaturen, Dichte, Wärmekapazität, nutzbarer Anteil und zulässiger Wasserinhalt sind Eingaben mit Quelle. PLAN bringt dafür keine Werte mit.

Zeitpunkte rechnet das Verfahren in ganzen Sekunden. Zwei Zapfungen, die direkt aufeinander folgen, zählen damit nicht als gleichzeitig. Der Zapfplan wiederholt sich täglich und darf über Mitternacht reichen.

## Prüffälle mit Handrechnung

Synthetische Werte: 10 °C kalt, 60 °C am Erwärmer, 1000 kg/m³, 4,2 kJ/(kg·K), Heizleistung 2 kW, nutzbarer Anteil 0,8.

| Zapfung | Menge | Temperatur | Beginn | Dauer | Wärme | Leistung |
|---|---:|---:|---:|---:|---:|---:|
| Dusche | 60 l | 40 °C | 7:00 | 6 min | 2,1 kWh | 21 kW |
| Spüle | 20 l | 35 °C | 7:03 | 4 min | 0,58333 kWh | 8,75 kW |
| Bad | 150 l | 40 °C | 19:00 | 15 min | 5,25 kWh | 21 kW |

| Größe | Wert |
|---|---:|
| Tagesbedarf | 7,93333 kWh, 136 l bei 60 °C |
| Größte gleichzeitige Leistung ab 7:03 | 29,75 kW, 510 l/h |
| Größter Fehlbetrag am Abend, (21 − 2) · 0,25 | 4,75 kWh |
| Speicher 4,75 · 3600 / (4,2 · 50) / 0,8 | 101,7857 l |
| **Grenzfall:** Heizleistung genau Tagesbedarf / 24 h | 110,7292 l |
| Heizleistung 1 % darunter | kein Ergebnis, Grund wird genannt |
| Wasserinhalt bis Entnahmestelle 4, 5, 6 bei 16 mm | 2,4127 l · 6,0319 l · 5,8308 l |

Eine zweite Rechnung in Sekundenschritten kommt ohne die Ereignisse des Verfahrens aus und liefert dieselben Zahlen. Sie liegt als Test bei.

## Tests

14 Tests geschrieben, Lauf in der Koordination offen. Sie liegen in [`tests/warmwasser.rs`](../../src/trinkwasser/tests/warmwasser.rs) und decken Handrechnung, Volumenbilanz, Gegenprobe, Mitternacht, Grenzfälle, fehlende Angaben, abgewiesene Werte, Veralten nach einer Netzänderung, Speichern und Laden, alte Projekte ohne Warmwasser sowie die Bedienung mit Klicks ab.

## Entscheidungen

- Das Leitungsnetz kennt kein eigenes Gewerk Warmwasser. Warmwasser ist deshalb ein Trinkwasserstrang mit eigener Strangnummer. `src/netze.rs` bleibt unverändert.
- Neue Projektfelder stehen unter `trinkwasser.warm`. Ohne Inhalt werden sie nicht gespeichert.
- Die Eingabemaske, die belegten Angaben und die Anzeige des Rechenwegs liegen in `block.rs`, `maske.rs` und `nachweis.rs`. SAN-03, SAN-04, SAN-05, REG-02 und REG-03 nutzen sie mit.

## Grenzen und offene Punkte

- Die Nachheizung läuft im Verfahren sofort und mit voller Leistung an. Schaltpunkte, Mischzonen und Anlaufzeiten stecken nur im nutzbaren Anteil.
- Zur Hygiene und zur Temperaturhaltung sagt das Ergebnis nichts aus.
- Den Energiebedarf des Gebäudes rechnet KIONOV.energy. Hier geht es nur um die Größe von Erwärmer und Leitung.
- Der Fachauftrag für den Agenten (KI-10) bietet die neuen Vorgänge noch nicht an. Als JSON sind sie lesbar.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

`src/rechnung/mod.rs`: eine Zeile mit den Einheiten `l` und `kJ/(kg·K)`.
