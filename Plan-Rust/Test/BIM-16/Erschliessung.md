# BIM-16 · Rampen, Schächte und Aufzüge

Stand 28. Dezember 2026. Die Treppen stehen im eigenen [Bericht](Treppe.md).

## Umfang

- **Rampe.** Eine achsparallele Lauflinie mit Breite, Dicke, größter Lauflänge und Podestlänge. Jeder Richtungswechsel ist ein Podest, dazwischen teilt das Programm lange Abschnitte in gleiche Läufe. Die Steigung folgt aus Höhe und geneigter Länge. Die Rampe führt ins Geschoss darüber oder überwindet eine eingegebene Höhe im selben Geschoss.
- **Schacht.** Eine lichte Kontur von Geschoss bis Geschoss mit Wanddicke, für Installationen oder einen Aufzug. Der Aufzug hat Kabine, Türseite, lichte Türbreite, Türhöhe, Haltestellen, Schachtgrube, Schachtkopf und eine freie Fläche vor jeder Tür.
- **Durchbrüche.** Beide führen ihre Deckenöffnung selbst. Die Rampe öffnet die Decke dort, wo die Kopfhöhe sonst unter 2,10 m fällt.
- **Befunde und Übersicht.** Nach jeder Änderung an Decke, Geschosshöhe oder Wand prüft PLAN erneut. Die Übersicht nennt jede Ebene mit ihren Verbindungen und zeigt Lücken.

Grenzwerte sind Eingaben mit Quelle und Stand. Für die größte Steigung lässt sich der Wert aus der [Barrierefreiheit](../BAA-03/Stufenloser-Weg.md) übernehmen. Startwerte im Formular sind Vorschläge und so beschriftet. Zulässigkeit und Nachweise prüft das Programm nicht.

## Umsetzung

Der Code liegt in [`src/erschliessung.rs`](../../src/erschliessung.rs) mit [Rampe](../../src/erschliessung/rampe.rs), [Schacht](../../src/erschliessung/schacht.rs), [Schachtgrube](../../src/erschliessung/grube.rs), [Schachtwand an der Tür](../../src/erschliessung/tuerwand.rs), [Fachoperation](../../src/erschliessung/auftrag.rs), [Befunden](../../src/erschliessung/befund.rs), [Darstellung und Mengen](../../src/erschliessung/ansicht.rs), [Arbeitsbereich](../../src/erschliessung/fenster.rs), [Fachauftrag](../../src/erschliessung/fachauftrag.rs) und [IFC-Ausgabe](../../src/ifc/erschliessung.rs).

- **Einstieg.** Befehl „Erschließung“ in der Suche, Zeile „Erschließung …“ im Projektbrowser und Rechtsklick im Grundriss, dort auch direkt am Bauteil.
- **Deckenöffnung.** Schacht und Rampe legen einen Bereich der [Teilgeschosse](../../src/teilgeschoss.rs) an, wie ein Luftraum. Geschossplatten, mehrschichtige Decken, 3D, Schnitt, Mengen, Raumflächen und Balkenlage folgen dadurch ohne eigene Wege. Von Hand lässt sich ein solcher Bereich nicht ändern, die Meldung verweist auf das Bauteil.
- **Schachtgrube.** Sie schneidet Platte und Bodenaufbau des untersten Halts an der lichten Kontur aus, in 3D, Schnitt, Mengen, Balkenlage und IFC. Darunter stehen Grubenwände bis zur Plattenunterseite und die Sohle über deren Außenkante. Endet die Grube in der Platte, bleibt der Rest der Platte als Sohle stehen. Die Dicken sind Eingaben. Ohne Angabe folgen die Grubenwände der Wanddicke des Schachts, was sonst fehlt, bleibt offen und steht als offener Punkt da. Gespeichert sind nur die Angaben, der Ausschnitt entsteht am aktuellen Modell.
- **Freie Fläche vor der Tür.** Liegt eine gezeichnete Wand parallel an der Türseite an, höchstens 5 cm neben der Außenkante, gilt sie als Schachtwand. Hat sie dort eine Türöffnung in lichter Breite und Höhe der Aufzugtür, beginnt die freie Fläche hinter ihr. Ohne passende Öffnung bleibt sie ein Hindernis.
- **Nachführen.** Öffnung und Steigung sind beim Bauteil gespeichert. Weicht das Modell davon ab, steht der Unterschied als offener Punkt da. „Nachführen“ leitet beides neu ab. Überschneidungen mit Wand, Treppe, Schacht oder Plattenrand löst nur eine geänderte Lage.
- **Neue Geschossordnung.** Eingefügte und verschobene Geschosse nehmen Rampen, Schächte und Halte mit. Endet ein Bauteil im gelöschten Geschoss, lehnt das Programm die Änderung mit Grund ab.
- **Barrierefreiheit.** Rampen zwischen zwei Geschossen und Aufzüge zählen automatisch als stufenlose Verbindung, mit Breite, Lauflänge, Halten und Höhe aus dem Bauteil. Eingetippte Anlagen bleiben gültig. Beschreibt eine davon dasselbe Bauteil (gleiche Art, gleiche Geschosse, jeder Anschluss höchstens 1,50 m entfernt), zählt nur sie.
- **Wegsuche.** Rampen und Schächte stehen als Hindernis im Weg. Fluchtwege führen nicht über Rampen.
- **IFC.** `IfcRamp` mit `IfcRampFlight`, Podesten als `IfcSlab` und `IfcRailing`, Schachtwände als `IfcWall`, der Aufzug als `IfcTransportElement` und die Deckenöffnungen als `IfcOpeningElement`. Die Grubenwände sind eine `IfcWall`, die Grubensohle ist ein `IfcSlab` der Art `BASESLAB`. Was dabei vereinfacht ist, steht in [Schemata.md](../IFC-09/Schemata.md).
- **KI-Agent.** Der Fachauftrag nutzt dieselbe Fachoperation wie Formular und Kontextmenü. Fehlende Maße benennt er und erfindet keine. Quellen verlassen den Rechner nicht.
- **Dateien.** Projekte ohne Rampen und Schächte bleiben unverändert.

