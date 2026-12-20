# BIM-11 · Luftraum und Split-Level

Stand 19. Dezember 2026 · Paket BIM-11 · Sitzung „Split-Level“ im parallelen Lauf auf `main`

## Was jetzt geht

Das Geschossmodell kennt drei neue Dinge. Alle liegen im Buchfeld `teilebenen` und werden über eine gemeinsame Fachoperation geändert.

| Begriff | Bedeutung |
|---|---|
| Teilgeschoss | Halbebene mit eigener Kontur. Ihr Fertigfußboden liegt um einen Höhenversatz über oder unter dem des Geschosses (5 cm bis 6 m). Der Boden ist eine mehrschichtige Decke (BIM-12). |
| Luftraum | Bereich mit Boden auf einem Geschoss, über dem bis zu einem gewählten Geschoss keine Decke liegt. |
| Rücksprung | Derselbe Ausschnitt am Gebäuderand, nach oben offen, etwa eine Terrasse vor einem zurückgesetzten Obergeschoss. |

**Anlegen.** Im Projektbrowser steht unter den Geschossen „Teilgeschoss, Luftraum …“. Das Fenster rechts enthält Höhenversatz, die Schnellwahl „½ Geschoss hoch“ und „½ tief“, einen Namen und drei Zeichenbefehle. Gezeichnet wird über zwei Ecken im Grundriss oder über die erste Ecke und getipptes `Breite;Tiefe` mit Enter. Rechtsklick in einen Raum bietet „Als Luftraum“ und „Als Teilgeschoss +1,40 m“ mit der Raumkontur, auch wenn dort schon eine Decke liegt. Esc und Rechtsklick beenden das Zeichnen.

**Ändern.** Das Fenster listet alle Halbebenen und Bereiche: Höhenversatz mit absoluter Höhe, „Auf Podest“, „Offen bis“ und Entfernen beziehungsweise Schließen. Rechtsklick in einen Luftraum oder eine Halbebene bietet das Schließen und Entfernen direkt an.

**Decken.** Ein Luftraum oder Rücksprung schneidet alle mehrschichtigen Decken der Geschosse darüber aus. Die Öffnung heißt wie der Bereich, etwa „Luftraum L-01“. Wo eine Halbebene liegt, endet die Decke des Geschosses („Teilgeschoss TG-01“). Die Öffnungen werden bei jedem Auftrag nachgeführt, auch wenn später eine neue Decke über einem Luftraum entsteht. Eigene Öffnungen des Nutzers und die Treppenöffnung von BIM-16 bleiben unberührt.

**Flächen.** Jeder Raum zählt in dem Geschoss oder Teilgeschoss, in dem sein Schwerpunkt liegt. Über einem Luftraum oder Rücksprung zählt die Raumfläche nicht. Das gilt für den Raumstempel im Grundriss, die Raumtabelle und die neue Tabelle „Ebenen und Lufträume“ im Mengenauszug (Ebene, Bereich, OKFF, Räume, Fläche, Luftraum, zählt, lichte Höhe). Die offene Galerie zählt also nur dort, wo ein Boden liegt.

**Anzeige.** Grundriss: Im offenen Geschoss steht der Luftraum mit durchgezogener Kante und dünnem Diagonalkreuz, im Geschoss mit dem Boden als gestrichelte Kante „Luftraum darüber“. Rücksprünge sind gestrichelt. Halbebenen haben eine Strich-Punkt-Linie mit Höhenkote. 3D, Gebäudeschnitt und Deckenmengen zeigen den Boden der Halbebene und die Ausschnitte, weil beides echte Decken und Deckenöffnungen sind.

**Wände.** Wände bleiben im Plan des Geschosses und laufen durch die Halbebene durch. Die lichte Höhe der Halbebene ergibt sich aus der Unterkante der Decke darüber.

## Split-Level mit Zwischenpodest

Eine Halbebene lässt sich auf das Zwischenpodest einer L- oder U-Treppe legen („Auf Podest“). Der Auftrag übernimmt die Podesthöhe und merkt die Bindung. Die Kontrolle im Fenster zeigt danach „TG-01 liegt auf dem Podest der Treppe ab EG (+1,400 m)“. Ändert sich die Treppe oder die Geschosshöhe, meldet sie die Abweichung in Metern.

