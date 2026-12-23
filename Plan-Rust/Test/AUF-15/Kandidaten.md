# AUF-15 · Bauteilkandidaten aus dem Laserscan

Stand 23. Dezember 2026 · nur künstliche Daten

**Prüfstand:** Übersetzt. 17 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Davon liegen 10 im Aufmaßkern und 7 in der App. Der erste Lauf fand einen Fehler: Die Größe einer Messfläche folgte den Achsen des Scans. Im schräg stehenden Raum galten Balken, Kanäle und Rohrpaare deshalb als Raumfläche und fehlten in der Suche. Jetzt zählt die belegte Breite quer zur längsten Richtung. Ein Lauf mit einem echten Scan und der Praxistest fehlen.

## Umfang

| Klasse | Stand |
| --- | --- |
| Stützen, rechteckig und rund | geschrieben, Übernahme als Stütze (CAD-13) |
| Unterzüge, rechteckig unter der Decke | geschrieben, Übernahme als Träger (CAD-13) |
| Sichtbare gerade Rohrleitungen | geschrieben, Bestätigung als Bestand ohne Bauteil |
| Treppen, Dächer, Heizkörper, Sanitärobjekte | offen, siehe unten |

Ein Kandidat nennt Klasse, mögliche andere Klassen, Querschnitt, Achse in Abschnitten, Streuung der Punkte, die Nummern der stützenden Messpunkte und Hinweise für die Prüfung. Baustoff, Medium und Tragwirkung sind aus der Geometrie nicht bekannt und werden nicht behauptet.

| Herkunft | Bedeutung |
| --- | --- |
| gemessen | Von Messpunkten auf beiden Seiten oder entlang des Abschnitts gestützt. |
| abgeleitet | Aus dem Ende einer Nachbarfläche oder der Wandfläche geschlossen, etwa die Tiefe einer Stütze mit verdeckter Rückseite. |
| angenommen | Keine Messpunkte. Verdeckt oder unterbrochen. |

Ein Abschnitt ohne Messpunkte kann nicht als gemessen gespeichert werden. `Kandidat::pruefe` weist das ab, auch in einer von Hand geänderten Projektdatei und auch nach der Bestätigung.

Die Unsicherheit eines Maßes ist ungefähr das Doppelte der Punktstreuung, bei abgeleiteten Maßen zuzüglich des mittleren Punktabstands. Sie beschreibt nur die Passung der Punkte. Fehler von Gerät, Registrierung und Oberfläche sind nicht enthalten.

## Bedienung

Im Scan die Flächen suchen, dann **Bauteile** öffnen.

1. **Bauteile suchen** verwendet die gefundenen Flächen und ihren Suchabstand. Ausgeschlossene Flächen bleiben außen vor.
2. **Vormerken** legt die neuen Kandidaten offen im Projekt ab. Der Scan muss mit seiner Lage im Projekt stehen.
3. Kandidat in der Ansicht anklicken oder in der Liste wählen. Durchgezogene Achsen sind gemessen, gestrichelte angenommen.
4. Bei Stütze und Unterzug den Typ wählen. Es gibt keine Vorauswahl, weil der Baustoff nicht messbar ist.
5. **Prüfen** zeigt die Wirkung, **Bestätigen** führt sie aus. **Verwerfen** verlangt einen Grund. Beides lässt sich wieder öffnen und mit Strg+Z zurücknehmen.

Stellen, die zu keiner Klasse sicher passen, erscheinen als „offen“ mit Ort und Grund.

## Übernahme

Alle Änderungen laufen über `laserscan::kandidaten::Vorgang` ([vorgang.rs](../../src/laserscan/kandidaten/vorgang.rs)). `anwenden` ist die Vorschau ohne Seiteneffekt, `ausfuehren` ein zurücknehmbarer Schritt. Der KI-Agent verwendet dieselben Vorgänge als JSON (`bestaetigen`, `verwerfen`, `oeffnen`). Gemessene Kandidaten kann er nicht selbst einreichen.

