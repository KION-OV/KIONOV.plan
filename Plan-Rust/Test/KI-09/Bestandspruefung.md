# KI-09 · Bestand im Modell prüfen

Stand 23. Dezember 2026 · Paket KI-09 · nur synthetische Daten

**Prüfstand**

- **Erste Fassung:** Übersetzt. 12 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler.
- **Erweiterung** um Scankandidaten, Fenster „Bestandslücken“ und Tests mit Belegen aus der Übernahme: geschrieben, noch nicht übersetzt und nicht ausgeführt. Auch die 12 früheren Tests liefen mit dem erweiterten Code noch nicht.
- Der Praxistest an einem echten Aufmaß fehlt.

## Umfang

Die Bestandsprüfung vergleicht übernommene Bauteile mit den belegten Messungen. Sie nennt zuerst die Lücken, an denen weitere Entscheidungen hängen. Das Modul [`src/bestandspruefung/`](../../src/bestandspruefung.rs) rechnet ohne Modellaufruf, ändert keinen Planwert und erteilt keine Freigabe. Kontrollmessungen an Scankandidaten stehen im Projektfeld `kontrollen`. In älteren Projekten fehlt es und gilt dann als leer.

| Kandidat | Geprüfte Merkmale |
| --- | --- |
| Bauteil aus dem Laserscan (AUF-14) | Wandstärke, Länge und Höhe der Wand. Breite, Höhe und Brüstung der Öffnung. |
| Lücke in der Messfläche ohne Bauteil | Einordnung als Fenster, Tür oder geschlossene Wand |
| Wand mit Befund (BIM-18) | Wandstärke, Länge und Höhe |
| Bauteil mit Messung im Feldbuch oder Belegverlauf (AUF-01, AUF-12) | nur das gemessene Merkmal |
| Öffnung in einer Wand, deren Wandstärke geprüft wird | Laibungstiefe, folgt der Wandstärke |
| Stütze aus dem Scan (AUF-15) | Einordnung, Breite und Tiefe oder Durchmesser |
| Unterzug aus dem Scan (AUF-15) | Einordnung, Breite und Höhe |
| Leitung aus dem Scan (AUF-15) | Einordnung, Durchmesser und Verlauf |

## Scankandidaten

Verglichen wird mit dem Querschnitt im Modell, sobald der Kandidat als Bauteil bestätigt ist. Vorher gilt das Maß aus dem Scan ([bauteilscan.rs](../../src/bestandspruefung/bauteilscan.rs)).

- Ohne Bauteil zählen beide Unsicherheiten: `|Scan − Messung| > Unsicherheit Scan + Unsicherheit Messung + 0,0005 mm` ist ein Widerspruch. Mit Bauteil zählt nur die Unsicherheit der Messung.
- Ein am Scan gemessenes Maß gilt als „Aus Messung, ohne Kontrolle“. Ein aus der Umgebung abgeleitetes Maß bleibt eine Annahme.
- **Verdeckte Abschnitte bleiben Annahme.** Weder die Bestätigung als Bestand noch eine Messung am sichtbaren Teil ändert daran etwas. Eine Messung am Verlauf wird abgewiesen.
- Eine unbekannte Klasse erscheint als „Nicht eingeordnet“, ohne geprüfte Maße. Ein unbekannter Bearbeitungsstand lässt den Kandidaten ebenfalls offen.
- Verworfene Kandidaten erscheinen nicht. Ein offener Kandidat trägt noch keine Entscheidungen. Nach der Bestätigung zählen Auflager zwischen Träger und Stütze zur Detailplanung, Grundriss und IFC-Übergabe zu den Unterlagen.

## Fenster „Bestandslücken“

Der Befehl „Bestandslücken“ und der Knopf „Alle Lücken …“ in den Eigenschaften öffnen die Liste aller offenen Stellen in der Reihenfolge unten ([uebersicht.rs](../../src/bestandspruefung/uebersicht.rs)). Zu jeder Lücke stehen dort Grund, nächster Schritt, betroffene Entscheidungen, Belege und die Begründung für ihren Platz.

- „Im Plan zeigen“ wechselt bei Bedarf das Geschoss und wählt das Bauteil. Ein Kandidat ohne Bauteil wird an seiner Lage im Plan gezeigt. Ist die Lage des Scans offen, öffnet sich der Scan.
- Kontrollmessungen lassen sich dort eintragen, bei Wand, Fenster und Tür nur im aktiven Geschoss. Messungen an Scankandidaten lassen sich mit Grund verwerfen.
- Ein Filter zeigt nur Lücken mit Folgen für Ausführung oder Detail.
- Unter 861 px Breite wechseln sich Liste und Details ab.

