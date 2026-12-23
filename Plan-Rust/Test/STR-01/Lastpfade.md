# STR-01 · Tragachsen und Lastpfade

Stand 23. Dezember 2026 · Paket STR-01 · nur synthetische Daten

**Prüfstand:** Geschrieben, noch nicht ausgeführt. Weder das Programm noch die Tests sind mit diesem Stand übersetzt worden. Alle Zahlen unten sind Sollwerte aus der Handrechnung, keine Ergebnisse.

**Keine Bemessung und kein Standsicherheitsnachweis.** Das Modul vergleicht nur Lage und Höhe der Auflager. Es kennt keine Lasten, Schnittgrößen oder Tragfähigkeiten. Der Satz steht auch oben im Fenster und als Warnung in jedem Rechenlauf.

## Umfang

Das Modul leitet aus dem vorhandenen Modell ab, welches Bauteil worauf aufliegt, verfolgt jeden Pfad bis zur Gründung und nennt fehlende oder versetzte Auflager mit Geschoss, Punkt und Höhe. Gespeichert werden nur die Angaben zu tragenden Wänden, die Suchweite und die Anzeige im Projektteil `book.lastpfade`.

| Teil | Inhalt |
| --- | --- |
| [bauteile.rs](../../src/lastpfad/bauteile.rs) | Tragteile aus Traufen und Pultfirsten, Decken, Balkenlagen, Trägern, Stützen, Wänden, Bodenplatten und Fundamenten |
| [kontakt.rs](../../src/lastpfad/kontakt.rs), [geometrie.rs](../../src/lastpfad/geometrie.rs) | Auflagersuche nach Lage und Höhe |
| [auflager.rs](../../src/lastpfad/auflager.rs) | Zustand je Bauteil, Befunde mit Ort, Weg bis zur Gründung |
| [achsen.rs](../../src/lastpfad/achsen.rs) | Tragachsen mit Namen, Geschossen und Abständen |
| [rechenstand.rs](../../src/lastpfad/rechenstand.rs) | Rechenmodell und Verfahren auf dem Rechenstand aus RECH-01 |
| [auftrag.rs](../../src/lastpfad/auftrag.rs) | Fachoperationen für Fenster und Agent, Vorschau, Rücknahme |
| [ansicht.rs](../../src/lastpfad/ansicht.rs), [dialog.rs](../../src/lastpfad/dialog.rs) | Grundriss und Fenster „Lastpfade“ |

## Ob eine Wand trägt

Das ist immer eine Eingabe mit Quelle und Stand. Ohne Angabe ist die Wand **ungeklärt**: Sie zählt nicht als Auflager, und Bauteile darüber erscheinen als offen. Auch die Planungsabsicht „tragend geplant“ am Wandfuß ersetzt die Angabe nicht. Die Angabe hängt an der dauerhaften Kennung der Wand. Eine kopierte oder neu gezeichnete Wand mit derselben Nummer beginnt ungeklärt. Angaben zu gelöschten Wänden bleiben sichtbar, bis sie bereinigt werden.

## Regeln der Auflagersuche

- Ein Auflager zählt, wenn die Achse der Wand, des Trägers oder Balkens oder der Fußpunkt der Stütze in der Grundfläche des unteren Bauteils liegt. Berührt sich nur der Rand, ist das Auflager versetzt.
- Wände und Traufen brauchen Auflager auf ganzer Länge. Träger und Balken brauchen zwei getrennte Auflager oder eines über mindestens die halbe Länge, mit der Mitte dazwischen. Bei Decken liegt der Schwerpunkt in der Fläche, die die Auflager aufspannen.
- Eine Decke gibt die Höhe weiter, trägt aber keine Wand oder Stütze ohne Bauteil darunter. Nur eine zugeordnete Bodenplatte trägt selbst.
- Der Pfad ist angeschlossen, wenn die Auflager, die selbst bis zur Gründung reichen, allein genügen.

| Festlegung des Programms | Wert | Wirkung |
| --- | ---: | --- |
| Höhentoleranz | 5 mm | Rundung im Modell |
| Kürzeste gemeldete Lücke | 10 mm | kürzere Stücke zählen nicht |
| Zone hinter der Traufe | 0,50 m | Bereich, in dem eine Wand die Dachkante trägt |
| Suchweite, im Projekt änderbar | 1,00 m | entscheidet nur, ob ein Befund „versetzt“ heißt |

