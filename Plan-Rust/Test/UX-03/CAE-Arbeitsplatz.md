# UX-03 · Modell und Auswertung in PLAN

30. Dezember 2026 · Windows x64 · 0.9.9 · lokale Entwicklung auf Basis von `f2905c4b`

Unter **Bereiche** lassen sich die vier Fachbereiche anheften, Leisten und Teilung merken, die Standardanordnung laden und abgetrennte Fenster zurückholen. **Alt+Links** führt zur letzten Objektauswahl zurück. **Strg+Alt+T** schaltet die Tabelle um. Im Tabellenfenster wählen **↑ / ↓** das Bauteil. **Strg+Enter** dockt die Tabelle an.

## Referenzen

- **Wohnhaus F13** zeigt D02 mit Wandaufbau, Rahmentiefe aus dem Fenstertyp und offenen Angaben. Die Hüllansicht markiert den 2,510 m langen Sturz an W3. Der ψ-Wert bleibt offen. Die Räume in der Modelltabelle beziehen sich auf die gesamte Bezugswand.
- **Umbau W42** wechselt ins zweite OG und öffnet die Tragrollenliste. **Hotel E.19** markiert das Restaurant in Grundriss und Raumliste. Bei wenig Platz sind Eigenschaften umschaltbar und Listen scrollbar.
- **Büro** vergleicht den Transmissionsverlust für das ganze Gebäude mit den vorhandenen synthetischen Prüfeingaben. Die lokalen Bezugsflächen folgen der Zone. **T-01** vergleicht die beiden Seiten des Lastsprungs bei 3,00 m. Ohne seitliche Halterung bleiben Kurven und Stationen ausgeblendet. Der Überschlag ist kein Nachweis.

## Prüfung und Grenzen

`cargo build -p kionov-plan --locked --offline` und neun native Läufe von `kionov-plan.exe --cae-probe --cae-fenster --fensterprobe=2560-100` mit wechselnder Größe bestanden. Acht PNG je Größe liegen unter `target/CAE/0.9.9`. Geprüft wurden 720, 1024, 1280, 1440, 2560 und 3440 Punkte bei 100 % sowie 3840 × 2160 bei 125, 150 und 200 %. Alle 27 Messungen an F13 ergaben drei getrennte Maßtexte, auch bei 60 % des Ausgangszooms.

Die Probe speist Tastaturereignisse im nativen Tabellenfenster ein und kontrolliert Auswahl, Andocken, Rückholen außerhalb des Sichtbereichs und Wiederherstellung aus einer lokalen Layoutdatei. Ab 1440 Punkten prüft sie nach maximierter 3D-Ansicht wieder Auswahl, Kameramitte und Maßstab. Detail, Raumliste und Diagramme wurden getrennt geöffnet und zurückgeholt. Die zehn Eingabe- und Rücknahmetests stammen vom früheren Stand `de7d60cb`.

Nur ein Bildschirm war verfügbar. Physischer Monitorwechsel, Abziehen eines Monitors, vollständige Regression und unabhängige Fachabnahme bleiben offen. Die neue Bauphysik-Engine und ihre Formulare werden separat integriert.
