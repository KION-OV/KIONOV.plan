# HEI-01 · Raumweise Heizlast

Stand 23. Dezember 2026 · Paket HEI-01 · nur synthetische Daten

> **Prüfstand:** Geschrieben, noch nicht ausgeführt. Der Code ist weder übersetzt noch getestet, die Oberfläche wurde noch nicht am Bild geprüft. Die Zahlen unten sind Sollwerte aus der Handrechnung, keine Programmergebnisse.

## Umfang

Je Raum bilanziert das Modul [`src/heizlast/`](../../src/heizlast.rs) die Wärmeströme durch die Hülle und durch den Luftwechsel im stationären Zustand. Beide stehen getrennt, dazu die Summe. Die Eingaben liegen im neuen Projektteil **Heizlast** (`book.heizung`).

| Herkunft | Angaben |
| --- | --- |
| Zonenmodell der Analyse | Raum, lichte Fläche, lichte Höhe, Volumen, Hüllflächen je Bauteil und ihre Gegenseite |
| Bauteilbibliothek und Wandtyp | U-Wert der Außenbauteile. Für Innenwände die Schichten mit d/λ |
| Luftmengen (LUE-03), wahlweise | Zuluft, Abluft und belegte Überströmmengen |
| Eingabe mit Quelle | Raumtemperatur, Außentemperatur, Temperatur unter dem untersten Boden, Luftwechsel, Zulufttemperatur, Wärmekapazität der Luft, Übergangswiderstand innen, fehlende U-Werte, eigene Temperatur der Gegenseite |

Das Programm enthält keine Norm- oder Richtwerte und schlägt keine Werte vor. Das gilt auch für die Wärmekapazität der Luft. Jede Eingabe trägt Quelle, Stand und Eingaberevision. Die Eingabegrenzen fangen nur Tippfehler ab.

Ein Raum ohne vollständige Angaben bleibt **ungeklärt** und nennt jeden fehlenden Wert. Zwei Fälle brauchen weniger:

- Sind beide Seiten einer Fläche gleich warm, fließt nichts. Der U-Wert darf dann fehlen.
- Ein unbeheizter Raum erhält keine Heizlast. Seine Temperatur zählt nur für die Nachbarn.

## Rechnung

Das Modul nutzt den gemeinsamen Rechenstand ([RECH-01](../RECH-01/Rechenstand.md)). Jeder Lauf speichert Eingaben mit Herkunft und Einheit, Prüfsumme, Zwischenwerte und Programmversion.

| Schritt | Methode (Version 1) | Ergebnis |
| --- | --- | --- |
| `huelle_…` | Wärmestrom durch die Raumhülle | Φ = Σ A · U · (θ Raum − θ Gegenseite) |
| `luft_…` | Wärmestrom durch Luftwechsel | Φ = n · V · ρc · (θ Raum − θ außen) |
| `luft_…` | Wärmestrom durch belegte Luftmengen | Φ = Σ V̇ · ρc · (θ Raum − θ zuströmende Luft) |
| `raum_…` | Wärmebilanz des Raums | Hülle + Luft |

Wärme aus dem Raum hinaus ist positiv. Verlust und Gewinn werden getrennt geführt. Liefert eine wärmere Gegenseite Wärme, nennt ein Hinweis den Bedarf ohne diesen Gewinn.

Für Innenwände aus dem Wandtyp gilt U = 1 / (Σ d/λ + 2 · Übergangswiderstand). Der Übergangswiderstand ist eine Eingabe. U-Werte aus der Bauteilbibliothek enthalten ihre Übergangswiderstände bereits. Ein hinterlegter Aufbau hat Vorrang vor einem eingegebenen U-Wert.

**Einheiten.** °C, K, m², m³, W/(m²K), m²K/W, W/K, W, 1/h, m³/h. Neu in der Einheitenliste des Rechenstands ist „Wh/(m³·K)“ für die Wärmekapazität der Luft. Damit ergibt m³/h · Wh/(m³·K) · K direkt W.

**Offene Geometrie.** Meldet das Zonenmodell eine offene Stelle, bleiben alle Räume dieser Ebene und der Ebenen direkt darüber und darunter ungeklärt. Eine Lücke kann einen Raum verstecken, dessen Nachbarn sonst scheinbar eine Außenfläche hätten. Lufträume, Rücksprünge und Teilgeschosse im Raum bleiben ebenfalls ungeklärt.

## Bedienung

