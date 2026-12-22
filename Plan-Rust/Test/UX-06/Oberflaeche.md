# UX-06 · Oberfläche und Agentenintegration

Stand 18. Dezember 2026 · Paket neu, in der Roadmap noch nicht angelegt

## Ausgangslage

Dietmars Urteil nach UX-03 und UX-04: „Überarbeite noch einmal komplett die UI. KIONOV Design muss erhalten bleiben, aber Usability und Agentenintegration ist einfach noch terrible!“

Angesehen wurde der Stand von `main` (dcb721c) in der Fensterprobe `--pruefab=197` bei 1440 und 720 px, Bilder `Wandmass`, `Masseingabe`, `Wandmenue`, dazu der Code in `src/rahmen/`, `bedienung.rs`, `arbeitsplatz.rs`, `inspektor.rs`, `kontext.rs` und `einstieg.rs`.

## Mängelliste

Gemessen an dem, was jemand aus Revit, Archicad oder Vectorworks erwartet.

### Agent

1. **Der Agent ist eine Zeile.** Unter der Zeichnung stehen in 50 px Höhe „Lokale KI“, „Agenten“, „Auswahl #1“, „Diktat“, ein einzeiliges Feld, „Beispiel“ und „Vorschlag erstellen“. Sieben gleichrangige Dinge, von denen vier Einstellungen sind.
2. **Kein Verlauf.** Antworten erscheinen als dunkler Hinweis unten links im Plan und verschwinden nach 5 oder 16 Sekunden. Was man gefragt hat und was herauskam, ist danach weg.
3. **Der Bezug ist ein Kürzel.** „Auswahl #1“ in einer Auswahlliste sagt nicht, dass der Auftrag für Wand 1 im Erdgeschoss gilt.
4. **Der Zustand ist verteilt.** „arbeitet“ steht in der Zeile, „Vorschlag prüfen“ in der Statuszeile, Fehler im Hinweis, lokal oder extern als Knopfbeschriftung.
5. **Der Vorschlag landet woanders.** Man tippt unten, die Prüfung erscheint rechts in den Eigenschaften, die Vorschau-Umschaltung wieder unten.
6. **Kein Einstieg am Bauteil.** Das Rechtsklickmenü kennt den Agenten nicht.
7. **Im Änderungsverlauf ist nicht zu sehen, welche Schritte vom Agenten stammen.**
8. **Bei 720 px** bleiben für das Eingabefeld rund 240 px.

### Eigenschaften

9. **Knöpfe statt Tabelle.** Für eine Wand stehen rechts bis zu elf Schaltflächen: „Gebäude anlegen“, „Querschnitt“, „Aufbau“, „Mehr“, „Zurücksetzen“, „Anwenden“, „Umformen …“, „Quellen …“, „Änderungsfolgen“, „Duplizieren“, „Löschen“. Die acht Werte sind als Felder mit Überschrift darüber in zwei Spalten gesetzt und lesen sich nicht als Liste.
10. **Zwei Schritte je Wert.** Jede Änderung braucht zusätzlich „Anwenden“. In jedem CAD wirkt ein Wert mit Enter.
11. **„Gebäude anlegen · aus Wandachsen“** steht über den Eigenschaften jedes Bauteils, obwohl es eine Projektaktion ist und im Projektbrowser schon vorkommt.

### Aufbau

12. **Drei Ebenen links nebeneinander.** Dunkle Bereichsleiste, Werkzeugpalette mit Projektbrowser, darüber die Reiter. Die Bereichsleiste gehört zum KIONOV-Standard und bleibt. Im Grundriss steht sie seit UX-03 als Symbolleiste (72 px).
13. **Bei 720 px gibt es keinen sichtbaren Weg zu den Werkzeugen.** Ohne Palette bleiben nur Kurzbefehle, Suche und Rechtsklick.
14. **Die Befehlssuche kennt nicht alle Palettenwerkzeuge und keinen Agenten.**
15. **Fachbegriffe ohne Erklärung**, etwa „KI parallel“ in der Ansichtsleiste.

