# BIM-32 · Balkone, Loggien und Terrassen

Stand 28. Dezember 2026.

## Umfang

- **Platte.** Eine Betonplatte mit freiem Umriss, Oberkante zum Fußboden und Dicke. Das Gefälle fällt zu einer gewählten Kante, die Unterseite bleibt waagrecht.
- **Abdichtung und Belag.** Je eine Lage mit Baustoff und Dicke, oder ausdrücklich nicht vorgesehen.
- **Geländer.** Mit Höhe über dem Belag, an allen Kanten ohne Wand. Einzelne Kanten lassen sich offen halten, etwa vor einer Treppe.
- **Anschluss.** Liegt eine Kante an der Außenseite einer Wand, ist sie angeschlossen. Kragt die Platte von der Decke aus, führt dort Beton durch Putz und Dämmung bis an den Kern der Wand, auf Wunsch mit thermischer Trennung.
- **Entwässerung.** Rinne, Ablauf oder frei über die Kante, dazu das Ziel. Das ist eine Angabe ohne Rechnung.
- **Lasten.** Nutzlast, Ausbaulast und Holmlast mit Quelle und Stand. Lage, Fläche, Betonvolumen und Lasten stehen in den Tragwerksangaben. Bemessen wird hier nichts.

Was nicht angegeben ist, bleibt offen und steht als offener Punkt da. Startwerte im Formular sind Vorschläge und so beschriftet. Normwerte enthält das Modul nicht.

## Umsetzung

Der Code liegt in [`src/balkon.rs`](../../src/balkon.rs) mit [Körpern](../../src/balkon/koerper.rs), [Anschluss](../../src/balkon/anschluss.rs), [Fachoperation](../../src/balkon/auftrag.rs), [offenen Punkten](../../src/balkon/befund.rs), [Darstellung](../../src/balkon/ansicht.rs), [Mengen und Lasten](../../src/balkon/mengen.rs), [Arbeitsbereich](../../src/balkon/fenster.rs), [Fachauftrag](../../src/balkon/fachauftrag.rs) und [IFC-Ausgabe](../../src/ifc/balkon.rs).

- **Einstieg.** Befehl „Balkone, Loggien und Terrassen“ in der Suche, Zeile im Projektbrowser und Rechtsklick im Grundriss, dort auch direkt am Bauteil.
- **Ein Körper für alles.** Grundriss, Schnitt, Ansicht, 3D, Mengen und IFC lesen dieselben Körper. Gespeichert sind nur die Angaben, der Anschluss entsteht am aktuellen Modell.
- **Deckenrand.** Wo ein auskragender Balkon anschließt, sind Randdämmung und Randputz der Geschossplatte auf der gemeinsamen Höhe offen. Beton und Dämmung zählen dadurch nicht doppelt.
- **Offene Punkte.** PLAN nennt fehlende Angaben, einen Umriss ohne Wand, Überschneidungen, Platte und Rohdecke auf verschiedener Höhe, einen Balkon ohne Tür, Gefälle zur Wand und eine Platte auf Stützen ohne Stütze.
- **Geschossordnung.** Balkone wandern mit ihrem Geschoss. Fällt das Geschoss weg, entfallen sie mit einem Hinweis.
- **IFC.** Platte und Anschluss sind ein `IfcSlab`, Abdichtung, Belag und thermische Trennung je ein `IfcCovering`, das Geländer ein `IfcRailing`. Lasten, Gefälle und Entwässerung stehen in den Eigenschaften. Einzelheiten nennt [Schemata.md](../IFC-09/Schemata.md).
- **KI-Agent.** Der Fachauftrag nutzt dieselbe Fachoperation wie Formular und Kontextmenü. Er legt einen oder mehrere Balkone in einem Schritt an, ändert einzelne Angaben und entfernt. Quellen verlassen den Rechner nicht.
- **Dateien.** Projekte ohne Balkone bleiben unverändert.

## Handrechnung

Frei erfundenes Prüfhaus mit 22 × 12 m Achsmaß, Geschosshöhe 3,00 m, Rohdecke 0,20 m und Fußboden 0,10 m. Die Südwand ist 0,30 m dick: Putz 15, Dämmung 100, Mauerwerk 170 und Putz 15 mm. Ihre Außenseite liegt bei y 12,15.