## Handrechnung

Frei erfundenes Prüfhaus mit 22 × 12 m Achsmaß, Keller, Erd-, Ober- und Dachgeschoss, Geschosshöhe 3,00 m und lichter Höhe 2,70 m. Treppen führen vom Erd- bis ins Dachgeschoss, in den Keller nicht.

**Rampe** in U-Form, zwei Abschnitte mit 18 m und einer mit 3 m Achslänge, Breite 1,50 m, größte Lauflänge 6,00 m, Podeste 1,50 m, Dicke 0,20 m.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Läufe im langen Abschnitt | (18,00 − 0,75 − 2 · 1,50) / 3 | 4,75 m |
| Lauflänge | 6 · 4,75 + 1,50 | 30,00 m |
| Steigung | 3,00 / 30,00 | 10,00 % |
| Podeste | 4 Zwischenpodeste, 2 Ecken | 6 mit 9,00 m |
| Belag | 45,00 · √1,01 + 13,50 | 58,72 m² |
| Volumen | 58,50 · 0,20 − 0,30 am keilförmigen Antritt | 11,40 m³ |
| Handlauf | 60,00 · √1,01 + 12,00 + 6,00 | 78,30 m |
| Öffnung ab 0,60 m Höhe | 11,25 · 1,50 + 2,25 + 18,75 · 1,50 | 47,25 m² |

**Aufzug** mit 1,60 × 1,80 m lichtem Schacht und 0,20 m Wand, vier Halte, Grube 1,20 m, Kopf 2,70 m. Wandfläche 1,52 m², Höhe 4 · 2,70 m, abzüglich vier Türen mit 0,90 × 2,10 m: 14,90 m³. Öffnung je Decke 2,88 m².

**Schachtgrube.** Der Kellerboden liegt bei −3,00 m, Platte 0,20 m und Aufbau 0,10 m reichen bis −3,30 m, die Grube bis −4,20 m.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Ausschnitt der Platte | 1,60 · 1,80 | 2,88 m² |
| Grubenwände, 0,20 m | (2,00 · 2,20 − 2,88) · 0,90 | 1,368 m³ |
| Sohle, 0,25 m | 2,00 · 2,20 · 0,25 | 1,10 m³ |
| Unterkante der Sohle | −4,20 − 0,25 | −4,45 m |
| Grubenwände, 0,30 m | (2,20 · 2,40 − 2,88) · 0,90 | 2,16 m³ |
| Grube 0,20 m, Rest der Platte | 2,88 · 0,10 | 0,288 m³ |

**Installationsschacht** 0,80 × 0,60 m mit 0,10 m Wand: 0,32 · 10,80 = 3,46 m³, Öffnung 0,48 m².

**Geänderte Decke.** Sinkt die lichte Höhe im Keller auf 2,40 m, steigt die Rampe nur noch 9,00 %. Die Decke muss schon ab 0,30 m Höhe offen sein, also nach 3,33 m Lauflänge: 53,50 m² statt 47,25 m². Bis dahin beträgt die Kopfhöhe am alten Rand 1,86 m.

## Abnahme

