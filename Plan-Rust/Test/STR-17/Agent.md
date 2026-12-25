# STR-17 · Der Agent bereitet Tragwerksangaben vor

Stand 25. Dezember 2026 · nur synthetische Daten

**Prüfstand:** Typprüfung von `kionov-plan`, `tragwerk` und `struct-agent` mit Tests fehlerfrei. Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Mit einem echten Sprachmodell und am tatsächlichen Fenster wurde nicht geprüft.

## Umfang

### Ein Konto

Im eingebauten Tragwerk läuft jede KI-Anfrage über PLAN. Die Bibliothek kennt nur die Schnittstelle [`Anbieter`](../../Tragwerk/module/agent/src/anbieter.rs): Lage abfragen, fertige Anfrage abgeben, Einrichtung öffnen. Das gilt für Tragwerk, Bewehrung und Holzbau.

| Unter „KI und Konto“ gewählt | Was mit einer Anfrage aus dem Tragwerk geschieht |
| --- | --- |
| Ohne KI | Es wird nichts gesendet. Alle Eingaben gehen von Hand. |
| Eingebautes Sprachmodell | Die Anfrage bleibt auf diesem Rechner. |
| ChatGPT | PLAN zeigt den vollständigen Text. Gesendet wird erst nach „Einmal senden“. |
| Eigener Modellserver | Noch nicht angeschlossen. Eine Meldung erscheint, gesendet wird nichts. |

- PLAN weicht nie auf einen anderen Dienst aus.
- Ändert sich das Projekt während der Anfrage, wird die Antwort verworfen. Eine wartende Freigabe verfällt.
- Ein Projektwechsel beendet die Anfrage.
- Zu große Ausschnitte werden abgelehnt und nicht gekürzt.
- Eigene Anmeldung, Schlüssel und Prozessstart gibt es nur in `tragwerk-pruefung`. Den Schalter dafür setzt allein `tragwerk::starten()`.

Die Seite von PLAN liegt in [zugang.rs](../../src/agent/tragwerk/zugang.rs).

### Fachauftrag „Tragwerksangaben“

Der achte Eintrag im [Verzeichnis der Fachaufträge](../../src/agent/fachauftraege.rs) folgt dem Muster aus [KI-10](../KI-10/Fachauftraege.md).

| Angabe | Zulässig | Einheit |
| --- | --- | --- |
| Tragfunktion | tragend, nicht tragend | keine |
| Material | feste Liste von C12/15 bis Mauerwerk | keine |
| Nutzungskategorie | A bis H, T und Z, nur für Decken, Platten und Dächer | keine |
| Auflast | 0,05 bis 20, nur für Decken, Platten und Dächer | kN/m² |
| Lagerung | gelenkig, eingespannt, flächig nur für die unterste Platte | keine |
| Offene Frage | ein Fragesatz | keine |

Der Bereich der Auflast fängt Tippfehler und verwechselte Einheiten ab. Er ist kein Normwert.

Jeder Vorschlag nennt Bauteil, Wert, Einheit, Begründung und Quelle. Ohne Quelle steht in der Vorschau „Annahme ohne Quelle“. Nennt der Agent eine Quelle, fordert die Vorschau zur Prüfung am Original auf.

### Harte Grenze

Eine [gemeinsame Liste](../../Tragwerk/module/agent/src/grenze.rs) weist Felder für Rechenwerte, Ausnutzung, Nachweis und Freigabe ab, an jeder Stelle der Antwort. Behauptungen wie „Der Nachweis ist erfüllt“ in Anlass, Begründung, offener Frage oder Unsicherheiten führen ebenfalls zur Ablehnung. Der Datentyp für Vorschläge hat keine Variante für Ergebnisse. Abgewiesen wird immer die ganze Antwort.

### Übernahme und Rücknahme

1. Die Karte zeigt je Vorschlag eine Zeile mit Haken. Alle sind angewählt.
2. „Annehmen“ übernimmt die angewählten Vorschläge. Die Karte zeigt danach nur noch das Übernommene.
3. Eine Tragfunktion **mit Quelle** geht als belegte Tragangabe ins Projekt, über denselben Auftrag wie von Hand.
4. **Alles andere** steht als eigener Typ [`Tragwerksvorschlaege`](../../src/agent/tragwerk/speicher.rs) bereit. Eine Annahme ersetzt nie eine belegte Angabe.
5. „Zurücknehmen“ oder Strg+Z im Plan stellt beides in einem Schritt wieder her.

Jede übernommene Eingabe trägt eine Prüfsumme ihres Bauteils. Ändert sich das Bauteil, gilt sie nicht mehr.

### Vorbelegung im Tragwerk