## Zielbild

| Bereich | Inhalt |
|---|---|
| Oben | Weiße Titelleiste nach Standard, unverändert |
| Links | Bereichsleiste als Symbole, daneben Werkzeugpalette und Projektbrowser |
| Mitte | Ansichtsreiter, Infoleiste zum Werkzeug, Zeichenfläche bis zur Statuszeile |
| Rechts | Eine Spalte für **Eigenschaften** oder **Agent**, umschaltbar über zwei Knöpfe in der Ansichtsleiste |
| Unten | Nur noch die Statuszeile |

## Umsetzung

### Agent

- Die Auftragszeile unter der Zeichnung entfällt. Der Agent ist ein Panel in der rechten Spalte (`src/rahmen/agent.rs`). Es öffnet über den Knopf „Agent“ in der Ansichtsleiste, mit Strg+J, über „Agent fragen …“ im Rechtsklickmenü oder über die Befehlssuche.
- Das Panel zeigt den Gesprächsverlauf: Auftrag mit Bezug, Antwort, Fehler, Vorschlag. Antworten stehen im Verlauf und verschwinden nicht mehr nach Sekunden.
- Über der Eingabe steht der Bezug, etwa „Bezieht sich auf Wand 1 · EG“. Er folgt der Auswahl. Ein Knopf schaltet zwischen Auswahl und ganzem Plan.
- Enter sendet, Umschalt+Enter beginnt eine neue Zeile. „/“ zeigt Schnellbefehle (`/wand`, `/raum`, `/fenster`, `/tür`, `/verschieben`, `/einrichten`). Sie setzen einen Auftrag ein, den man vor dem Senden anpasst. Im leeren Panel stehen Beispiele passend zur Auswahl.
- Eine Zeile nennt den Zustand: Bereit, Arbeitet (mit Abbrechen), Vorschlag wartet auf dich, Diktat, Fehler. Rechts steht „Lokal“ oder „Extern · ChatGPT“.
- Ein Vorschlag erscheint als Karte mit Vorher und Nachher je Bauteil und den Knöpfen Annehmen, Ablehnen, Anpassen. „Im Plan zeigen“ schaltet die Zeichnung zwischen Nachher und Vorher. Im Plan sind geänderte Bauteile farbig markiert, der bisherige Stand bleibt als gestrichelte Achse sichtbar.
- Annehmen ergibt genau einen Rücknahmeschritt. Er trägt im Änderungsverlauf den Vermerk „Agent“ (`journal::Step::agent`). Strg+Z nimmt ihn zurück.
- Der Agent nutzt unverändert `Plan::start_ai` und `Plan::resolve` und damit dieselben Fachoperationen (`Op`) wie die Hand. Externe Dienste bleiben aus, bis man sie in „KI und Konto“ einschaltet. Vor jedem Senden steht weiter die Datenprüfung.

### Eigenschaften

- Die rechte Spalte zeigt eine Tabelle mit Name links und Wert rechts, gegliedert in „Abmessungen“, „Lage“ und bei Türen „Anschlag“.
- Ein Wert wirkt mit Enter, beim Verlassen des Feldes oder am Ende des Ziehens. „Anwenden“ und „Zurücksetzen“ entfallen. Jede Änderung ist ein Rücknahmeschritt. Abgelehnte Werte springen zurück, der Hinweis nennt den Grund.
- Seltene Befehle stehen im Menü „…“ im Kopf: Duplizieren, Am Bauteil …, Fensterfamilie …, Umformen …, Versatz, Trimmen und verbinden, Quellen …, Änderungsfolgen, Wandanschlüsse mitziehen, Löschen.
- „Gebäude anlegen“ steht nur noch im Projektbrowser und ohne Auswahl in der Spalte.
- Der Einhängepunkt von BIM-14 (`oeffnung_eigenschaften`) und die Zeile Querschnitt, Aufbau, Mehr bleiben unter der Tabelle („Nächste Schritte“).

