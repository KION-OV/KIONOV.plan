# LAND-02 und LAND-07 · Gelände am Wohnhaus am Hang

14. Dezember 2026 · [Roadmap](../../Roadmap.md) · [Messdaten und Höhenbezug H1](../LAND-01/Hanghaus.md) · [Berechnung](../../src/gelaende/erdarbeit/hanghaus/formen.rs) · [Testfälle](../../src/gelaende/erdarbeit/hanghaus/formen/tests.rs)

Die [Fortsetzung mit eigenen Grundstücken](Freies-Gelaende.md) erweitert den hier dokumentierten ersten Stand um freie Bruchkanten, mehrere Formen und Baugrund.

## Den Prüffall öffnen

1. Im Projektfenster **Wohnhaus am Hang** wählen. Im 3D-Fenster rechts unter **Grundstück** auf **Gelände in 3D bearbeiten** klicken. Einen laufenden Höhenvergleich vorher abschließen oder verwerfen.
2. **Hangvariante vorschlagen** lädt lokale Beispielwerte für alle vier Werkzeuge in die Vorschau. Die Vorlage ersetzt die Eingaben der Vorschau. **Zum Projektstand** holt den zuletzt übernommenen Stand zurück.
3. **Vorher** zeigt den bisherigen Geländeentwurf, **Endgelände** die geplante Oberfläche mit den Grundlinien der EG-Wände und **Aushub** die vorübergehende Baugrube. Die Maus dreht das Modell auf freier Fläche, das Rad zoomt. **Einpassen** setzt die Kamera zurück. **Dreiecksnetz** blendet die Kanten der Geländeflächen ein und aus.
4. Über **Änderungen prüfen** die geänderten Parameter und Mengen vergleichen. Mit **Korrigieren** weiterzeichnen. Über **Zurück zum Haus** und **Verwerfen** den Entwurf verlassen oder mit **Gelände übernehmen** gemeinsam freigeben. Strg+Z nimmt die Übernahme in einem Schritt zurück.
5. Mit **Speichern** im Projekt als `.kplan` sichern. Nach dem Wiederöffnen im 3D-Editor **Baugrube** auswählen, um den gespeicherten Aushub wieder einzublenden. Ein erneuter Wechsel der EG-Höhe erfordert das bewusste Entfernen der Formen im Editor.

## Manuelles Modellieren

| Werkzeug | Direkt im Modell | Eingaben und Grenzen |
|---|---|---|
| Höhenpunkt | Weißen Punkt auswählen und senkrecht ziehen | 48 innere Punkte im Raster aus 80 Punkten. Versatz bis ±5 m in Millimetern gespeichert. Alle Randpunkte bleiben fest. |
| Böschung | A und B auf innere Rasterpunkte ziehen | A liegt nordwestlich von B. Eine rechteckige Fläche mit Neigung entlang X oder Y. Lokale Höhenkorrekturen wirken danach. |
| Stützmauer | Beide Enden der Achse ziehen | Eine gerade Mauer mit Länge, Höhe und Dicke. Ihr Fuß folgt den Dreiecksflächen der Planung entlang der Achse. |
| Baugrube | Mitte M verschieben oder die Ecke ziehen | Eine achsparallele Rechtecksohle, Tiefe ab EG und ein gemeinsamer horizontaler Auslauf je Meter Höhe. Die Flanken enden am geplanten Gelände. |

Die Vergleichsgeometrie verwendet das lokale Bezugssystem H1. Der Editor verändert weder die 25 synthetischen Messpunkte noch die vier getrennten Kontrollpunkte. Eine ungültige Grube sperrt die Freigabe und lässt die letzte gültige Geometrie sichtbar. Beim Übernehmen werden Eingaben, Projektkennung, Änderungsstand und Messbasis erneut geprüft.

## Gegenrechnung bei EG 640,00 m

Die Vorlage hebt Z68 um 25 cm an. Die Böschung reicht von Z41 bis Z63 mit −22 % in Richtung Süden. Die Mauer ist 7,00 m lang, 1,10 m hoch und 0,28 m dick. Die Sohle der Grube liegt 3,40 m unter dem EG und misst 13 × 9 m. Mittelpunkt X 6 m, Y 4 m. Die Flanken laufen 0,65 m je Höhenmeter aus.

| Stand | Abtrag in m³ | Auftrag in m³ | Überschuss in m³ | Separater Aushub in m³ |
|---|---:|---:|---:|---:|
| Ausgangsentwurf | 158,86 | 45,13 | 113,72 | – |
| Hangvariante | 153,84 | 51,83 | 102,01 | 510,36 |

