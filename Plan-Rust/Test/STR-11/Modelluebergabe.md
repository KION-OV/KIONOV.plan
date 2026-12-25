# STR-11 · Offenes PLAN-Modell an das Tragwerk übergeben

Stand 24. Dezember 2026 · Paket STR-11 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Typprüfung von `tragwerk` mit Tests läuft ohne Fehler durch.

## Umfang

Stützen, Träger, Decken, Dächer und freie Baukörper stehen in PLAN nur im Projektkopf. Die Ableitung im Tragwerk liest sie jetzt mit Kennung, Lage, Höhe und Maßen. Steifigkeit, Lasten und Nachweise ergänzt sie nicht.

| Bauteil in PLAN | Kennung | Im Tragwerk |
| --- | --- | --- |
| Stütze | `stuetze/1` | Stab von Unter- bis Oberkante, Querschnitt mit Drehung in 90°-Schritten |
| Träger | `traeger/1` | Stab in der Schwerachse, Oberkante unter der Decke wie in PLAN |
| Mehrschichtige oder freie Decke, Boden eines Teilgeschosses | `decke/1` | Fläche in der Mitte der Tragschicht mit ihren Öffnungen |
| Bodenplatte, Vordach, Flachdach als freier Körper | `koerper/…` | Fläche „Freie Platte“ |
| Dachkörper, auch aus einem verbundenen Dach | `koerper/…`, bei Satteldächern mit `/1` und `/2` | je Dachseite eine ebene „Dachfläche“, Bezug auf `koerper/…` oder `dach/…` |
| Kellerkasten | `koerper/…` und `koerper/…/wand/1` | Sohle und „Kellerwand“ in der Wandachse |
| Luftraum | `bereich/…` | Öffnung in jeder Geschossplatte darüber |
| Belegte Tragangabe | wie das Bauteil | Rolle tragend oder nichttragend samt Quelle und Stand |

HEA und HEB kommen als Walzprofil an, nicht als Vollrechteck. PLAN zeichnet sie ohne Ausrundung, der Walzradius der Normreihe ist ergänzt.

## Verhalten

- **Freie Baukörper bleiben offen.** Ohne Ansatz oder Beleg gelten sie nicht als tragend, und der gemeinsame Lauf ist gesperrt. Als Ansatz stehen „Tragende Schale“ und „Ohne eigenen Lastansatz“ mit Begründung bereit. Die Gruppenvorlage schlägt sie nicht als tragend vor.
- **Tragangaben gehen vor.** Sie gelten vor Wanddicke und Bauteilart. Widerspricht eine Angabe den Bauteildaten, bleibt die Rolle offen. Ein belegtes Bauteil ohne Ansatz zählt im Arbeitsblatt weiter als offen, weil Material und Last fehlen.
- **Doppelansatz.** Überschneidet eine freie Platte eine vorhandene Platte in Grundriss und Höhe, steht das als offener Punkt am Bauteil.
- **Änderungen am Modell.** Alle neuen Angaben gehören zum Vergleich der Modellstände. Eine geänderte Stütze oder Tragangabe öffnet das Bauteil wieder.
- **Referenzhaus.** Die Tests vergleichen alle 125 bisherigen Teile und ihre Lasten mit und ohne freie Baukörper. Neu sind Bodenplatte Anbau, Flachdach Anbau und zwei Flächen des Satteldachs, alle offen.

## Herkunft aus PLAN

`Plan::aus_plan()` ist die einzige Abfrage, ob ein Stand aus PLAN stammt. Sie gilt für die geöffnete Projektdatei und für das offene Projekt im Speicher. Beispiel, eigenes Tragwerk und ein Stand ohne Quelle zählen nicht.

| Stelle | Wirkung ohne Projektdatei | Test in beiden Betriebsarten |
| --- | --- | --- |
| `gebaeude.rs` | Gebäudelasten vorbereiten | gleiche Lasten und gleiches System |
| `lastmanager` (Bericht, Serien, Eingabeskizze) | Y-Richtung wie in PLAN | gleiche Lastsummen, gleicher Lastplan, gleiche Skizzen für Raumlast und Einzellaststellungen |
| `system.rs` | eigene Modellkennung gilt | gleiche Kennung, fremder Auftrag bleibt gesperrt |
| `arbeit.rs` | Auftrag und Gebäudeeingabe erreichbar | gleiche Seite |
| `planpunkt.rs` | Stütze an PLAN-Punkt | gleiche Prüfung und Anzeige |
| `raum/rebar.rs`, `raum/szene.rs` | Abgleich mit REBAR, Y-Richtung in 3D | gleiche Meldung und Richtung |
| `druckglied/korbwechsel.rs` | Rücklauf aus REBAR | gleiche Prüfung |
| `app.rs` | Fortschreibung des Entwurfs bei neuem Modellstand | Fortschreibung startet in beiden Fällen, Projektseite zeigt die Auswertung |