Eine Stütze entsteht über die vorhandenen Aufträge des Tragwerks (`Stuetzen`, `Querschnitt`, bei Bedarf `Hoehe`), ein Unterzug über `Traeger` und `Querschnitt`. Das Ergebnis ist ein gewöhnliches Bauteil mit gemessenem Querschnitt. Der Messbefund bleibt daneben unverändert. Weicht das Bauteil später davon ab, nennt die Prüfung beide Maße.

Die Übernahme verlangt, dass der gemessene Boden höchstens 20 mm neben der Höhe des aktiven Geschosses liegt und die Lage des Scans im Plan bekannt ist. Eine Leitung wird als Bestand bestätigt. Ihre verdeckten Abschnitte bleiben Annahme.

## Erkennung und Grenzwerte

Die Werte sind Einstellungen dieses Verfahrens und keine Normwerte.

| Klasse | Verlangt |
| --- | --- |
| Stütze | Boden und Decke erfasst, durchgehend lotrechte Punkte, Rechteck mit Flächen in zwei Richtungen oder mindestens 100° Kreisbogen, 10 cm bis 1,20 m (rund ab 16 cm). Liegen im Grundriss Bodenpunkte, gilt die Stelle als Nische. |
| Unterzug | Unterseite und mindestens eine Seite, die bis an die Decke reicht, Breite 8 cm bis 1 m, Länge mindestens 1 m. Fluchtende Stücke mit gleichem Querschnitt werden bis 3 m Abstand verbunden, das Stück dazwischen ist Annahme. |
| Leitung | Gerader Zylinder von 8 bis 170 mm, mindestens 120° des Umfangs und 40 cm Länge sichtbar. Lücken bis 3 m bleiben Annahme. Höchstens 14 Leitungen je Suche. |

Bekannte Grenzen:

- Ohne erfasste Decke gibt es keine Stützen und Unterzüge, nur Leitungen.
- Ein Rohr, das dicht an der Wand liegt, verschwindet teilweise in der Wandfläche und wird dann nicht gefunden. Bei 8 mm Suchabstand betrifft das Punkte bis 24 mm vor der Wand.
- Ein raumhoher Schacht oder ein Möbel mit gleichem Umriss sieht wie eine Stütze aus, eine Verkofferung wie ein Unterzug, ein Handlauf wie eine Leitung. Die Hinweise nennen das.
- Gemessen wird die sichtbare Oberfläche einschließlich Putz oder Dämmung.
- Wird ein Bauteil gelöscht und seine Nummer von Hand neu vergeben, kann ein bestätigter Kandidat auf das neue Bauteil zeigen.

## Tests

Alle Fälle bestanden:

```sh
cargo test --locked --offline --release -p aufmasskern kandidaten::
cargo test --locked --offline --release -p kionov-plan laserscan::kandidaten::
```

Prüfraum ([beispiel.rs](../../Aufmasskern/src/kandidaten/beispiel.rs)): 6,00 × 4,52 × 2,60 m, um 17° gedreht und verschoben, bis 3 mm Rauschen je Achse und 1500 Störpunkte. Darin eine Stütze 30 × 24 cm mit verdeckter Rückseite, eine Rundstütze Ø 28 cm mit 50 cm Lücke im Schaft, ein Unterzug 24 × 35 cm, zwei Rohre Ø 28 mm, davon eines von 2,10 bis 3,20 m ohne Messpunkte, und ein Fallrohr Ø 110 mm. Nische und Schrank dürfen kein Bauteil werden.

