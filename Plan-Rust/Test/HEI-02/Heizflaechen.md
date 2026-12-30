# HEI-02 · Heizflächen

Stand 29. Dezember 2026 · Paket HEI-02 · nur synthetische Daten

> **Prüfstand:** Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Das Prüfbild ist noch nicht aufgenommen. Die Zahlen unten standen vor dem ersten Lauf in der Handrechnung. Eine unabhängige fachliche Gegenprobe durch eine Person steht aus.

## Umfang

Ein Raum erhält Heizkörper und Fußbodenheizungen. Das Programm rechnet ihre Leistung aus den Werten des Herstellers auf Vorlauf, Rücklauf und Raumtemperatur um und vergleicht die Summe sofort mit der Heizlast aus [HEI-01](../HEI-01/Heizlast.md). Der Raum meldet Reserve, fehlende Leistung oder den Grund, warum der Vergleich offen ist.

Vorlauf und Rücklauf stehen am **Heizkreis**. Eine Änderung dort wirkt auf alle Heizflächen, die daran hängen.

| Art | Angaben | Ohne diese Angabe |
| --- | --- | --- |
| Heizkörper | Normleistung, Heizkörperexponent, Vorlauf, Rücklauf und Raumluft bei der Prüfung | offen |
| Fußbodenheizung | belegte Fläche, Kennwert K_H und Grenzwärmestromdichte für Verlegeabstand und Bodenbelag | offen |
| Fußbodenheizung, wahlweise | zulässige mittlere Bodentemperatur aus Projekt oder Regelprofil | ohne diese Grenze gerechnet |

Jeder Wert trägt Quelle, Stand und Eingaberevision. Das Programm enthält keine Produktdaten und schlägt keine vor. Der Knopf „Prüfung bei 75/65/20 °C“ füllt nur die übliche Prüfbedingung ein und verlangt wie jede Eingabe eine Quelle.

## Verfahren und Quellen

Übertemperatur für beide Arten: Δθ = (θV − θR) / ln((θV − θi) / (θR − θi)).

| Schritt | Methode (Version 1) | Rechnung |
| --- | --- | --- |
| `heizflaeche_…` | Wärmeleistung eines Heizkörpers | Φ = Φ_N · (Δθ / Δθ_N)^n |
| `heizflaeche_…` | Wärmeleistung einer Fußbodenheizung | q = K_H · Δθ, höchstens Grenzwärmestromdichte und Wert aus der Bodentemperatur, Φ = q · A |
| `deckung_…` | Deckung der Heizlast durch Heizflächen | Rest = Σ Φ − Heizlast |

Die mittlere Bodentemperatur folgt aus der Basiskennlinie q = 8,92 · (θF − θi)^1,1.