Der Abnahmefall rechnet das im Musterhaus nach: U-Treppe vom EG ins OG, Halbebene als Winkel neben und hinter dem Podest. Schnitt 1 läuft quer durch Halbebene und Podest, Schnitt 2 längs durch ersten Lauf, Podest und Halbebene. In beiden Schnitten liegt die Oberkante des Bodens der Halbebene auf der Oberkante des Podests, und die Flächen schließen ohne Lücke aneinander an.

## Fachoperation

Alle Änderungen laufen über `teilgeschoss::Auftrag` (`src/teilgeschoss/auftrag.rs`): `teilgeschoss`, `versatz`, `name`, `podest`, `bereich`, `bis`, `kontur`, `entfernen`. Jeder Auftrag wird vollständig geprüft und landet mit Halbebene, Boden und allen Deckenausschnitten als ein Schritt im Verlauf. Abgelehnte Aufträge ändern nichts. Ein Agent sendet denselben Auftrag als JSON, zum Beispiel

```json
{"auftrag":"bereich","art":"luftraum","ebene":0,"bis":2,"kontur":[{"x":0.5,"y":0.5},{"x":4,"y":0.5},{"x":4,"y":2.5},{"x":0.5,"y":2.5}]}
```

Geprüft wird unter anderem: gültige Kontur, vorhandenes Geschoss, Höhenversatz im Bereich, mindestens 50 cm lichte Höhe über der Halbebene, keine Überdeckung zweier Halbebenen desselben Geschosses, keine Überdeckung zweier Bereiche (die Fläche würde doppelt abgezogen), ein Geschoss über dem Boden eines Luftraums.

## Datenmodell

`Book.teilebenen` (`teilgeschoss::Teilebenen`) enthält `teile` (TG-01 …) und `bereiche` (L-01, R-01 …). Das Feld wird nur geschrieben, wenn es etwas enthält. Alte Projekte öffnen unverändert, ihre Datei bekommt kein neues Feld. Die Projektprüfung beim Laden prüft das Feld mit, das Journal führt es als Abschnitt „Teilgeschosse und Lufträume“.

Zwei kleine Ergänzungen bei BIM-12 in `src/platte/decke/auftrag.rs`: der Auftrag `hoehe` (neue Unterkante einer Decke) und das Nachführen der Ausschnitte nach jedem Deckenauftrag.

## Schnittstelle zu BIM-16

BIM-11 liest von der Treppe nur `House::stair`, `Stair::stufen` und `Stair::rise`. Die Podesthöhe ist (Index des Podests + 1) × Steigung, wie im Treppenschnitt. `teilgeschoss::kontrolle(book)` ändert nichts und kann nach einem Treppenauftrag aufgerufen werden. `Stair` wird nicht angefasst.

## Prüfungen

Ausgeführt mit `test --locked --offline --release teilgeschoss` über den Wrapper: 6 bestanden, 0 fehlgeschlagen.

| Test | Ergebnis |
|---|---|
| **Abnahmefall** Zwischenpodest in zwei Schnitten: U-Treppe, Halbebene, Bindung an das Podest, Höhe und Anschluss in beiden Schnitten, Decke der Halbebene im Schnittbild, Kontrolle bei Abweichung, freie Höhe löst die Bindung, drei Schritte zurück und wieder vor | bestanden |
| Luftraum über zwei Geschosse: JSON-Auftrag, zwei Decken ausgeschnitten, Boden im EG bleibt, Abzug 7 m² je offenem Geschoss, Raumtabelle, Flächentabelle und Deckenmengen stimmen überein, „Offen bis“ schließt die obere Decke, neue Decke wird beim Anlegen ausgeschnitten, eigene Öffnung bleibt, Speichern und Wiederöffnen, Schließen, Strg+Z | bestanden |
| Rücksprung am Rand und Halbebene mit eigener Fläche: Deckenausschnitt über die Ecke, Raum zählt zur Halbebene, Summe unverändert, Wände unverändert, Entfernen nimmt den Boden mit | bestanden |
| Elf abgelehnte Aufträge ändern nichts, zwei Halbebenen dürfen sich nicht überdecken, Podest ohne Treppe, unbekanntes JSON-Feld | bestanden |
| Alter Bestand: leeres Feld steht nicht in der Datei, Wohnhaus H1 serialisiert nach dem Laden gleich, Raumflächen wie bisher, keine Tabelle, keine Decke geändert | bestanden |
| **Bedientest mit echten Eingaben** über `Plan::ui`: Projektbrowser öffnet das Fenster, „½ Geschoss hoch“, „Teilgeschoss zeichnen“, erste Ecke klicken, `2,5;2` tippen, Enter, Rechtsklick „Als Luftraum“, Strg+Z, Strg+Y, Rechtsklick „Luftraum L-01 schließen“, „Luftraum zeichnen“, Esc, zwei Ecken, „TG-01 entfernen“, Geschosswechsel, fünfmal Strg+Z bis zum Ausgangsstand | bestanden |

