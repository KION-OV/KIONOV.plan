# DET-03 · Dämmung und Abdichtung am Anschluss

Stand 25. Dezember 2026 · Paket DET-03 · Voraussetzung DET-02

**Prüfstand:** Übersetzt. 22 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Darin zählen die Bedientests des gemeinsamen Fensters mit. Die Sollmaße unten sind von Hand gerechnet. Eine fachliche Freigabe ist damit nicht verbunden.

## Umfang

KIONOV.plan leitet an Sohlbank, Laibung und Sturz den Verlauf von Dämmung, innerer und äußerer Abdichtung aus den Wandschichten und der Rahmenlage ab. Jede Unterbrechung, jede fehlende Überdeckung und jede nicht angeschlossene Ebene erhält eine Nummer in der Zeichnung und eine genaue Ortsangabe in der Liste.

| Teil | Datei | Aufgabe |
| --- | --- | --- |
| Projektdaten, Modellstand | [`src/anschlussdetail.rs`](../../src/anschlussdetail.rs) | `Anschlussdetails`, `Grundlage`, `Freigabestand` |
| Eingaben mit Quelle | [`src/anschlussdetail/eingabe.rs`](../../src/anschlussdetail/eingabe.rs) | `Abdichtung`, `Band`, `Vorwand`, `Anforderung` |
| Verlauf und Fundstellen | [`src/anschlussdetail/verlauf.rs`](../../src/anschlussdetail/verlauf.rs) | `ableiten`, reine Funktion |
| Fachoperation | [`src/anschlussdetail/befehl.rs`](../../src/anschlussdetail/befehl.rs) | Übernehmen, Entfernen, Freigeben |
| Fenster | [`src/anschlussdetail/fenster.rs`](../../src/anschlussdetail/fenster.rs) | Entwurf mit Vorschau |
| Zeichnung | [`src/anschlussdetail/zeichnung.rs`](../../src/anschlussdetail/zeichnung.rs), [`src/detailstufe/zusatz.rs`](../../src/detailstufe/zusatz.rs) | Verlauf ab 1:10, Nummern ab 1:20 |

### Bedienung

Rechtsklick auf Tür oder Fenster, „Anschluss ausarbeiten …“. Links stehen die Angaben, rechts Stand, Zeichnung 1:5 und Fundstellen. Der Entwurf ändert das Projekt erst mit „Übernehmen“, als ein Schritt im Verlauf. Strg+Z nimmt ihn zurück. Das Planbuch zeigt denselben Verlauf in den vorhandenen Detailstufen, sobald für das Fenster Angaben gespeichert sind.

### Was gemeldet wird

| Befund | Bedeutung |
| --- | --- |
| Konflikt | Aufbau, Rahmen oder Vorwandmontage passen nicht zusammen |
| Unterbrechung | Die Dämmung endet vor dem Rahmen, oder ein Kasten trennt sie |
| Nicht angeschlossen | Neben dem Rahmen fehlt fester Grund, oder die Schwelle ist nicht festgelegt |
| Überdeckung fehlt | Bandbreite, Laibung oder Rahmentiefe reichen nicht, mit fehlendem Maß |
| Offen | Festlegung oder Quelle fehlt |

Feuchte, Luftdichtheit und Schlagregen sind eigene offene Punkte mit Anforderung, Quelle und Nachweis. PLAN berechnet sie nicht.

**Freigabe.** Ein Anschluss lässt sich nur freigeben, wenn nichts offen ist und eine Person ihren Namen einträgt. Ein Agent kann vorschlagen, aber nicht freigeben. Jede Änderung an Wand, Rahmen oder Angaben lässt die betroffene Freigabe veralten.

## Quellen

- Schichten, Rahmenlage, Fugen und Anschläge: Projektmodell über DET-02.
- Bandbreiten und nötige Klebeflächen: Eingabe mit Quelle. Es gibt keine Vorgabewerte.
- Eingabegrenzen (etwa 1000 mm Bandbreite) fangen nur Tippfehler ab. Sie sind keine fachliche Empfehlung.
- Normtexte oder Normtabellen sind nicht übernommen.

## Prüffälle

Alle Beispiele sind synthetisch. Tiefen zählen ab fertiger Außenfläche.

**Mauerwerk 360 mm:** 10 Putz, 160 Mineralwolle, 175 Mauerwerk, 15 Putz. Rahmen 155 bis 237, Fuge 12, Anschlag 28.

- Dämmung auf dem Rahmen 28 − 10 = **18 mm**
- Freie Laibung innen 345 − 237 = **108 mm**
- Bandbedarf 30 + 12 + 50 = **92 mm**, ein 90 mm breites Band ist **2 mm** zu schmal
- Rahmen ab 200 mm und Anschlag 10 mm: Die Dämmung fehlt von 170 bis 200, also **30 mm**

**Fenster in der Dämmebene:** Rahmen 60 bis 142. Bis zum Mauerwerk fehlen 170 − 142 = **28 mm**. Mit 120 mm Vorwandmontage beginnt der feste Grund bei **50 mm**.

