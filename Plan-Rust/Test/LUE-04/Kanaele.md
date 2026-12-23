# LUE-04 · Kanäle und Formteile

Stand 23. Dezember 2026 · Paket LUE-04 · nur synthetische Daten

> **Prüfstand:** Geschrieben, noch nicht übersetzt und noch nicht ausgeführt. Die Tabellen unten nennen Sollwerte aus der Handrechnung, keine Programmergebnisse. Die Oberfläche wurde noch nicht am Bild geprüft.

## Umfang

Für jeden Zu- und Abluftstrang des Leitungsnetzes lassen sich Kanäle und Formteile erfassen. Verlauf und Länge kommen aus dem Leitungsnetz, die Luftmengen aus den Raumwerten von [LUE-03](../LUE-03/Luftmengen.md). Daraus entstehen Geschwindigkeit und Druckverlust je Teilstrecke sowie der Druckverlust vom Gerät bis zu jedem Auslass.

| Angabe | Inhalt |
| --- | --- |
| Innenmaß | Rund mit Durchmesser oder rechteckig mit Breite und Höhe, in mm |
| Freier Querschnitt | Folgt aus den Innenmaßen. Ein kleinerer Wert in m² lässt sich belegen, etwa bei Einbauten. |
| Reibung | Druckgefälle in Pa/m mit der Luftmenge, für die es gilt, oder Reibungszahl |
| Einzelwiderstand | Bezeichnung, Anzahl, Beiwert, bei Bedarf Bezugsquerschnitt und Punkt im Leitungsnetz |
| Auslass | Eigene Luftmenge, wenn ein Raum mehrere Auslässe derselben Luftart hat |
| Strang | Luftdichte in kg/m³ |

Jede Angabe trägt Quelle, Stand der Quelle und Eingaberevision. Ohne Quelle wird sie gespeichert, das Ergebnis bleibt aber ungeklärt. Das Programm enthält keine Tabellen- oder Richtwerte und schlägt keine Abmessung vor. Die Maße aus dem Leitungsnetz sind Platzbedarf und gelten nicht als Beleg für Innenmaße.

Die Angaben stehen im Projektteil Luftmengen (`book.lueftung.kanaele`, Modul [`src/lueftung/kanaele/`](../../src/lueftung/kanaele.rs)). Den Zugang zum Leitungsnetz enthält [luftkanal.rs](../../src/netze/luftkanal.rs). Er liest nur.

## Rechnung

Das Modul nutzt den gemeinsamen Rechenstand ([RECH-01](../RECH-01/Rechenstand.md)).

| Schritt | Methode (Version 1) | Ergebnis und Zwischenwerte |
| --- | --- | --- |
| `querschnitt_…` | Freier Kanalquerschnitt | Fläche A, freier Querschnitt, hydraulischer Durchmesser 4 · A / U, Umfang U |
| `auslass_…` | Raumluftmenge auf Auslässe | Luftmenge je Auslass. Höchstens ein Auslass darf ohne eigene Angabe sein, er erhält den Rest. |
| `luft_…` | Luftmenge der Teilstrecke | Summe aller Auslässe hinter der Strecke |
| `geschwindigkeit_…` | Mittlere Geschwindigkeit | v = Luftmenge / freier Querschnitt, Luftmenge auch in l/s |
| `druck_…` | Druckverlust der Teilstrecke | Reibung R · l oder λ / dh · ρ/2 · v² · l, Einzelwiderstände Σ n · ζ · ρ/2 · v², Summe. Zwischenwerte: Staudruck, Druckgefälle, Anteil und Geschwindigkeit je Formteil |
| `weg_…` | Druckverlust bis zum Auslass | Summe der Teilstrecken ab Gerät |

**Einheiten.** Benutzt werden „mm“, „m“, „m²“, „m³/h“, „l/s“, „m/s“, „kg/m³“, „Pa“, „Pa/m“ und „1“. Alle sind im Rechenstand vorhanden.

**Wann ein Ergebnis offen bleibt**

- Eine Angabe oder ihre Quelle fehlt. Das Programm nennt jede einzeln.
- Eine Strecke hat keinen Einzelwiderstand. Auch eine Strecke ohne Formteil braucht eine belegte Angabe mit Beiwert 0.
- An einem Abzweig, Bogen oder Richtungswechsel über etwa ein Grad fehlt der Einzelwiderstand. An einem Abzweig braucht jede weiterführende Strecke ihren eigenen Beiwert.
- Das Druckgefälle ist für eine andere Luftmenge belegt als die Strecke führt.
- Ein Raum hat keine Luftmenge, oder mehrere Auslässe eines Raums haben keine eindeutige Aufteilung.
- Der Verlauf hat ein offenes Ende, mehrere Zentralen, einen Ring oder lose Punkte. Die Querschnitte werden trotzdem gerechnet.
- Die Strecke wurde im Leitungsnetz ersetzt.

