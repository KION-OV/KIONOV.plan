# BIM-35 · Raum- und Geschosstypen

Wiederkehrende Räume und ganze Geschosse lassen sich als Typ führen, etwa Hotelzimmer, Bad, Wohnung oder Regelgeschoss. Jedes Vorkommen besteht aus echten Bauteilen mit eigenen Kennungen. Es folgt seinem Typ, bis jemand es bewusst ändert oder löst.

Das Prüfhaus ist erfunden und beruht auf keinem realen Projekt.

## Umfang

| Teil | Verhalten |
| --- | --- |
| Raumtyp | Entsteht aus einem oder mehreren gezeichneten Räumen oder aus gewählten Bauteilen. Er umfasst Wände, Öffnungen mit Ausstattung, Möbel, Innenausbau, Stützen, Träger, Treppen, Schächte, Leuchten mit Stromkreis, Netzpunkte, Leitungen, Maßketten, Raumname, Nutzung und Bodenbelag. |
| Geschosstyp | Entsteht aus einem ganzen Geschoss. Raumtypen darin bleiben enthalten und folgen weiter ihrem eigenen Typ. |
| Einsetzen | An einer oder mehreren Lagen, auch gedreht und gespiegelt. Geschosstypen gehen in leere Geschosse oder auf neue Geschosse obenauf. |
| Anschlüsse | Liegt am Rand schon eine passende Wand, teilen sich beide Räume diese Wand. So bleibt eine durchgehende Außen- oder Flurwand ein Bauteil, und nur Fenster und Türen darin gehören zum Zimmer. Ohne Wand an dieser Stelle setzt der Typ sein eigenes Wandstück. |
| Teil am Typ ändern | Öffnungen mit Breite, Höhe, Brüstung und Lage, Wände mit Lage, Höhe, Dicke oder Wandtyp, Möbel und Stützen mit Ort und Drehung. Anschließende Wände, Öffnungen und Punkte an der Wandoberfläche folgen. |
| Spiegeln | Möbel werden seitenverkehrt gebaut: Anschlag, Reihenfolge der Module, Spüle und Schenkel wechseln die Seite. Das Geländer einer Treppe und die Türseite eines Aufzugs wechseln mit. |
| Innenausbau | Höhe, Feldmaß und Revisionsöffnungen gehören zum Typ. Gespiegelt und gedreht wandert nur der Ort der Öffnung mit, denn Feld und Größe richten sich nach der längsten Raumkante. Hat ein Raum die gleiche Decke schon mit anderen Öffnungen, gehört sie ab jetzt dazu und gilt als bewusste Abweichung. |
| Kopieren | Eine Geschosskopie nimmt Möbel, Innenausbau, Stützen und Träger mit, auch ohne Typ. Kopierte Zimmer bleiben Vorkommen. Eine Gruppenkopie macht das ebenso, wenn alle eigenen Wände und Öffnungen des Zimmers dabei sind. |
| IFC | Eine IfcGroup je Typ und je Vorkommen mit Spiegelung, Drehung und Abweichungen |
| Änderung am Typ | Die Vorschau nennt, wer folgt und wer welche Abweichung behält. Die Übernahme ist ein Schritt im Verlauf. |
| Abweichung | Wird bei jeder Änderung von Hand erkannt und je Eigenschaft gemerkt: Lage, Breite, Höhe, Brüstung, Aufbau, Ausstattung oder entfernt. Alles andere folgt weiter dem Typ. |
| Zurück zum Typ | Je Abweichung oder für das ganze Vorkommen |
| In den Typ übernehmen | Der Stand eines Vorkommens wird zum neuen Stand des Typs. |
| Lösen | Die Bauteile bleiben mit ihren Kennungen stehen und folgen nicht mehr. |

## Aufbau in PLAN

Der Kern steht in `src/raumtypen/`. Fenster, Kontextmenü und KI-Agent verwenden denselben Auftrag. Die Vorschau ist dieselbe Rechnung ohne Übernahme.

