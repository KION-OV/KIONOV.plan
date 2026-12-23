# EUR-03 · Versionierte Regelprofile

Stand 23. Dezember 2026 · Paket EUR-03 · nur synthetische Daten

**Prüfstand: Programm und Tests sind geschrieben, aber noch nicht übersetzt und noch nicht ausgeführt.** Dieser Bericht nennt deshalb keine Ergebnisse. Eine fachliche Freigabe liegt nicht vor.

## Umfang

Der neue Projektteil **Regelprofile** (`book.regelwerk`, Modul [`src/regelwerk/`](../../src/regelwerk.rs)) führt einen Katalog von Profilen, die Auswahl für das Projekt und die eingefrorenen Regelstände.

| Teil | Inhalt |
| --- | --- |
| Regelprofil (`RuleProfile`) | Kennung, Fassung, Titel, Thema, Quelle, Lizenzstatus mit Nachweis, Gebiet, Gültigkeit, Prüfmethode mit Version, Ausnahmen, verantwortliche Person und Prüfvermerk |
| Projektbezug | Gebiet vom Land bis zum Grundstück und Stichtag |
| Regelstand | Laufende Nummer, vollständige Kopien der gewählten Profile und des Projektbezugs, Datum, Person oder Agent, Prüfsumme und Prüfsumme des Vorgängers |
| Fachliche Freigabe | Person, Rolle, Datum, Vermerk und gegebenenfalls Widerruf |

Ein Profil enthält nur Verweise. Jede Angabe ist auf 220 Zeichen ohne Zeilenumbruch begrenzt, die Profildatei auf 64 KiB. Unbekannte Felder werden abgewiesen. Normtexte und Tabellenwerte sind nicht enthalten.

## Historischer Stand

Der Regelstand hält Kopien und keine Verweise auf den Katalog. Fassung wechseln, Profil entfernen oder Projektbezug ändern wirkt deshalb nur auf Katalog und Auswahl. Der nächste Stand wird angehängt.

- Eine eingefrorene Fassung lässt sich nicht mit anderem Inhalt neu aufnehmen. Dafür ist eine neue Fassung nötig.
- Beim Laden wird jeder Stand gegen seine Prüfsumme geprüft. Das erkennt versehentliche Änderungen. Es ist kein Schutz gegen jemanden, der auch die Prüfsumme neu berechnet.
- Die Freigabe eines Stands gilt nur für diesen Stand. Der nächste beginnt ohne Freigabe.

## Was die fachliche Freigabe sperrt

| Grund | Sperrt, wenn |
| --- | --- |
| Quelle | Bezeichnung, herausgebende Stelle oder Fundstelle fehlt |
| Lizenz | Status ungeklärt oder untersagt ist oder der Nachweis fehlt |
| Prüfung | kein Prüfvermerk vorliegt, Person oder Prüffälle fehlen oder das Profil danach geändert wurde |
| Gebiet | kein Gebiet genannt ist oder es das Projektgebiet nicht umfasst |
| Gültigkeit | der Stichtag fehlt oder außerhalb liegt. Erster und letzter Tag gelten mit |
| Prüfmethode | Verfahren oder Version fehlt |
| Ausnahme | Gegenstand, Begründung oder Beleg fehlt |
| Verantwortung | Name oder Rolle fehlt |
| Beispiel | das Profil als synthetisches Beispiel gekennzeichnet ist |

Einfrieren ist auch mit offenen Punkten möglich, damit ein Zwischenstand festgehalten werden kann. Freigeben lässt er sich nicht. Nur der jeweils letzte Stand kann freigegeben werden.

## Bedienung

Der Arbeitsbereich **Regelprofile** öffnet über die Befehlssuche. Links steht die Liste, rechts die Einzelansicht, im schmalen Fenster untereinander. Jede Ansicht beginnt mit den Sperrgründen und nennt zu jedem den nächsten Schritt. Gesperrte Schaltflächen zeigen ihren Grund daneben. Formulare zeigen vor der Übernahme eine Vorschau aus derselben Fachoperation. Strg+Z nimmt jede Übernahme zurück. Fünf erfundene Beispielprofile lassen sich laden, sie sind nie freigabefähig.

## Fachoperation

Alle Änderungen laufen über `regelwerk::Vorgang` ([vorgang.rs](../../src/regelwerk/vorgang.rs)): `bezug`, `aufnehmen`, `entfernen`, `waehlen`, `abwaehlen`, `pruefen`, `einfrieren`, `freigeben`, `widerrufen`. Mehrere Vorgänge bilden einen Schritt im Verlauf. Scheitert einer, bleibt alles unverändert.