„Heizlast“ in der Befehlssuche oder Rechtsklick in einen Raum, „Heizlast …“. Das Fenster zeigt die Räume der Ebene mit Hülle, Luft und Summe. Zum gewählten Raum erscheinen die Wärmeströme nach Bauteil und zuströmender Luft, offene Punkte, Eingabefelder und Rechenstand. Ein U-Wert lässt sich für alle offenen Bauteile gleicher Art setzen, Temperatur und Luftwechsel für alle Räume ohne eigene Angabe. „Tabelle kopieren“ liefert alles mit Tabulatoren und Quellen.

Solange das Fenster offen ist, hebt der Grundriss den gewählten Raum mit Fläche und Umriss hervor und zeigt Hülle, Luft und Summe getrennt. Ungeklärte Räume mit Angaben sind umrandet.

Jede Änderung ist ein `Auftrag` ([auftrag.rs](../../src/heizlast/auftrag.rs)) und landet zuerst in einer Vorschau. „Übernehmen“ schreibt alle vorgemerkten Aufträge als einen Schritt mit einer neuen Eingaberevision. Strg+Z nimmt ihn zurück. Für den KI-Agenten gibt es den Eingang `Plan::heizlast_json` mit denselben Aufträgen. Übernommen wird im Fenster von Hand.

| Auftrag | Wirkung |
| --- | --- |
| `projektwert`, `projektwert_entfernen` | Außentemperatur, Temperatur unter dem Boden, Wärmekapazität der Luft, Übergangswiderstand |
| `raumtemperatur`, `beheizung` | Temperatur je Raum, beheizt oder unbeheizt |
| `luftwechsel`, `luftmengen` | Luftwechsel mit Außenluft oder Mengen aus LUE-03 |
| `u_wert`, `gegenseite`, `bauteil_leeren` | Angaben zu Bauteilen |
| `raum_leeren`, `raum_zuordnen` | Angaben entfernen oder auf einen anderen Raum übertragen |

Eine Änderung am Grundriss löscht keine Eingaben. Fehlt ein Raum oder Bauteil, steht seine Eingabe zur Zuordnung oder Entfernung im Fenster.

## Referenzfall

Zwei Räume in 6 × 4 m Achsmaß, 3 m hoch, Wände 0,2 m, Innenwand in der Mitte. Der linke Raum hat ein Fenster von 1 m². Alle Werte sind frei gewählt.

| Angabe | Wert |
| --- | ---: |
| Raum links, Raum rechts | 20 °C, 16 °C |
| Außen, unter dem Boden | −12 °C, 8 °C |
| Luftwechsel beider Räume | 0,5 1/h |
| Wärmekapazität der Luft | 0,35 Wh/(m³·K) |
| Lichte Fläche je Raum | 2,8 · 3,8 = 10,64 m² |
| Volumen je Raum | 31,92 m³ |

Handrechnung für den linken Raum:

| Wärmestrom | m² | U W/(m²K) | ΔT K | W |
| --- | ---: | ---: | ---: | ---: |
| Außenwände (9 + 8 + 12) | 29,00 | 0,25 | 32 | 232,000 |
| Fenster | 1,00 | 1,10 | 32 | 35,200 |
| Dach | 10,64 | 0,20 | 32 | 68,096 |
| Boden | 10,64 | 0,30 | 12 | 38,304 |
| Innenwand | 12,00 | 1,50 | 4 | 72,000 |
| **Hülle** | | | | **445,600** |
| **Luft** 0,5 · 31,92 · 0,35 · 32 | | | | **178,752** |
| **Summe** | | | | **624,352** |

Der rechte Raum erhält durch die Innenwand dieselben 72 W. Hülle 223,120 W, Luft 156,408 W, Summe 379,528 W. Ohne den Gewinn sind es 451,528 W.

