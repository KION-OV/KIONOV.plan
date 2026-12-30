# ENE-02 · Hüllflächen

**Stand 30. Dezember 2026: Die 17 eigenen Tests zu ENE-02 und ENE-03 bestehen, ebenso die Tests der laufenden Energieanzeige und der betroffenen Bereiche (zusammen 187, einer ausgelassen). Der vollständige Lauf steht noch aus. Die Prüfbilder der Fenster sind noch nicht aufgenommen.**

PLAN bildet aus den thermischen Zonen alle Flächen der Gebäudehülle. Jede Fläche steht einmal, mit Richtung, Neigung, Aufbau, U-Wert und angrenzendem Bereich. Die Anschlüsse dazwischen beschreibt [ENE-03](../ENE-03/Waermebruecken.md).

## Bedienung

„Hüllflächen und Wärmebrücken“ öffnet sich über die Befehlssuche.

- **Hüllflächen:** Oben stehen Fläche, Leitwert und Fläche ohne U-Wert je Bereich. Darunter folgt jede Fläche mit „Zeigen“. Der Knopf führt zum Bauteil im Grundriss.
- **Übrige Flächen:** Kellerwände und andere Flächen, an denen kein beheizter Raum liegt, stehen getrennt und zählen nicht zur beheizten Hülle.
- **Offene Punkte:** Fehlende U-Werte, unbekannte Neigungen, Lücken in der Hülle und die fehlende Nordrichtung.
- **Übergabe kopieren:** Alle Flächen und Anschlüsse als JSON (`kionov.plan-huelle/1`) mit Rechenstand und Prüfsumme.

Ansehen ändert das Projekt nicht. Die Auswertung läuft im Hintergrund, solange das Fenster offen ist, und folgt jeder Zeichenänderung.

## Woher die Angaben kommen

| Angabe | Quelle |
|---|---|
| Zonen, Räume, Grenzflächen, Erdreich | Zonenmodell (ENE-01), ohne eigene Zonen dessen Vorschlag |
| Flächen und Bauteilschlüssel | Raumhülle, wie in Heizlast und Energieanzeige |
| Richtung | Außenseite der Wand im Analysemodell, mit Nordwinkel der Analyse auch ab Nord |
| Neigung | Dachkörper, Wintergarten, Lichtband oder Shed. Wände stehen senkrecht |
| U-Wert | Zugeordneter Aufbau, sonst Eingabe in der Heizlast. Dieselbe Regel wie dort |

Fehlt ein U-Wert, bleibt er offen. Startannahmen verwendet nur die laufende Energieanzeige.

## Regeln

- Wände zählen im Achsmaß mit lichter Höhe, Decken und Böden mit lichter Raumfläche. BUILDINGPHYSICS verwendet dieselben Maße.
- Öffnungen sind von der Wand abgezogen und stehen als eigene Fläche da.
- Eine gemeinsame Fläche steht einmal, aus Sicht des beheizten Raums. Zwischen zwei beheizten Zonen liegt keine Hülle.
- Neigung 0° blickt nach oben, 90° zur Seite, 180° nach unten. Eine Decke unter einem kalten Dachraum hat 0°.
- Ist ein geneigtes Dach in der Analyse als gedämmte Hülle gewählt, steht je Dachhälfte eine Fläche mit eigener Richtung. Beide zusammen sind genau so groß wie die Dachfläche der Raumhülle.

Die Summen laufen über den gemeinsamen Rechenstand (RECH-01). Dort ist jede Fläche genau eine Eingabe mit Herkunft und Einheit. Eine doppelte Eingabe weist er zurück.

## Handrechnung

Die [Handrechnung](Handrechnung.py) entstand vor dem Programm und schreibt das [Prüfblatt](Pruefblatt.csv). Die [Tests](../../src/gebaeudehuelle/tests.rs) lesen die Sollwerte von dort.

**Referenzwohnhaus mit unbeheiztem Keller**

| Richtung | Brutto | Öffnungen | Wand netto |
|---|---:|---:|---:|
| Nord | 63,22 m² | 12,55 m² | 50,67 m² |
| Ost | 47,07 m² | 6,27 m² | 40,80 m² |
| Süd | 63,22 m² | 15,61 m² | 47,61 m² |
| West | 47,07 m² | 9,56 m² | 37,51 m² |

| Bereich | Fläche |
|---|---:|
| Außenluft | 220,58 m² |
| Erdreich unter dem Anbau | 13,58 m² |
| Decke zum unbeheizten Keller, einmal | 75,23 m² |
| Decken zum Dachraum | 92,67 m² |
| **Beheizte Hülle** | **402,06 m²** |
| Kellerwände und Kellerboden, nicht beheizt | 183,56 m² |

**Zwei Räume.** Sind beide beheizt, misst die Hülle 135,50 m². Ist das Bad unbeheizt, gehören zur Hülle des Wohnraums 80,25 m², davon 12,50 m² Trennwand mit Tür. Die Außenwände haben mit 0,20 W/(m²K) einen Leitwert von 13,00 W/K.

**Gedämmtes Satteldach mit 28° über denselben Räumen.** Jede Dachhälfte misst 19,96 m², die Hülle 173,18 m².

Alle Programmwerte weichen höchstens 0,001 vom Sollwert ab. Weitere Tests prüfen den Nordwinkel, eindeutige Kennungen, die Übergabe und den Fall, dass ein Fenster gelöscht wird: Die Hülle bleibt gleich groß.

## Grenzen

- Es entsteht keine Energiebilanz. Der gemeinsame Kern mit ENERGY und BUILDINGPHYSICS fehlt noch. Verschattung, Glasanteil und solare Gewinne sind nicht enthalten.
- Der Giebel eines Wintergartens fasst zwei Dreiecke mit entgegengesetzter Richtung zusammen. Er hat deshalb keine Richtung.
- Gebogene und geneigte Wände zählen gerade und senkrecht.
- Neigung und Richtung eines Dachs gelten nur, wenn es in der Analyse als Hülle gewählt ist.
- Dachflächen mit Walm oder unterschiedlichen Neigungen bildet das Analysemodell nicht ab.

`Bibliothek/` ist unverändert. In `src/analyse/raumhuelle` kamen Richtung, Neigung und Anschlusslinien als eigenes Modul dazu, die vorhandenen Flächen blieben gleich.