Beim Einlesen übergibt PLAN die übernommenen Eingaben an das Tragwerk. Sie stehen dort beim KI-Agenten unter „Angaben aus PLAN“. Die Übergabe allein ändert nichts.

1. Die Person hakt einzelne Angaben an. Vorgewählt ist keine.
2. „In der Vorschau prüfen“ öffnet die vorhandene Vorschau mit Vorher und Nachher, auch in der 3D-Ansicht.
3. „Vorschlag übernehmen“ schreibt die Werte in den Entwurf. Die Bestätigung des Gesamtsystems gilt dann nicht mehr. „Rückgängig“ nimmt den Schritt zurück.

| Angabe | Wirkung im Tragwerk |
| --- | --- |
| Tragfunktion | füllt eine offene Zuordnung |
| Material | trägt nur den Namen ein, E-Modul, Querdehnzahl und Wichte bleiben offen |
| Lagerung gelenkig oder eingespannt | setzt bei Stützen und Trägern beide Stabenden gelenkig oder biegesteif |
| Offene Frage | wird offener Punkt am Bauteil und sperrt die Rechnung bis zur Klärung |
| Lagerung von Wänden, flächige Lagerung, Nutzungskategorie, Auflast | nur Hinweis, was von Hand einzutragen ist |

- Vorhandene Werte bleiben immer stehen. Die Liste nennt dann den Wert im Tragwerk.
- Bauteile mit der Sperre „Für den KI-Agenten sperren“ bleiben unberührt.
- Angaben zu inzwischen geänderten Bauteilen lassen sich nicht wählen.
- Am Bauteil steht danach „Aus PLAN“ mit Annahme oder Quelle und Begründung. Ändert eine Person den Wert, verschwindet der Vermerk.
- Die Prüfung vor dem Vernetzen nennt die Zahl der Annahmen. Der Rechenbericht führt sie je Bauteil auf.
- Nimmt PLAN eine Angabe zurück, weist die Liste auf die verbliebene Eingabe hin.

Eine zentrale Tabelle von Materialnamen zu Kennwerten gibt es im Tragwerk nicht. Deshalb entsteht aus einem Namen kein Rechenwert.

Die Auflast wird bewusst nicht eingesetzt. STR-04 leitet ständige Lasten aus dem Aufbau in PLAN ab. Eine zweite Quelle könnte dieselbe Last doppelt zählen.

## Prüffälle

- [Fachauftrag](../../src/agent/tragwerk/tests.rs): gültiger Vorschlag bis zur Rücknahme, verbotene Felder und Aussagen, unbekanntes Bauteil, falsche Einheit, Wertebereich, Annahme und Beleg, erfundene Quelle, Einzelauswahl, geändertes Modell während der Anfrage, geändertes Bauteil nach der Übernahme, Speicherform
- [Zugang](../../src/agent/tragwerk/zugang/pruefung.rs): Lage je Einstellung, Warten auf die Freigabe, geändertes Projekt, fehlende Anmeldung, veraltete lokale Antwort, Projektwechsel, Abbruch
- [Eingebautes Tragwerk](../../Tragwerk/module/agent/src/eingebaut.rs): eigene Einstellung bleibt wirkungslos, jede Anfrage läuft über den Anbieter
- [Agentenfläche](../../Tragwerk/src/app/eingebettet/tests.rs): Anbieter aus PLAN, Verweis auf „KI und Konto“, keine eigene Einrichtung
- [Vorbelegung](../../Tragwerk/src/vorgabe.rs): nur leere Felder, Sperre, Kennwerte bleiben offen, Vermerk, eigene Eingabe, Speicherform, erneute lokale Regeln, zurückgenommene Angabe
- [Übergabe](../../src/tragwerksbereich/tests.rs): von der Annahme in PLAN bis zur Übernahme im Tragwerk und zurück, dazu die [Vorschau im eingebauten Tragwerk](../../Tragwerk/src/app/eingebettet/tests.rs)
- [Bedienung](../../src/interaktion/agent/fach.rs): einen Vorschlag abwählen, annehmen und zurücknehmen bei 1440 × 900

Alle Antworten liefert der Test. Es läuft kein Netz und kein Sprachmodell.

## Anschlussstellen für die Zusammenführung

**STR-13 · Annahmen speichern.** Erledigt. Die Eingaben liegen in `book.tragwerksstand.annahmen`, neben der Tragwerksfassung und als Annahmen erkennbar. Belegtes und Annahmen gehen in einem Schritt ins Projekt. Die Rücknahme läuft über den gewöhnlichen Verlauf. Einzelheiten im [Bericht zu STR-13](../STR-13/Tragwerksstand.md).

**STR-11 und STR-12 · Eingaben im Tragwerk verwenden.** Erledigt, siehe Vorbelegung. Eine Annahme in PLAN ändert den Prüfwert des Modells nicht, bestehende Freigaben bleiben also gültig. Erst die Übernahme im Tragwerk ändert dessen Stand.

