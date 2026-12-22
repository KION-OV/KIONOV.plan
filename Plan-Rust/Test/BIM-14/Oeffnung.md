# BIM-14 · Öffnung und Verschattung

Stand 19. Dezember 2026 · Paket BIM-14 · Sitzung „Öffnung“ im parallelen Lauf auf `main` · zweiter Lauf am Ende

## Was jetzt geht

Türen, Fenster und Schiebeanlagen tragen eine **Ausstattung**: Bauart, Anschlag, Flügelteilung, Rahmenprofil und Verschattung. Die Werkzeuge **T** und **F** bleiben, wie sie waren. Ohne gewählte Bauart entsteht dieselbe einfache Öffnung wie bisher.

**Bauarten** (synthetische Beispiele, keine Herstellerdaten): Fenster einflügelig Dreh-Kipp, zweiflügelig, dreiteilig mit festem Mittelfeld, Festverglasung, Fenstertür, Hebeschiebeanlage, Schiebefenster. Innentür, Haustür, zweiflügelige Tür, Schiebetür.

**Setzen.** In der Infoleiste von T und F stehen Höhe, Brüstung, Bauart, „Anschlag gespiegelt“, „Andere Seite“ und, sobald eine Bauart gewählt ist, die Verschattung. Die Bauart bringt ihre üblichen Rohbaumaße mit.

| Eingabe | Wirkung |
|---|---|
| Leertaste | spiegelt den Anschlag der nächsten Öffnung (Bandseite) |
| Umschalt+Leertaste | öffnet zur anderen Wandseite |
| `1,2` Enter | Breite, wie bisher |
| `1,2x1,4` Enter | Breite und Höhe in einem Zug, danach Klick auf die Wand |
| `x1,4` Enter | nur die Höhe |
| Tab, Abstand, Enter | Abstand vom Wandanfang, wie bisher |

**Ändern.** Rechtsklick auf Tür oder Fenster: „Anschlag drehen“, bei Fenstern „Öffnungsrichtung wechseln“, Untermenüs „Bauart“, „Teilung“ und „Verschattung“. In den Eigenschaften rechts liegt der Abschnitt „Öffnung und Verschattung“ mit Ansicht von innen, Bauart, Anschlag, Außenseite, Maßen wahlweise bezogen auf Rohbauöffnung, Stock oder lichtes Maß, Brüstung, Teilung, Rahmenprofil (Ansichtsbreite, Bautiefe, Fugen, Pfosten) und Verschattung mit Kastenlage, Kastenmaßen und Führungsschiene.

**Anzeige.**

- Grundriss: Flügel mit Anschlag und Öffnungsbogen, Pfosten an ihrer wirklichen Stelle, Schiebeflügel mit Laufrichtungspfeil, Schiebetür und zweiflügelige Tür mit eigenem Symbol, Kasten gestrichelt über der Schnittebene, Fensterläden geöffnet an der Fassade.
- Ansicht von innen in den Eigenschaften: Rohbauöffnung, Stock, Flügel, Öffnungsdreiecke, Kasten und Behang.
- 3D: Flügelrahmen, Pfosten, Schiebetürblatt, Kasten, Führungsschienen und Läden zusätzlich zum bestehenden Rahmen der Zeichnung, auch in der Explosionsansicht.
- Gebäudeschnitt: geschnittener Verschattungskasten. Die Rahmenprofile zeichnet das Schnittbild aus der Fensterfamilie (CAD-11), seit 4611919 nur noch einmal und mit mittlerer Linie (0,7). Rahmentiefe und Ansichtsbreite der Ausstattung wirken im Schnitt deshalb nicht.
- Mengen: eigene Tabelle **„Bestellliste Fenster und Türen“** mit Ebene, Position und Bauart, Wand, Rohbau B × H, Bestellmaß Stock, lichtem Maß und Brüstung, Anschlag und Teilung, Verschattung mit Kasten- und Behangmaß.

## Datenmodell

