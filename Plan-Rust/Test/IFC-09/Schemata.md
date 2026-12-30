# IFC-09 · IFC4 und IFC4.3

**Stand:** Übersetzt. 12 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Die vier Dateien für die Gegenprüfung lassen sich schreiben. Die Gegenprüfung mit einem dritten Werkzeug ist offen und unten beschrieben.

## Umfang

- Der Export schreibt denselben Modellstand wahlweise als IFC4 (`IFC4`) oder IFC4.3 (`IFC4X3_ADD2`). Voreinstellung bleibt IFC4.
- Die GlobalIds entstehen aus Projektkennung, Klasse und Bauteilschlüssel. Das Schema geht nicht ein, deshalb müssen beide Dateien dieselben Kennungen tragen.
- Die Abdeckung je Klasse steht als Tabelle in `src/ifc_schema/tabelle.rs`, die Modellinhalte in `src/ifc_schema/inhalt.rs`. Aus beiden entstehen die Tabellen in diesem Bericht, der Begleitbericht zum Export und die Einstufung beim Lesen.
- Im IFC-Abgleich steht unter „Nicht vollständig übertragen“, was der Export des aktuellen Modells vereinfacht oder auslässt, getrennt nach Schema. „Bericht speichern“ legt die Liste als Datei ab.
- Beim Öffnen einer Referenz nennt „Austausch und Abdeckung“ Georeferenz, Typbezüge, Geschosse und Anlagen, GlobalIds und jede Klasse, die nicht vollständig ausgewertet wurde. Unbekannte Klassen, doppelte und ungültige GlobalIds erscheinen einzeln.

Zwischen den Schemata unterscheidet sich der Export an zwei Stellen. `IfcCartesianPointList3D` hat in IFC4.3 das zusätzliche Attribut `TagList`. Ein horizontaler Kartenfaktor ungleich 1 steht in IFC4.3 als [`IfcMapConversionScaled`](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcMapConversionScaled.htm). IFC4 kennt dafür keine Klasse. Der Bezug steht dort im Eigenschaftssatz KIONOV, das Modell bleibt lokal, und der Export weist das aus.

## Prüfmodell

Synthetisches Rechteckhaus aus `src/ifc_schema/pruefmodell.rs`, Achsmaß 6 × 4 m. Plan-Y zeigt nach unten, IFC-Y nach oben. Alle Maße in Metern, Höhen ab Oberkante Fertigfußboden.

| Bauteil | Herleitung | Untere Ecke | Obere Ecke | Volumen (m³) |
|---|---|---|---|---|
| Außenwand 1 | 6 × 0,36 × 2,5, Fenster 1,2 × 1,2 abgezogen: (15 − 1,44) × 0,36 | 0 / −0,18 / 0 | 6 / 0,18 / 2,5 | 4,8816 |
| Außenwand 2 | 4 × 0,36 × 2,5 um die Achse x = 6 | 5,82 / −4 / 0 | 6,18 / 0 / 2,5 | 3,6 |
| Fenster 5 | Öffnung 2,0 bis 3,2, Brüstung 0,9, Fuge 0,012; Rahmen 0,082 tief, 0,155 hinter der Außenfläche | 2,012 / −0,057 / 0,912 | 3,188 / 0,025 / 2,088 | nicht verglichen |
| Bodenplatte | 24 m² × 0,22 unter 0,11 Bodenaufbau | 0 / −4 / −0,33 | 6 / 0 / −0,11 | 5,28 |
| Bodenaufbau | 24 m² × 0,11 | 0 / −4 / −0,11 | 6 / 0 / 0 | 2,64 |
| Dachplatte | 24 m² × 0,2 auf lichter Höhe 2,5 | 0 / −4 / 2,5 | 6 / 0 / 2,7 | 4,8 |
| Streifenfundament SF-1 | 6 × 0,65 × 0,5 ab Unterkante Platte | 0 / −0,325 / −0,83 | 6 / 0,325 / −0,33 | 1,95 |
| Einzelfundament EF-1 | 1,2 × 1,0 × 0,5 um (3 / −2) | 2,4 / −2,5 / −0,83 | 3,6 / −1,5 / −0,33 | 0,6 |
| Luftkanal S-3 | 3 × 0,2 × 0,1 auf Höhe 2,2 | 1 / −1,1 / 2,15 | 4 / −0,9 / 2,25 | 0,06 |
| Auslass N-2 | Symbolkörper 0,3 × 0,3 × 0,05 um (4 / −1 / 2,2) | 3,85 / −1,15 / 2,175 | 4,15 / −0,85 / 2,225 | 0,0045 |
| Raum | Innenmaß (6 − 0,36) × (4 − 0,36) × 2,5 | 0,18 / −3,82 / 0 | 5,82 / −0,18 / 2,5 | 51,324 |

Fensterlage: Der Rahmen beginnt 0,155 hinter der Außenfläche bei +0,18, also bei 0,025, und endet 0,082 weiter innen bei −0,057.

**Georeferenz.** Der Planpunkt (1 / 2) liegt bei Ost 600 000, Nord 5 200 000, Höhe 250. Die lokale X-Achse ist um 30° gedreht. Zehn Meter weiter auf der X-Achse und drei Meter höher ergibt

- mit Faktor 1: Ost 600 008,660, Nord 5 200 005, Höhe 253
- mit Faktor 0,9996 als Grenzfall: Ost 600 008,657, Nord 5 200 004,998, Höhe 253. Die Höhe wird nicht skaliert.

Die Nordabweichung beträgt −2°, der geografische Norden liegt damit 28° im Uhrzeigersinn von der lokalen Y-Achse.

## Automatisierte Prüffälle

Alle Fälle bestanden:

