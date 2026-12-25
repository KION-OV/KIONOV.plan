# LUE-07 · Auslässe und Abgleich

Stand 24. Dezember 2026 · Paket LUE-07 · nur synthetische Daten

> **Prüfstand:** Übersetzt. 7 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

| Neu | Inhalt |
| --- | --- |
| Druckverlust am Auslass | Bauteil mit Druckverlust, zugehöriger Luftmenge und Quelle |
| Drosselorgan | Druckverlust offen und geschlossen bei einer Luftmenge, auf Wunsch eine gewählte Einstellung |
| Abgleich | Nötige Drosselung je Auslass, eingestellter Wert, Restabweichung |
| Zulässige Abweichung | Eingabe je Strang mit Quelle. Ohne sie wird die Restabweichung gezeigt, aber nicht bewertet |
| Ansicht „Abgleich“ | Tabelle, Befunde mit Grund, Eingabe und Zwischenwerte |

Das Programm nennt keine Bauteile und keine übliche Toleranz. Die Angaben stehen in `book.lueftung.kanaele.auslassteile` und `anlagen.<Strang>.toleranz`. Beide fehlen in der Datei, solange sie leer sind.

## Verfahren

| Schritt | Methode (Version 1) | Rechnung |
| --- | --- | --- |
| `bauteil_…` | Druckverlust am Auslass | Δp = Δp₀ · (Q / Q₀)² |
| `drossel_…` | Drosselorgan am Auslass | Dieselbe Umrechnung für offen, geschlossen und gewählt |
| `abgleich_…` | Drosselung für den Abgleich | siehe unten |

Für jeden Auslass mit Luft gilt:

1. Überschuss = Druckverlust des ungünstigsten Wegs − Druckverlust des eigenen Wegs.
2. Nötige Drosselung = Überschuss + Druckverlust des offenen Organs.
3. Eingestellt ist der gewählte Wert. Ohne Wahl gilt der beste Wert im Bereich des Organs.
4. Restabweichung = nötig − eingestellt. Über null fehlt Drosselung, unter null ist es zu viel.

Der Druckverlust am Auslass und das offene Drosselorgan zählen zum Weg. Dadurch gehen sie auch in den [ungünstigsten Weg](../LUE-05/Druckverluste.md) und die [Anforderung an das Gerät](../LUE-06/Geraeteauswahl.md) ein.

Die Umrechnung mit dem Quadrat der Luftmenge setzt einen festen Beiwert bei fester Stellung voraus. Weicht die Luftmenge ab, nennt ein Hinweis beide Werte.

**Nicht abgleichbar** ist ein Auslass, wenn das Drosselorgan fehlt oder nicht genug Druck abbaut und der Rest über der zulässigen Abweichung liegt. Ohne diese Angabe gilt nur die Rechengenauigkeit von 0,005 Pa.

**Offen bleibt der Abgleich**, wenn der ungünstigste Weg offen ist, eine Quelle fehlt oder der Druckverlust am Auslass doppelt erfasst ist, also als Bauteil und als Einzelwiderstand der Strecke. Ein Auslass ohne Luft gehört nicht zum Abgleich und ist kein Mangel.

## Bedienung

Im Fenster „Kanäle und Formteile“ die Ansicht „Abgleich“ wählen und einen Auslass anklicken. Sein Weg ist im Grundriss hervorgehoben, an jedem Auslass steht die nötige Drosselung. Änderungen laufen über die Vorschau und lassen sich als ein Schritt zurücknehmen.

Neue Aufträge für Fenster und KI-Agent: `auslassverlust`, `auslassverlust_entfernen`, `drossel`, `drossel_entfernen`, `abweichung`.

## Referenzfall

Abzweig mit zwei Auslässen, Luftdichte 1,2 kg/m³, überall 2 m/s. Alle Werte frei gewählt.

| Größe in Pa | Auslass 3 | Auslass 4 |
| --- | ---: | ---: |
| Gemeinsame Strecke 5 | 4,464 | 4,464 |
| Eigene Strecke | 4,8 | 2,64 |
| Auslass | 10 | 6 |
| Drosselorgan offen bis geschlossen | 1 bis 30 | 2 bis 50 |
| Weg mit offenem Organ | **20,264** | 15,104 |
| Nötige Drosselung | 1 | 5,16 + 2 = **7,16** |

**Abnahme:** Auslass 3 bekommt 144 statt 72 m³/h. Sein Weg steigt auf 71,94944 Pa. Die gemeinsame Strecke 5 führt mehr Luft, deshalb steigt auch der Weg zu Auslass 4 auf 19,38944 Pa. Dort sind nun 54,56 Pa zu drosseln. Das Organ schafft 50 Pa, es bleiben 4,56 Pa. Auslass 4 ist damit nicht abgleichbar, obwohl sich an ihm selbst nichts geändert hat.

Die Werte wurden außerhalb des Programms in Python nachgerechnet.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan lueftung::kanaele::tests::abgleichen
```

| Test | Prüft |
| --- | --- |
| `abgleich_mit_handrechnung` | Referenzfall, gewählte Einstellung, zulässige Abweichung, Herkunft, Wiederholung der Läufe |
| `aenderung_eines_auslasses_wirkt_auf_den_anderen_zweig` | **Abnahme.** Abhängige Ergebnisse veralten, neue Werte am anderen Zweig |
| `ohne_drosselorgan_nicht_abgleichbar` | Hinweis mit abzubauendem Druck |
| `fehlende_und_doppelte_angaben_bleiben_offen` | **Grenzfall.** Doppelte Erfassung, fehlende Quelle, Auslass ohne Luft, Ring |
| `nach_dem_abgleich_sind_alle_wege_gleich` | **Gegenrechnung.** 24 zufällige Stränge |
| `abgleich_ueber_agent_felder_und_alte_projekte` | JSON, Eingabefelder, Prüfung der Werte, Datei ohne neue Felder, gelöschter Auslass |
| `drosselorgan_im_fenster_eintragen` | Echte Klicks und Tastatureingabe, Vorschau, Übernahme, Grundriss, Rücknahme |

## Grenzen und offene Punkte

- Vorbemessung. Die Gegenprobe durch eine Fachperson und die Messung vor Ort bleiben nötig.
- Drosselorgane sitzen nur an Auslässen. Organe in gemeinsamen Zweigen fehlen.
- Die Restabweichung ist ein Druck. Wie viel Luft ein nicht abgeglichener Auslass tatsächlich erhält, wird nicht berechnet.
- Die Anforderung an das Gerät geht vom offenen Organ auf dem ungünstigsten Weg aus. Wird dort zusätzlich gedrosselt, erscheint „zu stark gedrosselt“. Die Anforderung steigt dadurch nicht.
- Eine Umrechnung der Drosselstellung in Grad oder Umdrehungen und die Schallentwicklung sind nicht enthalten.
- Am Bild zu prüfen: Tabelle mit vollständig belegten Werten. Lange Hinweise lagen im Plan übereinander, dort steht jetzt nur noch eine Kurzform.

## Gemeinsame Dateien

Keine. Alle Änderungen liegen unter `src/lueftung/`.
