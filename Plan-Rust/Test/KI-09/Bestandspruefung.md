# KI-09 · Bestand im Modell prüfen

Stand 23. Dezember 2026 · Paket KI-09 · nur synthetische Daten

**Code und Tests sind geschrieben, aber noch nicht übersetzt und nicht ausgeführt.** Übersetzung und Testlauf folgen gesammelt mit den anderen Paketen. Bis dahin ist die Abnahme offen.

## Umfang

Die Bestandsprüfung vergleicht übernommene Bauteile mit den belegten Messungen. Sie nennt zuerst die Lücken, an denen weitere Entscheidungen hängen. Das Modul [`src/bestandspruefung/`](../../src/bestandspruefung.rs) rechnet ohne Modellaufruf, ändert keinen Planwert und erteilt keine Freigabe. Im Projekt entsteht kein neues Datenfeld.

| Kandidat | Geprüfte Merkmale |
| --- | --- |
| Bauteil aus dem Laserscan (AUF-14) | Wandstärke, Länge und Höhe der Wand. Breite, Höhe und Brüstung der Öffnung. |
| Lücke in der Messfläche ohne Bauteil | Einordnung als Fenster, Tür oder geschlossene Wand |
| Wand mit Befund (BIM-18) | Wandstärke, Länge und Höhe |
| Bauteil mit Messung im Feldbuch oder Belegverlauf (AUF-01, AUF-12) | nur das gemessene Merkmal |
| Öffnung in einer Wand, deren Wandstärke geprüft wird | Laibungstiefe, folgt der Wandstärke |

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
6. Bauteilnummer und Merkmal, nur für eine feste Reihenfolge

Verglichen wird je Stufe die Anzahl. Eine einzige Entscheidung zur Fertigung geht deshalb beliebig vielen Planblättern vor. Jede Lücke zählt ihre Entscheidungen namentlich auf und nennt in einem Satz, warum sie vor der nächsten steht. Als kritisch gilt eine Lücke mit mindestens einer Entscheidung aus Stufe 1 oder 2.

## Fachoperation

Hand und Agent verwenden dieselben Operationen ([befehl.rs](../../src/bestandspruefung/befehl.rs)). Der Agent übergibt sie als JSON an `Plan::bestandspruefung_json`.

| Operation | Wirkung |
| --- | --- |
| `pruefen` | Liefert Lücken, Vorschläge und Hinweise. `bauteile` nimmt weitere Wände, Fenster und Türen auf. |
| `kontrollmessung` ohne `marke` | Vorschau: welche Vorschläge sich ändern und welche Lücken bleiben |
| `kontrollmessung` mit `marke` | Übernimmt genau diese Vorschau als Messbeleg, in einem Schritt. Strg+Z nimmt ihn zurück. |

```json
{"befehl":"kontrollmessung","bauteil":101,"merkmal":"wandstaerke","mm":300,"unsicherheit_mm":2,"geraet":"laser","beleg":"Blatt 4"}
```

Die Messung geht denselben Weg wie „Messung ergänzen“ im Quellenfenster. Hat sich das Projekt seit der Vorschau geändert, wird die Übernahme abgewiesen. Trägt der Agent eine Messung ein, steht das im Beleg.

In den Eigenschaften von Wand, Fenster und Tür gibt es dafür den Abschnitt „Bestandsprüfung“. Er zeigt den Stand der Merkmale, die wichtigste Lücke im Projekt mit ihren Entscheidungen und die Eingabe der Kontrollmessung. Der Messwert ist nie mit dem Planwert vorbelegt.

## Referenzfall

Wand 101 ist im Plan 240 mm stark, tatsächlich 300 mm. In ihr liegen Fenster 201 und Tür 202. Wand 102 schließt an. Der Scan enthält zusätzlich eine ungeklärte Lücke und eine mit unbekannter Klasse.

Von Hand gerechnet:

- 240 gegen 300 ± 2 mm: 60 mm Abweichung, größer als 2 mm, also Widerspruch
- 240 gegen 242 ± 2 mm: 2 mm Abweichung, gerade noch belegt
- 240 gegen 242,1 ± 2 mm: 2,1 mm Abweichung, Widerspruch
- 15 Vorschläge im Ganzen: Wand 101 fünf, Fenster vier, Tür drei, Wand 102 drei. Nach der Messung an Wand 101 ändern sich drei davon, die Wandstärke und die beiden Laibungstiefen.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan bestandspruefung::
```

Alle Tests: geschrieben, noch nicht ausgeführt.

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

## Offen

- **Übersetzung und Testlauf.** Beides steht aus.
- **Echte Scanbelege.** Die Tests bauen den Bestandsbeleg als JSON nach. Ein Lauf mit einem Beleg aus der AUF-14-Übernahme fehlt, ebenso der Abgleich mit den neuen Kandidatenklassen aus AUF-15.
- **Wandstärke ins Modell übernehmen.** Die Prüfung nennt den Zielwert. Geändert wird die Wandstärke weiter in den Eigenschaften der Wand.
- **Achslängen nach geänderter Wandstärke.** Die Achslänge einer Scanwand hängt auch an den angesetzten Stärken der Nachbarwände. Sie wird nach einer Korrektur nicht neu aus der Innenkante gerechnet. Der Vorschlag weist darauf hin.
- **Wandbefund ohne dauerhafte Kennung.** BIM-18 verweist über die Bauteilnummer auf die Wand. Eine neue Wand mit derselben Nummer würde den Befund übernehmen.
- **Weitere Merkmale.** Schichtaufbau, Neigung, Nischen, Decken, Stützen und Treppen sind nicht enthalten.
- **Oberfläche.** Der neue Abschnitt ist noch nicht am Bildschirm geprüft. Eine Übersicht aller Lücken als eigenes Fenster fehlt.
- **Agentenkanal.** Die JSON-Operation ist vorhanden, aber noch nicht mit dem Agentenpanel verbunden.
- **Praxistest** an einem echten Aufmaß durch den Nutzer.