```powershell
cargo test --release --locked --offline ifc_09
```

```powershell
cargo test --release --locked --offline ifc_schema
```

| Test | Prüft |
|---|---|
| `masse_bleiben_in_beiden_schemata_erhalten` | Grenzen und Volumen der Tabelle oben nach Export und Rücklesen, je Schema auf 0,05 mm |
| `zuordnung_und_kennungen_sind_in_beiden_schemata_gleich` | Anzahl je Klasse, gleiche GlobalIds, Wandtyp mit vier Wänden, Geschoss mit 13 Bauteilen, Zuluftanlage mit drei Bauteilen, Fenster in seiner Öffnung |
| `lokale_abweichung_loest_den_typbezug_und_wird_genannt` | Eine Wand mit Ausnahme verliert den Typbezug, der Export nennt sie |
| `georeferenz_mit_und_ohne_kartenfaktor` | Handrechnung oben in beiden Schemata, Ersatz im Eigenschaftssatz bei IFC4, Modell ohne Bezug |
| `tabelle_passt_zum_schemaregister` | Jede Klasse einmal, „nicht im Schema“ genau dann, wenn das Register sie nicht kennt |
| `export_schreibt_nur_eingestufte_klassen` | Prüfmodell und Beispielhaus schreiben keine Klasse ohne Zeile in der Tabelle |
| `kennungen_der_schemata` | Zuordnung der Kennungen im Dateikopf zu den beiden Spalten |
| `fremddatei_nennt_jede_nicht_ausgewertete_angabe` | Unbekannte Klasse, doppelte und ungültige GlobalId, `IfcRigidOperation`, Koordinaten des Grundstücks |
| `widerspruechlicher_kartenbezug_wird_nicht_uebernommen` | Faktor null, Achse ohne Länge, fehlender Ostwert |
| `andere_schemata_bleiben_ohne_einstufung` | IFC2x3 erhält einen Hinweis statt einer falschen Einstufung |
| `bericht_stimmt_mit_den_tabellen_ueberein` | Tabellen in dieser Datei gleichen dem Code |
| `begleitbericht_nennt_beide_schemata` | Auslassungen je Schema im gespeicherten Bericht |

Ohne Build wurde bisher nur Folgendes mit IfcOpenShell 0.8.5 abgeglichen: Alle 144 Klassen der Tabelle sind in den Schemata IFC4 und IFC4X3_ADD2 so vorhanden wie angegeben. Die Attributfolge von `IfcMapConversionScaled`, `IfcRigidOperation` und `IfcCartesianPointList3D` stimmt. Das ist keine Prüfung einer exportierten Datei. `IfcTransportElement` kam mit BIM-16 als 145. Klasse hinzu und ist nur gegen das Schemaregister der Tests geprüft. Dasselbe gilt für `IfcGridAxis` und `IfcGeometricCurveSet` aus BIM-33 sowie für `IfcIndexedPolyCurve` und `IfcCartesianPointList2D` aus BIM-36. `IfcGeographicElement` folgt mit LAND-09 als weitere Klasse, der Abgleich mit dem Schemaregister steht noch aus. Dasselbe gilt für die dreizehn Klassen aus IFC-10, darunter `IfcCircleHollowProfileDef`, `IfcColumnType` und `IfcQuantityLength`.

## Offener Schritt: Gegenprüfung mit einem dritten Werkzeug

Alle Befehle im Ordner `Plan-Rust` ausführen. Schritt 2 und 3 brauchen Python mit dem Paket `ifcopenshell`.

1. Zielordner anlegen und Prüfdateien schreiben. Der Test legt vier Dateien `Pruefhaus-<Schema>-Faktor-….ifc` ab.

   ```powershell
   $env:KIONOV_IFC09_ZIEL = "$env:TEMP\ifc09"; New-Item -ItemType Directory -Force $env:KIONOV_IFC09_ZIEL
   ```

   ```powershell
   cargo test --release --locked --offline pruefdateien_schreiben -- --ignored
   ```

2. Maße, Geschoss, Wandtyp, Georeferenz und GlobalIds mit IfcOpenShell vergleichen. Das [Prüfskript](Gegenpruefung.py) enthält die Sollwerte der Tabelle oben und verwendet weder den Export noch den Leser von PLAN. Erwartet wird viermal „ohne Abweichung“ und „GlobalIds und Klassen gleich: ja“. Es wurde an handgeschriebenen Dateien erprobt, auch mit absichtlich falschen Werten, noch nicht an einem Export.

   ```powershell
   python Test/IFC-09/Gegenpruefung.py $env:KIONOV_IFC09_ZIEL
   ```

