# STR-07 · Bemessungslauf für Beton

Stand 25. Dezember 2026 · Paket STR-07, Fach Beton · nur synthetische Daten

**Prüfstand:** Die letzte fehlerfreie Typprüfung von `tragwerk` samt Tests gilt für den Stand `3d3119b`. **Für die Übernahme des Umzugszweigs (`75da737`) und für `flaechen_erneuern` samt Tests steht die Typprüfung noch aus. Alle Tests sind geschrieben, ihr Lauf in der Koordination ist offen.** Laufzeiten an einem ganzen Gebäude sind nicht gemessen.

## Ergebnis

`bemessung/beton.rs` sucht für Wände, Decken, Träger und Stützen aus Stahlbeton Maße und Bewehrung. Jeder Vorschlag hat den vorhandenen Nachweis mit den Schnittgrößen des bestätigten Laufs vollständig durchlaufen. Es kam kein Rechenverfahren dazu, und kein Zahlenwert eines Nachweises wurde geändert.

**Decken erhalten einen Vorschlag, sind aber derzeit nie annehmbar.** Die Fläche kennt keine Angabe „Durchstanzen nicht erforderlich“, deshalb bleibt dieser Punkt offen. Siehe „Offene Punkte“.

## Suche je Bauteil

Vorlage ist die vorhandene Fachangabe des Bauteils mit Material, Regelwerten und Belegen. Fehlt sie, nennt der Vorschlag die fehlende Angabe und enthält keine Werte.

| Bauteil | Gesucht | Reihenfolge | Vollständiger Nachweis |
| --- | --- | --- | --- |
| Wand | Dicke, senkrechte und waagerechte Stäbe, beidseitig gleich | Dicke ab Modellmaß in Schritten von 2 cm, je Dicke zuerst Stäbe bis zum Durchmesser der Vorlage, dann nach Stahlmenge | `betonwand` |
| Decke | Dicke, untere und obere Matte, je Matte beide Richtungen gleich | Dicke in Schritten von 2 cm, je Dicke nach Stahlmenge | Flächenbemessung im Bewehrungsmodul mit Schub, Verformung, Durchstanzen und Deckung, soweit dort angelegt |
| Träger | Höhe, Stäbe unten und oben, Bügel | Höhe in Schritten von 5 cm, je Höhe nach Stahlvolumen | `betontraeger` |
| Stütze | Breite, Höhe, Randstäbe, Bügel | Querschnitte nach Betonfläche, je Querschnitt zuerst vier Eckstäbe, dann nach Stahlmenge | `druckglied` |

- **„Kleinster Kandidat“ heißt:** zuerst das kleinste Betonmaß ab dem Modellmaß, dann die kleinste Stahlmenge im Raster. Dünner als im Modell wird nie vorgeschlagen.
- **Vorauswahl:** Kandidaten scheiden an bekannten kritischen Stellen früh aus. Dafür rechnen dieselben Einzelnachweise. Beim Träger kommt eine Schranke aus dem Momentengleichgewicht dazu.
- **Deckel:** Nach 80 vollständigen Nachweisen je Bauteil endet die Suche offen, mit den Gründen.
- **Einbaubarkeit:** Lichte Abstände und Lagen prüft der jeweilige Nachweis. Bei Trägern und Stützen muss sich zusätzlich der räumliche Korb auslegen lassen. Kollisionen zwischen verschiedenen Bauteilen, etwa im Rahmenknoten, prüft die Suche nicht.
- **Brand:** Liegen Brandangaben für Träger, Stütze oder Wand vor, rechnet der Brandnachweis mit dem Kandidaten nach. Ist Brand vorgeschrieben und ohne Angabe, bleibt der Vorschlag offen.

## Quellen

| Wert | Herkunft |
| --- | --- |
| Stabdurchmesser 8 bis 32 mm | Nenndurchmesser nach DIN 488-2 |
| Mindest- und Höchstbewehrung, Grenzabstände, Beiwerte | Fachangabe des Bauteils und vorhandene Regeln der Nachweise |
| Raster für Maße, Stückzahl und Abstände, Deckel von 80 Läufen | Festlegung für die Suche, keine Normvorgabe |

Diese Herkunft steht auch an jedem Vorschlag.

## Entscheidungen

- **Neue Dicke, alte Schnittgrößen:** Die Schnittgrößen stammen immer aus dem bestätigten Lauf. Bei der Wand bleiben Netz, Eigengewicht und Schnittbilanz deshalb beim gerechneten Modell. Jeder Vorschlag mit neuem Betonmaß verlangt nach der Annahme einen neuen Gebäudelauf.
- **Rissbewehrung der Wand:** Der Wert in der Wandangabe gilt für die dortige Dicke und den dortigen Durchmesser. Bei größerer Dicke oder größeren Stäben bleibt der Beleg offen.
- **Mindestbewehrung des Trägers in Österreich:** Bei neuer Höhe bleibt der eingetragene Wert offen.
- **Zwischenstäbe der Stütze:** Ihre Halterung braucht einen Beleg. Vier Eckstäbe kommen deshalb zuerst, auch wenn eine andere Teilung weniger Stahl hätte.
- **Feste Hinweise der Verfahren** stehen als „Grenze des Nachweises“ unter den Quellen. Fehlende Angaben und nicht geführte Nachweise stehen immer unter `offen`.

## Übergabe an den Bemessungslauf

