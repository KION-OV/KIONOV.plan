# HEI-01 · Raumweise Heizlast

Stand 24. Dezember 2026 · Paket HEI-01 · nur synthetische Daten

> **Prüfstand:** Übersetzt. 34 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Die Zahlen unten sind Sollwerte aus der Handrechnung, die Tests vergleichen das Programm damit.

## Umfang

Je Raum bilanziert das Modul [`src/heizlast/`](../../src/heizlast.rs) die Wärmeströme durch die Hülle und durch den Luftwechsel im stationären Zustand. Beide stehen getrennt, dazu die Summe. Die Eingaben liegen im neuen Projektteil **Heizlast** (`book.heizung`).

| Herkunft | Angaben |
| --- | --- |
| Zonenmodell der Analyse | Raum, lichte Fläche, lichte Höhe, Volumen, Hüllflächen je Bauteil und ihre Gegenseite |
| Bauteilbibliothek und Wandtyp | U-Wert der Außenbauteile. Für Innenwände die Schichten mit d/λ |
| Luftmengen (LUE-03), wahlweise | Zuluft, Abluft und belegte Überströmmengen |
| Eingabe mit Quelle | Raumtemperatur, Außentemperatur, Temperatur unter dem Boden, Luftwechsel, Zulufttemperatur, Wärmekapazität der Luft, Übergangswiderstand innen, fehlende U-Werte, eigene Temperatur der Gegenseite |

Das Programm enthält keine Norm- oder Richtwerte und schlägt keine Werte vor. Das gilt auch für die Wärmekapazität der Luft. Jede Eingabe trägt Quelle, Stand und Eingaberevision. Die Eingabegrenzen fangen nur Tippfehler ab.

Eine Angabe steht ohne Quelle: der Schalter „unbeheizt“. Er ist eine Festlegung und kein Kennwert. Die Temperatur des unbeheizten Raums braucht wieder eine Quelle.

Ein Raum ohne vollständige Angaben bleibt **ungeklärt** und nennt jeden fehlenden Wert. Zwei Fälle brauchen weniger:

- Sind beide Seiten einer Fläche gleich warm, fließt nichts. Der U-Wert darf dann fehlen.
- Ein unbeheizter Raum erhält keine Heizlast. Seine Temperatur zählt nur für die Nachbarn.

## Rechnung

Das Modul nutzt den gemeinsamen Rechenstand ([RECH-01](../RECH-01/Rechenstand.md)). Jeder Lauf speichert Eingaben mit Herkunft und Einheit, Prüfsumme, Zwischenwerte und Programmversion.

| Schritt | Methode (Version 1) | Ergebnis |
| --- | --- | --- |
| `huelle_…` | Wärmestrom durch die Raumhülle | Φ = Σ A · U · (θ Raum − θ Gegenseite) |
| `luft_…` | Wärmestrom durch Luftwechsel | Φ = n · V · ρc · (θ Raum − θ außen) |
| `luft_…` | Wärmestrom durch belegte Luftmengen | Φ = Σ V̇ · ρc · (θ Raum − θ zuströmende Luft) |
| `raum_…` | Wärmebilanz des Raums | Hülle + Luft |

Wärme aus dem Raum hinaus ist positiv. Verlust und Gewinn werden getrennt geführt. Liefert eine wärmere Gegenseite Wärme, nennt ein Hinweis den Bedarf ohne diesen Gewinn.

Für Innenwände aus dem Wandtyp gilt U = 1 / (Σ d/λ + 2 · Übergangswiderstand). Der Übergangswiderstand ist eine Eingabe. U-Werte aus der Bauteilbibliothek enthalten ihre Übergangswiderstände bereits. Ein hinterlegter Aufbau hat Vorrang vor einem eingegebenen U-Wert.

**Einheiten.** °C, K, m², m³, W/(m²K), m²K/W, W/K, W, 1/h, m³/h. Neu in der Einheitenliste des Rechenstands ist „Wh/(m³·K)“ für die Wärmekapazität der Luft. Damit ergibt m³/h · Wh/(m³·K) · K direkt W.

**Gegenseiten.** Das Zonenmodell kennt nur Nachbarräume. Was sonst anliegt, ordnet das Modul so zu:

