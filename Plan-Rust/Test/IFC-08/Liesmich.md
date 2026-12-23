# IFC-08 · IFC2x3 als Referenz

[Gebaeude-Fuss.ifc](Gebaeude-Fuss.ifc) ist eine von Hand geschriebene, synthetische IFC2x3-Datei. Sie stammt nicht aus dem KIONOV-Export und enthält keine Projekt- oder Kundendaten. Die Längeneinheit ist Fuß als `IfcConversionBasedUnit` mit `IfcMeasureWithUnit(IfcLengthMeasure(0.3048), Meter)`. Fläche und Volumen sind SI-Einheiten, Winkel sind Grad.

## Aufbau

| Ebene | Platzierung | Lage im übergeordneten System (ft) |
|---|---|---|
| Grundstück #60 | #43 absolut | Ursprung (100 / 40 / 0), lokale X-Achse um +90° gedreht |
| Gebäude #61 | #47 relativ zu #43 | Ursprung (20 / 10 / 0), X-Achse (0,8 / 0,6), also ca. +36,87° |
| EG #62 | #48 relativ zu #47 | ohne Versatz |
| OG #63 | #51 relativ zu #47 | Z + 10 |
| Wand OG #109 | #102 relativ zu #51 | (5 / 0 / 0), Quader 20 × 1 × 9 |
| Fensteröffnung #119 | #112 relativ zu #102 | (6 / 0 / 3), Abzug 4 × 2 × 5 über die Wanddicke |
| Fenster #130 | #123 relativ zu #112 | (0 / 0,25 / 0), Quader 4 × 0,5 × 5 |
| Wand EG #209 | #202 relativ zu #48 | (2 / 0 / 0), um +90° gedreht, Quader 12 × 0,8 × 9 |
| Durchgang #219 | #212 relativ zu #202 | (4 / 0 / 1), Abzug 3 × 2 × 5, ohne Füllung |
| Profilsäule #316 | #302 relativ zu #48 | `IfcSectionedSpine`, bewusst nicht unterstützt |

Die Hierarchie lautet Projekt → Grundstück → Gebäude → EG und OG über `IfcRelAggregates`. Die Bauteile hängen über `IfcRelContainedInSpatialStructure` an den Geschossen. Die Fensteröffnung ist über `IfcRelVoidsElement` an die OG-Wand und über `IfcRelFillsElement` an das Fenster gebunden. Der Durchgang im EG hat nur den Wandbezug.

## Unabhängige Sollwerte

Die Kette ist Welt = Grundstück ∘ Gebäude ∘ Geschoss ∘ Bauteil. Die Gesamtdrehung von 90° + 36,87° ergibt die lokale X-Achse (−0,6 / 0,8) und die lokale Y-Achse (−0,8 / −0,6).

- Ursprung Wand OG: Geschoss (5 / 0 / 10) → Gebäude (20 + 0,8·5 / 10 + 0,6·5) = (24 / 13) → Grundstück (100 − 13 / 40 + 24) = **(87 / 64 / 10) ft**.
- Ecken der OG-Wand: (87 / 64), (75 / 80), (86,2 / 63,4), (74,2 / 79,4). Weltgrenzen X 74,2–87, Y 63,4–80, Z 10–19 ft, also X 22,61616–26,5176 m, Y 19,32432–24,384 m, Z 3,048–5,7912 m.
- Volumen OG-Wand: 20 · 1 · 9 − 4 · 1 · 5 = 160 ft³ = 4,530695 m³.
- Fenster: Wandsystem X 6–10, Y 0,25–0,75, Z 3–8. Weltgrenzen X 80,4–83,2, Y 68,35–71,85, Z 13–18 ft. Volumen 10 ft³ = 0,283168 m³.
- Ursprung Wand EG: Gebäude (21,6 / 11,2) → Welt (88,8 / 61,6 / 0) ft. Achsen X (−0,8 / −0,6), Y (0,6 / −0,8). Weltgrenzen X 79,2–89,28, Y 53,76–61,6, Z 0–9 ft. Volumen 12 · 0,8 · 9 − 3 · 0,8 · 5 = 74,4 ft³ = 2,106773 m³.

Der Test rechnet die Kette in `src/ifc_modell/ifc_08.rs` mit eigenen Drehungen und Verschiebungen nach. Er liest dafür weder die Datei noch die Geometriebibliothek. Ein eigener Test vergleicht diese Rechnung zusätzlich mit den oben von Hand hergeleiteten Eckpunkten. Die Toleranz beträgt 0,00005 m und 0,00005 m³.

## Lesebericht

Die 3D-Referenz unter **Ausgabe → IFC-Abgleich → Referenz öffnen → 3D-Referenz** zeigt unter der Werkzeugleiste den eingeklappten **Lesebericht IFC2X3**. Er führt fünf getrennte Abschnitte mit höchstens 14 Zeilen in der Ansicht.