## Stand eines Merkmals

| Stand | Bedeutung | Offen |
| --- | --- | --- |
| Widerspruch | Messung und Plan weichen stärker ab als die Messunsicherheit, oder zwei Messungen passen nicht zusammen. | ja |
| Messung veraltet | Das Bauteil liegt nicht mehr dort, wo gemessen wurde. | ja |
| Nicht eingeordnet | Lücke im Scan ohne Bauteil, auch bei unbekannter Klasse | ja |
| Angenommen | Planwert ohne Messung | ja |
| Aus Messung, ohne Kontrolle | Der Planwert stammt aus dem Scan oder wurde nach einer Messung angepasst. | nein |
| Belegt | Eine unabhängige Messung passt innerhalb ihrer Unsicherheit. | nein |

- Verglichen wird wie bei den Bauteilquellen: Eine Abweichung zählt, wenn `|Plan − Messung| > Unsicherheit + 0,0005 mm` gilt.
- Unabhängig ist eine Messung, wenn der heutige Planwert schon vor ihr feststand.
- Eine Bestätigung von Hand und ein Agentenvorschlag ersetzen keine Messung. Eine verworfene Messung zählt nicht mehr.
- Die Wandstärke aus einem Scan bleibt eine Annahme, weil eine Messfläche nur eine Wandseite zeigt.
- Messpunkte auf beiden Wandseiten (BIM-18) erscheinen als Hinweis auf die Wandstärke. Sie schließen die Lücke nicht, weil zu ihnen keine Unsicherheit gespeichert ist. Punkte gelten bis 10 mm Abstand in Station und Höhe als Paar. Dieser Wert ist eine Festlegung für den Hinweis, keine Normvorgabe.

## Reihenfolge der Lücken

Es gibt keine Punktzahl. Zwei Lücken werden der Reihe nach verglichen, das erste ungleiche Kriterium entscheidet ([rangfolge.rs](../../src/bestandspruefung/rangfolge.rs)):

1. Entscheidungen zu **Fertigung und Umbau**: Fertigungsmaß im Feldbuch, geplanter Abbruch, beauftragte Instandsetzung
2. Entscheidungen der **Detailplanung**: offener Detailauftrag, Wandaufbau, Fensterdetail, Typ, Ausstattung, Wandbekleidung
3. **Pläne, Mengen und Kosten**: Planblatt, bepreiste Position, Mengen
4. Stand in der Reihenfolge der Tabelle oben
5. Zahl der weiteren Vorschläge, die dieselbe Messung klärt
6. Bauteil- oder Kandidatennummer und Merkmal, nur für eine feste Reihenfolge

Verglichen wird je Stufe die Anzahl. Eine einzige Entscheidung zur Fertigung geht deshalb beliebig vielen Planblättern vor. Jede Lücke zählt ihre Entscheidungen namentlich auf und nennt in einem Satz, warum sie vor der nächsten steht. Als kritisch gilt eine Lücke mit mindestens einer Entscheidung aus Stufe 1 oder 2.

## Fachoperation

Hand und Agent verwenden dieselben Operationen ([befehl.rs](../../src/bestandspruefung/befehl.rs)). Der Agent übergibt sie als JSON an `Plan::bestandspruefung_json`.

| Operation | Wirkung |
| --- | --- |
| `pruefen` | Liefert Lücken, Vorschläge und Hinweise. `bauteile` nimmt weitere Wände, Fenster und Türen auf. |
| `kontrollmessung` ohne `marke` | Vorschau: welche Vorschläge sich ändern und welche Lücken bleiben |
| `kontrollmessung` mit `marke` | Übernimmt genau diese Vorschau als Messbeleg, in einem Schritt. Strg+Z nimmt ihn zurück. |
| `messung_verwerfen` | Nimmt eine Kontrollmessung an einem Scankandidaten mit Grund aus der Wertung, ebenfalls mit Vorschau und `marke`. Sie bleibt im Projekt stehen. |

```json
{"befehl":"kontrollmessung","bauteil":101,"merkmal":"wandstaerke","mm":300,"unsicherheit_mm":2,"geraet":"laser","beleg":"Blatt 4"}
{"befehl":"kontrollmessung","kandidat":3,"merkmal":"tiefe","mm":240,"unsicherheit_mm":2,"geraet":"bandmass","beleg":"Blatt 5"}
{"befehl":"messung_verwerfen","messung":1,"grund":"Putz mitgemessen"}
```

