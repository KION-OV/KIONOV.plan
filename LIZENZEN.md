# Lizenzen

Copyright © 2026 Dietmar Siegele und die Mitwirkenden von KIONOV.plan.

| Teil | Ordner | Lizenz |
|---|---|---|
| Anwendung KIONOV.plan mit Aufmaß-, Geometrie- und Bildkern, Mobilteil, Tests und Dokumentation | `Plan-Rust`, `KIONOV-Design` und alles ohne eigene Angabe | [GNU Affero General Public License 3.0 only](LICENSE) (`AGPL-3.0-only`) |
| Tragwerk, Bewehrung und Holzwerk aus KIONOV.struct, KIONOV.rebar und KIONOV.timber | `Plan-Rust/Tragwerk` | `AGPL-3.0-only`, siehe [Herkunft](Plan-Rust/Tragwerk/Herkunft.md) |
| Bauteilbibliothek | `Bibliothek` | [Apache License 2.0](Bibliothek/LICENSE) (`Apache-2.0`) |
| Nennmaße der Profilreihen HE A und HE B, abgelesen in [BOLTS](https://boltsparts.github.io) | `Plan-Rust/Tragwerk/src/stahlbau/reihe.rs` | Quelle unter LGPL 2.1 oder später. Übernommen sind nur Maße, kein Programmtext |
| Schriften Inter und Montserrat | `Plan-Rust/assets` | SIL Open Font License 1.1, siehe [Inter](Plan-Rust/assets/Inter-Lizenz.txt) und [Montserrat](Plan-Rust/assets/Montserrat-Lizenz.txt) |
| Symbole aus Lucide | `Plan-Rust/assets` | ISC-Lizenz, siehe [Lucide](Plan-Rust/assets/Lucide-Lizenz.txt) |
| Richtpreisverzeichnis der Autonomen Provinz Bozen – Südtirol | nicht enthalten. Wer es nutzt, holt die Dateien beim [Land](https://contratti-pubblici.provincia.bz.it/de/informationssystem-offentliche-vertraege/richtpreisverzeichnis-2026) und liest sie in PLAN ein | Creative Commons Namensnennung 3.0 (`CC BY 3.0`). PLAN zeigt Quelle und Lizenz beim Katalog an |
| Rust-Abhängigkeiten | `Plan-Rust/Cargo.lock` | jeweils eigene Lizenz des Pakets, überwiegend MIT oder Apache-2.0 |

## Was das praktisch heißt

- Du darfst KIONOV.plan nutzen, untersuchen, ändern und weitergeben. Wer eine geänderte Fassung weitergibt oder Nutzern über ein Netzwerk zur Verfügung stellt, muss deren vollständigen Quellcode unter derselben Lizenz anbieten.
- Die Bauteilbibliothek steht unter der freizügigeren Apache-Lizenz. Sie darf auch in Programmen mit anderer Lizenz verwendet werden, solange Lizenz- und Copyright-Hinweise erhalten bleiben.
- Alle Beispiel- und Testdaten sind synthetisch. Die Materialkennwerte der Bibliothek sind keine freigegebenen Bemessungswerte. Die Software ersetzt keine fachliche Prüfung durch eine befugte Person.

## Marke

Die Lizenzen umfassen keine Rechte an Namen und Zeichen „KIONOV“, „KIONOV.plan“ und den Logos in `Plan-Rust/assets/KIONOV-*.png`. Für eine veränderte Weitergabe einen eigenen Namen und ein eigenes Zeichen verwenden. Ein sachlicher Hinweis wie „beruht auf KIONOV.plan“ ist erlaubt.