`Book.oeffnungen` (`oeffnung::Oeffnungen`) hält je Bauteilnummer eine `Ausstattung`: Bauart, Flügel (Art, Bandseite, Breitenanteil), Öffnungsrichtung, Außenseite der Wand, Rahmenprofil und Verschattung (Rollladen oder Raffstore mit Kasten als Aufsatz-, Vorbau- oder Sturzkasten, Fensterladen ohne Kasten).

**Abgeleitete Maße werden nicht gespeichert.** Die Rohbauöffnung ist das Bauteil der Zeichnung (Breite, Höhe, Brüstung) und damit die Wandaussparung. `oeffnung::masse` berechnet daraus Stockmaß (zugleich Bestellmaß), lichtes Maß, Flügelbreiten, Kastenlänge und -lage, Behang und Ladenmaße. Grundriss, Ansicht, 3D, Schnitt und Bestellliste rufen dieselbe Funktion auf. Deshalb passen sie nach einer Breitenänderung zusammen, ohne dass etwas nachgezogen werden muss.

Bei Türen kommt der Anschlag aus dem Bauteil der Zeichnung (Bandpunkt und Öffnungsseite), bei Fenstern aus der Ausstattung in der Ansicht von innen. Die Außenseite der Wand wird beim Setzen aus den erkannten Räumen bestimmt und lässt sich tauschen.

Das Feld wird nur geschrieben, wenn mindestens eine Öffnung ausgestattet ist. **Alte Projekte ohne das Feld öffnen unverändert**, ihre Öffnungen bleiben einfach. Die Projektprüfung beim Laden prüft die Ausstattung mit, `Book::sync` entfernt Ausstattungen gelöschter Öffnungen. Das Journal führt den Abschnitt „Öffnung und Verschattung“.

## Fachoperation

Alle Änderungen laufen über `oeffnung::auftrag::Auftrag`: `setzen`, `bauart`, `masse`, `anschlag`, `spiegeln`, `teilung`, `rahmen`, `verschattung`, `aussenseite`, `zuruecksetzen`, `entfernen`. Werkzeug, Rechtsklickmenü und Eigenschaften senden denselben Auftrag. Jeder Auftrag wird vollständig geprüft (Rahmen- und Fugenmaße, ein bis sechs Flügel, lichtes Maß und Flügelbreite mindestens 20 cm, Türflügel nur Dreh, Schiebe oder fest, Schiebeanlage mit mindestens zwei Feldern, Kastenmaße, Sturzkasten innerhalb der Wand) und landet als ein Schritt im Verlauf. Abgelehnte Aufträge ändern nichts. Als JSON für Agenten zum Beispiel:

```json
{"auftrag":"masse","id":17,"bezug":"stock","breite":1.8}
{"auftrag":"verschattung","id":17,"verschattung":{"art":"rollladen","kasten":{"lage":"aufsatz","hoehe":0.22,"tiefe":0.24},"fuehrung":0.05}}
```

## Prüfungen

Gezielt ausgeführt mit `test --locked --offline --release oeffnung::`:

| Test | Ergebnis |
|---|---|
| **Abnahmefall Breitenänderung** 1,01 → 1,51 m mit Rollladen: Wandaussparung, Stock 1480, Licht 1320, Kasten 1480, Behang 1430, Zeile der Bestellliste, 3D-Ausdehnung und Schnitt stimmen überein, die Mitte bleibt stehen | bestanden |
| Maß bezogen auf Stock und Licht führt die Rohbauöffnung, zu schmale Öffnung abgelehnt | bestanden |
| Anschlag spiegeln und setzen bei Fenster und Tür, Öffnungsrichtung, Text in der Bestellliste | bestanden |
| Einfache Tür bleibt beim Spiegeln ohne Ausstattung | bestanden |
| Schiebeanlage ohne Pfosten, Felder im selben Verhältnis nach Breitenänderung, Schiebetür mit eigenem Symbol, unpassende Teilung und Bauart abgelehnt | bestanden |
| Rollladen als Aufsatz-, Vorbau- und Sturzkasten, Raffstore, Fensterläden (ein oder zwei), Sturzkasten über Wandhöhe abgelehnt | bestanden |
| Außenseite zeigt an allen vier Wänden vom Raum weg, tauschen | bestanden |
| Auftrag als JSON, unbekannte Felder und Aufträge abgelehnt | bestanden |
| Zurücksetzen und Entfernen | bestanden |
| Rücknahme und Wiederholen über `Plan`, Löschen räumt die Ausstattung ab, abgelehnter Auftrag ändert nichts | bestanden |
| Speichern und Laden als `.kplan`, alter Bestand ohne Feld, verwaiste Ausstattung | bestanden |
| Jede Bauart lässt sich setzen und prüfen | bestanden |
| **Bedientest mit echten Eingaben** über `Plan::ui` (`oeffnung::bedientest`): F, `1,2x1,4`, Enter, Klick auf die Wand, Rechtsklick „Bauart“ → „Fenster zweiflügelig“, „Anschlag drehen“, „Verschattung“ → „Rollladen“, dreimal Strg+Z, dreimal Strg+Y | bestanden |
| Bedientest Tür: T, Leertaste, Klick. Das Band sitzt am anderen Ende, die Typliste bleibt zu | bestanden |
| Bedientest gewählte Bauart: F, Leertaste, Klick stattet das Fenster aus, ein Strg+Z entfernt Fenster und Ausstattung | bestanden |

**Gesamtlauf** (`test --locked --offline --release`, Arbeitsbaum mit den uneingecheckten Ständen der parallelen Pakete): 1323 bestanden, 4 fehlgeschlagen, 68 ausgelassen. Alle 15 Tests aus `oeffnung::` sind grün. Die vier Fehlschläge liegen außerhalb des Pakets:

| Test | Meldung |
|---|---|
| `moebel::tests::moebel_handzeichnung` | Möbelstück nach dem Ziehen an anderer Stelle (`moebel/tests.rs:276`, Datei wird gerade von UX-06 angepasst) |
| `moebel::tests::moebel_varianten_im_fenster` | `!p.types.open` nach „Abbrechen“ |
| `teilgeschoss::bedientest::browser_fenster_zeichnen_menue_und_ruecknahme` | Punkt 0,6 / 1,1 außerhalb der Zeichenfläche |
| `ausgabetest::wohnung_mit_nische_von_der_punktwolke_bis_zum_nachweis` | Scan- und Quellenfenster bleiben nach „Zeigen“ offen |

Keiner dieser Tests setzt Türen oder Fenster mit dem Werkzeug oder nutzt die Ausstattung. Eine Gegenprobe ohne BIM-14 ist nicht gelaufen, ein Zusammenhang ist damit nicht ausgeschlossen. Der Abschnitt in den Eigenschaften erscheint allerdings bei jeder gewählten Tür und jedem gewählten Fenster. Bitte im Gesamtlauf der Koordination gegenprüfen.

Keine Fensterprobe am laufenden Programm. Die Zeichenfunktionen für Grundriss und Ansicht laufen in den Bedientests mit, ihr Bild ist aber nicht geprüft.

## Geänderte Bedienung

Bei aktivem Tür- oder Fensterwerkzeug gehört die **Leertaste** jetzt dem Anschlag. Die Typliste aus UX-04 öffnet sich bei T und F deshalb nicht mehr über die Leertaste. Die Typwahl in der Infoleiste bleibt. Bei allen anderen Werkzeugen ist die Leertaste unverändert.

## Zweiter Lauf am 19. Dezember 2026

Abgearbeitet sind die offenen Punkte aus dem ersten Lauf, ohne IFC und Agentenkanal.

**1 · Kopien übernehmen die Ausstattung.** Duplizieren in den Eigenschaften, Kopieren einer Auswahl (Gruppe) und die Geschosskopie geben Bauart, Anschlag, Teilung, Rahmen und Verschattung an die Kopie weiter. Duplizieren bleibt ein Schritt im Verlauf. „Als Serie anordnen“ ändert bestehende Öffnungen, deren Ausstattung bleibt an der Bauteilnummer und wird nach der Maßänderung mitgeprüft.

