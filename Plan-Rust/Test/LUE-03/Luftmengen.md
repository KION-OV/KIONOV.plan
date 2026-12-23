# LUE-03 · Luftmengen

Stand 23. Dezember 2026 · Paket LUE-03 · nur synthetische Daten

> **Prüfstand:** Übersetzt. 16 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Die Tabellen unten nennen Sollwerte aus der Handrechnung. Die Oberfläche wurde noch nicht am Bild geprüft.

## Umfang

Zu- und Abluft stehen je Raum als belegte Eingabe im neuen Projektteil **Luftmengen** (`book.lueftung`, Modul [`src/lueftung/`](../../src/lueftung.rs)). Überströmwege verbinden zwei Räume. Daraus entstehen Bilanzen je Raum und Geschoss sowie Befunde mit Ort.

| Teil | Inhalt |
| --- | --- |
| Sollwert | Luftmenge in m³/h, Quelle, Stand der Quelle, Eingaberevision und Raumfläche bei der Eingabe |
| Raum | Bezug über den Raumschlüssel des Raumbuchs. Zuluft und Abluft sind getrennt belegt. |
| Überströmweg | Gerichtet, über eine Tür (mit dauerhafter Kennung) oder als offene Verbindung mit Bezeichnung, auch zwischen zwei Geschossen |
| Überströmmenge | Folgt aus den Raumbilanzen oder ist selbst belegt |

Das Programm enthält keine Norm- oder Richtwerte und schlägt keine Luftmengen vor. Ein fehlender Wert bleibt offen. Auch eine Null muss belegt sein.

## Rechnung

Das Modul nutzt den gemeinsamen Rechenstand ([RECH-01](../RECH-01/Rechenstand.md)). Jeder Lauf speichert Eingaben mit Herkunft, Einheit, Prüfsumme, Zwischenwerte und Programmversion.

| Schritt | Methode (Version 1) | Ergebnis |
| --- | --- | --- |
| `feld_…` | Luftbilanz im Überströmfeld | Summe und Unwucht aller Räume, die über Wege mit offener Menge verbunden sind |
| `wege_…` | Überströmung aus Raumbilanzen | Offene Mengen. Ein Raum mit nur einem offenen Weg gibt darüber genau seinen Überschuss ab. So wird der Verbund Raum für Raum aufgelöst. |
| `ring_…` | Ringströmung im Raumverbund | Umlauf in Verbünden mit geschlossenem Weg |
| `raum_…` | Raumluftbilanz | Zu + Über ein − Ab − Über aus = Saldo |
| `geschoss_…` | Luftbilanz am Geschoss | Dieselbe Bilanz über alle Räume. Wege innerhalb des Geschosses heben sich auf. |

**Einheiten.** Eingaben, Zwischenwerte und Ergebnisse stehen durchgehend in m³/h, ohne Umrechnung. Benutzt werden „m³/h“, „m²“ (Raumfläche) und „1“ (Raum und Weg im Modell vorhanden). „m³/h“ ist in der Einheitenliste des Rechenstands (`EINHEITEN`) neu und kommt beim Zusammenführen dazu. Ohne diesen Eintrag weist der Rechenstand die Luftmengen ab. Weitere neue Einheiten braucht LUE-03 nicht.

**Unwucht.** Sie wird dort gemeldet, wo sie entsteht:

- Raum ohne Überströmweg: am Raum.
- Verbund mit offenen Mengen: an allen verbundenen Räumen. Die Wegmengen bleiben offen, damit sie die Unwucht nicht verdecken.
- Belegte Menge, die nicht passt: an beiden Räumen, auch wenn sich der Fehler am Geschoss aufhebt.

**Ringströmung.** Ohne belegte Menge gibt es in einem Ring beliebig viele Lösungen. Die Mengen bleiben offen und das Programm nennt die beteiligten Wege. Läuft Luft bei belegter Menge im Kreis, erscheint ein Hinweis mit der Umlaufmenge.

Die Grenze von 0,005 m³/h trennt nur Zahlenrauschen von einer Unwucht. Sie ist keine fachliche Toleranz.

## Bedienung

Rechtsklick in einen Raum, „Luftmengen …“, oder „Luftmengen“ in der Befehlssuche. Das Fenster zeigt Raumtabelle, Geschosse, Befunde, Eingabefelder und den Rechenstand des gewählten Raums. „Tabelle kopieren“ liefert Räume, Geschosse, Wege, Quellen und Befunde mit Tabulatoren.

Solange das Fenster offen ist, zeigt der Grundriss Raumwerte, Pfeile durch die Türen in Strömungsrichtung und rot umrandete Räume mit Unwucht. Offene Mengen sind gestrichelt.

Jede Änderung ist ein `Auftrag` ([auftrag.rs](../../src/lueftung/auftrag.rs)) und landet zuerst in einer Vorschau. „Übernehmen“ schreibt alle vorgemerkten Aufträge als einen Schritt mit einer neuen Eingaberevision. Strg+Z nimmt ihn zurück. Der KI-Agent kann dieselben Aufträge als JSON über `Plan::luft_json` vormerken. Übernommen wird im Fenster von Hand.

| Auftrag | Wirkung |
| --- | --- |
| `raum`, `raum_leeren` | Zu- und Abluft mit Quelle setzen oder entfernen |
| `raum_zuordnen` | Eingaben eines nicht mehr vorhandenen Raums auf einen anderen Raum übertragen |
| `weg_ueber_tuer`, `weg_offen` | Überströmweg anlegen |
| `weg_menge`, `weg_umkehren`, `weg_entfernen` | Weg ändern oder entfernen |

