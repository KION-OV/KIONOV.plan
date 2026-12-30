# KOS-02 · Baukosten des ganzen Gebäudes

Stand 29. Dezember 2026. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Im ersten Lauf waren zwölf Kostentests gescheitert, bevor sie einen Sollwert erreichten. Die Ursache ist behoben.

## Erster gemeinsamer Lauf

Der Import erkennt die Sprache einer Preisdatei an ihren Einheiten, etwa „St“ und „cad“. Der erfundene Prüfkatalog enthielt nur m², m³ und kg, die in beiden Sprachen gleich heißen. Er ließ sich deshalb nicht einlesen, und alle Tests mit diesem Katalog brachen ab. Der Katalog hat jetzt eine zusätzliche Zeile je Stück. Import, Berechnung und Sollwerte sind unverändert.

In diesem Lauf fehlten noch die Mengen zu Balkonen, Hallen, Vorbauten, Glaswänden und Sparrenlagen samt ihren Tests. Im Lauf vom 29. Dezember sind sie enthalten.

## Was sich ändert

Der Bereich „Mengen und Kosten“ heißt jetzt „Baukosten“ und beginnt mit einer Übersicht über das ganze Gebäude: Summe netto, Kosten je m² Bruttogrundfläche, Anteil ohne Preis und die größten Kostentreiber. Ein Klick auf „Zeigen“ springt zum Bauteil im Plan. Wandschichten, Öffnungen und Rückbau mit Einzelpreisen (MEN-01) stehen unverändert in den Reitern daneben.

## Mengenliste

[`mengenliste.rs`](../../src/mitrechnung/mengenliste.rs) führt alle Bauteile mit dauerhafter Kennung, Menge, Einheit, Dicke und Rechenweg. Ein neues Bauteil braucht eine Zeile in `QUELLEN` und eine Funktion, die vorhandene Zahlen übersetzt. Geometrie rechnet die Liste nicht. Wo ein Modul bisher nur Text lieferte, ist die Zahl herausgelöst und dient jetzt beiden: Bodenaufbau und Plattenabzug, Netze, Erdarbeiten, Dachrand, Flachdach, Begrünung, Fassade und Umbau.

Aus den neueren Modulen kommen dazu:

| Modul | In den Kosten |
|---|---|
| Balkone (BIM-32) | Platte mit Anschluss, Abdichtung, Belag, Geländer, thermische Trennung |
| Dachformen (BIM-36) | Bogenfläche des Tonnendachs, Gratsparren, Kehlsparren, Wechsel, Shedverglasung |
| Dachrand (BIM-13) | Fußpfette und Traufbrett |
| Vorbauten (BIM-38) | Dachfläche, Giebel, Lüftungsflügel, Sonnenschutz, Zugstangen, Rinne und Fallrohr |
| Glaswände und Türen (BIM-39) | Glas, Profillänge, Glastüren, Türen mit Feuer- oder Rauchschutz |
| Innenausbau (BIM-41) | Sockelleisten nach Länge, Doppel- und Hohlböden, abgehängte Decken, Rasterdecken, Revisionsöffnungen |
| Hallen und Garagen (BIM-42) | Wand, Dach, Fugen, Stöße und Stellplätze |

Was schon als eigenes Bauteil im Projekt steht, zählt nur dort. Das betrifft Wände, Fenster und Bodenplatte des Wintergartens, Stützen und Binder der Halle, Glasdächer als Dacheinbau und die Sparren, wenn der Dachtyp eine Sparrenschicht hat. Die gemeinsame Wand zweier Häuser zählt nur beim ersten Haus.

Die Bruttogrundfläche kommt aus „Nutzungseinheiten und Flächen“ (BIM-34). Damit steht überall dieselbe Zahl.

Bestand, Rückbau und Neubau sind getrennt. Bestand kostet nichts. Der festgehaltene Bestand kennt nur Wände, Öffnungen, Leuchten und Luftauslässe. Bei allen anderen Bauteilen in solchen Geschossen fragt der Bereich einmal, ob sie schon stehen.

## Preise zuordnen

Es gilt der Reihe nach:

1. Preis am einzelnen Bauteil aus MEN-01
2. Wahl für den Bauteiltyp aus Bauteilart, Baustoff und Dicke
3. Vorschlag der App, als solcher gekennzeichnet

Eine Wahl gilt für alle gleichen Bauteile. Ein Bauteil kann mehrere Positionen haben, etwa Putz und Anstrich. Vorschläge gibt es nur, wenn Baustoff und Dicke zu einer Position passen. Fehlt eine Mauerdicke im Verzeichnis, gilt die nächste bis 30 mm darüber, und der Text sagt das. Ohne passenden Preis bleibt der Betrag offen und zählt nie als null. Das gilt auch für fremde Währungen und Mengen, die sich nicht bestimmen lassen. Stahlgehalt und Sparrenholz rechnen seit [KOS-04](../KOS-04/Bericht.md) mit gekennzeichneten Annahmen.

Beträge werden je Bauteil und Position auf Cent gerundet und in ganzen Cent addiert. Nebenkosten und Mehrwertsteuer erscheinen nur nach ausdrücklicher Wahl.