Das Format folgt STR-18. Die Stütze liefert ihre einzelne Eingabe, Wand und Träger liefern die Eingabe des Fachs mit den Einträgen des Bauteils. Maße heißen „Dicke“, „Breite“ und „Höhe“ und stehen auch dann im Vorschlag, wenn sie gleich bleiben.

STR-18 rechnet Vorschläge in einer Kopie des Gebäudes wiederholt durch. Wand, Träger und Stütze lesen ihre Schnittgrößen aus dem jeweils übergebenen Lauf. Vorschläge mit offenen Belegen kommen nicht in die Kopie. Das Zusammenspiel beider Zweige ist noch nicht getestet.

**Decken in weiteren Durchläufen:** Die Fläche trägt die Schnittgrößen des Laufs, aus dem sie übernommen wurde. `bewehrung::Stand::flaechen_erneuern` bringt sie in der Kopie auf den neuen Lauf. Dahinter steht der vorhandene Abgleich: Netz, Dicke und Schnittgrößen kommen aus dem Flächenauszug des Tragwerks, Bewehrung und Belege bleiben, die Bestätigung entfällt. Zurück kommen die Kennungen der erneuerten Flächen und die Gründe für den Rest. Eine nicht erneuerte Decke bleibt offen.

## Änderungen außerhalb des eigenen Bereichs

Alle Stellen sind im Code mit STR-07 gekennzeichnet, außer den drei Zeilen im Bewehrungsmodul.

| Datei | Änderung |
| --- | --- |
| `betonwand.rs`, `betontraeger.rs`, `druckglied.rs` | binden die Suchdatei aus `bemessung/beton/` ein, weil die Eingaben gekapselt sind |
| `betonwand/nachweis.rs`, `betonwand/netz.rs` | nehmen neben der zu prüfenden Dicke das gerechnete Modell entgegen. Der bisherige Aufruf rechnet unverändert |
| `nachweisplan.rs` | Abfrage, ob ein Nachweis vorgeschrieben ist |
| `betonwand/test.rs`, `betontraeger/test.rs`, Tests in `druckglied.rs` | Beispielmodelle für die neuen Tests sichtbar |
| Bewehrungsmodul: `flaechen.rs`, `flaechen/tests.rs`, `lib.rs` | Einbindung der neuen Datei `flaechen/bauteilsuche.rs` |

`bemessung.rs` und die anderen Fächer sind unverändert.

## Tests mit Handrechnung

| Bauteil | Erwartung | Nächstkleinerer Kandidat |
| --- | --- | --- |
| Wand 24 cm | Ø 12 / 150, Bedarf 700 mm²/m, vorhanden 754 | Ø 12 / 175 mit 646 mm²/m fällt durch |
| Decke 24 cm | Oben Ø 8 / 150, Bedarf aus dem Rissmoment 301 mm²/m, vorhanden 335. Unten Ø 8 / 100 wegen des Vergleichs für schräge Risse, 0,76 | Oben Ø 8 / 175 mit 287 mm²/m, unten Ø 8 / 125 mit 1,19 |
| Träger 30/60, 6 m | Bügel Ø 8 / 200, Bedarf 0,210 mm²/mm, vorhanden 0,251. Längsstäbe über M = 128,6 kNm | Bügel Ø 8 / 250 fällt durch, ebenso die 25 nächstleichteren Kandidaten |
| Stütze 40/40, 675 kN | 4 Ø 14, Ausnutzung 0,98 aus unabhängiger Streifenintegration | 4 Ø 12 mit 1,06 fällt durch |

Dazu je Bauteil ein Fall, in dem das Betonmaß wachsen muss, und einer, in dem eine fehlende Angabe sperrt. Weitere Tests: Eine Fläche ohne passenden Auszug bleibt beim alten Lauf. Die Übernahme eines neuen Laufs prüft ein Test nur, wenn `REBAR_WANDABGLEICH_ORDNER` auf die synthetischen Berichte zeigt. Die Schnittgrößen der Wand bleiben bei neuer Dicke gleich, die Vorauswahl des Trägers streicht in Stichproben nichts Ausreichendes, unvollständige Brandangaben sperren.

## Offene Punkte

1. **Durchstanzen bei Decken:** In der Flächenangabe fehlt „nicht erforderlich, weil …“ mit Beleg. Erst damit kann ein Deckenvorschlag annehmbar werden.
2. **Brand bei Decken:** Der Brandnachweis der Fläche übernimmt den Kandidaten noch nicht und bleibt offen, sobald er vorgeschrieben ist oder Brandangaben vorliegen.
3. **Decken in weiteren Durchläufen:** Der Bemessungslauf ruft `flaechen_erneuern` noch nicht auf. Er braucht dafür nach jedem Zwischenlauf den Flächenauszug, der ein vollständiges `Ergebnis` voraussetzt. STR-18 übernimmt die Funktion dafür. Bis dahin meldet die Decke, dass ihre Schnittgrößen neu zu übernehmen sind.
4. **Feld für Hinweise:** `Vorschlag` hat keinen Platz für Grenzen des Verfahrens. Ein eigenes Feld `hinweise` in `bemessung.rs` wäre klarer als der Eintrag unter den Quellen.
5. **Nicht gesucht werden:** Träger mit räumlichem Korb, die Höhe von Plattenbalken, Stützen mit eingegebenen Schnittgrößen, Fundamente und Rahmenknoten.
6. **Stütze:** Querkraft, Stöße, Anschlüsse und Gebrauchszustand führt der vorhandene Nachweis nicht. Der Vorschlag nennt das als Grenze.
