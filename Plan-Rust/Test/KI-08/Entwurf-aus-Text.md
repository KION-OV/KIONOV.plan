# KI-08 · Entwurf aus Text

**Stand 30. Dezember 2026: Umgesetzt und mit den eigenen Tests geprüft. Der volle Testlauf, der Versuch mit einem echten KI-Agenten und die Abnahme durch Menschen stehen aus.**

## Was dazukommt

- **Beschreiben**: Im Bereich „Entwurf aus Text“ steht eine freie Beschreibung. PLAN liest sie auf dem Gerät, ohne Verbindung.
- **Verstanden und angenommen**: Vor dem Entwurf zeigt PLAN elf Angaben mit ihrer Herkunft. Aus dem Text gelesene Angaben nennen den Wortlaut. Fehlendes ist als Annahme gekennzeichnet. Jede Angabe lässt sich ändern und zurücksetzen. Was PLAN erkennt, aber nicht umsetzt, steht unter „Noch nicht berücksichtigt“.
- **Zwei Gebäude**: Aus denselben Angaben entstehen ein kompaktes Haus mit Treppenraum und ein Südriegel mit Flur. Beide enthalten Geschosse, Außenwände, Wohnungen mit Räumen, Treppen, auf Wunsch Aufzug, Fenster, Türen, Balkone, Dach und Gründung. Am Hang kommt ein angenommenes Gelände dazu.
- **Vergleichen**: Beide Gebäude liegen als Varianten in der Umbauakte. Flächen, Abweichung vom Raumprogramm und Fensteranteile stehen neben dem Grundriss. Kosten, Statik, Energie und Raumluft vergleicht der vorhandene Bereich „Entscheidungen“ aus [LIVE-04](../LIVE-04/Entscheidungen.md).
- **Übernehmen**: Eine Variante lässt sich ganz oder in Teilen übernehmen. In ein leeres Projekt kommen Geschosse, Hülle und tragende Wände immer, der Rest ist wählbar. In einem vorhandenen Haus ersetzt PLAN einzelne Geschosse innen oder das Dach. Jede Übernahme ist ein Schritt im Verlauf.
- **KI-Agent**: Der Fachauftrag „Entwurf aus Text“ überträgt nur die Beschreibung in Angaben. Flächen und Maße rechnet das Programm. Was der Agent nennt und PLAN im Text nicht findet, bleibt als Annahme sichtbar. Senden und Übernehmen brauchen wie bisher eine Freigabe.

## Derselbe Text, zwei Gebäude

> Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau

| | Kompaktes Haus mit Treppenraum | Südriegel mit Flur |
| --- | ---: | ---: |
| Maße in den Achsen | 18,10 × 11,20 m | 39,40 × 9,40 m |
| Geschosse | 4, davon 1 Untergeschoss | 2, davon 1 im Hang |
| Dach | Satteldach | Flachdach |
| Wohnungen, davon barrierefrei geplant | 6, davon 2 | 6, davon 2 |
| Wohnfläche | 450,4 m² | 449,4 m² |
| Abweichung vom Raumprogramm | +0,4 m² | −0,6 m² |
| Nebenräume | 132,8 m² | 31,9 m² |
| Flure und Treppen | 139,4 m² | 171,7 m² |
| Wände und Bauteile | 135,8 m² | 127,1 m² |
| Bruttofläche | 858,4 m² | 780,1 m² |
| Aufenthaltsräume mit genug Fensterfläche | 18 von 18 | 18 von 18 |
| Kleinster Fensteranteil | 13,9 % | 12,7 % |
| Aufenthaltsräume mit Südfenster | 12 von 18 | 18 von 18 |
| Statik, höchste Auslastung der Decken | 84,9 % | 81,6 % |
| Statik, Auslastung der Sparren | **261,7 %** | keine Sparren |
| Energie, Wärmeverlust je Grad | 393,5 W/K | 370,6 W/K |
| Kosten | offen, kein Preisverzeichnis geladen | offen, kein Preisverzeichnis geladen |

Statik und Energie sind Überschläge mit angenommenen Werten und keine Nachweise. Grundrisse aller Geschosse: [kompaktes Haus](Kompaktes-Haus.svg), [Südriegel](Suedriegel.svg).

![Beide Varianten neben den Angaben](Varianten.png)

![Übernommenes kompaktes Haus im Grundriss](Uebernommen.png)

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie wurden vor dem ersten Vergleich festgelegt.

## Ein Kern, dieselben Prüfungen

Der Entwurf rechnet zuerst nur Achsen, Öffnungen und Raumpunkte. Gebaut wird auf einem eigenen Blatt mit den vorhandenen Fachoperationen für Wände, Wandtypen, Öffnungen, Geschosse, Treppen, Aufzug, Balkone, Dach, Gründung, Räume und Nutzungseinheiten. Lehnt eine davon ab, entsteht keine Variante, und die Meldung nennt Geschoss und Bauteil. Erst zwei fertige Varianten kommen gemeinsam in das Projekt.

## Wenn etwas fehlt

