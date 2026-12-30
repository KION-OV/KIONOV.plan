# ENE-03 · Wärmebrücken

**Stand 30. Dezember 2026: Die 17 eigenen Tests zu ENE-02 und ENE-03 bestehen, ebenso die Tests der laufenden Energieanzeige und der betroffenen Bereiche (zusammen 187, einer ausgelassen). Der vollständige Lauf steht noch aus. Die Prüfbilder der Fenster sind noch nicht aufgenommen.**

PLAN erkennt die Anschlüsse der beheizten Hülle mit ihrer Länge. Jeder Meter zählt einmal. Belegte Kennwerte ψ trägt der Nutzer je Anschlusstyp ein. Bis alle belegt sind, gilt ein pauschaler Ansatz, der als Annahme gekennzeichnet ist.

## Bedienung

Die Anschlüsse stehen im Fenster „Hüllflächen und Wärmebrücken“, das sich über die Befehlssuche öffnet.

- **Anschluss wählen:** Darunter erscheinen das Eingabefeld für ψ mit Quelle und Stand sowie alle Stellen im Plan mit „Zeigen“.
- **Gilt für:** Ein Kennwert ψ gehört immer zu den Flächenmaßen seiner Quelle. Zur Wahl stehen die Maße von PLAN, Innenmaß und Außenmaß.
- **Eigener Zuschlag:** Ersetzt die Startannahme durch einen belegten pauschalen Wert.
- **KI-Agent:** Der Fachauftrag „Hüllflächen und Wärmebrücken“ sendet dieselben Aufträge wie das Fenster und zeigt vorher die Wirkung.

Jede Eingabe ist ein Schritt mit Strg+Z und steht mit Eingaberevision im Projekt.

## Erkannte Anschlüsse

| Gruppe | Anschlüsse |
|---|---|
| Unten | Sockel, Kellerwand unter beheizten Räumen, Deckenrand zum unbeheizten Raum |
| Mitte | Deckenrand, Auskragung, Balkonplatte, Dach an aufgehender Wand |
| Oben | Traufe, Ortgang, First, First am Pultdach, Dachrand ohne geneigtes Dach |
| Senkrecht | Außenecke, Innenecke, einbindende Innenwand, Wechsel des Wandaufbaus |
| Öffnung | Sturz, Bank, Laibung, Schwelle, Schwelle über der Balkonplatte |

Die Linien liefert der Geometriekern der gemeinsamen Bibliothek, den auch BUILDINGPHYSICS verwendet. PLAN ordnet sie ein und verhindert zwei Doppelzählungen:

- Unter einer bodentiefen Öffnung zählt die Schwelle, nicht zusätzlich der Deckenrand darunter.
- Vor einem auskragenden Balkon zählt die Balkonplatte, nicht zusätzlich der Deckenrand. Die Lagerung kommt aus der Angabe des Balkons (BIM-32). Fehlt sie, bleibt die Frage offen.

Der First zählt nur, wenn das Dach selbst die gedämmte Hülle ist. Unter einem kalten Dachraum liegt er außerhalb, das Fenster sagt das.

## Kennwerte

Ein Kennwert gilt für einen Anschlusstyp. Den Typ bestimmen die Art, die beteiligten Aufbauten, die beheizten Seiten und bei Ecken der Winkel. Ändert sich ein Aufbau, gilt der alte Wert nicht mehr. Er bleibt unter „Kennwerte ohne Anschluss“ stehen und zählt nicht.

| Fall | Was zählt |
|---|---|
| Mindestens ein Anschluss ohne nutzbaren Kennwert | Pauschaler Zuschlag auf die ganze beheizte Hülle. Belegte Werte stehen daneben und werden nicht addiert |
| Alle Anschlüsse belegt | Summe aus ψ und Länge. Der Zuschlag entfällt |
| Kennwert für Innen- oder Außenmaß | Bleibt offen. PLAN rechnet ihn nicht um. Sturz, Bank und Laibung hängen nur an der Öffnung und zählen trotzdem |
| Eine Stelle lässt sich nicht zuordnen | Der Zuschlag bleibt, die Stelle steht unter „Offene Punkte“ |

Der Zuschlag beträgt ohne eigene Angabe 0,10 W/(m²K). Er folgt der Regel der EnEV, Anlage 1 Nr. 2.5, für Gebäude ohne Nachweis der Wärmebrücken. Die EnEV ist seit November 2020 durch das GEG ersetzt. Der Wert ist deshalb überall als Startannahme gekennzeichnet und vor einer Freigabe am geltenden Regelwerk zu prüfen.