Der Saldo wird vor dem Runden berechnet. Die Bilanz für das Endgelände vergleicht Bestand und Entwurf auf 900 m². Die separate Grubenmenge ergibt sich aus dem Schnitt der geplanten Oberfläche mit der Sohle und vier Flanken. Aus der Aushubmenge allein lässt sich die Abfuhrmenge nicht ableiten. Eine Bilanz für den tatsächlichen Bauablauf braucht unter anderem Informationen über Wiederverwendung und Hinterfüllung.

- **Analytischer Fall** · Auf ebenem Boden hat eine 8 × 6 m große Sohle bei 2 m Tiefe und 0,50 m Ausladung je Höhenmeter oben eine Fläche von 80 m². Das Integral von (8 + z)(6 + z) zwischen 0 und 2 ergibt 126⅔ m³. Der [Rust-Test](../../src/gelaende/erdarbeit/hanghaus/formen/tests.rs) prüft Volumen und beide Flächen mit einer Toleranz von 0,000001 in den jeweiligen Einheiten.
- **Hanghaus** · Im Verzeichnis Plan-Rust mit `node Test/LAND-02/Pruefen.cjs` die [separate Rasterintegration](Pruefen.cjs) ausführen. Die Gegenrechnung mit höchstens 1 cm Zellweite liefert 153,83286 m³ Abtrag, 51,82757 m³ Auftrag und 510,35690 m³ Aushub. Alle Differenzen zur Dreiecksberechnung bleiben unter 0,01 m³. Millimeterrundung an den Rändern und Rasterung beeinflussen den Vergleich. Die Rechenprobe sagt nichts über die Genauigkeit einer Vermessung vor Ort aus.

## Prüfung und Grenzen

- Der vollständige Windows-Lauf mit `cargo test --workspace --locked --offline -- --test-threads=3` bestand alle 871 Tests. Davon entfallen 757 auf die Anwendung, 46 auf das Aufmaß, 50 auf die Geometrie und 18 auf den Bildkern. Nach der abschließenden Anpassung der Dreiecksdarstellung bestanden erneut alle 37 ausgewählten Gelände- und Einstiegstests mit `cargo test --locked --offline -p kionov-plan -- hanghaus gelaende:: einstieg:: --test-threads=3`.
- Zehn automatisierte Hanghaus-Tests im Windows-Debug-Build bestanden. Im [Zeigertest](../../src/gelaende/erdarbeit/hanghaus/formen/ansicht.rs) wird jedes Werkzeug über Mausereignisse bewegt. Der erste Lauf zeigte einen uneindeutigen Mauergriff. Der korrigierte Griff sitzt auf der Achse am Fuß der Mauer.
- Die Tests der [Projektliste](../../src/einstieg.rs) decken 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 ab. Sie prüfen Vorschlag, Korrektur, Freigabe und Rücknahme. Die Modelltests sichern die Variante in einer temporären Projektdatei, laden sie wieder und vergleichen den Stand. Sie prüfen auch Wiederholen, veraltete Vorschläge, fehlerhafte gespeicherte Höhenwerte und Eingriffe am Rand.
- Windows am tatsächlichen Einstieg über **Projekt starten → Wohnhaus am Hang → Gelände in 3D bearbeiten** geprüft. Die gemeinsame Vorschau, die Griffe der Mauer, die Liste der Änderungen und der Wechsel zurück zum Projektstand waren am Bildschirm sichtbar. Bei der ersten Sichtprüfung ragten Linien an schmalen Dreiecken über den Rand. Der korrigierte Build zeigt die Flächen ohne diese Konturen. Die Baugrube mit 117,00 m² Sohle und 223,06 m² Eingriff blieb als unbestätigte Vorschau geöffnet.
- Die Windows-Prüfung umfasst den Entwicklungsbuild. Der direkte CMD-Aufruf, der Windows-Dateidialog, der optimierte Build sowie Linux und Grat wurden für diesen Stand nicht separat geprüft.
- Die ursprüngliche Gegenrechnung für 81 Höhenlagen und der Offline-Test der Roadmap in Edge bei fünf Fensterbreiten sind bestanden.

Die Vorschau im eigenen Editor sortiert die Flächen nach Tiefe. Bei flachen Blickwinkeln und starken Geländeänderungen sind Überdeckungsfehler möglich. Die Vorschau verwendet ein vereinfachtes Geländemodell des synthetischen Beispiels. Freie Bruchkanten, beliebige Fremdgrundstücke und mehrere Objekte je Formtyp sind offen. Die Mauer liefert einen geometrischen Körper ohne Fundament, Bodensprung und Hinterfüllung. Die Baugrube bildet einen eigenen Modellzustand ab. Es fehlen insbesondere Baugrund, Grundwasser, Entwässerung, Standsicherheit, Arbeitsräume und fachlich geprüfte Anschlüsse. Die Vorlage ist lokal und regelbasiert. Es wurden keine Projektdaten an einen KI-Dienst übertragen.
