# PLN-18 · Blattaufbau, Legenden und Prüfung vor der Ausgabe

**Stand 29. Dezember 2026:** Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Blätter der Referenzgebäude sind als PDF ausgegeben und durchgesehen, die Prüfbilder der Fenster noch nicht aufgenommen. Eine Beurteilung durch Bauleitung oder Polier steht aus.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem Programmcode fest.

## Was neu ist

**Papier.** Ausführungspläne liegen auf A3 bis A0. A2 bis A0 lassen sich in Schritten von 190 mm verlängern. Links bleiben 20 mm Heftrand, die übrigen Ränder sind 10 mm breit. Faltmarken führen auf A4, der Plankopf liegt danach ungefaltet oben. PLAN wählt das kleinste Blatt, das die Zeichnung im vollen Maßstab und die rechte Spalte fasst, und setzt die Zeichnung in die Mitte.

**Plankopf.** Unten rechts, 180 × 105 mm: Projekt, Bauherrschaft, Planinhalt, Planart, Maßstab, Format, gezeichnet, geprüft, Datum, Höhenbezug, Nordpfeil, Plannummer, Index und Stand. Fehlt eine Angabe, steht dort „offen“.

**Rechte Spalte.** Hinweise mit der Schreibweise der Maße, Legende der wirklich benutzten Schraffuren und Kürzel, Aufbauten, Übersicht mit dem gezeigten Bereich und die letzten vier Ausgaben. Mehrere Zeichnungen auf einem Blatt teilen sich eine Legende.

**Planliste.** Ein eigenes Blatt mit Nummer, Planinhalt, Maßstab, Format, Index, Datum und Freigabe aller Blätter. Bekommt ein anderes Blatt einen neuen Index, bekommt ihn auch die Planliste.

**Prüfung.** Sie liest die Sollwerte selbst aus dem Modell und vergleicht sie mit dem, was auf dem Blatt geschrieben steht.

| Geprüft wird | Meldung |
|---|---|
| Kanten gerader Wände und Öffnungen im Grundriss, dazu alle Kanten, die ein Blatt als „zu messen“ nennt | Kante steht in keiner Maßkette |
| Jede Zahl einer Kette, die Summe und das Gesamtmaß, Toleranz 1 mm | Zahl fehlt, weicht ab oder die Kette geht nicht auf |
| Breite, Höhe und bei Fenstern die Brüstung | fehlt, ist im Modell offen oder weicht ab |
| Schichten der genannten Aufbauten | Baustoff ohne Schraffur, Dicke offen |
| Wände ohne Aufbau, Räume ohne Boden, Wand oder Decke | Aufbau offen |
| Verweiszeichen | Ziel ist auf keinem Blatt |
| Schrift unter 2 mm | Anzahl, kleinster Text und seine Größe |
| Plankopf | Bauherrschaft, gezeichnet, Norden oder absolute Höhe fehlt |
| Entwurfszeichnung auf einem Ausführungsblatt | Maße lassen sich nicht prüfen |

Die offenen Punkte stehen unter der Vorschau und noch einmal vor der Ausgabe. Ein Klick markiert die Stelle auf dem Blatt. „Im Modell zeigen“ öffnet das Geschoss und wählt das Bauteil.

**Stand und Freigabe.** Mit einem offenen Punkt trägt das Blatt „VORABZUG“, ohne offenen Punkt „ZUR PRÜFUNG“. „FREIGEGEBEN“ setzt nur eine Person: Sie nennt vor der Ausgabe ihren Namen und kreuzt das Blatt an. Das geht nicht, solange Punkte offen sind. Die Freigabe gilt nur für den gezeigten Inhalt. Ändern sich Zeichnung, Platz, Papier, Plankopf oder Index, steht wieder „ZUR PRÜFUNG“.

**KI-Agent.** Er nutzt dieselben Aufträge wie die Bedienung von Hand: `ausfuehrungssatz`, `ausfuehrungsblatt`, `blattformat` und `plankopf`. Die offenen Punkte je Blatt kann er lesen. Einen Auftrag zur Freigabe gibt es für ihn nicht.

**Bestehende Projekte.** Entwurfsblätter behalten Format, Schriftfeld, Prüfsumme und Index. Ältere Dateien öffnen sich ohne Änderung. Ein Planbuch fasst jetzt 160 statt 48 Blätter.

## Dateien

| Datei | Aufgabe |
|---|---|
| [`format.rs`](../../src/planbuch/format.rs) | Papier, Faltung, Wahl des Blatts |
| [`ausfuehrungsblatt.rs`](../../src/planbuch/ausfuehrungsblatt.rs) | Rahmen, Plankopf, rechte Spalte, Stand |
| [`uebersicht.rs`](../../src/planbuch/uebersicht.rs) | Kleine Übersicht |
| [`planliste.rs`](../../src/planbuch/planliste.rs) | Planliste |
| [`blattangaben.rs`](../../src/planbuch/blattangaben.rs) | Was eine Zeichnung für Legende und Prüfung mitliefert |
| [`vorpruefung.rs`](../../src/planbuch/vorpruefung.rs) | Prüfung |
| [`ausfuehrungssatz.rs`](../../src/planbuch/ausfuehrungssatz.rs) | Aufträge für Plansatz, Papier und Plankopf |
| [`punkte.rs`](../../src/planbuch/punkte.rs) | Bedienung und Sprung zur Stelle |

