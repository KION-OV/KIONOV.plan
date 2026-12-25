# STR-14 · Übersicht je Fach

Stand 24. Dezember 2026 · zum [Bericht](Vergleich.md)

Grundlage ist die Bibliothek [Tragwerk](../../Tragwerk/Herkunft.md). Die Spalte „Quellen“ nennt Datei und gleichnamigen Ordner unter `Tragwerk/src` mit der Zahl der Rust-Dateien. „Tests“ zählt die geschriebenen Testfunktionen, in Klammern davon nur auf Anforderung laufende. „Fall“ verweist auf die Kennungen in [Faelle.json](Faelle.json).

Eine Zeile mit „nein“ heißt: Der Code ist übernommen, der Vergleich mit STRUCT deckt ihn noch nicht ab.

| Fach | Quellen · Dateien | Tests | Fall | Bekannte Grenze |
| --- | --- | ---: | --- | --- |
| **Gebäudelauf** | | | | |
| FEM und Gleichungslöser | `fem`, `module/gleichungen` · 15 | 12 | P27, alle Fälle | Linear mit Lastschritten, Kontakt und Theorie II. Ordnung je Auftrag. Keine Eigenspannungen aus Bauzuständen |
| System, Übernahme aus PLAN | `plan`, `kplan`, `gebaeude`, `system`, `bilanz`, `lauf` und Geometrie · 31 | 31 (3) | Referenzhaus, Rahmen, Unbestaetigt | Freie Dächer und Baukörper werden nicht übernommen. Im Probelauf von PLAN fehlen Stützen und Träger noch |
| Auswertung und Lastwege | `bauwerkslauf`, `tragweg`, `arbeit`, `stabschnitt`, `auswertung`, `referenz`, `schalenexport` · 56 | 24 (2) | alle Fälle | Hüllwerte sind keine gleichzeitigen Kräfte |
| Netzprüfung | `netzpruefung` · 24 | 19 (6) | Rahmen | Kein Fall mit automatischer Netzfolge oder örtlicher Verdichtung |
| **Einwirkungen** | | | | |
| Kombinationen EN 1990 | `norm`, `einwirkung` · 5 | 2 | alle Fälle | DE und AT, erste Normgeneration |
| Lastmanager, Raumlasten | `lastmanager`, `last`, `streckenlast` · 13 | 4 | nein | Nur die leere Bilanz der übrigen Fälle läuft mit |
| Wind, Schnee, Lastbilder | `lastmodelle`, `gebaeudelasten` · 13 | 3 | nein | Ableitung aus PLAN-Volumen ist im Quellstand unvollständig und nicht an den Lauf angeschlossen |
| **Betonbau** | | | | |
| Stahlbetonträger | `betontraeger` · 8 | 2 | Betontraeger DE, AT | Normalbeton bis C50/60. AT braucht belegte nationale Beiwerte |
| Stahlbetonwand | `betonwand` · 5 | 1 | Betonwand DE, AT | Ebene lotrechte Wände. D-Bereiche, Verankerung und Gesamtstabilität gesondert |
| Stahlbetonstütze | `druckglied` · 3 | 7 | Betonstuetze DE | Ausgesteifte Einzelstütze. Querkraft, Brand und Anschlüsse gesondert |
| Spannbeton | `vorspannung` · 6 | 1 | Vorspannung DE, AT | Freier Einfeldträger mit nachträglichem Verbund |
| Stabwerkmodelle | `stabwerk` · 6 | 1 | Stabwerk DE, AT | Ebenes, gelenkiges Gleichgewichtsmodell |
| **Stahlbau** | | | | |
| Stahlstäbe | `stahlbau` · 7 | 4 | Stahl DE, AT | Doppelt symmetrisch, ungeschwächt, Normaltemperatur |
| Blechträger | `blech` · 8 | 3 | Blechtraeger DE, AT | Erste Normgeneration, folgt der bestätigten Stahlachse |
| Stahlanschlüsse | `stahlanschluss` · 9 | 3 | Stahlanschluss DE, AT | Vorwiegend ruhend. Anschlusssteifigkeit geht nicht in die FEM ein |
| Stützenfüße | `stuetzenfuss` · 10 | 3 | Stuetzenfuss DE, AT | Teilsicherheitsbeiwerte nur im üblichen Hochbaubereich |
| Ermüdung | `stahlermuedung` · 10 | 3 | Stahlermuedung DE, AT | Nur gewählte Rissorte, Nennspannungen |
| Kaltprofile | `kaltprofil` · 13 | 1 | nein | U- und C-Profile ohne Löcher und Zwischensteifen |
| Verbund | `verbund` · 5 | 2 | Verbund DE, AT | Einfeldträger unter Gleichlast, positives Moment |
| Aluminium | `aluminium` · 6 | 2 | Aluminium DE, AT | Elastische Widerstände. Schweißgut und Ermüdung gesondert |
| Knicklast | `knicklast` · 5 | 4 | Knicklast DE, AT | Verzweigungslast, keine Traglast |
| **Holzbau** | | | | |
| Holzstäbe | `holzbau` · 6 | 5 | Holz DE, AT | Ungeschwächte Rechteckstäbe aus Nadelholz |
| Holzdecken | `holzdecke` · 9 | 4 | Holzdecke DE, AT | Örtliche Belagsbiegung gesondert |
| Holzdetails | `holzdetails` · 9 | 4 | Holzdetails DE, AT | FEM rechnet mit dem Bruttostab |
| Holzverbindungen | `holzanschluss` · 8 | 8 | Holzanschluss DE, AT | Ebene Stiftgruppe an geradem Rechteckstab |
| Holztafeln | `holztafel` · 9 | 3 | nein | AT braucht eine gesonderte belegte Bestätigung |
| Brettsperrholz | `brettsperrholz` · 10 | 6 | nein | Aufbauten eines Herstellers, Nutzungsklasse 1 und 2 |
| Holzwerk (KIONOV.timber) | `module/holzwerk` · 23 | 15 (1) | nein | Eigene Eingaben und Ergebnisse, nicht Teil der Rechendaten |
| **Mauerwerk** | | | | |
| Mauerwerkswände | `mauerwerk` · 6 | 3 | Mauerwerk DE, AT | Unbewehrte Rechteckwände, volle Auflagertiefe |
| **Geotechnik** | | | | |
| Flachgründung | `gruendung` · 3 | 2 | Baugrund DE, AT | Je Fundament getrennt, Rechteckkörper |
| Baugrund und Setzung | `baugrund` · 5 | 1 | Baugrund DE, AT | Elastischer Halbraum, keine Rückwirkung auf die FEM |
| Bettung, Lagerlinien, Setzungslinien | `bettung`, `polster`, `linienlager`, `sohllinie` · 11 | 8 (2) | Referenzhaus (Bettung) | Federkissen. Linienlager, Auflagerflächen und Setzungslinien ohne Fall |
| Pfahlgruppen | `pfahlgruppe` · 5 | 1 | Pfahlgruppe DE, AT | Senkrechte Bohrpfähle unter starrer Kopfplatte |
| Stützwände | `stuetzwand` · 5 | 1 | Stuetzwand DE, AT | Ebene Schichten, kohäsionsloser Boden, kein Verdichtungsdruck |
| **Erdbeben** | | | | |
| Antwortspektrum, räumlich | `bebenraum` · 5 | 2 | Erdbeben DE, AT | Nicht modellierte Fassaden und Bauteile fehlen |
| Grundlagen, Ersatzkräfte | `erdbeben` · 9 | 3 | Erdbeben DE, AT (Spektrum) | Das Ersatzkraftverfahren und der Schwingungsvergleich haben keinen Fall |
| **Brand** | | | | |
| Beton | `betonbrand` · 4 | 3 | Betonbrand DE, AT | Einzelne Schnitte, Einheits-Temperaturzeitkurve |
| Stahl | `stahlbrand` · 6 | 3 | Stahlbrand DE, AT | Einheitliche Temperatur, keine Zwangskräfte |
| Holz | `holzbrand` · 8 | 6 | Holzbrand DE, AT | Verbindungen über 60 Minuten gesondert |
| **Übrige Teile** | | | | |
| Bewehrung (KIONOV.rebar) | `module/bewehrung` · 164 | 114 (9) | nein | Eigene Eingaben und Ergebnisse, nicht Teil der Rechendaten |
| Nachweisplan und Prüfbericht | `nachweisplan`, `nachweise`, `pruefbericht` · 26 | 2 | alle Fälle (Nachweisplan) | HTML-Bericht und Prüfmappe werden nicht verglichen |
| KI-Agent | `agent`, `module/agent` · 5 | 4 | nein | Bereitet nur Eingaben vor, rechnet nicht |
| Oberfläche, Ansicht, Einstieg | übrige Dateien · 65 | 36 | nein | Bedienung und Bilder sind nicht Teil des Vergleichs |
| **Summe** | 659 | 366 (23) | | |

Ausgangswert vor diesem Paket, gemeldet von der Koordination: Tragwerk 213, Bewehrung 105, Holzwerk 14 und Agent 3 Tests bestanden, 23 übersprungen, kein Fehlschlag. Für den Stand dieses Pakets ist der Testlauf offen.

Kein Ergebnis dieser Fächer ist eine Freigabe. Die Grenzen sind gekürzt. Vollständig stehen sie in den [Fachanleitungen](../../Tragwerk/docs).