| Fläche | Gegenseite | Temperatur |
| --- | --- | --- |
| Wand, Decke oder Boden zu einem Raum | Raum | Raumtemperatur des Nachbarn, auch wenn er unbeheizt ist |
| Außenwand, Fenster, Tür, flaches Dach, auskragender Boden | außen | Projektwert oder eigene Angabe |
| Boden ohne Raum darunter, im Erdgeschoss oder tiefer | unter dem Boden | Projektwert oder eigene Angabe |
| Oberste Decke unter einem Dach über 5° Neigung | Dachraum | eigene Angabe, sonst offen |
| Außenwand unter dem Erdgeschoss oder in der Analyse als erdberührt gewählt | Erdreich oder Außenluft | eigene Angabe, sonst offen |

Ist ein Dach in der Analyse unter „Anschlüsse“ als thermische Hülle gewählt, reichen Dachfläche, Wände und Volumen bis zur Schräge. Diese Größen rechnet die Analyse. Die Gegenseite ist dann außen.

**Offene Geometrie.** Meldet das Zonenmodell eine offene Stelle, bleiben alle Räume dieser Ebene und der Ebenen direkt darüber und darunter ungeklärt. Eine Lücke kann einen Raum verstecken, dessen Nachbarn sonst scheinbar eine Außenfläche hätten. Lufträume, Rücksprünge und Teilgeschosse im Raum bleiben ebenfalls ungeklärt. Dasselbe gilt für Räume an gebogenen, geneigten oder veränderlich hohen Wänden.

## Bedienung

„Heizlast“ in der Befehlssuche oder Rechtsklick in einen Raum, „Heizlast …“. Das Fenster zeigt die Räume der Ebene mit Hülle, Luft und Summe. Zum gewählten Raum erscheinen die Wärmeströme nach Bauteil und zuströmender Luft, offene Punkte, Eingabefelder und Rechenstand. Ein U-Wert lässt sich für alle offenen Bauteile gleicher Art setzen, eine Gegenseite für alle gleichen Bauteile ohne eigene Angabe, Temperatur und Luftwechsel für alle Räume ohne eigene Angabe. „Tabelle kopieren“ liefert alles mit Tabulatoren und Quellen.

Solange das Fenster offen ist, hebt der Grundriss den gewählten Raum mit Fläche und Umriss hervor und zeigt Hülle, Luft und Summe getrennt. Ungeklärte Räume mit Angaben sind umrandet.

Jede Änderung ist ein `Auftrag` ([auftrag.rs](../../src/heizlast/auftrag.rs)) und landet zuerst in einer Vorschau. „Übernehmen“ schreibt alle vorgemerkten Aufträge als einen Schritt mit einer neuen Eingaberevision. Strg+Z nimmt ihn zurück. Für den KI-Agenten gibt es den Eingang `Plan::heizlast_json` mit denselben Aufträgen. Übernommen wird im Fenster von Hand.

| Auftrag | Wirkung |
| --- | --- |
| `projektwert`, `projektwert_entfernen` | Außentemperatur, Temperatur unter dem Boden, Wärmekapazität der Luft, Übergangswiderstand |
| `raumtemperatur`, `beheizung` | Temperatur je Raum, beheizt oder unbeheizt |
| `luftwechsel`, `luftmengen` | Luftwechsel mit Außenluft oder Mengen aus LUE-03 |
| `u_wert`, `gegenseite`, `bauteil_leeren` | Angaben zu Bauteilen |
| `raum_leeren`, `raum_zuordnen` | Angaben entfernen oder auf einen anderen Raum übertragen |

Eine Änderung am Grundriss löscht keine Eingaben. Fehlt ein Raum oder Bauteil, steht seine Eingabe zur Zuordnung oder Entfernung im Fenster.

## Durchsicht am 24. Dezember 2026

Gelesen wurden Rechenweg, Einheiten, Vorzeichen, Flächen, Gegenseiten und Luftanteil. Diese Fehler sind behoben:

| Nr. | Fehler | Wirkung | Jetzt | Test |
| ---: | --- | --- | --- | --- |
| 1 | Oberste Decke unter einem geneigten Dach lag an Außenluft. | Still falsche Temperatur im Dachraum | Eigene Gegenseite, ohne Angabe offen | `geneigtes_dach_braucht_eine_temperatur_im_dachraum` |
| 2 | Bei einem Teilkeller galt der Boden des Erdgeschosses als Auskragung über Außenluft. | Bodenverlust zu hoch | Boden liegt bis zum Erdgeschoss auf dem Erdreich | `teilkeller_und_untergeschosswand` |
| 3 | Kellerwände und in der Analyse als erdberührt gewählte Wände lagen an Außenluft. | Wandverlust meist zu hoch | Eigene Gegenseite, ohne Angabe offen | `teilkeller_und_untergeschosswand`, `erdberuehrte_wand_aus_der_analyse` |
| 4 | Im Raum über einer Treppe fehlte die Luft über der Öffnung. | Luftwechselverlust zu klein | Volumen aus der ganzen Raumkontur | `treppenoeffnung_nimmt_keine_raumluft_weg` |
| 5 | Gebogene, geneigte und am Dach zugeschnittene Wände zählten als gerades Rechteck. | Falsche Fläche | Raum bleibt ungeklärt | `wand_mit_eigener_form_bleibt_ungeklaert` |
| 6 | Vorhandene Luftmengen blieben ohne Meldung unbeachtet, wenn der Raum mit einem Luftwechsel rechnet. | Zuluft oder Überströmung übersehen | Hinweis am Raum | `luftwechsel_nennt_vorhandene_luftmengen` |
| 7 | Decken- und Bodenstreifen an Wänden der Nachbarebene fehlten ohne Meldung. | Hülle etwas zu klein | Fläche steht als Hinweis am Raum | `decke_unter_zurueckspringendem_geschoss` |
| 8 | Ein Untergeschoss als Baukörper ohne Räume blieb unerwähnt. | Bodentemperatur leicht falsch gewählt | Hinweis am Raum | `untergeschoss_als_baukoerper_wird_genannt` |

Ohne Befund: Einheiten, Vorzeichen, die gleiche Innenfläche auf beiden Seiten, Innenwände zu unbeheizten Räumen, Anbau neben einem höheren Haus, Lufträume, Vorrang des hinterlegten Aufbaus und die Grenzen des Rechenstands für Namen und Texte.

## Handrechnung für einen einfachen Raum

Ein Raum, innen 5,00 × 4,00 m und 2,50 m hoch, Wände 0,20 m. Achsmaß 5,20 × 4,20 m, Umfang 18,80 m. Ein Fenster 1,20 × 1,25 m und eine Außentür 1,00 × 2,00 m. Alle Kennwerte sind frei gewählt und stehen für keine Norm.

| Angabe | Wert |
| --- | ---: |
| Raum, außen, unter dem Boden | 20 °C, −10 °C, 10 °C |
| Luftwechsel | 0,4 1/h |
| Wärmekapazität der Luft | 0,34 Wh/(m³·K) |
| Lichte Fläche | 5,00 · 4,00 = 20,00 m² |
| Volumen | 20,00 · 2,50 = 50,00 m³ |

| Wärmestrom | Fläche | m² | U W/(m²K) | ΔT K | W |
| --- | --- | ---: | ---: | ---: | ---: |
| Außenwände | 18,80 · 2,50 − 1,50 − 2,00 | 43,50 | 0,20 | 30 | 261,0 |
| Fenster | 1,20 · 1,25 | 1,50 | 1,00 | 30 | 45,0 |
| Außentür | 1,00 · 2,00 | 2,00 | 1,50 | 30 | 90,0 |
| Dach, flach | 5,00 · 4,00 | 20,00 | 0,15 | 30 | 90,0 |
| Boden | 5,00 · 4,00 | 20,00 | 0,25 | 10 | 50,0 |
| **Hülle** | | | | | **536,0** |
| **Luft** | 0,4 · 50 = 20 m³/h, 20 · 0,34 · 30 | | | | **204,0** |
| **Summe** | | | | | **740,0** |

Der Test `handrechnung_einfacher_raum` vergleicht jede Zeile mit dem Programm.

## Referenzfall

Zwei Räume in 6 × 4 m Achsmaß, 3 m hoch, Wände 0,2 m, Innenwand in der Mitte. Der linke Raum hat ein Fenster von 1 m². Alle Werte sind frei gewählt.