1. **Vom Keller zum Dach.** Ohne Rampe nennt die Übersicht den Keller als Lücke. Mit der Rampe sind alle Ebenen erreichbar, mit dem Aufzug alle stufenlos.
2. **Erneute Prüfung nach Deckenänderung.** Die drei offenen Punkte Steigung, Öffnung und Kopfhöhe erscheinen sofort. Nach dem Nachführen bleibt keiner offen. Strg+Z nimmt beide Schritte einzeln zurück.

Die Tests liegen in [`src/erschliessung/tests.rs`](../../src/erschliessung/tests.rs), dazu [Bedienung](../../src/erschliessung/tests/bedienung.rs) mit echten Eingabeereignissen in vier Fenstergrößen und [Fachauftrag](../../src/erschliessung/tests/agent.rs) ohne Sprachmodell.

## Prüfstand

Nachtrag vom 28. Dezember 2026: Schachtgrube und Schachtwand an der Aufzugtür sind umgesetzt. Sechs neue Tests stehen in [`src/erschliessung/tests/grube.rs`](../../src/erschliessung/tests/grube.rs), die Sollwerte des Aufzugs sind neu gerechnet, weil die Grubenwände eigene Bauteile sind. Programm und Tests übersetzen. Der Testlauf und die Prüfbilder dieses Nachtrags stehen aus.

Der folgende Lauf betrifft den Stand davor.

Release-Lauf dieses Zweigs am 27. Dezember 2026: 2.404 Tests bestanden, keiner gescheitert, 71 übersprungen. 27 Tests gehören zu diesem Teil des Pakets. Es lief kein Sprachmodell.

Belegt sind damit:

- Alle Werte der Handrechnung, dazu Mengentabelle und Anzahl der IFC-Bauteile.
- Keller bis Dachgeschoss mit Treppe, Rampe und Aufzug, die Lücke ohne Rampe und die stufenlose Verbindung.
- Geänderte Decke mit Meldung, drei offenen Punkten, Nachführen und Rücknahme, auch bei mehrschichtigen Decken.
- Speichern und Öffnen, unveränderte Dateien ohne Rampen und Schächte, 15 abgelehnte Eingaben und eine Datei ohne die zugehörige Deckenöffnung.
- Bedienung mit Maus und Tastatur in vier Fenstergrößen. Formular und Agent liefern dieselben Angaben.
- Ein Aufzug, der auch in der Barrierefreiheit eingetippt ist, zählt dort einmal.

Der erste Lauf fand einen Fehler: Nach einer Deckenänderung standen die offenen Punkte im Bereich, die Meldung im Fenster blieb aus. Sie erscheint jetzt.

Die Fensterprobe erzeugt sieben Bilder bei 1440 × 900: Übersicht, Rampe, Aufzug, offene Punkte, Grundriss, Schnitt und 3D. Alle sieben sind angesehen. Dabei fielen eine schräge Lauflinie am Eckpodest und zu lange Rampenkanten im oberen Geschoss auf. Beides ist behoben und durch einen Test gesichert. Die Bilder bleiben auf dem Rechner. Im Schnitt können Schachtwände den Raumstempel überdecken, wenn beide an derselben Stelle liegen.

## Offen

- **Schacht.** Nur eine Türseite, kein Durchlader. Die Grube hat senkrechte Wände ohne Pumpensumpf, ihre Abdichtung fehlt. Fundamente unter dem Schacht schneidet sie nicht aus. Die Öffnung einer mehrschichtigen Decke über der Grube ist von Hand anzulegen, bis dahin steht sie als offener Punkt da. In der Raumfläche zählen die Schachtwände auf allen Ebenen und die Schachtfläche auf der untersten Ebene noch mit.
- **Rampe.** Verbindet benachbarte Geschosse. Umschließt die nötige Öffnung eine Insel, lehnt das Programm die Rampe ab. Gebogene Rampen fehlen.
- **Rampe im selben Geschoss.** Sie zählt nicht als stufenlose Verbindung, die Wegsuche wertet ihre Höhe nicht aus.
- **Übersicht.** Sie kennt Treppen aus dem Treppenwerkzeug, Rampen und Aufzüge. Treppen eines Baukörperentwurfs fehlen darin.
- **IFC.** Aufzugtüren, Öffnungen in mehrschichtigen Decken und der Abzug in `IfcSpace` fehlen. Der Abgleich mit einem fremden IFC-Programm steht aus.
- **Schnitt.** Liegt eine Schachtwand über einem Raumschild, verdeckt sie einen Teil der Fläche.
- **DXF.** Rampen und Schächte fehlen in der Ausgabe.
- **Treppe.** Läufe hinter der Schnittebene fehlen weiter. Der Schnitt zeichnet nur Geschnittenes. Eine Ansicht braucht zuerst die Verdeckung durch Wände und Decken dazwischen.
- **Abnahme.** Fachliche Prüfung und Praxistest mit einem echten Projekt stehen aus.