**Balkon** 4,00 × 1,80 m vor der Südwand, Oberkante −0,02 m, Platte 0,20 m, 2 % Gefälle von der Wand weg, Belag 40 mm, Abdichtung 5 mm, Geländer 1,00 m, thermische Trennung 80 mm.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Fläche | 4,00 · 1,80 | 7,20 m² |
| Größte Absenkung | 1,80 · 0,02 | 0,036 m |
| Oberkante der Platte an der Wand | −0,02 − 0,04 − 0,005 | −0,065 m |
| Oberkante der Platte außen | −0,065 − 0,036 | −0,101 m |
| Unterkante der Platte | −0,065 − 0,20 | −0,265 m |
| Beton der Platte | 7,20 · (0,20 − 0,018) | 1,3104 m³ |
| Belag | 7,20 · 0,04 | 0,288 m³ |
| Abdichtung | 7,20 · 0,005 | 0,036 m³ |
| Geländer | 4,00 + 2 · 1,80 | 7,60 m |
| Wandanschluss | eine Kante | 4,00 m |

**Anschluss.** Die Rohdecke liegt zwischen −0,10 und −0,30 m, die Balkonplatte an der Wand zwischen −0,065 und −0,265 m. Gemeinsam sind 0,165 m. Vor dem Mauerwerk liegen 115 mm.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Beton im Anschluss | 4,00 · (0,115 − 0,08) · 0,165 | 0,0231 m³ |
| Thermische Trennung | 4,00 · 0,08 · 0,165 | 0,0528 m³ |
| Weniger Randdämmung | 4,00 · 0,10 · 0,165 | 0,066 m³ |
| Weniger Randputz | 4,00 · 0,015 · 0,165 | 0,0099 m³ |

**Geländer im Gefälle.** Der Stab ist 4 cm dick und liegt mit seiner Achse 5 cm innerhalb der Kante, sein Rand beginnt 3 cm neben der Wand. Die höchste Stelle liegt bei −0,02 + 1,00 − 0,03 · 0,02 = 0,9794 m.

**Offene Kante.** Ohne Geländer an der Ostkante bleiben 4,00 + 1,80 = 5,80 m.

**Zu steiles Gefälle.** Bei 9 % fehlen 1,80 · 0,09 = 0,162 m, es blieben 0,038 m Beton. PLAN lehnt weniger als 0,05 m ab. Das fängt Tippfehler ab und ist keine Anforderung.

## Referenzmehrfamilienhaus

Das [Referenzmehrfamilienhaus](../BIM-30/Referenzmehrfamilienhaus.md) hat sechs Balkone und drei Terrassen aus diesem Modul statt neun freier Platten. Sein Prüfblatt ist dafür in B2 und B4 neu gerechnet, B5 bis B7 sind dazugekommen.

## Grenzen

- Der Anschluss an eine Holzbalkendecke ist offen und steht so in den offenen Punkten.
- Beim Kopieren eines Geschosses kommen seine Balkone nicht mit.
- Nach einer Änderung am Haus erscheint keine eigene Meldung. Die offenen Punkte stehen im Bereich „Balkone, Loggien und Terrassen“ und sind dort immer aktuell.
- Aufkantung an der Tür, Randprofil, Rinne und Ablauf sind keine Körper. Bemessung der Rinnen und Notüberlauf fehlen.
- Ein Fassadenaufbau vor der Wand wird am Anschluss nicht geöffnet.
- Balkone verschatten keine Fenster, zählen nicht zur Hülle und stehen nicht in der Wegsuche. Umbauphasen kennen sie noch nicht.
- Die Ansicht verdeckt vereinfacht: Teile eines Balkons sind Rechtecke.
- Der Probelauf im Tragwerk nennt Balkone als nicht enthalten. Lage und Lasten sind dort als Angaben sichtbar.

## Prüfstand

Die Tests liegen in [`src/balkon/tests.rs`](../../src/balkon/tests.rs), dazu [Bedienung](../../src/balkon/tests/bedienung.rs) mit echten Eingabeereignissen und [Fachauftrag](../../src/balkon/tests/agent.rs) ohne Sprachmodell. Die Sollwerte oben standen fest, bevor das Modul zum ersten Mal übersetzt wurde.

Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die fünf Bilder der [Fensterprobe](../../src/fensterprobe/balkonbild.rs) zeigen Übersicht, Formular, Grundriss, Schnitt und 3D. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.
