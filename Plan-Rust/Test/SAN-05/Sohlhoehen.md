# SAN-05 · Gefälle und Sohlhöhen

Stand vom 25. Dezember 2026. **Übersetzt und getestet.** 12 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Auch die Tests zur Anbindung an den KI-Agenten bestanden, ohne echtes Sprachmodell. Der Reiter „Höhen“ wurde nicht eigens am Bild geprüft.

## Umfang

Das Fenster „Schmutzwasser“ aus [SAN-04](../SAN-04/Schmutzwasser.md) hat einen weiteren Reiter „Höhen“.

- **Längsschnitt.** Er zeigt den Fließweg eines Gegenstands bis zum Kanal, mit Decken, Gelände, Rückstauebene, Kanalsohle, Gefälle und Achshöhen. Strecken mit Befund sind rot, ungeklärte braun. Ohne Auswahl erscheint der tiefste Gegenstand.
- **Sohlhöhen.** Für jede liegende Leitung stehen Sohle oben und unten, Gefälle, Überdeckung oder die Lage in der Decke in einer Tabelle.
- **Eingaben.** Mindestgefälle, Außendurchmesser, Sohlhöhe des Kanals, Rückstauebene, Geländehöhe und Mindestüberdeckung, jeweils mit Quelle. Einzelne Strecken können abweichen und sind als „Im Gebäude“ oder „Im Erdreich“ wählbar.
- **Befunde mit Grund.** Fehlendes oder zu kleines Gefälle mit der fehlenden Höhe in Millimetern, Sohle unter dem Kanal, Gegenstand nicht über der Rückstauebene, zu geringe Überdeckung und Leitung in der Decke.

## Verfahren

| Größe | Rechnung |
|---|---|
| Sohle | Achshöhe des Netzpunkts − halber Innendurchmesser |
| Fehlende Höhe | (Mindestgefälle − Gefälle) · waagrechte Länge |
| Höhe über dem Kanal | Sohle am Anschluss − eingetragene Kanalsohle |
| Rückstau | Achshöhe am Gegenstand − Rückstauebene |
| Überdeckung | Geländehöhe − höchster Rohrscheitel der Strecke |
| Lage in der Decke | größte Überschneidung von Rohraußenmaß und Decke entlang der Strecke |

Die Decke reicht von der Unterseite der Rohdecke bis zum fertigen Fußboden und kommt aus dem Gebäudemodell. Sie zählt nur dort, wo die Rohrachse über ihrem Grundriss liegt, auch bei Platten mit Kerben. Der Längsschnitt zeichnet sie ebenso. Alle Höhen gelten im Höhensystem des Leitungsnetzes.

## Prüffälle von Hand

| Fall | Ergebnis |
|---|---:|
| Achse am Kanal −1,00 m, innen 100 mm | Sohle −1,05 m |
| Kanalsohle −1,20 m | 0,15 m darüber |
| 2 % statt 3 % auf 4 m | 40 mm fehlen |
| Scheitel −0,92 + 0,055 m unter Gelände ±0,00 | 0,865 m Überdeckung |
| Rohr 110 mm, Achse 2,80 m, Decke bis 2,80 m | 55 mm in der Decke |
| Rohr ganz in der Decke | 110 mm |
| Unterkante genau auf der Decke | 0 mm, kein Befund |
| Decke beginnt erst auf halber Strecke, Achse dort 2,82 m | 35 mm in der Decke |
| Leitung ganz neben der Decke | keine Prüfung, kein Befund |

**Grenzfälle:** Leitung ohne Gefälle, Mindestgefälle genau eingehalten, Gegenstand genau auf der Rückstauebene, Leitung ohne gewählte Verlegung unter Gelände.

## KI-Agent

Der Fachauftrag „Schmutzwasser“ aus SAN-04 trägt mit `hoehen` Sohle, Rückstau, Gelände und Mindestwerte ein und mit `strecke` die Verlegung im Gebäude oder im Erdreich. Achshöhen und Leitungsverlauf ändert der Agent hier nicht. Alles Weitere steht im [Bericht zu SAN-04](../SAN-04/Schmutzwasser.md#ki-agent).

Die Tests liegen in [`tests/agent.rs`](../../src/abwasser/tests/agent.rs). `jede_operation_zu_den_sohlhoehen` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

12 Tests bestanden. Sie liegen in [`tests/hoehen.rs`](../../src/abwasser/tests/hoehen.rs) und decken die Handrechnungen, Grenzfälle, fehlende Angaben, Veralten nach einer Höhenänderung, Decken aus einem Gebäudemodell sowie Längsschnitt und Rücknahme ab.

## Entscheidungen

- Falleitungen gehen durch Decken. Sie zählen deshalb nicht als Leitung in der Decke.
- Ob eine Leitung im Erdreich liegt, entscheidet die Eingabe. Aus der Höhe allein wäre es bei einem Keller nicht zu erkennen.

## Grenzen und offene Punkte

- Für die Lage im Grundriss zählt die Rohrachse. Ein Rohr, das nur mit dem halben Durchmesser über den Plattenrand ragt, fällt nicht auf.
- Treppenöffnungen, Schächte und Lufträume sind in der Decke nicht abgezogen. Dort kann ein Befund zu viel erscheinen.
- Wände, Unterzüge und andere Gewerke prüft KIONOV.coordinate. Hier geht es nur um Höhe und Decke.
- Für den Rückstau zählt die Achshöhe am Netzpunkt. Der Wasserspiegel im Geruchverschluss ist nicht bekannt.
- Schächte, Sohlabstürze und Dämmung sind nicht abgebildet.
- Eine Schaltfläche, die Höhen passend zum Mindestgefälle setzt, gibt es nicht. Höhen ändert weiterhin das Leitungsnetz.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

`src/netze/trinkwasser.rs`: eine ungenutzte Testhilfe aus SAN-04 entfernt. Sonst keine Änderung über SAN-04 hinaus.

Für den KI-Agenten: [`src/agent/fachauftraege.rs`](../../src/agent/fachauftraege.rs) mit einer Zeile je neuem Fachauftrag, die Anzahl im Verzeichnistest und die Prüfhilfe `operation` in [`probe.rs`](../../src/agent/fachauftraege/probe.rs).