| Datei | Aufgabe |
| --- | --- |
| `raumtypen.rs` | Daten von Typ, Teil, Vorkommen und Abweichung, Prüfung beim Laden |
| `lage.rs` | Verschieben, Drehen und Spiegeln, auch verschachtelt |
| `lesen.rs`, `schreiben.rs` | Bauteile mit dem Typ vergleichen und in das Modell schreiben |
| `weitere.rs`, `schreiben/weitere.rs` | Stützen, Träger, Treppen, Schächte, Netzpunkte und Leitungen lesen, vergleichen und schreiben |
| `erfassen.rs` | Räume, Auswahl oder Geschoss als Vorbild aufnehmen |
| `aendern.rs` | Ein Teil direkt am Typ ändern |
| `abgleich.rs` | Abweichungen nach jeder Änderung nachführen |
| `kopie.rs` | Geschoss- und Gruppenkopie mit Typbezug |
| `gruppen.rs`, `ifc/raumtypen.rs` | Zugehörigkeit im IFC |
| `netze/raumtyp.rs`, `technik/raumtyp.rs` | Netzpunkte, Leitungen und Stromkreise für Typen |
| `auftrag.rs`, `fachauftrag.rs` | Fachoperation und Auftrag des KI-Agenten |
| `mengen.rs`, `uebergabe.rs` | Mengen je Typ und Übergabe der Räume an andere Fachteile |
| `ansicht.rs`, `fenster.rs`, `fenster/` | Umrisse im Plan, Fenster mit Liste, Formularen und Vorschau |

Grundriss, Schnitt, Ansicht, 3D, Mengen und IFC lesen die Bauteile selbst. Für Raumtypen gibt es dort keinen zweiten Datenbestand. Projekte ohne Typen erhalten kein neues Feld in der Datei.

### Übergabe an Wohnungen und Einheiten

`raumtypen::raumvorkommen` liefert je Vorkommen Name, Typ, Geschoss, die Schlüssel der Räume mit Fläche und ob es abweicht. Eigene Daten zu Einheiten legt BIM-35 nicht an. Sie gehören zu BIM-34.

## Prüfhaus

Koordinaten in Metern. Drei Geschosse, Achsmaß 16,00 × 8,00 m, lichte Höhe 2,60 m.

| Teil | Festlegung |
| --- | --- |
| Außenwände | 30 cm auf den Achsen x 0 und 16, y 0 und 8 |
| Flurwand | 20 cm auf y 6 |
| Trennwände | 20 cm auf x 4, 8 und 12 von y 0 bis 6 |
| Bäder | Je Zimmer zwei Wände mit 10 cm und 2,00 m Achslänge in der Ecke zum Flur, ohne Schichtaufbau |
| Fenster | 1,40 × 1,40 m mit 0,90 m Brüstung, nach der Änderung am Typ 1,80 × 1,50 m mit 0,80 m |
| Türen | Zimmer 0,90 × 2,10 m, Bad 0,80 × 2,00 m, eine Zimmertür 1,01 × 2,10 m |
| Gespiegelt | Je zwei Zimmer im ersten und zweiten Geschoss, keines im dritten |

### Rechenwege

Die Sollwerte stehen in [Pruefblatt.csv](Pruefblatt.csv). Sie sind vor der Umsetzung von Hand gerechnet und festgelegt. Ein Wert aus dem Programm wird nie zum Sollwert.

**Räume.** Zwischen zwei Trennwänden bleiben 4,00 − 0,20 = 3,80 m, am Gebäudeende 4,00 − 0,15 − 0,10 = 3,75 m. Die Tiefe ist 6,00 − 0,15 − 0,10 = 5,75 m. Ein Bad an der Trennwand misst 1,85 × 1,85 m, an der Außenwand 1,80 × 1,85 m. Dem Zimmer nimmt es mit seinen Wänden 1,95 × 1,95 m oder 1,90 × 1,95 m.

**Wände in den Vorkommen.** Eine gemeinsame Trennwand zählt nur einmal. Je Geschoss sind das 3 × 6 + 4 × 4 = 34 m, in drei Geschossen 102 m.

**Fenster.** Vorher 12 × 1,40 × 1,40 = 23,52 m², nachher 12 × 1,80 × 1,50 = 32,40 m².

