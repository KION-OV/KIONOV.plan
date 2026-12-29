# PLN-10 · Kostenfortschreibung

**Stand 29. Dezember 2026:** Umgesetzt. Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Prüfbilder der Fenster sind noch nicht aufgenommen.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.csv). Sie sind von Hand gerechnet und lagen vor der Umsetzung fest. Nur die Holzwand wurde nach dem ersten gemeinsamen Testlauf berichtigt, weil die Fläche zwischen Dachplatte und Dachunterseite fehlte. Den Rechenweg nennt der [Bericht zu PLN-09](../PLN-09/Bericht.md). Alle Preise, Kurse und Budgets im Prüfblatt und in den Tests sind erfunden.

## Was neu ist

**Kostenstände.** Ein Stand hält Mengen, Einheitspreise und Beträge je Bauteil unter einem Namen fest. Getrennt davon stehen Preisstand (Ausgabe des Preisverzeichnisses), Währung und Kurs je Preis, die Prozentsätze für Nebenkosten und Mehrwertsteuer, die Variante und bei mehreren Häusern das gerechnete Haus. Neben dem Entwurf lässt sich auch eine gemerkte Variante festhalten.

**Vergleich.** Zwischen zwei Ständen oder einem Stand und heute zeigt PLAN je Gewerk und Position den Anteil aus geänderter Menge, aus geändertem Preis und aus geändertem Wechselkurs, dazu neue und entfallene Positionen. Aufschläge stehen getrennt.

**Budget und laufender Baupreis.** Beim Zeichnen steht neben dem Baupreis, wie viel bis zum Budget noch frei ist oder wie weit es überschritten ist. Ohne Budget steht dort der Unterschied zum letzten Stand. In den Einzelheiten erklären kurze Sätze den Grund, zum Beispiel: „Bis zum Budget von 34.200 € sind es noch 227 €. Bei 3 Bauteilen fehlt noch ein Preis. Der Abstand wird also eher kleiner.“

**Wechselkurse.** Eigene Preise in fremder Währung zählten bisher nie mit. Jetzt zählen sie, sobald ein Kurs mit Quelle und Datum eingetragen ist. Ohne Kurs bleibt der Betrag offen.

**Keine zweite Rechnung.** Mengen und Beträge kommen fertig aus dem Leistungsverzeichnis (PLN-09) und damit aus den laufenden Baukosten. Es gibt nur eine Liste von Ständen. Das Leistungsverzeichnis nutzt dieselbe.

## Regel für den gemeinsamen Anteil

Ändern sich Menge und Preis zugleich, entsteht ein Betrag, der zu beidem gehört: Mehrmenge mal Preisunterschied. PLAN rechnet so:

- **Mengenanteil** = (neue Menge − alte Menge) × **alter** Preis
- **Preisanteil** = **neue** Menge × (neuer Preis − alter Preis)

Der gemeinsame Anteil gehört damit zum Preis. Dafür gibt es vier Gründe:

1. **Der Mengenanteil hängt nur vom Entwurf ab.** Er bleibt gleich, egal wie sich die Preise danach entwickeln. Wer zeichnet, sieht genau die Folge seiner Änderung.
2. **Er lässt sich am festgehaltenen Stand nachrechnen**, denn der alte Preis steht dort.
3. **Neue und entfallene Bauteile folgen derselben Regel.** Ein weiteres Fenster in einer bestehenden Position zählt zum alten Preis, eine entfallene Position ebenso. Eine neue Position hat keinen alten Preis und zählt zum neuen.
4. **Es bleibt kein dritter Posten übrig**, den man erklären müsste.

Den gemeinsamen Anteil hälftig zu teilen wäre ebenso möglich. Dann würde aber eine Preisänderung den Mengenanteil verändern.

Bei fremder Währung kommt der Kurs als dritter Schritt dazu: zuerst die Menge zu altem Preis und altem Kurs, dann der Preis in seiner Währung zum alten Kurs, zuletzt der Kurs.

**Auf den Cent genau.** Gerechnet wird je Bauteil in ganzen Cent. Der letzte Anteil ist immer der Rest. Die Summe aller Anteile ist deshalb ohne Rundungsdifferenz „heute minus damals“, je Bauteil, Position, Gewerk und im Ganzen.

**Aufschläge.** Nebenkosten und Mehrwertsteuer sind kein Preis einer Position. Zuerst zählt die Folge der anderen Baukosten zu den alten Prozentsätzen, dann die Änderung der Prozentsätze.

**Fehlende Preise.** Hat nur eine Seite einen Betrag, steht der Unterschied unter „Preis fehlte auf einer Seite“ und nie unter Preis, neu oder entfallen. Fehlt der Preis auf beiden Seiten, bleibt der Unterschied offen und die Position wird gezählt.

## Abnahme von Hand