### Aufbau und Suche

- Unten steht nur noch die Statuszeile. Die Zeichenfläche ist 50 px höher.
- Eigenschaften und Agent teilen sich die rechte Spalte. Zwei Knöpfe in der Ansichtsleiste schalten um, der aktive schließt sie.
- Ohne Werkzeugspalte (unter 860 px) öffnet der Name des Werkzeugs in der Infoleiste die ganze Palette als Menü mit Kurzbefehlen.
- Die Befehlssuche (Strg+K) kennt „Agent fragen“, Decke, Dach, Stütze oder Träger und Text. Jeder freie Suchtext lässt sich als letzter Treffer an den Agenten geben. Strg+K und Strg+J wirken auch, während die Eingabe des Agenten den Fokus hat. Esc gibt dort die Tastatur zurück.
- Hinweise über einem geöffneten Bereich werden nur gemalt und fangen keine Klicks mehr ab. Ohne die Auftragszeile lagen sie sonst auf den Knöpfen am unteren Dialogrand.

## Vorher und nachher in der Fensterprobe

Lauf `--fensterprobe=<Breite> --pruefab=197` mit dem Release-Build bei 1440, 1280, 1024 und 720 px, alle vier beendet. Neu sind die Bilder „Agent-Panel“ und „Agent-Vorschlag“. Die Bilder sind nicht eingecheckt.

| Bild | Vorher | Nachher |
|---|---|---|
| Wandmass 1440 | Rechts elf Schaltflächen und Felder in zwei Spalten, unten die Auftragszeile | Rechts Tabelle mit acht Werten, darunter Querschnitt, Aufbau, Mehr. Menü „…“ im Kopf. Unten nur die Statuszeile |
| Wandmass 720 | Keine Palette, Auftragszeile gestaucht | Werkzeugname als Menüknopf in der Infoleiste, „Eigenschaften“ und „Agent“ in der Ansichtsleiste, Zeichnung bis zur Statuszeile |
| Agent-Panel 1024 | nicht vorhanden | Zustand „Bereit · Lokal“, Erklärung, zwei Beispiele zur Wand, Bezug „Wand 1 · EG“, Eingabe |
| Agent-Vorschlag 1440 und 720 | Prüfung rechts, Umschaltung unten | Karte mit Vorher und Nachher, Annehmen, Ablehnen, Anpassen. Im Plan neue Lage farbig, alte gestrichelt |
| Türmenü 1280 | ohne Agent | „Agent fragen … Strg+J“ vor Kopieren und Löschen |

## Tests

Neu in `src/interaktion/agent.rs`, alle Eingaben als Zeiger-, Tasten- und Textereignisse durch `Plan::ui`, ohne Sprachmodell (exakter Maßbefehl „Verschiebe 40 cm nach oben“):

- Panel über den Knopf öffnen, Bezug folgt der Auswahl, Auftrag tippen, Enter, Karte mit Vorher und Nachher, Annehmen, ein Schritt mit Vermerk „Agent“, Strg+Z.
- Strg+J, Auftrag, Ablehnen: Plan unverändert.
- Ohne Auswahl steht der Fehler im Verlauf.
- Rechtsklick auf die Wand, „Agent fragen …“: Panel offen, Bezug Wand 1.
- Wert „Höhe“ in der Tabelle tippen, Enter: ein Schritt ohne Agentenvermerk, Strg+Z.
- Strg+K „agent fragen“ und „dach zeichnen“. Freier Text aus der Suche wird zum Vorschlag.

Dazu zwei Einzeltests in `src/rahmen/agent.rs` (Schnellbefehle, Zustand der Karte).

Angepasste Tests, jeweils mit Begründung im Code:

- `interaktion::fenster_in_3d_waehlen_bruestung_ziehen_und_uebernehmen`: Der Wert wirkt am Ende des Ziehens, der Klick auf „Anwenden“ entfällt.
- `greifen::bedienprobe`: „Am Bauteil …“ steht im Menü „…“.
- `einstieg::tests::bereiche_und_auswahl_bleiben_auch_schmal_bedienbar`: prüft in allen vier Fenstergrößen „Agent“ statt „Diktat“.
- `moebel::tests::moebel_handzeichnung`: Die Wege in Pixeln folgen dem Maßstab der höheren Zeichenfläche. Der gesperrte Weg führt mit mehr Abstand über die Raumkante.

Gesamtlauf `test --workspace --locked --offline --release --no-fail-fast` auf diesem Stand: 1443 bestanden, 68 ignoriert, 0 fehlgeschlagen.

## Zweiter Durchgang: die offenen Punkte

Stand 2026-12-19. Sechs Punkte aus der ersten Liste sind umgesetzt.

### „KI parallel“

Der Schalter in der Ansichtsleiste hatte mit dem Agentenpanel nichts zu tun. Er merkt neue und geänderte Wände und Fenster beim Zeichnen für die Detailausarbeitung vor. Das Agentenpanel ersetzt ihn also nicht, deshalb bleibt die Funktion erhalten. Der Name sagte aber nicht, was passiert, und der Platz neben „Eigenschaften“ und „Agent“ legte nahe, es gäbe zwei Agenten.

- In der Ansichtsleiste steht der Schalter nicht mehr.
- Er heißt jetzt „Details beim Zeichnen ausarbeiten“ und liegt im Menü „…“ des Agentenpanels, mit Erklärung beim Überfahren.
- Im Fenster der Detailaufträge heißt derselbe Schalter „Details automatisch“.
- Die Rückmeldung lautet „Details werden beim Zeichnen vorgemerkt …“ statt „Detail-KI ist aktiv“.

### Gespräch und Vermerk im Projekt

- Das Gespräch (Aufträge, Antworten, Karten mit Bauteil, Vorher, Nachher und Entscheidung) liegt im Projektbuch im Feld `agent`. Es wird mit `.kplan` und mit dem JSON-Export gespeichert und beim Laden wieder im Panel gezeigt.
- Eine angenommene Karte trägt den Vermerk „Vom Agenten übernommen“ samt dem Modellstand vor und nach dem Schritt.
- Ein leeres Gespräch wird nicht geschrieben. Projekte ohne Gespräch sehen in der Datei aus wie bisher, ältere Projekte laden unverändert mit leerem Gespräch.
- Strg+Z nimmt den Schritt zurück, das Gespräch bleibt stehen. Es gehört bewusst nicht zur Rücknahme.
- Im Projekt bleiben die letzten 200 Einträge.
- War beim Speichern ein Vorschlag offen, steht er nach dem Laden als abgelehnt im Verlauf, weil es den Vorschlag selbst nicht mehr gibt.

### Vorschau im Schnitt

Wartet ein Vorschlag, zeigt die Schnittansicht das Modell mit dem Vorschlag. Oben links steht „Nachher · Vorschlag des Agenten“. „Vorher“ im Panel schaltet auf den Bestand, die Marke lautet dann „Vorher · bisheriger Stand“. Das Bild entsteht einmal je Vorschlag, Schnittlinie und Auswahl. Mit BIM-21 abgestimmt über die gemeinsame Notiz: UX-06 hängt sich mit drei Zeilen in `schnitt_ui.rs` ein und nutzt `schnittbild::working` unverändert; `schnittbild.rs` bleibt unberührt.

### Infoleiste

Läuft die Infoleiste über den Rand, steht an der Kante ein Pfeil auf weißem Grund. Ein Klick blättert weiter, links erscheint dann der Pfeil zurück. Die Fensterprobe zeigt: Die Leiste des Wandwerkzeugs läuft auch bei 1440 px über, wenn rechts die Eigenschaften offen sind. Der Pfeil erscheint deshalb in jeder Breite, sobald etwas verdeckt ist.

### Sprachbegleitung

Unter der Eingabe steht neben „Diktat“ der Knopf „Gespräch“. Er schaltet die Sprachbegleitung ein und aus und zeigt mit einem Punkt, dass sie läuft. Der Eintrag im Menü „…“ entfällt.

