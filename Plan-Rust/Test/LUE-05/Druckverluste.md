# LUE-05 · Druckverluste

Stand 24. Dezember 2026 · Paket LUE-05 · nur synthetische Daten

> **Prüfstand:** Übersetzt. 10 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

[LUE-04](../LUE-04/Kanaele.md) rechnet schon den Druckverlust je Teilstrecke und die Summe bis zu jedem Auslass. LUE-05 ergänzt das:

| Neu | Inhalt |
| --- | --- |
| Rauheit | Dritte Art der Reibungsangabe neben Reibungszahl und Druckgefälle, in mm mit Quelle |
| Zähigkeit | Kinematische Zähigkeit der Luft je Strang in mm²/s mit Quelle. Nur für Strecken mit Rauheit nötig |
| Ungünstigster Weg | Größter Druckverlust vom Gerät bis zu einem Auslass, je Strang und damit getrennt nach Zu- und Abluft |
| Mengenbilanz | Summe der Auslässe gegen die Luftmenge am Gerät |
| Ansicht „Druckverlust“ | Alle Stränge, alle Wege, Teilstrecken eines Wegs, Befunde mit Grund |

Rauheit, Zähigkeit und Beiwerte sind Eingaben. Das Programm schlägt keine Werte vor. Die Angaben stehen in `book.lueftung.kanaele`. Das neue Feld `zaehigkeiten` fehlt in der Datei, solange es leer ist.

## Verfahren

| Schritt | Methode (Version 1) | Ergebnis und Zwischenwerte |
| --- | --- | --- |
| `reibungszahl_…` | Reibungszahl nach Colebrook | Re = v · dh / ν und λ. Zwischenwerte: bezogene Rauheit k / dh, Zahl der Rechenschritte |
| `druck_…` | aus LUE-04, nach Darcy und Weisbach | Δp = λ · l / dh · ρ/2 · v² + Σ n · ζ · ρ/2 · v² |
| `unguenstig` | Ungünstigster Weg und Mengenbilanz | Druckverlust, Luftmenge, Auslass. Zwischenwerte: Druckverlust je Weg, Luftmenge am Gerät |

Die Reibungszahl hängt vom Strömungsbereich ab:

| Bereich | Rechnung |
| --- | --- |
| Re bis 2320, runder Kanal | λ = 64 / Re (Hagen und Poiseuille) |
| Re bis 2320, Rechteckkanal | Bleibt offen. Der Faktor 64 gilt nur für den Kreis. |
| Re 2320 bis 4000 | Colebrook mit Hinweis auf den unsicheren Übergang |
| Re ab 4000 | 1/√λ = −2 · lg(2,51 / (Re · √λ) + k / (3,71 · dh)) |

Die Gleichung stammt aus C. F. Colebrook, „Turbulent Flow in Pipes, with particular reference to the Transition Region between the Smooth and Rough Pipe Laws“, Journal of the Institution of Civil Engineers 11 (1939). Über 5 % bezogener Rauheit erscheint ein Hinweis.

**Der ungünstigste Weg bleibt offen**, wenn

- ein Weg zu einem Auslass offen ist, denn er könnte der ungünstigste sein,
- der Strang ein offenes Ende hat, auch an einem Ast ohne Auslass,
- der Strang einen Ring, lose Punkte oder mehrere Zentralen hat,
- kein Auslass Luft führt oder die Mengenbilanz nicht aufgeht.

Ein Auslass mit 0 m³/h zählt nicht mit und wird genannt. Bei gleichem Druckverlust gilt die kleinere Punktnummer.

Das Verfahren `druck_…` behält Version 1. Es liest die Reibungszahl nun auch aus dem vorgelagerten Schritt. Frühere Läufe ergeben unverändert dieselben Werte.

## Bedienung

Im Fenster „Kanäle und Formteile“ gibt es die Ansichten „Teilstrecken und Angaben“ und „Druckverlust“. Ein Klick auf einen Weg zeigt seine Teilstrecken in der Tabelle und hebt ihn im Grundriss hervor. Am Ende steht der Druckverlust ab Gerät. Ohne Auswahl ist der ungünstigste Weg hervorgehoben. „Zwischenwerte dieses Wegs“ lässt sich aufklappen.