**Zimmertüren.** 11 × 0,90 × 2,10 + 1,01 × 2,10 = 22,911 m².

**Drehung.** Bei 90° wird aus der Stelle (x, y) im Typ die Stelle (30 − y, x) im Plan. Die Fenstermitte (2, 0) liegt dann bei (30, 2).

### Rechenwege der Erweiterung

Die Sollwerte stehen in [Pruefblatt-Erweiterung.csv](Pruefblatt-Erweiterung.csv), ebenfalls vor der Umsetzung gerechnet.

**Badwand.** Rückt sie am Typ um 40 cm, misst das Bad 2,25 × 1,85 = 4,1625 m² und das Zimmer 3,80 × 5,75 − 2,35 × 1,95 = 17,2675 m². Mit 20 cm Dicke sind es 1,80 × 1,85 = 3,33 m² und 21,85 − 2,00 × 1,95 = 17,95 m².

**Spiegelung an x 8.** Aus x wird 16 − x. Im Typ gemessen liegt ein Teil mit dem Abstand a von der linken Achse danach bei 12 − a.

**Küchenzeile.** Module 0,60, 0,60, 0,90 und 0,60 m, zusammen 2,70 m. Die Spüle sitzt bei 0,30 m und gespiegelt bei 2,40 m.

**Leitungen.** Je Zimmer 2,00 m an der Wand und √(0,90² + 1,00² + 2,05²) = 2,45204 m zur Leuchte.

**Viele Zimmer.** 101 × 1,80 × 1,50 = 272,70 m² Fensterfläche.

**Revisionsöffnung.** Im Vorbild liegt sie bei (7,00, 1,70), vom Ursprung des Typs aus bei (3,00, 1,70). Gespiegelt an x 8 wird daraus x 9,00. Bei 90° um (30, 0) wird daraus (28,30, 3,00) und in der um 10 m versetzten Kopie x 38,30. Diese fünf Werte E1 bis E5 kamen nach dem ersten gemeinsamen Testlauf dazu, von Hand gerechnet und vor dem ersten Lauf dieser Prüfung festgelegt.

## Tests

Die Tests stehen in `src/raumtypen/tests.rs` und `src/raumtypen/tests/erweiterung.rs`. Jeder Wert aus dem Prüfblatt wird mit dem Modell verglichen. Ein fehlender oder zusätzlicher Wert lässt den Test fehlschlagen.

| Prüfung | Inhalt |
| --- | --- |
| Abnahmefall | Zwölf Zimmer, vier gespiegelt, eine breitere Tür. Fenster am Typ ändern, elf Zimmer folgen vollständig, das zwölfte behält seine Tür. Mengen, Kennungen, ein Schritt zurück und vor, Speichern, Öffnen und eine weitere Änderung danach. |
| Regelgeschoss | Ein Geschoss mit vier Zimmern als Vorlage für zwei weitere. Eine Änderung am Zimmertyp erreicht alle zwölf Zimmer. |
| Lage | Drehen, Spiegeln, Umkehren und Verschachteln mit einem Wert von Hand |
| Spiegelbild | Türflügel schlagen spiegelbildlich auf, Fenster behalten die Außenseite |
| Räume | Namen und Übergabe für alle 24 Räume |
| Lösen, Zurücksetzen, Übernehmen, Entfernen | Je ein Fall. Eine gemeinsame Wand bleibt für den Nachbarn stehen. |
| Gelöschtes Fenster | Bleibt nach einer Änderung am Typ entfernt, bis es zurückgesetzt wird |
| Möbel und Bodenbelag | Gehen gespiegelt mit |
| Geschoss kopieren | Die Kopie folgt dem Typ |
| Unpassende Aufträge | Sieben Fälle, das Projekt bleibt unverändert |
| Bestehende Projekte | Ohne Typen unverändert lesbar |
| Kopien | Geschoss und Gruppe mit Möbeln, Innenausbau und Typbezug, Stützen und Träger auch ohne Typ, ein Schritt zurück |
| Wand und Möbel am Typ | Badwand versetzen, dicker machen und einem Wandtyp zuordnen, Waschtisch versetzen, sieben unpassende Angaben |
| Gespiegelte Möbel | Küchenzeile mit Spüle, Ecksofa, Regal und einfache Zeile. Zweimal gespiegelt ergibt das Ausgangsstück. |
| Weitere Bauteile | Stützen, Träger, Maß, Schacht und Treppe gespiegelt. Ohne Geschoss darüber bleiben Treppe und Schacht mit Hinweis offen. |
| Leitungen | Leuchte, Schalter und Steckdose mit Leitungen und Stromkreis, auch nach dem Entfernen |
| IFC-Gruppen | 13 Gruppen in jedem Schema, jede Tür und jedes Fenster in genau einer |
| 101 Zimmer | Eine Änderung am Typ erreicht alle, die Vorschau stimmt mit dem Ergebnis überein |
| Revisionsöffnung | Rasterdecke gespiegelt, gedreht, kopiert und bewusst abweichend, im IFC je Decke genau eine Gruppe |
| KI-Agent | Vollständiger Ablauf von der Antwort über die Vorschau bis zur Rücknahme |

