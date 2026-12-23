# BIM-18 · Bestand und Schäden

Stand 20. Dezember 2026 · Paket BIM-18 · paralleler Lauf auf `main` · nur synthetische Daten

## Umfang

Bestandswände behalten ihre gemessene Schiefstellung und ihre Nischen. Schäden sind eigene Einträge mit Ort, Kategorie, Quelle, Datum und Bearbeitungsstand. Beides steht im neuen Projektteil **Bestand** (`book.bestand`, Modul [`src/bestand/`](../../src/bestand.rs)) und hängt nicht am aktuellen Entwurf.

| Teil | Inhalt |
| --- | --- |
| Wandbefund | Kopie der Wand und ihrer Öffnungen zum Zeitpunkt der Aufnahme, Ebene, Messpunkte, Nischen, Quelle. Neigung und Versatz der Wandmitte werden aus den Messpunkten ausgeglichen. |
| Messpunkt | Station, Höhe, Wandseite (links/rechts in Richtung A → B) und gemessene Lage der Wandfläche quer zur Achse. |
| Nische | Mitte, Breite, Brüstung, Höhe, Tiefe und Seite. Die Rückwand läuft parallel zur geneigten Wandfläche. Mindestens 20 mm Restwand, keine Überschneidung mit Öffnungen. |
| Schaden | Nummer S1, S2 …, Ort (Wand, Ebene, Station, Höhe, Seite und fester Grundrisspunkt), Kategorie, Quelle (Art, Beleg, Datum), Stand mit Änderungsdatum, Notiz. |

Kategorien: Riss, Feuchte, Schimmel, Abplatzung, Holzschaden, Korrosion, Verformung, Sonstiges. Stände: Erfasst, Bewertet, Beauftragt, Behoben, Verworfen. Quellen: Aufmaß, Laserscan, Foto, Begehung, Gutachten und Agentenvorschlag (unbestätigt).

## Fachoperation

Alle Änderungen laufen über `bestand::Vorgang` ([vorgang.rs](../../src/bestand/vorgang.rs)). Der Inspektor erzeugt dieselben Vorgänge wie der Agent, der sie als JSON mit `"vorgang"` übergibt (`Plan::bestand_json`). Mehrere Vorgänge werden vollständig geprüft und landen als ein Schritt im Verlauf. Scheitert einer, bleibt alles unverändert. Strg+Z nimmt den Schritt zurück. Der Projektverlauf führt den Bestand als eigenes Feld „Bestand und Schäden“.

| Vorgang | Wirkung |
| --- | --- |
| `aufnehmen` | Befund aus der aktuellen Modellwand und der Messung. Die gemessene Neigung geht in die Wandform (BIM-10) des Modells. |
| `messpunkt`, `nische`, `nische_entfernen` | Befund ergänzen. Der Ausgleich läuft neu, das Modell bleibt, bis `ins_modell` folgt. |
| `begradigen` | Neubauvariante: Wandform des Modells lotrecht. Der Befund bleibt. |
| `ins_modell` | Gemessene Neigung wieder in die Modellwand. |
| `schaden_erfassen`, `schaden_stand`, `schaden_kategorie`, `schaden_entfernen` | Schadenseinträge. Der Grundrisspunkt wird bei der Erfassung auf der Bestandsfläche berechnet. |

Messpunkte, die mehr als 20 mm von einer ebenen Wandfläche abweichen (Grenze aus AUF-16), werden abgewiesen. Daten sind ISO-Daten JJJJ-MM-TT.

## Darstellung

