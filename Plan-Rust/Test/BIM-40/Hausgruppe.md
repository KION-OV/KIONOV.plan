# BIM-40 · Mehrere Häuser, Haustrennwand und Gebäudefuge

Stand 29. Dezember 2026

## Plan

### Umfang

- Mehrere Häuser in einem Projekt, jedes mit eigener Lage, Drehung, Höhe und eigenen Geschossen.
- Reihe oder Doppelhaus aus gleichen oder gespiegelten Häusern.
- Haustrennwand zweischalig mit Gebäudefuge oder einschalig als gemeinsame Wand.
- Mengen, Raumliste, Schichten und IFC je Haus und für alle Häuser.
- Beheizte Nachbarhäuser in der Raumhülle.

### Weg mit dem kleinsten Eingriff

Zeichnung und Projektbuch stehen im ganzen Programm für genau ein Haus. Geschosse, Rücknahme, Mengen, IFC und alle Fachmodule lesen sie direkt. Diese Annahme bleibt bestehen. Das bearbeitete Haus liegt in der Zeichnung, die übrigen ruhen mit ihrem vollständigen Inhalt in der Hausgruppe. So arbeitet das Programm schon bei den Geschossen. Auswertungen für mehrere Häuser rechnen jedes Haus mit den vorhandenen Regeln und stellen die Ergebnisse zusammen.

### Datenmodell

| Angabe | Inhalt |
|---|---|
| Haus | Dauerhafte Kennung, Name, Lage, Drehung, Höhe, beheizt, Vorbild, Inhalt |
| Bezugshaus | Das erste Haus. Sein Nullpunkt ist der Projektnullpunkt. Es lässt sich weder verschieben noch entfernen. |
| Gebäudefuge | Dauerhafte Kennung, zwei Häuser, zweischalig oder einschalig, gewollte Breite, Füllung |

Länge, Höhe, Fläche und Volumen der Fuge werden nicht gespeichert. Das Programm misst sie aus den Außenwänden, Platten, Dächern und Gründungen beider Häuser. Fugenbreite, Füllung und Schalendicke sind Eingaben ohne Vorbelegung.

Projekte mit einem Haus haben keine Gruppe. Ihre Datei enthält keinen neuen Eintrag. Projekte mit mehreren Häusern lassen sich in früheren Programmfassungen nicht öffnen.

### Abnahme

1. Reihe aus drei Häusern nach der [Handrechnung](Handrechnung.md), die vor dem ersten Programmlauf feststand.
2. Ein Haus ändern, speichern, erneut öffnen und zurücknehmen.
3. Einschalige Haustrennwand zählt einmal.
4. Handbedienung und Fachauftrag liefern dasselbe Ergebnis.
5. Projekt mit einem Haus bleibt in Datei, Listen und IFC gleich.

## Umsetzung

- [Datenmodell und Wechsel des Hauses](../../src/hausgruppe.rs), [Kopie und Spiegelung](../../src/hausgruppe/kopie.rs), [Messung der Fuge](../../src/hausgruppe/fuge.rs)
- [Fachoperation](../../src/hausgruppe/vorgang.rs) für Bedienung und KI-Agent, ein Schritt je Änderung, dazu der [Fachauftrag](../../src/hausgruppe/fachauftrag.rs)
- [Arbeitsbereich „Häuser und Gebäudefugen“](../../src/hausgruppe/fenster.rs) mit Lageplan, Vorschau und offenen Punkten, erreichbar im Projektbrowser und über die Suche
- [Grundriss, Schnitt und 3D](../../src/hausgruppe/ansicht.rs) mit Nachbarhäusern und Fuge
- [Mengen je Haus und zusammen](../../src/hausgruppe/mengen.rs) und [IFC](../../src/ifc/hausgruppe.rs)

Der Wechsel des Hauses ist keine Änderung am Projekt und steht nicht im Verlauf. Eine Rücknahme öffnet zuerst das Haus, in dem der Schritt entstand.

### Mengen

Die Ausgabe hat eine Auswahl „Alle Häuser“ oder ein einzelnes Haus. In der gemeinsamen Liste nennt die erste Spalte das Haus. Die Liste „Haustrennwände“ führt jede Schalenwand und jede Fuge mit Kennung, Baustoff, Länge, Höhe, m² und m³. Damit lassen sich später Preise zuordnen. Eine zweischalige Trennwand zählt je Haus mit der eigenen Schale, eine einschalige beim ersten Haus der Fuge.

