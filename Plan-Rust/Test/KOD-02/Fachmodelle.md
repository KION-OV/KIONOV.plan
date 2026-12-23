# KOD-02 · Getrennte Fachmodelle

Stand 23. Dezember 2026 · Paket KOD-02 · nur synthetische Daten

**Prüfstand:** Programm und Tests sind geschrieben, noch nicht übersetzt und noch nicht ausgeführt. Der erste Lauf erfolgt im gemeinsamen Test aller Pakete. Dieser Bericht nennt deshalb keine Ergebnisse.

## Umfang

Architektur, Tragwerk, Elektro und Gebäudetechnik erhalten in derselben `.kplan`-Datei je einen eigenen Revisionskopf und ein eigenes Schreibrecht. Wer das Projekt öffnet, sieht den zuletzt freigegebenen Stand aller vier Modelle. Der Arbeitsstand eines Fachmodells wird erst mit der Veröffentlichung für andere sichtbar.

| Teil | Aufgabe |
| --- | --- |
| [`src/fachmodelle.rs`](../../src/fachmodelle.rs) | Zuordnung Fachbereich → Fachmodell und Projektfeld → Fachbereich |
| [`src/modellkern/fachstand.rs`](../../src/modellkern/fachstand.rs) | Einrichten, Übernehmen, Speichern, Veröffentlichen, Abgleichen, Verwerfen, Übergeben |
| [`fachstand/recht.rs`](../../src/modellkern/fachstand/recht.rs) | Dateisperre und Vergabe des Schreibrechts |
| [`fachstand/teile.rs`](../../src/modellkern/fachstand/teile.rs) | Zerlegung des Modells in zuordenbare Teile |
| [`fachstand/ablage.rs`](../../src/modellkern/fachstand/ablage.rs) | Zusätzliche Tabellen und ihre Prüfung |
| [`src/dateien/fachmodelle.rs`](../../src/dateien/fachmodelle.rs) | Dialog unter Datei → Fachmodelle und in der Befehlssuche |

## Bestehende Projekte

- Ein Projekt ohne getrennte Fachmodelle bleibt im Format 2. Lesen und Speichern laufen auf dem bisherigen Weg.
- Erst „Fachmodelle einrichten“ ergänzt vier Tabellen und setzt das Format auf 3. Modellinhalt, Dateirevision und Prüfwert bleiben dabei gleich.
- **Ältere Programmfassungen lehnen Format 3 mit einem Formathinweis ab.** Der Dialog nennt das vor dem Einrichten. „Speichern unter“ erzeugt jederzeit eine Kopie im Format 2.
- Der gesamte Altbestand gehört zur Architektur, auch vorhandene Stützen oder Leitungen. „Übergeben“ ordnet ein Feld seinem Fachmodell zu. Dafür müssen beide Schreibrechte frei sein.

## Schreibrecht

1. Eine exklusive Dateisperre des Betriebssystems neben dem Projekt. Sie wird atomar vergeben und beim Ende des Programms freigegeben, auch nach einem Absturz.
2. Eine fortlaufende Vergabenummer in der Projektdatei. Jeder Schreibzugriff vergleicht sie in seiner Transaktion. Ein abgelöster Inhaber kann damit auch dann nichts mehr schreiben, wenn seine Sperre verloren ging.

Nach einem Absturz bleibt der Name des Inhabers eingetragen, die Sperre ist frei. Der nächste Zugriff erkennt das, meldet es und setzt den zuletzt gespeicherten Arbeitsstand fort.

## Zuordnung für andere Pakete

Ein Paket mit eigenem Feld in `Book` ergänzt eine Zeile in `FELDER`. Die Zuordnung setzt kein Fachmodul voraus. Was dort fehlt, gehört zur Architektur.

| Fachmodell | Fachbereiche | Projektfelder |
| --- | --- | --- |
| Architektur | Architektur, Fassade, Innenausbau, Barrierefreiheit, Brandschutz | alle Zeichnungsobjekte und alle nicht genannten Felder |
| Tragwerk | Tragwerk | `tragwerk` |
| Elektro | Elektro | `elektro` |
| Gebäudetechnik | Leitungsnetz, Lüftung, Heizung, Sanitär, Regenwasser | `network`, `lueftung`, `heizung`, `sanitaer`, `trinkwasser`, `regenwasser` |

Das Gespräch mit dem Agenten und die Detailaufträge laufen als Protokoll mit und brauchen kein eigenes Schreibrecht.

## Änderungen über Fachgrenzen

- Ein Schritt, der nur fremde Daten ändert, wird in der Anwendung zurückgenommen. Das gilt für Handeingabe und Agent. Der Kern weist dieselbe Änderung beim Speichern ab.
- Eine eigene Änderung mit Folgen in einem anderen Fachmodell lässt sich speichern. Veröffentlichen geht erst, wenn das andere Schreibrecht frei ist und dort keine offene Arbeit an denselben Daten liegt. Der Kopf des anderen Modells rückt dann mit.
- Hat ein anderes Fachmodell denselben Teil inzwischen neu veröffentlicht, wird nichts überschrieben. „Neu laden und abgleichen“ übernimmt dessen freigegebenen Stand.
- Vor der Veröffentlichung wird das zusammengesetzte Modell vollständig geprüft. Alle Änderungen landen in einer Transaktion.

