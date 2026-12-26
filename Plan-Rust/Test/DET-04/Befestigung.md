# DET-04 · Befestigung und Sonnenschutz am Anschluss

Stand 26. Dezember 2026 · Paket DET-04 · Voraussetzung DET-02 und DET-03

**Prüfstand:** Übersetzt. 26 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Darin zählen die Bedientests des gemeinsamen Fensters mit. Die Sollmaße unten sind von Hand gerechnet. Eine fachliche Freigabe ist damit nicht verbunden.

**Nachtrag vom 26. Dezember 2026, getestet:** Vier Sprachen, Fachauftrag für den Agenten und die neue Anordnung des Planblatts sind umgesetzt. Im Release-Lauf bestanden alle 58 Tests aus `anschlussdetail` und 2263 Tests im Hauptprogramm, 70 übersprungen, kein Fehler. Was der erste Lauf gezeigt hat, steht im Bericht zu [DET-03](../DET-03/Abdichtung.md#tests-zum-nachtrag). Die Bildschirmprüfung steht für diesen Nachtrag aus.

## Umfang

KIONOV.plan setzt aus den eingegebenen Abständen die Befestigungspunkte des Rahmens an Sohlbank, Laibung und Sturz. Den Befestigungsgrund liest es aus der Schicht, in der die Achse tatsächlich liegt. Für Raffstore, Rollladen und Kasten prüft es Einbauraum, Wartungsraum und Überschneidungen mit Rahmen, Laibung, Tragschicht und Befestigung.

| Teil | Datei | Aufgabe |
| --- | --- | --- |
| Punkte, Grund, Räume | [`src/anschlussdetail/befestigung.rs`](../../src/anschlussdetail/befestigung.rs) | `ableiten`, reine Funktion |
| Eingaben mit Quelle | [`src/anschlussdetail/eingabe.rs`](../../src/anschlussdetail/eingabe.rs) | `Befestigung`, `Mittel`, `Sonnenschutz` |
| Projektdaten, Modellstand | [`src/anschlussdetail.rs`](../../src/anschlussdetail.rs) | Eingaben, Freigaben, Fenstertyp im Stand |
| Fachoperation | [`src/anschlussdetail/befehl.rs`](../../src/anschlussdetail/befehl.rs) | Übernehmen, Entfernen, Freigeben |
| Fenster | [`src/anschlussdetail/fenster.rs`](../../src/anschlussdetail/fenster.rs) | Umschalter „Befestigung und Sonnenschutz“ |
| Zeichnung | [`src/anschlussdetail/zeichnung.rs`](../../src/anschlussdetail/zeichnung.rs), [`src/detailstufe/zusatz.rs`](../../src/detailstufe/zusatz.rs) | Achsen und Räume ab 1:10, Nummern ab 1:20 |
| Vier Sprachen, Fachauftrag, Anordnung | [`sprache.rs`](../../src/anschlussdetail/sprache.rs), [`fachauftrag.rs`](../../src/anschlussdetail/fachauftrag.rs), [`anordnung.rs`](../../src/detailstufe/anordnung.rs) | Gemeinsam mit DET-03 |

### Bedienung

Rechtsklick auf Tür oder Fenster, „Anschluss ausarbeiten …“, dann „Befestigung und Sonnenschutz“. Entwurf, Vorschau, Übernahme und Strg+Z arbeiten wie in DET-03. Übernommen wird nur das gezeigte Paket. Auf einem gemeinsamen Blatt tragen die Fundstellen der Befestigung ein B, zum Beispiel B1.

Sprachen, Fachauftrag für den Agenten und Anordnung des Blatts beschreibt [DET-03](../DET-03/Abdichtung.md). Für die Befestigung gilt dabei:

- Der Agent trägt Befestigungsmittel, Unterbau, Sonnenschutz und Lasten nur mit Angaben aus dem Auftrag ein. Übliche Abstände oder Zulassungswerte ergänzt er nicht.
- Eine Vorwandmontage oder ein Laibungsprofil aus DET-03 kann eine Freigabe der Befestigung veralten lassen. Die Vorschau nennt das.
- Ein tiefer Wartungsraum endet auf dem Blatt 45 mm vor oder hinter der Wand. Sein volles Maß steht in der Beschriftung.

### Was gemeldet wird

| Befund | Bedeutung |
| --- | --- |
| Konflikt | Die Achse liegt außerhalb des Rahmens, oder der Wandaufbau passt nicht |
| Kollision | Kasten, Führungsschiene, Wartungsraum oder Befestigung treffen auf ein anderes Bauteil, mit Ort und Maß |
| Kein Befestigungsgrund | Die Achse liegt in Dämmung oder Putz, oder unter der Schwelle fehlt ein Unterbau |
| Randabstand fehlt | Die Achse liegt zu nah am Rand der tragenden Schicht |
| Platz fehlt | Einbauraum, Bauteilhöhe oder Stocklänge reichen nicht |
| Offen | Festlegung oder Quelle fehlt |

**Tragfähigkeit.** PLAN berechnet sie nicht. Sie bleibt offen, bis Lasten, Quelle und Nachweis eingetragen sind. Vorher lässt sich kein Anschluss freigeben.

**Freigabe.** Sie gilt je Anschluss und für genau einen Stand. Änderungen an Schichten, Baustoff, Rahmenlage, Verschattung, Vorwandmontage, Laibungsprofil oder den eigenen Angaben lassen sie veralten. Dichtbänder aus DET-03 berühren sie nicht.

## Quellen

- Schichten, Rahmenlage, Fugen und Sturz: Projektmodell über DET-02.
- Art, Lage und Größe des Kastens, Breite der Führungsschiene: Fenstertyp im Projekt.
- Abstände, Randabstand, Verankerungstiefe, Einbau- und Wartungsraum: Eingabe mit Quelle. Es gibt keine Vorgabewerte.
- Eingabegrenzen, auch der kleinste zulässige Höchstabstand von 50 mm, fangen nur Tippfehler ab. Sie sind keine fachliche Empfehlung.
- Normtexte, Normtabellen und Zulassungswerte sind nicht übernommen.

## Prüffälle

Alle Beispiele sind synthetisch. Tiefen zählen ab fertiger Außenfläche, Höhenlagen im Anschluss ab Rohbaukante in die Öffnung.

**Mauerwerk 360 mm** wie in DET-03, Rahmen 155 bis 237, Fuge 12, Stock 1176 × 1276 mm. Achse 50 mm im Rahmen, also bei **205 mm** im Mauerwerk von 170 bis 345.

- Punkte in der Breite: 1176 − 300 = 876 mm, zwei Felder zu 438 mm, also **150, 588, 1026 mm**
- Punkte in der Höhe: 1276 − 300 = 976 mm, also **150, 638, 1126 mm**
- Achse 20 mm im Rahmen: 5 mm Rand, bei nötigen 30 mm fehlen **25 mm**
- Achse 10 mm im Rahmen: 165 mm liegt in der Dämmung, **5 mm** vor dem Mauerwerk
- Eckabstand 600 mm: 1200 − 1176 = **24 mm** zu viel
- Verankerung 250 mm im 240 mm hohen Sturz: **10 mm** fehlen

**Fenster in der Dämmebene:** Achse 101, bis zum Mauerwerk 170 − 101 = **69 mm**. Mit 120 mm Vorwandmontage liegt der Grund zwischen 50 und 170, der kleinere Rand misst **51 mm**.

**Brettsperrholz mit verputzter Holzfaser:** Grund ab 190, Achse 170, es fehlen **20 mm**.

**Schräge Laibung:** Bei 205 mm Tiefe weicht der Rohbau links um 150 × 155 / 360 = **64,58 mm** zurück, rechts um **43,06 mm**.

**Bodentiefe Tür:** 110 mm Bodenaufbau und 12 mm Fuge, also **122 mm** bis zur Rohdecke.

**Verschattung:**

- Aufsatzkasten 220 × 240 mm: Die Achse bei 205 mm läuft **220 mm** durch den Kasten, Höhe 1968 bis 2188 mm
- Vorbaukasten 130 mm tief bei 28 mm Anschlag: **28 mm** Überschneidung mit der äußeren Laibung
- Vorbaukasten 170 mm tief: **15 mm** im Rahmen, der bei 155 beginnt
- Sturzkasten 200 mm tief: **30 mm** im Mauerwerk, das bei 170 beginnt
- Führungsschiene 25 × 40 mm bei 28 mm Anschlag: **25 mm** Überschneidung, 115 bis 155 mm Tiefe
- Wartung von innen: Der 80 mm tiefe Rahmen versperrt den Zugang

| Test in `src/anschlussdetail/befestigungstest.rs` | Prüft |
| --- | --- |
| `punkte_halten_eckabstand_und_groessten_abstand_ein` | Verteilung mit Grenzfällen |
| `mehrschichtige_wand_mit_vollstaendigen_angaben_ist_freigabefaehig` | Grund, Achsen, Punkte an drei Anschlüssen |
| `fehlende_angaben_und_tragfaehigkeit_bleiben_offen` | Keine Vorgabewerte, Quelle, Nachweis, Verzicht |
| `achse_im_rahmen_und_abstaende_werden_gemessen` | Achse, Rand, Dämmung, Ecke, Verankerung |
| `fehlender_sturz_laesst_den_grund_offen` | Kein Sturzbauteil im Modell |
| `fenster_in_der_daemmebene_braucht_eine_vorwandmontage` | Ohne, unvollständig, belegt |
| `verputzte_aussendaemmung_auf_brettsperrholz` | Holzfaser auf Brettsperrholz |
| `staenderwand_braucht_das_profil_als_grund` | Ersatz für die Holzrahmenwand, siehe Grenzen |
| `schraege_laibung_verlaengert_die_achse_je_seite` | Links und rechts getrennt |
| `bodentiefe_tuer_braucht_einen_unterbau` | Schwelle bis zur Rohdecke |
| `befestigung_durch_den_aufsatzkasten_wird_verortet` | Abnahme: Kollision mit der Verschattung |
| `kasten_kollidiert_mit_laibung_rahmen_oder_tragschicht` | Abnahme: Ort je Kastenlage |
| `einbau_und_wartungsraum_werden_geprueft` | Platz, Zugang, fehlende Angaben |
| `fuehrungsschiene_und_laden_an_der_laibung` | Schiene, Fassade, Fensterladen |
| `untergrundwechsel_macht_die_betroffene_freigabe_ungueltig` | Abnahme: Untergrundwechsel und Rücknahme |
| `material_und_verschattung_gehoeren_zum_stand` | Baustoff bei gleicher Dicke, Schienenbreite |
| `uebernahme_laesst_sich_zuruecknehmen_und_alte_projekte_bleiben_gleich` | Vorschau, Speichern, Entfernen |
| `agent_schlaegt_vor_und_gibt_nicht_frei` | JSON, unbekannte Felder |
| `unmoegliche_eingaben_werden_abgewiesen` | Grenzen, falscher Anschluss |
| `zeichnung_verbindet_beide_pakete` | 1:100 bis 1:1, gemeinsame Fußzeile |
| `bedienung_uebernimmt_nur_das_gezeigte_paket` | Echte Klicks, Tastatur, Strg+Z |
| `bedienung_gibt_nur_mit_namen_frei` | Echte Klicks |

Die Tests zum Nachtrag gelten für beide Pakete und bestehen. Sie stehen im Bericht zu [DET-03](../DET-03/Abdichtung.md#tests-zum-nachtrag). Zur Befestigung prüfen sie jetzt auch, dass die Vorschau die fehlenden Angaben im Wortlaut nennt, wenn die Zahl der offenen Punkte gleich bleibt.

## Änderungen an gemeinsamen Dateien

Ursprünglich keine. Den Nachtrag führt der Bericht zu DET-03 auf. Das Paket nutzt das Projektfeld und die Aufrufe aus DET-03. Die Angaben sind optional und stehen nur in der Projektdatei, wenn etwas eingetragen ist.

## Grenzen

- Geprüft wird Geometrie gegen eingegebene Maße. Auszug, Querkraft, Bohrlochrand im Stein, Spreizdruck und Verformung bewertet PLAN nicht.
- Der Kasten beginnt wie im Modell an der Außenfläche der Wand. Ein überdeckter oder überputzter Kasten meldet deshalb eine Kollision mit der äußeren Laibung.
- Die Schiene liegt in der Prüfung direkt vor dem Rahmen. Abstandhalter sind nicht modelliert.
- Bei mehreren Feldern erinnert ein Hinweis an Punkte neben den Pfosten. Ihre Lage wird nicht berechnet, weil der Abstand vom System abhängt.
- Fehlt bei Mauerwerk oder Ständerwänden ein Sturzbauteil, bleibt der Grund oben offen. Bei Stahlbeton und Brettsperrholz gilt die Wand selbst als Grund.
- Lage von Ständern, Steinfugen, Bewehrung und Leitungen ist nicht bekannt.
- Holzrahmenwand, Türen im Planbuch und kopierte Öffnungen wie in DET-03.
- Bogen, Anlauf und wechselnde Wanddicke bleiben als offener Punkt stehen.
- Geprüft wird nur der eigene Anschluss. Kollisionen mit anderen Bauteilen und Gewerken gehören zu KIONOV.coordinate.

## Offene Punkte

- Fenster und Planblatt am Bild prüfen, besonders Kasten, Wartungsraum und Nummern bei 1:20 und 1:10.
- Fachbegriffe in Italienisch, Englisch und Französisch durch Fachleute mit der jeweiligen Sprache durchsehen.
- Fachliche Durchsicht durch eine Person aus Fensterbau oder Tragwerksplanung.
