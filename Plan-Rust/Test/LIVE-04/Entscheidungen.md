# LIVE-04 · Entscheidungen mit sofortiger Rückmeldung

**Stand 29. Dezember 2026: Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.**

## Was dazukommt

- **Wirkung eines Schritts**: Über den Kennzahlen steht ein Satz, zum Beispiel „Fenster 0,50 m breiter: +240 €, Sturz jetzt zu 64 % ausgelastet, +18 W Heizlast“. Verglichen werden nur zwei vollständig gerechnete Stände. Was noch rechnet oder wegen fehlender Angaben offen ist, nennt der Satz.
- **Varianten**: Der Bereich „Entscheidungen“ stellt den aktuellen Entwurf und bis zu drei gemerkte Varianten nebeneinander. Varianten sind Stände der Umbauakte. Eine Übernahme ist ein Schritt im Verlauf, der bisherige Entwurf bleibt als Sicherung erhalten.
- **Was hilft?**: Zu Hinweisen mit Bauteil rechnet PLAN kleine Änderungen auf einer Kopie durch, und zwar Fensterbreite und Dämmdicke. Gezeigt wird nur, was hilft. Zuerst steht, was das dringendste Problem löst. Eine Gesamtnote gibt es nicht, Zielkonflikte werden benannt. Vor jeder Änderung steht eine Vorschau.
- **Einfach und fachlich**: Die einfache Darstellung zeigt je Fach den Hauptwert und drei Vorschläge. Die fachliche zeigt alle Werte, die Grundlage der Rechnung und alle Vorschläge. Fachwörter sind in der Tabelle kurz erklärt.
- **KI-Agent**: Der Fachauftrag „Entscheidungen und Varianten“ nutzt dieselben Ergebnisse und Vorgänge. Die Frage „Warum ist es teurer geworden?“ beantwortet PLAN selbst aus den vorhandenen Zahlen, ohne Sprachmodell und ohne Versand.

## Regeln für den Vergleich

- Ein Ergebnis zählt nur für seinen eigenen Modellstand.
- Fehlen auf beiden Seiten verschiedene Angaben, gibt es keine Differenz. Fehlt auf beiden Seiten dasselbe, gilt die Differenz mit dem Vermerk „Weiterhin unvollständig“.
- Unvollständige Kosten heißen „bisher …“ und nie Gesamtpreis.
- Eine Auslastung bis 100 % gilt weder als besser noch als schlechter.

## Ältere Projekte

Neue Stände der Umbauakte enthalten alle Bauteile. Ältere nennen nur Wände, Öffnungen, Räume, Haus und Gelände. Sie sollen unverändert laden und sich weiter übernehmen lassen. Die übrigen Bauteile kommen dann aus dem aktuellen Entwurf, darauf weist der Vergleich hin. Projekte mit neuen Ständen kann eine ältere Programmfassung nicht öffnen.

## Prüffälle

Die [Sollwerte](Pruefblatt.csv) sind von Hand gerechnet. Preise und Kennwerte sind erfunden und kommen in der Anwendung nicht vor.

| Fall | Test in `src/mitrechnung/entscheidung/tests.rs` |
| --- | --- |
| Abnahmefall: drei Südfassaden, offener Preis, Übernahme, Rücknahme, neu öffnen | `drei_varianten_der_suedfassade` |
| Satz nach jedem Schritt, nach Rücknahme und beim Merken | `satz_nennt_die_wirkung_jedes_schritts` |
| Veraltet, ausstehend, offen, Fehler, keine Zahl | `verglichen_werden_nur_vollstaendige_werte_desselben_stands` |
| Reihenfolge der Vorschläge, Zielkonflikt, Probe gleich Übernahme | `was_hilft_ist_gerechnet_geordnet_und_nennt_den_zielkonflikt` |
| Vorschlag auf einem nicht geöffneten Geschoss | `probe_auf_einem_anderen_geschoss_laesst_das_offene_stehen` |
| Ältere Projektdateien | `aeltere_projektdateien_laden_unveraendert` |
| Unzulässige Namen und Maße | `namen_und_masse_werden_vor_der_aenderung_geprueft` |
| Fachauftrag mit Vorschau, Übernahme und Rücknahme | `agent_nutzt_dieselben_vorgaenge` |
| Auskunft mit belegten Zahlen | `agent_erklaert_mit_belegten_zahlen`, `warum_teurer_beantwortet_plan_ohne_versand` |
| Drei Fenstergrößen bis 720 × 640, Esc | `bereich_passt_in_alle_fenster_und_esc_schliesst` |

Fünf Prüfbilder sind vorbereitet: Wirkung, Varianten, fachliche Darstellung, Vorschau und Vorschläge.

## Grenzen

- Kosten, Statik, Energie und Raumluft liefern erst mit den eigenen Fachrechnungen Werte. Bis dahin zeigt der Bereich „offen“.
- Vorschläge gibt es nur für Fensterbreite und Dämmdicke. Bei anderen Hinweisen steht der Rat des Fachs mit Sprung zum Bauteil.
- Nach jeder Änderung am Projekt werden alle gezeigten Varianten neu gerechnet, weil Preise und Annahmen für das ganze Projekt gelten. Die Rechenzeit mit den echten Fächern ist nicht gemessen.