| Angabe | Wert |
| --- | ---: |
| Raum links, Raum rechts | 20 °C, 16 °C |
| Außen, unter dem Boden | −12 °C, 8 °C |
| Luftwechsel beider Räume | 0,5 1/h |
| Wärmekapazität der Luft | 0,35 Wh/(m³·K) |
| Lichte Fläche je Raum | 2,8 · 3,8 = 10,64 m² |
| Volumen je Raum | 31,92 m³ |

Handrechnung für den linken Raum:

| Wärmestrom | m² | U W/(m²K) | ΔT K | W |
| --- | ---: | ---: | ---: | ---: |
| Außenwände (9 + 8 + 12) | 29,00 | 0,25 | 32 | 232,000 |
| Fenster | 1,00 | 1,10 | 32 | 35,200 |
| Dach | 10,64 | 0,20 | 32 | 68,096 |
| Boden | 10,64 | 0,30 | 12 | 38,304 |
| Innenwand | 12,00 | 1,50 | 4 | 72,000 |
| **Hülle** | | | | **445,600** |
| **Luft** 0,5 · 31,92 · 0,35 · 32 | | | | **178,752** |
| **Summe** | | | | **624,352** |

Der rechte Raum erhält durch die Innenwand dieselben 72 W. Hülle 223,120 W, Luft 156,408 W, Summe 379,528 W. Ohne den Gewinn sind es 451,528 W.