- **Grundriss**: Bestandsumriss am Wandfuß braun, am Wandkopf gestrichelt, Nischen hell gefüllt auf halber Nischenhöhe, Schäden als Kreis mit Kategoriekürzel und Nummer. Farbe nach Stand: offen rot, beauftragt braun-orange, behoben grün, verworfen grau.
- **Inspektor** einer Wand, Abschnitt „Bestand und Schäden“: Quelle, Neigung, Versatz, Anzahl der Messpunkte und Restabweichung. Bestandsschnitt an wählbarer Station mit Nischen, lotrechter Bezugslinie, Messpunkten samt Abstand in mm und Schadensmarken. Wechsel zwischen „Begradigte Neubauvariante“ und „Bestand ins Modell“. Eingaben für Messpunkt, Nische und Schaden, Stand je Schaden.
- **Schnitt**: Der Bestandsschnitt verwendet die Wandform aus BIM-10 (`Wall::section`) mit der gemessenen Neigung und zieht die Nischen als Halbebenen ab.

## Bilder

Beide Bilder schreibt der Test `bilder_fuer_bericht` mit `BIM18_BILDER=<Ordner>` als SVG aus denselben Funktionen wie Grundriss und Inspektor (`umriss`, `nische_umriss`, `schnitt`, `rand`). Die PNG-Fassung entstand mit Edge im Kopflosmodus.

| Grundriss nach „Begradigte Neubauvariante“ |
| --- |
| ![Grundriss](Grundriss.png) |

Die weiße Wand ist die lotrechte Neubauvariante. Braun ist der Bestand am Wandfuß, gestrichelt der Bestand am Wandkopf, 12,1 mm/m nach links geneigt. Die Nische liegt links, S1 ist ein offener Feuchteschaden.

| Bestandsschnitt durch die Nische |
| --- |
| ![Schnitt](Schnitt.png) |

Die Wand steht schief, die Nischenrückwand läuft parallel zur Wandfläche. Gestrichelt ist die Lotrechte. Die Kreuze sind die Messpunkte bei Station 2,50 m mit ihrem Abstand zum gezeichneten Schnittrand (höchstens 0,8 mm, gleich dem vorgegebenen Rauschen).

## Abnahme

```sh
cargo test --locked --offline --release -p kionov-plan bestand::
```

Synthetischer Prüffall: Wand 5,00 m, 300 mm, Höhe 2,80 m, Tür 0,90 × 2,10 m. Wahre Neigung 12 mm/m nach links, Versatz 8 mm. 18 Messpunkte an drei Stationen, drei Höhen und beiden Seiten mit fest vorgegebenem Rauschen bis 0,8 mm. Nische links 0,80 × 1,20 m ab 0,60 m, 120 mm tief.

| Test | Prüft | Ergebnis |
| --- | --- | --- |
| `abnahme_1_bestandsschnitt_haelt_messwerte` | **Abnahme 1.** Neigung ±0,5 mm/m und Versatz ±1 mm aus dem Ausgleich. Modellwand übernimmt die Neigung. Jeder Messpunkt liegt höchstens 2 mm vom Rand der gezeichneten Schnittflächen. Nischenrückwand exakt 120 mm hinter der geneigten Fläche, Gegenseite und Bereich unter der Nische unverändert. Schnittflächen: volle Wand, Wand mit Nische, Sturz über der Tür. Schadensort auf der Bestandsfläche, Schaden im Schnitt der Nische. Speichern und Laden. | bestanden |
| `abnahme_2_begradigte_neubauvariante_aendert_befund_nicht` | **Abnahme 2.** Nach „Begradigen“, Verschieben und Verstärken der Wand (365 mm), einer Wandform über BIM-10 und dem Abbruch der Wand im Entwurf bleiben Befund, Schäden und alle 24 Schnittränder bitgleich. Rücknahme stellt den Bestand im Modell wieder her. | bestanden |
| `json_und_bedienung_ergeben_denselben_stand` | Inspektor-Vorgang und Agenten-JSON ergeben dasselbe Projekt. Unvollständiges oder unbekanntes JSON ändert nichts. | bestanden |
| `schadensstand_und_ruecknahme` | Stand mit Datum, Kategorie, Entfernen, zwei Schritte zurück. Falsches Datum, gleicher Stand und unbekannte Nummer werden abgewiesen. | bestanden |
| `ungueltige_angaben_aendern_nichts` | Messung mit 60 mm Ausreißer, zu tiefe Nische, Nische in der Tür, ungültiges Datum, fehlende Wand und Messpunkt ohne Befund werden abgewiesen. Ein später Fehler verwirft auch die gültigen Vorgänge davor. Schaden außerhalb der Wand. | bestanden |
| `messpunkt_und_nische_ergaenzen` | Befund ohne Messung, dann Messpunkte einzeln. Der Befund ändert das Modell erst nach „Bestand ins Modell“. Nische ergänzen und entfernen. | bestanden |
| `darstellung_grundriss_und_inspektor` | Grundriss und Inspektor mit Befund und Schaden zeichnen ohne Fehler bei 1280 × 720, ohne Befund erscheint „Befund anlegen“. | bestanden |
| `bilder_fuer_bericht` | Bilder dieses Berichts. | bestanden |