Nachbarbereiche mit BIM-11-Haken, ausgeführt mit `-- decke mengen journal rahmen stuetze treppe kontext interaktion raeume detail gebaeude teilgeschoss`: 201 bestanden, 0 fehlgeschlagen.

Kein Gesamtlauf und keine Probe am Fenster mit der Hand. Der Gesamtlauf liegt bei der Koordination.

## Zweiter Lauf · 19. Dezember 2026

**Geschossplatte.** Luftraum und Rücksprung öffnen jetzt auch die ältere Geschossplatte, nicht nur mehrschichtige Decken. Im 3D-Bild fehlen dort Rohdecke und Bodenaufbau, die Kante hat eine Laibung, ein Rücksprung über den Rand zieht den Plattenrand zurück. Im Gebäudeschnitt endet die Platte am Luftraum und beginnt dahinter wieder. Im Mengenauszug sind Plattenfläche und Plattenvolumen um den Luftraum kleiner (Plattenzeile und Summen). Die bisherige Warnung „keine mehrschichtige Decke“ entfällt. Gemeinsame Grundlage ist `teilgeschoss::platte` (Platte minus Bereiche über `i_overlay`), die Treppenöffnung bleibt unverändert.

**Bedienung.** Die Palette hat unter BAUTEILE den Eintrag **Luftraum**, Kurzbefehl **Q**. Q startet das Zeichnen und öffnet das Fenster mit den Höhen. Jedes weitere Q schaltet weiter: Luftraum, Rücksprung, Teilgeschoss. Die Befehlssuche (Strg+K) kennt „Luftraum oder Teilgeschoss zeichnen“. Im Auswahlwerkzeug wählt ein Klick auf die Kante eine Halbebene oder einen Bereich. Die gewählte Kontur ist kräftig gezeichnet und hat an jeder Ecke einen Griff. Ein gezogener Griff ändert die Kontur als ein Schritt, ein Rechteck bleibt dabei ein Rechteck, am Zeiger stehen die beiden Kantenlängen. Entf entfernt, Esc hebt die Auswahl auf. Liegt am Zeiger ein Bauteil, hat das Bauteil Vorrang. Ein Klick in die Fläche wählt wie bisher die Decke darunter.

**Wände.** Eine Halbebene oder ein Bereich, dessen Kontur genau eine Raumkontur ist (etwa nach „Als Luftraum“), folgt dem Raum, wenn eine Wand verschoben wird. Deckenöffnung und Boden der Halbebene gehen im selben Schritt mit. Frei gezeichnete Konturen bleiben stehen.

**Schnitt.** Jede geschnittene Halbebene trägt im Gebäudeschnitt eine Höhenkote mit Kennung, etwa „TG-01 +1,40“.

**Treppe endet auf dem Teilgeschoss.** Abgestimmt mit BIM-16: Das Zielfeld und das Nachführen liegen ganz bei BIM-16, BIM-11 fasst `Stair` nicht an. BIM-11 liefert `teilgeschoss::treppenziel(book, lower, teil)` mit Steighöhe, Geschoss, Austrittskontur und der Angabe, ob die Treppe durch die Decke führt. Abgelehnt wird ein fehlendes Teilgeschoss, ein Geschoss außerhalb von `lower` und `lower + 1` und eine Höhe unter 0,30 m.