Für einen Agenten stehen `Plan::regelwerk_vorschau_json` und `Plan::regelwerk_json` bereit. Prüfen, Freigeben, Widerrufen und Profile mit fertigem Prüfvermerk werden dort abgelehnt. Ein Regelstand vom Agenten trägt dessen Namen.

## Anschluss an den Rechenstand

`src/rechnung` und `src/analyse/rechenstand.rs` sind unverändert.

1. `stand.regel("kennung")?` liefert die `Regelversion` aus einem eingefrorenen Stand.
2. Der Rechenschritt nennt sie wie bisher seine eigene Regelversion.
3. `regelwerk::ergebnis_freigeben` prüft zuerst den Regelstand und ruft dann `Rechenstand::freigeben`. Auch Vorstufen brauchen eine Regel aus diesem Stand und die dort genannte Prüfmethode.

Die Regelversion enthält Fassung und Anfang der Inhaltsprüfsumme. Nach einem Profilwechsel wird ein Ergebnis veraltet, sobald das Rechenmodell die neue Regel nennt. Der alte Lauf bleibt mit seiner Regel im Archiv. Dessen bestehende Obergrenze von 400 Läufen gilt weiter.

## Prüffälle

Alle Fälle sind **geschrieben, noch nicht ausgeführt**.

```sh
cargo test --locked --offline --release -p kionov-plan regelwerk::
```

| Abnahme | Fall |
| --- | --- |
| Historischer Stand bleibt gleich | Fassung 2026 einfrieren und freigeben, auf 2027 wechseln, 2026 entfernen, Projektbezug ändern, neu einfrieren, speichern und laden. Stand 1 wird bytegleich verglichen. |
| Lücken blockieren | 14 Einzelfälle mit genau einem Sperrgrund, darunter fehlende Quelle, ungeklärte Lizenz und fehlende Prüfung. Auch eine von Hand eingetragene Freigabe bleibt wirkungslos. |

| Weitere Fälle | Inhalt |
| --- | --- |
| Referenzfall Rechnung | 2,00 m × 1,50 m = 3,00 m². Freigabe erst mit freigegebenem Regelstand, Wechsel macht das Ergebnis veraltet, alter Lauf ist wiederholbar. |
| Vorstufe | Zwei Öffnungen, 2 × 3,00 m² = 6,00 m². Eine Vorstufe mit Entwurfsregel oder anderer Prüfmethode sperrt. |
| Grenzfall Gültigkeit | Tag davor, erster Tag, letzter Tag und Tag danach |
| Gebiet | Übergeordnetes, gleiches und benachbartes Gebiet, anderes Grundstück, fehlende Zwischenebene |
| Prüfsummen | Ausgeschriebene JSON-Form und zwei unabhängig vom Programm berechnete SHA-256-Werte |
| Agent | Vorschau ohne Änderung, keine Prüfung, keine Freigabe |
| Bestand | Alte Projektdatei ohne Regelprofile, veränderter Regelstand, Rücknahme und Wiederholen |
| Oberfläche | Sperrgründe bei 1440 × 900, 1280 × 720 und 720 × 640, vollständiger Ablauf mit Mausereignissen, Esc bei geänderten Eingaben |

## Grenzen

- Namen sind Angaben im Projekt und keine elektronische Signatur. Ob eine Person zuständig ist, prüft das Programm nicht.
- Die Freigabe steht außerhalb der Prüfsumme, da sie später dazukommt.
- Profile entstehen als JSON-Datei. Ein Formular zum Verfassen gibt es noch nicht.
- Europäische Verfahren und nationale Festlegungen sind noch nicht getrennt (EUR-04). Ausnahmen haben noch kein eigenes Gebiet und keine Grundstückskennung (EUR-08).
- Der Gebietsvergleich beachtet Groß- und Kleinschreibung nicht, verlangt sonst aber dieselbe Schreibweise.
- Die Oberfläche ist deutsch.
- Die Bürovorlagen aus EUR-02 bleiben eigenständig und bestätigen nichts.

## Offen

- Übersetzen, Tests ausführen und die Oberfläche im Programmfenster ansehen. Bilder fehlen noch.
- Kein Fachmodul nutzt die Regelstände bisher. Die Analyse rechnet weiter mit ihrer eigenen Entwurfsregel. Wer `Rechenstand::freigeben` direkt aufruft, umgeht die Prüfung des Regelstands.
- Die JSON-Eingänge sind noch an keinen Agenten angeschlossen.
- Fachliche Prüfung der Sperrgründe und der Rollen durch eine zuständige Person.
