# STR-14 · Ein Rechenkern und der Vergleich mit STRUCT

Stand 25. Dezember 2026 · Grundlage [Bibliothek Tragwerk](../../Tragwerk/Herkunft.md) aus KIONOV.struct `278eefb` · Ausgangsstand PLAN `098c401`

**Im reinen Umzugsstand sind alle 58 Fälle gleich.** STRUCT `278eefb` und die Bibliothek `86802bf` liefern dieselben 2 366 730 Zahlen, ohne Toleranz verglichen. Ein zweiter Lauf ergab dasselbe.

**Im zusammengeführten Stand `8ac9b7b` nach der zweiten Bemessungsrunde weicht keine verglichene Zahl ab.** 51 Fälle unterscheiden sich nur durch ein neues Textfeld. Die beiden Fälle zum Referenzhaus lehnt er wie erwartet ab, dort wurden hier keine Zahlen verglichen. Einzelheiten stehen unter [Ergebnis im zusammengeführten Stand](#ergebnis-im-zusammengeführten-stand).

## Was sich geändert hat

PLAN rechnet nur noch mit der Bibliothek Tragwerk. Der frühere Auszug `Tragwerkskern` ist entfernt.

| Bisher | Jetzt |
| --- | --- |
| `Tragwerkskern/src/lauf.rs` | [`Tragwerk/src/lauf.rs`](../../Tragwerk/src/lauf.rs), öffentlich als `tragwerk::lauf` |
| `Tragwerkskern/gleichungen` | [`Tragwerk/module/gleichungen`](../../Tragwerk/module/gleichungen) |
| Test und Daten des Referenzhauses | [`Tragwerk/tests`](../../Tragwerk/tests) |
| Übrige Tests des Auszugs | bereits wortgleich in der Bibliothek vorhanden |

Der Probelauf in PLAN nutzt denselben Ablauf wie der Arbeitsplatz und die Kommandozeile. Bedienung und Anzeige bleiben gleich. Kommen weitere Auswertungen hinzu, die der Probelauf nicht zeigt, bricht er mit deren Namen ab und lässt nichts stillschweigend weg.

Öffentlich ist nur, was PLAN braucht: Lauf, System, Lager, Zuordnung, Einwirkungen, `Plan`, `Bauteil`, `Punkt`, `Bettung` und die Regionen.

## Vergleich starten

Voraussetzung sind Node ab 22.5 und zwei fertige Programme. STRUCT wird aus einem sauberen Stand `278eefb` gebaut. Offene Änderungen im Arbeitsordner von STRUCT würden den Vergleich verfälschen.

```
cargo build --release --offline -p tragwerk --bin tragwerk-pruefung
```

Aufruf aus `Plan-Rust`:

```
node --no-warnings Test/STR-14/Vergleich.cjs --struct <kionov-struct.exe> --tragwerk <tragwerk-pruefung.exe> --ausgabe <neuer Ordner>
```

Der Ordner enthält danach alle Rechendaten sowie `Ergebnis.md` und `Ergebnis.json` mit den Prüfsummen beider Programme. Er gehört nicht ins Repository. Ohne `--ausgabe` löscht das Werkzeug seine Dateien wieder.

| Option | Wirkung |
| --- | --- |
| `--fall Holz,P27` | nur Fälle, deren Kennung so beginnt |
| `--faelle <Ordner>` | zusätzliche Entwürfe, bei Bedarf mit `.kplan` daneben |
| `--zeitgrenze <s>` | Grenze je Programmaufruf, Vorgabe 900 Sekunden |
| `--selbsttest` | prüft Werkzeug und Fälle, ohne ein Programm zu starten |

Beide Programme laufen je Fall gleichzeitig und mit einem eigenen leeren Benutzerordner. Mit STRUCT für beide Angaben lässt sich vorab prüfen, ob STRUCT selbst bei jedem Lauf dieselben Werte liefert.

## Was verglichen wird

58 Aufträge. Welcher Fall zu welchem Fach gehört, steht in der [Übersicht](Uebersicht.md).

| Gruppe | Fälle |
| --- | --- |
| Testbau P27 | Eingangskontrolle und Netzstufen 2, 4 und 6 |
| Referenzhaus aus PLAN | DE und AT, je zwölf Lastfälle |
| Zweites Gebäude | DE und AT, zwei Geschosse, 8 Stützen, 8 Träger, Kontrollnetz und zwei Geschossschnitte |
| Beton, Stahl, Holz, Mauerwerk, Geotechnik, Erdbeben, Brand | 49 Entwürfe, bis auf die Stahlbetonstütze je DE und AT |
| Gegenprobe | geänderter E-Modul ohne neue Bestätigung, beide müssen mit derselben Meldung ablehnen |

Ein Fall gilt nur dann als gleich, wenn alle Punkte zutreffen:

- Beide Programme rechnen. Zwei gleiche Fehlermeldungen genügen nur in der Gegenprobe.
- Jede Zahl, jeder Text und jedes Feld stimmt überein. Zahlen werden ohne Toleranz verglichen, auch `0` und `-0` gelten als verschieden.
- Der Nachweis des Fachs steht im Ergebnis. Beim Referenzhaus sind es außerdem zwölf Lastfälle.

[Faelle.json](Faelle.json) nennt jeden zugelassenen Unterschied einzeln:

| Liste | Zulässig ist | Stand |
| --- | --- | --- |
| `ausnahmen` | ein Wert in einem Fall, mit Pfad, beiden Werten und Grund | leer |
| `neueFelder` | ein Text an genau einem Pfad, den STRUCT nicht kennt, mit Grund und Quelle | `/caseMethod` |
| `ablehnungen` | eine Absage des Tragwerks mit genau dieser Meldung, während STRUCT rechnet, mit Grund und Quelle | Referenzhaus DE und AT |

Eine Zahl an der Stelle eines neuen Textfelds ist ein Fehler. Das gilt auch für jedes andere zusätzliche oder fehlende Feld. Erwartete Ablehnungen zählen getrennt und nie als gleich. Trifft ein Eintrag nicht mehr zu, meldet das Werkzeug ebenfalls einen Fehler. Den reinen Umzugsstand `86802bf` vergleicht man deshalb mit dem Werkzeug aus `ba6e7d2`.

**Sperren beachten.** Ein Fach kann statt eines Ergebnisses einen Grund nennen, etwa weil eine Bestätigung zu einem älteren Rechenstand gehört. Sind beide Programme gleich gesperrt, ist der Fall gleich, das Fach aber nicht oder nur zum Teil gerechnet. Das Werkzeug zählt solche Fälle und nennt die Gründe.

## Ergebnis im reinen Umzugsstand

Lauf vom 25. Dezember 2026.

Beide Programme wurden auf demselben Rechner aus sauberen Quellständen gebaut, STRUCT ohne jede Änderung.

| | Fälle |
| --- | ---: |
| Gleich | 58 |
| Abweichend | 0 |
| Davon mit Sperren | 6 |

In allen 49 Fachentwürfen hat das jeweilige Fach gerechnet. Die sechs Sperren stehen in „Stützenfuß“, „Stahlermüdung“ und „Knicklast“, je DE und AT. Dort fehlen Eingaben für die zusätzliche Bemessung des Stahlprofils. Sie gehört nicht zu diesen Entwürfen.

Beim ersten Lauf zählte das Werkzeug auch die Pfahlgruppen als gesperrt. Dort heißt ein Eingabefeld „block“. Übernommene Eingaben zählen jetzt nicht mehr.

Gleiche Zahlen belegen den Umzug. Sie sind kein fachlicher Nachweis der Rechenverfahren.

## Ergebnis im zusammengeführten Stand

Zwei Läufe am 25. Dezember 2026 gegen dasselbe Programm von STRUCT. Beide Prüfprogramme hat die Koordination gebaut.

| Stand | Prüfprogramm, SHA-256 | Gleich | Abweichend | Abgelehnt wie erwartet |
| --- | --- | ---: | ---: | ---: |
| `1470aed` | `1b2214e9cdcffcd3e58327e1d8dca33434ce9c6d8eded465a8103826001039c3` | 56 | 0 | 2 |
| `8ac9b7b`, zweite Bemessungsrunde | `fec9bdd5a62cfd8b568261fee79f3814618f01db7a0095f54bfdc19e68818d76` | 56 | 0 | 2 |

**Die zweite Runde ändert in diesen Fällen nichts.** Alle Ergebnisdateien beider Stände sind Byte für Byte gleich. Die folgende Aufteilung gilt deshalb für beide.

| | Fälle |
| --- | ---: |
| Ohne Unterschied: vier Fälle zum Testbau P27 und die Gegenprobe | 5 |
| Zahlen gleich, ein zusätzliches Textfeld | 51 |
| Vom Tragwerk abgelehnt | 2 |

Verglichen wurden 1 931 360 Zahlen ohne Toleranz. Die übrigen 435 370 des ersten Laufs gehören zum Referenzhaus. Die sechs Sperren sind unverändert.

| Fall | Wert | Ursache | Bewertung |
| --- | --- | --- | --- |
| 51 Fälle: das zweite Gebäude und alle Fachentwürfe | `caseMethod` fehlt in STRUCT, im Tragwerk steht etwa „12 Fälle einzeln direkt gelöst“ | STR-04 (`ab0e7d3`) nennt das Rechenverfahren in den Rechendaten und im Bericht | Zusätzliche Angabe. Ohne dieses Feld stimmen die Ausgaben überein. |
| Referenzhaus DE und AT | „koerper/K-18f178d8761ddfa4-278c-518 fehlt in der Bilanz“ | STR-11 liest vier weitere Teile, der Entwurf kennt sie nicht | Erwartet, siehe [Referenzhaus](#referenzhaus-im-zusammengeführten-stand). |

Beide Unterschiede stehen namentlich in [Faelle.json](Faelle.json). Das Werkzeug meldet damit 56 gleiche Fälle, davon 51 mit dem zugelassenen Textfeld, zwei erwartete Ablehnungen und keinen Fehler. Für den Vergleich wurde weder am Rechenkern noch an den Entwürfen etwas angepasst.

**Was der Lauf nicht zeigt.** Die Fälle berühren die neuen Verfahren nicht. Gleiche Zahlen heißen hier: Vorhandene Entwürfe rechnen unverändert.

- Kein Entwurf dreht ein Profil. Die 18 Entwürfe mit Stahlprofil rechnen mit 0°, dort gelten die bisherigen Achsen.
- Kein Entwurf nutzt den Lastansatz.
- Die lineare Überlagerung aus STR-04 beginnt erst über 512 Fällen. Der größte Entwurf hat 44, alle wurden einzeln gelöst.
- Kein Entwurf kennzeichnet Einwirkungen mit `nutzlast`.
- Horizontalkraft am Fuß, Querkraft im Abstand d und Endhaken gehören zur Bewehrung der Fundamente. Deren Ergebnisse erfasst der Vergleich nicht.
- Der Bemessungslauf mit seinen Suchen und Vorschlägen läuft hier nicht.

Für diese Teile gelten die Tests ihrer Pakete.

## Herkunft der Fälle

Alle Eingaben sind synthetisch. Die 49 Fachentwürfe hat STRUCT am 18. Dezember 2026 selbst geschrieben, sie liegen unverändert in [Faelle](Faelle). Der Prüfwert jedes Systems wurde unabhängig nachgerechnet und stimmt.

Das zweite Gebäude folgt dem Gebäuderahmen aus den Tests von STRUCT. Die PLAN-Datei des Referenzhauses baut das Werkzeug aus den Testdaten der Bibliothek. Inhalt, Revisionen und Schema sind gleich mit der Datei, die STRUCT für den ersten Vergleich gelesen hat.

## Geprüft

- Typprüfung `-p tragwerk -p kionov-plan --tests` ohne Fehler. Fünf Warnungen zu ungenutztem Code liegen in Dateien von PLAN, die dieses Paket nicht ändert.
- Selbsttest des Werkzeugs: Er erkennt geänderte, fehlende und zusätzliche Werte, vertauschte Typen und Abweichungen in der letzten Stelle.
- Gegenprobe mit den gespeicherten Ergebnissen aus `8ac9b7b`: In acht Fällen wurde je eine Stelle geändert, und alle acht fielen auf. Ohne Änderung meldet das Werkzeug keinen Fehler. Geändert wurden:
  - eine Verschiebung in der letzten Stelle
  - `caseMethod` als Zahl, an anderer Stelle und fehlend
  - ein weiteres Textfeld und ein gelöschtes Feld
  - beim Referenzhaus eine andere Meldung und ein Ergebnis statt der Ablehnung
- Probelauf des Werkzeugs mit einem Ersatzprogramm, das nichts rechnet: Eine künstliche Abweichung von 10⁻⁹ in einem Fall wurde gefunden.
- Quelltextvergleich des reinen Umzugsstands mit STRUCT `278eefb`: Außerhalb von Einstieg und Einbau weichen nur `app.rs`, `arbeit.rs`, `gebaeude.rs`, `kplan.rs`, `norm.rs` und `plan.rs` ab. In den Rechenverfahren wurde keine Änderung gefunden.

## Entscheidungen

- **Arbeitsblatt ohne Datei.** STRUCT verlangt eine gespeicherte PLAN-Datei. PLAN übergibt den offenen Stand. Die Bibliothek prüft deshalb, ob ein PLAN-Modell vorliegt. Beispiel und eigenes Tragwerk bleiben ausgeschlossen, dafür gibt es einen Test.
- **Kein gelockerter Vergleich.** Weicht ein Ergebnis in der letzten Stelle ab, soll das sichtbar werden. Das Werkzeug nennt die größte relative Abweichung und ihren Ort.
- **Fachentwürfe unverändert.** Neu bestätigte Fassungen hätten einen Lauf von STRUCT gebraucht.

## Referenzhaus im zusammengeführten Stand

Mit STR-11 liest die Bibliothek vier weitere Teile des Referenzhauses: Bodenplatte und Flachdach des Anbaus sowie zwei Flächen des Satteldachs. Das hatte zwei Folgen.

- **Vergleichsdatei veraltet.** Der Entwurf aus STRUCT kennt die vier Teile nicht. Das Tragwerk lehnt ihn mit „fehlt in der Bilanz“ ab. Das ist richtig, die Prüfung bleibt unverändert. Die Tests der Bibliothek ergänzen die Teile als nichttragend und ohne Last. Die Referenzwerte aus STRUCT gelten weiter.
- **Fehler im Probelauf.** PLAN kannte für die neuen Bauteilarten keinen Ansatz und lehnte jedes Gebäude mit freiem Dach oder freier Platte ab. Jetzt bleiben diese Teile ohne Ansatz und stehen im Ergebnis unter „Nicht enthalten“, neu auch Kellerkästen. Ist ein solches Teil als tragend belegt, rechnet der Probelauf nicht.

Das Vergleichswerkzeug gibt beiden Programmen denselben Entwurf. Mit dem zusammengeführten Stand erscheinen die beiden Fälle „Referenzhaus“ deshalb als abgelehnt. Den Zahlenvergleich dafür führt dort der Test `Tragwerk/tests/referenzhaus.rs`.

## Änderungen an Dateien anderer Pakete

| Datei | Änderung |
| --- | --- |
| `Tragwerk/src/gebaeude.rs` (STR-11) | Zuordnung und Vorschau öffentlich, Prüfung auf ein PLAN-Modell statt auf eine Datei |
| `Tragwerk/src/arbeit.rs` | Ablauf aus `vollstaendig` als `mit_abbruch` herausgezogen, damit PLAN abbrechen kann |
| `Tragwerk/src/norm.rs` | `regionen` öffentlich |
| `Tragwerk/src/lib.rs` | `lauf` und die genannten Typen öffentlich, Hinweis `private_interfaces` abgeschaltet |
| `Cargo.toml`, `Cargo.lock` | Mitglied und Abhängigkeit `Tragwerkskern` entfernt, Löser umgezogen |
| `Tragwerk/Herkunft.md`, `Test/STR-10/Tragwerkskern.md` | Pfade und Nachtrag |

## Für die Koordination

- `LIZENZEN.md`, Zeile 9: Eintrag Tragwerkskern streichen, sein Verweis führt ins Leere. Die Herkunft steht bei der Bibliothek.
- `Roadmap.md`, Zeilen 306, 458 und 464, sowie `Roadmap.html`: Der Tragwerkskern ist in der Bibliothek Tragwerk aufgegangen.

## Offen

1. Die Zahlen des Referenzhauses prüft dieser Vergleich nicht. Nach Angabe der Koordination sind die fünf Tests in `Tragwerk/tests/referenzhaus.rs` bestanden, siehe [Bemessungslauf](../STR-18/Bemessungslauf.md).
2. Stahlprofile sind in den Fällen „Stahl“, „Stahlanschluss“ und „Blechträger“ bemessen. Für die sechs gesperrten Stellen braucht es keinen neuen Entwurf.
3. Ohne eigenen Fall sind Kaltprofile, Holztafeln, Brettsperrholz, Lastmanager, Wind und Schnee, das Ersatzkraftverfahren, Linienlager und automatische Netzfolgen. Holztafeln und Brettsperrholz brauchen eine PLAN-Datei und lassen sich über `--faelle` ergänzen.
4. Bewehrung und Holzwerk haben eigene Ergebnisse. Der Vergleich der Rechendaten erfasst sie nicht.
5. `Tragwerk/src/system.rs` prüft in `modell()` weiter auf eine Datei, sobald eine Modellkennung gesetzt ist. Der Probelauf setzt keine. Für die Übergabe in STR-11 beachten.
