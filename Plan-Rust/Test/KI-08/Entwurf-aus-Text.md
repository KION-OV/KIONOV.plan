# KI-08 · Entwurf aus Text

**Stand 29. Dezember 2026: @@STAND@@**

## Was dazukommt

- **Beschreiben**: Im Bereich „Entwurf aus Text“ steht eine freie Beschreibung. PLAN liest sie auf dem Gerät, ohne Verbindung.
- **Verstanden und angenommen**: Vor dem Entwurf zeigt PLAN elf Angaben mit ihrer Herkunft. Aus dem Text gelesene Angaben nennen den Wortlaut. Fehlendes ist als Annahme gekennzeichnet. Jede Angabe lässt sich ändern und zurücksetzen. Was PLAN erkennt, aber nicht umsetzt, steht unter „Noch nicht berücksichtigt“.
- **Zwei Gebäude**: Aus denselben Angaben entstehen ein kompaktes Haus mit Treppenraum und ein Südriegel mit Flur. Beide enthalten Geschosse, Außenwände, Wohnungen mit Räumen, Treppen, auf Wunsch Aufzug, Fenster, Türen, Balkone, Dach und Gründung. Am Hang kommt ein angenommenes Gelände dazu.
- **Vergleichen**: Beide Gebäude liegen als Varianten in der Umbauakte. Flächen, Abweichung vom Raumprogramm und Fensteranteile stehen neben dem Grundriss. Kosten, Statik, Energie und Raumluft vergleicht der vorhandene Bereich „Entscheidungen“ aus [LIVE-04](../LIVE-04/Entscheidungen.md).
- **Übernehmen**: Eine Variante lässt sich ganz oder in Teilen übernehmen. In ein leeres Projekt kommen Geschosse, Hülle und tragende Wände immer, der Rest ist wählbar. In einem vorhandenen Haus ersetzt PLAN einzelne Geschosse innen oder das Dach. Jede Übernahme ist ein Schritt im Verlauf.
- **KI-Agent**: Der Fachauftrag „Entwurf aus Text“ überträgt nur die Beschreibung in Angaben. Flächen und Maße rechnet das Programm. Was der Agent nennt und PLAN im Text nicht findet, bleibt als Annahme sichtbar. Senden und Übernehmen brauchen wie bisher eine Freigabe.

## Derselbe Text, zwei Gebäude

> Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau

@@GEBAEUDE@@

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
| Fachauftrag mit Vorschau, veraltetem Stand, Übernahme und Rücknahme | `agent_entwirft_im_gemeinsamen_ablauf` |
| Ohne Verbindung und bei fehlerhaften Antworten | `ohne_verbindung_und_bei_fehlern_bleibt_das_projekt` |
| Bereich in drei Fenstergrößen | `bereich_zeigt_annahmen_und_uebernimmt` |

Dazu kommen drei Tests des Textlesers in `src/textentwurf/lesen.rs`. Alle Antworten des KI-Agenten sind erfunden. Kein Test ruft einen Dienst auf.

## Grenzen

- PLAN entwirft Mehrfamilienhäuser mit 2 bis 24 gleich großen Wohnungen auf rechteckigem Grundriss. Ein Mix verschiedener Wohnungsgrößen, andere Nutzungen, Tiefgaragen und Grundstücksgrenzen fehlen noch.
- Der Hang fällt immer nach Süden um ein Geschoss. Das Gelände ist angenommen und ersetzt keine Vermessung.
- „Barrierefrei geplant“ heißt: Lage am Eingang, breitere Türen und Bewegungsflächen von 1,50 × 1,50 m in Flur, Bad und Schlafzimmer. Das ist kein Nachweis.
- Der Fensteranteil von einem Achtel ist eine Entwurfsregel und kein Tageslichtnachweis.
- Auch beim Holzbau besteht das Dach aus der vorhandenen Dachplatte, weil PLAN dafür noch keine Holzbalken kennt. Treppenraum und Geschosse im Gelände sind aus Stahlbeton.
- Lasten der Balkone bleiben offen, weil der Text dazu nichts sagt. Die Statik weist darauf hin.
- Der Textleser versteht Deutsch. Für andere Sprachen ist der Weg über den KI-Agenten vorgesehen, geprüft ist er nur mit erfundenen Antworten.
@@OFFEN@@