Die Messung an Wand, Fenster und Tür geht denselben Weg wie „Messung ergänzen“ im Quellenfenster. Hat sich das Projekt seit der Vorschau geändert, wird die Übernahme abgewiesen. Trägt der Agent eine Messung ein, steht das im Beleg.

In den Eigenschaften von Wand, Fenster und Tür gibt es dafür den Abschnitt „Bestandsprüfung“. Er zeigt den Stand der Merkmale, die wichtigste Lücke im Projekt mit ihren Entscheidungen und die Eingabe der Kontrollmessung. Der Messwert ist nie mit dem Planwert vorbelegt.

## Referenzfall

Wand 101 ist im Plan 240 mm stark, tatsächlich 300 mm. In ihr liegen Fenster 201 und Tür 202. Wand 102 schließt an. Der Scan enthält zusätzlich eine ungeklärte Lücke und eine mit unbekannter Klasse.

Von Hand gerechnet:

- 240 gegen 300 ± 2 mm: 60 mm Abweichung, größer als 2 mm, also Widerspruch
- 240 gegen 242 ± 2 mm: 2 mm Abweichung, gerade noch belegt
- 240 gegen 242,1 ± 2 mm: 2,1 mm Abweichung, Widerspruch
- 15 Vorschläge im Ganzen: Wand 101 fünf, Fenster vier, Tür drei, Wand 102 drei. Nach der Messung an Wand 101 ändern sich drei davon, die Wandstärke und die beiden Laibungstiefen.

Stütze K-01 mit 300 ± 3 mm Breite aus dem Scan, Kontrollmessung mit ± 2 mm:

- Ohne Bauteil: 305 mm weicht 5 mm ab, erlaubt sind 3 + 2 mm, also belegt. 305,1 mm ist ein Widerspruch.
- Mit 300 mm im Modell: 302 mm ist belegt, 302,1 mm ein Widerspruch.

