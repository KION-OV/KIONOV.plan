# PLN-09 · Leistungsverzeichnis

**Stand 29. Dezember 2026:** Umgesetzt. Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Prüfbilder der Fenster sind noch nicht aufgenommen.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.csv). Sie sind von Hand gerechnet und lagen vor dem ersten Programmlauf fest. Alle Preise im Prüfblatt und in den Tests sind erfunden.

## Was neu ist

**Positionen nach Gewerken.** Aus den laufenden Baukosten entsteht ein Leistungsverzeichnis. Bauteile mit derselben Preisposition stehen in einer Position. Jede Position hat Nummer, Gewerk, Kurztext, Einheit, Menge, Einheitspreis und Betrag. Darunter steht jedes Bauteil mit Herleitung, Bezugsgeometrie und den einzelnen Abzügen.

**Keine zweite Mengenermittlung.** Mengen und Beträge kommen fertig aus den Baukosten (KOS-02, KOS-03) und damit aus der Mengenliste. Die Form einer Menge mit Bruttowert, Abzügen und Rechenweg stammt aus PLN-08. Die Summe des Leistungsverzeichnisses ist gleich „Baukosten netto“.

**Offenes bleibt offen.** Fehlt eine Menge oder ein Preis, steht dort „offen“ mit dem Grund. Teilsummen sind mit einem Stern gekennzeichnet. Bauteile, deren Leistung eine andere Position schon enthält, stehen unter „Ohne eigene Position“.

**Eigene Angaben.** Kurztext, Langtext und Gewerk lassen sich je Position ändern. Sie bleiben erhalten, wenn sich das Modell ändert, auch solange eine Position vorübergehend fehlt.

**Festgehaltene Stände.** Ein Stand merkt sich die Mengen je Bauteil unter einem Namen. Der Vergleich zeigt neue, geänderte und entfallene Positionen, die betroffenen Bauteile und die Mehr- oder Mindermenge zum heutigen Preis. War eine Menge offen, bleibt auch der Unterschied offen.

## Bedienung

„Leistungsverzeichnis“ steht im Projektbrowser unter den Geschossen und in der Befehlssuche. Ein Klick auf eine Position öffnet das Geschoss, wählt das erste Bauteil im Grundriss aus und markiert die abgezogenen Öffnungen. Darunter zeigt eine Ansicht der Wand dieselben Flächen. Ein Klick auf einen Abzug hebt die Öffnung hervor. Wer im Grundriss ein anderes Bauteil derselben Position auswählt, sieht dessen Rechenweg.

Text, Gewerk und Stände sind je ein Schritt für Strg+Z. Fenster und KI-Agent (Fachauftrag „Leistungsverzeichnis“) nutzen dieselbe Fachoperation. Der KI-Agent erhält keine Texte und Preise aus dem Preisverzeichnis.

**Ausgabe.** Das PDF enthält die Zusammenstellung nach Gewerken, die Positionen und danach die Mengenansätze mit jedem Abzug. Die CSV-Ausgabe legt einen Ordner mit Positionen und Mengenansätzen an. Ist ein Stand gewählt, kommen die Unterschiede dazu. Abzüge und Mindermengen haben eigene Spalten ohne Vorzeichen, damit eine Tabellenkalkulation sie als Zahlen liest. Die Tabellen haben die gemeinsame Form `mengen::Table`. Die XLSX-Ausgabe aus IFC-13 kann sie nach dem Zusammenführen übernehmen.

## Abnahme: drei Positionen von Hand gerechnet

Neubau des Referenzwohnhauses aus [BIM-31](../BIM-31/Referenzumbau.md). Die lichte Höhe der Wände ist 2,73 m im Keller und Erdgeschoss und 2,50 m im Obergeschoss.

### Mauerwerk: Trennwand 12 cm

Eine Innentür hat 0,885 × 2,01 m = 1,77885 m².

| Wand | Rechnung | m² |
|---|---|---:|
| B Keller | 9,64 × 2,73 − 1 Tür | 24,53835 |
| B Erdgeschoss | 9,64 × 2,73 − 2 Türen | 22,75950 |
| C Erdgeschoss | 3,20 × 2,73 | 8,73600 |
| D Erdgeschoss | 2,86 × 2,73 | 7,80780 |
| B Obergeschoss | 9,64 × 2,50 − 2 Türen | 20,54230 |
| C Obergeschoss | 3,20 × 2,50 | 8,00000 |
| D Obergeschoss | 2,86 × 2,50 | 7,15000 |
| **Summe** | Abzüge 5 × 1,77885 = 8,89425 | **99,53395** |

Bei 40 EUR je m² ergeben die sieben gerundeten Beträge **3.981,35 EUR**.

### Holzbau: Brettsperrholzwand 120 mm im Obergeschoss