Ausgeführt mit `test --locked --offline --release -p kionov-plan -- teilgeschoss luftraum palette`: alle BIM-11-Tests bestanden (15 von 15).

| Test | Ergebnis |
|---|---|
| **Abnahme** Luftraum ohne mehrschichtige Decke ist im 3D-Bild offen: 7 m² weniger Platte im OG, EG unverändert, Laibung um den Luftraum, kein Dreieck von Platte oder Bodenaufbau im Luftraum, Rücksprung zieht den Außenrand zurück | bestanden |
| Geschossplatte in Mengen und Schnitt: Abzug 7 m², Plattenzeile, Summen, Platte im Schnitt in zwei Teilen, Rücksprung über den Rand, Strg+Z | bestanden |
| Treppenziel: Höhe und Deckendurchgang für Halbebene im selben und im oberen Geschoss, drei Ablehnungen | bestanden |
| Kontur folgt der verschobenen Wand samt Deckenöffnung, freie Kontur bleibt, Strg+Z, Höhenkote im Schnittbild | bestanden |
| **Bedientest** Taste Q, Weiterschalten, Zeichnen, Klick auf die Kante wählt, Klick in die Fläche nicht, Eckgriff ziehen, Deckenöffnung folgt, Strg+Z, Strg+Y, Entf | bestanden |
| Griff hält das Rechteck, freie Kontur verschiebt nur eine Ecke | bestanden |
| Palettentests mit dem neuen Eintrag | bestanden |

Nachbarbereiche mit BIM-11-Haken (`-- teilgeschoss luftraum palette decke mengen journal rahmen stuetze kontext interaktion raeume detail gebaeude raum schnitt einstieg`): 369 bestanden, 2 fehlgeschlagen. Beide gehören zu laufenden Arbeiten anderer Pakete im gemeinsamen Arbeitsbaum: `treppe::formtest::treppe_endet_auf_teilgeschoss_und_meldet_aenderungen` (BIM-16, Zielfeld im Bau) und `interaktion::agent::schmale_infoleiste_zeigt_dass_sie_weiterlaeuft` (UX-06, Infoleiste im Bau). Kein Gesamtlauf, der liegt bei der Koordination.

## Offen

- **Geschossplatte in weiteren Ausgaben.** Offen ist die Platte in 3D, Gebäudeschnitt und Mengen. IFC, Gründung, Möblierungsflächen, Phasenkonturen und der Bodenaufbau in der Mengentabelle (Belag, Estrich) kennen weiter nur die Treppenöffnung. Der Bodenaufbau zählt deshalb über einem Luftraum noch mit.
- **Treppe endet auf dem Teilgeschoss.** BIM-16 hat das Zielfeld gesetzt (`Stair::art.ziel`, Treppenauftrag `ziel`). Es gilt vorerst nur für eine Halbebene im oberen Geschoss mit Durchgang durch die Decke. Eine Treppe auf eine Halbebene im selben Geschoss lehnt BIM-16 noch ab, weil dafür die Treppenöffnung an rund 50 Stellen entfallen müsste.
- **Kontur.** Gezeichnet wird ein Rechteck oder die Raumkontur per Rechtsklick. Ecken lassen sich ziehen, aber nicht hinzufügen oder löschen. Kanten lassen sich nicht als Ganzes verschieben.
- **Auswahl.** Gewählt wird über die Kante. Die Infoleiste und die Eigenschaftstabelle zeigen die gewählte Halbebene noch nicht, Höhen stehen im Fenster.
- **Raumzuordnung.** Ein Raum zählt nach seinem Schwerpunkt ganz zum Geschoss oder ganz zur Halbebene. Ein Raum, der über die Kante einer Halbebene reicht, wird nicht geteilt.
- **Nachführen.** Konturen folgen nur, wenn sie genau eine Raumkontur sind, und nur im aktiven Geschoss. Gelöschte Geschosse prüft erst die Projektprüfung.
- **IFC.** Halbebenen und Lufträume werden noch nicht als eigene Objekte ausgegeben, nur ihre Decken.
- **Fensterprobe.** Grundriss, 3D-Bild und Schnitt sind über Tests durchlaufen, nicht am Bildschirm begutachtet.
