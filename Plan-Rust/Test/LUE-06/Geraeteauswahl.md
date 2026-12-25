# LUE-06 · Geräteauswahl

Stand 24. Dezember 2026 · Paket LUE-06 · nur synthetische Daten

> **Prüfstand:** Übersetzt. 9 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

| Neu | Inhalt |
| --- | --- |
| Anforderung | Luftmenge und Druck, die das Gerät je Strang liefern muss, dazu die Nutzleistung |
| Weitere Verluste | Druckverluste außerhalb des Leitungsnetzes, etwa Außenluftseite oder Filter, mit Luftmenge und Quelle |
| Gerätekennlinie | Punkte aus Luftmenge, Druck und Leistungsaufnahme mit Gerät, Bezugsdichte und Quelle |
| Betriebspunkt | Schnitt der Gerätekennlinie mit der Anlagenkennlinie |
| Grenzpunkt | Druck des Geräts bei der geforderten Luftmenge und Reserve dazu |
| Spezifische Ventilatorleistung | Leistungsaufnahme je Luftstrom am Betriebspunkt in W/(m³/s), dazu der Wirkungsgrad |

Das Programm enthält keine Herstellerdaten und schlägt kein Gerät vor. Die Angaben stehen in `book.lueftung.kanaele.anlagen`. Das Feld fehlt in der Datei, solange es leer ist.

## Verfahren

| Schritt | Methode (Version 1) | Rechnung |
| --- | --- | --- |
| `anforderung` | Anforderung an das Gerät | Ungünstigster Weg aus [LUE-05](../LUE-05/Druckverluste.md) plus weitere Verluste, P = Q · Δp |
| `betriebspunkt` | Betriebspunkt aus zwei Kennlinien | Δp₀ · (Q / Q₀)² = Kennlinie des Geräts |
| `ventilator` | Spezifische Ventilatorleistung | SFP = P / Q, η = Q · Δp / P |

Annahmen dahinter:

- Die Anlagenkennlinie steigt mit dem Quadrat der Luftmenge. Das ist die übliche Näherung für turbulente Strömung. Sie gilt durch den geforderten Punkt exakt und wird mit dem Abstand dazu ungenauer.
- Zwischen zwei belegten Kennlinienpunkten gilt eine Gerade. Der Schnitt wird je Abschnitt als quadratische Gleichung gelöst.
- Über den ersten und letzten belegten Punkt hinaus wird nichts verlängert.

**Der Betriebspunkt bleibt offen**, wenn

- der ungünstigste Weg offen ist,
- die weiteren Verluste fehlen. Auch 0 Pa brauchen eine Quelle,
- ein weiterer Verlust für eine andere Luftmenge belegt ist,
- die Kennlinie keine Quelle hat oder für eine andere Luftdichte gilt,
- sich die Kennlinien nicht oder mehrfach schneiden.

Liefert das Gerät am Betriebspunkt weniger als gefordert, steht das als offener Befund da. Liefert es mehr, erscheint der Hinweis, die Drehzahl anzupassen oder zu drosseln. Fehlt am Betriebspunkt die Leistungsaufnahme, bleibt nur die spezifische Ventilatorleistung offen.

## Bedienung

Neue Ansicht „Gerät“ im Fenster „Kanäle und Formteile“: Zahlen, Diagramm beider Kennlinien mit Ablesen am Mauszeiger, Befunde und Eingabe. Die Kennlinie wird zeilenweise eingegeben: `Luftmenge; Druck; Leistung`. Im Grundriss ist der ungünstigste Weg hervorgehoben. Alles geht über Vorschau und Übernahme in einem zurücknehmbaren Schritt.

Neue Aufträge für Fenster und KI-Agent: `zusatzverlust`, `zusatzverlust_entfernen`, `kennlinie`, `kennlinie_entfernen`, `strang_leeren`. Der letzte entfernt auch Angaben zu einem Strang, den es im Leitungsnetz nicht mehr gibt. Diese Stränge nennt die Ansicht „Druckverlust“.

## Referenzfall

Strang aus LUE-04 mit 28,44 Pa bei 180 m³/h, dazu 16,56 Pa außerhalb des Leitungsnetzes. Kennlinie frei erfunden: 0/130, 120/110, 360/50, 420/20 (m³/h und Pa), Leistung 14, 22 und 23 W ab dem zweiten Punkt.

| Größe | Rechnung | Ergebnis |
| --- | --- | ---: |
| Anforderung | 28,44 + 16,56 | 45 Pa bei 180 m³/h |
| Nutzleistung | 180 / 3600 · 45 | 2,25 W |
| Anlage bei 240 m³/h | 45 · (240 / 180)² | 80 Pa |
| Gerät bei 240 m³/h | 110 − 0,25 · 120 | 80 Pa |
| **Betriebspunkt** | beide gleich | **240 m³/h, 80 Pa** |
| Reserve bei 180 m³/h | 110 − 0,25 · 60 − 45 | 50 Pa |
| Leistungsaufnahme | 14 + 8 · 0,5 | 18 W |
| Spezifische Ventilatorleistung | 18 / (240 / 3600) | 270 W/(m³/s) |
| Wirkungsgrad | 80 / 15 / 18 | 29,63 % |

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan lueftung::kanaele::tests::geraetewahl
```

| Test | Prüft |
| --- | --- |
| `betriebspunkt_mit_handrechnung` | **Abnahme.** Referenzfall, Zwischenwerte, Herkunft, Wiederholung der Läufe |
| `grenzpunkt_und_zu_schwaches_geraet` | **Abnahme.** Gerät trifft die Anforderung genau, Gerät reicht nicht |
| `unklare_kennlinien_liefern_keinen_betriebspunkt` | **Grenzfall.** Kein Schnitt, Kennlinie zu kurz, mehrere Schnitte |
| `fehlende_angaben_bleiben_offen` | Verluste, Quelle, Luftmenge, Luftdichte, offener Weg |
| `schnittpunkt_stimmt_mit_intervallhalbierung` | **Gegenrechnung.** 60 zufällige Kennlinien mit einem anderen Lösungsweg |
| `modellaenderung_macht_das_geraet_veraltet` | Längere Strecke, alle Schritte zum Gerät veralten |
| `geraet_ueber_agent_felder_und_alte_projekte` | JSON, Eingabefelder, Prüfung der Werte, Datei ohne neues Feld, gelöschter Strang |
| `achsen_haben_runde_teilung` | Teilung der Diagrammachsen |
| `geraet_im_fenster_eintragen` | Echte Klicks und Tastatureingabe, Vorschau, Übernahme, Rücknahme |

## Grenzen und offene Punkte

- Vorbemessung ohne Produktfreigabe. Die Gegenprobe durch eine Fachperson steht aus.
- Eine Kennlinie je Strang, also eine Einstellung des Geräts. Drehzahlregelung und Kennfelder fehlen.
- Zu- und Abluft werden getrennt betrachtet. Bei einem Gerät mit zwei Ventilatoren ist die Leistungsaufnahme je Ventilator einzugeben.
- Schall, Wärmerückgewinnung und Grenzwerte zur Ventilatorleistung sind nicht enthalten.
- Eine Umrechnung der Kennlinie auf eine andere Luftdichte findet nicht statt.
- Am Bild zu prüfen: Beschriftung im Diagramm bei nahen Punkten. Im geprüften Bild fehlten die Werte für ein Diagramm.

## Gemeinsame Dateien

`src/rechnung/mod.rs`: eine Zeile, Einheit `W/(m³/s)`.
