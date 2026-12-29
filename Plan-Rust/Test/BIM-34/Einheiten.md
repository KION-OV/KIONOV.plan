# BIM-34 · Nutzungseinheiten und laufende Flächen

Stand 28. Dezember 2026

Räume lassen sich zu Wohnungen und anderen Nutzungseinheiten zusammenfassen, auch über mehrere Geschosse. Wohnfläche, Grundflächen und Rauminhalt folgen jeder Zeichenänderung ohne Klick. Die Ergebnisse sind Entwurfswerte und keine rechtsverbindliche Flächenberechnung.

## Prüfstand

Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.

## Umfang

- Einheit mit dauerhafter Kennung (NE-01), Nummer, Name, Nutzung und Lage. Ohne eigene Lage nennt das Programm die Geschosse.
- Räume bleiben im Raumbuch, Balkonplatten bei den Baukörpern. Die Einheit verweist auf ihre Schlüssel. Ein noch unbenannter Raum bekommt beim Zuordnen im selben Schritt einen Raumbucheintrag.
- Je Raum Flächenart und Wohnart. Das Programm schlägt beides aus dem Raumnamen vor, jede Einstufung ist änderbar.
- Je Geschoss und Gebäude: Brutto-Grundfläche, Konstruktions-Grundfläche, Netto-Raumfläche mit Nutzungs-, Technik- und Verkehrsfläche, Freiflächen und Brutto-Rauminhalt.
- Je Wohnung die Wohnfläche oder Konventionalfläche nach dem gewählten Profil. Fläche ohne Regel steht getrennt daneben.
- Farbiger Plan im Grundriss mit Nummer und Name, Liste je Einheit, Differenz zur letzten Änderung oder zu einem gemerkten Stand.
- Räume und Freiflächen lassen sich im Grundriss anklicken: Einheit wählen, „Im Plan wählen“, Raum anklicken. Ein zweiter Klick löst den Raum, Esc beendet. Die Wahl läuft nach einem Geschosswechsel und nach Strg+Z weiter.
- Farbiger Plan auch auf Planblatt, im Planbuch und im PDF, je Projekt einschaltbar. Das Blatt nennt je Einheit Name und Ergebnis, dazu Rechenregel und Stand. Ohne diese Einstellung bleiben die Blätter unverändert.
- Zwei Mengentabellen und in IFC je Einheit eine `IfcZone` mit ihren Räumen.
- Fachauftrag „Nutzungseinheiten und Flächen“ für den KI-Agenten. Er nutzt dieselbe Fachoperation wie das Fenster, jede Änderung ist mit Strg+Z rücknehmbar.

Einstieg: Suche „Nutzungseinheiten und Flächen“ oder die gleichnamige Zeile im Projektbrowser unter den Geschossen.

## Rechenregeln

Eine Regel nennt Wert, Beleg und Fundstelle. Mitgelieferte Profile sind unveränderlich. Eigene Profile entstehen als Kopie und verlangen Name, Quelle und Stand, jeder eigene Wert eine Fundstelle.