PLAN liefert keine Kennwerte mit. Für ihre Berechnung ist KIONOV.buildingphysics vorgesehen.

## Laufende Energieanzeige

Der Wärmeverlust in der Kennzahlenleiste (LIVE-03) enthält jetzt die Wärmebrücken. In den Einzelheiten stehen Hülle, Lüftung und Wärmebrücken getrennt. Eine Meldung nennt den längsten offenen Anschluss oder den mit dem größten Verlust und springt zum Bauteil. Der pauschale Ansatz steht mit Fläche und Quelle unter „Damit wurde gerechnet“.

Gerechnet wird mit der vollen Temperaturdifferenz zwischen Raum und Außenluft. An Keller, Erdreich und Dachraum überschätzt das den Betrag der Wärmebrücke, weil es dort wärmer ist als außen. Die Heizlast je Raum enthält weiterhin keine Wärmebrücken. Das steht unter „Das fehlt noch“.

## Handrechnung

Die [Handrechnung](Handrechnung.py) entstand vor dem Programm und schreibt das [Prüfblatt](Pruefblatt.csv). Die [Tests](../../src/gebaeudehuelle/tests.rs) lesen die Sollwerte von dort.

**Referenzwohnhaus mit unbeheiztem Keller, Längen in m**

| Anschluss | Soll | Anschluss | Soll |
|---|---:|---|---:|
| Sockel am Anbau | 10,99 | Außenecken | 26,38 |
| Deckenrand zum Keller | 30,36 | Innenecken | 5,46 |
| Kellerwand unter dem Anbau | 4,00 | Einbindende Innenwände | 34,11 |
| Deckenrand zwischen den Geschossen | 34,00 | Fenstersturz | 27,69 |
| Anbaudach an der Ostwand | 4,00 | Fensterbank | 24,17 |
| Traufe | 24,00 | Schwelle an bodentiefen Fenstern | 3,52 |
| Ortgang | 26,00 | Fensterlaibung | 56,13 |
| First in der gedämmten Hülle | 0 | Sturz, Schwelle und Laibung der Haustür | 1,14 / 1,14 / 4,52 |

**Zwei Räume, 135,50 m² Hülle**

| Ansatz | Leitwert |
|---|---:|
| Startannahme 0,10 W/(m²K) | 13,55 W/K |
| Eigener Zuschlag 0,05 W/(m²K) | 6,78 W/K |
| Nur Sockel belegt | 2,60 W/K belegt, es gelten 13,55 W/K |
| Alle Anschlüsse belegt | 4,28 W/K |

**Gedämmtes Satteldach:** First 8,00 m, Traufe 16,00 m, Ortgang 11,33 m, Außenecken 14,06 m.

**Haus mit Balkon:** Balkonplatte 3,00 m, Schwelle darüber 1,00 m, Deckenrand 200,00 m.

**Energieanzeige bei −12 °C:** 1125,0 W ohne Wärmebrücken, 1618,5 W mit Startannahme, 1306,8 W mit belegten Anschlüssen.

Alle Programmwerte weichen höchstens 0,001 vom Sollwert ab. Weitere Tests prüfen, dass kein Meter doppelt liegt, dass jeder Auftrag ein Schritt ist und beim Speichern bleibt, dass ein geänderter Aufbau den Kennwert ungültig macht und dass ungültige Angaben den Plan nicht erreichen.

## Grenzen

- Nicht erfasst sind Durchdringungen, Dachfenster, Gauben und Sheds, Innenwände auf der Kellerdecke, Anschlüsse an der Wand zwischen beheizten und unbeheizten Räumen, Innenwände unter der Dachschräge und Anschlüsse an ein Nachbarhaus. Sind alle erkannten Anschlüsse belegt, fehlen diese im Ergebnis.
- PLAN rechnet Kennwerte für Innen- oder Außenmaß nicht um.
- Punktförmige Wärmebrücken wie Stützen und Anker fehlen.
- Der Geometriekern der Bibliothek zählt den Deckenrand unter einer bodentiefen Öffnung des oberen Geschosses mit. PLAN schneidet ihn heraus. BUILDINGPHYSICS weist dort bis zu einer Änderung der Bibliothek größere Längen aus.
- Ein Nachweis nach DIN 4108 Beiblatt 2 oder DIN EN ISO 10211 entsteht hier nicht.