### Karte

Die Karte zeigt drei Bauteile sofort. Darunter steht „4 weitere Bauteile zeigen“; ein Klick zeigt alle mit Vorher und Nachher, „Weniger zeigen“ klappt wieder ein. Annehmen und Ablehnen bleiben erreichbar, der Verlauf scrollt.

### Tests im zweiten Durchgang

Fünf weitere Bedientests in `src/interaktion/agent.rs`:

- Gespräch und Vermerk stehen im gespeicherten Projekt (JSON und `.kplan`), ein Projekt ohne Gespräch enthält das Feld nicht, Strg+Z und Strg+Y arbeiten weiter.
- Die Karte klappt auf, danach lässt sich ablehnen.
- Der Schnitt zeigt den Vorschlag, mit „Vorher“ und nach dem Ablehnen wieder den Bestand.
- Der Knopf „Gespräch“ schaltet die Sprachbegleitung.
- Bei 720 px steht der Pfeil an der Infoleiste, ein Klick blättert.

Gesamtlauf `test --workspace --locked --offline --release --no-fail-fast`: 1465 bestanden, 68 ignoriert, 2 fehlgeschlagen. Die beiden Fehlschläge liegen in `schnittbild::wanddecke`, einer noch nicht eingecheckten Datei von BIM-21, und betreffen UX-06 nicht.

## Dritter Durchgang: Sprachleiste und Schnittbild

Stand 2026-12-20.

### Leiste unter der Zeichnung

Die Leiste mit „CAD · lokal“, „Zuhören“ und „Senden“ im Bild `Kuechenschnitt` ist die Sprachbegleitung und kein Rest der alten Auftragszeile. Sie hat ein eigenes Eingabefeld und einen eigenen Sprachkanal und wird über „Gespräch“ im Agentenpanel geöffnet. Sie bleibt deshalb erhalten.

- An ihrer oberen Kante steht jetzt der Reiter „Sprachbegleitung“. Vorher trug die Leiste keinen Namen.
- „Gespräch und Aktionen“ heißt „Verlauf“. „Gespräch“ bezeichnet damit nur noch den Knopf im Agentenpanel.
- Eine eigene Kopfzeile mit Schließen-Knopf war der erste Versuch. Sie machte die Leiste eine Zeile höher; im kleinen Fenster (720 × 640) verdrängte das Schaltflächen der Möbelbearbeitung, sechs Bedientests schlugen fehl. Der Reiter ist deshalb nur gemalt und ändert Höhe und Bedienung nicht.

### Schnitt mit Vorschlag

Das neue Bild `Agent-Schnitt` der Fensterprobe zeigte einen Mangel des zweiten Durchgangs: Sobald ein Vorschlag wartete, schloss die App die geteilte Ansicht. Die Vorschau im Schnitt war am Bildschirm nicht erreichbar, nur im Test.

- Die reine Schnittansicht bleibt jetzt neben dem Grundriss stehen, solange ein Vorschlag wartet. 3D, zweites Geschoss und Raster schließen wie bisher.
- Der Schnitt ist in dieser Zeit nur Ansicht: Zoomen mit dem Mausrad geht, Greifen und Ziehen ruhen.
- Die Marke lautet „Nachher · Vorschlag“ und „Vorher · Bestand“.
- Probeschritt `Agent-Schnitt`: Wohnhaus mit offenem Schnitt, die geschnittene Wand wird per Maßbefehl 40 cm quer verschoben.

### Tests im dritten Durchgang

Gesamtlauf `test --workspace --locked --offline --release --no-fail-fast`: 1494 bestanden, 68 ignoriert, 5 fehlgeschlagen. Die fünf liegen in Dateien, an denen andere Pakete gerade arbeiten: `ausbau::tests` (2), `schnittbild::ausbau`, `raum::holzdecke` und `anschlussserie::tests::automatische_lageaenderung…`. Fensterprobe in 1440, 1280, 1024 und 720 px mit Exit 0, Bilder `Kuechenschnitt` und `Agent-Schnitt` angesehen.

