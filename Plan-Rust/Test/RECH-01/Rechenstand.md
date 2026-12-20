# RECH-01 · Einheitlicher Rechenstand

Prüfbericht vom 17. Dezember 2026. Technischer Abschluss des Pakets in `main`. Die Koordination trägt Roadmap und Handbücher nach dem gemeinsamen Gesamttest nach.

## Was entstanden ist

Das neue Modul [`src/rechnung/`](../../src/rechnung/mod.rs) ist der gemeinsame Rechenstand für alle Fachrechnungen. Es rechnet selbst nichts Fachliches.

**Rechenmodell (AnalysisModel).** `Rechenmodell` verbindet das Fachmodell (Modellkennung und Planindex) mit Eingaben und Rechenschritten.

- Jede Eingabe hat eine Art (Geometrie, Kennwert, Randbedingung, Annahme), einen Wert, eine zulässige Einheit und eine Herkunft. Die Herkunft besteht aus dem Objekt (Bauteiltoken, Bibliotheksschlüssel oder Eingabegruppe) und seinem Stand (Prüfsumme der Geometrie, Bibliotheksstand oder Quelle mit Version). Bei Kennwerten aus der Bauteilbibliothek steht zusätzlich das Material mit Kennung und Revision.
- Jeder Rechenschritt nennt Methode mit Version, Regelwerk mit Stand, seine Eingaben und seine Ergebnisse mit Einheit. Ein Schritt kann Ergebnisse anderer Schritte lesen (`<schritt>.<ergebnis>`).
- `pruefe()` lehnt unbekannte Einheiten, nicht endliche Werte, fehlende Herkunft, offene Bezüge und zyklische Abhängigkeiten ab und liefert eine Rechenreihenfolge.
- Verfahren lesen ihre Werte immer mit der erwarteten Einheit. Eine abweichende Einheit führt zu einem Fehler im betroffenen Schritt.

**Abhängigkeitsgraph und Zustand „veraltet“.** `Rechenstand::uebernehme()` vergleicht das neue Rechenmodell mit dem bisherigen. Geänderte, neue oder entfernte Eingaben sowie geänderte Schrittdefinitionen (Methode, Regelversion, Eingabeliste) markieren genau die direkt und mittelbar abhängigen Schritte als veraltet, jeweils mit den Ursachen. Gerechnet wird dabei nichts. `rechne()` rechnet anschließend nur offene, veraltete oder fehlerhafte Schritte in Abhängigkeitsreihenfolge. Ein Fehler bleibt beim Schritt stehen, die Folgeschritte melden „Vorstufe ohne gültiges Ergebnis“.

**Reproduzierbare Läufe.** Jeder Lauf speichert seine vollständigen Eingaben einschließlich der Werte vorgelagerter Ergebnisse (mit deren Lauf-ID als Stand), die Eingabeprüfsumme, die Programmversion, Ergebnisse, Zwischenwerte und Warnungen. Die Lauf-ID ist eine Prüfsumme über diese Angaben. Alle Läufe landen im Archiv (höchstens 400, freigegebene werden zuletzt verdrängt). `reproduziere()` wiederholt einen gespeicherten Lauf aus seinen eigenen Eingaben und vergleicht bitgenau. `vergleiche()` stellt zwei Läufe feldweise gegenüber. Veränderte Protokolle fallen über Prüfsumme und ID auf.

**Freigabe.** `freigeben()` akzeptiert nur `Akteur::Person` mit Namen, ein gültiges Datum und ein gültiges Ergebnis. Ein Agent kann nicht freigeben. Die Freigabe wird am Lauf und im Archiv vermerkt. Sobald das Ergebnis veraltet, gilt sie nicht mehr. Führt eine Rücknahme wieder zu demselben Lauf, gilt die archivierte Freigabe erneut, weil Eingaben und Werte identisch sind.

## Erster Verbraucher: Hülle und Anschlüsse