Das sind keine Werte aus Normen. Lücke und Suchweite stehen als Annahme im Rechenstand.

## Befunde

„Auflager fehlt“, „Auf Decke ohne Unterzug“, „Auflager versetzt“, „Auflager endet zu tief“, „Auflager nur auf einer Seite“, „Gründung fehlt“, „Pfad ohne Ende“ und als offener Punkt „Wand ungeklärt“. Gleiche Befunde an mehreren Balken einer Decke werden ein Eintrag. Kragarme, Stützen oder Träger über Türen und Fenstern und nicht verfolgte Körper stehen als Hinweis darunter.

## Rechenstand

| Schritt | Eingaben | Ergebnisse |
| --- | --- | --- |
| `linien_<Geschoss>` | Länge, Stationen der Auflager, Tragfunktion mit Quelle | Länge gesamt, aufgelagert, ungeklärt, offen |
| `staebe_<Geschoss>` | Länge, Stationen der Auflager | Anzahl. Zwischenwerte: Auflager und Kragarme |
| `punkte_<Geschoss>` | Höhe, Ausmitte je Auflager, nächstes Auflager | Anzahl. Zwischenwerte: Ausmitte und Versatz |
| `flaechen_<Geschoss>` | Fläche, Lage des Schwerpunkts | Anzahl und Fläche |
| `achsen` | Abstand und Winkel je Achse | Anzahl. Zwischenwerte: Achsabstände |
| `gesamt` | Ergebnisse der anderen Schritte | Bauteile, angeschlossen, unterbrochen, ungeklärt, Wände ohne Angabe |

Die ersten vier Schritte zählen außerdem Bauteile, unterbrochene und ungeklärte. Jede Eingabe trägt Einheit, Bauteilschlüssel und eine Prüfsumme der Geometrie oder die Quelle der Angabe. Die Eingaberevision ist eine Prüfsumme über alle Eingaben. Eine Freigabe ist nicht angeschlossen.

## Bedienung

Einstieg über die Befehlssuche mit „Lastpfade“. Das Fenster hat vier Bereiche:

- **Befunde**: Übersicht und Liste. „U1 zeigen“ wechselt das Geschoss, wählt das Bauteil und rückt die Stelle in die Mitte.
- **Tragende Wände**: Wände des Geschosses mit Mehrfachauswahl, Quelle und Stand.
- **Lastpfad**: Weg des gewählten Bauteils bis zur Gründung und alle Tragteile des Geschosses.
- **Tragachsen**: Achsen, Abstände und Suchweite.

Angaben und Suchweite zeigen zuerst Vorher und Nachher und ändern das Projekt erst mit „Übernehmen“. Jeder Auftrag ist ein Schritt und mit Strg+Z rücknehmbar. Der Agent übergibt dieselben Aufträge als JSON mit `"auftrag"` (`Plan::lastpfad_json`).

Im Grundriss sind angeschlossene Bauteile durchgezogen, offene und unterbrochene gestrichelt, dazu Achsköpfe, Marken mit der Nummer des Befunds und der Weg des gewählten Bauteils.

## Prüffälle

```sh
cargo test --locked --offline --release -p kionov-plan lastpfad::
```

Prüfhaus 10 × 6 m auf den Achsen, zwei gleiche Geschosse, lichte Höhe 3,00 m, Wände 0,20 m, Decke 0,33 m mit Fußboden, Innenwand bei x 4, Satteldach mit 30° und Traufen über y 0 und y 6. Die unterste Platte ist als Bodenplatte zugeordnet.

| Größe | Handrechnung | Sollwert |
| --- | --- | ---: |
| Bauteile über der Gründung | 10 Wände + 2 Traufen + Dachplatte + Decke | 14 |
| Höhe des Stützenfußes oben | 3,00 + 0,33 | 3,33 m |
| Versatz der Stütze | 0,40 − 0,30 / 2 | 0,25 m |
| Offene Länge der versetzten Innenwand | 6,00 − 2 × 0,10 | 5,80 m |
| Achsabstände | 4 − 0, 10 − 4, 6 − 0 | 4, 6 und 6 m |