| Quelle | Belegt |
| --- | --- |
| [Heizkörperleistung nach DIN EN 442-2, Rechner mit Formeln](https://www.deutschland-rechner.de/heizkoerper-leistung-rechner) | Logarithmische Übertemperatur, Potenzansatz und 49,83 K bei 75/65/20 °C |
| [Thermoclip, Technisches Handbuch](https://www.thermolutz.de/fileadmin/_migrated/content_uploads/TCLIP_Techn_Handbuch.pdf) | q = K_H · Δϑ_H mit logarithmischer Heizmittelübertemperatur |
| [Danfoss, Handbuch Fußbodenheizung](https://assets.danfoss.com/documents/latest/100638/AG000086464394de-000101.pdf) | Die Grenzwärmestromdichte begrenzt die Auslegung |
| [Wikipedia, Fußbodenheizung](https://de.wikipedia.org/wiki/Fu%C3%9Fbodenheizung) | Basiskennlinie nach EN 1264, Beispiel 29 °C Boden bei 20 °C Raumluft mit rund 100 W/m² |

Die Normen selbst lagen nicht vor. Die Belege sind Herstellerunterlagen und frei zugängliche Darstellungen. Normtabellen sind nicht übernommen.

**Offen statt null.** Fehlt ein Wert, bleibt die Leistung offen und nennt ihn. Dasselbe gilt, wenn der Rücklauf nicht wärmer als der Raum ist oder die Fußbodenheizung mehr Fläche belegt, als der Raum hat. Eine offene Heizfläche lässt auch die Deckung offen, selbst wenn andere Heizflächen gerechnet sind.

**Wärme aus Nachbarräumen.** Verglichen wird mit der Summe aus HEI-01. Reicht die Heizfläche nur mit der Wärme aus wärmeren Nachbarräumen, nennt ein Hinweis die fehlende Leistung ohne sie.

## Bedienung

Im Fenster „Heizlast je Raum“ stehen oben die Heizkreise. Die Raumtabelle hat eine Spalte „Heizfläche W“, der Status nennt Reserve oder Fehlbetrag. Zum gewählten Raum erscheinen Urteil, Tabelle der Heizflächen und Formular. Der Grundriss zeigt bei der Heizlast „Heizfläche reicht“, „Heizfläche fehlt … W“ oder „Heizfläche offen“. „Tabelle kopieren“ und der Rechenstand enthalten die neuen Schritte.

Jede Änderung ist ein `Auftrag` und läuft über dieselbe Vorschau wie HEI-01. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück. Der KI-Agent nutzt denselben Eingang `Plan::heizlast_json`.

| Auftrag | Wirkung |
| --- | --- |
| `heizkreis`, `heizkreis_entfernen` | Vorlauf und Rücklauf anlegen, ändern, entfernen. Ein benutzter Heizkreis bleibt stehen. |
| `heizflaeche`, `heizflaeche_entfernen` | Heizfläche anlegen, ersetzen, entfernen. Unveränderte Werte behalten ihre Quelle. |

Heizflächen liegen in den Raumangaben der Heizlast. „Raum zuordnen“ und „Raum leeren“ nehmen sie mit. Ältere Projektdateien haben die beiden Felder nicht, öffnen unverändert und erhalten sie erst mit der ersten Eingabe.

## Handrechnung

Referenzraum links aus HEI-01: 20 °C, Heizlast 624,352 W, lichte Fläche 10,64 m². Datenblattwerte frei gewählt.

**Heizkörper**, 1400 W bei 75/65/20 °C, Exponent 1,3. Prüfung: Δθ_N = 10 / ln(55 / 45) = 49,8329 K.

| Heizkreis | Δθ | (Δθ / Δθ_N)^1,3 | Leistung | Gegen 624,352 W |
| --- | ---: | ---: | ---: | --- |
| 55/45 °C | 10 / ln(35 / 25) = 29,7201 K | 0,510734 | 715,028 W | deckt, Reserve 90,676 W |
| 45/35 °C | 10 / ln(25 / 15) = 19,5762 K | 0,296807 | 415,530 W | zu klein, es fehlen 208,822 W |

**Fußbodenheizung**, K_H = 5 W/(m²K), Grenze 100 W/m².

| Heizkreis | Δθ | q | Fläche | Leistung | Gegen 624,352 W |
| --- | ---: | ---: | ---: | ---: | --- |
| 35/28 °C | 7 / ln(15 / 8) = 11,1357 K | 55,6785 W/m² | 9 m² | 501,107 W | zu klein |
| 35/28 °C | 11,1357 K | 55,6785 W/m² | 10 m² | 556,785 W | zu klein, es fehlen 67,567 W |
| 42/36 °C | 6 / ln(22 / 16) = 18,8410 K | 94,2052 W/m² | 9 m² | 847,847 W | deckt |

**Grenzfall zu kleine Fläche.** Bei 35/28 °C wären 624,352 / 55,6785 = 11,21 m² nötig. Der Raum hat 10,64 m². Die Fußbodenheizung kann ihn bei diesen Temperaturen allein nicht decken.

**Grenzen der Leistung.** Bei 55/45 °C ergäben sich 148,601 W/m². Mit 90 W/m² Grenze zählen 9 · 90 = 810 W. Eine zulässige Bodentemperatur von 29 °C erlaubt 8,92 · 9^1,1 = 100,007 W/m².

**Nachbarwärme.** Der rechte Raum braucht 379,528 W, ohne die 72 W vom Nachbarn 451,528 W. Eine Heizfläche mit 400 W reicht und erhält den Hinweis, dass ohne den Nachbarn 51,528 W fehlen.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan heizlast::
```

Alle Tests sind im gemeinsamen Lauf des Blocks bestanden.

| Test | Prüft |
| --- | --- |
| `zwei_temperaturniveaus_am_selben_raum` | **Abnahme.** 55/45 und 45/35 °C am selben Raum |
| `fussbodenheizung_ist_bei_niedrigem_vorlauf_zu_klein` | **Grenzfall** zu kleine Fläche, mehr Heizfläche als Boden, zweites Temperaturniveau |
| `grenzwaermestromdichte_und_bodentemperatur_begrenzen_die_leistung` | Grenze des Herstellers und Bodentemperatur |
| `fehlende_angaben_bleiben_offen` | Jede nötige Angabe fehlt einmal, zu kalter Rücklauf, offene Heizlast |
| `heizkreis_wirkt_auf_alle_seine_heizflaechen` | Zwei Räume an einem Heizkreis, Entfernen erst ohne Heizflächen |
| `deckung_nur_mit_nachbarwaerme_wird_genannt` | Hinweis am rechten Raum |
| `gegenrechnung_mit_temperaturverlauf` | Gegenrechnung ohne Logarithmus: Mittel des Temperaturverlaufs mit der Simpsonregel, fünf Temperaturpaare, bitgleiche Wiederholung der Läufe |
| `quelle_nummern_und_grenzen_werden_geprueft` | Fehlende Quelle, unbekannte Nummern, unpassende Größen, Quelle je Wert |
| `agent_vorschau_ruecknahme_und_speichern` | JSON-Aufträge, Vorschau, ein Rücknahmeschritt, Speichern und Laden |
| `aeltere_heizlast_ohne_heizflaechen_bleibt_lesbar` | Dateien aus HEI-01 |
| `tabelle_nennt_heizflaeche_und_deckung` | Kopierte Tabelle |
| `heizkoerper_mit_maus_und_tastatur` | Echte Klicks und Eingaben bis zur Rücknahme mit Strg+Z |

Prüfbild: `Heizflaechen` am Ende der Technikbilder, Wohnhaus mit einem Heizkörper und einer Fußbodenheizung.

## Grenzen

- Vorbemessung bis zur Freigabe durch eine Fachperson. Kein Nachweis nach EN 442 oder EN 1264.
- Für Heizkörper lässt sich die Vorderkante im Heizflächenformular mit zwei Punkten, Unterkante, Höhe und eigener Quelle angeben. Im Grundriss ist sie während der Heizlastprüfung sichtbar. Tiefe, Rückseite, 3D-Körper und IFC für Heizkörper bleiben offen. Für verlegte Bodenrohre gilt [HEI-03](../HEI-03/Fussbodenheizung.md).
- Abschläge für Verkleidung, Nische, Anschlussart oder Farbe eines Heizkörpers sind nicht enthalten. Sie gehören in die eingegebene Normleistung.
- Randzone und Aufenthaltszone der Fußbodenheizung sind zwei getrennte Heizflächen mit eigener Fläche und Grenze.
- Die Wärmeabgabe der Fußbodenheizung nach unten ist nicht gerechnet. Ein Hinweis am Raum nennt das.
- Massenstrom, Druckverlust, Ventile, Regelung und Aufheizleistung fehlen. Heizenergiebedarf gehört nicht zu diesem Paket.
- Die belegte Fläche vergleicht das Programm mit der lichten Raumfläche ohne Einbauten.

## Änderungen an gemeinsamen Dateien

| Datei | Eintrag |
| --- | --- |
| `src/rechnung/mod.rs` | Einheit „W/m²“ |
| `src/mitrechnung/energie/tests.rs` | Ein Testwert nutzt für die neuen Felder den Vorgabewert |
| `src/fensterprobe/technikbild.rs` | Ein Prüfbild am Ende der Reihe |

## Offene Punkte

- Am 30. Dezember 2026 sind die gezielten Prüfungen zu Lage, Maus- und Tastatureingabe, zwei Temperaturniveaus und älteren Dateien bestanden. Der [Aufmaßtest](../../src/laserscan/kandidaten/tests.rs) liest die gemessene Front mit 1,20 × 0,60 m nach Rücknahme, Wiederholung und Wiederöffnen. Wenn die Front nach einer Raumänderung außerhalb liegt, bleibt die Deckung offen. Die ursprünglichen Leistungsdaten bleiben erhalten.
- Prüfbild aufnehmen und in vier Fensterbreiten lesen.
- Unabhängige fachliche Gegenprobe durch eine Person, mit einem echten Datenblatt und den Normen.
- Kennzahlenleiste (LIVE-03) um „Räume mit zu kleiner Heizfläche“ ergänzen.
- `Plan::heizlast_json` ist noch nicht mit den Werkzeugen des KI-Agenten verbunden.
