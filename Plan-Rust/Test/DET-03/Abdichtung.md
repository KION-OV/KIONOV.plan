# DET-03 · Dämmung und Abdichtung am Anschluss

Stand 26. Dezember 2026 · Paket DET-03 · Voraussetzung DET-02

**Prüfstand:** Übersetzt. 22 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Darin zählen die Bedientests des gemeinsamen Fensters mit. Die Sollmaße unten sind von Hand gerechnet. Eine fachliche Freigabe ist damit nicht verbunden.

**Nachtrag vom 26. Dezember 2026, getestet:** Vier Sprachen, Fachauftrag für den Agenten und die neue Anordnung des Planblatts sind umgesetzt. Im Release-Lauf bestanden alle 58 Tests aus `anschlussdetail` und 2263 Tests im Hauptprogramm, 70 übersprungen, kein Fehler. Was der erste Lauf gezeigt hat, steht unter [Tests zum Nachtrag](#tests-zum-nachtrag). Die Bildschirmprüfung steht für diesen Nachtrag aus.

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
| Anordnung auf dem Blatt | [`src/detailstufe/anordnung.rs`](../../src/detailstufe/anordnung.rs) | Umbruch, freie Plätze für Nummern, Bezugslinien |
| Vier Sprachen | [`src/anschlussdetail/sprache.rs`](../../src/anschlussdetail/sprache.rs) | Tabelle für feste Texte und Sätze mit Maßen |
| Fachauftrag für den Agenten | [`src/anschlussdetail/fachauftrag.rs`](../../src/anschlussdetail/fachauftrag.rs) | Vorschlag, Vorschau, Übernahme |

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

### Sprachen

Fenster, Meldungen, Fundstellen und Planblatt erscheinen auf Deutsch, Italienisch, Englisch und Französisch. Das Fenster folgt der Sprache der Bedienung im Planbuch, das Blatt seiner eigenen Beschriftungssprache. Produktnamen, Quellen und Personen bleiben im Wortlaut, auch wenn sie einem Fachbegriff gleichen. Der Eintrag im Kontextmenü und die Karte im Agentenpanel sind weiter deutsch, wie ihre Umgebung.

### Fachauftrag für den Agenten

Der Fachauftrag „Fenster- und Türanschluss“ umfasst DET-03 und DET-04. Er nutzt denselben Befehl wie das Fenster und ergibt einen Schritt im Verlauf.

- Der Agent nennt nur, was sich ändert. Der übrige Bestand bleibt stehen.
- Jeder Eintrag mit neuen Angaben braucht eine eigene Quelle. Ist keine bekannt, gibt der Agent sie ausdrücklich leer an. Der Punkt bleibt dann offen.
- Die Vorschau zeigt jeden geänderten Wert und Freigaben, die dadurch veralten. Neue offene Punkte nennt sie im Wortlaut. Die Zahl der offenen Punkte steht dabei, wenn sie sich ändert.
- Freigeben ist kein Vorgang des Fachauftrags.
- Quellen, Nachweise und Namen aus Freigaben stehen nicht im Auszug für das Sprachmodell.

### Lesbarkeit des Planblatts

Bisher entstand das Blatt deutsch und wurde danach übersetzt. Längere Wörter verkleinerte das Planbuch auf bis zu 78 Prozent, also rund 1,7 mm Schrifthöhe. Lange Namen liefen über die Spalte hinaus, Nummern verdeckten Maße und einander.

- Texte stehen vor dem Anordnen in der Sprache des Blatts. Die Schrift bleibt in jedem Maßstab 2,2 mm hoch.
- Textspalten brechen bei 34 mm um. Jeder Eintrag bekommt die Höhe, die er braucht.
- Eine Nummer weicht auf den nächsten freien Platz aus. Eine Linie führt zu ihrem Ort und lässt Schrift frei.
- Bei 1:20 steht unter der Maßtafel, was jede Nummer bedeutet. Bei 1:10 und feiner steht es neben der Zeichnung.
- Maßtafel und Hinweise beginnen unterhalb der Textspalten.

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

### Tests zum Nachtrag

| Test | Prüft |
| --- | --- |
| `tabelle_ist_vollstaendig_und_eindeutig` | Vier Sprachen je Eintrag, jede Lücke genau einmal |
| `erzeugte_texte_haben_einen_eintrag_in_der_tabelle` | Befunde, Orte und Fußzeilen vieler Wandaufbauten |
| `meldungen_haben_einen_eintrag_in_der_tabelle` | Übernahme, Freigabe, Ablehnung |
| `saetze_werden_ganz_uebersetzt` | Wortlaut, Dezimalzeichen und Kollision im Wartungsraum |
| `freie_angaben_bleiben_im_wortlaut` | Produkt- und Personennamen |
| `fenster_laeuft_in_vier_sprachen` | Beide Pakete, alle Anschlüsse, echte Klicks |
| `fachauftrag_durchlaeuft_vorschau_uebernahme_und_ruecknahme` | Gemeinsamer Ablauf aus KI-10 |
| `beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen` | Fehlende Quelle, Ablehnen, veralteter Stand, Rücknahme |
| `hand_und_agent_haben_dieselbe_wirkung` | Gleiche Projektdaten auf beiden Wegen |
| `teilangaben_lassen_den_uebrigen_bestand_stehen` | Ändern und Löschen einzelner Einträge |
| `leere_quelle_bleibt_ein_offener_punkt` | Keine stillschweigende Klärung |
| `unvollstaendige_und_ungueltige_auftraege_werden_abgewiesen` | Unbekannte Felder, falsche Maße, Freigabeversuch |
| `geaenderte_angaben_machen_die_freigabe_veraltet` | Nur der betroffene Anschluss |
| `auszug_nennt_masse_und_offene_punkte_ohne_belege_und_namen` | Umfang der Übertragung |
| `schrift_ist_in_jedem_massstab_mindestens_2_2_mm_hoch` | 1:100 bis 1:1, drei Schnitte, vier Sprachen |
| `texte_ueberdecken_sich_nicht` | Alle Textfelder paarweise |
| `nummern_liegen_frei_und_fassen_ihre_zahl` | Kreise gegen Schrift und andere Nummern |
| `jede_nummer_hat_eine_erklaerung` | Legende bei 1:20, Spalten ab 1:10 |
| `wartungsraum_bleibt_im_blatt` | Breite bei sehr tiefem Wartungsraum |
| `ohne_eigene_angaben_bleibt_die_zeichnung_unveraendert` | Bestehende Blätter |
| `umbruch_haelt_die_breite_und_verliert_nichts` | Auch überlange Wörter |
| `bezugslinie_laesst_schrift_frei` | Lücke in der Linie |
| `nummer_weicht_auf_den_naechsten_freien_platz_aus` | Platzsuche |
| `blatt_mit_eigenen_angaben_bleibt_in_vier_sprachen_lesbar` | Fertiges Blatt im Planbuch |

Die Tests stehen in `src/anschlussdetail/sprachtest.rs`, `src/anschlussdetail/agententest.rs`, `src/detailstufe/anordnungstest.rs` und `src/planbuch/tests.rs`.

Alle 24 Tests bestehen. Im ersten Lauf scheiterten zwei davon:

- `erzeugte_texte_haben_einen_eintrag_in_der_tabelle` fand einen Fehler im Programm. Kollisionen im Wartungsraum erschienen in Italienisch, Englisch und Französisch zum Teil auf Deutsch, weil ein Satzmuster den vorangestellten Hinweis „Kollision“ mit erfasste. Jede Wartungsseite hat jetzt ein eigenes Satzmuster.
- `beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen` hatte eine falsche Erwartung. Bei der Befestigung löst ein offener Punkt einen anderen ab, die Zahl bleibt gleich. Die Vorschau nennt dann richtig den neuen Punkt und keine geänderte Zahl. Der Test prüft jetzt beide Fälle.

Ein Test außerhalb dieses Pakets, `aufnahmen_pruefen_verwerfen_zuordnen_und_einzeln_zuruecknehmen` in `src/ausgabetest.rs`, scheitert, wenn der Ordner `Plan-Rust/target` zu Beginn fehlt. Das betrifft frische Arbeitsordner mit einem Bauordner an anderer Stelle. Im ersten ganzen Lauf trat das auf, drei weitere Läufe mit vorhandenem Ordner waren fehlerfrei. Die Hilfsfunktion in `src/aufnahme/dialog/probe.rs` legt den Ordner jetzt selbst an. Im gemeinsamen Lauf aller Pakete am 26. Dezember 2026 bestand der Test. Der Fall ohne den Ordner `target` ließ sich dort nicht nachstellen, weil derselbe Ordner den Bau enthält.

## Änderungen an gemeinsamen Dateien

| Datei | Änderung |
| --- | --- |
| `src/main.rs` | Modul eingetragen |
| `src/detail.rs` | Optionales Feld `anschlussdetails`, Abgleich, Prüfung |
| `src/journal/ausstattung.rs` | Feld in der Rücknahme |
| `src/app.rs` | Zustand des Fensters, Anlegen und Zurücksetzen |
| `src/bedienung.rs` | Fenster je Bild aufrufen |
| `src/kontext.rs` | Eintrag „Anschluss ausarbeiten …“ |
| `src/planbuch/layout.rs` | Verlauf an die Detailstufe übergeben. Nachtrag: fertig gesetzte Texte behalten Wortlaut und Größe |
| `src/planbuch.rs`, `src/planbuch/sprache.rs` | Nachtrag: Sprache der Bedienung und der Zeichnung |
| `src/papier.rs` | Nachtrag: Kennzeichen für fertig gesetzte Texte |
| `src/detailstufe.rs`, `src/detailstufe/stift.rs` | Nachtrag: eigene Anordnung für Blätter mit Angaben |
| `src/agent/fachauftraege.rs` | Nachtrag: Eintrag im Verzeichnis |

## Grenzen

- Der Wandkatalog kennt keine Holzrahmenwand. Die Tests verwenden Holz-Beton-Verbund und Stahlständer. Die Lage eines Ständers neben der Öffnung ist nicht modelliert und bleibt als „Laibungsprofil“ offen.
- Türen liest das Modul wie ein bodentiefes Fenster. Sie erscheinen im Fenster „Anschluss ausarbeiten“, nicht im Planbuch. Dort gibt es bisher nur Fensterdetails.
- Kopierte Öffnungen übernehmen weder Angaben noch Freigaben. So wandert kein Beleg ungeprüft mit.
- Annahme: Die äußere Laibung trägt dieselbe Putzdicke wie die Fassade.
- Bogen, Anlauf und wechselnde Wanddicke bleiben als offener Punkt stehen.
- Der Verlauf ist eine geometrische Prüfung. Haftung, Verträglichkeit, Ecken und Stöße der Bänder werden nicht bewertet.
- Blätter ohne eigene Angaben bleiben unverändert und zeigen die Bänder weiter schematisch.
- Blätter mit eigenen Angaben sind neu angeordnet. Handergänzungen auf solchen Blättern meldet das Planbuch deshalb einmal zur Prüfung.
- Der Raum vor und hinter der Wand ist auf 45 mm Papier begrenzt. Ein tieferer Wartungsraum endet dort, sein Maß steht in der Beschriftung.

## Offene Punkte

- Fenster und Planblatt am Bild prüfen, besonders dichte Nummern bei 1:20 und 1:10 und das Fenster in vier Sprachen.
- Fachbegriffe in Italienisch, Englisch und Französisch durch Fachleute mit der jeweiligen Sprache durchsehen.
- Antworten eines echten Sprachmodells zum Fachauftrag prüfen.
- Fachliche Durchsicht durch eine Person aus Planung oder Ausführung.