Lauf `bestand::` im Release-Profil: 8 bestanden, 0 fehlgeschlagen.

Gesamtläufe über den Workspace im Release-Profil laut Arbeitsjournal der [Roadmap](../../Roadmap.md). Die Commits stammen aus der Zeit vor der öffentlichen Historie.

| Stand | Ergebnis |
| --- | --- |
| `b80710d`, erster gesicherter Stand mit BIM-18 | kionov-plan 1397 bestanden |
| `ff9d520`, Endstand der parallelen Arbeiten | kionov-plan 1413 bestanden, 0 fehlgeschlagen, 68 übersprungen. aufmasskern 46, bildkern 18, geometriekern 50 bestanden |

Am 23.12.2026 liefen die 8 Tests unter `bestand::` auf dem Zweig `feature/parallellauf-2026-12-23` (`77a3e9f`) erneut ohne Fehler. Dabei entstanden die Bilder dieses Berichts. Code und Tests zu BIM-18 sind dort identisch mit `main`.

## Offen

- **Praxistest** durch den Nutzer an einer echten Aufmaßwand und Prüfung des Inspektors am tatsächlichen Einstieg in der Fensterprobe (1440, 1280 und 720 px). Die Oberfläche ist bisher nur im kopflosen egui-Lauf geprüft.
- **Gebäudeschnitt und 3D.** Der Bestandsschnitt erscheint im Inspektor der Wand. Im Gebäudeschnitt (`schnittbild`, gerade bei BIM-21 in Arbeit) und im 3D-Körper fehlen Nischen und Schadensmarken. Die Neigung erscheint dort nur, soweit diese Ansichten die BIM-10-Wandform nutzen.
- **Versatz im Modell.** Das Modell übernimmt nur die Neigung. Ein gemessener Versatz der Wandmitte gegenüber der Zeichenachse bleibt im Befund und im Bestandsschnitt. Die Achse wird nicht still verschoben.
- **Dicke und Krümmung** kommen aus der Wandkopie, nicht aus der Messung. Beidseitige Messpunkte könnten die Bestandsdicke liefern. Gekrümmte Bestandswände sind noch nicht vorgesehen.
- **AUF-12-Belege.** Die Quelle trägt Art, Belegnummer und Datum als Text. Eine feste Verknüpfung mit dem Bauteilquellen-Ledger (`book.sources`) und Fotos aus `book.media` fehlt noch.
- **Agentenkanal.** `Plan::bestand_json` nimmt den Vorgang entgegen. Das Werkzeug im Agentenpanel (UX-06) ist noch nicht verdrahtet.
- **BIM-19.** Bauzustände nutzen den Befund noch nicht. Schäden im Stand „Beauftragt“ könnten dort als Maßnahme erscheinen.
- **Schäden an Decken, Stützen und Öffnungen** sind noch nicht vorgesehen, nur an Wänden.