Das Fenster mit zwei Flügeln hat 1,51 × 1,385 m = 2,09135 m², das mit einem Flügel 1,01 × 1,385 m = 1,39885 m², das mit drei Flügeln 2,51 × 1,385 m = 3,47635 m².

| Wand | Rechnung | m² |
|---|---|---:|
| Nord | 9,80 × 2,50 + 1,92340 − 3 × 2,09135 | 20,14935 |
| Ost | 8,80 × 2,50 + 15,28382 − 1,39885 | 35,88497 |
| Süd | 9,80 × 2,50 + 1,92340 − 2,09135 − 3,47635 | 20,85570 |
| West | 8,80 × 2,50 + 15,28382 − 3 × 1,39885 | 33,08727 |
| **Summe** | Abzüge 17,43715 | **109,97729** |

Bei 110 EUR je m² ergeben die vier gerundeten Beträge **12.097,51 EUR**.

**Wandkopf unter dem Dach.** Seit BIM-13 reicht die Holzwand über der Dachplatte weiter bis zur Dachunterseite. Die erste Handrechnung endete an der Dachplatte und kam auf 75,56285 m². Das fiel beim ersten gemeinsamen Testlauf auf. Die Menge im Modell war richtig.

Das Satteldach hat 35° Neigung, tan 35° = 0,7002075. Seine Unterseite trifft in der Außenflucht der Wand auf die Oberkante der Dachplatte. Der First liegt um die halbe Haustiefe von 4,68 m weiter innen, die halbe Hauslänge ist 5,18 m. Die Holzwand ist 0,12 m dick und liegt 0,22 bis 0,34 m hinter der Außenflucht. An den Ecken stoßen die Köpfe auf Gehrung. PLAN rundet die Traufhöhe auf ganze Millimeter, 0,415 / cos 35° = 0,50662 m auf 0,507 m. Dadurch liegt das Dach 0,00038 m höher.

- Giebel Ost und West, je Wand: 0,7002075 × (4,68² − (0,34³ − 0,22³) / (3 × 0,12)) + 0,00038 × 8,80 = 15,28049 + 0,00333 = **15,28382 m²**
- Traufe Nord und Süd, je Wand: 0,7002075 × (5,18 × (0,34² − 0,22²) − ⅔ × (0,34³ − 0,22³)) / 0,12 + 0,00038 × 9,80 = 1,91969 + 0,00371 = **1,92340 m²**

Die Fläche ist jeweils das Volumen der schräg abgeschnittenen Schicht geteilt durch ihre Dicke.

### Fenster und Außentüren: Fenster

| Geschoss | Rechnung | m² |
|---|---|---:|
| Erdgeschoss, 10 Stück | 4 × 2,09135 + 3 × 1,39885 + 2,51 × 2,26 + 2,51 × 1,385 + 1,01 × 2,26 | 23,99350 |
| Obergeschoss, 9 Stück | 4 × 2,09135 + 4 × 1,39885 + 3,47635 | 17,43715 |
| **Summe** | 19 Stück | **41,43065** |

Bei 480 EUR je m² sind das **19.886,75 EUR**. Gegenprobe: Die Fenster im Obergeschoss haben dieselbe Fläche wie die Abzüge der Holzwände, 17,43715 m².

### Änderung am Modell

Das Nordfenster im Obergeschoss bei x = 1,80 m wird von 1,51 auf 2,01 m verbreitert. Die Fläche ändert sich um 0,50 × 1,385 = 0,6925 m².

| Position | Stand | Heute | Unterschied |
|---|---:|---:|---:|
| Fenster | 41,43065 | 42,12315 | +0,6925 |
| Holzwand | 109,97729 | 109,28479 | −0,6925 |

Der Vergleich muss bei der Holzwand genau die Nordwand nennen.

## Tests

Alle in `src/leistungsverzeichnis/tests.rs`.

| Prüfung | Inhalt |
|---|---|
| Handrechnung | Drei Positionen je Wand, je Geschoss und als Betrag |
| Summe | Gleich „Baukosten netto“, jedes Bauteil genau einmal, Offenes nie als null, ohne Preisverzeichnis bleiben die Mengen |
| Einzelpreis | Öffnungen bis zur Grenze im Einzelpreis bleiben in der Menge |
| Klick | Geschoss und Wand richtig, jeder Abzug gehört zu dieser Wand, über jeder abgezogenen Öffnung liegt im Grundriss eine Fläche |
| Änderung und Stand | Mengen folgen dem Modell, eigene Texte und Gewerke bleiben, der Vergleich nennt die Wand |
| Vergleich | Neue, entfallene und offene Positionen |
| Speichern | Eigene Angaben überstehen Speichern, Öffnen und Rücknahme. Ohne eigene Angaben bleibt die Projektdatei unverändert |
| Ausgabe | CSV-Spalten, Summe der Mengenansätze, PDF, Zeilenumbruch |
| KI-Agent | Vorschlag, Übernahme und Rücknahme |