| Lage | Verhalten |
| --- | --- |
| Keine Verbindung zum KI-Agenten | Das Projekt bleibt unverändert. Die eigene Lesart und der Entwurf funktionieren weiter. |
| Antwort unvollständig oder mit unbekannten Angaben | Es entsteht keine Karte, die Meldung nennt den Fehler. |
| Angabe außerhalb der Grenzen | Die Meldung nennt die Grenze, etwa 2 bis 24 Wohnungen. |
| Projekt inzwischen geändert | Der Vorschlag gilt als veraltet und lässt sich nicht übernehmen. |
| Außenwände passen nicht zur Teilübernahme | Das Haus bleibt, wie es ist. Die Meldung nennt die nötigen Maße. |

## Prüffälle

| Fall | Test in `src/textentwurf/tests.rs` |
| --- | --- |
| Text und Annahme getrennt, jede Angabe mit Herkunft | `verstanden_und_angenommen_sind_getrennt` |
| Vorrang von Person, Agent und eigenem Lesen | `person_geht_vor_agent_und_agent_vor_dem_lesen` |
| Meldungen zu unmöglichen Beschreibungen | `unmoegliches_wird_vor_dem_entwurf_gemeldet` |
| Zwei Gebäude mit Räumen, Flächen, Fenstern, Decken, Gelände, Speichern und Öffnen | `derselbe_text_ergibt_zwei_verschiedene_haeuser` |
| Lage der barrierefrei geplanten Wohnungen, Hinweise | `barrierefreie_wohnungen_liegen_am_eingang` |
| Andere Größen, Bauweisen, Dächer, Aufzug, zwei Treppenräume | `kleine_haeuser`, `haus_mit_aufzug_und_keller`, `grosse_wohnungen_am_hang`, `langes_haus_mit_zwei_treppen` |
| Ganz übernehmen, von Hand ändern, zurücknehmen | `ablegen_ganz_uebernehmen_und_zurueck` |
| Teile in ein leeres Projekt und in ein vorhandenes Haus | `teile_in_ein_leeres_projekt`, `teile_in_ein_vorhandenes_haus` |
| Kosten, Statik, Energie und Raumluft antworten für beide Varianten | `vergleich_rechnet_kosten_statik_und_energie` |
| Decken bis 100 % ausgelastet in drei Bauweisen, zu schwache Sparren genannt | `decken_halten_den_ueberschlag` |
| Fachauftrag mit Vorschau, veraltetem Stand, Übernahme und Rücknahme | `agent_entwirft_im_gemeinsamen_ablauf` |
| Ohne Verbindung und bei fehlerhaften Antworten | `ohne_verbindung_und_bei_fehlern_bleibt_das_projekt` |
| Bereich in drei Fenstergrößen | `bereich_zeigt_annahmen_und_uebernimmt` |

Dazu kommen drei Tests des Textlesers in `src/textentwurf/lesen.rs`. Alle Antworten des KI-Agenten sind erfunden. Kein Test ruft einen Dienst auf.

Letzter Lauf mit den Tests der berührten Bereiche: 97 bestanden, 0 fehlgeschlagen, 1 ausgelassen. Ausgelassen ist nur der Test, der die Abbildungen schreibt. Er lief danach einzeln und bestand. Die Anwendung lässt sich unter Linux fehlerfrei prüfen (`cargo check`). Unter Windows ist sie nicht übersetzt.

## Grenzen

- PLAN entwirft Mehrfamilienhäuser mit 2 bis 24 gleich großen Wohnungen auf rechteckigem Grundriss. Ein Mix verschiedener Wohnungsgrößen, andere Nutzungen, Tiefgaragen und Grundstücksgrenzen fehlen noch.
- Der Hang fällt immer nach Süden um ein Geschoss. Das Gelände ist angenommen und ersetzt keine Vermessung.
- „Barrierefrei geplant“ heißt: Lage am Eingang, breitere Türen und Bewegungsflächen von 1,50 × 1,50 m in Flur, Bad und Schlafzimmer. Das ist kein Nachweis.
- Der Fensteranteil von einem Achtel ist eine Entwurfsregel und kein Tageslichtnachweis.
- Beim Holzbau sind die Wände aus Brettsperrholz und die Decken aus Stahlbeton angenommen. Die Variante sagt das. Ein Versuch mit Holzbalkendecken ergab überlastete Balken unter gemauerten leichten Wänden und neben der Treppe. Leichte Ständerwände innen, doppelte Balken und Massivholzdecken kennt PLAN noch nicht. Treppenraum und Außenwände im Gelände sind aus Stahlbeton.
- Lasten der Balkone bleiben offen, weil der Text dazu nichts sagt. Die Statik weist darauf hin.
- Der Textleser versteht Deutsch. Für andere Sprachen ist der Weg über den KI-Agenten vorgesehen, geprüft ist er nur mit erfundenen Antworten.

## Offen

- **Bewegungsflächen:** Im Flur der beiden barrierefrei geplanten Wohnungen des kompakten Hauses überschneiden Türflügel die Bewegungsfläche. PLAN zeigt das nach der Übernahme rot an. Der Entwurf muss die Türen dort noch anders anordnen.
- **Sparren:** Dem Satteldach fehlt eine Pfette. Die Sparren sind deshalb mit 262 % überlastet, die Variante weist darauf hin.
- **Kosten:** Der Vergleich ist angeschlossen, aber nur ohne Preisverzeichnis geprüft.
- **Praxis:** Ein Versuch mit einem verbundenen KI-Agenten und die Bedienung durch Menschen ohne Fachwissen stehen aus.