Die Fensterprobe hat acht neue Bilder: Übersicht, Anlegen, Einsetzen, Vorschau, Abweichung, Grundriss, Geschosstyp und Wand am Typ.

## Stand

Kern, Fachauftrag, Fenster, Tests und Prüfbilder sind geschrieben. Die erste Fassung übersetzt fehlerfrei. Die Erweiterung mit Kopien, Änderungen am Typ, gespiegelten Möbeln, weiteren Bauteilen und IFC-Gruppen ist noch nicht übersetzt.

Im ersten gemeinsamen Testlauf brachen alle Prüfungen am Prüfhaus schon beim Aufbau des Prüfhauses ab. Die Badwände hatten einen Wandtyp mit 80 mm Tragschicht, PLAN verlangt mindestens 100 mm. Die Wände bleiben 10 cm dick wie in der Handrechnung und haben jetzt keinen Schichtaufbau. Ein weiterer Lauf steht aus, ebenso der Vergleich mit beiden Prüfblättern. Die Bilder der Fensterprobe sind nicht aufgenommen, das Fenster ist also noch nicht am Bildschirm geprüft.

## Offene Punkte

| Thema | Stand |
| --- | --- |
| Treppen und Schächte | Sie brauchen ein Geschoss darüber, Treppen dazu eine Drehung um ein Vielfaches von 90°. Sonst bleiben sie im Vorkommen offen, ein Hinweis nennt den Grund. Schächte aus unteren Geschossen gehören nicht zum Typ. |
| Leitungen | Eine Leitung aus dem Raum hinaus, etwa zum Verteiler im Flur, bleibt außerhalb und ist je Vorkommen zu verbinden. Bindungen von Netzpunkten an Spüle oder Gerät und Angaben aus den Fachregistern für Elektro und Trinkwasser werden nicht kopiert. |
| Maßbindungen | Maße, die eine Bindung halten, bleiben außerhalb des Typs. |
| Möbel | Eine Wohninsel mit einseitiger Verlängerung und ein Modulaufbau, der sich gespiegelt nicht bauen lässt, behalten ihre Form. |
| Leitungen beim Kopieren | Geschoss- und Gruppenkopie nehmen Netzpunkte und Leitungen nur aus Vorkommen mit. |
| IFC | Netzpunkte stehen in ihrer Anlage und nicht in der Gruppe des Zimmers. Beim Lesen entsteht aus den Gruppen kein Typ. |
| Dünne Wände | Ein Schichtaufbau braucht mindestens 100 mm Tragschicht. Trennwände mit 10 cm samt Putz sind nur ohne Schichten möglich. |
| Glastrennwände | Das Raster einer Glastrennwand gehört noch nicht zum Typ und wird nicht mitkopiert. |
| Große Projekte | Ab 400 Bauteilen rechnet die Vorschau im Hintergrund, die Übernahme nutzt das fertige Ergebnis. Die Dauer ist noch nicht gemessen. |
| Fachliche Abnahme | Offen |