[`src/analyse/rechenstand.rs`](../../src/analyse/rechenstand.rs) bildet aus dem Zonenmodell und den Analyseeingaben ein Rechenmodell mit diesen Schritten:

| Schritt | Methode | Eingaben | Ergebnisse |
|---|---|---|---|
| `transmission` | Hüllflächen und Leitwerte v1 | Netto-Außenflächen je Wandabschnitt, Fenster, Tür, Boden und Dach mit Bauteiltoken, U-Werte aus Bibliothek oder dokumentierter Eingabe | Flächen, gebundener und pauschaler Wandanteil, sonstiger Leitwert |
| `variante_a`, `variante_b` | Außenwand mit Dämmvariante v1 | Transmission, λ, Restwiderstand, jeweilige Dämmstärke | U Außenwand, H |
| `gradstunden` | Gradstunden im Zeitfenster v1 | Raumtemperatur, Zeit pro Tag, Außenmittel, Tage | Kh |
| `energie_a`, `energie_b` | Transmissionsenergie v1 | H der Variante, Gradstunden | kWh |
| `anschluesse_1` bis `_3` | Anschlusslängen v1 | Linien der gemeinsamen Anschlussbibliothek je Gruppe (Wand, Decke und Dach, Öffnung) | Länge, Anzahl, Länge je Anschlussart als Zwischenwert |
| `anschluesse` | Summe der Anschlusslängen v1 | Gruppensummen | Gesamtlänge |

Die Zerlegung summiert in derselben Reihenfolge wie die bisherige Funktion `thermal`. Die Ergebnisse sind bitgleich. Der Test vergleicht die vollständige JSON-Ausgabe von `Heat` für das Zwei-Zonen-Modell, das Beispielhaus und das Beispielhaus mit zugeordneten Außenwänden aus der Bibliothek. Fehlermeldungen bei offenem Zonenmodell sind identisch. Die Studie rechnet `thermal` unverändert weiter. Der Rechenstand erscheint zusätzlich unter `results.rechenstand` in der gespeicherten Analyse. Der Analyse-Editor hält einen Rechenstand über mehrere Rechnungen, damit nur abhängige Schritte neu entstehen und frühere Läufe im Archiv bleiben.

Der Hygrothermik-Solver ist nicht angebunden.

## Abnahme

| Kriterium | Nachweis |
|---|---|
| Ein Eingabewert ändert sich, nur abhängige Ergebnisse werden ungültig | `rechnung::tests::eingabe_aendern_invalidiert_nur_abhaengige_ergebnisse`, `analyse::rechenstand::tests::eingabe_aendern_invalidiert_nur_abhaengige_huellergebnisse`. Raumtemperatur betrifft nur `gradstunden`, `energie_a`, `energie_b`. Dämmung A nur `variante_a` und `energie_a`. U Fenster Transmission, beide Varianten und Energien, nicht Gradstunden und Anschlüsse. Ein breiteres Fenster betrifft Transmission und Öffnungsanschlüsse, nicht Gradstunden und Wandanschlüsse. Unveränderte Schritte behalten denselben Lauf. |
| Historische Ergebnisse bleiben reproduzierbar | `rechnung::tests::historisches_ergebnis_bleibt_reproduzierbar`, `analyse::rechenstand::tests::historischer_huelllauf_ist_reproduzierbar_und_freigabe_bleibt_personen_vorbehalten`. Der archivierte Lauf wird nach Eingabeänderung, Speichern und Laden bitgleich wiederholt und entspricht dem damaligen `thermal`-Ergebnis. |
| Methode und Regelversion | `methodenwechsel_invalidiert_den_schritt_und_seine_folgen`. Nicht registrierte Methodenversionen enden im Fehler des Schritts. |
| Freigabe nur durch eine Person | `freigabe_nur_durch_person_und_nur_fuer_gueltige_ergebnisse` |
| Einheiten, Bezüge, Zyklen, Manipulation | `einheiten_bezuege_und_zyklen_werden_geprueft`, `manipuliertes_protokoll_und_fremde_programmversion_werden_erkannt` |