**Schräge Laibung:** 150 mm links, 100 mm rechts auf 360 mm Wanddicke. Fuge bei 237 mm Tiefe links 12 + 150 × 123 / 360 = **63,25 mm**, rechts **46,17 mm**. Laibungslänge links 108 × 13 / 12 = **117 mm**.

**Bodentiefe Tür:** Aufbau 60 + 35 + 15 = 110 mm, mit 12 mm Fuge **122 mm** ohne festgelegten Anschluss.

| Test in `src/anschlussdetail/tests.rs` | Prüft |
| --- | --- |
| `mehrschichtige_wand_mit_vollstaendigen_angaben_ist_freigabefaehig` | Verlauf aller Ebenen an drei Anschlüssen |
| `unbekannte_abdichtung_bleibt_offen_und_ist_nicht_freigebbar` | Abnahme: keine stillschweigende Bestätigung |
| `unterbrochene_daemmung_steht_an_der_genauen_stelle` | Abnahme: Ort und Maß der Unterbrechung |
| `fehlende_ueberdeckung_wird_gemessen` | Band, Laibung, Rahmentiefe, genauer Grenzfall |
| `fenster_in_der_daemmebene_braucht_eine_vorwandmontage` | Ohne, unvollständig, belegt, zu tief |
| `verputzte_aussendaemmung_auf_brettsperrholz` | Holzfaser auf Brettsperrholz |
| `staenderwand_braucht_das_profil_neben_der_oeffnung` | Ersatz für die Holzrahmenwand, siehe Grenzen |
| `schraege_laibung_verbreitert_die_fuge_je_seite` | Links und rechts getrennt |
| `bodentiefe_tuer_meldet_die_schwelle` | Höhenlage und offene Fuge |
| `innentuer_hat_keinen_aeusseren_anschluss` | Klare Ablehnung |
| `verschattungskasten_unterbricht_den_sturz` | Aufsatz- und Vorbaukasten |
| `fehlender_aufbau_und_fehlende_quellen_bleiben_offen` | Fehlende Daten |
| `uebernahme_ist_ein_schritt_und_laesst_sich_zuruecknehmen` | Vorschau, Verlauf, Entfernen |
| `modellaenderung_macht_vorschlag_und_freigabe_veraltet` | Wandaufbau, Angabe, Verschieben, Löschen |
| `agent_schlaegt_vor_und_gibt_nicht_frei` | JSON, unbekannte Felder |
| `unmoegliche_eingaben_werden_abgewiesen` | Grenzen, falscher Anschluss, falscher Stand |
| `angaben_werden_gespeichert_und_alte_projekte_bleiben_gleich` | Speichern, Laden, alte Dateien |
| `zeichnung_zeigt_verlauf_und_fundstellen_nach_massstab` | 1:100 bis 1:1 |

Drei Bedientests in `src/anschlussdetail/bedientest.rs` laufen über echte Zeiger- und Tastaturereignisse: Eingabe mit Übernahme und Strg+Z, Verwerfen mit ungültiger Zahl, Freigabe mit Namen und veraltetem Entwurf.

## Änderungen an gemeinsamen Dateien

| Datei | Änderung |
| --- | --- |
| `src/main.rs` | Modul eingetragen |
| `src/detail.rs` | Optionales Feld `anschlussdetails`, Abgleich, Prüfung |
| `src/journal/ausstattung.rs` | Feld in der Rücknahme |
| `src/app.rs` | Zustand des Fensters, Anlegen und Zurücksetzen |
| `src/bedienung.rs` | Fenster je Bild aufrufen |
| `src/kontext.rs` | Eintrag „Anschluss ausarbeiten …“ |
| `src/planbuch/layout.rs` | Verlauf an die Detailstufe übergeben |

## Grenzen

- Der Wandkatalog kennt keine Holzrahmenwand. Die Tests verwenden Holz-Beton-Verbund und Stahlständer. Die Lage eines Ständers neben der Öffnung ist nicht modelliert und bleibt als „Laibungsprofil“ offen.
- Türen liest das Modul wie ein bodentiefes Fenster. Sie erscheinen im Fenster „Anschluss ausarbeiten“, nicht im Planbuch. Dort gibt es bisher nur Fensterdetails.
- Kopierte Öffnungen übernehmen weder Angaben noch Freigaben. So wandert kein Beleg ungeprüft mit.
- Annahme: Die äußere Laibung trägt dieselbe Putzdicke wie die Fassade.
- Bogen, Anlauf und wechselnde Wanddicke bleiben als offener Punkt stehen.
- Der Verlauf ist eine geometrische Prüfung. Haftung, Verträglichkeit, Ecken und Stöße der Bänder werden nicht bewertet.
- Blätter ohne eigene Angaben bleiben unverändert und zeigen die Bänder weiter schematisch.

## Offene Punkte

- Fenster und Planblatt am Bild prüfen, besonders dichte Nummern und die Lesbarkeit bei 1:20.
- Neue Begriffe in Italienisch, Englisch und Französisch.
- Der Befehl ist für Agenten lesbar, aber noch nicht an den Agentenkanal angeschlossen.
- Fachliche Durchsicht durch eine Person aus Planung oder Ausführung.