Der Test rechnet diese Grenzen zusätzlich in ganzen Mikrometern nach, unabhängig vom Programm.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan bestandspruefung::
```

### Erste Fassung

Alle 12 Tests bestanden im gemeinsamen Lauf.

| Test | Soll prüfen |
| --- | --- |
| `falsche_wandstaerke_bleibt_ungeklaert` | **Abnahme 1.** Offen ohne Messung, trotz Bestätigung und bei widersprechender Messung. Geschlossen erst nach Korrektur des Plans, belegt erst nach neuer Kontrolle. |
| `kontrollmessung_aendert_genau_die_verknuepften_vorschlaege` | **Abnahme 2.** Genau drei Vorschläge ändern sich, die anderen zwölf bleiben gleich. Rücknahme stellt Projekt und Bericht wieder her. |
| `grenzfall_genau_an_der_messunsicherheit` | 242 und 238 mm belegt, 242,1 und 237,9 mm im Widerspruch |
| `widersprechende_messungen_erst_nach_dem_verwerfen_geklaert` | Zwei unvereinbare Messungen, Verwerfen, neue Messung |
| `verschobenes_bauteil_macht_die_messung_ungueltig` | Messung an früherer Lage |
| `unbekannte_klassen_und_defekte_belege_bleiben_vertraeglich` | Unbekannte Klasse und Felder, defekte Belege, eingezeichnete Lücke, fremde Kennung |
| `reihenfolge_folgt_den_entscheidungen_und_nennt_den_grund` | Beauftragter Schaden rückt die Nachbarwand nach vorn, mit Begründung |
| `reihenfolge_ist_keine_summe` | Jedes Kriterium einzeln, in beiden Richtungen |
| `wandbefund_gibt_nur_einen_hinweis_auf_die_wandstaerke` | Beidseitige Messpunkte schließen die Lücke nicht |
| `hand_und_json_sind_dieselbe_operation` | Gleicher Beleg und gleicher Bericht, Vorschau ohne Änderung |
| `veraltete_vorschau_und_falsche_eingaben_ohne_nebenwirkung` | Veraltete Marke, ungültige Werte und unbekannte Befehle |
| `feldbuch_und_projekt_ohne_aufmass` | Musterhaus mit 5973 ± 2 mm bei 6000 mm im Plan. Projekt ohne Aufmaß ohne Lücken. |

### Erweiterung

Geschrieben, noch nicht ausgeführt.

| Test | Soll prüfen |
| --- | --- |
| `echter_scanbeleg_wird_vollstaendig_gelesen` | Beleg aus der AUF-14-Übernahme der künstlichen Wohnung: 15 Bauteile, Höhen, Öffnungen und die verdeckte Stelle gegen den Bauplan des Scans. Umbenannte Felder fallen hier auf. |
| `neue_klasse_im_echten_beleg_bleibt_nicht_eingeordnet` | Derselbe Beleg mit einer neuen Klasse |
| `kontrollmessung_an_einer_wand_aus_dem_scan` | Nur Wandstärke und Laibungen dieser Wand ändern sich, Rücknahme |
| `echte_stuetze_von_der_suche_bis_zur_kontrolle` | AUF-15-Suche, Bestätigung, Messung, Korrektur, neue Kontrolle, Speichern und Öffnen |
| `echte_leitung_behaelt_ihren_verdeckten_abschnitt` | **Abnahme.** Verdeckter Abschnitt bleibt nach der Bestätigung eine Annahme |
| `scankandidaten_zeigen_was_gemessen_abgeleitet_und_verdeckt_ist` | Stand je Merkmal, verworfene Kandidaten |
| `grenzfall_am_scankandidaten_mit_gegenrechnung` | Grenzen aus dem Referenzfall mit unabhängiger Rechnung |
| `kontrollmessung_am_kandidaten_aendert_nur_dieses_mass` | Eine Messung ändert genau ein Merkmal, Rücknahme |
| `ueberdeckte_leitung_bleibt_in_der_pruefung_annahme` | Bestätigung und Messung am sichtbaren Teil belegen den Verlauf nicht |
| `unbekannte_klasse_bleibt_nicht_eingeordnet` | Neue Klassen, Formen und Bearbeitungsstände |
| `andere_form_und_geloeschtes_bauteil_bleiben_offen` | Runde statt rechteckige Stütze, gelöschtes Bauteil |
| `auflager_bestimmt_die_reihenfolge_der_stuetzen` | Stütze unter einem Träger vor gleicher Stütze ohne Last |
| `messung_verwerfen_json_und_speicherform` | JSON-Weg, Speicherform, unzulässige Aufträge |
| `alle_luecken_in_vier_breiten_mit_sprung_zum_bauteil` | Fenster bei 1440, 1280, 1024 und 720 px, Sprung zur Wand |
| `sprung_wechselt_das_geschoss` | Bauteil in einem anderen Geschoss, gelöschtes Bauteil |
| `sprung_zu_kandidaten_mit_und_ohne_lage` | Bildmitte am Kandidaten, Scan bei offener Lage |

Die Scans sind künstlich. Echt ist der Weg von der Punktwolke über die Übernahme bis in das Projekt.

## Offen

- **Erweiterung übersetzen und testen.** Alle Tests des Pakets müssen mit dem erweiterten Code laufen.
- **Wandstärke ins Modell übernehmen.** Die Prüfung nennt den Zielwert. Geändert wird die Wandstärke weiter in den Eigenschaften der Wand.
- **Achslängen nach geänderter Wandstärke.** Die Achslänge einer Scanwand hängt auch an den angesetzten Stärken der Nachbarwände. Sie wird nach einer Korrektur nicht neu aus der Innenkante gerechnet. Der Vorschlag weist darauf hin.
- **Wandbefund ohne dauerhafte Kennung.** BIM-18 verweist über die Bauteilnummer auf die Wand. Eine neue Wand mit derselben Nummer würde den Befund übernehmen.
- **Weitere Merkmale.** Schichtaufbau, Neigung, Nischen, Decken und Treppen sind nicht enthalten. Bei Scankandidaten fehlen Lage und Länge der Achse, Baustoff, Medium und Nennweite.
- **Neue Nummer nach dem Löschen.** Ein neues Bauteil kann die Nummer einer gelöschten Stütze erhalten. Der Kandidat würde dann mit diesem Bauteil verglichen.
- **Oberfläche.** Der Abschnitt in den Eigenschaften und das Fenster „Bestandslücken“ sind noch nicht am Bildschirm geprüft.
- **Agentenkanal.** Die JSON-Operation ist vorhanden, aber noch nicht mit dem Agentenpanel verbunden.
- **Praxistest** an einem echten Aufmaß durch den Nutzer.