Gezielte Läufe am 17. Dezember 2026 mit `cargo test --locked --package kionov-plan` (Toolchain `stable-x86_64-pc-windows-gnu`):

- Filter `rechnung::`: 6 bestanden, 0 fehlgeschlagen.
- Filter `analyse::`: 17 bestanden, 0 fehlgeschlagen. Darin die drei neuen Verbrauchertests und alle bisherigen Analysetests unverändert.

Kein Gesamtlauf und keine Fensterprobe. Beides übernimmt die Koordination.

## Einordnung der ENE-03-Vorarbeit

Die ENE-03-Vorarbeit (`analyse/anschluesse.rs`, `analyse/huelle.rs`, `analyse/bauphysik.rs`, `Bibliothek/anschluesse.rs`) ist ohne Rechenstand entstanden. Sie sichert Aktualität bisher über zwei globale Prüfsummen (`model_hash`, `inputs_hash`) und eine Historie mit höchstens zwei Ständen in `Settings`. Jede Modelländerung macht damit alle Ergebnisse der Studie zugleich ungültig, auch Sonnenstand und Netz. Herkunft, Einheit und Methode einzelner Werte sind nicht festgehalten. `folgen.rs` leitet geänderte Bauteile und Prüfschritte zwar fein ab, verbindet sie aber nicht mit einzelnen Ergebnissen.

Mit RECH-01 gilt für diesen Bestand:

- Die Hüllflächen aus `huelle.rs` und die Bauteilzuordnung aus `bauteile.rs` sind unverändert die Datenquelle. Sie werden als Eingaben mit Bauteiltoken und Geometrieprüfsumme in den Rechenstand übernommen.
- Die Anschlusslinien aus `Bibliothek/anschluesse.rs` werden je Gruppe als eigene Schritte geführt. Eine Fensteränderung betrifft damit nur die Öffnungsanschlüsse. Ein ψ-Wert wird weiterhin nicht angesetzt. Die Wärmebrückenbilanz bleibt bei der Fach-App.
- `bauphysik.rs` (Projektion für KIONOV.buildingphysics) bleibt bewusst unberührt. Die Austauschdatei enthält weiterhin keine Ergebnisse.
- `model_hash`, `inputs_hash` und die zweistufige Historie bleiben vorerst bestehen, weil Plan-Dateien, Rücknahme und Folgenliste darauf aufbauen. Sie sind künftig durch den Rechenstand ersetzbar.

## Offen

- Der Rechenstand wird noch nicht im Plan gespeichert. Er lebt im Analyse-Editor und in der gespeicherten Analyse-JSON. Für dauerhafte Freigaben braucht es ein Feld im Planformat mit Migration und Rücknahme über die gemeinsame Transaktion. Das berührt `modellkern` und `detail::Book` außerhalb dieses Pakets.
- Die Oberfläche zeigt Zustand, Ursachen und Freigabe noch nicht an. Eine Freigabe ist bisher nur über die Schnittstelle möglich.
- Sonnenstand und Netzverluste laufen noch außerhalb des Rechenstands.
- Weitere Verbraucher (STR, HEI, ELT, LIC, AKU, BRA, BAA) schließen sich über eigene Schritte und registrierte Verfahren an. Alte Verfahrensversionen müssen registriert bleiben, solange deren Läufe reproduzierbar sein sollen.
- Die Abhängigkeit hängt an Eingabeschlüsseln. Die Hüllelemente sind in Rechenreihenfolge nummeriert. Kommt ein Element hinzu, verschieben sich die Nummern und die ganze Transmission wird neu gerechnet. Das ist fachlich richtig, weil sich die Summe ändert, kostet aber bei sehr großen Modellen Rechenzeit.