**2 · Wandmenü.** „Tür hier einsetzen“, „Fenster hier einsetzen“ und „… mittig“ nehmen Bauart, Höhe, Brüstung und Verschattung des Werkzeugs und beachten den mit der Leertaste gespiegelten Anschlag.

**3 · Bedientests.** Die Bauart-Liste der Infoleiste und die Felder der Eigenschaften sind jetzt mit echten Klicks und getippten Werten geprüft (Liste öffnen, Bauart wählen, Fenster setzen, wählen, „Band links“, Bezug „Stock“, Breite 1800 tippen, Strg+Z).

Dabei fiel auf: Bei einem zweiflügeligen Fenster war die Bandseite immer „links“, die Auswahl in den Eigenschaften also wirkungslos beschriftet. Jetzt zählt der **Gehflügel** (zuerst Dreh-Kipp, dann Dreh). Die Spalte „Anschlag“ der Bestellliste nennt damit bei mehrflügeligen Fenstern die Seite des Gehflügels.

**4 · 3D.** Die Einbaufuge ist als dunkles Band zwischen Rohbau und Stock sichtbar, seitlich, oben und bei Fenstern unten. Eine zweiflügelige Drehtür zeigt zwei Blätter: Ein Stulp teilt das Blatt an der Flügelgrenze. Der Blendrahmen und das Türblatt selbst kommen weiter aus dem bestehenden Wandmodell, weil dessen Bauteile im Grafikspeicher zwischengespeichert werden.

**5 · Wandformen aus BIM-10.**

- Schräge Laibung: Fensterläden schlagen an der äußeren Laibungskante an und teilen sich die äußere Öffnungsbreite, im Grundriss, in 3D und in der Bestellliste. Die Liste nennt die Aufweitung („Laibung außen 150 / 100“). Stock- und Bestellmaß ändern sich nicht.
- Verengt die Laibung die Öffnung außen, werden Rollladen und Raffstore abgelehnt.
- Geneigter Wandkopf: Öffnung und Sturzkasten werden gegen die niedrigste Wandoberkante über der äußeren Öffnung geprüft, nicht mehr nur gegen die Wandhöhe der Zeichnung. Das gilt für Endhöhe und Dachanschluss.
- Nicht berücksichtigt: Bogenwände (die Öffnung wird als gerade Sehne geführt) und der Anlauf der Wand (Rahmen und Kasten stehen lotrecht). Die Außenseite der Wandform und die Außenseite der Ausstattung werden nicht gegeneinander geprüft.

**6 · Grundrisssymbol und DIN 1356-1.** Maßgebend ist DIN 1356-1:2024-04, Abschnitt 12.3 „Öffnungsarten von Türen, Toren und Fenstern“ mit Tabelle 10 „Öffnungsarten“ (Seite 23 bis 25) sowie Tabelle 2 „Linienarten“. **Der Normtext lag nicht vor**, frei zugänglich ist nur das Inhaltsverzeichnis. Ein Abgleich Symbol für Symbol gegen Tabelle 10 ist deshalb nicht erfolgt. Für den Abgleich mit der Norm in der Hand:

| Darstellung im Programm | Stand |
|---|---|
| Kasten von Rollladen und Raffstore im Grundriss (über der Schnittebene) | geändert von Strichlinie auf Punktlinie, wie für Bauteile über der Schnittebene üblich. Gegen Tabelle 2 prüfen. |
| Fenster mit Brüstung: angedeuteter Öffnungsbogen (rund 30°) je Drehflügel | **mögliche Abweichung.** Üblich ist der Öffnungsbogen nur bei Türen und bodentiefen Fenstern. Gegen Tabelle 10 und Bürostandard prüfen. |
| Tür und bodentiefes Fenster: Blatt 90° geöffnet mit Viertelkreis, Bandpunkt markiert | gegen Tabelle 10 prüfen |
| Schiebeflügel: Linie vor dem Rahmen, Pfeil in Laufrichtung, Schiebetür mit gestrichelter Endlage | gegen Tabelle 10 prüfen |
| Ansicht von innen: Öffnungsdreieck mit der Spitze an der Griffseite, Kipp von den unteren Ecken zur oberen Mitte, durchgezogen nach innen, gestrichelt nach außen | gegen Tabelle 10 prüfen, vor allem Blickrichtung und Bedeutung der Strichlinie |
| Fensterläden geöffnet an der Fassade mit gestricheltem Schwenkbogen | in der Norm vermutlich nicht geregelt, Bürostandard |