**STR-04 · Lasten.** Nutzungskategorie und Auflast erscheinen im Tragwerk nur als Hinweis. Soll der Lastansatz sie verwenden, liefert `tragwerk::Vorgabe` beide Werte samt Herkunft.

**STR-12 · Agentenfläche im Tragwerk.** Erledigt. Die Fläche nannte bisher „Lokale Regeln“, obwohl „KI-Agent fragen“ schon über PLAN lief. Jetzt stehen dort Anbieter und Modell aus PLAN. „KI und Konto“ öffnet die Einrichtung von PLAN. „System vorbereiten · lokale Regeln“ arbeitet weiter ohne KI.

**STR-14 · Vergleich.** `Tragwerksvorschlaege::liste` lässt sich nach Bauteil und Angabe vergleichen.

## Änderungen an Dateien außerhalb des Pakets

Alle sind klein und mit STR-17 gekennzeichnet.

| Datei | Änderung |
| --- | --- |
| `Tragwerk/src/app.rs`, `app/eingebettet.rs`, `app/eingebettet/tests.rs` (STR-12) | Anbieter aus PLAN anzeigen, Verweis auf „KI und Konto“, Hilfetext, ein Test |
| `Tragwerk/src/lib.rs` | Modul `ki` mit der Schnittstelle, Freischaltung in `starten()`, Typen `Angabe` und `Vorgabe` |
| `Tragwerk/src/system.rs` | Feld `vorgaben` am Bauteil, Fragen und Vermerke beim Vorbereiten und Fortschreiben behalten |
| `Tragwerk/src/arbeit.rs`, `app/rahmen.rs` | Liste vor der Vorschau, Vermerk am Bauteil |
| `Tragwerk/src/app/einbau.rs` | Übergabe `Arbeitsplatz::vorgaben` |
| `Tragwerk/src/bauwerkslauf/vorlauf.rs`, `pruefbericht.rs` | Annahmen vor der Bestätigung und im Bericht nennen |
| `src/tragwerksbereich.rs`, `src/tragwerksbereich/tests.rs` | Vorgaben beim Einlesen mitgeben, ein Test |
| `src/app.rs` | Feld `tragwerksagent`, Anfangswert, Zurücksetzen beim Projektwechsel |
| `src/bedienung.rs` | ein Aufruf am Anfang von `Plan::ui` |
| `src/konto/bild.rs` | `externes_modell` liest die Kennung des geprüften Kontomodells |
| `src/konto.rs`, `src/konto/tests.rs` | Testkonto innerhalb der Anwendung sichtbar, nur für Tests |
| `src/lokal.rs` | Platzhalter ohne Prozess, nur für Tests |
| `src/rahmen/agent/fach.rs`, `fach/entscheidung.rs`, `fach/karte.rs` | Einzelauswahl in der Karte, andere Fachaufträge unverändert |
| `src/interaktion/agent/fach.rs` | ein Bedientest |

Bewehrung und Holzbau brauchten keine Änderung. Neue Abhängigkeiten gibt es nicht.

## Grenzen

- Der Auszug für das Sprachmodell fasst etwa 2400 Byte Bauteilliste. Bei größeren Geschossen fehlen Einträge, ihre Zahl steht dabei. Ein ausgewähltes Bauteil wird allein übergeben.
- Nach einer neuen Übernahme in PLAN erscheint die Angabe im Tragwerk erst nach „Neu einlesen“.
- Entwürfe mit Vermerken lassen sich in älteren Fassungen nicht öffnen. Ohne Vermerke bleiben Speicherform und Prüfwert gleich.
- Ein Vorschlag für mehrere Bauteile lässt sich nur als Ganzes übernehmen.
- Ob eine genannte Quelle existiert, kann das Programm nicht prüfen. Das bleibt Aufgabe der Person.
- Die Sperre für Behauptungen folgt festen Wörtern. Sie kann harmlose Sätze ablehnen und ungewöhnliche Formulierungen übersehen. Verbotene Felder werden unabhängig davon abgewiesen.

## Offene Punkte

- Alle Tests in der Koordination ausführen.
- Karte, Freigabefenster und „Angaben aus PLAN“ am tatsächlichen Einstieg nach dem Designstandard prüfen, auch schmal.
- Antwortqualität mit dem eingebauten Sprachmodell und mit ChatGPT messen.
- Umfang der Anfragen aus Bewehrung und Holzbau gegen die Grenze von 5000 Byte je Text messen. Zu große Anfragen werden bei ChatGPT abgewiesen.
- Eine Sperre der eigenen Anmeldung schon beim Übersetzen bräuchte ein Merkmal in `Tragwerk/Cargo.toml`.