| Test | Inhalt |
| --- | --- |
| `dach_bis_gruendung_ohne_unterbrechung` | Referenz von der Traufe bis zur Bodenplatte ohne Befund |
| `stuetze_auf_decke_ohne_unterzug` | Grenzfall mit Ort und Höhe. Ein Unterzug schließt den Pfad |
| `versetzte_stuetze_mit_mass` | Versatz 0,25 m, Suchweite ändert nur den Namen, Ausmitte 0,10 m |
| `tragfunktion_wird_nie_angenommen` | Ungeklärte Wand, Planungsabsicht ohne Quelle, belegte Angabe „nicht tragend“ |
| `projekt_ohne_angaben_bleibt_offen` | Kein Wandpfad ohne Angabe |
| `traeger_mit_freiem_ende` | Freies Ende bei y 3, danach Stütze darunter |
| `hoehenluecke_unter_der_decke` | Träger 0,20 m unter der Decke |
| `fehlende_gruendung_ist_ein_befund` | Ein Befund an der untersten Platte |
| `holzbalkendecke_wird_je_balken_verfolgt` | Balken einzeln verfolgt, Befunde gebündelt |
| `tragachsen_mit_abstaenden` | Achsen 1, 2, 3, A, B und eine Stützenreihe |
| `versetzte_waende_gegen_raster` | **Unabhängige Gegenprobe**: fünf Lagen der unteren Innenwand gegen ein 2-mm-Raster, das nur die Rohmaße kennt |
| `alle_wandkombinationen_gegen_raster` | **Unabhängige Gegenprobe**: alle 32 Kombinationen tragender Wände im Erdgeschoss |
| `auftraege_json_ruecknahme_und_ungueltige_eingaben` | Hand und Agent gleich, Rücknahme, zwölf abgelehnte Aufträge |
| `vorschau_aendert_nichts` | Vorher und Nachher ohne Projektänderung |
| `neue_wand_mit_alter_nummer_ist_ungeklaert` | Gelöschte und neu gezeichnete Wand, Bereinigen |
| `rechenstand_ist_wiederholbar_und_rechnet_gezielt` | Quelle im Lauf, Wiederholung bitgleich, nur betroffene Schritte neu |
| `speichern_laden_und_alter_bestand` | Speichern, Laden, Projekte ohne das neue Feld |
| `auswertung_folgt_dem_modell` | Zwischenspeicher und Neuberechnung |
| `sprung_zum_bauteil` | Geschoss, Auswahl und Bildmitte |
| `fenster_passt_in_alle_breiten` | Vorbehalt, Bereiche und Vorschau bei 1440, 1280, 1024 und 720 px |
| `angabe_mit_vorschau_uebernehmen` | Bedienung vom Wählen bis zur Rücknahme |

## Grenzen

- Das Dach beginnt an Traufe und Pultfirst. First, Pfetten, Sparrenlage und Gauben sind im Modell keine Tragteile. Freie Dachkörper und freie Untergeschosskörper werden nur als Hinweis genannt.
- Eine tragende Wand gilt als durchgehende Scheibe. Stürze sind nicht geprüft. Nur Stützen und Träger über einer Öffnung ergeben einen Hinweis.
- Eingespannte Kragplatten und Kragträger können als einseitig aufgelagert erscheinen. Die Einspannung ist im Modell nicht beschrieben.
- Treppen und ihre Auflager sind nicht enthalten.
- Gebogene und geneigte Wände folgen ihrer geraden Achse am Wandfuß, mit Hinweis.
- Bei Geschossplatten zählt der Fußbodenaufbau zur Höhe zwischen Wandfuß und Auflager.
- Achsen sind aus Bauteilen abgeleitet. Ihre Namen können sich ändern, wenn Bauteile dazukommen.

## Offene Punkte

- Übersetzen, Tests ausführen und das Fenster am laufenden Programm in den vier Breiten prüfen.
- Bilder für Fenster und Grundriss nach dem ersten Lauf ergänzen.
- Pultdach, Anbau mit Anschlusskante, Streifenfundament und mehrschichtige Decken sind abgeleitet, aber noch ohne eigenen Test.
- Ausgabe in Plan-PDF, Listen, IFC und Schnitt ist nicht Teil dieses Pakets.