Die Preise kommen aus dem Richtpreisverzeichnis (KOS-01). Im Projekt steht nur der Bezug auf die Position, kein Text und kein Preis daraus. Eine neue Ausgabe findet die Position über diesen Bezug wieder. Hat sich ihr amtlicher Text geändert, erscheint eine Warnung. Fehlt das Verzeichnis auf dem Rechner, sagt der Bereich, wo man es lädt. Ein später geladenes Verzeichnis stößt die Rechnung neu an.

Hand und KI-Agent verwenden dieselbe Fachoperation. Jede Übernahme ist ein Schritt im Änderungsverlauf. Projekte ohne Zuordnungen bleiben in der Datei unverändert.

## Geprüft wird

Grundlage ist das [Prüfblatt](Pruefblatt.md). Es entstand vor der Berechnung im Programm und verwendet nur erfundene Preise.

| Test | Inhalt |
|---|---|
| Mengen und Summe | Jede Menge und jeder Betrag des Raums 5,00 × 4,00 m, 12.585,26 EUR netto |
| Fenster verbreitern | Fenster +420,00 EUR, Wand −153,68 EUR, übrige Bauteile gleich |
| Umbau | Rückbau, Neubau, Bestand und ungeklärte Bodenplatte |
| Reihenfolge der Preise | Einzelpreis vor Wahl vor Vorschlag |
| Offene Preise | Kein Verzeichnis, fremde Währung, unbestimmte Menge |
| Vorschläge | Nur bei passender Dicke und passendem Baustoff, Rinne und Fallrohr nach Maß, Estrich mit Mehrdicke |
| Neue Ausgabe | Die Wahl gilt weiter, ein geänderter Text wird gemeldet |
| Doppelboden und Decken | Doppelboden, Hohlboden und Rasterdecke bleiben offen, die abgehängte Gipskartondecke und der keramische Sockel haben je einen Vorschlag |
| Neuere Module | Balkon, Halle mit Garage, Vordach, Glastrennwand, Sockelleiste, Zeltdach, Sheddach, Haustrennwand |
| Datei und Verlauf | Sichern, Öffnen, Rückgängig, Wiederholen, ältere Projekte |
| KI-Agent | Gemeinsamer Prüfablauf für Fachaufträge |
| Speicher und Laufzeit | Nach jedem Abschnitt des Referenzwohnhauses gleich wie neu gerechnet. Ziel unter 0,3 s nach einer Änderung |

Die Laufzeit ist noch nicht gemessen.

## Grenzen

- **Mehrere Häuser.** Gerechnet ist das Haus in der Zeichnung. Der Bereich nennt es und sagt, dass die übrigen Häuser und die Fugen dazwischen nicht mitzählen.
- **Keller und Schornstein.** Abdichtung, Drainage, Lichtschächte, Schornsteine und Feuerstätten (BIM-37) fehlen noch. Das Modul gibt diese Mengen bisher nur als Tabellentext aus.
- **Außenanlagen.** Freianlagen und Außenleitungen (LAND-09, LAND-10) sind nicht in den Baukosten.
- **Neuere Module ohne Vorschlag.** Stand vor [KOS-04](../KOS-04/Bericht.md). Vorbauten, Hallen, Glastrennwände, Glastüren, Türen mit Feuer- oder Rauchschutz, Sparrenholz, Shedverglasung, Doppel- und Hohlböden, Rasterdecken und Revisionsöffnungen erscheinen offen, bis jemand eine Position wählt. Vorschläge gibt es dort nur für Platte und Geländer des Balkons und für keramische Sockelleisten.
- **Sockelleisten aus Holz.** Das Verzeichnis 2026 führt sie nach Metern, aber ohne Preis. Sie bleiben offen.
- **Doppelboden.** Das Verzeichnis 2026 nennt auch dafür keinen Preis. Die Positionen beschreiben zudem Holzspanplatten mit PVC-Belag und passen nicht zum Aufbau in der App.
- **Balkon.** Rinne und Ablauf sind dort nur eine Angabe und haben keine Menge.
- **Positionen ohne Preis.** Im Südtiroler Verzeichnis 2026 hat rund ein Viertel der Positionen keinen Preis, darunter Putz, Holzbau, Dämmung im Erdreich, Trittschalldämmung, Parkett und Abbruch. Sie erscheinen als offen, solange die [Vorausgabe](../KOS-04/Bericht.md) nicht geladen ist.
- **Keine Position gefunden.** Für Erdarbeiten, Sanitär, Elektro, Heizung und Lüftung schlägt die App nichts vor. Ein eigener Preis ist möglich.
- **Gliederung.** Die Bauteilgruppen folgen dem Modell. Eine Gliederung nach DIN 276 oder einer italienischen Norm fehlt, weil die Zuordnung noch nicht belegt ist.
- **Dämmsystem.** Das Verzeichnis führt die Aufpreise nur für gerade Zentimeter ab 10 cm. Andere Dicken rechnen mit dem nächsten geraden Zentimeter darüber, und der Text sagt das. Unter 10 cm bleibt der Preis offen. Die Position gilt laut Verzeichnis auf Mauerwerk. Auf anderem Untergrund den Vorschlag prüfen.
- **Schätzung.** Das Ergebnis ist eine Schätzung aus dem Modell und ersetzt kein Angebot. Baustelleneinrichtung und Gerüst sind nicht enthalten.
