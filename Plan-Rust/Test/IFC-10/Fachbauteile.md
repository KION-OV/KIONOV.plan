# IFC-10 · Bearbeitbare Fachbauteile

**Stand 29. Dezember 2026:** Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Prüfbilder der Fenster sind noch nicht aufgenommen.

## Umfang

Unter **IFC überlagern → Bauteile** werden Bauteile einer geöffneten IFC-Datei zu eigenen Bauteilen:

| In der Datei | In PLAN |
|---|---|
| `IfcWall` mit rechteckigem Grundriss, Fenstern und Türen | Wand mit Schichten, Fenster und Türen |
| `IfcColumn`, `IfcBeam` mit Rechteck, Kreis, HEA oder HEB | Stütze, Träger |
| `IfcPipeSegment`, `IfcDuctSegment`, `IfcCableCarrierSegment` | Strecke im Leitungsnetz |
| Auslass, Sanitärobjekt, Leuchte, Steckdose, Schalter, Verteiler, Heizkörper, Bogen, Abzweig | Gerät oder Formstück im Leitungsnetz |

Gelesen werden IFC4 und IFC4.3. Andere Schemata bleiben Referenz. Lage und Drehung kommen aus der Verortung der Quelle. Der Fußboden des Geschosses muss auf 1 mm zu einem Geschoss in PLAN passen.

Dialog und KI-Agent senden denselben Auftrag (`src/ifc_fach/auftrag.rs`) mit den Vorgängen Übernehmen, Zuordnen und Entfernen. Jeder ist ein Rücknahmeschritt. Der Verweis auf die Datei kommt im selben Schritt ins Projekt.

## Nichts wird geraten

- Ein **Baustoff** gilt nur bei genau gleichem Namen oder Schlüssel, ein **I-Profil** nur bei vier passenden Maßen auf 0,1 mm.
- Eine **Leitungsart** kommt aus dem Strangnamen von PLAN („Zuluft 01“) oder aus einem eindeutigen Typ wie `DOMESTICCOLDWATER`. `VENTILATION` sagt nicht, ob Zu- oder Abluft gemeint ist, und bleibt offen.
- Alles Unklare wird ein **offenes Bauteil** mit Grund. Es behält Kennung, Lage, Körper und Angaben und geht beim Export wieder hinaus. Mit einer Zuordnung wird es zum eigenen Bauteil.
- Eine Wand, die PLAN nur verfälscht wiedergeben könnte, wird nicht übernommen und bleibt Referenz. Dasselbe gilt für Bauteile mit Öffnungen außerhalb von Wänden.

## Was mit jeder Eigenschaft geschieht

Die Seite „Übersicht“ nennt je Bauteil und Eigenschaft den Stand und lässt sich als CSV sichern. Sie folgt dem aktuellen Modell.

| Eigenschaft | Stand | Bedingung |
|---|---|---|
| GlobalId | übernommen | Auch nach Änderungen gleich |
| Lage, Maße, Schichtdicken, Querschnitt | übernommen | |
| Baustoff eines Stabs | übernommen | Abweichender Name der Datei extern. Nach einem Wechsel in PLAN verloren |
| Schichten mit bekanntem Baustoff | übernommen | Name der Schicht und des Aufbaus extern |
| Schichtaufbau mit unbekanntem Baustoff | extern | Verloren, sobald sich Dicke oder Aufbau ändert |
| Name, Beschreibung, Objekttyp, Kennzeichen, vordefinierter Typ | extern | Gerätename übernommen. Objekttyp und Bauteiltyp verloren, wenn PLAN einen eigenen Typ vergibt |
| Eigenschaftssätze, Klassifikation, Dokument | extern | |
| Mengen | extern | Nach einer Maßänderung verloren, PLAN schreibt eigene |
| Wandstärke eines Rohrs, Profilname, Ausrundung | extern | Nach einer Änderung des Querschnitts verloren |
| Anlage | übernommen als Strang | Name, Langname und Typ der Datei extern |
| Körper eines Geräts | extern | PLAN zeichnet ein Symbol |
| Fließrichtung | offen | Die Datei nennt nur Anfang und Ende |
| Farbe, Layer, Bearbeitungsvermerk, Ports, Typgeometrie, Baugruppe | verloren | Mit Grund in der Übersicht |
| Teilung und Anschlag von Fenster und Tür | verloren | PLAN zeichnet Rahmen und Flügel selbst |