| Test | Prüft |
| --- | --- |
| `bestaetigte_stuetze_ist_mit_gemessenem_querschnitt_aenderbar` | **Abnahme.** Vorschau gleich Ergebnis, Querschnitt, Lage und Drehung aus der Messung, danach Änderung auf 35 × 25 cm, Rücknahme und Wiederholung. |
| `ueberdeckte_leitung_bleibt_annahme` | **Abnahme.** Der verdeckte Teil bleibt nach Bestätigung, Speichern und Laden Annahme. Eine Umdeutung in der Datei wird abgewiesen. |
| `unterzug_wird_traeger_mit_gemessener_hoehe` | Querschnitt, Länge und Anschluss an die Decke. |
| `fehlender_typ_falsches_geschoss_und_offene_lage` | Fehlender oder falscher Typ, 50 mm Höhenversatz, Scan ohne Lage im Plan. |
| `verwerfen_oeffnen_und_doppelt_vormerken` | Zustandswechsel, doppelte und fremde Kandidaten, gelöschtes Bauteil. |
| `alte_projekte_und_agentenauftrag` | Projekte ohne das neue Feld, JSON des KI-Agenten. |
| `ausgeduennter_scan_zeigt_dieselben_bauteile` | Dieselben Bauteile im ausgedünnten Scan der Ansicht. |
| `technikraum_mit_luecken_und_stoerpunkten` | Alle Bauteile des Prüfraums, Maße auf 5 mm, abgeleitete Tiefe auf 10 mm. |
| `doppeltes_rauschen_und_viele_stoerpunkte` | 6 mm Rauschen und 4000 Störpunkte, Maße auf 8 mm. |
| `grosse_koordinaten_aendern_das_ergebnis_nicht` | Landeskoordinaten im Bereich von Millionen Metern. |
| `ohne_decke_bleiben_stuetzen_und_unterzuege_offen` | Fehlende Decke wird als offen genannt. |
| `haengender_kanal_wird_kein_unterzug` | Kanal 20 cm unter der Decke. |
| `unterbrochener_unterzug_behaelt_die_luecke_als_annahme` | 1 m Unterbrechung. |
| `ausgleich_trifft_kreis_und_zylinder_genau` | Von Hand nachvollziehbar: acht Punkte auf einem Kreis mit 15 cm Radius. Grenzfall mit zu wenigen Punkten. |
| `luecke_zwischen_laeufen_wird_eigener_abschnitt` | Von Hand nachvollziehbar: Punkte bis 0,20 und ab 0,50 m. |
| `verdecktes_stueck_laesst_sich_nicht_als_gemessen_ausgeben`, `eingaben_und_abbruch` | Ungültige Daten und Abbruch. |

### Vorab-Rechnung

Das Verfahren wurde vor der Umsetzung in einem getrennten Python-Entwurf an einem gleich aufgebauten Raum gerechnet. Das ersetzt keinen der Tests oben. Der Entwurf nimmt die großen Raumflächen als bekannt an und enthält nicht alle Regeln, unter anderem nicht die Nischenprüfung und das Verbinden von Unterzügen.

| Maß | Soll | Entwurf |
| --- | --- | --- |
| Stützenbreite | 300 mm | 300 mm |
| Stützentiefe, abgeleitet | 240 mm | 234 bis 238 mm |
| Rundstütze | 280 mm | 280 mm |
| Unterzug | 240 × 350 mm | 240 × 350 mm |
| Rohre | 28 mm | 28,1 bis 28,5 mm |
| Fallrohr | 110 mm | 110 mm |

Mit einem Mindestbogen von 90° meldete der Entwurf in einer Variante zwei falsche Leitungen in Raumecken. Die Grenze steht deshalb bei 120°. Damit blieben im Entwurf genau die drei vorhandenen Rohre übrig.

## Offen

- **Bau und Tests** laufen gemeinsam am Ende. Die Oberfläche wurde noch nicht angesehen.
- **Echte Scans.** Alle Grenzwerte sind nur an künstlichen Punktwolken gewählt. Eine Messreihe an bekannten Bauteilen fehlt.
- **Treppen und Dächer.** Stufen und Dachflächen ließen sich aus Ebenen herleiten, brauchen aber eigene Regeln für Lauf, Podest, First und Traufe. Nicht begonnen.
- **Heizkörper und Sanitärobjekte.** Form und Größe allein trennen sie nicht verlässlich von Möbeln. Dafür fehlen Bildmerkmale oder geprüfte Vergleichsformen.
- **Leitungsnetz.** Bögen, Abzweige und die Übernahme in ein Netz fehlen. Medium und Nennweite müsste ein Mensch ergänzen.
- **Weitere Formen.** Stahlprofile, Vouten und sich kreuzende Unterzüge werden nicht aufgelöst. Kreuzende Unterzüge bleiben als offene Stelle stehen.
- **Agentenkanal.** Der JSON-Auftrag ist vorhanden, aber noch nicht im Agentenbereich angeschlossen.