Eine Änderung am Grundriss löscht keine Eingaben. Fehlt ein Raum oder eine Tür oder verbindet die Tür andere Räume, bleibt die Bilanz offen und nennt den Grund. Ändert sich die Raumfläche, erscheint ein Hinweis am Sollwert.

## Referenzfall

Haus am Hof, ein Geschoss. Alle Mengen in m³/h und frei gewählt.

| Raum | Zuluft | Abluft | Über ein | Über aus | Saldo |
| --- | ---: | ---: | ---: | ---: | ---: |
| Arbeitszimmer | 30 | 0 | 0 | 30 | 0 |
| Gästezimmer | 40 | 0 | 0 | 40 | 0 |
| Kinderzimmer | 40 | 0 | 0 | 40 | 0 |
| Wohnen und Essen mit Flur | 20 | 0 | 110 | 130 | 0 |
| Bad | 0 | 130 | 130 | 0 | 0 |
| **Geschoss** | **130** | **130** | **0** | **0** | **0** |

Handrechnung: 30 + 40 + 40 = 110 strömen in den Wohnraum mit Flur. Mit dessen Zuluft von 20 sind es 130 über die Badtür.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan lueftung::
```

| Test | Prüft | Ergebnis |
| --- | --- | --- |
| `referenzgeschoss_mit_vorschau_uebernahme_und_ruecknahme` | **Abnahme.** Referenzfall oben, Vorschau ohne Planänderung, eine Eingaberevision je Schritt, Herkunft und Zwischenwerte im Lauf, Rücknahme, Wiederholung, Speichern und Laden | offen |
| `gegenrechnung_mit_gleichungssystem` | **Unabhängige Gegenrechnung.** 20 wiederholbar erzeugte Fälle mit 4 bis 19 Räumen auf zwei Geschossen und einem belegten Zusatzweg. Die Wegmengen löst ein Gaußverfahren im Test, Raum- und Geschosswerte entstehen direkt aus den Eingaben. Zulässige Abweichung 0,000001 m³/h. | offen |
| `raum_ohne_ueberstroemweg_traegt_die_unwucht` | **Grenzfall.** 25 m³/h Zuluft ohne Überströmweg erscheinen am Raum und am Geschoss, nicht an den ausgeglichenen Nachbarn. | offen |
| `ringstroemung_bleibt_ohne_belegte_menge_offen` | **Grenzfall.** Vier Räume im Kreis: offen, mit 20 m³/h eindeutig ohne Umlauf, mit 70 m³/h Umlauf 20 m³/h | offen |
| `unwucht_im_verbund_wird_verortet` | 10 m³/h Überschuss in einem von zwei Verbünden | offen |
| `belegte_menge_die_nicht_passt_zeigt_beide_raeume` | +7,5 und −7,5 m³/h an den Räumen bei ausgeglichenem Geschoss | offen |
| `fehlende_werte_bleiben_offen` | Fehlende Abluft, Raum ohne Angaben, belegte Null, Eingaberevision je Wert | offen |
| `geschosswechsel_zaehlt_an_beiden_geschossen` | 60 m³/h über ein Treppenauge | offen |
| `aenderung_rechnet_nur_betroffene_schritte_neu` | Unbeteiligte Räume und Geschosse bleiben gültig. Jeder gespeicherte Lauf lässt sich bitgleich wiederholen. | offen |
| `geaendertes_modell_loescht_keine_eingaben` | Geänderte Raumfläche, fehlender Raum und Zuordnung | offen |
| `geloeschte_tuer_wird_am_weg_gemeldet` | Gelöschte Tür und ihre Rücknahme | offen |
| `eingaben_werden_geprueft` | Negative und ungültige Werte, fehlende Quelle, doppelte Tür, Haustür | offen |
| `agent_und_fenster_nutzen_denselben_entwurf` | JSON-Auftrag bleibt bis zur Übernahme Vorschau. Unbekannte Aufträge werden abgewiesen. | offen |
| `felder_uebernehmen_nur_geaenderte_mengen` | Zahleneingabe und Zuordnung der Quelle | offen |
| `alte_dateien_ohne_luftmengen_bleiben_lesbar` | Projektdatei ohne das neue Feld | offen |
| `zahlen_und_namen_sind_lesbar` | Anzeige mit Komma, Vorzeichen und Raumnamen | offen |

## Grenzen und offene Punkte

- Keine Bemessung von Kanälen, Türspalten oder Überströmelementen, kein Druckabgleich. Undichtheiten der Hülle und Fensterlüftung sind nicht enthalten.
- Kein Nachweis nach einer Norm und keine fachliche Freigabe. Eine unabhängige fachliche Gegenprobe durch eine Person steht aus. Die Gegenrechnung im Test ersetzt sie nicht.
- Ob der Platz für eine offene Verbindung im Modell vorhanden ist, prüft das Programm nicht.
- Die Auslässe und Netze aus LUE-01 und LUE-02 werden noch nicht mit den Sollwerten verglichen.
- Gespeichert werden die Eingaben. Den Rechenstand bildet das Fenster nach dem Öffnen neu, sein Archiv fasst höchstens 400 Läufe.
- Der Raumschlüssel eines nicht benannten Raums hängt an seinen Wänden. Nach einem Umbau kann deshalb eine Zuordnung von Hand nötig sein.
- Planblatt, PDF und IFC enthalten die Luftmengen noch nicht.
- Am Bild zu prüfen: Lesbarkeit der Raumwerte neben den Raumstempeln, Pfeile an gekrümmten Wänden und das Fenster bei kleiner Bildschirmhöhe.