Das Ausgabepaket enthält zusätzlich die Listen und eine IFC-Datei je Haus.

### IFC

Ein Projekt und ein Grundstück, je Haus ein `IfcBuilding` mit eigenen Geschossen. Das Bezugshaus behält die Kennungen aus früheren Exporten. Jede Fuge steht als `IfcBuildingElementProxy` mit Breite, Füllung, Fläche und Volumen am Grundstück.

### Raumhülle und Heizlast

Der Teil einer Außenwand vor dem beheizten Bereich eines Nachbarhauses hat die Randbedingung „Nachbarhaus“. Der Rest derselben Wand bleibt an Außenluft. Die Temperatur im Nachbarhaus gibt das Programm nicht vor. Die Heizlast nennt sie als fehlende Angabe, bis sie eingetragen ist. Ein unbeheiztes Haus zählt wie Außenluft.

## Handrechnung

Alle Eingaben und Rechenwege stehen in der [Handrechnung](Handrechnung.md).

| Größe | Haus 1 | Haus 2 | Haus 3 | Alle |
|---|---:|---:|---:|---:|
| Wände m³ | 41,39055 | 35,4363 | 41,39055 | 118,2174 |
| Platten m² | 167,68875 | 169,5075 | 167,68875 | 504,885 |
| Platten m³ | 35,7736 | 36,1616 | 35,7736 | 107,7088 |
| Räume m² | 102,544 | 104,864 | 102,544 | 309,952 |

Die Tabelle zeigt Sollwerte. Die Tests dazu waren im ersten gemeinsamen Testlauf fehlerfrei.

## Prüfstand

Die [Tests](../../src/hausgruppe/tests.rs) vergleichen Mengen, Fuge, Raumhülle, Schnitt, 3D und IFC mit der Handrechnung. Dazu kommen Rücknahme, Speichern, Fachauftrag, Ablehnungen und das Projekt mit einem Haus.

Der erste gemeinsame Testlauf vom 28. Dezember 2026 ergab in den Tests der Hausgruppe zwei Fehler:

- Der Hinweis auf die frei stehende Wandfläche von Haus 2 lautete an beiden Fugen gleich und erschien deshalb nur einmal. Die Hinweise zur Fuge nennen jetzt beide Häuser.
- Der Vergleich von Handbedienung und Fachauftrag begann mit zwei getrennt angelegten Projekten. Diese haben verschiedene Bauteilkennungen, sonst waren beide Stände gleich. Der Test beginnt jetzt mit demselben Projekt.

Beide Korrekturen und die neuen Tests zur Kopie, zum Gelände und zu den Außenleitungen sind noch nicht übersetzt und nicht gelaufen. Die Sollwerte der Handrechnung sind unverändert.

## Prüfbilder

Vorbereitet in der [Fensterprobe](../../src/fensterprobe/hausgruppebild.rs), noch nicht aufgenommen: `Haeuser-Formular`, `Haeuser-Lageplan`, `Haeuser-Grundriss`, `Haeuser-3D`, `Haeuser-Schnitt`, `Haeuser-Raumliste` und `Haeuser-IFC`.

## Offen

- Kosten, Statik, Analyse und Heizlast rechnen das Haus in der Zeichnung. Eine Summe über alle Häuser gibt es dort noch nicht.
- Der Sonnenstand berücksichtigt den Schatten der Nachbarhäuser nicht.
- Gelände, Grundstück, Vermessung und Leitungen im Außenbereich gehören zum Bezugshaus. Beim Wechsel zu einem anderen Haus sind sie nicht zu sehen. Solche Angaben im Bezugshaus eintragen, das Programm verhindert die Eingabe in einem anderen Haus noch nicht.
- Hallen, Tiefgaragen mit Stützen, Wintergärten, Vordächer auf Stützen und Schornsteine lassen sich nicht spiegeln. Das Programm lehnt die gespiegelte Kopie ab und nennt den Grund.
- Gedruckte Planblätter zeigen nur das Haus in der Zeichnung.
- Kopierte und gespiegelte Häuser übernehmen nicht alle Fachangaben. Die Vorschau nennt, was fehlt.
- Nachbarhäuser erscheinen in Grundriss, Schnitt und 3D mit Wänden, Öffnungen, Platten und Baukörpern, ohne Ausbau und Technik.
- Schall- und Brandschutz der Haustrennwand werden nicht nachgewiesen.
