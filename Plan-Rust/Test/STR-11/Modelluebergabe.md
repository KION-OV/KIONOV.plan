# STR-11 · Offenes PLAN-Modell an das Tragwerk übergeben

Stand 25. Dezember 2026 · Paket STR-11 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1940 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 430 bestanden, 13 übersprungen. Bewehrung 147 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Ein Test im Hauptprogramm schlug fehl, weil er bei nichttragenden Wänden eine Kontur erwartete. Berichtigt besteht er im nicht optimierten Bau. Die Typprüfung von `tragwerk` mit Tests läuft ohne Fehler durch.

## Umfang

Stützen, Träger, Decken, Dächer und freie Baukörper stehen in PLAN nur im Projektkopf. Die Ableitung im Tragwerk liest sie jetzt mit Kennung, Lage, Höhe und Maßen. Steifigkeit, Lasten und Nachweise ergänzt sie nicht.

| Bauteil in PLAN | Kennung | Im Tragwerk |
| --- | --- | --- |
| Stütze | `stuetze/1` | Stab von Unter- bis Oberkante, Querschnitt in der Lage aus PLAN, auch schief gedreht |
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

## Profildrehung

PLAN dreht Stützen im Grundriss. Das Tragwerk übernimmt den Winkel als `profildrehung` am Bauteil. Damit rechnen auch Walzprofile in der Standardlage von PLAN und schief stehende Rechteckstützen. Breite und Höhe gelten in den gedrehten Achsen.

- **Eine Quelle für die Achsen.** `System::netz` legt den Winkel im Netz ab. Steifigkeit, Lasten, Biegelinie, Schnittgrößen, Knicklast, Nachweise, Fußplatte, Fundament, Bewehrungsabgleich und 3D-Bild fragen dieselben Achsen ab.
- **Ohne Drehung unverändert.** Bei 0° gelten dieselben Achsen wie bisher. Der gespeicherte Stand erhält kein zusätzliches Feld. Rechteckstützen mit 0°, 90°, 180° und 270° behalten ihre bisherigen Maße.
- **Nur lotrechte, gerade Stäbe.** An Trägern, Flächen und Kurven weist der Lauf eine Drehung ab.
- **Veraltet bei Änderung.** Eine geänderte Drehung hebt die Bestätigung von Rechenmodell, Lastansatz und Holzwerkteil auf. Nachweiseingaben lassen sich nur auf gleich gedrehte Stäbe kopieren. Ohne Drehung bleiben vorhandene Bestätigungen gültig.
- **Schutz vor Verwechslung.** Schnittgrößen gibt es nur, wenn Bauteil und Netz dieselbe Drehung haben.

Blechträger- und Aluminiumnachweis sind mit Drehung zulässig, weil Schnittgrößen, Steifigkeit und örtliche Lasten in den Achsen des Profils vorliegen. Je ein Test stellt das vorhandene Beispiel mit 90° Drehung lotrecht auf und verlangt dieselben Ergebnisse. Der Verbundträger braucht einen waagrechten Stab. Dort weist schon der Lauf die Drehung ab.

Die Tests rechnen eine Kragstütze zum Vergleich: 90° gegen denselben Stab mit getauschten Maßen, vier Winkel gegen die geschlossene Lösung der schiefen Biegung, die Knicklast nach Euler und die Lage gegen den Drehsinn von PLAN. Eine getrennte Nachrechnung in Python mit demselben Elementansatz trifft die Sollwerte der Biegung mit weniger als 1e-12 Abweichung. Der Testlauf in Rust steht aus.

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

Die Fachakten (`module.rs`) nutzen dieselbe Abfrage.

## Abfrage für PLAN

`tragwerk::uebergabe(&abbild, &stop)` liefert `uebernommen` und `nicht_uebernommen`. Jede übernommene Position nennt Kennung, Titel, Art, Geschoss, Beleg und offene Punkte. Jede Meldung nennt Kennung, Titel und Grund. Unlesbare Stützen, Träger und Baukörper halten das Öffnen nicht auf, sie erscheinen in der Liste.

Die Projektseite des Tragwerks zeigt unter „Nicht aus PLAN übernommen“ jedes fehlende Bauteil mit Titel, Grund und Kennung. Fehlt keines, steht das dort ebenfalls.

## Grenzen

Als offener Punkt am Bauteil:

- Runde Stützen. Der Vollkreis ist im Tragwerk nicht hinterlegt.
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
| `Tragwerk/src/lib.rs` | Export von `uebergabe` und ihren Typen, Testmodul |
| `Tragwerk/src/system.rs` | Walzprofil aus dem PLAN-Querschnitt setzen, Herkunft in `System::modell`, Profildrehung |
| `fem/`, `stabschnitt.rs` | Stabachsen mit Profildrehung, ohne Drehung wie bisher |
| `bilanz.rs` | Drehung am Querschnitt aus PLAN |
| `aluminium`, `bauwerkslauf`, `bemessung/gruendung`, `blech`, `holzbau`, `kaltprofil`, `knicklast`, `netzpruefung`, `referenz`, `stabwerk`, `stahlbau`, `stuetzenfuss`, `tragweg`, `raum`, `druckglied/korbwechsel.rs`, `module.rs` | nur der Aufruf der Stabachsen |
| `arbeit.rs`, `raum/aenderung.rs` | Drehung in Anzeige, Vergleich und Ausgabe |
| `module.rs` | Herkunft über `Plan::aus_plan()`, Drehung im Prüfwert des Holzwerkteils |
| `lastansatz.rs`, `nachweisplan/vorlage.rs` | Drehung im Prüfwert und beim Kopieren von Nachweiseingaben |
| `auswertung.rs` | Liste der nicht übernommenen Bauteile |
| `Tragwerk/src/ideal.rs` | Testkennung `decke/9` statt `lokal/STRUCT-TEST/decke/9` |

`Cargo.toml` und `Cargo.lock` brauchen keine Änderung.

## Offen

1. Der Testlauf steht aus, einschließlich der Vergleichsrechnung zur Profildrehung.
2. Die fachliche Prüfung an einem echten Projekt steht aus.

Durch andere Pakete erledigt:

- STR-13 setzt alte Deckenkennungen beim Einlesen eines Entwurfs um.
- STR-14 lässt freie Platten, Dachflächen und Kellerwände im Probelauf ohne Ansatz und nennt sie unter „Nicht enthalten“.