## Abnahme

| Prüfung | Test |
|---|---|
| Blattmaße, Plankopf und Faltung für A3 bis A0 nach Handrechnung | `blattmasse_plankopf_und_faltung_wie_von_hand_gerechnet` |
| Verlängerte Blätter | `verlaengerte_blaetter_enden_gefaltet_auf_a4` |
| Kleinstes Blatt, Zeichnung in der Mitte | `zeichnung_waehlt_das_kleinste_blatt_und_steht_in_der_mitte` |
| Maßkette der Südwand | `masskette_meldet_jede_luecke_und_jede_falsche_zahl` |
| Vollständiges Blatt ohne Meldung | `vollstaendiges_blatt_hat_keinen_offenen_punkt` |
| Entferntes Maß, fehlende Brüstung, unbekannter Baustoff, Verweis, Schrift, Raum | `jeder_eingriff_wird_vor_der_ausgabe_gemeldet` |
| Öffnung ohne Höhe, Wand ohne Aufbau, leerer Plankopf | `oeffnung_ohne_hoehe_wand_ohne_aufbau_und_leerer_plankopf` |
| Freigabe nur durch eine Person und nur für diesen Inhalt | `freigeben_kann_nur_eine_person_und_nur_diesen_inhalt` |
| Satz mit Planliste, ein Rücknahmeschritt | `ausfuehrungssatz_mit_planliste_in_einem_schritt` |
| Rohbaublatt ohne Fensterprüfung | `rohbaublatt_meldet_keine_fehlenden_fenster` |
| Einzelner Plan von Hand und durch den Agenten | `einzelner_ausfuehrungsplan_von_hand_und_vom_agenten` |
| Index der Planliste | `planliste_folgt_jedem_neuen_index` |
| Papier und Plankopf von Hand und durch den Agenten | `papier_und_plankopf_von_hand_und_vom_agenten` |
| Entwürfe unverändert | `bestehende_entwurfsblaetter_bleiben_unveraendert` |
| Texte auf Texten, auf Maßlinien und unter Linien, gezählt auf jedem Blatt der fünf Referenzgebäude und des Prüfhauses für den Rohbau, mit Obergrenze je Gebäude und je Blatt | `…_ist_lesbar` in [`beschriftungstest.rs`](../../src/planbuch/beschriftungstest.rs) |
| Ausgegebenes Blatt später wieder lesbar | `ausgegebene_ausfuehrungsblaetter_bleiben_lesbar` |

Alle übrigen Tests stehen in [`ausfuehrungstest.rs`](../../src/planbuch/ausfuehrungstest.rs). Sie zeichnen mit einer eigenen Probe-Blattart, die es nur im Testlauf gibt. Damit ist die Prüfung selbst abgedeckt. Die Blätter aus PLN-13 bis PLN-17 und PLN-19 haben eigene Tests.

## Prüfbilder

Vorbereitet in [`src/fensterprobe/ausfuehrungsblattbild.rs`](../../src/fensterprobe/ausfuehrungsblattbild.rs), noch nicht aufgenommen: Vorabzug, Planliste, Plankopf, Abgleich, Freigegeben.

## Grenzen

- Die Prüfung sieht nur, was eine Blattart in ihren `Blattangaben` meldet. Eine Blattart ohne diese Angaben trägt immer „VORABZUG“, weil keine Maßkette gemeldet ist.
- Wände und Öffnungen liest die Prüfung nur bei Blättern mit Raumangaben oder Öffnungsangaben selbst aus dem Modell. Fundament-, Schal- und Aussparungspläne nennen ihre Kanten selbst.
- Gebogene Wände prüft sie nicht auf ihre Maße. Radius und Sehne muss das Blatt selbst als „zu messen“ nennen.
- Wände werden auf ihre Dicke und Öffnungen auf ihre Kanten geprüft. Ob auch Wandenden und Vorsprünge bemaßt sind, meldet das jeweilige Blatt über „zu messen“.
- Ein unbekannter Dämmstoff in einer Wand erscheint nicht als offen. Die gemeinsamen Zeichenregeln aus PLN-13 zeichnen ihn als weiche Dämmung.
- Punkte ohne Ort auf dem Blatt, etwa zu einer Schicht, markieren die ganze Ansicht.
- Die Texte der offenen Punkte gibt es nur auf Deutsch. Plankopf, Legende und Planliste folgen der Sprache des Blatts.
- Ob ein gedrucktes Blatt auf der Baustelle ausreicht, ist noch nicht beurteilt. Dafür braucht es das Urteil von Bauleitung oder Polier.