3. Schema prüfen, je Datei:

   ```powershell
   Get-ChildItem $env:KIONOV_IFC09_ZIEL -Filter *.ifc | ForEach-Object { python -m ifcopenshell.validate --rules $_.FullName }
   ```

   Alternativ den [Validation Service von buildingSMART](https://validate.buildingsmart.org/) verwenden. Dorthin nur diese synthetischen Prüfdateien hochladen, keine Projektdateien.

4. Beide Schemata in einem Betrachter mit eigener Geometrie öffnen, etwa Bonsai, Solibri oder BIMcollab Zoom. Außenwand 1, Fenster, Streifenfundament und Luftkanal messen, Geschoss und Wandtyp „Außenwand 36“ ablesen.
5. Ergebnis eintragen:

| Datei | Werkzeug und Version | Schema | Zuordnung | Maße | Georeferenz | Datum |
|---|---|---|---|---|---|---|
| IFC4, Faktor 1 | offen | offen | offen | offen | offen | offen |
| IFC4, Faktor 0,9996 | offen | offen | offen | offen | entfällt, nur Eigenschaftssatz | offen |
| IFC4.3, Faktor 1 | offen | offen | offen | offen | offen | offen |
| IFC4.3, Faktor 0,9996 | offen | offen | offen | offen | offen | offen |

## Grenzen

- Beim Lesen entsteht kein neues Modell. PLAN zeigt die Datei als Referenz, vergleicht Kennungen und übernimmt einzelne gerade Wände wie bisher.
- „Vollständig“ in der Tabelle beschreibt, was der Code auswertet. Es ist keine Zertifizierung und keine Aussage über eine Model View Definition.
- IFC4X1, IFC4X2 und IFC2x3 haben keine Spalte. IFC2x3 ist in [IFC-08](../IFC-08/Liesmich.md) beschrieben.
- Fenster ohne Fensterfamilie erhalten kein `IfcWindowType`. Türen haben nie ein Typobjekt.
- Die Zentrale einer Lüftungsanlage wird als `IfcBuildingElementProxy` geschrieben. Punkte im Leitungsnetz sind Symbolkörper ohne Herstellermaß und ohne Anschlüsse (`IfcDistributionPort`).
- Baustoffe und Schichten werden geschrieben, beim Lesen aber nur gezählt.
- Der Export prüft den Kartenbezug nicht gegen amtliche Daten.

## Offene Punkte

- Alle Tests ausführen, danach die Gegenprüfung oben.
- Fremddateien in IFC4.3 aus anderen Programmen lesen.
- Prüfen, ob gängige Betrachter `IfcMapConversionScaled` auswerten.

## Abdeckung je Schema

Beim Schreiben heißt „vollständig“, dass Kennung, Zuordnung und Maße wie im Modell stehen, „teilweise“ steht für eine vereinfachte Form oder fehlende Einzelangaben. Beim Lesen heißt „vollständig“, dass Zuordnung, Lage und Maße ausgewertet werden, „teilweise“ umfasst nur die im Hinweis genannten Angaben.

<!-- Summen -->

| Schema | Richtung | vollständig | teilweise | nicht | nicht im Schema |
|---|---|---|---|---|---|
| IFC4 | Schreiben | 56 | 62 | 35 | 15 |
| IFC4 | Lesen | 60 | 74 | 19 | 15 |
| IFC4.3 | Schreiben | 57 | 62 | 46 | 3 |
| IFC4.3 | Lesen | 62 | 82 | 21 | 3 |

<!-- Ende Summen -->

## Modellinhalte beim Schreiben

<!-- Inhalte -->

| Modellinhalt | IFC4 | IFC4.3 | Folge |
|---|---|---|---|
| Horizontaler Kartenfaktor ungleich 1 | teilweise | vollständig | IfcMapConversion erlaubt nur einen gemeinsamen Faktor; der Bezug steht im Eigenschaftssatz KIONOV, das Modell bleibt lokal |
| Bauteile mit unauflösbarem Bezug | nicht | nicht | Fundament, Podesttreppe, Giebel, Stütze oder Träger ohne gültiges Geschoss; Bezug im Modell prüfen |
| Lokale Wandformen | teilweise | teilweise | Bogen, Neigung, Enddicke, Oberkante und schräge Laibung stehen im Körper; Wände mit veränderlicher Dicke ohne Schichtliste |
| Wände mit abweichender Schichtsumme | teilweise | teilweise | Schichten und Wanddicke stimmen nicht überein; die Wand wird ohne Schichten geschrieben |
| Bauteile mit Typ ohne Typobjekt | nicht | nicht | Nur Wandtypen mit gemeinsamem Aufbau und Fensterfamilien ergeben ein IFC-Typobjekt; Maße bleiben am Bauteil |
| Wände mit lokaler Abweichung vom Typ | teilweise | teilweise | Der Typ steht als Eigenschaft an der Wand, nicht als Typbezug |
| Ausstattung von Türen und Fenstern | nicht | nicht | Teilung und Verschattung fehlen; Öffnung, Rahmen, Blatt, Torschienen sowie Beschlag, Schließung und Schutz mit Quelle werden geschrieben |
| Türübergänge und Schwellen | nicht | nicht | Profile fehlen |
| Mehrschichtige Decken | teilweise | teilweise | Rohplatte und Bodenaufbau werden als je ein Körper geschrieben, ohne Schichten, Gefälle und Schichtränder |
| Holzbalkendecken | teilweise | teilweise | Balken und Beplankung werden als eine Platte geschrieben |
| Teilgeschosse, Lufträume und Rücksprünge | nicht | nicht | Die Geschossplatte bleibt ungeteilt |
| Rampen, Schächte und Aufzüge | teilweise | teilweise | Rampe, Schachtwände, Schachtgrube, Kabine am untersten Halt und Öffnungen der Geschossplatten werden geschrieben; Aufzugtüren und Öffnungen mehrschichtiger Decken fehlen |
| Balkone, Loggien und Terrassen | teilweise | teilweise | Platte mit Gefälle, Abdichtung, Belag, thermische Trennung und Geländer werden geschrieben; Rinnen, Abläufe und Lagen ohne Dicke fehlen |
| Raum- und Geschosstypen | teilweise | teilweise | Typ und Vorkommen werden als Gruppen ihrer Bauteile geschrieben, Netzpunkte stehen nur in ihrer Anlage |
| Häuser und Gebäudefugen | vollständig | vollständig | Je Haus ein IfcBuilding, je Fuge ein Körper am Grundstück |
| Hallen und Tiefgaragen | teilweise | teilweise | Wände, Dach und Platten, Stellplätze und Fahrgassen werden geschrieben; Profilform, Schichten und Fugenprofile fehlen |
| Leitungen und Schächte im Außenbereich | teilweise | teilweise | Leitungen mit Durchmesser und Höhe und vollständige Schächte werden als Körper geschrieben; Abschnitte ohne bekannte Tiefe, Ortungen und Vorgaben fehlen |
| Wartungsbereiche | nicht | nicht | Freizuhaltende Räume, Mindestabstände und Ausnahmen der Kollisionsprüfung fehlen |
| Durchbrüche für Leitungen | nicht | nicht | Öffnungen in Wänden, Geschossplatten und Trägern samt Anfrage und Zustimmung fehlen, das Bauteil ist dort geschlossen |
| Kellerabdichtung, Drainage und Lichtschächte | teilweise | teilweise | Körper, Flächen und Angaben werden geschrieben; Überlappungen, Befestigung und die Eignung für die Wassereinwirkung fehlen |
| Schornsteine und Feuerstätten | teilweise | teilweise | Zug mit Schalen, Reinigungsöffnung, Rauchrohr und Öffnungen in Geschossplatten, Dachplatte und Dach werden geschrieben; Öffnungen mehrschichtiger Decken und Formstücke fehlen |
| Fußbodenheizung | nicht | nicht | Rohre, Kreise und Verteiler fehlen |
| Treppenformen | teilweise | teilweise | Geschosstreppen mit eigener Form werden als gerader Lauf geschrieben |
| Innenausbau | teilweise | teilweise | Schichten als eigene Körper, Feldraster und Revisionsöffnungen als Anzahl, Fensterlaibungen fehlen |
| Podeste, Dachausbau und Dachschichten | nicht | nicht | Die Dachflächen selbst werden geschrieben |
| Gründach | teilweise | teilweise | Schichten, Kies und Randteile als eigene Körper, Durchdringungen und Quellen fehlen |
| Dachrinnen, Fallrohre und Attikaabdeckung | nicht | nicht | Rinne, Fallrohr und Attikakrone fehlen, Dach und Wände werden geschrieben |
| Fußpfette und Traufbrett | teilweise | teilweise | Je gerader Traufe ein Körper mit Querschnitt; die Kerve im Sparren und Hölzer ohne vollständige Maße fehlen |
| Solaranlagen | teilweise | teilweise | Gültige Module mit Kennwerten; Unterkonstruktion und ungültige Module fehlen |
| Dachfenster, Lichtkuppeln und Durchdringungen | teilweise | teilweise | Öffnung, einfacher Körper und Angaben werden geschrieben; Flügel, Eindeckrahmen und ungültige Einbauten fehlen |
| Vordächer und Wintergärten | teilweise | teilweise | Dachkörper mit Sprossen und Angaben als Dach; Lüftungsflügel ohne Öffnung, Rinnen und Fallrohre nur als Angabe |
| Absturzsicherung und Schneefang | nicht | nicht | Anschlagpunkte, Seile, Geländer, Wege und Schneefänge fehlen |
| Offene Bauteile aus IFC | teilweise | teilweise | Unverändert mit Originalkörper, Kennung und externen Angaben; im Zielschema unbekannte Klassen als IFCBUILDINGELEMENTPROXY |
| Nutzungseinheiten | teilweise | teilweise | IfcZone mit innenliegenden Räumen und Flächen; Balkone als Summe, Einstufungen und eigene Rechenregeln fehlen |
| Thermische Zonen | nicht | nicht | Zonen, Sollwerte und innere Lasten fehlen, die Räume werden geschrieben |
| Wärmebrücken | nicht | nicht | Kennwerte und pauschaler Zuschlag fehlen |
| Gefälledämmung und Notentwässerung | nicht | nicht | Dachkörper mit gleichmäßiger Dicke, Notwege fehlen |
| Bestandsbefund und Schäden | nicht | nicht | Befundangaben fehlen, die Wände werden geschrieben |
| Umbauphasen | nicht | nicht | Bestand, Abbruch und Neubau werden nicht unterschieden |
| Gelände und Grundstück | nicht | nicht | IfcSite bleibt ohne Form |
| Freianlagen | teilweise | teilweise | Beläge, Pflanzflächen, Mauern, Zäune, Tore, Bäume, Leuchten und Ausstattung als eigene Körper; Schichten nur als Eigenschaft, Entfallendes und Wege ohne Aufbau fehlen |
| Projektgliederung | nicht | nicht | Eigene Gliederung und Zuordnungen fehlen |
| Bindungen an Achsen | nicht | nicht | Achsen und Bauteile werden geschrieben, ihre Verknüpfung nicht |
| Profilskizzen ohne Körper | nicht | nicht | Nur fertige Profilkörper werden geschrieben |
| Technikstrecken im früheren Format | nicht | nicht | Nur das Leitungsnetz wird geschrieben |
| Linien, Kreise und Maße | nicht | nicht | Zeichnungsinhalte stehen in den Plänen |
| Texte | nicht | nicht | Zeichnungsinhalte stehen in den Plänen |

<!-- Ende Inhalte -->

## Klassen

<!-- Klassen -->

### Projekt und Raumstruktur

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCPROJECT | vollständig | vollständig | vollständig | vollständig | OwnerHistory bleibt leer, sie ist in beiden Schemata freigestellt |
| IFCSITE | teilweise | teilweise | teilweise | teilweise | Breite, Länge und Höhe werden beim Lesen angezeigt, aber nicht geschrieben; Gelände fehlt |
| IFCBUILDING | teilweise | teilweise | teilweise | teilweise | Adresse und Höhenbezug des Gebäudes fehlen |
| IFCBUILDINGSTOREY | vollständig | vollständig | vollständig | vollständig | Höhe als Elevation und Platzierung |
| IFCSPACE | vollständig | vollständig | vollständig | vollständig | Innenliegende Räume, Stellplätze und Fahrgassen; Raumgrenzen siehe IFCRELSPACEBOUNDARY |
| IFCSPATIALZONE | nicht | teilweise | nicht | teilweise | Nur in der Raumstruktur gelistet |
| IFCZONE | teilweise | nicht | teilweise | nicht | Nutzungseinheit mit ihren Räumen und Flächen; Freiflächen als Summe, Rechenregel als Name |
| IFCFACILITY | nicht im Schema | nicht im Schema | nicht | teilweise | Nur in der Raumstruktur gelistet |
| IFCFACILITYPART | nicht im Schema | nicht im Schema | nicht | teilweise | Nur in der Raumstruktur gelistet |
| IFCBRIDGE | nicht im Schema | nicht im Schema | nicht | teilweise | Nur in der Raumstruktur gelistet |
| IFCROAD | nicht im Schema | nicht im Schema | nicht | teilweise | Nur in der Raumstruktur gelistet |
| IFCRAILWAY | nicht im Schema | nicht im Schema | nicht | teilweise | Nur in der Raumstruktur gelistet |

### Bauteile

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCWALL | vollständig | vollständig | vollständig | vollständig | Körper mit Öffnungen; lokale Wandformen als Flächenmodell, siehe Modellinhalte |
| IFCWALLSTANDARDCASE | nicht | teilweise | nicht | teilweise | Nur in Fremddateien; kein eigener Prüffall |
| IFCWALLELEMENTEDCASE | nicht | teilweise | nicht im Schema | nicht im Schema | Nur in Fremddateien; kein eigener Prüffall |
| IFCOPENINGELEMENT | vollständig | vollständig | vollständig | vollständig | Mit Bezug auf Wand, Dach oder Geschossplatte, Füllung in Wand und Dach |
| IFCWINDOW | teilweise | vollständig | teilweise | vollständig | Rahmen und Glas als einfache Körper |
| IFCDOOR | teilweise | vollständig | teilweise | vollständig | Rahmen und Blatt als einfache Körper |
| IFCSLAB | vollständig | vollständig | vollständig | vollständig | Rohplatte, Dachplatte, Balkone und freie Platten |
| IFCROOF | vollständig | vollständig | vollständig | vollständig | Flachdach als Zusammenstellung, geneigtes Dach mit eigenem Körper |
| IFCCOVERING | teilweise | vollständig | teilweise | vollständig | Bodenaufbau als ein Körper, Schichtdicken als Eigenschaft; Innenausbau, Gründach und Balkon je Schicht; Kellerabdichtung und Schutzschicht |
| IFCSTAIR | teilweise | vollständig | teilweise | vollständig | Gerade Läufe und Podesttreppen; andere Formen siehe Modellinhalte |
| IFCSTAIRFLIGHT | teilweise | vollständig | teilweise | vollständig | Gerader Lauf mit Stufen und Wangen |
| IFCRAILING | vollständig | vollständig | vollständig | vollständig | Geländer der Podesttreppen, Rampen und Balkone |
| IFCFOOTING | vollständig | vollständig | vollständig | vollständig | Streifen- und Einzelfundament mit Abtreppung |
| IFCCOLUMN | vollständig | vollständig | vollständig | vollständig | Trianguliert mit Querschnitt als Eigenschaft; aus IFC übernommene als gezogenes Profil |
| IFCBEAM | vollständig | vollständig | vollständig | vollständig | Trianguliert mit Querschnitt als Eigenschaft; aus IFC übernommene als gezogenes Profil |
| IFCBUILDINGELEMENTPROXY | vollständig | vollständig | vollständig | vollständig | Freie Profilkörper, Netzpunkte, Lichtschächte und Durchdringungen ohne eigene Klasse |
| IFCFURNISHINGELEMENT | teilweise | vollständig | teilweise | vollständig | Möbel ohne die genauere Klasse IFCFURNITURE |
| IFCFURNITURE | nicht | teilweise | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCCURTAINWALL | nicht | teilweise | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCMEMBER | vollständig | teilweise | vollständig | teilweise | Fußpfette und Traufbrett trianguliert, Querschnitt als Eigenschaft; beim Lesen kein eigener Prüffall |
| IFCPLATE | teilweise | teilweise | teilweise | teilweise | Bekleidung einer Halle, je Platte ein Bauteil; Profilform und Schichten fehlen |
| IFCPILE | nicht | teilweise | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCRAMP | teilweise | teilweise | teilweise | teilweise | Zusammenstellung aus Läufen, Podesten und Geländer; Bauart nur bei höchstens zwei Läufen |
| IFCRAMPFLIGHT | teilweise | teilweise | teilweise | teilweise | Trianguliert, je Lauf ein Bauteil |
| IFCTRANSPORTELEMENT | teilweise | teilweise | teilweise | teilweise | Aufzugkabine am untersten Halt; Türen, Antrieb und Schienen fehlen |
| IFCCHIMNEY | teilweise | teilweise | teilweise | teilweise | Schornstein als durchgehender Körper je Schale, Kamin ohne Zug als einfacher Körper ab Dachunterseite; Formstücke und Abdeckung fehlen |
| IFCGEOGRAPHICELEMENT | teilweise | teilweise | teilweise | teilweise | Pflanzfläche, Rasen und Baum mit ObjectType; das Gelände steht in der eigenen Ausgabe des Lageplans |
| IFCREINFORCINGBAR | nicht | teilweise | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCELEMENTASSEMBLY | nicht | teilweise | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCBUILTELEMENT | nicht im Schema | nicht im Schema | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCCOURSE | nicht im Schema | nicht im Schema | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCPAVEMENT | nicht im Schema | nicht im Schema | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCEARTHWORKSFILL | nicht im Schema | nicht im Schema | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |

### Technik

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCDISTRIBUTIONSYSTEM | vollständig | vollständig | vollständig | vollständig | Anlage je Strang mit ihren Bauteilen |
| IFCDUCTSEGMENT | teilweise | vollständig | teilweise | vollständig | Körper, Anlage und Eigenschaften; Anschlüsse (Ports) fehlen |
| IFCPIPESEGMENT | teilweise | vollständig | teilweise | vollständig | Körper, Anlage und Eigenschaften; Anschlüsse (Ports) fehlen |
| IFCCABLECARRIERSEGMENT | teilweise | vollständig | teilweise | vollständig | Körper, Anlage und Eigenschaften; Anschlüsse (Ports) fehlen |
| IFCCABLESEGMENT | teilweise | teilweise | teilweise | teilweise | Leitung im Außenbereich, trianguliert; Anschlüsse (Ports) fehlen |
| IFCDISTRIBUTIONCHAMBERELEMENT | teilweise | teilweise | teilweise | teilweise | Schacht im Außenbereich als einfacher Körper; Gerinne und Abdeckung fehlen |
| IFCDUCTFITTING | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCPIPEFITTING | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCCABLECARRIERFITTING | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCAIRTERMINAL | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCLIGHTFIXTURE | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCSOLARDEVICE | teilweise | vollständig | teilweise | vollständig | Modul oder Kollektor in Lage und Größe; Anschlüsse (Ports) fehlen |
| IFCOUTLET | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCSWITCHINGDEVICE | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCELECTRICDISTRIBUTIONBOARD | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCSANITARYTERMINAL | teilweise | vollständig | teilweise | vollständig | Symbolkörper statt Herstellerform; Anschlüsse (Ports) fehlen |
| IFCDISTRIBUTIONPORT | nicht | nicht | nicht | nicht | Strecken nennen ihre Netzpunkte nur als Eigenschaft |

### Typen

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCWALLTYPE | teilweise | vollständig | teilweise | vollständig | Nur Typen mit gemeinsamem Wandaufbau und Wände ohne lokale Abweichung |
| IFCWINDOWTYPE | teilweise | vollständig | teilweise | vollständig | Nur Fenster aus einer Fensterfamilie |
| IFCDOORTYPE | nicht | teilweise | nicht | teilweise | Typbezug und Name gelesen; Typgeometrie und Typeigenschaften nicht |
| IFCCOLUMNTYPE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen ohne Typgeometrie |
| IFCBEAMTYPE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen ohne Typgeometrie |
| IFCPIPESEGMENTTYPE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen ohne Typgeometrie |
| IFCDUCTSEGMENTTYPE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen ohne Typgeometrie |
| IFCSLABTYPE | nicht | teilweise | nicht | teilweise | Typbezug und Name gelesen; Typgeometrie und Typeigenschaften nicht |
| IFCWINDOWSTYLE | nicht | teilweise | nicht im Schema | nicht im Schema | Typbezug und Name gelesen; Typgeometrie und Typeigenschaften nicht |
| IFCDOORSTYLE | nicht | teilweise | nicht im Schema | nicht im Schema | Typbezug und Name gelesen; Typgeometrie und Typeigenschaften nicht |

### Beziehungen

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCRELAGGREGATES | vollständig | vollständig | vollständig | vollständig | Projekt, Gebäude, Geschosse, Räume, Dach und Treppe |
| IFCRELNESTS | nicht | vollständig | nicht | vollständig | Wie eine Zusammenstellung gelesen |
| IFCRELCONTAINEDINSPATIALSTRUCTURE | vollständig | vollständig | vollständig | vollständig | Geschosszuordnung |
| IFCRELREFERENCEDINSPATIALSTRUCTURE | nicht | nicht | nicht | nicht | Weitere Geschossbezüge mehrgeschossiger Bauteile fehlen |
| IFCRELVOIDSELEMENT | vollständig | vollständig | vollständig | vollständig | Bauteil und Öffnung |
| IFCRELFILLSELEMENT | vollständig | vollständig | vollständig | vollständig | Öffnung und Fenster oder Tür |
| IFCRELDEFINESBYTYPE | vollständig | vollständig | vollständig | vollständig | Bauteile und Typ über ihre GlobalIds |
| IFCRELDEFINESBYPROPERTIES | vollständig | teilweise | vollständig | teilweise | Lesen im Modellvergleich und beim Übernehmen einzelner Bauteile |
| IFCRELASSIGNSTOGROUP | vollständig | vollständig | vollständig | vollständig | Anlagenzuordnung, Raum- und Geschosstypen |
| IFCGROUP | vollständig | nicht | vollständig | nicht | Raum- und Geschosstypen mit ihren Vorkommen, beim Lesen nicht als Typ übernommen |
| IFCRELASSOCIATESMATERIAL | vollständig | teilweise | vollständig | teilweise | Lesen beim Übernehmen einzelner Bauteile |
| IFCRELASSOCIATESCLASSIFICATION | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen |
| IFCRELASSOCIATESDOCUMENT | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen; eigene Dokumentverweise fehlen |
| IFCRELSPACEBOUNDARY | teilweise | nicht | teilweise | nicht | Raum und Wand ohne Grenzfläche |
| IFCRELCONNECTSPATHELEMENTS | nicht | nicht | nicht | nicht | Wandanschlüsse fehlen |
| IFCRELCONNECTSPORTS | nicht | nicht | nicht | nicht | Siehe IFCDISTRIBUTIONPORT |
| IFCRELSERVICESBUILDINGS | nicht | nicht | nicht | nicht | Versorgungsbereich einer Anlage fehlt |
| IFCRELDECLARES | nicht | nicht | nicht | nicht | Projektdeklarationen werden nur gezählt |

### Eigenschaften und Baustoffe

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCPROPERTYSET | vollständig | teilweise | vollständig | teilweise | Eigenschaftssatz KIONOV, fremde Sätze extern an übernommenen Bauteilen; Lesen im Modellvergleich und beim Übernehmen |
| IFCPROPERTYSINGLEVALUE | vollständig | teilweise | vollständig | teilweise | Lesen im Modellvergleich, beim Übernehmen von Bauteilen und für den KIONOV-Kartenbezug |
| IFCPROPERTYENUMERATEDVALUE | teilweise | teilweise | teilweise | teilweise | Nur extern an übernommenen Bauteilen |
| IFCPROPERTYBOUNDEDVALUE | teilweise | teilweise | teilweise | teilweise | Nur extern an übernommenen Bauteilen |
| IFCPROPERTYLISTVALUE | teilweise | teilweise | teilweise | teilweise | Nur extern an übernommenen Bauteilen |
| IFCELEMENTQUANTITY | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen; eigene Mengen stehen im Satz KIONOV |
| IFCQUANTITYLENGTH | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen |
| IFCQUANTITYAREA | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen |
| IFCQUANTITYVOLUME | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen |
| IFCQUANTITYCOUNT | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen |
| IFCQUANTITYWEIGHT | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen mit unveränderten Maßen |
| IFCMATERIAL | vollständig | teilweise | vollständig | teilweise | Lesen beim Übernehmen einzelner Bauteile; Unbekanntes bleibt extern oder offen |
| IFCMATERIALLAYER | vollständig | teilweise | vollständig | teilweise | Lesen beim Übernehmen einzelner Bauteile; Unbekanntes bleibt extern oder offen |
| IFCMATERIALLAYERSET | vollständig | teilweise | vollständig | teilweise | Lesen beim Übernehmen einzelner Bauteile; Unbekanntes bleibt extern oder offen |
| IFCMATERIALLAYERSETUSAGE | vollständig | teilweise | vollständig | teilweise | Lesen beim Übernehmen einzelner Bauteile; Unbekanntes bleibt extern oder offen |
| IFCMATERIALCONSTITUENTSET | teilweise | teilweise | teilweise | teilweise | Nur extern an übernommenen Bauteilen |
| IFCMATERIALPROFILESET | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Stäben mit unverändertem Querschnitt |
| IFCMATERIALPROFILE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Stäben mit unverändertem Querschnitt |
| IFCMATERIALPROPERTIES | nicht | nicht | nicht | nicht | Stoffkennwerte werden nicht ausgetauscht |
| IFCCLASSIFICATIONREFERENCE | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen |
| IFCCLASSIFICATION | teilweise | teilweise | teilweise | teilweise | Extern an übernommenen Bauteilen; eigene Klassifikationen fehlen |

### Georeferenz

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCGEOMETRICREPRESENTATIONCONTEXT | vollständig | vollständig | vollständig | vollständig | Geografischer Norden als TrueNorth, sofern die Nordabweichung bekannt ist |
| IFCGEOMETRICREPRESENTATIONSUBCONTEXT | vollständig | teilweise | vollständig | teilweise | Beim Lesen zählt nur die Darstellung Body |
| IFCPROJECTEDCRS | teilweise | vollständig | teilweise | vollständig | Geschrieben werden Name, Höhenbezug und Einheit; Datum, Abbildung und Zone bleiben leer |
| IFCMAPCONVERSION | vollständig | vollständig | vollständig | vollständig | Bei horizontalem Faktor 1; andere Faktoren siehe IFCMAPCONVERSIONSCALED |
| IFCMAPCONVERSIONSCALED | nicht im Schema | nicht im Schema | vollständig | vollständig | Horizontaler Faktor ungleich 1; in IFC4 steht der Bezug nur im Satz KIONOV |
| IFCRIGIDOPERATION | nicht im Schema | nicht im Schema | nicht | vollständig | Verschiebung ohne Drehung und Faktor |
| IFCGEOGRAPHICCRS | nicht im Schema | nicht im Schema | nicht | teilweise | Name und Bezug angezeigt, keine Umrechnung von Winkelkoordinaten |
| IFCWELLKNOWNTEXT | nicht im Schema | nicht im Schema | nicht | nicht | WKT-Beschreibung des Bezugssystems wird nicht ausgewertet |
| IFCALIGNMENT | nicht im Schema | nicht im Schema | nicht | teilweise | Kennung, Lage und Zuordnung gelesen, Form über die Geometriebibliothek; kein eigener Prüffall |

### Einheiten

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCUNITASSIGNMENT | vollständig | vollständig | vollständig | vollständig | Einheiten des Projekts |
| IFCSIUNIT | vollständig | vollständig | vollständig | vollständig | Schreiben in m, m², m³ und rad |
| IFCCONVERSIONBASEDUNIT | nicht | vollständig | nicht | vollständig | Längen in Fuß, Zoll und Yard, Prüffall in IFC-08 |
| IFCMEASUREWITHUNIT | nicht | vollständig | nicht | vollständig | Umrechnungsfaktor |
| IFCDIMENSIONALEXPONENTS | nicht | nicht | nicht | nicht | Für Längen nicht nötig |
| IFCDERIVEDUNIT | nicht | teilweise | nicht | teilweise | Nur gelistet |
| IFCMONETARYUNIT | nicht | teilweise | nicht | teilweise | Nur gelistet |

### Lage und Form

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCLOCALPLACEMENT | vollständig | vollständig | vollständig | vollständig | Lage relativ zu Geschoss, Wand oder Öffnung |
| IFCGRIDPLACEMENT | nicht | nicht | nicht | nicht | Wird je Bauteil als nicht unterstützt genannt |
| IFCLINEARPLACEMENT | nicht im Schema | nicht im Schema | nicht | nicht | Wird je Bauteil als nicht unterstützt genannt |
| IFCAXIS2PLACEMENT3D | vollständig | vollständig | vollständig | vollständig | Ursprung und Achsen |
| IFCAXIS2PLACEMENT2D | teilweise | teilweise | teilweise | teilweise | Nur im Originalkörper übernommener Bauteile; Form über die Geometriebibliothek |
| IFCCARTESIANPOINT | vollständig | vollständig | vollständig | vollständig | Koordinaten in Metern |
| IFCDIRECTION | vollständig | vollständig | vollständig | vollständig | Richtungen |
| IFCPOLYLINE | vollständig | vollständig | vollständig | vollständig | Umrisse, Wandachse und Achslinien |
| IFCINDEXEDPOLYCURVE | vollständig | teilweise | vollständig | teilweise | Querschnitt des Tonnendachs mit Kreisbögen; Form über die Geometriebibliothek |
| IFCCARTESIANPOINTLIST2D | vollständig | teilweise | vollständig | teilweise | Querschnitt des Tonnendachs mit Kreisbögen; Form über die Geometriebibliothek |
| IFCGEOMETRICCURVESET | vollständig | nicht | vollständig | nicht | Achslinien des Achsrasters |
| IFCPRODUCTDEFINITIONSHAPE | vollständig | vollständig | vollständig | vollständig | Darstellungen eines Bauteils |
| IFCSHAPEREPRESENTATION | vollständig | teilweise | vollständig | teilweise | Body wird ausgewertet, Axis und weitere Darstellungen nicht |
| IFCEXTRUDEDAREASOLID | vollständig | vollständig | vollständig | vollständig | Gerade Körper |
| IFCRECTANGLEPROFILEDEF | vollständig | vollständig | vollständig | vollständig | Rechteck |
| IFCARBITRARYCLOSEDPROFILEDEF | vollständig | vollständig | vollständig | vollständig | Freier Umriss |
| IFCARBITRARYPROFILEDEFWITHVOIDS | vollständig | vollständig | vollständig | vollständig | Freier Umriss mit Aussparung |
| IFCTRIANGULATEDFACESET | vollständig | vollständig | vollständig | vollständig | Dreiecksnetz |
| IFCCARTESIANPOINTLIST3D | vollständig | vollständig | vollständig | vollständig | In IFC4.3 mit dem zusätzlichen, freigestellten Attribut TagList |
| IFCCIRCLEPROFILEDEF | teilweise | teilweise | teilweise | teilweise | Runde Stäbe und Leitungen aus IFC; Form über die Geometriebibliothek |
| IFCCIRCLEHOLLOWPROFILEDEF | teilweise | teilweise | teilweise | teilweise | Rohre aus IFC mit unverändertem Durchmesser; Form über die Geometriebibliothek |
| IFCISHAPEPROFILEDEF | teilweise | teilweise | teilweise | teilweise | I-Profile aus IFC; Form über die Geometriebibliothek |
| IFCMAPPEDITEM | teilweise | teilweise | teilweise | teilweise | Originalkörper übernommener Geräte und offener Bauteile; Form über die Geometriebibliothek |
| IFCREPRESENTATIONMAP | teilweise | teilweise | teilweise | teilweise | Originalkörper übernommener Geräte und offener Bauteile; Form über die Geometriebibliothek |
| IFCCARTESIANTRANSFORMATIONOPERATOR3D | teilweise | teilweise | teilweise | teilweise | Maßstab eines Originalkörpers in Metern; Form über die Geometriebibliothek |
| IFCPOLYGONALFACESET | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCFACETEDBREP | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCADVANCEDBREP | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCBOOLEANRESULT | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCBOOLEANCLIPPINGRESULT | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCREVOLVEDAREASOLID | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |
| IFCSWEPTDISKSOLID | nicht | teilweise | nicht | teilweise | Form über die Geometriebibliothek; kein eigener Prüffall |

### Darstellung und Verwaltung

| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |
|---|---|---|---|---|---|
| IFCSTYLEDITEM | vollständig | nicht | vollständig | nicht | Die Referenzansicht färbt nach Bauteilklasse, nicht nach der Datei |
| IFCSURFACESTYLE | vollständig | nicht | vollständig | nicht | Die Referenzansicht färbt nach Bauteilklasse, nicht nach der Datei |
| IFCSURFACESTYLESHADING | vollständig | nicht | vollständig | nicht | Die Referenzansicht färbt nach Bauteilklasse, nicht nach der Datei |
| IFCCOLOURRGB | vollständig | nicht | vollständig | nicht | Die Referenzansicht färbt nach Bauteilklasse, nicht nach der Datei |
| IFCPRESENTATIONLAYERASSIGNMENT | nicht | nicht | nicht | nicht | Layer werden nicht ausgetauscht |
| IFCANNOTATION | teilweise | teilweise | teilweise | teilweise | Absteckpunkte in der eigenen Ausgabe des Lageplans; beim Lesen nur gelistet, Texte und Maße gehören zu den Plänen |
| IFCGRID | vollständig | teilweise | vollständig | teilweise | Achsraster am Gebäude mit Namen, Lage und Länge der Achsen; beim Lesen nur gerade, rechtwinklige Raster |
| IFCGRIDAXIS | vollständig | teilweise | vollständig | teilweise | Achse mit Bezeichnung; beim Lesen nur gerade |
| IFCOWNERHISTORY | nicht | nicht | nicht | nicht | Autor und Datum stehen im Dateikopf und im Satz KIONOV |

<!-- Ende Klassen -->
