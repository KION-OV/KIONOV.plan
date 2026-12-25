# STR-17 · Der Agent bereitet Tragwerksangaben vor

Stand 24. Dezember 2026 · nur synthetische Daten

**Prüfstand:** Typprüfung von `kionov-plan`, `tragwerk` und `struct-agent` mit Tests fehlerfrei. Tests geschrieben, Lauf in der Koordination offen. Mit einem echten Sprachmodell und am tatsächlichen Fenster wurde nicht geprüft.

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
5. „Zurücknehmen“ stellt beides wieder her, solange danach nichts anderes geschehen ist.

Jede übernommene Eingabe trägt eine Prüfsumme ihres Bauteils. Ändert sich das Bauteil, gilt sie nicht mehr.

## Prüffälle

- [Fachauftrag](../../src/agent/tragwerk/tests.rs): gültiger Vorschlag bis zur Rücknahme, verbotene Felder und Aussagen, unbekanntes Bauteil, falsche Einheit, Wertebereich, Annahme und Beleg, erfundene Quelle, Einzelauswahl, geändertes Modell während der Anfrage, geändertes Bauteil nach der Übernahme, Speicherform
- [Zugang](../../src/agent/tragwerk/zugang/pruefung.rs): Lage je Einstellung, Warten auf die Freigabe, geändertes Projekt, fehlende Anmeldung, veraltete lokale Antwort, Projektwechsel, Abbruch
- [Eingebautes Tragwerk](../../Tragwerk/module/agent/src/eingebaut.rs): eigene Einstellung bleibt wirkungslos, jede Anfrage läuft über den Anbieter
- [Bedienung](../../src/interaktion/agent/fach.rs): einen Vorschlag abwählen, annehmen und zurücknehmen bei 1440 × 900

Alle Antworten liefert der Test. Es läuft kein Netz und kein Sprachmodell.

## Anschlussstellen für die Zusammenführung

**STR-13 · Annahmen speichern.** Bis zum Anschluss gelten übernommene Eingaben ohne Beleg nur, solange das Projekt geöffnet ist. Die Karte sagt das.

- `Tragwerksvorschlaege` ist vollständig serialisierbar und kann als eigenes Feld neben den Tragwerksstand ins Projekt. Der Typ gehört nicht in die Daten der Tragwerksfassung, sonst wären Annahmen des Agenten dort nicht mehr erkennbar.
- Danach schreibt `ausfuehren` in [fachauftrag.rs](../../src/agent/tragwerk/fachauftrag.rs) beides in einem Schritt mit `try_commit_all`. Die Rücknahme wechselt auf `Ruecknahme::Verlauf`. `Schritt`, `zuruecknehmen` und `stand` entfallen, ebenso der Hinweis „Noch nicht im Projekt gespeichert“.
- Vor jeder Verwendung `Uebernommen::gilt` mit den Bauteilen aus `eingabe::teile` prüfen. Beides ist bisher nur innerhalb von `agent::tragwerk` erreichbar.

**STR-11 und STR-12 · Eingaben im Tragwerk verwenden.** Das Tragwerk liest die übernommenen Eingaben noch nicht. Es braucht dafür eine Vorbelegung nach Bauteilkennung, in der jede Annahme als Annahme sichtbar bleibt. Material und Nutzungskategorie sind Bezeichnungen. Kennwerte dazu kommen aus den geprüften Tabellen des Tragwerks.

**STR-12 · `Tragwerk/src/app*`.** Zwingend ist dort nichts: `Einrichtung` behält ihre Aufrufe, `tragwerksagent_ui` läuft am Anfang von `Plan::ui` und damit auch, wenn das Tragwerk das Fenster füllt. Sinnvoll wären:

- „Einstellungen · KI-Agent“ im eingebauten Betrieb „KI und Konto“ nennen
- den Hinweistext zum externen Modellaufruf an die Freigabe von PLAN anpassen

**STR-14 · Vergleich.** `Tragwerksvorschlaege::liste` lässt sich nach Bauteil und Angabe vergleichen.

## Änderungen an Dateien außerhalb des Pakets

Alle sind klein und mit STR-17 gekennzeichnet.

| Datei | Änderung |
| --- | --- |
| `Tragwerk/src/lib.rs` | Modul `ki` mit der Schnittstelle, Freischaltung in `starten()` |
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
- Ein Vorschlag für mehrere Bauteile lässt sich nur als Ganzes übernehmen.
- Ob eine genannte Quelle existiert, kann das Programm nicht prüfen. Das bleibt Aufgabe der Person.
- Die Sperre für Behauptungen folgt festen Wörtern. Sie kann harmlose Sätze ablehnen und ungewöhnliche Formulierungen übersehen. Verbotene Felder werden unabhängig davon abgewiesen.
- Strg+Z nimmt nur den Teil zurück, der im Projekt steht. „Zurücknehmen“ in der Karte umfasst beides.

## Offene Punkte

- Alle Tests in der Koordination ausführen.
- Karte und Freigabefenster am tatsächlichen Einstieg nach dem Designstandard prüfen, auch schmal.
- Antwortqualität mit dem eingebauten Sprachmodell und mit ChatGPT messen.
- Umfang der Anfragen aus Bewehrung und Holzbau gegen die Grenze von 5000 Byte je Text messen. Zu große Anfragen werden bei ChatGPT abgewiesen.
- `src/agent/fachauftraege/grenze.rs` verweist bei Fragen zur Statik noch auf KIONOV.struct unter „Fachmodule“. Nach dem Umzug den Weg im eigenen Programm nennen.
- Für die Koordination: In `Roadmap.md` und `Roadmap.html` STR-17 auf diesen Bericht verweisen und die Zahl der Fachaufträge bei KI-10 auf acht anheben. Eine Sperre der eigenen Anmeldung schon beim Übersetzen bräuchte ein Merkmal in `Tragwerk/Cargo.toml`.