### Fensterpreis und Wandfläche zugleich

Neubau des Referenzwohnhauses. Das Nordfenster im Obergeschoss bei x = 1,80 m wird 2,01 statt 1,51 m breit. Der Fensterpreis steigt von 480 auf 490 EUR je m². Die Holzwand im Obergeschoss (120 mm) kostet unverändert 110 EUR. Ein Anstrich mit 12 EUR kommt dazu, eine Schutzfolie mit 3 EUR entfällt. Die Trennwand und die Holzwände des Anbaus (100 mm) haben keinen Preis.

Das geänderte Fenster:

| | Menge | Preis | Betrag |
|---|---:|---:|---:|
| Damals | 1,51 × 1,385 = 2,09135 m² | 480 | 1.003,85 |
| Heute | 2,01 × 1,385 = 2,78385 m² | 490 | 1.364,09 |

Mengenanteil: 2,78385 × 480 = 1.336,25, minus 1.003,85 = **332,40 EUR**. Preisanteil: 1.364,09 − 1.336,25 = **27,84 EUR**. Zusammen 360,24 EUR, genau die Differenz. Die übrigen 18 Fenster ändern nur den Preis: 7 × 20,91 + 7 × 13,99 + 2 × 34,76 + 56,72 + 22,82 = 393,36 EUR.

PLAN führt je Fensterart eine eigene Position. Die Zeile „Fenster“ fasst sie zusammen.

| Position | Damals | Heute | Menge | Preis | Neu, entfallen |
|---|---:|---:|---:|---:|---:|
| Fenster | 19.886,75 | 20.640,35 | +332,40 | +421,20 | |
| Holzwand | 12.097,51 | 12.021,33 | −76,18 | 0,00 | |
| Anstrich | | 1.311,42 | | | +1.311,42 |
| Schutzfolie | 329,93 | | | | −329,93 |
| Trennwand | offen | offen | | | |
| **Summe** | **32.314,19** | **33.973,10** | **+256,22** | **+421,20** | **+981,49** |

256,22 + 421,20 + 981,49 = **1.658,91 EUR** = 33.973,10 − 32.314,19.

**Aufschläge.** Damals 8 % Nebenkosten und 10 % Mehrwertsteuer auf beides: 2.585,14 + 3.489,93 = 6.075,07 EUR. Heute 10 % und 10 %: 3.397,31 + 3.737,04 = 7.134,35 EUR. Mit den alten Sätzen wären es heute 6.386,95 EUR. Also 311,88 EUR durch andere Baukosten und 747,40 EUR durch den anderen Prozentsatz. Mit Aufschlägen sind es zusammen 2.718,19 EUR mehr.

### Entfallen, neu, ohne Preis, andere Währung

Frei erfundene Stände ohne Modell:

| Position | Damals | Später | Anteile |
|---|---|---|---|
| Fenster | 10 m² × 400 = 4.000 | 12 m² × 450 = 5.400 | Menge 2 × 400 = +800, Preis 12 × 50 = +600 |
| Wand | 80 m² × 90 = 7.200 | 76,5 m² × 90 = 6.885 | Menge −315 |
| Vordach | 1 × 1.800 | entfällt | −1.800 |
| Markise | | 2 × 650 | +1.300 |
| Naturstein | 5 m² × 100 CHF × 1,05 = 525 | 6 m² × 110 CHF × 1,10 = 726 | Menge +105, Preis +63, Kurs +33 |
| Treppe | 1 Stück ohne Preis | 1 × 5.200 | Preis fehlte: +5.200 |
| Geländer | 6,5 m ohne Preis | 6,5 m ohne Preis | offen, eine Position |
| **Summe** | **13.525** | **19.511** | **+5.986**, davon vergleichbar +786 |

Die Baukosten sind also nur um 786 EUR gestiegen. 5.200 EUR stehen nur deshalb mehr in der Summe, weil der Preis der Treppe damals fehlte.

## Bedienung

„Kosten vergleichen …“ steht im Projektbrowser und in den Einzelheiten der Baukosten über den Kennzahlen, „Kostenfortschreibung“ in der Befehlssuche. Das Fenster hat drei Bereiche: Vergleich, Stände, Budget und Kurse.

Ein Klick auf eine Position oder ein Bauteil öffnet das Geschoss und wählt das Bauteil aus. Gibt es das Bauteil nicht mehr, zeigt der Grundriss gestrichelt, wo es stand. Festhalten, Löschen, Budget und Kurs sind je ein Schritt für Strg+Z. Fenster und KI-Agent (Fachauftrag „Kostenfortschreibung“) nutzen dieselbe Fachoperation. Der KI-Agent kann den Vergleich auch erklären, ohne etwas zu ändern. Einen Kurs trägt er nur mit Quelle und Datum aus dem Auftrag ein.