| Profil | Beleg | Was offen ist |
|---|---|---|
| Wohnflächenverordnung, in Kraft seit 1. Januar 2004 | [amtlicher Text](https://www.gesetze-im-internet.de/woflv/BJNR234610003.html) gelesen | Stellplatz und Arkade sind dort nicht genannt |
| DIN 277, Ausgabe 2021-08 | nur Darstellungen auf Fachseiten, Normtext nicht geprüft | Annahmen siehe unten |
| Südtirol, Dekret vom 15. Juli 1999, Nr. 42, Art. 2 | nur Auszüge, Fassung vom 17. Januar 2017, heutige Geltung offen | Schrägen, Stützen, Dachgärten, Schwimmbäder und sonstige Nebenräume haben keinen belegten Wert |

Annahmen zu DIN 277, im Fenster als offen gekennzeichnet:

- Die Treppenöffnung zählt im oberen Geschoss mit, ein Luftraum nicht.
- Schachtflächen stehen in der Konstruktions-Grundfläche.
- Flure in Wohnungen zählen zur Verkehrsfläche.
- Der Rauminhalt reicht von der Unterseite der untersten Geschossplatte bis zur Oberseite von Dach oder Dachplatte. Dachüberstände, Gründung und Balkone zählen nicht.

Weitere Annahmen bei Rücksprüngen: Die Terrasse zählt im zurückgesetzten Geschoss und reicht bis zur Außenkante der Wand darunter. Eine Brüstung ist nicht abgezogen. Der Rauminhalt darunter endet auf der Terrassenplatte.

Quellen zu Südtirol: [Lexbrowser](https://lexbrowser.provincia.bz.it/doc/20170117/de/dpgp-1999-42/dekret_des_landeshauptmanns_vom_15_juli_1999_nr_42.aspx?view=1) (Volltext war nicht abrufbar), [Rimmo](https://rimmo.it/de/flaechenberechnung-immobilien/), [Demanega](https://demanega.com/2025/04/24/wohnimmobilien-konventionalflaeche-bruttoflaeche-nettoflaeche-und-verkaufsflaeche/), [Vortrag zur Wohnbauförderung](https://slideplayer.org/slide/14806517/).

## Abnahmefall

[Prüfblatt](Pruefblatt.md), [Gegenrechnung](Gegenrechnung.py) und [Sollwerte](Sollwerte.csv) standen fest, bevor der Rechenkern geschrieben war. Kein Programmwert wurde zum Sollwert. Satteldachgaube, Rücksprung und zurückgesetztes Obergeschoss kamen später dazu. Ihre Handrechnung deckte auf, dass die Terrasse über einem Rücksprung dem falschen Geschoss zugerechnet war. Das ist behoben.

| Größe | Sollwert |
|---|---:|
| Wohnfläche A, B, C | 36,036 · 36,652 · 79,160 m² |
| Gebäude BGF, NRF, KGF | 320,320 · 271,758 · 48,562 m² |
| Gebäude BRI | 1.123,827 m³ |
| Trennwand 0,50 m nach Osten: A, B, C | +3,850 · −3,850 · 0 m² |
| Konventionalfläche C, belegter Teil und offen | 86,875 · 14,976 m² |
| Beispiel mit Garage, Keller und Balkon | 124 m² |
| Satteldachgaube: Wohnfläche C, BRI Dachgeschoss | 79,860 m² · 644,942 m³ |
| Rücksprung: Terrasse, Wohnfläche, BRI EG und OG | 6,773 · 71,111 m² · 258,705 · 238,514 m³ |
| Zurückgesetztes OG: NRF, BRI EG und OG | 45,590 m² · 266,667 · 165,408 m³ |

## Tests

Die Tests liegen in [`src/einheiten/tests.rs`](../../src/einheiten/tests.rs), [`bedientest.rs`](../../src/einheiten/bedientest.rs), [`drucktest.rs`](../../src/einheiten/drucktest.rs) und [`einheitenbild.rs`](../../src/fensterprobe/einheitenbild.rs).

- alle Räume, Geschosse und Einheiten gegen die Handrechnung, Grenze 0,002 m² und m³
- Trennwand versetzen, Differenz je Wohnung, Speichern, Rücknahme und erneutes Öffnen
- Schlepp- und Satteldachgaube, Rücksprung, zurückgesetztes Obergeschoss, Teilgeschoss, Luftraum und Stütze, offene Außenwand, verschwundener Raum
- offene Regeln, eigenes Profil, Höchstwert beim Balkonanteil, beschädigte Angaben
- Projekte ohne Einheiten bekommen kein neues Feld in der Datei
- Hand und KI-Agent mit demselben Ergebnis, Vorschlag, Ablehnung, Übernahme und Rücknahme
- Mengentabellen und IFC, Umbenennen mit Warmwasserangaben
- Bedienung mit echten Zeiger- und Tastatureingaben, auch die Wahl im Grundriss
- Planblatt und PDF mit Namen und Flächen, ohne Einstellung unverändert

## Grenzen

- **Abwasser.** Dort gibt es im heutigen Stand keine Nutzungseinheiten. Vorhanden sind sie beim Warmwasser unter ihrem Namen. Das Warmwasser bietet jetzt die Einheiten des Projekts zur Auswahl an, und beim Umbenennen wandern die Angaben mit. Eigene Namen aus älteren Projekten bleiben unverändert.
- Öffnungen in Balkonplatten sind im farbigen Plan mitgefärbt. In der Fläche sind sie abgezogen.
- Auf italienischen, englischen und französischen Blättern bleiben Nutzung, Art der Freifläche und Name der Rechenregel deutsch.
- Türnischen, bodentiefe Fensternischen und Flächen unter Treppen sind nicht einzeln erfasst.
- IFC enthält Freiflächen nur als Summe, eigene Rechenregeln und Einstufungen fehlen. Beim Einlesen entstehen keine Einheiten.