## Prüffälle

Alle Fälle: geschrieben, noch nicht ausgeführt.

| Abnahme | Test |
| --- | --- |
| Zweiter Schreibzugriff wird abgewiesen, anderes Fachmodell bleibt frei | `zweiter_schreibzugriff_wird_abgewiesen` |
| Andere sehen bis zur Veröffentlichung den freigegebenen Stand | `andere_sehen_bis_zur_veroeffentlichung_den_freigegebenen_stand` |
| Beides in zwei Programmfenstern | `zwei_fenster_vom_schreibrecht_bis_zur_veroeffentlichung` |

| Weitere Prüfung | Test |
| --- | --- |
| Bestehende Datei bleibt bytegleich, Einrichten ändert den Inhalt nicht | `bestehende_datei_bleibt_unveraendert_bis_zum_einrichten` |
| Zwei Fachmodelle veröffentlichen nacheinander, beide Änderungen bleiben | `zwei_fachmodelle_arbeiten_parallel_und_veroeffentlichen_nacheinander` |
| Bisheriger Speicherweg umgeht kein Schreibrecht | `gemeinsamer_speicherweg_umgeht_kein_schreibrecht` |
| Prozessabbruch nach dem Speichern und vor dem Abschluss der Veröffentlichung | `absturz_gibt_das_recht_frei_und_behaelt_den_gespeicherten_stand` |
| Abgelöster Inhaber schreibt nicht mehr | `abgeloester_inhaber_kann_nicht_mehr_schreiben` |
| Fremde Daten, Folgen und mitgeführte Köpfe | `fremde_daten_brauchen_das_fremde_schreibrecht` |
| Widerspruch und Abgleich | `neue_freigabe_eines_anderen_fachs_wird_nicht_ueberschrieben` |
| Altbestand und Übergabe | `altbestand_gehoert_bis_zur_uebergabe_zur_architektur` |
| Geschosswechsel ist keine Änderung | `geschosswechsel_ist_keine_fremde_aenderung` |
| Ungültiges Modell, veränderte Tabellen | `ungueltiges_gesamtmodell_wird_nicht_gespeichert`, `veraenderte_fachtabellen_werden_erkannt` |
| Rücknahme fremder Schritte, Abgeben, Kopie, Verwerfen | `schritt_an_fremden_daten_wird_zurueckgenommen`, `wechsel_nur_ohne_offene_aenderungen_und_kopie_loest_das_recht` |
| Zuordnung und dauerhafte Kennungen | drei Tests in `fachmodelle::tests` |

```sh
cargo test --locked --offline --release -p kionov-plan fachmodelle::
cargo test --locked --offline --release -p kionov-plan fachstand::
```

## Grenzen

- Alle Zeichnungsobjekte teilen sich eine Nummernfolge und gehören deshalb zur Architektur. Das betrifft auch Leuchten und Luftauslässe sowie die Angaben in `tech`.
- Das Leitungsnetz ist ein einziges Feld. Auch Stromtrassen darin gehören zur Gebäudetechnik.
- Die Sperre ist so zuverlässig wie das Dateisystem. In Ordnern mit Cloud-Abgleich arbeiten zwei Rechner auf getrennten Kopien, dort schützt sie nicht.
- Ungespeicherte Arbeit nach einem Absturz lässt sich über die Sitzungssicherung nur als eigene Kopie öffnen. Sie wird nicht in das Fachmodell zurückgeführt.
- Rückgängig reicht nicht über die Übernahme oder Abgabe eines Schreibrechts hinaus.
- Mit eingerichteten Fachmodellen wird bei jedem Speichern das ganze Modell geprüft. Der schnelle Weg für reine Geometrieänderungen gilt nur im Format 2. Zeiten für große Projekte sind nicht gemessen.
- Ein unveröffentlichter Arbeitsstand trägt keine Dateirevision. Ausgaben mit Revisionsbezug verlangen daher vorher die Veröffentlichung.

## Offene Punkte

- Übersetzen, Tests ausführen und den Dialog am laufenden Programm ansehen, auch in schmalen Fenstern.
- Leitungsnetz nach dem Umordnen von Geschossen mit anschließendem Abgleich prüfen.
- Speicherzeit im Format 3 am Büropark messen.
- Fachbezogene Kennungen für Leuchten und Luftauslässe, damit Elektro und Gebäudetechnik sie selbst führen können.
- KOD-03 kann auf der Freigabekette in `fachfreigaben` aufbauen. Ältere Freigaben sind darin nachgewiesen, ihr Inhalt wird aber nicht aufbewahrt.