## Vierter Durchgang: Karte

Stand 2026-12-20.

- Die Karte zeigt je Bauteil nur noch, was sich ändert: „~~4,00~~ → **4,40** m lang“. Der alte Wert ist durchgestrichen, der neue in Petrol hervorgehoben; gleiche Wörter davor und dahinter stehen nur einmal da. Vorher standen zwei lange Zeilen „Vorher …“ und „Nachher …“ untereinander, die man Wort für Wort vergleichen musste.
- Was gleich bleibt, steht klein als „unverändert: 0,36 m stark · 3,00 m hoch“ darunter. Neue Bauteile stehen als „neu …“, entfallende durchgestrichen als „entfällt …“.
- Auf der offenen Karte steht „Auftrag ändern …“. Der Link verwirft den Vorschlag und legt den Auftrag zum Nachschärfen in die Eingabe. Vorher ging das nur über „Ablehnen“ und danach „Auftrag ändern“.
- Ändern sich in einer Zeile mehrere Zahlen, etwa beide Endpunkte einer Wand, wird Wort für Wort verglichen: „0,00 / ~~0,00~~ → **-0,40** bis 8,00 / ~~0,00~~ → **-0,40** m“. Die erste Fassung hatte den ganzen Abschnitt dazwischen durchgestrichen; das zeigte die Fensterprobe.
- Tests: `rahmen::agent::tests::karte_hebt_nur_die_geaenderten_merkmale_hervor` und der Bedientest `auftrag_aendern_verwirft_den_vorschlag_und_legt_den_text_zurueck`.

Gesamtlauf `test --workspace --locked --offline --release --no-fail-fast` vor der Wort-für-Wort-Fassung: 1405 bestanden, 68 ignoriert, 8 fehlgeschlagen. Alle acht liegen in Paketen, die gerade bearbeitet werden: `ausbau::tests` (3), `schnittbild::ausbau` (2), `bestand::tests`, `raum::randfuss` und `anschlussserie::tests::automatische_lageaenderung…`. Nach der Wort-für-Wort-Fassung lief der Filter `agent`: 49 bestanden. Die zwei Fehlschläge dort, `detailauftrag::tests::agent_sieht_die_vorgemerkten_anschluesse` und `hand_und_agent_verwenden_dieselbe_fachoperation`, betreffen die neue Anschlussart „Laibung“ aus DET-01. Im Gesamtlauf davor waren beide grün. Fensterprobe in 1440, 1280, 1024 und 720 px mit Exit 0, Bild `Agent-Vorschlag` angesehen.

## Offene Punkte

- Der Vermerk im Projekt nennt den Modellstand der Sitzung. Die Revisionstabelle der `.kplan`-Datei selbst führt weiterhin keine Herkunft je Revision.
- Die Vorschau im Schnitt ist ein Bildwechsel zwischen Vorher und Nachher. Eine gestrichelte Vorher-Linie wie im Grundriss gibt es dort nicht.
- Die Sprachbegleitung hat weiter ein eigenes Eingabefeld neben dem des Agentenpanels. Zusammengeführt sind die beiden nicht.
- Im Fenster mit 720 px ist der Grundriss neben Schnitt und Agentenpanel sehr klein.
- In 3D gibt es keine eigene Marke für den Vorschlag.
- „Anpassen“ wechselt zu den Eigenschaften des Vorschlags. Die Werte dort gelten erst mit „Annehmen“.
- Die Infoleiste bricht nicht um. Verdeckte Angaben erreicht man über den Pfeil.
- Aus UX-05: „Geschoss darüber“ im Projektbrowser und Kurzbefehle für die Moduswahl von Decke und Stütze sind nicht umgesetzt.
- Der Hinweis über einem geöffneten Bereich lässt sich dort nicht von Hand schließen. Er verschwindet nach 5 Sekunden, bei Fehlern nach 16.