| Abschnitt | Inhalt beim Prüffall |
|---|---|
| Einheiten | Länge für 3D in ft mit 1 ft = 0,3048 m, danach jede Projekteinheit mit Typ, Name, Faktor und STEP-Nummer |
| Platzierungen | 10 lokale Platzierungen, größte Verschachtelung 6 Ebenen. Je Produkt die Kette, etwa `#130 … 6 Ebenen #123 → #112 → #102 → #51 → #47 → #43`. Bezüge, die nicht zum Behälter, Ganzen, Wirtsbauteil oder zur Öffnung passen, und absolut platzierte Bauteile werden markiert. |
| Hierarchie | Eingerückter Baum von Projekt bis Bauteil. Nicht erreichte Produkte stehen als „Ohne Zuordnung zum Projekt“ darunter. |
| Öffnungen | `#109 … ← Öffnung #119 … · gefüllt mit #130 IFCWINDOW` und `#209 … ← Öffnung #219 … · ohne Füllung`. Füllungen ohne Wirtsbauteil und lose Öffnungen werden getrennt genannt. |
| Nicht unterstützt | `#316 IFCBUILDINGELEMENTPROXY · Form IFCSECTIONEDSPINE (SectionedSpine) · kein lesbares Dreiecksnetz`. Auch Rasterplatzierungen, Kreisbezüge und unlesbare Einträge landen hier. |

## Einheiten

Die Einheitenprüfung akzeptiert jetzt Umrechnungseinheiten für Fuß, Zoll, Yard und US-Survey-Fuß. Name und Faktor müssen zusammenpassen. Ein Fuß mit 0,3 m statt 0,3048 m sperrt die 3D-Ansicht mit dem Hinweis „widersprüchlich“. Die Basis darf Meter mit SI-Präfix sein, etwa 304,8 mm. Der Faktor wird weiterhin mit der unabhängig ermittelten Skalierung der Geometriebibliothek verglichen. Unbekannte Namen bleiben gesperrt.

### Im Projekt speichern

**Geschrieben, noch nicht ausgeführt.** Bisher ließ sich eine Datei in Fuß, Zoll, Yard oder US-Survey-Fuß ansehen, aber nicht als Referenz im Projekt speichern. Jetzt sind alle Einheiten speicherbar, die der Import liest. Dazu gehören `fussdatei_laesst_sich_speichern_und_wieder_oeffnen` und `jede_lesbare_laengeneinheit_ist_speicherbar` in `src/referenzen/tests.rs`. Ältere Programmfassungen lehnen ein Projekt mit einer solchen Referenz ab.

## Automatisierte Prüfung

```powershell
cargo test --release --locked --offline ifc_modell::ifc_08
```

| Test | Prüft |
|---|---|
| `handrechnung_stimmt_mit_der_beschreibung` | Testkette gegen die Eckpunkte in diesem Bericht |
| `inventur_liest_ifc2x3_ohne_hinweise` | Schema, Attributzahl je Klasse, Öffnungs- und Füllungsbezüge |
| `lesebericht_trennt_die_abschnitte` | Einheiten, Ebenen je Produkt, Baum, gebundene Öffnungen, leere Ausfallliste vor der Geometrie |
| `fussmodell_stimmt_mit_unabhaengiger_messung` | Weltgrenzen und Volumen beider Wände und des Fensters, Ausfall von #316 im Bericht |
| `fuss_mit_millimeterbasis_ergibt_denselben_massstab` | 304,8 mm als Basis ergibt dieselbe Lage |
| `falscher_fussfaktor_bleibt_gesperrt` | Widersprüchlicher Faktor sperrt Inventur und 3D |

## Ergebnis

Alle sechs IFC-08-Tests bestehen, ebenso die 14 IFC-02-Fälle. Der Filter `ifc_` ergab am 2026-12-20 36 bestandene Tests ohne Fehler. Die Weltgrenzen beider Wände und des Fensters stimmen innerhalb von 0,05 mm mit der Handrechnung überein, die Volumen innerhalb von 0,05 dm³. Die Fensteröffnung und der Durchgang sind von den Wandkörpern abgezogen. Die Profilfolge #316 erscheint ausschließlich im Abschnitt „Nicht unterstützt“ und gilt als ausgelassenes Teilmodell.

## Offene Punkte

- Die Abnahme vergleicht mit einer unabhängigen Handrechnung. Eine IFC2x3-Datei aus einer Fremdanwendung, etwa Revit oder Allplan mit Fuß als Projekteinheit, ist noch nicht geprüft. Das Paket bleibt deshalb **In Prüfung**.
- Die Sichtprüfung des eingeklappten Leseberichts im laufenden Fenster steht aus.
- `IfcGridPlacement` und `IfcSectionedSpine` werden nur gemeldet, nicht dargestellt.
- Der Lesebericht wertet nur die Raumstruktur aus Aggregation und Enthaltensein aus. `IfcRelNests` zählt mit, `IfcRelReferencedInSpatialStructure` noch nicht.
- Für sehr große Dateien liest der Bericht die STEP-Einträge ein zweites Mal. Die Ladezeit des Büroparks aus QA-01 ist danach noch nicht gemessen.