**Grenzfall.** Ist der rechte Raum ebenfalls 20 °C warm, fließen durch die Innenwand 0 W, auch ohne U-Wert. Die Hülle links sinkt auf 373,600 W. Bei 19 °C ohne U-Wert bleiben beide Räume ungeklärt.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan heizlast::
```

Ergebnis im Release-Lauf vom 25. Dezember 2026:

| Test | Prüft | Ergebnis |
| --- | --- | --- |
| `referenzraum_trennt_huelle_und_luftwechsel` | **Abnahme.** Referenzfall je Bauteil, Hülle und Luft getrennt, Gegenrichtung im Nachbarraum, Herkunft im Lauf | bestanden |
| `handrechnung_einfacher_raum` | Vollständige Handrechnung für einen Raum mit Fenster und Außentür | bestanden |
| `gleich_warmer_nachbar_braucht_keinen_u_wert` | **Grenzfall** oben | bestanden |
| `gegenrechnung_mit_leitwertmatrix` | **Unabhängige Gegenrechnung.** 20 wiederholbar erzeugte Fälle mit wechselnder Lage der Innenwand. Flächen aus Achsmaßen und eine Leitwertmatrix im Test, dazu die Gebäudesumme ohne inneren Austausch. Zulässige Abweichung 0,000001 W. | bestanden |
| `ohne_belegte_angabe_bleibt_der_raum_ungeklaert` | Jede der zwölf Angaben fehlt einmal. Ergebnis und offener Punkt schließen sich aus. | bestanden |
| `luftmengen_aus_der_lueftung` | Zuluft und Überströmung aus LUE-03 von Hand (28 W und −56 W), Fehlluft, unbelegte Menge | bestanden |
| `hinterlegter_aufbau_gilt_vor_der_eingabe` | U-Werte aus Bibliothek und Innenwandtyp, von Hand aus d/λ | bestanden |
| `unbeheizter_raum_ist_nur_gegenseite` | 180 W zu einem 10 °C warmen Raum | bestanden |
| `eigene_gegenseite_gilt_nur_ohne_nachbarraum` | Eigene Temperatur an einer Außenwand | bestanden |
| `decken_verbinden_geschosse` | Gleiche Deckenfläche in beiden Räumen, Boden nur unten, Dach nur oben | bestanden |
| `offene_wandachse_macht_den_raum_ungeklaert` | Lücke im Grundriss | bestanden |
| `geaendertes_modell_loescht_keine_eingaben` | Entfernte Innenwand, Zuordnung der Eingaben | bestanden |
| `aenderung_rechnet_nur_betroffene_schritte_neu` | Ein neuer Fenster-U-Wert berührt nur zwei Schritte. Jeder Lauf lässt sich bitgleich wiederholen. | bestanden |
| `eingaben_werden_geprueft` | Ungültige Werte, fehlende Quelle, unbekannter Raum | bestanden |
| `vorschau_uebernahme_ruecknahme_und_speichern` | Beispielhaus mit zwei Geschossen, alte Dateien ohne das Feld, Rücknahme, Speichern und Laden | bestanden |
| `agent_und_fenster_nutzen_denselben_entwurf` | JSON-Auftrag bleibt bis zur Übernahme Vorschau | bestanden |
| `felder_behalten_angefangene_eingaben` | Zahleneingabe, Eingabe für mehrere Räume und Bauteile | bestanden |
| `fenster_passt_in_alle_breiten` | Fenster bei 1440, 1280, 1024 und 720 Pixeln Breite ganz im Bild | bestanden |
| `zahlen_sind_lesbar` | Komma, Vorzeichen und Rundung | bestanden |
| `geneigtes_dach_braucht_eine_temperatur_im_dachraum` | Fehler 1, dazu ein Flachdach mit 2 % Gefälle an Außenluft | bestanden |
| `gedaemmtes_dach_aus_der_analyse_ist_die_huelle` | Dachfläche, Wandflächen und Volumen bis zur Schräge von Hand | bestanden |
| `teilkeller_und_untergeschosswand` | Fehler 2 und 3, Kellerfenster an Außenluft, Auskragung über dem Gelände | bestanden |
| `erdberuehrte_wand_aus_der_analyse` | Fehler 3 für eine Wand über dem Untergeschoss | bestanden |
| `treppenoeffnung_nimmt_keine_raumluft_weg` | Fehler 4 und der Hinweis zur offenen Treppe | bestanden |
| `wand_mit_eigener_form_bleibt_ungeklaert` | Fehler 5, eine reine Oberfläche stört nicht | bestanden |
| `luftwechsel_nennt_vorhandene_luftmengen` | Fehler 6 | bestanden |
| `decke_unter_zurueckspringendem_geschoss` | Fehler 7, jeder Quadratmeter Decke zählt einmal | bestanden |
| `untergeschoss_als_baukoerper_wird_genannt` | Fehler 8 | bestanden |
| `anbau_neben_zweigeschossigem_haus` | Dach des Haupthauses mit Überstand über dem Anbau | bestanden |
| `luftraum_bleibt_ungeklaert` | Beide Geschosse am Luftraum, die Nachbarräume nicht | bestanden |
| `geaenderte_hoehe_macht_das_ergebnis_veraltet` | Modelländerung macht alle drei Schritte sofort ungültig | bestanden |
| `gegenseite_fuer_alle_gleichen_bauteile` | Sammeleingabe lässt belegte Bauteile stehen | bestanden |
| `raumtemperatur_mit_maus_und_tastatur` | Echte Klicks und Eingaben: Raum, fehlende Quelle, Vorschau, Übernahme, Strg+Z | bestanden |
| `verwerfen_laesst_den_plan_unveraendert` | Vorschau mit echtem Klick verwerfen | bestanden |

## Grenzen

- Vorbemessung im stationären Zustand bis zur Freigabe durch eine Fachperson. Kein Nachweis nach einer Norm, keine Auslegung von Heizflächen, keine fachliche Freigabe.
- Wärmebrücken, Aufheizen, innere und solare Gewinne sowie Speicherung sind nicht enthalten.
- Wandflächen folgen den Achsmaßen und der lichten Höhe, Decken und Böden der lichten Raumfläche. Die Flächen der Wand- und Deckenanschlüsse fehlen in der Bilanz. Liegen sie an Wänden der Nachbarebene, nennt der Raum ihre Größe.
- Räume bis unter die Dachschräge brauchen das gedämmte Dach aus der Analyse. Es muss über dem obersten Geschoss liegen, alle Räume überdecken und darf keine Ausschnitte haben. Sonst bleibt der Raum ungeklärt. Gauben, Dachfenster und Walmdächer sind damit nicht abgebildet.
- Die Temperaturen von Dachraum und Erdreich sind Eingaben. Das Modul rechnet sie nicht aus.
- Fenster und Türen im Untergeschoss liegen an Außenluft. Eine eigene Gegenseite am Bauteil ändert das.
- Der Luftaustausch über offene Treppen ist nicht angesetzt. Ein Hinweis nennt ihn.
- Abgehängte Decken, Fußbodenaufbauten und einzelne Deckenöffnungen ändern Höhe, Volumen und Fläche hier nicht.
- Vor einer Bekleidungs- oder Pfosten-Riegel-Fassade zählt der U-Wert der Wand dahinter.
- „Unbeheizt“ in der Analyse und in der Heizlast sind getrennte Angaben. Ein Hinweis am Raum nennt die Angabe aus der Analyse.
- LUE-03 ermittelt Überströmmengen auch selbst. Diese Werte sind außerhalb seines Moduls nicht zugänglich. Hier zählen nur belegte Mengen. Eine unbelegte Menge zwischen verschieden warmen Räumen lässt beide Räume ungeklärt.
- Ob ein Überströmweg noch zur Tür im Plan passt, prüft das Fenster „Luftmengen“, nicht dieses Modul.
- Gespeichert werden die Eingaben. Den Rechenstand bildet das Fenster nach dem Öffnen neu.

## Umzug in den gemeinsamen Energiekern

Diese Rechnung zieht später in den gemeinsamen Energiekern um. PLAN behält dann Eingabe, Vorschau und Anzeige. Die Schnittstelle dafür:

| Seite | Schnittstelle | Inhalt |
| --- | --- | --- |
| Eingang Geometrie | `analyse::raumhuelle::Raumhuelle::lesen` | Räume mit Volumen, Flächen, Gegenseite, Wärmeschutz, offenen Stellen und Hinweisen |
| Eingang Angaben | `heizlast::Heizung` (`book.heizung`), wahlweise `lueftung::Lueftung` | Werte mit Quelle, Stand und Eingaberevision |
| Übergabe | `heizlast::aufbau::aufbau` liefert ein `rechnung::Rechenmodell` | Benannte Eingaben mit Einheit und Herkunft, Schritte `huelle_…`, `luft_…`, `raum_…` |
| Rechnung | `heizlast::rechnen::VERFAHREN` | Vier Verfahren ohne Zugriff auf Plan oder Oberfläche. **Dieser Teil zieht um.** |
| Ausgang | Ergebnisse im `rechnung::Rechenstand` | `verlust`, `gewinn`, `summe` in W, dazu `ohne_gewinne` je Raum und die Zwischenwerte |

Bleiben Namen, Einheiten und Vorzeichen gleich, ändern sich Projektdatei und Fenster beim Umzug nicht. Der Energiekern soll Raumhülle und Gegenseiten übernehmen und nicht neu ableiten.

## Änderungen an gemeinsamen Dateien

Alle Einträge stammen aus der Übernahme von `6009ae2`. Die Durchsicht hat keine weiteren hinzugefügt.

| Datei | Eintrag |
| --- | --- |
| `src/main.rs`, `src/analyse.rs` | Module `heizlast` und `raumhuelle` |
| `src/app.rs` | Zustand des Fensters |
| `src/bedienung.rs`, `src/flaeche.rs` | Fenster und Planansicht zeichnen |
| `src/dateien.rs` | Offene Vorschau zählt als ungesichert |
| `src/detail.rs` | Optionales Projektfeld `heizung` mit Prüfung beim Öffnen |
| `src/einstieg.rs`, `src/kontext.rs` | Befehl „Heizlast“ und Rechtsklick im Raum |
| `src/journal/ausstattung.rs` | Feld im Journal |
| `src/rechnung/mod.rs` | Einheit „Wh/(m³·K)“ |

## Offene Punkte

- Am Bild prüfen: Ergebnisse mit belegten Angaben, Hervorhebung im Plan, Lesbarkeit neben Raumstempel und Luftmengen.
- Unabhängige fachliche Gegenprobe durch eine Person. Die Gegenrechnung im Test ersetzt sie nicht.
- `Plan::heizlast_json` ist noch nicht mit den Werkzeugen des KI-Agenten verbunden.
- Zugriff auf die in LUE-03 ermittelten Überströmmengen.
- Planblatt, PDF und IFC enthalten die Heizlast noch nicht.