Für die Fensterprobe sind drei Bilder vorbereitet (`src/fensterprobe/leistungsbild.rs`): Holzwand mit Abzügen, Fenster, Unterschiede.

## Austauschformat für Ausschreibungen

Ein Austauschformat lohnt sich, sobald ein Büro die Positionen in einem Ausschreibungsprogramm weiterbearbeitet. Umgesetzt ist es nicht. Der Markt entscheidet über das Format:

- **Österreich:** Die ÖNORM A 2063-1 regelt den elektronischen Austausch von Leistungsbeschreibung, Ausschreibung, Angebot und Abrechnung als XML ([Austrian Standards](https://austrian-standards.at/en/shop/onorm-a-2063-2011-05-01~p1868670), [Änderungsbericht des Bundesministeriums](https://www.bmwet.gv.at/dam/jcr:b25cb95c-1011-42d4-a534-dc58f9f279dc/%C3%84nderungsbericht_LB-HB-023.pdf)).
- **Deutschland:** Üblich ist GAEB DA XML mit eigenen Dateien je Schritt, etwa für Angebotsaufforderung und Angebot ([DIN-Vortrag](https://www.din.de/resource/blob/236706/d25969398ae4db7247ed8a5118ffb2ee/top04-bim-nutzt-gaeb-2017-05-12-vortrag-gaeb-datenaustausch-rheinberg-data.pdf)).
- **Südtirol und Italien:** Hier gibt es mehrere Formate nebeneinander. Welches die Programme der Büros und die Vergabestellen annehmen, ist nicht geklärt.

**Empfehlung:** Zuerst mit zwei oder drei Südtiroler Büros klären, welches Format ihre Programme einlesen. Bis dahin reicht die CSV-Ausgabe mit Kodex und dauerhafter Kennung. Vor der Umsetzung sind die gültige Fassung des Formats und die Lizenz der Texte zu prüfen. Ein Austausch in beide Richtungen gehört zu PLN-10, weil dann Preise von außen dazukommen.

## Grenzen

- **Gewerke.** Die Gliederung ist eine Ordnung der App und folgt keiner Norm. Es gibt 19 feste Gewerke, eigene lassen sich nicht anlegen.
- **Nummern.** Die laufende Nummer folgt der heutigen Reihenfolge und kann sich ändern. Dauerhaft ist nur die Kennung.
- **Position und Preis.** Eine andere Preisposition ergibt eine neue Position ohne den bisherigen eigenen Text. Das kann auch bei einer anderen Dicke geschehen. Der alte Text bleibt gespeichert und gilt wieder, wenn die Position zurückkehrt. Bei Preisen, die von der Dicke abhängen, gehört die Dicke zur Kennung. Sie fehlt, solange kein Preisverzeichnis geladen ist.
- **Rundung.** Der Betrag ist die Summe der gerundeten Beträge je Bauteil wie in den Baukosten. Menge mal Preis kann um wenige Cent abweichen: 99,53395 m² × 40 EUR sind 3.981,36 EUR, die Position steht mit 3.981,35 EUR.
- **Übermessen.** Es gilt nur die vorhandene Regel in den Einzelpreisen des Projekts. Sonst geht jede Öffnung in voller Größe ab. Eine Abrechnungsregel nach Norm ist nicht enthalten.
- **Abzüge.** Einzeln ausgewiesen sind Öffnungen in Wandschichten. Aussparungen in Decken und Dächern stehen nur im Rechenweg. Laibungen sind im Bruttowert enthalten, der Sturz ist eine eigene Position.
- **Bauteile ohne Umriss.** Wie bei den Listen öffnet der Klick dann nur das Geschoss.
- **Stände.** Ein Projekt hält höchstens 12 Stände fest. Sie enthalten Mengen, Texte und Gewerke, aber keine Preise. Preisstände folgen mit PLN-10.
- **Mehrere Häuser.** Das Leistungsverzeichnis gilt wie die Baukosten für das aktive Haus.
- **Sprache.** Positionen, PDF und CSV sind deutsch.
- **Rechenzeit.** Bei offenem Fenster rechnet das Leistungsverzeichnis nach jeder Änderung im Vordergrund. Beim Ziehen mit der Maus wartet es bis zum Loslassen. Gemessen ist die Zeit nicht.
- **Wandmengen.** Nach dem Zusammenführen mit BIM-48 wichen nur die Holzwände ab. Der Grund war der fehlende Wandkopf in der Handrechnung, nicht BIM-48.