### Prüfungen im zweiten Lauf

`test --locked --offline --release oeffnung::`: 21 Tests, alle bestanden (20 im zweiten Lauf, der Gruppenkopie-Test am 20. Dezember nachgetragen). Neu:

| Test | Ergebnis |
|---|---|
| Kopie übernimmt die Ausstattung: Duplizieren als ein Schritt mit Rücknahme, Geschosskopie mit vier ausgestatteten Öffnungen in der Bestellliste | bestanden |
| Einbaufuge (drei Bänder an der Tür, vier am Fenster, genau in Rohbaubreite) und Stulp der zweiflügeligen Tür in 3D | bestanden |
| Wandform: schräge Laibung 150 / 100 mm mit Läden in 3D und Liste, Wandkopf bei fallender Wand, Sturzkasten passt, höhere Öffnung abgelehnt | bestanden |
| **Bedientest** Bauart in der Infoleiste und Felder in den Eigenschaften | bestanden |
| **Bedientest** Tür im Wandmenü mit Bauart und Leertaste | bestanden |
| **Bedientest** Gruppenkopie: Wand mit ausgestattetem Fenster wählen, Strg+D, Basispunkt und Ziel klicken, Enter. Die Kopie trägt dieselbe Ausstattung, zwei Zeilen in der Bestellliste, ein Schritt im Verlauf, Strg+Z nimmt Kopie und Ausstattung zusammen zurück (nachgetragen am 20. Dezember) | bestanden |

**Gesamtlauf** im Arbeitsbaum mit den uneingecheckten Ständen der parallelen Pakete: 1348 bestanden, 1 fehlgeschlagen, 68 ausgelassen. Der Fehlschlag ist `interaktion::agent::schmale_infoleiste_zeigt_dass_sie_weiterlaeuft` (`interaktion/agent.rs:353`, „Rest 152“). Die Testdatei und `rahmen/infoleiste.rs` werden gerade von einer anderen Sitzung bearbeitet, BIM-14 hat die Infoleiste in diesem Lauf nicht geändert. Eine Gegenprobe ohne BIM-14 ist nicht gelaufen.

Keine Fensterprobe am laufenden Programm. Das Bild der 3D-Fuge und des Stulps ist über Lage und Anzahl der Flächen geprüft, nicht über ein gerendertes Bild.

## Offen

- **Abgleich mit DIN 1356-1, Tabelle 10.** Der Normtext lag nicht vor. Die Tabelle oben nennt, was zu vergleichen ist. Der angedeutete Öffnungsbogen an Fenstern mit Brüstung ist die wahrscheinlichste Abweichung.
- **3D-Blendrahmen.** Den Stock und das Türblatt zeichnet weiter das bestehende Wandmodell aus der Fensterfamilie (CAD-11). Die Ansichtsbreite des Rahmens aus der Ausstattung wirkt in 3D deshalb nur auf Flügel, Pfosten und Fuge.
- **Wandformen.** Bogenwand und Anlauf sind nicht berücksichtigt, siehe Punkt 5.
- **IFC.** `IfcWindow` und `IfcDoor` tragen Anschlag, Teilung und Verschattung noch nicht.
- **Agentenkanal.** `Auftrag::aus_json` steht bereit, ist an das Agentenpanel (UX-06) aber noch nicht angeschlossen.
- Verschattung ohne Antrieb, Farbe und Lamellentyp. Rahmenprofil als ein Rechteck ohne Flügelüberschlag und Glasstärke.
- Rechtsklickmenü und Auswahl nur im Grundriss, nicht in 3D und im Schnitt.