Ein Wächtertest sucht im Quelltext nach neuen direkten Abfragen des Dateipfads.

## Abfrage für PLAN

`tragwerk::uebergabe(&abbild, &stop)` liefert `uebernommen` und `nicht_uebernommen`. Jede übernommene Position nennt Kennung, Titel, Art, Geschoss, Beleg und offene Punkte. Jede Meldung nennt Kennung, Titel und Grund. Unlesbare Stützen, Träger und Baukörper halten das Öffnen nicht auf, sie erscheinen in der Liste.

## Grenzen

Als offener Punkt am Bauteil:

- Stahlstützen mit 0° oder 180° Drehung. Der Rechenkern leitet die Stabachsen fest aus der Stabrichtung ab, an rund 20 Stellen von der Steifigkeit bis zum Nachweis. Eine Drehung wäre ein Eingriff in das Rechenverfahren. Das betrifft die Standardlage in PLAN. Der Lauf ist für solche Stützen gesperrt.
- Runde Stützen und Stützen mit schiefer Drehung.
- Öffnungen, Lufträume und Rücksprünge, die eine Platte in mehrere Stücke teilen, sie ganz einnehmen oder ihren Rand nur in einem Punkt berühren. Sie sind nicht abgezogen. In allen anderen Fällen folgt die Kontur dem Ausschnitt, auch am Rand, über dem First und bei überlappenden Öffnungen.
- Holzbalkendecken, gewendelte Treppen, Podesttreppen im Haus und Treppen auf ein Teilgeschoss.
- Mehrschichtige Decken wie bisher, bis Doppelansatz und Lasten der übrigen Schichten geklärt sind.

In der Liste der nicht übernommenen Bauteile:

- Streifen- und Einzelfundamente, freie Podesttreppen, Gauben, Giebelwände an Dachkörpern, Podest und Ausbau im Dachraum.
- Teilgeschosse ohne Decke, Bauteile mit unbekanntem Geschoss und Tragangaben ohne zugehöriges Bauteil.

Außerdem:

- Eine Stütze endet an der Unterkante der Decke, die Schale liegt in deren Mitte. Die Verbindung braucht einen Versatzarm. Die vorhandene Suche nach Versatzarmen ist dafür vorgesehen, an diesen Bauteilen aber nicht geprüft.
- Dachflächen haben keinen automatischen Anschluss an Wände oder Dachplatte.
- Auflasten auf geneigten Flächen gelten vertikal je m² Dachfläche, nicht je m² Grundriss.
- PLAN übergibt den Baustoff als Schlüssel, etwa `B` oder `ST`. Festigkeitsklasse, E-Modul und Wichte trägt die Tragwerksplanung ein.

## Änderungen außerhalb des Pakets

| Datei | Änderung |
| --- | --- |
| `gebaeude.rs`, `lastmanager/bericht.rs`, `lastmanager/serien.rs`, `lastmanager/sicht/raum.rs` | nur die Abfrage der Herkunft |
| `app.rs`, `arbeit.rs`, `planpunkt.rs`, `raum/rebar.rs`, `raum/szene.rs`, `druckglied/korbwechsel.rs` | Abfrage der Herkunft und zugehörige Hinweistexte |
| `lauf.rs` | Test aus STR-14 setzt das Speicherbild |
| `lastmanager/tests.rs`, `app/eingebettet/tests.rs`, `kplan.rs` | Tests angehängt oder eingebunden |
| `Tragwerk/src/lib.rs` | Export von `uebergabe` und ihren Typen |
| `Tragwerk/src/system.rs` | Walzprofil aus dem PLAN-Querschnitt setzen, Herkunft in `System::modell` |
| `Tragwerk/src/ideal.rs` | Testkennung `decke/9` statt `lokal/STRUCT-TEST/decke/9` |

`Cargo.toml` und `Cargo.lock` brauchen keine Änderung.

## Offen

1. Mehrschichtige Decken heißen jetzt `decke/…`, vorher `lokal/<Projekt>/decke/…`. Ältere Entwürfe von KIONOV.struct mit solchen Decken brauchen eine Umsetzung der Kennung (STR-13).
2. Die Bewehrung (`module/bewehrung`) prüft die Herkunft mit eigenen Abfragen aus STR-15. Sie sind unverändert.
3. Der Probelauf aus STR-10 nutzt weiter `Tragwerkskern`. Beim Wechsel auf die Bibliothek muss er den Arten „Freie Platte“, „Dachfläche“ und „Kellerwand“ einen Ansatz geben (STR-14).
4. Eine Oberfläche für die Liste der nicht übernommenen Bauteile fehlt.
5. Fachliche Prüfung an einem echten Projekt steht aus.
6. Eine Profildrehung im Rechenkern braucht ein eigenes Paket mit Vergleichsrechnung.