Externe Angaben rechnet der Leser in Meter um oder versieht sie mit ihrer Einheit. 35 mm Betondeckung bleiben 35 mm, obwohl der Export Meter nennt.

## Export

Übernommene Bauteile behalten GlobalId, Name, Kennzeichen und vordefinierten Typ. Rechteck, Kreis und I-Profil werden als gezogenes Profil geschrieben, unveränderte Rohre als Kreisring. Ändert sich der Durchmesser, ist die Wandstärke unbekannt und das Rohr wird ein Vollkreis. In PLAN gezeichnete Stäbe und Leitungen werden wie bisher geschrieben.

## Prüffälle

Prüfdatei ist [Fachbauteile-mm.ifc](Fachbauteile-mm.ifc), von Hand geschrieben und synthetisch. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und wurden vor dem ersten Lauf gerechnet.

| Test | Prüft |
|---|---|
| `bauteile_stimmen_mit_der_handrechnung` | Lage, Maße und Mengen nach dem Einlesen |
| `unklares_bleibt_offen_und_nennt_den_grund` | IPE 200 mit S355, „RLT 1“ und Pumpe offen, danach zwei zugeordnet |
| `aendern_schreiben_und_erneut_lesen` | Wand, Stütze und Rohr geändert, in IFC4 und IFC4.3 geschrieben und in ein zweites Projekt gelesen |
| `externe_angaben_gehen_unveraendert_hinaus` | Jede GlobalId genau einmal, externe Angaben und Körper gleich |
| `uebersicht_nennt_jede_eigenschaft` | Stand je Eigenschaft vor und nach einer Änderung, CSV |
| `geloeschte_und_doppelte_bauteile` | Zweites Übernehmen gesperrt, nach dem Löschen wieder möglich |
| `fremde_schemata_und_geschosse_bleiben_referenz` | IFC2X3, unpassendes Geschoss, Drehung um 90° |
| `aeltere_projekte_und_speichern` | Projekte ohne das neue Feld |
| `agent_ordnet_offene_bauteile_zu`, `agent_bekommt_die_uebersicht_als_auskunft` | Gemeinsamer Ablauf der Fachaufträge |
| `auswahl_im_dialog_ist_ein_schritt`, `verschobene_lage_prueft_neu_und_wand_bleibt_einmalig` | Dialog, Rücknahme, Quelle für den KI-Agenten |
| `jedes_bild_laesst_sich_herstellen` | Vier Prüfbilder `Fachbauteile-…` |

Die [Tabellen in IFC-09](../IFC-09/Schemata.md) sind an den neuen Umfang angepasst.

## Grenzen

- Offene Bauteile erscheinen weder im Grundriss noch in der 3D-Ansicht, nur in der Liste und im Export. Ändert sich die Geschosshöhe, behalten sie ihre Lage und lassen sich nicht mehr zuordnen.
- Leitungen verbinden sich, wenn ihre Enden auf 1 mm zusammenfallen. Reicht ein Formstück zwischen zwei Strecken, bleiben die Strecken getrennt.
- Runde Leitungen rechnet und zeichnet PLAN mit Breite und Höhe.
- Nicht übernommen werden Rohrprofile als Stützen, geneigte Stützen, gebogene oder geneigte Wände, freie Öffnungen und Wände, deren Fuß nicht auf dem Fußboden steht.
- Beziehungen (`IfcRel…`) erhalten neue GlobalIds. Bauteile, Typen, Eigenschaftssätze und Anlagen behalten ihre.
- Kennt das Zielschema eine Klasse nicht, wird ein offenes Bauteil als `IfcBuildingElementProxy` mit dem Klassennamen als Objekttyp geschrieben. Passt sein Körper nicht zum Schema, bricht der Export mit einer Meldung ab.
- Ein Auftrag umfasst höchstens 500 Bauteile.
- Fremde Modelle ausrichten und Revisionen vergleichen bleibt Aufgabe von KIONOV.coordinate.

## Offener Prüfstand

- Tests ausführen und die vier Prüfbilder aufnehmen.
- Eine exportierte Datei mit einem dritten Werkzeug gegenprüfen.
- Dateien aus mehreren Autorenprogrammen einlesen. Bisher gibt es nur die eigene Prüfdatei.