Die CSV-Ausgabe legt einen Ordner mit der Übersicht und einer Zeile je Bauteil und Anteil an. Mehr und weniger haben eigene Spalten ohne Vorzeichen.

## Was im Projekt steht

Ein Stand speichert die Einheitspreise und Beträge seines Tages. Das ist nötig, damit er bei einem neuen Preisverzeichnis gleich bleibt. Kurztexte und Langtexte des Preisverzeichnisses speichert er nicht. Projekte ohne Stand, Budget und Kurs bleiben in der Datei unverändert. Stände aus PLN-09 lassen sich weiter öffnen und nach Mengen vergleichen. Für den Kostenvergleich fehlen ihnen die Beträge, das steht dann im Fenster.

## Tests

`src/kostenfortschreibung/tests.rs` und `src/fensterprobe/kostenstandbild.rs`.

| Prüfung | Inhalt |
|---|---|
| Handrechnung | Beide Tabellen oben gegen das Prüfblatt, dazu die Aufschläge |
| Differenz | Summe der Anteile je Bauteil, Position, Gewerk und im Ganzen auf den Cent gleich, auch bei Dritteln, halben Cent und rückwärts |
| Fehlende Preise | Offen auf einer oder beiden Seiten, auch wenn das Bauteil dadurch unter einer anderen Position steht |
| Preisverzeichnis | Ein festgehaltener Stand bleibt nach einem neuen Verzeichnis gleich, der Unterschied ist reiner Preisanteil |
| Währung | Ohne Kurs offen, mit Kurs gerechnet, anderer Kurs als eigener Anteil, verschiedene Währungen nie verrechnet |
| Variante | Gemerkte Variante festhalten, der laufende Baupreis vergleicht den Entwurf nicht mit ihr |
| Laufender Baupreis | Sätze und Beträge unter und über dem Budget, ohne Budget, ganz ohne Preise |
| Klick | Jede Änderung führt zu Geschoss und Bauteil, ein entferntes Fenster steht gestrichelt im Grundriss |
| Speichern | Ältere Stände lesbar, Speichern und Öffnen, je ein Schritt im Verlauf |
| Ausgabe | Mehr minus Weniger ergibt die Differenz, keine gesperrten Zahlen |
| KI-Agent | Vorschlag, Übernahme, Rücknahme und Auskunft |

Für die Fensterprobe sind fünf Bilder vorbereitet: Vergleich, entfallenes Fenster, Stände, Budget mit fehlendem Kurs, überschrittenes Budget.

## Grenzen

- **Geänderter Preis oder andere Leistung.** Ein anderer Einzelpreis oder eigener Preis bei gleicher Leistung ist eine Preisänderung. Eine andere Preisposition ist eine neue Leistung: Die alte entfällt, die neue kommt dazu. PLAN nennt dann die Position, in der dieselben Bauteile jetzt stehen.
- **Wechsel der Währung.** Kostet eine Leistung heute in einer anderen Währung, zählt der Unterschied zum Preis und nicht zum Kurs.
- **Preisbasis.** PLAN rechnet Preise nicht auf ein anderes Jahr um und verwendet keinen Baupreisindex.
- **Budget.** Es gibt ein Budget für das Projekt, keine Teilbudgets je Gewerk. Es gilt mit oder ohne Aufschläge.
- **Offene Preise.** Der Abstand zum Budget gilt nur für Bauteile mit Preis. Das steht dabei.
- **Lage entfernter Bauteile.** Flächen erscheinen als umschließendes Rechteck. Bauteile ohne eigenen Umriss öffnen nur das Geschoss. Ist auch das Geschoss entfernt oder umbenannt, erscheint ein Hinweis.
- **Varianten.** Die Variante wird mit den heutigen Preisen des Projekts festgehalten, denn Preise gelten für das ganze Projekt.
- **Mehrere Häuser.** Ein Stand gilt für das Haus, das beim Festhalten aktiv war. Stände verschiedener Häuser lassen sich nicht vergleichen.
- **Anzahl.** Ein Projekt hält höchstens 12 Stände fest, gemeinsam mit dem Leistungsverzeichnis.
- **Rechenzeit.** Der laufende Vergleich mit dem letzten Stand kommt zur Rechnung der Baukosten im Hintergrund dazu. Bei offenem Fenster rechnet er zusätzlich im Vordergrund. Gemessen ist beides nicht.
- **Einlesen von Angeboten.** Preise aus Angeboten oder einem Austauschformat lassen sich nicht einlesen. Dazu ist zuerst das Format zu klären, siehe Bericht zu [PLN-09](../PLN-09/Bericht.md).
- **Wandmengen.** Die Holzwand reicht über der Dachplatte bis zur Dachunterseite und zählt dort mit, siehe Bericht zu PLN-09.