**Grenzfall.** Ist der rechte Raum ebenfalls 20 °C warm, fließen durch die Innenwand 0 W, auch ohne U-Wert. Die Hülle links sinkt auf 373,600 W. Bei 19 °C ohne U-Wert bleiben beide Räume ungeklärt.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan heizlast::
```

Alle Tests sind geschrieben, noch keiner wurde ausgeführt.

| Test | Prüft | Ergebnis |
| --- | --- | --- |
| `referenzraum_trennt_huelle_und_luftwechsel` | **Abnahme.** Referenzfall je Bauteil, Hülle und Luft getrennt, Gegenrichtung im Nachbarraum, Herkunft im Lauf | offen |
| `gleich_warmer_nachbar_braucht_keinen_u_wert` | **Grenzfall** oben | offen |
| `gegenrechnung_mit_leitwertmatrix` | **Unabhängige Gegenrechnung.** 20 wiederholbar erzeugte Fälle mit wechselnder Lage der Innenwand. Flächen aus Achsmaßen und eine Leitwertmatrix im Test, dazu die Gebäudesumme ohne inneren Austausch. Zulässige Abweichung 0,000001 W. | offen |
| `ohne_belegte_angabe_bleibt_der_raum_ungeklaert` | Jede der zwölf Angaben fehlt einmal. Ergebnis und offener Punkt schließen sich aus. | offen |
| `luftmengen_aus_der_lueftung` | Zuluft und Überströmung aus LUE-03 von Hand (28 W und −56 W), Fehlluft, unbelegte Menge | offen |
| `hinterlegter_aufbau_gilt_vor_der_eingabe` | U-Werte aus Bibliothek und Innenwandtyp, von Hand aus d/λ | offen |
| `unbeheizter_raum_ist_nur_gegenseite` | 180 W zu einem 10 °C warmen Raum | offen |
| `eigene_gegenseite_gilt_nur_ohne_nachbarraum` | Eigene Temperatur an einer Außenwand | offen |
| `decken_verbinden_geschosse` | Gleiche Deckenfläche in beiden Räumen, Boden nur unten, Dach nur oben | offen |
| `offene_wandachse_macht_den_raum_ungeklaert` | Lücke im Grundriss | offen |
| `geaendertes_modell_loescht_keine_eingaben` | Entfernte Innenwand, Zuordnung der Eingaben | offen |
| `aenderung_rechnet_nur_betroffene_schritte_neu` | Ein neuer Fenster-U-Wert berührt nur zwei Schritte. Jeder Lauf lässt sich bitgleich wiederholen. | offen |
| `eingaben_werden_geprueft` | Ungültige Werte, fehlende Quelle, unbekannter Raum | offen |
| `vorschau_uebernahme_ruecknahme_und_speichern` | Beispielhaus mit zwei Geschossen, alte Dateien ohne das Feld, Rücknahme, Speichern und Laden | offen |
| `agent_und_fenster_nutzen_denselben_entwurf` | JSON-Auftrag bleibt bis zur Übernahme Vorschau | offen |
| `felder_behalten_angefangene_eingaben` | Zahleneingabe, Eingabe für mehrere Räume und Bauteile | offen |
| `fenster_passt_in_alle_breiten` | Fenster bei 1440, 1280, 1024 und 720 Pixeln Breite ganz im Bild | offen |
| `zahlen_sind_lesbar` | Komma, Vorzeichen und Rundung | offen |

## Grenzen

- Entwurf im stationären Zustand. Kein Nachweis nach einer Norm, keine Auslegung von Heizflächen, keine fachliche Freigabe.
- Wärmebrücken, Aufheizen, innere und solare Gewinne sowie Speicherung sind nicht enthalten.
- Wandflächen folgen den Achsmaßen und der lichten Höhe, Decken und Böden der lichten Raumfläche. Die Flächen der Wand- und Deckenanschlüsse fehlen in der Bilanz.
- Dachneigung und Dachaufbau über der obersten Decke sind nicht abgebildet.
- Unter dem untersten Geschoss setzt das Modul die eingegebene Bodentemperatur an. Erdberührte Wände brauchen eine eigene Temperatur der Gegenseite. Eine Rechnung des Wärmestroms im Erdreich gibt es nicht.
- LUE-03 ermittelt Überströmmengen auch selbst. Diese Werte sind außerhalb seines Moduls nicht zugänglich. Hier zählen nur belegte Mengen. Eine unbelegte Menge zwischen verschieden warmen Räumen lässt beide Räume ungeklärt.
- Ob ein Überströmweg noch zur Tür im Plan passt, prüft das Fenster „Luftmengen“, nicht dieses Modul.
- Gespeichert werden die Eingaben. Den Rechenstand bildet das Fenster nach dem Öffnen neu.

## Offene Punkte

- Übersetzen, Tests ausführen und die Tabelle oben mit den Ergebnissen füllen.
- Am Bild prüfen: Fenster bei allen vier Breiten und kleiner Höhe, Hervorhebung im Plan, Lesbarkeit neben Raumstempel und Luftmengen.
- Unabhängige fachliche Gegenprobe durch eine Person. Die Gegenrechnung im Test ersetzt sie nicht.
- `Plan::heizlast_json` ist noch nicht mit den Werkzeugen des KI-Agenten verbunden.
- Zugriff auf die in LUE-03 ermittelten Überströmmengen.
- Planblatt, PDF und IFC enthalten die Heizlast noch nicht.