**Hinweise ohne Sperre.** Innenmaß größer als der Platz im Leitungsnetz, abweichende Luftmenge im Leitungsnetz, Auslass ohne Einzelwiderstand, Reibungszahl zusammen mit einem verringerten freien Querschnitt.

## Bedienung

„Kanäle und Formteile“ in der Befehlssuche oder der gleichnamige Knopf im Fenster „Luftmengen“. Das Fenster zeigt Teilstrecken, Auslässe, Befunde, Eingabefelder und den Rechenstand der gewählten Strecke. „Tabelle kopieren“ liefert alles mit Tabulatoren. Der Grundriss zeigt den gewählten Strang mit Strömungsrichtung, Luftmenge und Geschwindigkeit. Offene Strecken sind gestrichelt.

Jede Änderung ist ein `Kanalauftrag` ([auftrag.rs](../../src/lueftung/kanaele/auftrag.rs)) und landet zuerst in einer Vorschau. „Übernehmen“ schreibt alle vorgemerkten Aufträge als einen Schritt mit einer neuen Eingaberevision. Strg+Z nimmt ihn zurück. Der KI-Agent kann dieselben Aufträge als JSON über `Plan::kanal_json` vormerken. Übernommen wird im Fenster von Hand.

| Auftrag | Wirkung |
| --- | --- |
| `querschnitt`, `reibung` | Innenmaß und Reibungsangabe einer Strecke setzen |
| `formteil`, `formteil_entfernen` | Einzelwiderstand anlegen, ersetzen oder entfernen |
| `strecke_leeren` | Alle Angaben einer Strecke entfernen, auch wenn sie im Leitungsnetz fehlt |
| `auslass` | Eigene Luftmenge eines Auslasses setzen oder entfernen |
| `dichte` | Luftdichte des Strangs setzen |

Eine Änderung am Leitungsnetz löscht keine Angaben. Fehlt eine Strecke oder ein Auslass, erscheint ein Befund.

## Referenzfall

Zuluftstrang mit Gerät (Punkt 1), Abzweig (2) und zwei Auslässen (3 und 4). Luftdichte 1,2 kg/m³. Alle Zahlen sind frei gewählt.

| Strecke | Innen | Frei m² | Länge m | Luft m³/h | v m/s | Reibung Pa | Einzel Pa | Summe Pa |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 · 1 → 2 | 200 × 125 mm | 0,025 | 6 | 180 | 2 | 3,00 | 1,44 | 4,44 |
| 6 · 2 → 3 | 100 × 100 mm | 0,010 | 4 | 72 | 2 | 2,40 | 21,60 | 24,00 |
| 7 · 2 → 4 | Ø 160 mm | 0,015 belegt | 3 | 108 | 2 | 1,20 | 1,20 | 2,40 |

Handrechnung: Der Staudruck beträgt überall 1,2 · 2² / 2 = 2,4 Pa.

