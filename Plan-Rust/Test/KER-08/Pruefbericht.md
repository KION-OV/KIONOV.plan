# KER-08 · Vom lokalen Wohnhaus zum Vermessungsbezug

**Windows · Entwicklungsstand 0.9.7 „Vermessung-1“ · synthetische Punktpaare**

Den Fall über [Grundstück → Vermessung](Vermessung.md) öffnen. Eine Topografie für ein reales Grundstück wird nicht vorausgesetzt. [Rust-Kern](../../src/vermessung.rs) und [unabhängiger Prüfer](Pruefen.cjs) rechnen die Lage mit getrennt implementierten Verfahren nach.

## Ergebnisse

| Prüffall | Messwert |
|---|---:|
| Unabhängige Vorwärts- und Rückprüfungen | 425 |
| Vorwärtsabweichung zur separaten Matrixrechnung | 0 m im gewählten Satz |
| Größte Rückabweichung der geprüften Koordinaten | 3,75 × 10⁻⁹ m |
| Maximale Abweichung der drei Passpunkte aus der IFC4-Datei | 9,39 × 10⁻¹⁰ m |
| Unabhängiger Kontrollpunkt K1 | 5 mm Lage, −2 mm Höhe |
| Geografischer Norden ab Projektnord im Uhrzeigersinn | 34,669898° |
| Bauteile des KPLAN-Projekts | 116 |

Die Zahlen im Nanometerbereich beschreiben ausschließlich numerische Rundung der synthetischen Koordinaten. Sie geben keine reale Messgenauigkeit an. Die Testreihe (`0.9.7/Koordinaten.json`, lokal) deckt 25 Drehwinkel und je 17 Punkte ab. Ein Teil der Fälle verwendet einen horizontalen Faktor von 0,9996. Auch bei einem Ostwert über 38 Millionen Metern bleiben die lokalen Bauteilkoordinaten klein. Die bereits vorhandene [optische Prüfung des Kamerarahmens](../../src/raum/fenster/tests.rs) ist unabhängig von der Landeskoordinatenumrechnung.

Der Dateivergleich (`0.9.7/Gegenprobe.json`, lokal) liest die SQLite-Datenbank (`0.9.7/Vermessung.kplan`, lokal), Projektwerte (`0.9.7/Vermessung.json`, lokal), Restabweichungen (`0.9.7/Abweichungen.csv`, lokal), Wohnhaus mit Bezug (`0.9.7/Wohnhaus.ifc`, lokal) und Wohnhaus im lokalen System (`0.9.7/Wohnhaus-lokal.ifc`, lokal). Kartesische Punkte, Wände, Öffnungsobjekte und Geschossangaben sind gleich geblieben, soweit die Datensätze nach Normalisierung der internen STEP-Zeilennummern verglichen wurden. Eine Zertifizierung oder Prüfung in fremder Fachsoftware wurde damit nicht durchgeführt.

[Weitere Tests](../../src/vermessung/tests.rs) decken die vier Achsenrichtungen, fehlende Nordangabe, veränderte Passpunkte, unabhängig veränderte Kontrollpunkte, doppelte Bezeichnungen und Koordinaten, zu kurze Messbasis, unplausible Werte, gleichzeitige Vorschläge und Rücknahme ab. Der Arbeitsablauf wird über [echte Zeigerereignisse im UI](../../src/ausgabetest.rs) von der Navigation bis zur Rücknahme geprüft.

Im Entwicklungsordner den Windows-Build mit `--bezug-test` starten. Danach den tatsächlich neu entstandenen Unterordner an `node --no-warnings Test/KER-08/Pruefen.cjs 0.9.7` übergeben.