Neuer Auftrag für Fenster und KI-Agent: `zaehigkeit`. Der Auftrag `reibung` nimmt zusätzlich `rauheit`.

## Referenzfall

Zwei parallele Wege hinter einem Abzweig. Luftdichte 1,2 kg/m³, Zähigkeit 15 mm²/s, Rauheit 0,15 mm, alles frei gewählt.

| Strecke | Innen | Länge m | Luft m³/h | v m/s | Re | λ | Reibung Pa | Einzel Pa | Summe Pa |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | Ø 200 mm | 6 | 360 | 3,1831 | 42 441 | 0,023916 | 4,3617 | 3,6476 | 8,0093 |
| 6 | Ø 125 mm | 4 | 144 | 3,2595 | 27 162 | 0,026842 | 5,4754 | 8,9244 | 14,3998 |
| 7 | Ø 160 mm | 3 | 216 | 2,9842 | 31 831 | 0,025562 | 2,5609 | 4,8088 | 7,3697 |

Weg zu Auslass 3: 8,0093 + 14,3998 = **22,4091 Pa**, der ungünstigste. Weg zu Auslass 4: 8,0093 + 7,3697 = **15,3790 Pa**. Mengenbilanz: 144 + 216 = 360 m³/h.

Die Werte entstanden vorab außerhalb des Programms in Python, λ über Intervallhalbierung.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan lueftung::kanaele::tests::druckverlust
```

| Test | Prüft |
| --- | --- |
| `zwei_parallele_wege_mit_handrechnung_und_mengenbilanz` | **Abnahme.** Referenzfall, Zwischenwerte, Herkunft, Wiederholung der Läufe |
| `colebrook_stimmt_mit_intervallhalbierung` | **Gegenrechnung.** 42 Paare aus Re und Rauheit mit einem anderen Lösungsweg |
| `stroemungsbereiche_werden_unterschieden` | **Grenzfall.** Laminar gegen Hagen und Poiseuille, Übergang, Rechteckkanal, ohne Luft, grobe Rauheit |
| `ohne_zaehigkeit_bleibt_der_druckverlust_offen` | Fehlende Angabe und fehlende Quelle |
| `loses_ende_und_ring_liefern_keinen_unguenstigsten_weg` | **Grenzfall.** Unklarer Verlauf |
| `modellaenderung_macht_ergebnisse_sofort_veraltet` | Geänderte Länge, nur abhängige Schritte veralten |
| `gleichstand_und_auslass_ohne_luft` | Eindeutige Auswahl des Wegs |
| `zu_und_abluft_bleiben_getrennt` | Je Strang ein eigenes Ergebnis |
| `rauheit_ueber_agent_felder_und_alte_projekte` | JSON, Eingabefelder, Prüfung der Werte, Datei ohne neues Feld |
| `weg_anklicken_und_im_grundriss_sehen` | Echte Klicks auf Ansicht und Weg, Beschriftung im Grundriss |

## Grenzen und offene Punkte

- Vorbemessung. Die Gegenprobe durch eine Fachperson steht aus.
- Rauheit, Zähigkeit und Dichte werden nicht auf Plausibilität zur Quelle, zur Temperatur oder zum Luftdruck geprüft. Die Luft gilt als überall gleich dicht.
- Rechteckkanäle rechnen mit dem hydraulischen Durchmesser. Laminare Strömung darin braucht eine belegte Reibungszahl.
- Der ungünstigste Weg umfasst nur das Leitungsnetz ab Gerät. Außenluft- und Fortluftseite sowie Filter kommen mit LUE-06 dazu.
- Planblatt, PDF und IFC enthalten die Werte noch nicht.
- Am Bild zu prüfen: Beschriftung am Ende des Wegs neben dem Raumstempel, mit vollständig belegten Werten.

## Gemeinsame Dateien

Keine. Alle Änderungen liegen unter `src/lueftung/`.