- Strecke 5: 0,5 Pa/m · 6 m = 3,0 Pa. Zwei Bögen 2 · 0,3 · 2,4 = 1,44 Pa.
- Strecke 6: 0,025 / 0,1 m · 2,4 Pa · 4 m = 2,4 Pa. Abzweig 1,0 · 2,4 = 2,4 Pa. Das Gitter mit Beiwert 2 bezieht sich auf 0,005 m², dort sind es 4 m/s und 9,6 Pa Staudruck, also 19,2 Pa.
- Strecke 7: 0,4 Pa/m · 3 m = 1,2 Pa. Durchgang 0,5 · 2,4 = 1,2 Pa.
- Auslass 3: 4,44 + 24,00 = **28,44 Pa**. Auslass 4: 4,44 + 2,40 = **6,84 Pa**.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan lueftung::kanaele::
```

| Test | Prüft | Ergebnis |
| --- | --- | --- |
| `referenzstrang_mit_handrechnung` | **Abnahme.** Referenzfall oben mit Zwischenwerten, Einheiten und Herkunft | noch nicht ausgeführt |
| `strang_im_projekt_mit_vorschau_und_ruecknahme` | **Abnahme.** Strang im Haus am Hof, Vorschau ohne Planänderung, Auftrag des Agenten, eine Eingaberevision, Rücknahme, Speichern und Laden, gelöschte Strecke | noch nicht ausgeführt |
| `gegenrechnung_mit_leistungsbilanz` | **Unabhängige Gegenrechnung.** 24 wiederholbar erzeugte Stränge. Druckverlust direkt aus der Luftmenge: rund 8 λ l ρ Q² / (π² d⁵), rechteckig λ l ρ Q² (b + h) / (4 b³ h³), einzeln ζ ρ Q² / (2 A²). Die Summe Q · Δp der Auslässe muss der Summe der Strecken entsprechen. | noch nicht ausgeführt |
| `ohne_quelle_bleibt_das_ergebnis_offen` | **Grenzfall.** Alle Zahlen vorhanden, eine Quelle fehlt | noch nicht ausgeführt |
| `druckgefaelle_gilt_nur_fuer_seine_luftmenge` | **Grenzfall.** Geänderter Raumwert sperrt das alte Druckgefälle. Luftmenge 0 ergibt 0 Pa. | noch nicht ausgeführt |
| `mehrere_auslaesse_im_raum_brauchen_eigene_mengen` | **Grenzfall.** Zwei Auslässe: offen, Rest, zu viel, zu wenig | noch nicht ausgeführt |
| `unklarer_verlauf_wird_nicht_gerechnet` | **Grenzfall.** Offenes Ende, Ring, loser Punkt, zweite Zentrale | noch nicht ausgeführt |
| `fehlende_angaben_werden_genannt` | Jede Lücke einzeln, eigener Beiwert am Abzweig, Raum ohne Luftmenge | noch nicht ausgeführt |
| `richtungswechsel_wird_erkannt` | Gerader Durchgang und Knick | noch nicht ausgeführt |
| `aenderung_rechnet_nur_betroffene_strecken_neu` | Unbeteiligte Strecken bleiben gültig. Jeder Lauf lässt sich bitgleich wiederholen. | noch nicht ausgeführt |
| `eingaben_werden_geprueft` | Freier Querschnitt größer als die Fläche, ungültige Werte, fremde Punkte, ersetzte Strecke | noch nicht ausgeführt |
| `hinweise_sperren_kein_ergebnis` | Platz im Leitungsnetz, abweichende Luftmenge, hydraulischer Durchmesser | noch nicht ausgeführt |
| `agent_und_felder_nutzen_dieselben_auftraege` | JSON und Eingabefelder, Zahlen mit Komma | noch nicht ausgeführt |
| `abluft_nutzt_abluftwerte_und_zeigt_zum_geraet` | Abluftwerte und Strömungsrichtung | noch nicht ausgeführt |
| `projekte_ohne_kanaele_bleiben_unveraendert` | Projektdatei ohne das neue Feld | noch nicht ausgeführt |

Die Formeln der Gegenrechnung wurden vorab außerhalb des Programms in Python an 24 Zufallssträngen gegen die Formeln der Tabelle „Rechnung“ verglichen und stimmten überein. Das prüft die Formeln, nicht den Programmcode.

## Grenzen und offene Punkte

- Keine Dimensionierung, kein Nachweis nach einer Norm und keine fachliche Freigabe. Eine Gegenprobe durch eine Fachperson steht aus.
- Die Reibungszahl wird übernommen und nicht gegen Reynoldszahl oder Rauheit geprüft. Das gilt auch für die Luftdichte und die Temperatur im Kanal.
- Beiwerte beziehen sich auf den freien Querschnitt der eigenen Strecke oder auf den angegebenen Bezugsquerschnitt. Ob das zur Quelle passt, prüft eine Person.
- Filter, Schalldämpfer und andere Bauteile mit Kennlinie, der Vergleich paralleler Wege, Abgleich und Ventilatorauslegung sind nicht enthalten.
- Ringe, Vermaschungen und Überströmstränge werden nicht gerechnet.
- Ein noch nicht übernommener Entwurf der Luftmengen wirkt nicht auf die Vorschau der Kanäle.
- Die Luftdichte eines gelöschten Strangs bleibt im Projekt gespeichert. Einen Auftrag zum Entfernen gibt es noch nicht.
- Planblatt, PDF und IFC enthalten Querschnitte und Druckverluste noch nicht.
- Am Bild zu prüfen: Fenster und Tabellen bei 1440, 1280, 1024 und 720 Bildpunkten Breite, Beschriftung im Grundriss neben den Luftmengen.
